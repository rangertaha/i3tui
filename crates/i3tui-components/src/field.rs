//! What every form control shares, so each is a thin component on top.
//!
//! - [`use_field`] is a control's validation state and its place in the
//!   nearest Form or Stepper: its check runs when you leave it, again on
//!   every change once it shows a state, and on submit.
//! - [`dress`] puts a control's box between its label and its message,
//!   the label above, on the border, or left to the Form beside it.
//! - [`Frame`] is a field's box, [`Inside`] places what's in it, and
//!   [`TextLine`] draws one line of text with its cursor.
//! - [`press`] turns the kernel's keys into the editor's.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use i3tui_kernel::{
    Canvas, Children, CursorShape, Cx, Draw, DrawCx, Element, Focus, KeyCode, KeyEvent, Layout,
    Limits, Mods, Size, Stack,
};
use i3tui_layout::Breakpoint;
use i3tui_text::{KeyName, Press};
use i3tui_theme::Role;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Modifier, Style};
use unicode_segmentation::UnicodeSegmentation;

use crate::base::{Column, Outline, Para, Shared, Shrink, Skin, bold, write, write_fit};
use i3tui_text::cells::width;

/// `key` as the editor reads it, when it's a key the editor knows.
pub(crate) fn press(key: &KeyEvent) -> Option<Press> {
    if key.mods.contains(Mods::SUPER) {
        return None;
    }
    let name = match key.code {
        KeyCode::Char(c) => KeyName::Char(c),
        KeyCode::Backspace => KeyName::Backspace,
        KeyCode::Delete => KeyName::Delete,
        KeyCode::Left => KeyName::Left,
        KeyCode::Right => KeyName::Right,
        KeyCode::Up => KeyName::Up,
        KeyCode::Down => KeyName::Down,
        KeyCode::Home => KeyName::Home,
        KeyCode::End => KeyName::End,
        _ => return None,
    };
    Some(Press {
        key: name,
        ctrl: key.mods.contains(Mods::CTRL),
        alt: key.mods.contains(Mods::ALT),
        shift: key.mods.contains(Mods::SHIFT),
    })
}

/// Whether `key` is `c` with Ctrl.
pub(crate) fn is_ctrl(key: &KeyEvent, c: char) -> bool {
    key.code == KeyCode::Char(c) && key.mods == Mods::CTRL
}

/// Whether `key` is `code` with no modifier.
pub(crate) fn is_plain(key: &KeyEvent, code: KeyCode) -> bool {
    key.code == code && key.mods.is_empty()
}

/// What a field's check last said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Status {
    /// Not checked yet, or nothing to check.
    #[default]
    Unchecked,
    /// It passed.
    Valid,
    /// It failed, with what to do about it.
    Invalid(String),
}

/// A check of a field's text.
pub(crate) type RuleFn = Rc<dyn Fn(&str) -> Result<(), String>>;

/// The checks a text field takes.
#[derive(Clone)]
pub(crate) struct Rules {
    pub(crate) required: bool,
    pub(crate) checks: Vec<RuleFn>,
    pub(crate) show_valid: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            required: false,
            checks: Vec::new(),
            show_valid: true,
        }
    }
}

impl PartialEq for Rules {
    fn eq(&self, other: &Self) -> bool {
        self.required == other.required
            && self.show_valid == other.show_valid
            && self.checks.len() == other.checks.len()
            && self
                .checks
                .iter()
                .zip(&other.checks)
                .all(|(a, b)| Rc::ptr_eq(a, b))
    }
}

impl Rules {
    /// Whether there's anything to check.
    pub(crate) fn any(&self) -> bool {
        self.required || !self.checks.is_empty()
    }

    /// What the checks say about `text`. An empty field that isn't
    /// required passes: the other checks are for what was typed.
    pub(crate) fn run(&self, text: &str) -> Status {
        if text.trim().is_empty() {
            return if self.required {
                Status::Invalid("This is needed.".into())
            } else {
                Status::Valid
            };
        }
        for check in &self.checks {
            if let Err(message) = check(text) {
                return Status::Invalid(message);
            }
        }
        Status::Valid
    }
}

/// `.required()`, `.validate()` and `.show_valid()` on a builder with
/// `props.rules`.
macro_rules! rule_options {
    () => {
        /// Empty is an error: "This is needed."
        #[must_use]
        pub fn required(mut self, required: bool) -> Self {
            self.props.rules.required = required;
            self
        }

        /// A check of your own, on the text. It runs when you leave the
        /// field, on every change once it shows a state, and on submit.
        #[must_use]
        pub fn validate(mut self, f: impl Fn(&str) -> Result<(), String> + 'static) -> Self {
            self.props.rules.checks.push(std::rc::Rc::new(f));
            self
        }

        /// Draws `OK` when it's valid. On by default.
        #[must_use]
        pub fn show_valid(mut self, show: bool) -> Self {
            self.props.rules.show_valid = show;
            self
        }
    };
}
pub(crate) use rule_options;

/// Where a field's label goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LabelPlace {
    /// On its own row above the box.
    #[default]
    Above,
    /// On the box's top border.
    Border,
    /// Left of the box, drawn by the Form, so the field draws none.
    Beside,
}

impl LabelPlace {
    /// Where a field on its own puts its label: on the border below `Sm`
    /// or when asked, else above.
    pub(crate) fn alone(bp: Breakpoint, floating: bool) -> Self {
        if floating || bp < Breakpoint::Sm {
            Self::Border
        } else {
            Self::Above
        }
    }
}

/// What a Form tells the field in one of its rows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FieldSlot {
    pub(crate) index: usize,
    pub(crate) label: Option<String>,
    pub(crate) place: LabelPlace,
}

/// An error a submit found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldError {
    /// The field's label, or empty when it has none.
    pub label: String,
    /// What's wrong, as the field shows it.
    pub message: String,
}

/// A field's check as a submit runs it: it shows what it found, and
/// gives the error.
type Run = Rc<dyn Fn() -> Option<String>>;

/// One field in a [`Registry`].
struct Entry {
    id: u64,
    index: usize,
    label: String,
    check: Run,
    focus: Focus,
    /// Whether focus was on it or in it as of its last render.
    holds: bool,
}

/// The fields of a Form or a Stepper's step, in order, so it can check
/// them all and move focus between them.
#[derive(Clone, Default)]
pub(crate) struct Registry(Rc<RefCell<Vec<Entry>>>);

impl PartialEq for Registry {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Registry {
    fn put(&self, entry: Entry) {
        let mut all = self.0.borrow_mut();
        all.retain(|e| e.id != entry.id);
        let at = all
            .iter()
            .position(|e| (e.index, e.id) > (entry.index, entry.id))
            .unwrap_or(all.len());
        all.insert(at, entry);
    }

    fn remove(&self, id: u64) {
        self.0.borrow_mut().retain(|e| e.id != id);
    }

    /// Runs every check, each field showing what it found, and moves
    /// focus to the first that failed. Gives what failed, in order.
    pub(crate) fn check_all(&self) -> Vec<FieldError> {
        let all: Vec<(String, Run, Focus)> = self
            .0
            .borrow()
            .iter()
            .map(|e| (e.label.clone(), Rc::clone(&e.check), e.focus))
            .collect();
        let mut errors = Vec::new();
        let mut first = None;
        for (label, check, focus) in all {
            if let Some(message) = check() {
                first.get_or_insert(focus);
                errors.push(FieldError { label, message });
            }
        }
        if let Some(focus) = first {
            focus.request();
        }
        errors
    }

    /// Where focus is among the fields, as of their last render.
    fn focused(&self) -> Option<usize> {
        self.0.borrow().iter().position(|e| e.holds)
    }

    /// Whether focus is on the last field.
    pub(crate) fn on_last(&self) -> bool {
        let n = self.0.borrow().len();
        n > 0 && self.focused() == Some(n - 1)
    }

    /// Moves focus to the next field, or the one before. Says whether
    /// there was one to go to.
    pub(crate) fn step(&self, forward: bool) -> bool {
        let Some(at) = self.focused() else {
            return false;
        };
        let to = if forward {
            at + 1
        } else {
            match at.checked_sub(1) {
                Some(to) => to,
                None => return false,
            }
        };
        let focus = self.0.borrow().get(to).map(|e| e.focus);
        focus.is_some_and(|f| {
            f.request();
            true
        })
    }
}

/// A fresh id for a field, unique in the process.
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A field's check: what it says about the field as rendered.
pub(crate) type CheckFn = Rc<dyn Fn() -> Status>;

/// What [`use_field`] gives a control.
pub(crate) struct FieldCx {
    pub(crate) status: Status,
    pub(crate) slot: Option<FieldSlot>,
    /// Whether it's in a Form or a Stepper, which takes `Enter` to move
    /// on.
    pub(crate) in_form: bool,
    /// Whether focus is on it or in it.
    pub(crate) focused: bool,
}

impl FieldCx {
    /// Where its label goes: as the Form says, else as it would alone.
    pub(crate) fn place(&self, bp: Breakpoint, floating: bool) -> LabelPlace {
        match &self.slot {
            Some(slot) if slot.place == LabelPlace::Above && floating => LabelPlace::Border,
            Some(slot) => slot.place,
            None => LabelPlace::alone(bp, floating),
        }
    }

    /// Its label: its own, else the one the Form gave it. None when the
    /// Form draws it beside, so it isn't drawn twice.
    pub(crate) fn label(&self, own: Option<&str>) -> Option<String> {
        if self
            .slot
            .as_ref()
            .is_some_and(|s| s.place == LabelPlace::Beside)
        {
            return None;
        }
        own.map(str::to_owned)
            .or_else(|| self.slot.as_ref().and_then(|s| s.label.clone()))
    }
}

/// A control's validation state and its place in the nearest Form. It
/// calls hooks, so call it at the top of a render. `value` is what the
/// control holds, in any form that changes when it does.
pub(crate) fn use_field(
    cx: &mut Cx,
    label: Option<&str>,
    value: &str,
    check: Option<CheckFn>,
) -> FieldCx {
    let slot = cx.use_context::<FieldSlot>();
    let registry = cx.use_context::<Registry>();
    let status = cx.use_state(Status::default);
    let focus = cx.use_focus();
    let has = cx.use_focus_holds();
    let id = *cx.use_ref(next_id).borrow();
    let was = cx.use_ref(|| false);
    let seen = cx.use_ref(|| value.to_owned());
    if let Some(check) = &check {
        let left = *was.borrow() && !has;
        let changed = *seen.borrow() != value && status.get() != Status::Unchecked;
        if left || changed {
            status.set(check());
        }
    } else if status.get() != Status::Unchecked {
        status.set(Status::Unchecked);
    }
    *was.borrow_mut() = has;
    value.clone_into(&mut seen.borrow_mut());
    if let Some(registry) = &registry {
        let label = label
            .map(str::to_owned)
            .or_else(|| slot.as_ref().and_then(|s| s.label.clone()))
            .unwrap_or_default();
        let run = check;
        registry.put(Entry {
            id,
            index: slot.as_ref().map_or(usize::MAX, |s| s.index),
            label,
            check: Rc::new(move || {
                let found = run.as_ref().map_or(Status::Unchecked, |f| f());
                status.set(found.clone());
                match found {
                    Status::Invalid(message) => Some(message),
                    _ => None,
                }
            }),
            focus,
            holds: has,
        });
    }
    let gone = registry.clone();
    cx.use_effect((), move |()| {
        move || {
            if let Some(registry) = gone {
                registry.remove(id);
            }
        }
    });
    FieldCx {
        status: status.get(),
        slot,
        in_form: registry.is_some(),
        focused: has,
    }
}

/// How a field is dressed around its box.
pub(crate) struct Dress<'a> {
    pub(crate) label: Option<&'a str>,
    pub(crate) place: LabelPlace,
    pub(crate) help: Option<&'a str>,
    pub(crate) status: &'a Status,
    pub(crate) show_valid: bool,
    /// A chip on the top border at the right, like `NORMAL`.
    pub(crate) chip: Option<String>,
}

/// The lines of a field's box, by its state.
pub(crate) fn lines(skin: &Skin, status: &Status, show_valid: bool) -> (Style, Style) {
    let plain = skin.look.plain;
    let rest = match status {
        Status::Invalid(_) => skin.ink(skin.role(Role::Danger)),
        Status::Valid if show_valid => skin.ink(skin.role(Role::Ok)),
        _ => skin.ink(skin.role(Role::Unfocused)),
    };
    let focus = match status {
        Status::Invalid(_) => rest,
        _ if plain => bold(),
        _ => skin.ink(skin.role(Role::Focused)),
    };
    (rest, focus)
}

/// A field's box with `inner` in it, between its label and its message.
pub(crate) fn dress(skin: &Skin, d: &Dress<'_>, inner: Element) -> Element {
    let (rest, focus) = lines(skin, d.status, d.show_valid);
    let ok = matches!(d.status, Status::Valid) && d.show_valid;
    let ok_style = skin.ink(skin.role(Role::Ok)).patch(bold());
    let mut chip = d.chip.clone().unwrap_or_default();
    let mut parts = Vec::new();
    if d.place == LabelPlace::Above
        && let Some(label) = d.label
    {
        parts.push(
            Ends {
                left: label.to_owned(),
                right: if ok { "OK".into() } else { String::new() },
                left_style: skin.text(),
                right_style: ok_style,
            }
            .into(),
        );
    } else if ok && chip.is_empty() {
        chip = "OK".into();
    }
    let title = match d.place {
        LabelPlace::Border => d.label.unwrap_or_default().to_owned(),
        _ => String::new(),
    };
    let chip_style = if chip == "OK" {
        ok_style
    } else if skin.look.plain {
        bold()
    } else {
        skin.block(skin.glow()).patch(bold())
    };
    let frame = Frame {
        title,
        chip,
        lines: Outline::new(skin, BOX, rest),
        focus: Outline::new(skin, BOX, focus),
        name: skin.text(),
        chip_style,
    };
    parts.push(boxed(frame, inner));
    match d.status {
        Status::Invalid(message) => {
            parts.push(Para::new(message.clone(), skin.ink(skin.role(Role::Danger))).into());
        }
        _ => {
            if let Some(help) = d.help {
                parts.push(Para::new(help, skin.muted()).into());
            }
        }
    }
    Column::of(parts)
}

/// `inner` in `frame`, a cell of line and a cell of space either side.
pub(crate) fn boxed(frame: Frame, inner: Element) -> Element {
    Element::from(Stack::new().child(i3tui_kernel::leaf(frame)).child(inner)).layout(Inside)
}

/// A label at the left of a row and a word at the right.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ends {
    pub(crate) left: String,
    pub(crate) right: String,
    pub(crate) left_style: Style,
    pub(crate) right_style: Style,
}

impl Draw for Ends {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let area = c.area();
        let rw = width(&self.right).get();
        let room = area.width.saturating_sub(if rw > 0 { rw + 1 } else { 0 });
        write_fit(
            c,
            (area.x, area.y),
            &self.left,
            room,
            Shrink::End,
            self.left_style,
        );
        if rw > 0 && rw <= area.width {
            write(
                c,
                (area.right() - rw, area.y),
                &self.right,
                rw,
                self.right_style,
            );
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let w =
            width(&self.left).get() + width(&self.right).get() + u16::from(!self.right.is_empty());
        limits.clamp(Size {
            width: w,
            height: 1,
        })
    }
}

impl From<Ends> for Element {
    fn from(ends: Ends) -> Self {
        i3tui_kernel::leaf(ends)
    }
}

/// A field's lines: single, sharp corners.
pub(crate) const BOX: [&str; 6] = ["┌", "┐", "└", "┘", "─", "│"];

/// A field's box: plain lines, its label on the top border when it
/// floats there, and a chip at the top right.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) title: String,
    pub(crate) chip: String,
    pub(crate) lines: Outline,
    /// The lines while it has focus.
    pub(crate) focus: Outline,
    pub(crate) name: Style,
    pub(crate) chip_style: Style,
}

impl Draw for Frame {
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        let area = c.area();
        if area.width < 2 || area.height < 2 {
            return;
        }
        let outline = if cx.focused() { self.focus } else { self.lines };
        outline.draw(c);
        let lines = outline.lines;
        let (left, right) = (area.x, area.right() - 1);
        let top = area.y;
        let room = area.width.saturating_sub(4);
        let chip = width(&self.chip).get();
        let chip_room = if chip > 0 { chip + 4 } else { 0 };
        if !self.title.is_empty() && room > 2 + chip_room {
            let x = left + 2;
            let mut used = write(c, (x, top), " ", 1, lines);
            used += write_fit(
                c,
                (x + used, top),
                &self.title,
                room - 2 - chip_room,
                Shrink::End,
                self.name,
            );
            write(c, (x + used, top), " ", 1, lines);
        }
        if chip > 0 && chip + 4 <= room {
            let x = right - 2 - chip - 1;
            write(c, (x, top), " ", 1, self.chip_style);
            write(c, (x + 1, top), &self.chip, chip, self.chip_style);
            write(c, (x + 1 + chip, top), " ", 1, self.chip_style);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.min
    }
}

/// Places a [`Frame`] over its whole rect and what's in the box a cell
/// of line and a cell of space in from each side, a line in from the top
/// and bottom.
pub(crate) struct Inside;

impl Layout for Inside {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let inner = Limits {
            min: Size::default(),
            max: Size {
                width: limits.max.width.saturating_sub(4),
                height: limits.max.height.saturating_sub(2),
            },
        };
        let content = children.measure(1, inner);
        limits.clamp(Size {
            width: content.width + 4,
            height: content.height.max(1) + 2,
        })
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(area);
        out.push(Rect::new(
            area.x + 2.min(area.width),
            area.y + 1.min(area.height),
            area.width.saturating_sub(4),
            area.height.saturating_sub(2),
        ));
    }
}

/// One line of text being edited, scrolled to keep its cursor in view.
/// The cursor shows while it has focus: `▏` at the end, the grapheme
/// under it reversed elsewhere.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextLine {
    pub(crate) text: String,
    /// A byte offset into `text`.
    pub(crate) cursor: usize,
    pub(crate) placeholder: String,
    pub(crate) prefix: String,
    pub(crate) style: Style,
    pub(crate) muted: Style,
    pub(crate) bar: Style,
    /// A word at the right end, like a count of matches.
    pub(crate) right: String,
    /// The first cell in view, kept between frames.
    pub(crate) left: Shared<crate::reading::Scroll>,
    /// Draws its caret without the focus too, as a line that stays open
    /// while you look elsewhere (the footer's) does: this glyph, empty and
    /// unfocused, a prompt say.
    pub(crate) keep_caret: Option<&'static str>,
}

impl Draw for TextLine {
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        // The caret: where the focus is, or always for a line that keeps it.
        let focused = cx.focused() || self.keep_caret.is_some();
        let rw = width(&self.right).get();
        let end = if rw > 0 && rw + 2 < area.width {
            write(c, (area.right() - rw, area.y), &self.right, rw, self.muted);
            area.right() - rw - 1
        } else {
            area.right()
        };
        let mut x = area.x;
        x += write(
            c,
            (x, area.y),
            &self.prefix,
            end.saturating_sub(x),
            self.muted,
        );
        let room = end.saturating_sub(x);
        if room == 0 {
            return;
        }
        if self.text.is_empty() {
            let shown = write(c, (x, area.y), &self.placeholder, room, self.muted);
            if focused {
                let at = if self.placeholder.is_empty() {
                    x
                } else {
                    x + shown.min(room - 1)
                };
                if self.placeholder.is_empty() {
                    let caret = match self.keep_caret {
                        Some(glyph) if !cx.focused() => glyph,
                        _ => "▏",
                    };
                    write(c, (at, area.y), caret, 1, self.bar);
                } else {
                    c.style(
                        Rect::new(x, area.y, 1, 1),
                        Style::new().add_modifier(Modifier::REVERSED),
                    );
                }
                c.cursor_at((x - area.x, 0), CursorShape::Bar);
            }
            return;
        }
        let cursor = i3tui_text::cells::CellStr::new(&self.text)
            .col_of(self.cursor)
            .get();
        let left = if focused {
            let mut scroll = self.left.get();
            // A cell past the text for the bar at its end.
            let cells = usize::from(width(&self.text).get()) + 1;
            // The letter under the cursor shows whole, so a wide one at
            // the right edge scrolls in with both its cells.
            let under = self
                .text
                .get(self.cursor..)
                .and_then(|rest| rest.graphemes(true).next())
                .map_or(1, |g| width(g).get().max(1))
                .min(room.max(1));
            let mut left = scroll.view_of(
                (self.cursor, 0),
                usize::from(cursor.saturating_add(under - 1)),
                usize::from(room),
                cells,
            );
            if usize::from(cursor) < left {
                left = usize::from(cursor);
                scroll.set(left);
            }
            self.left.set(scroll);
            u16::try_from(left).unwrap_or(0)
        } else {
            0
        };
        let mut cell = 0u16;
        for (at, g) in self.text.grapheme_indices(true) {
            if g.contains(char::is_control) {
                continue;
            }
            let w = width(g).get();
            if cell >= left && cell.saturating_add(w) <= left.saturating_add(room) {
                let style = if focused && at == self.cursor {
                    self.style.add_modifier(Modifier::REVERSED)
                } else {
                    self.style
                };
                write(c, (x + cell - left, area.y), g, w, style);
            }
            cell = cell.saturating_add(w);
        }
        // Bytes: the cursor is a byte offset.
        #[allow(clippy::disallowed_methods)]
        let at_end = self.cursor >= self.text.len();
        if focused && at_end && cursor >= left && cursor < left + room {
            write(c, (x + cursor - left, area.y), "▏", 1, self.bar);
        }
        if cursor >= left && cursor < left + room {
            c.cursor_at((x + cursor - left - area.x, 0), CursorShape::Bar);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let text = if self.text.is_empty() {
            &self.placeholder
        } else {
            &self.text
        };
        let rw = width(&self.right).get();
        limits.clamp(Size {
            width: width(&self.prefix).get()
                + width(text).get()
                + 1
                + if rw > 0 { rw + 1 } else { 0 },
            height: 1,
        })
    }
}

impl From<TextLine> for Element {
    fn from(line: TextLine) -> Self {
        i3tui_kernel::leaf(line)
    }
}
