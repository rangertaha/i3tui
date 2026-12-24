//! Workspaces: i3's or sway's workspaces as a row of chips. See
//! docs/components/workspaces.md.

use i3tui_kernel::{Callback, Element, KeyAction, element};
use i3tui_rows::Row;
use serde_json::Value;

use crate::base::{Common, Reporter, common_options};

/// The workspaces of an i3 or sway source, a chip each in output order:
/// the focused one lit, the visible ones plain, an urgent one in the
/// danger colour. A click or Enter on one switches to it.
#[derive(Clone)]
pub struct Workspaces {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    source: String,
    output: Option<String>,
    on_select: Option<Callback<String>>,
    report: Reporter,
    id: Option<String>,
}

impl Default for Workspaces {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspaces {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("prev", &["h", "Left"], "the workspace before"),
        KeyAction::new("next", &["l", "Right"], "the workspace after"),
        KeyAction::new("first", &["Home"], "the first workspace"),
        KeyAction::new("last", &["End", "G"], "the last workspace"),
        KeyAction::new("go", &["Enter", "Space"], "switch to it"),
    ];

    /// The workspaces of the source `i3`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                source: "i3".to_owned(),
                output: None,
                on_select: None,
                report: Reporter::default(),
                id: None,
            },
            common: Common::default(),
        }
    }

    /// The i3 source it reads, by its name under `[sources]`: `i3` by
    /// default.
    #[must_use]
    pub fn source(mut self, name: impl Into<String>) -> Self {
        self.props.source = name.into();
        self
    }

    /// Only the workspaces on this output: `eDP-1`, `HDMI-1`.
    #[must_use]
    pub fn output(mut self, name: impl Into<String>) -> Self {
        self.props.output = Some(name.into());
        self
    }

    /// Called with a workspace's name when it's chosen, by a click or
    /// Enter, as it's switched to.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.props.on_select = Some(Callback::new(move |name: String| f(&name)));
        self
    }

    common_options!();
}

impl From<Workspaces> for Element {
    fn from(mut spaces: Workspaces) -> Self {
        spaces.props.report = spaces.common.reporter();
        spaces.props.id.clone_from(&spaces.common.id);
        spaces.common.apply(element(imp::Workspaces, spaces.props))
    }
}

/// A workspace as its chip shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Space {
    name: String,
    focused: bool,
    visible: bool,
    urgent: bool,
}

/// The workspaces in `rows` on `output`, or on every output, in output
/// order: outputs left to right and top to bottom, then numbered ones by
/// number, then named ones, as i3's own bar has them.
fn spaces(rows: &[&Row], output: Option<&str>) -> Vec<Space> {
    let text = |row: &Row, key: &str| {
        row.cells
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let flag = |row: &Row, key: &str| row.cells.get(key).and_then(Value::as_bool) == Some(true);
    let corner = |row: &Row| {
        let at = |key: &str| {
            row.cells
                .get("rect")
                .and_then(|rect| rect.get(key))
                .and_then(Value::as_i64)
                .unwrap_or(0)
        };
        (at("y"), at("x"))
    };
    let mut found: Vec<(String, (i64, i64), i64, Space)> = rows
        .iter()
        .filter_map(|row| {
            let name = text(row, "name")?;
            let on = text(row, "output").unwrap_or_default();
            if output.is_some_and(|wanted| wanted != on) {
                return None;
            }
            let num = row.cells.get("num").and_then(Value::as_i64).unwrap_or(-1);
            let space = Space {
                name,
                focused: flag(row, "focused"),
                visible: flag(row, "visible"),
                urgent: flag(row, "urgent"),
            };
            Some((on, corner(row), num, space))
        })
        .collect();
    // Each output where its first workspace is, so an output's
    // workspaces stay together.
    let mut outputs: Vec<(String, (i64, i64))> = Vec::new();
    for (on, corner, _, _) in &found {
        match outputs.iter_mut().find(|(name, _)| name == on) {
            Some((_, at)) => *at = (*at).min(*corner),
            None => outputs.push((on.clone(), *corner)),
        }
    }
    let place = |on: &str| {
        outputs
            .iter()
            .find(|(name, _)| name == on)
            .map_or((0, 0), |(_, at)| *at)
    };
    found.sort_by(|a, b| (place(&a.0), &a.0, a.2 < 0, a.2).cmp(&(place(&b.0), &b.0, b.2 < 0, b.2)));
    found.into_iter().map(|(_, _, _, space)| space).collect()
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyEvent};
    use i3tui_runtime::SourceRef;
    use i3tui_theme::{Role, Variant};
    use ratatui_core::style::Style;
    use serde_json::json;

    use super::{Props, Space, spaces};
    use crate::base::{Flow, Skin, Strip, bold, clicked, fire, focus_style, is_press, step};
    use crate::i3::quoted;
    use crate::rows::Feed;
    use crate::sourced::{Sourcing, events_to, use_fed_rows, with_badge};

    pub(super) struct Workspaces;

    /// Switches to workspace `name`: says so, and sends i3 the command.
    #[derive(Clone)]
    struct Go {
        out: Option<SourceRef>,
        on_select: Option<i3tui_kernel::Callback<String>>,
        sender: crate::base::Sender,
    }

    impl Go {
        fn go(&self, name: &str) {
            if let Some(out) = &self.out {
                let command = format!("workspace {}", quoted(name));
                if out.send(&json!({ "command": command })).is_err() {
                    // Not connected, as its badge says: still where it was.
                    return;
                }
            }
            fire(self.on_select.as_ref(), name.to_owned());
            self.sender.send("select", name);
        }
    }

    /// A chip's look: lit while focused, the danger colour while urgent,
    /// plain while visible, muted otherwise.
    fn look(skin: &Skin, space: &Space) -> Style {
        if space.focused {
            skin.block(skin.role(Role::Focused)).patch(bold())
        } else if space.urgent {
            skin.ink(skin.variant(Variant::Danger)).patch(bold())
        } else if space.visible {
            skin.text()
        } else {
            skin.muted()
        }
    }

    impl Component for Workspaces {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Workspaces::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let sourcing = Sourcing {
                feed: Some(Feed::source(format!("{}/workspaces", p.source))),
                id: p.id.clone(),
            };
            let output = p.output.as_deref();
            let (feed, shown) = use_fed_rows(cx, &sourcing, |rows| spaces(rows, output));
            let go = Go {
                out: events_to(cx, &feed, Some(&p.source)),
                on_select: p.on_select.clone(),
                sender: p.report.sender(cx),
            };
            // The chip `h` and `l` are on, by name, so it stays on its
            // workspace as others come and go: the focused one until they
            // move.
            let cursor = cx.use_state(|| None::<String>);
            let n = shown.len();
            let focused = shown.iter().position(|s| s.focused).unwrap_or(0);
            let at = cursor
                .get()
                .and_then(|name| shown.iter().position(|s| s.name == name))
                .unwrap_or(focused);
            let mut chips: Vec<Element> = shown
                .iter()
                .enumerate()
                .map(|(i, space)| {
                    let mut chip =
                        Strip::new().seg(format!(" {} ", space.name), look(&skin, space));
                    if i == at {
                        chip = chip.focus(focus_style());
                    }
                    let (go, name) = (go.clone(), space.name.clone());
                    clicked(chip.into(), move || {
                        cursor.set(Some(name.clone()));
                        go.go(&name);
                    })
                })
                .collect();
            // Still a Tab stop with none, so autofocus finds it before
            // the first rows come.
            if chips.is_empty() {
                chips.push(Strip::new().seg("no workspaces", skin.muted()).into());
            }
            let names: Vec<String> = shown.iter().map(|s| s.name.clone()).collect();
            let row = Flow::row(1)
                .of(chips)
                .focusable(true)
                .on_key(move |key: &KeyEvent| {
                    if n == 0 {
                        Handled::No
                    } else if let Some(s) = step(key) {
                        cursor.set(names.get(s.from(at, n)).cloned());
                        Handled::Yes
                    } else if is_press(key) {
                        if let Some(name) = names.get(at) {
                            go.go(name);
                        }
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                });
            with_badge(cx, row, &feed, None)
        }
    }
}
