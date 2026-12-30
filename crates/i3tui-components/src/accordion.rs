//! Accordion: sections with a title row each, one open at a time. See
//! docs/components/accordion.md.

use i3tui_kernel::{Callback, Element, element};
use i3tui_theme::Variant;

use crate::base::{Common, Reporter, Slot, common_options};
use crate::card::Border;
use i3tui_kernel::KeyAction;

/// Sections stacked in one border, each a shaded title row you open and
/// close.
#[derive(Clone)]
pub struct Accordion {
    titles: Vec<String>,
    bodies: Vec<Element>,
    open: usize,
    always_open: bool,
    border: Border,
    variant: Variant,
    on_change: Option<Callback<(usize, bool)>>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    titles: Vec<String>,
    bodies: Slot,
    open: usize,
    always_open: bool,
    border: Border,
    variant: Variant,
    on_change: Option<Callback<(usize, bool)>>,
    report: Reporter,
}

impl Default for Accordion {
    fn default() -> Self {
        Self::new()
    }
}

impl Accordion {
    /// The keys it takes, as help lists them.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the title below"),
        KeyAction::new("prev", &["k", "Up"], "the title above"),
        KeyAction::new("first", &["Home"], "the first title"),
        KeyAction::new("last", &["End", "G"], "the last title"),
        KeyAction::new("toggle", &["Enter", "Space"], "open or close it"),
    ];

    /// No sections yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            titles: Vec::new(),
            bodies: Vec::new(),
            open: 0,
            always_open: false,
            border: Border::Auto,
            variant: Variant::Primary,
            on_change: None,
            common: Common::default(),
        }
    }

    /// Adds a section.
    #[must_use]
    pub fn item(mut self, title: impl Into<String>, content: impl Into<Element>) -> Self {
        self.titles.push(title.into());
        self.bodies.push(content.into());
        self
    }

    /// The section open at first, and whenever you change it. 0 by default.
    #[must_use]
    pub fn open(mut self, i: usize) -> Self {
        self.open = i;
        self
    }

    /// Lets several sections stay open at once. Off by default.
    #[must_use]
    pub fn always_open(mut self, always: bool) -> Self {
        self.always_open = always;
        self
    }

    /// No border, the titles edge to edge. The same as
    /// `.border(Border::None)`.
    #[must_use]
    pub fn flush(mut self, flush: bool) -> Self {
        self.border = if flush { Border::None } else { Border::Auto };
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.border = border;
        self
    }

    /// The open section's title colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    /// Called with a section's index and whether it's open now. Opening
    /// one says the one it closes closed first.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(usize, bool) + 'static) -> Self {
        self.on_change = Some(Callback::new(move |(i, open)| f(i, open)));
        self
    }

    common_options!();
}

impl From<Accordion> for Element {
    fn from(a: Accordion) -> Self {
        let props = Props {
            titles: a.titles,
            bodies: Slot::new(a.bodies),
            open: a.open,
            always_open: a.always_open,
            border: a.border,
            variant: a.variant,
            on_change: a.on_change,
            report: a.common.reporter(),
        };
        a.common.apply(element(imp::Accordion, props))
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyEvent, Scroll};

    use super::Props;
    use crate::base::{Column, Flow, Grow, Skin, Strip, bold, clicked, fire, is_press, line_step};
    use crate::card::Card;

    pub(super) struct Accordion;

    impl Component for Accordion {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Accordion::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let n = p.titles.len();
            let first = |open: usize| (0..n).map(|i| i == open).collect::<Vec<bool>>();
            let opened = cx.use_state(|| first(p.open));
            let seen = cx.use_ref(|| p.open);
            if *seen.borrow() != p.open {
                *seen.borrow_mut() = p.open;
                let open = p.open;
                opened.update(|o| {
                    o.resize(n, false);
                    if !p.always_open {
                        o.fill(false);
                    }
                    if let Some(b) = o.get_mut(open) {
                        *b = true;
                    }
                });
            }
            let cursor = cx.use_state(|| p.open);
            let at = cursor.get().min(n.saturating_sub(1));
            let mut is_open = opened.get();
            is_open.resize(n, false);
            let always = p.always_open;
            let change = p.on_change.clone();
            let sender = p.report.sender(cx);
            let toggle = move |i: usize| {
                let mut now = opened.get();
                now.resize(n, false);
                let open = !now[i];
                // The sections opening this one closes, each said closed
                // first, so the events tell which are open.
                let closed: Vec<usize> = if always || !open {
                    Vec::new()
                } else {
                    (0..n).filter(|j| *j != i && now[*j]).collect()
                };
                if !always {
                    now.fill(false);
                }
                now[i] = open;
                opened.set(now);
                cursor.set(i);
                for j in closed {
                    fire(change.as_ref(), (j, false));
                    sender.send("change", serde_json::json!({ "item": j, "open": false }));
                }
                fire(change.as_ref(), (i, open));
                sender.send("change", serde_json::json!({ "item": i, "open": open }));
            };
            let shade = if skin.look.plain {
                ratatui_core::style::Style::new()
            } else {
                skin.block(skin.shade())
            };
            let mut rows: Vec<Element> = Vec::new();
            for (i, (title, body)) in p.titles.iter().zip(p.bodies.iter()).enumerate() {
                let open = is_open[i];
                let style = if open {
                    shade.patch(skin.ink(skin.variant(p.variant))).patch(bold())
                } else {
                    shade.patch(skin.text())
                };
                let mark = if open { "▾" } else { "▸" };
                let mut strip = Strip::new()
                    .seg(format!(" {mark} "), style)
                    .fit(title.clone(), style)
                    .ground(shade);
                if i == at {
                    strip = strip.focus(skin.cursor());
                }
                let toggle = toggle.clone();
                rows.push(clicked(strip.into(), move || toggle(i)));
                if open {
                    let section = Flow::row(1).of([
                        Strip::new().into(),
                        body.scroll(Scroll::Vertical).hint(Grow),
                    ]);
                    // One open section takes the rows the titles leave.
                    rows.push(if always { section } else { section.hint(Grow) });
                }
            }
            let list = Column::of(rows)
                .focusable(n > 0)
                .on_key(move |key: &KeyEvent| {
                    if let Some(s) = line_step(key) {
                        cursor.set(s.from(at, n));
                        Handled::Yes
                    } else if is_press(key) && n > 0 {
                        toggle(at);
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                });
            Card::new()
                .border(p.border)
                .padding(0, 0)
                .child(list)
                .into()
        }
    }
}
