//! Footer: the bar along the bottom of an app or a card. See
//! docs/components/footer.md.

use i3tui_kernel::{Callback, Children, Element, KeyAction, Layout, Limits, Size, element};
use i3tui_theme::Variant;
use ratatui_core::layout::Rect;

use crate::base::{Common, Reporter, Slot, common_options};

/// Cells between the sides, and between the parts of one side.
const GAP: u16 = 2;

/// Text and links at the left, the centre and the right of one shaded
/// row, the keys that matter with what they do, and a small line under
/// it, a copyright say. The counterpart of [`Navbar`](crate::Navbar).
/// When the row is short the right gives way first, then the centre;
/// the left always shows, its key hints dropped from the last.
///
/// It can hold a line to type in, as nvim's command line: `:` opens it
/// from anywhere in the app, unless a focused input takes the `:` as
/// typing. Enter sends it, Esc clears and closes it, and focus goes back
/// where it was.
#[derive(Clone)]
pub struct Footer {
    props: Props,
    left: Vec<Element>,
    center: Vec<Element>,
    right: Vec<Element>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    left: Slot,
    center: Slot,
    right: Slot,
    hints: Vec<(String, String)>,
    small: Option<String>,
    variant: Option<Variant>,
    /// The mode it's in, at the far left, in its variant's colour.
    mode: Option<(String, Variant)>,
    /// Without a mode given, a badge that follows the key mode.
    badge: bool,
    cut: bool,
    /// A thin line on a row of its own above it.
    top: bool,
    line: Line,
    report: Reporter,
}

/// The line to type in, when the footer has one.
#[derive(Clone, Default, PartialEq)]
struct Line {
    /// On: something set it up.
    on: bool,
    /// Set from outside.
    value: Option<String>,
    /// The keys that open it; `:` when none were given.
    opens: Vec<char>,
    placeholder: String,
    on_change: Option<Callback<String>>,
    on_submit: Option<Callback<String>>,
    on_cancel: Option<Callback<()>>,
    /// The commands `:` offers as it's typed, each with what it does.
    commands: Vec<(String, String)>,
    /// The keys that do what a command does, by its name, shown beside it.
    keys: Vec<(String, String)>,
}

impl Line {
    /// The commands starting with the word after `:` in `text`, while
    /// that word is all that's typed.
    fn matching(&self, text: &str) -> Vec<(String, String)> {
        let Some(word) = text.strip_prefix(':') else {
            return Vec::new();
        };
        if word.contains(' ') {
            return Vec::new();
        }
        let word = word.to_lowercase();
        self.commands
            .iter()
            .filter(|(name, _)| name.to_lowercase().starts_with(&word) && *name != word)
            .cloned()
            .collect()
    }

    /// Whether `c` opens the line.
    fn opens(&self, c: char) -> bool {
        if self.opens.is_empty() {
            c == ':'
        } else {
            self.opens.contains(&c)
        }
    }
}

impl Default for Footer {
    fn default() -> Self {
        Self::new()
    }
}

impl Footer {
    /// What it does from the keyboard, and with which keys, once it has
    /// a line.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("open", &[":"], "open the line, wherever focus is"),
        KeyAction::new("submit", &["Enter"], "send the line and close it"),
        KeyAction::new("cancel", &["Esc"], "clear the line and close it"),
        KeyAction::new("next", &["Tab", "Down"], "the next command offered"),
        KeyAction::new("previous", &["Shift+Tab", "Up"], "the one before"),
    ];

    /// An empty bar.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                left: Slot::default(),
                center: Slot::default(),
                right: Slot::default(),
                hints: Vec::new(),
                small: None,
                mode: None,
                badge: false,
                variant: None,
                cut: false,
                top: false,
                line: Line::default(),
                report: Reporter::default(),
            },
            left: Vec::new(),
            center: Vec::new(),
            right: Vec::new(),
            common: Common::default(),
        }
    }

    /// Content after the left's: a `Text`, a [`Link`](crate::Link), a
    /// badge.
    #[must_use]
    pub fn left(mut self, part: impl Into<Element>) -> Self {
        self.left.push(part.into());
        self
    }

    /// Content after the centre's, the whole of it centred on the row.
    #[must_use]
    pub fn center(mut self, part: impl Into<Element>) -> Self {
        self.center.push(part.into());
        self
    }

    /// Content after the right's, the last of it at the right edge.
    #[must_use]
    pub fn right(mut self, part: impl Into<Element>) -> Self {
        self.right.push(part.into());
        self
    }

    /// A key and what it does, after the left's content: the key bold in
    /// the accent, what it does muted, as the tiling's hints are.
    #[must_use]
    pub fn hint(mut self, key: impl Into<String>, does: impl Into<String>) -> Self {
        self.props.hints.push((key.into(), does.into()));
        self
    }

    /// A small muted line under the bar, centred: a copyright, a version.
    #[must_use]
    pub fn small(mut self, text: impl Into<String>) -> Self {
        self.props.small = Some(text.into());
        self
    }

    /// The bar's ground: `Light` or `Dark`. The theme's bar colour by
    /// default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = Some(variant);
        self
    }

    /// Cuts its top right and bottom left corners off on a diagonal, as
    /// a tab of a ship's console is. Off by default.
    #[must_use]
    pub const fn cut_corners(mut self, on: bool) -> Self {
        self.props.cut = on;
        self
    }

    /// The mode the app is in, `N` or `V` say, at the far left on its
    /// variant's colour. Empty shows none.
    #[must_use]
    pub fn mode(mut self, mode: impl Into<String>, variant: Variant) -> Self {
        let mode = mode.into();
        self.props.mode = (!mode.trim().is_empty()).then_some((mode, variant));
        self
    }

    /// What keys mean now, at the far left: the key mode's letter, `N`,
    /// `V`, `I`, `C` or `R`, each on its own colour, following the mode by
    /// itself. A mode given with [`Self::mode`] shows in its place. Off by
    /// default.
    #[must_use]
    pub const fn mode_badge(mut self, on: bool) -> Self {
        self.props.badge = on;
        self
    }

    /// A thin line along its top, in the theme's glow lifted toward
    /// white. The footer reaches one row up and underlines what's drawn
    /// there, text and all, so place it over the last row of what's
    /// above: the bar stays one row. Off by default.
    #[must_use]
    pub const fn border_top(mut self, on: bool) -> Self {
        self.props.top = on;
        self
    }

    /// What the line holds, set from outside: `""` clears it after a
    /// command ran. Gives the footer a line.
    #[must_use]
    pub fn value(mut self, text: impl Into<String>) -> Self {
        self.props.line.on = true;
        self.props.line.value = Some(text.into());
        self
    }

    /// Shown, muted, while the line is empty. Gives the footer a line.
    #[must_use]
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.props.line.on = true;
        self.props.line.placeholder = text.into();
        self
    }

    /// A key that opens the line from anywhere in the app, typed into
    /// it as its first character: `/` for a search say. Once any is
    /// given, `:` opens it only if given too. Gives the footer a line.
    #[must_use]
    pub fn open_on(mut self, key: char) -> Self {
        self.props.line.on = true;
        self.props.line.opens.push(key);
        self
    }

    /// Called with the line as it changes, the key that opened it first.
    /// Gives the footer a line.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.line.on = true;
        self.props.line.on_change = Some(Callback::new(f));
        self
    }

    /// Called with the line on Enter, as it closes. Gives the footer a
    /// line.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.line.on = true;
        self.props.line.on_submit = Some(Callback::new(f));
        self
    }

    /// Called when Esc, or rubbing out its last character, closes the
    /// line unsent. Gives the footer a line.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.props.line.on = true;
        self.props.line.on_cancel = Some(Callback::new(move |()| f()));
        self
    }

    /// A command `:` offers, and what it does: typing `:fe` lists those
    /// starting `fe` in a small box over the line, Tab or the arrows
    /// putting each in the line in turn. Gives the footer a line.
    #[must_use]
    pub fn command(mut self, name: impl Into<String>, does: impl Into<String>) -> Self {
        self.props.line.on = true;
        self.props.line.commands.push((name.into(), does.into()));
        self
    }

    /// A command `:` offers, as [`Self::command`], with the keys that do
    /// the same, shown at the right of its row: `"gt"`, `"Space z"`.
    #[must_use]
    pub fn command_keys(
        mut self,
        name: impl Into<String>,
        does: impl Into<String>,
        keys: impl Into<String>,
    ) -> Self {
        let name = name.into();
        self.props.line.keys.push((name.clone(), keys.into()));
        self.command(name, does)
    }

    common_options!();
}

impl From<Footer> for Element {
    fn from(mut footer: Footer) -> Self {
        footer.props.report = footer.common.reporter();
        footer.props.left = Slot::new(footer.left);
        footer.props.center = Slot::new(footer.center);
        footer.props.right = Slot::new(footer.right);
        footer.common.apply(element(imp::Footer, footer.props))
    }
}

/// The ground over the whole rect, then the left, the centre and the
/// right on the first row, and the small line, if any, on the second.
/// A side that doesn't fit gets no room, so Tab passes its links.
struct Sides {
    small: bool,
    /// A row above for the top line, the rest under it.
    top: bool,
    /// The left takes the row up to the next side shown, for its line.
    fill: bool,
}

/// Where each side goes on a row `room` cells wide, given how wide each
/// is: `(x, width)`, `None` for one given way.
/// With `fill` the left takes what's free up to the next side shown.
fn place(room: u16, left: u16, center: u16, right: u16, fill: bool) -> [Option<(u16, u16)>; 3] {
    let gap = |a: u16, b: u16| if a > 0 && b > 0 { GAP } else { 0 };
    let all = left
        .saturating_add(center)
        .saturating_add(right)
        .saturating_add(gap(left, center.max(right)))
        .saturating_add(gap(center, right));
    let show_right = right > 0 && all <= room;
    let right_x = room.saturating_sub(right);
    let before_right = if show_right {
        right_x.saturating_sub(gap(center.max(left), right))
    } else {
        room
    };
    let after_left = left.saturating_add(gap(left, center));
    let show_center = center > 0 && after_left.saturating_add(center) <= before_right;
    let center_at = show_center.then(|| {
        let ideal = room.saturating_sub(center) / 2;
        let last = before_right.saturating_sub(center);
        (ideal.max(after_left).min(last), center)
    });
    let left_wide = match (center_at, show_right) {
        (None, false) => room,
        _ if !fill => left,
        (Some((x, _)), _) => x.saturating_sub(gap(left, center)).max(left),
        (None, true) => before_right.max(left),
    };
    [
        Some((0, left_wide.min(room))),
        center_at,
        show_right.then_some((right_x, right)),
    ]
}

impl Layout for Sides {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 1 + u16::from(self.small) + u16::from(self.top),
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(area);
        let top = u16::from(self.top && area.height > 0);
        let area = Rect {
            y: area.y + top,
            height: area.height - top,
            ..area
        };
        // A cell clear at each end, as the navbar keeps.
        let pad = u16::from(area.width > 2);
        let room = area.width.saturating_sub(pad * 2);
        let limits = Limits {
            min: Size::default(),
            max: Size {
                width: room,
                height: 1,
            },
        };
        let mut wide = |i: usize| children.measure(i, limits).width;
        let (left, center, right) = (wide(1), wide(2), wide(3));
        for at in place(room, left, center, right, self.fill) {
            out.push(match at {
                Some((x, width)) => Rect::new(area.x + pad + x, area.y, width, area.height.min(1)),
                None => Rect::new(area.x, area.y, 0, 0),
            });
        }
        if self.small {
            let below = area.height.saturating_sub(1).min(1);
            out.push(Rect::new(area.x, area.y + 1, area.width, below));
        }
    }
}

mod imp {
    use i3tui_kernel::{
        Canvas, Component, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, KeyMode, Limits,
        Mods, PartId, Size, Stack, leaf,
    };
    use i3tui_text::Editor;
    use i3tui_text::cells::CellStr;
    use i3tui_theme::{Role, Variant};
    use ratatui_core::style::Style;

    use super::{GAP, Line, Props, Sides};
    use crate::base::{Align, Flow, Grow, Shared, Skin, Strip, bold, fire};
    use crate::field::{TextLine, is_plain, press};
    use crate::layer::{Anchor, Floating, Place, Placement, Want, Z, panel, use_layer};

    /// Where the line is drawn, for the commands' box over it.
    const LINE: PartId = PartId::named("line");

    /// What `:` offers now: those matching what was typed, and the one
    /// Tab put in the line.
    #[derive(Clone, Default, PartialEq)]
    struct Offer {
        typed: String,
        at: Option<usize>,
    }

    pub(super) struct Footer;

    /// The character `key` types, when it's one with no modifier but
    /// Shift.
    fn typed(key: &KeyEvent) -> Option<char> {
        match key.code {
            KeyCode::Char(c) if key.mods.is_empty() || key.mods == Mods::SHIFT => Some(c),
            _ => None,
        }
    }

    /// The line's editor, set from outside: each new value shows.
    fn editor(cx: &mut Cx, l: &Line) -> i3tui_kernel::Ref<Editor> {
        let ed = cx.use_ref(|| Editor::line(l.value.as_deref().unwrap_or("")));
        let seen = cx.use_ref(|| l.value.clone());
        if *seen.borrow() != l.value {
            l.value.clone_into(&mut seen.borrow_mut());
            if let Some(value) = &l.value
                && ed.borrow().text() != *value
            {
                ed.borrow_mut().set_text(value);
            }
        }
        ed
    }

    /// The line to type in, and what opens it from anywhere in the app,
    /// as the footer's root takes it.
    fn line(cx: &mut Cx, p: &Props, skin: &Skin, ground: Style) -> (Element, Opener) {
        let l: &Line = &p.line;
        let open = cx.use_state(|| false);
        let ed = editor(cx, l);
        let tick = cx.use_state(|| 0u64);
        let offer = cx.use_state(Offer::default);
        let layer = use_layer(cx);
        let line_at = cx.use_part(LINE);
        let left = cx
            .use_ref(Shared::<crate::reading::Scroll>::default)
            .borrow()
            .clone();
        let sender = p.report.sender(cx);
        let drawn = drawn(&ed.borrow(), l, skin, ground, left);
        // Tells what the line holds now.
        let changed = {
            let change = l.on_change.clone();
            let sender = sender.clone();
            move |text: String| {
                tick.update(|t| *t = t.wrapping_add(1));
                offer.set(Offer {
                    typed: text.clone(),
                    at: None,
                });
                sender.send("change", &text);
                fire(change.as_ref(), text);
            }
        };
        let close = {
            let cancel = l.on_cancel.clone();
            let sender = sender.clone();
            move || {
                open.set(false);
                sender.send("cancel", "esc");
                fire(cancel.as_ref(), ());
            }
        };
        let opener = opener(ed.clone(), open, l.clone(), changed.clone());
        let el: Element = drawn.into();
        let el = el.hint(Grow).key("line").part(LINE);
        if !open.get() {
            // A click opens it as it is.
            return (
                el.on_click(move |_| {
                    open.set(true);
                    Handled::Yes
                }),
                opener,
            );
        }
        let pasted_change = changed.clone();
        let shown = offer.get();
        let offered = l.matching(&shown.typed);
        let floats = if offered.is_empty() || line_at.width == 0 {
            layer.hide()
        } else {
            layer.show(
                Z::Panel,
                offered_box(skin, (&offered, &l.keys), shown.at, line_at),
            )
        };
        let on_key = line_keys(
            ed.clone(),
            open,
            l.on_submit.clone(),
            sender,
            changed,
            close,
        );
        let on_key = offer_keys(
            Cycle {
                ed: ed.clone(),
                offer,
                tick,
                offered,
                change: l.on_change.clone(),
            },
            on_key,
        );
        let on_paste = move |pasted: &str| {
            let before = ed.borrow().text();
            ed.borrow_mut().insert(pasted);
            let after = ed.borrow().text();
            if after != before {
                pasted_change(after);
            }
            Handled::Yes
        };
        let el = el
            .focusable(true)
            .typing(true)
            .key_mode(KeyMode::Command)
            .modal(true)
            .on_key(on_key)
            .on_paste(on_paste);
        let el = Element::from(Stack::new().child(el).child(floats)).hint(Grow);
        (el, opener)
    }

    /// A name and the text that goes with it.
    type Named = (String, String);

    /// The commands offered, in a box over the line where `:` was typed,
    /// as wide as they need.
    fn offered_box(
        skin: &Skin,
        (offered, keys): (&[Named], &[Named]),
        at: Option<usize>,
        line_at: ratatui_core::layout::Rect,
    ) -> Floating {
        let keys = offered
            .iter()
            .map(|(name, _)| {
                keys.iter()
                    .find(|(n, _)| n == name)
                    .map(|(_, k)| k.clone())
                    .unwrap_or_default()
            })
            .collect();
        let list = Offered {
            rows: offered.to_vec(),
            keys,
            at,
            name: skin.text().patch(bold()),
            does: skin.muted(),
            chosen: skin.cursor(),
        };
        let place = Place {
            anchor: Anchor::Beside(
                ratatui_core::layout::Rect {
                    width: 1,
                    ..line_at
                },
                Placement::Above,
            ),
            width: Want::Measure(60),
            height: Want::Measure(10),
        };
        Floating::new(panel(skin, skin.glow(), leaf(list)), place)
    }

    /// The commands offered, a row each: the name, then what it does.
    #[derive(Clone, PartialEq)]
    struct Offered {
        rows: Vec<(String, String)>,
        /// The keys for each row, or nothing.
        keys: Vec<String>,
        at: Option<usize>,
        name: Style,
        does: Style,
        chosen: Style,
    }

    impl Offered {
        /// How wide the names are, the widest of them.
        fn names(&self) -> u16 {
            self.rows
                .iter()
                .map(|(name, _)| CellStr::new(name).width().get())
                .max()
                .unwrap_or(0)
        }

        /// How wide the keys are, the widest of them.
        fn keys(&self) -> u16 {
            self.keys
                .iter()
                .map(|k| CellStr::new(k).width().get())
                .max()
                .unwrap_or(0)
        }
    }

    impl Draw for Offered {
        fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
            let area = c.area();
            let names = self.names();
            // Keeps the one picked in sight.
            let rows = usize::from(area.height);
            let first = self.at.map_or(0, |at| (at + 1).saturating_sub(rows));
            for (y, (i, (name, does))) in self
                .rows
                .iter()
                .enumerate()
                .skip(first)
                .take(rows)
                .enumerate()
            {
                let y = u16::try_from(y).unwrap_or(u16::MAX);
                let picked = self.at == Some(i);
                let (name_style, does_style) = if picked {
                    (self.name.patch(self.chosen), self.does.patch(self.chosen))
                } else {
                    (self.name, self.does)
                };
                if picked {
                    let blank = " ".repeat(usize::from(area.width));
                    c.text((0, y), &CellStr::new(&blank), self.chosen);
                }
                c.text((1, y), &CellStr::new(name), name_style);
                c.text(
                    (names.saturating_add(3), y),
                    &CellStr::new(does),
                    does_style,
                );
                let keys = self.keys.get(i).map_or("", String::as_str);
                if !keys.is_empty() {
                    let keys = CellStr::new(keys);
                    let x = area.width.saturating_sub(keys.width().get() + 1);
                    let style = if picked {
                        self.does.patch(self.chosen)
                    } else {
                        self.does
                    };
                    c.text((x, y), &keys, style);
                }
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            let does = self
                .rows
                .iter()
                .map(|(_, does)| CellStr::new(does).width().get())
                .max()
                .unwrap_or(0);
            let keys = self.keys();
            let keys = if keys == 0 { 0 } else { keys.saturating_add(2) };
            let width = self
                .names()
                .saturating_add(4)
                .saturating_add(does)
                .saturating_add(keys);
            let height = u16::try_from(self.rows.len()).unwrap_or(u16::MAX);
            limits.clamp(Size { width, height })
        }
    }

    /// What Tab and the arrows need to go round the commands offered.
    struct Cycle {
        ed: i3tui_kernel::Ref<Editor>,
        offer: i3tui_kernel::State<Offer>,
        tick: i3tui_kernel::State<u64>,
        offered: Vec<(String, String)>,
        change: Option<i3tui_kernel::Callback<String>>,
    }

    impl Cycle {
        /// Puts the command `step` on from the one in the line into it;
        /// false when none is offered.
        fn step(&self, step: isize) -> bool {
            let now = self.offer.get();
            if self.offered.is_empty() {
                return false;
            }
            let len = self.offered.len().cast_signed();
            let next = now.at.map_or(if step > 0 { 0 } else { len - 1 }, |i| {
                (i.cast_signed() + step).rem_euclid(len)
            });
            let next = next.cast_unsigned();
            let text = format!(":{}", self.offered[next].0);
            self.ed.borrow_mut().set_text(&text);
            self.offer.set(Offer {
                typed: now.typed,
                at: Some(next),
            });
            self.tick.update(|t| *t = t.wrapping_add(1));
            fire(self.change.as_ref(), text);
            true
        }
    }

    /// Tab, Shift+Tab and the arrows go round the commands offered while
    /// there are some; every other key goes to `rest`.
    fn offer_keys(
        cycle: Cycle,
        rest: impl Fn(&KeyEvent) -> Handled + 'static,
    ) -> impl Fn(&KeyEvent) -> Handled + 'static {
        move |key: &KeyEvent| {
            let back = key.code == KeyCode::BackTab
                || (key.code == KeyCode::Tab && key.mods == Mods::SHIFT)
                || is_plain(key, KeyCode::Up);
            let on = is_plain(key, KeyCode::Tab) || is_plain(key, KeyCode::Down);
            if (back || on) && cycle.step(if back { -1 } else { 1 }) {
                return Handled::Yes;
            }
            rest(key)
        }
    }

    /// What the open line does with a key: Enter sends it, Esc clears and
    /// closes it, and the rest edit it.
    fn line_keys(
        ed: i3tui_kernel::Ref<Editor>,
        open: i3tui_kernel::State<bool>,
        submit: Option<i3tui_kernel::Callback<String>>,
        sender: crate::base::Sender,
        changed: impl Fn(String) + 'static,
        close: impl Fn() + 'static,
    ) -> impl Fn(&KeyEvent) -> Handled + 'static {
        move |key: &KeyEvent| {
            if is_plain(key, KeyCode::Enter) {
                let text = ed.borrow().text();
                open.set(false);
                sender.send("submit", &text);
                fire(submit.as_ref(), text);
                return Handled::Yes;
            }
            if is_plain(key, KeyCode::Esc) {
                let had = !ed.borrow().text().is_empty();
                ed.borrow_mut().set_text("");
                if had {
                    changed(String::new());
                }
                close();
                return Handled::Yes;
            }
            let Some(p) = press(key) else {
                return Handled::No;
            };
            let before = ed.borrow().text();
            let took = ed.borrow_mut().press(p);
            let after = ed.borrow().text();
            if after != before {
                changed(after.clone());
            }
            if after.is_empty() && !before.is_empty() {
                // Rubbing out the last character closes it, as nvim's.
                close();
            }
            if took || typed(key).is_some() {
                Handled::Yes
            } else {
                Handled::No
            }
        }
    }

    /// The line as it's drawn, from what its editor holds.
    fn drawn(
        ed: &Editor,
        l: &Line,
        skin: &Skin,
        ground: Style,
        left: Shared<crate::reading::Scroll>,
    ) -> TextLine {
        TextLine {
            text: ed.text(),
            cursor: ed.cursor().1,
            placeholder: l.placeholder.clone(),
            prefix: String::new(),
            style: ground.patch(skin.text()),
            muted: ground.patch(skin.muted()),
            bar: ground.patch(skin.ink(skin.glow())),
            right: String::new(),
            left,
            // Waiting for a key, a prompt; typing, the caret.
            keep_caret: Some(">"),
        }
    }

    /// A key that opens the line, typed into it as its first character.
    fn opener(
        ed: i3tui_kernel::Ref<Editor>,
        open: i3tui_kernel::State<bool>,
        opens: Line,
        changed: impl Fn(String) + 'static,
    ) -> Opener {
        Opener(std::rc::Rc::new(move |key: &KeyEvent| match typed(key) {
            Some(c) if !open.get() && opens.opens(c) => {
                ed.borrow_mut().set_text(&c.to_string());
                open.set(true);
                changed(c.to_string());
                Handled::Yes
            }
            _ => Handled::No,
        }))
    }

    /// What opens the line, for the footer's root.
    struct Opener(std::rc::Rc<dyn Fn(&KeyEvent) -> Handled>);

    /// The variant whose colour the badge has in `mode`.
    const fn badge_variant(mode: KeyMode) -> Variant {
        match mode {
            KeyMode::Normal => Variant::Primary,
            KeyMode::Visual => Variant::Warning,
            KeyMode::Input => Variant::Success,
            KeyMode::Command => Variant::Info,
            KeyMode::Resize => Variant::Danger,
        }
    }

    /// The mode at the far left: the one given, else the key mode's
    /// letter when the badge is on.
    fn mode(cx: &mut Cx, p: &Props, skin: &Skin) -> Option<Element> {
        let coloured = |variant| {
            Style::new()
                .bg(skin.variant(variant))
                .fg(skin.role(Role::Ground))
                .patch(bold())
        };
        let (text, style) = if let Some((mode, variant)) = &p.mode {
            (mode.as_str(), coloured(*variant))
        } else if p.badge {
            let mode = cx.use_key_mode();
            let style = if skin.look.plain {
                bold()
            } else {
                coloured(badge_variant(mode))
            };
            (mode.badge(), style)
        } else {
            return None;
        };
        Some(Element::from(Strip::new().seg(format!(" {text} "), style)).key("mode"))
    }

    impl Component for Footer {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Footer::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let ground = if skin.look.plain {
                Style::new()
            } else {
                p.variant
                    .and_then(|v| skin.surface(v))
                    .unwrap_or_else(|| skin.block(skin.role(Role::Bar)))
            };
            let muted = ground.patch(skin.muted());
            let side = |parts: &crate::base::Slot, key: &str| {
                let parts = parts
                    .iter()
                    .enumerate()
                    .map(|(i, el)| el.key(format!("{key}{i}")));
                Flow::row(GAP).of(parts)
            };
            let mut left: Vec<Element> = mode(cx, p, &skin).into_iter().collect();
            left.extend(
                p.left
                    .iter()
                    .enumerate()
                    .map(|(i, el)| el.key(format!("left{i}"))),
            );
            let opener = p.line.on.then(|| {
                let (el, opener) = line(cx, p, &skin, ground);
                left.push(el);
                opener
            });
            if !p.hints.is_empty() {
                let hints = leaf(Hints {
                    pairs: p.hints.clone(),
                    key: ground
                        .patch(skin.ink(skin.role(Role::Focused)))
                        .patch(bold()),
                    does: muted,
                });
                // The line, when there's one, takes what's free.
                let hints = if p.line.on { hints } else { hints.hint(Grow) };
                left.push(hints.key("hints"));
            }
            let mut stack = Stack::new()
                .child(leaf(Ground {
                    style: ground,
                    cut: p.cut,
                    top: p.top.then(|| {
                        Style::new()
                            .add_modifier(ratatui_core::style::Modifier::UNDERLINED)
                            .underline_color(skin.theme().lifted(skin.glow()))
                    }),
                }))
                .child(Flow::row(GAP).of(left))
                .child(side(&p.center, "center"))
                .child(side(&p.right, "right"));
            if let Some(small) = &p.small {
                let line = Strip::new().fit(small.clone(), muted);
                stack = stack.child(Flow::row(0).align(Align::Center).of([line.into()]));
            }
            let el = Element::from(stack).layout(Sides {
                small: p.small.is_some(),
                top: p.top,
                fill: p.line.on,
            });
            match opener {
                Some(Opener(open)) => el.on_key_unhandled(move |key| open(key)),
                None => el,
            }
        }
    }

    /// The footer's ground, its top right corner cut off on a diagonal
    /// when `cut`: on the top line's row when there is one, else half the
    /// last cell of the first row.
    #[derive(Clone, PartialEq)]
    struct Ground {
        style: Style,
        cut: bool,
        /// The top line's underline, when it has one, laid on the first row.
        top: Option<Style>,
    }

    impl Draw for Ground {
        fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
            let whole = c.area();
            let below = u16::from(self.top.is_some() && whole.height > 0);
            let cut = self.cut && whole.width >= 3;
            // The row above, underlined where it is, so nothing of it is lost.
            if let Some(line) = self.top
                && whole.height > 0
            {
                c.style(ratatui_core::layout::Rect { height: 1, ..whole }, line);
            }
            let area = ratatui_core::layout::Rect {
                y: below,
                height: whole.height - below,
                x: 0,
                width: whole.width,
            };
            c.style(area, self.style);
            if !cut || area.height == 0 {
                return;
            }
            // With the line, the cut corner is on its row.
            if self.top.is_some() {
                return;
            }
            // The ground's colour on what's behind it: the half that stays.
            let half = Style::new().fg(self.style.bg.unwrap_or(ratatui_core::style::Color::Reset));
            c.cell((area.width - 1, area.y), "◣", half);
        }
    }

    /// Keys, each with what it does after it; a pair that doesn't fit
    /// whole is left off, and those after it.
    #[derive(Clone, PartialEq)]
    struct Hints {
        pairs: Vec<(String, String)>,
        key: Style,
        does: Style,
    }

    impl Hints {
        /// Each pair's width, key and what it does a space apart.
        fn widths(&self) -> impl Iterator<Item = u16> + '_ {
            self.pairs.iter().map(|(key, does)| {
                CellStr::new(key)
                    .width()
                    .get()
                    .saturating_add(1)
                    .saturating_add(CellStr::new(does).width().get())
            })
        }
    }

    impl Draw for Hints {
        fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
            let room = c.area().width;
            let mut x = 0u16;
            for ((key, does), wide) in self.pairs.iter().zip(self.widths()) {
                let start = if x == 0 { 0 } else { x.saturating_add(GAP) };
                if start.saturating_add(wide) > room {
                    break;
                }
                x = start;
                x = x.saturating_add(c.text((x, 0), &CellStr::new(key), self.key).get());
                x = x.saturating_add(c.text((x, 0), &CellStr::new(" "), self.does).get());
                x = x.saturating_add(c.text((x, 0), &CellStr::new(does), self.does).get());
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            let gaps = GAP.saturating_mul(
                u16::try_from(self.pairs.len().saturating_sub(1)).unwrap_or(u16::MAX),
            );
            let width = self.widths().fold(gaps, u16::saturating_add);
            limits.clamp(Size { width, height: 1 })
        }
    }
}
