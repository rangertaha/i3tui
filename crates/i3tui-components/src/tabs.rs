//! Nav and tabs: a row of tabs that switches what's shown below it. See
//! docs/components/nav-tabs.md.

use i3tui_kernel::{Callback, Children, Element, Layout, Limits, Size, element};
use i3tui_theme::Variant;
use ratatui_core::layout::Rect;

use crate::base::{Common, Slot, common_options};
use i3tui_kernel::KeyAction;

/// How the tab row looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabStyle {
    /// The row on a shaded bar, the selected tab a block of colour.
    #[default]
    Tabs,
    /// Every tab its own block, the selected one coloured.
    Pills,
    /// The selected tab bold with a line of `▔` under it.
    Underline,
    /// A thin line under the whole row, the selected tab's part of it
    /// heavy and coloured and its label bold.
    Rule,
}

/// A row of tabs over the content of the selected one.
#[derive(Clone, Default)]
pub struct Tabs {
    labels: Vec<String>,
    bodies: Vec<Element>,
    row: RowProps,
    vertical: bool,
    keep_alive: bool,
    common: Common,
}

/// What the tab row needs, for `Tabs` and `Nav` alike.
#[derive(Clone, PartialEq)]
struct RowProps {
    selected: usize,
    style: TabStyle,
    variant: Variant,
    on_change: Option<Callback<usize>>,
    /// Switched by its owner's keys, so the row never takes focus.
    steered: bool,
    /// Shows each tab's number and the keys that switch them.
    numbered: bool,
}

impl Default for RowProps {
    fn default() -> Self {
        Self {
            selected: 0,
            style: TabStyle::Tabs,
            variant: Variant::Primary,
            on_change: None,
            steered: false,
            numbered: true,
        }
    }
}

#[derive(Clone, PartialEq)]
struct TabsProps {
    labels: Vec<String>,
    bodies: Slot,
    row: RowProps,
    vertical: bool,
    keep_alive: bool,
}

/// The options both share.
macro_rules! row_options {
    () => {
        /// The tab shown at first, and whenever you change it. 0 by default.
        #[must_use]
        pub fn selected(mut self, i: usize) -> Self {
            self.row.selected = i;
            self
        }

        /// How the row looks. `Tabs` by default.
        #[must_use]
        pub fn style(mut self, style: TabStyle) -> Self {
            self.row.style = style;
            self
        }

        /// The selected tab's colour. Primary by default.
        #[must_use]
        pub fn variant(mut self, variant: Variant) -> Self {
            self.row.variant = variant;
            self
        }

        /// Whether each of the first nine tabs shows its number from `Lg`
        /// up, and the row the keys that switch them at its right from
        /// `Md` up, while they work. On by default. The keys work the
        /// same without.
        #[must_use]
        pub fn numbered(mut self, numbered: bool) -> Self {
            self.row.numbered = numbered;
            self
        }

        /// Called with a tab's index when it's chosen.
        #[must_use]
        pub fn on_change(mut self, f: impl Fn(usize) + 'static) -> Self {
            self.row.on_change = Some(Callback::new(f));
            self
        }
    };
}

impl Tabs {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("prev", &["h", "Left"], "the tab before, tabs in a row"),
        KeyAction::new("next", &["l", "Right"], "the tab after, tabs in a row"),
        KeyAction::new("up", &["k", "Up"], "the tab above, tabs down the side"),
        KeyAction::new("down", &["j", "Down"], "the tab below, tabs down the side"),
        KeyAction::new("first", &["Home"], "the first tab"),
        KeyAction::new("last", &["End", "G"], "the last tab"),
        KeyAction::new(
            "next-tab",
            &["Ctrl-PageDown", "g t", "]"],
            "the next tab, from inside it",
        ),
        KeyAction::new(
            "prev-tab",
            &["Ctrl-PageUp", "g T", "["],
            "the tab before, from inside it",
        ),
        KeyAction::new("pick", &["1-9"], "the tab at that place"),
    ];

    /// No tabs yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            keep_alive: true,
            ..Self::default()
        }
    }

    /// Adds a tab and what it shows.
    #[must_use]
    pub fn tab(mut self, label: impl Into<String>, content: impl Into<Element>) -> Self {
        self.labels.push(label.into());
        self.bodies.push(content.into());
        self
    }

    /// Switched only by `selected` and clicks, its owner's keys moving it,
    /// so the row never takes focus away from the owner. A menu's tabs.
    #[must_use]
    pub(crate) fn steered(mut self) -> Self {
        self.row.steered = true;
        self
    }

    /// Tabs down the left from `Sm` up. Off by default.
    #[must_use]
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Hidden tabs keep their state. On by default; off, a tab's content
    /// mounts again each time it's shown.
    #[must_use]
    pub fn keep_alive(mut self, keep: bool) -> Self {
        self.keep_alive = keep;
        self
    }

    row_options!();
    common_options!();
}

impl From<Tabs> for Element {
    fn from(tabs: Tabs) -> Self {
        let props = TabsProps {
            labels: tabs.labels,
            bodies: Slot::new(tabs.bodies),
            row: tabs.row,
            vertical: tabs.vertical,
            keep_alive: tabs.keep_alive,
        };
        tabs.common.apply(element(imp::Tabs, props))
    }
}

/// The tab row alone, for when you show the content yourself.
#[derive(Clone)]
pub struct Nav {
    labels: Vec<String>,
    row: RowProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct NavProps {
    labels: Vec<String>,
    row: RowProps,
}

impl Nav {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("prev", &["h", "Left"], "the tab before, tabs in a row"),
        KeyAction::new("next", &["l", "Right"], "the tab after, tabs in a row"),
        KeyAction::new("up", &["k", "Up"], "the tab above, tabs down the side"),
        KeyAction::new("down", &["j", "Down"], "the tab below, tabs down the side"),
        KeyAction::new("first", &["Home"], "the first tab"),
        KeyAction::new("last", &["End", "G"], "the last tab"),
        KeyAction::new(
            "next-tab",
            &["Ctrl-PageDown", "g t", "]"],
            "the next tab, from inside it",
        ),
        KeyAction::new(
            "prev-tab",
            &["Ctrl-PageUp", "g T", "["],
            "the tab before, from inside it",
        ),
        KeyAction::new("pick", &["1-9"], "the tab at that place"),
    ];

    /// One tab per label.
    #[must_use]
    pub fn new(labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            labels: labels.into_iter().map(Into::into).collect(),
            row: RowProps::default(),
            common: Common::default(),
        }
    }

    row_options!();
    common_options!();
}

impl From<Nav> for Element {
    fn from(nav: Nav) -> Self {
        let props = NavProps {
            labels: nav.labels,
            row: nav.row,
        };
        nav.common.apply(element(imp::Nav, props))
    }
}

/// What a child of the tab row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Bar,
    Tab(usize),
    Under,
    Rule,
    Prev,
    Next,
    Keys,
}

/// Places the tabs on the first row, scrolled so the selected one shows
/// with `‹ ›` at the ends when they don't all fit, and the line under
/// the selected tab on the second row.
struct RowLayout {
    at: usize,
    gap: u16,
}

impl RowLayout {
    fn width(children: &mut Children<'_>, i: usize) -> u16 {
        let limits = Limits {
            min: Size::default(),
            max: Size {
                width: u16::MAX,
                height: 1,
            },
        };
        children.measure(i, limits).width
    }

    /// Each tab's child and width, in order.
    fn tabs(children: &mut Children<'_>) -> Vec<(usize, u16)> {
        let mut tabs: Vec<(usize, usize, u16)> = Vec::new();
        for i in 0..children.len() {
            if let Some(Part::Tab(n)) = children.hint::<Part>(i).copied() {
                tabs.push((n, i, Self::width(children, i)));
            }
        }
        tabs.sort_by_key(|(n, _, _)| *n);
        tabs.into_iter().map(|(_, i, w)| (i, w)).collect()
    }

    fn total(&self, tabs: &[(usize, u16)]) -> u16 {
        let gaps = u16::try_from(tabs.len().saturating_sub(1)).unwrap_or(0);
        tabs.iter()
            .fold(0u16, |sum, (_, w)| sum.saturating_add(*w))
            .saturating_add(self.gap.saturating_mul(gaps))
    }
}

impl Layout for RowLayout {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let tabs = Self::tabs(children);
        limits.clamp(Size {
            width: self.total(&tabs),
            height: 2,
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let tabs = Self::tabs(children);
        let keys = (0..children.len()).find(|i| children.hint::<Part>(*i) == Some(&Part::Keys));
        let keys_w = keys.map_or(0, |i| Self::width(children, i));
        let total = self.total(&tabs);
        let show_keys = keys_w > 0 && total.saturating_add(keys_w + 2) <= area.width;
        let mut room = if show_keys {
            area.width - keys_w - 2
        } else {
            area.width
        };
        let over = total > room;
        // `‹ ` and ` ›` take two cells each.
        let start = if over { area.x + 2 } else { area.x };
        if over {
            room = room.saturating_sub(4);
        }
        let at = self.at.min(tabs.len().saturating_sub(1));
        // The first tab shown: as far left as keeps the selected one whole.
        let mut first = at;
        let mut used = tabs.get(at).map_or(0, |t| t.1);
        while first > 0 && used + self.gap + tabs[first - 1].1 <= room {
            first -= 1;
            used += self.gap + tabs[first].1;
        }
        let end = start + room;
        let mut rects = vec![Rect::ZERO; children.len()];
        let mut x = start;
        let mut chosen = Rect::ZERO;
        for (n, (i, w)) in tabs.iter().enumerate() {
            if n < first || x >= end {
                continue;
            }
            let rect = Rect::new(x, area.y, (*w).min(end - x), 1.min(area.height));
            if n == at {
                chosen = rect;
            }
            rects[*i] = rect;
            x = x.saturating_add(*w).saturating_add(self.gap);
        }
        for (i, rect) in rects.iter_mut().enumerate() {
            match children.hint::<Part>(i).copied() {
                Some(Part::Bar) => {
                    *rect = Rect::new(area.x, area.y, area.width, 1.min(area.height));
                }
                Some(Part::Rule) if area.height > 1 => {
                    *rect = Rect::new(area.x, area.y + 1, area.width, 1);
                }
                Some(Part::Under) if area.height > 1 && !chosen.is_empty() => {
                    *rect = Rect::new(chosen.x, area.y + 1, chosen.width, 1);
                }
                Some(Part::Prev) if over => *rect = Rect::new(area.x, area.y, 1, 1),
                Some(Part::Next) if over => *rect = Rect::new(end + 1, area.y, 1, 1),
                Some(Part::Keys) if show_keys => {
                    *rect = Rect::new(area.right() - keys_w, area.y, keys_w, 1);
                }
                _ => {}
            }
        }
        out.extend(rects);
    }
}

mod imp {
    use i3tui_kernel::{
        Callback, Canvas, Component, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, Limits,
        Mods, Size, Stack, TabMove, leaf,
    };
    use i3tui_layout::Breakpoint;
    use ratatui_core::style::Style;

    use super::{NavProps, Part, RowLayout, RowProps, TabStyle, TabsProps};
    use crate::base::{
        Column, Fill, Flow, Grow, HLine, Skin, Strip, VLine, bold, clicked, fire, focus_style, step,
    };

    /// The tab row, two rows tall: the tabs, then the line under the
    /// selected one or a blank.
    #[allow(clippy::too_many_lines)]
    fn row(
        skin: &Skin,
        labels: &[String],
        at: usize,
        p: &RowProps,
        pick: &Callback<usize>,
        inside: bool,
    ) -> Element {
        let numbers = p.numbered && skin.bp >= Breakpoint::Lg;
        let chosen = if skin.look.plain {
            focus_style().patch(bold())
        } else {
            skin.block(skin.variant(p.variant)).patch(bold())
        };
        let mut stack = Stack::new();
        if p.style == TabStyle::Tabs && !skin.look.plain {
            stack = stack.child(Element::from(Fill(skin.block(skin.shade()))).hint(Part::Bar));
        }
        let mut under = 0;
        for (i, label) in labels.iter().enumerate() {
            let label = if numbers && i < 9 {
                format!("{} {label}", i + 1)
            } else {
                label.clone()
            };
            let on = i == at;
            let (text, style) = match p.style {
                TabStyle::Tabs => (format!(" {label} "), if on { chosen } else { skin.muted() }),
                TabStyle::Pills => (
                    format!(" {label} "),
                    if on {
                        chosen
                    } else if skin.look.plain {
                        skin.muted()
                    } else {
                        skin.block(skin.shade())
                    },
                ),
                TabStyle::Underline | TabStyle::Rule => {
                    let style = if on {
                        skin.ink(skin.variant(p.variant)).patch(bold())
                    } else {
                        skin.muted()
                    };
                    (label, style)
                }
            };
            if on {
                under = i3tui_text::cells::width(&text).get();
            }
            let mut strip = Strip::new().seg(text, style);
            if on {
                strip = strip.focus(focus_style());
            }
            let pick = pick.clone();
            stack = stack.child(clicked(strip.into(), move || pick.call(i)).hint(Part::Tab(i)));
        }
        if p.style == TabStyle::Rule {
            stack = stack.child(
                Element::from(HLine(skin.ink(skin.role(i3tui_theme::Role::Unfocused))))
                    .hint(Part::Rule),
            );
            let line = "━".repeat(usize::from(under));
            let style = skin.ink(skin.variant(p.variant));
            stack = stack.child(Element::from(Strip::new().seg(line, style)).hint(Part::Under));
        }
        if p.style == TabStyle::Underline {
            let line = "▔".repeat(usize::from(under));
            let style = skin.ink(skin.variant(p.variant));
            stack = stack.child(Element::from(Strip::new().seg(line, style)).hint(Part::Under));
        }
        let n = labels.len();
        let (back, on) = (at.saturating_sub(1), (at + 1).min(n.saturating_sub(1)));
        let prev = pick.clone();
        stack = stack.child(
            clicked(Strip::new().seg("‹", skin.muted()).into(), move || {
                prev.call(back);
            })
            .hint(Part::Prev),
        );
        let next = pick.clone();
        stack = stack.child(
            clicked(Strip::new().seg("›", skin.muted()).into(), move || {
                next.call(on);
            })
            .hint(Part::Next),
        );
        if p.numbered && n > 1 && skin.bp >= Breakpoint::Md {
            let keys = KeysHint {
                inside,
                style: skin.muted(),
            };
            stack = stack.child(leaf(keys).hint(Part::Keys));
        }
        let gap = match p.style {
            TabStyle::Tabs => 0,
            TabStyle::Pills => 1,
            TabStyle::Underline | TabStyle::Rule => 2,
        };
        let pick = pick.clone();
        Element::from(stack)
            .layout(RowLayout { at, gap })
            .focusable(n > 0 && !p.steered)
            .on_key(move |key: &KeyEvent| {
                if let KeyCode::Char(c @ '1'..='9') = key.code
                    && key.mods.is_empty()
                {
                    let i = usize::from(c as u8 - b'1');
                    if i < n {
                        pick.call(i);
                    }
                    return Handled::Yes;
                }
                match step(key)
                    .map(|s| s.from(at, n))
                    .or_else(|| paged(key, at, n))
                {
                    Some(i) => {
                        pick.call(i);
                        Handled::Yes
                    }
                    None => Handled::No,
                }
            })
    }

    /// The keys that switch the tabs, each shown only while it works:
    /// `gt` with the focus in the tabs, the digits with it on the row.
    #[derive(Clone, PartialEq)]
    struct KeysHint {
        inside: bool,
        style: Style,
    }

    impl Draw for KeysHint {
        fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
            let text = match (self.inside, cx.focused()) {
                (true, true) => "gt  1…9 ",
                (true, false) => "     gt ",
                (false, true) => "    1…9 ",
                (false, false) => return,
            };
            Strip::new().seg(text, self.style).draw(c, cx);
        }

        fn measure(&self, limits: Limits) -> Size {
            limits.clamp(Size {
                width: 8,
                height: 1,
            })
        }
    }

    /// The tab `Ctrl-PageDown` or `Ctrl-PageUp` goes to.
    fn paged(key: &KeyEvent, at: usize, n: usize) -> Option<usize> {
        match key.code {
            KeyCode::PageDown if key.mods == Mods::CTRL => TabMove::Next(1).from(at, n),
            KeyCode::PageUp if key.mods == Mods::CTRL => TabMove::Prev(1).from(at, n),
            _ => None,
        }
    }

    /// `el`, its tabs switched by the kernel's `gt`, `gT`, `[` and `]`
    /// from anywhere inside it.
    fn switched(el: Element, at: usize, n: usize, pick: &Callback<usize>) -> Element {
        let pick = pick.clone();
        el.on(move |to: &TabMove| {
            if let Some(i) = to.from(at, n) {
                pick.call(i);
            }
            Handled::Yes
        })
    }

    /// The tabs down the left, padded to the widest.
    fn column(
        skin: &Skin,
        labels: &[String],
        at: usize,
        p: &RowProps,
        pick: &Callback<usize>,
    ) -> Element {
        let wide = labels
            .iter()
            .map(|l| i3tui_text::cells::width(l).get())
            .max()
            .unwrap_or(0);
        let chosen = if skin.look.plain {
            focus_style().patch(bold())
        } else {
            skin.block(skin.variant(p.variant)).patch(bold())
        };
        let rest = if skin.look.plain {
            skin.muted()
        } else {
            skin.muted().bg(skin.shade())
        };
        let n = labels.len();
        let tabs = labels.iter().enumerate().map(|(i, label)| {
            let pad = usize::from(wide - i3tui_text::cells::width(label).get() + 2);
            let text = format!(" {label}{}", " ".repeat(pad));
            let mut strip = Strip::new().seg(text, if i == at { chosen } else { rest });
            if i == at {
                strip = strip.focus(focus_style());
            }
            let pick = pick.clone();
            clicked(strip.into(), move || pick.call(i))
        });
        let pick = pick.clone();
        Column::of(tabs)
            .focusable(n > 0 && !p.steered)
            .on_key(move |key: &KeyEvent| {
                let to = match key.code {
                    KeyCode::Char(c @ '1'..='9') if key.mods.is_empty() => {
                        Some(usize::from(c as u8 - b'1')).filter(|i| *i < n)
                    }
                    _ => crate::base::line_step(key).map(|s| s.from(at, n)),
                };
                match to {
                    Some(i) => {
                        pick.call(i);
                        Handled::Yes
                    }
                    None => Handled::No,
                }
            })
    }

    /// The selected tab, the state behind it and how a tab is picked.
    fn picker(cx: &mut Cx, n: usize, p: &RowProps) -> (usize, Callback<usize>) {
        let state = crate::base::use_follow_remote(cx, &p.selected, crate::base::remote_index);
        let at = state.get().min(n.saturating_sub(1));
        let change = p.on_change.clone();
        let pick = Callback::new(move |i: usize| {
            if i != state.get() {
                state.set(i);
                fire(change.as_ref(), i);
            }
        });
        (at, pick)
    }

    pub(super) struct Tabs;

    /// The widest the tabs grow down the side.
    const SIDE: u16 = 24;

    impl Component for Tabs {
        type Props = TabsProps;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Tabs::KEYS;

        fn render(&self, cx: &mut Cx, p: &TabsProps) -> Element {
            let skin = Skin::of(cx);
            let n = p.labels.len();
            let (at, pick) = picker(cx, n, &p.row);
            let inside = cx.use_tab_keys() && cx.use_focus().shown();
            let mut content = Stack::new();
            for (i, body) in p.bodies.iter().enumerate() {
                if p.keep_alive {
                    content = content.child(body.key(i).hidden(i != at));
                } else if i == at {
                    content = content.child(body.key(i));
                }
            }
            // Keyed, so a resize that moves the tabs to the side or back
            // keeps what's in the tab, and the focus in it.
            let content = Element::from(content).key("content");
            let side = p.vertical && skin.bp >= Breakpoint::Sm;
            let el = if side {
                let line = VLine(skin.ink(skin.role(i3tui_theme::Role::Unfocused)));
                // Capped, so a long label leaves the tab's content room.
                let tabs = crate::base::Cap::of(SIDE, column(&skin, &p.labels, at, &p.row, &pick));
                Flow::row(1).of([
                    tabs.key("tabs"),
                    Element::from(line).key("line"),
                    content.hint(Grow),
                ])
            } else {
                Column::of([
                    row(&skin, &p.labels, at, &p.row, &pick, inside).key("tabs"),
                    content.hint(Grow),
                ])
            };
            let paging = pick.clone();
            let el = el.on_key(move |key: &KeyEvent| match paged(key, at, n) {
                Some(i) => {
                    paging.call(i);
                    Handled::Yes
                }
                None => Handled::No,
            });
            switched(el, at, n, &pick)
        }
    }

    pub(super) struct Nav;

    impl Component for Nav {
        type Props = NavProps;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Nav::KEYS;

        fn render(&self, cx: &mut Cx, p: &NavProps) -> Element {
            let skin = Skin::of(cx);
            let (at, pick) = picker(cx, p.labels.len(), &p.row);
            let inside = cx.use_tab_keys() && cx.use_focus().shown();
            let row = row(&skin, &p.labels, at, &p.row, &pick, inside);
            switched(row, at, p.labels.len(), &pick)
        }
    }
}
