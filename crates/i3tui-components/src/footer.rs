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
}

impl Line {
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
                variant: None,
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
            height: 1 + u16::from(self.small),
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(area);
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
        Canvas, Component, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, Limits, Mods,
        Size, Stack, leaf,
    };
    use i3tui_text::Editor;
    use i3tui_text::cells::CellStr;
    use i3tui_theme::Role;
    use ratatui_core::style::Style;

    use super::{GAP, Line, Props, Sides};
    use crate::base::{Align, Fill, Flow, Grow, Shared, Skin, Strip, bold, fire};
    use crate::field::{TextLine, is_plain, press};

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
        let left = cx
            .use_ref(Shared::<crate::reading::Scroll>::default)
            .borrow()
            .clone();
        let sender = p.report.sender(cx);
        let (text, cursor) = {
            let e = ed.borrow();
            (e.text(), e.cursor().1)
        };
        let drawn = TextLine {
            text,
            cursor,
            placeholder: l.placeholder.clone(),
            prefix: String::new(),
            style: ground.patch(skin.text()),
            muted: ground.patch(skin.muted()),
            bar: ground.patch(skin.ink(skin.glow())),
            right: String::new(),
            left,
        };
        // Tells what the line holds now.
        let changed = {
            let change = l.on_change.clone();
            let sender = sender.clone();
            move |text: String| {
                tick.update(|t| *t = t.wrapping_add(1));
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
        let opener = {
            let ed = ed.clone();
            let changed = changed.clone();
            let opens = l.clone();
            Opener(std::rc::Rc::new(move |key: &KeyEvent| match typed(key) {
                Some(c) if !open.get() && opens.opens(c) => {
                    ed.borrow_mut().set_text(&c.to_string());
                    open.set(true);
                    changed(c.to_string());
                    Handled::Yes
                }
                _ => Handled::No,
            }))
        };
        let el: Element = drawn.into();
        let el = el.hint(Grow).key("line");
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
        let on_key = line_keys(
            ed.clone(),
            open,
            l.on_submit.clone(),
            sender,
            changed,
            close,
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
            .modal(true)
            .on_key(on_key)
            .on_paste(on_paste);
        (el, opener)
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

    /// What opens the line, for the footer's root.
    struct Opener(std::rc::Rc<dyn Fn(&KeyEvent) -> Handled>);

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
            let mut left: Vec<Element> = p
                .left
                .iter()
                .enumerate()
                .map(|(i, el)| el.key(format!("left{i}")))
                .collect();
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
                .child(Fill(ground))
                .child(Flow::row(GAP).of(left))
                .child(side(&p.center, "center"))
                .child(side(&p.right, "right"));
            if let Some(small) = &p.small {
                let line = Strip::new().fit(small.clone(), muted);
                stack = stack.child(Flow::row(0).align(Align::Center).of([line.into()]));
            }
            let el = Element::from(stack).layout(Sides {
                small: p.small.is_some(),
                fill: p.line.on,
            });
            match opener {
                Some(Opener(open)) => el.on_key_unhandled(move |key| open(key)),
                None => el,
            }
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
