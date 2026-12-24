//! Windows: i3's or sway's windows as a List. See
//! docs/components/windows.md.

use i3tui_kernel::{Callback, Cx, Element, KeyAction, component};
use i3tui_theme::Variant;
use serde_json::{Value, json};

use crate::base::{Common, Reporter, common_options};
use crate::card::Border;
use crate::i3::{Window, windows_in};
use crate::list::{List, ListItem};

/// The windows of an i3 or sway source, a row each: its workspace, its
/// title and its class or app id, the focused one marked. Enter or a
/// click focuses one. A [`List`], so it searches, filters and moves as
/// any List does.
#[derive(Clone)]
pub struct Windows {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    source: String,
    title: String,
    border: Border,
    on_submit: Option<Callback<i64>>,
    report: Reporter,
    id: Option<String>,
}

impl Default for Windows {
    fn default() -> Self {
        Self::new()
    }
}

impl Windows {
    /// What it does from the keyboard: a List's keys, remapped under
    /// `[keys.list]`.
    pub const KEYS: &'static [KeyAction] = List::KEYS;

    /// The windows of the source `i3`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                source: "i3".to_owned(),
                title: "Windows".to_owned(),
                border: Border::Auto,
                on_submit: None,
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

    /// The words on its top border. `Windows` by default.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = title.into();
        self
    }

    /// Its outline, as a List's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Called with a window's container id when it's focused from here,
    /// by Enter or a click.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(i64) + 'static) -> Self {
        self.props.on_submit = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Windows> for Element {
    fn from(mut windows: Windows) -> Self {
        windows.props.report = windows.common.reporter();
        windows.props.id.clone_from(&windows.common.id);
        windows.common.apply(component(render, windows.props))
    }
}

/// What a line on each topic it reads means to the list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Topic {
    /// The answer to `{"get": "tree"}`: `{"reply": …}`.
    Tree,
    /// A window opened, closed, moved, changed its title or took the
    /// focus: time to ask again.
    Window,
    /// The workspaces, which come on connecting and after each change
    /// to them: time to ask again.
    Workspaces,
    /// i3 went or restarts: no windows until it's back.
    Shutdown,
}

const TOPICS: [(&str, Topic); 4] = [
    ("tree", Topic::Tree),
    ("window", Topic::Window),
    ("workspaces", Topic::Workspaces),
    ("shutdown", Topic::Shutdown),
];

/// What it keeps between frames: the windows, and how many times it has
/// had reason to ask for the tree.
#[derive(Default)]
struct Kept {
    windows: Vec<Window>,
    asks: u64,
}

impl Kept {
    /// Takes in `line`, on `topic`.
    fn take(&mut self, topic: Topic, line: &Value) {
        match topic {
            Topic::Tree => {
                if let Some(tree) = line.get("reply") {
                    self.windows = windows_in(tree);
                }
            }
            Topic::Window | Topic::Workspaces => self.asks += 1,
            Topic::Shutdown => self.windows.clear(),
        }
    }
}

/// A window's row: its workspace in a chip, its title, its class at the
/// right. The focused one has a dot, and the primary colour.
fn item(window: &Window) -> ListItem {
    let (mark, variant) = if window.focused {
        ("● ", Variant::Primary)
    } else {
        ("  ", Variant::Secondary)
    };
    let item = ListItem::new(format!("{mark}{}", window.title))
        .key(window.id.to_string())
        .chip(window.workspace.clone(), variant)
        .detail(window.class.clone());
    if window.focused {
        item.variant(Variant::Primary)
    } else {
        item
    }
}

fn render(cx: &mut Cx, p: &Props) -> Element {
    use crate::rows::Feed;
    use crate::sourced::{events_to, use_source_lines, with_badge};

    let names: Vec<String> = TOPICS
        .iter()
        .map(|(topic, _)| format!("{}/{topic}", p.source))
        .collect();
    let lines = use_source_lines(cx, &names, p.id.as_deref());
    let feed = Feed::source(format!("{}/tree", p.source));
    let out = events_to(cx, &feed, Some(&p.source));
    let kept = cx.use_ref(Kept::default);
    let (items, focused, asks) = {
        let mut kept = kept.borrow_mut();
        for (at, line) in &lines {
            if let Some(&(_, topic)) = TOPICS.get(*at) {
                kept.take(topic, line);
            }
        }
        let items: Vec<ListItem> = kept.windows.iter().map(item).collect();
        let focused = kept.windows.iter().position(|w| w.focused);
        (items, focused, kept.asks)
    };
    // Asked as it mounts, and again after each line that says the
    // windows changed. One the source wasn't up for is asked again when
    // its workspaces come, on connecting.
    cx.use_effect((asks, out.clone()), |(_, out)| {
        if let Some(out) = out {
            let _ = out.send(&json!({"get": "tree"}));
        }
    });
    let sender = p.report.sender(cx);
    let on_submit = p.on_submit.clone();
    let mut list = List::new(items)
        .title(p.title.clone())
        .border(p.border)
        .on_pick(move |key: &str| {
            let Ok(id) = key.parse::<i64>() else {
                return;
            };
            if let Some(out) = &out {
                let focus = json!({"command": format!("[con_id={id}] focus")});
                if out.send(&focus).is_err() {
                    // Not connected, as its badge says: nothing focused.
                    return;
                }
            }
            crate::base::fire(on_submit.as_ref(), id);
            sender.send("submit", id);
        });
    if let Some(at) = focused {
        list = list.selected(at);
    }
    with_badge(cx, list.into(), &feed, Some(p.border))
}
