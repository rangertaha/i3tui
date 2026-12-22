//! The menu on screen: the typed line with its prompt, the count and the
//! modes at its right, and the rows that match under it, the letters
//! matched lit. One container takes every key; one leaf draws it all.

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Drawer, Edge};
use i3tui_kernel::{
    Canvas, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, Mods, Ref, State, component,
    leaf,
};
use i3tui_runtime::Runtime;
use i3tui_text::cells::CellStr;
use i3tui_text::{Editor, KeyName, Press};
use i3tui_theme::{Role, use_theme};
use ratatui_core::layout::Rect;
use ratatui_core::style::{Modifier, Style};

use crate::drawer::{self, Entry, Tab};
use crate::matching::{Found, find};
use crate::mode::Choice;

/// One mode as the menu shows it: its name and what it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Its name, on the right of the typed line.
    pub name: String,
    /// Its rows, in order.
    pub items: Vec<String>,
}

/// What the menu shows and how.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Setup {
    /// The modes, in the order Tab goes through them.
    pub modes: Vec<Listed>,
    /// The one it starts in.
    pub start: usize,
    /// Before what's typed. None: the mode's name, but none in dmenu.
    pub prompt: Option<String>,
    /// How it sits on the screen.
    pub frame: Frame,
    /// `-i`: case never matters.
    pub insensitive: bool,
    /// The drawer's tabs, in the order Tab goes through them; none, no
    /// drawer.
    pub drawer: Vec<Tab>,
}

/// Where the menu sits in the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Frame {
    /// The most rows shown (`-l`); all that fit without it.
    pub lines: Option<u16>,
    /// In a box in the middle (`-c`).
    pub centred: bool,
    /// At the bottom (`-b`).
    pub bottom: bool,
}

/// How the menu ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Something picked in the mode at this place.
    Picked {
        /// The mode's place in [`Setup::modes`].
        mode: usize,
        /// What was picked.
        choice: Choice,
    },
    /// Something picked in the drawer.
    Drawer(Entry),
    /// Esc.
    Cancelled,
}

/// Where the menu leaves its [`Outcome`] as it ends.
#[derive(Debug, Clone, Default)]
pub struct Answer(Rc<RefCell<Option<Outcome>>>);

impl Answer {
    /// How it ended; none while it runs, or when it ended another way (a
    /// signal, the terminal gone).
    #[must_use]
    pub fn take(&self) -> Option<Outcome> {
        self.0.borrow_mut().take()
    }

    /// Whether `other` is this one.
    pub(crate) fn same(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    pub(crate) fn set(&self, outcome: Outcome) {
        *self.0.borrow_mut() = Some(outcome);
    }
}

/// The menu as a container to run, and where its answer will be. It
/// ends the app through the runtime the app gives it.
#[must_use]
pub fn root(setup: Setup) -> (Element, Answer) {
    let answer = Answer::default();
    let props = Props {
        setup: Rc::new(setup),
        answer: answer.clone(),
    };
    (component(menu, props), answer)
}

#[derive(Clone)]
struct Props {
    setup: Rc<Setup>,
    answer: Answer,
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.setup, &other.setup) && self.answer.same(&other.answer)
    }
}

/// What a key does in the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Picks the row the cursor is on, or what's typed when none matches.
    Pick,
    /// Picks what's typed, as it is.
    Typed,
    /// Ends with nothing picked.
    Cancel,
    /// The row below.
    Down,
    /// The row above.
    Up,
    /// A page down.
    PageDown,
    /// A page up.
    PageUp,
    /// The first row.
    First,
    /// The last row.
    Last,
    /// The next mode.
    NextMode,
    /// The mode before.
    PrevMode,
    /// The cursor's row typed in, as dmenu's Tab does.
    Complete,
    /// Slides the drawer in, or away.
    Drawer,
    /// Typed into the line, or moves in it.
    Edit,
}

/// What `key` does, with more than one mode when `several`. Enter picks
/// the row; with Shift, Ctrl or Alt (a terminal that can't send the
/// first two still sends Alt+Enter) it picks what's typed. Tab goes
/// through the modes, or with one mode completes the row, as dmenu's
/// does. Ctrl+O slides the drawer in.
#[must_use]
pub fn action(key: &KeyEvent, several: bool) -> Action {
    let ctrl = |c: char| key.code == KeyCode::Char(c) && key.mods == Mods::CTRL;
    match key.code {
        KeyCode::Enter if key.mods.is_empty() => Action::Pick,
        KeyCode::Enter => Action::Typed,
        KeyCode::Esc => Action::Cancel,
        _ if ctrl('c') || ctrl('g') => Action::Cancel,
        KeyCode::Down if key.mods.is_empty() => Action::Down,
        KeyCode::Up if key.mods.is_empty() => Action::Up,
        _ if ctrl('n') => Action::Down,
        _ if ctrl('p') => Action::Up,
        KeyCode::PageDown => Action::PageDown,
        KeyCode::PageUp => Action::PageUp,
        KeyCode::Home if key.mods == Mods::CTRL => Action::First,
        KeyCode::End if key.mods == Mods::CTRL => Action::Last,
        KeyCode::Tab if several => Action::NextMode,
        KeyCode::BackTab if several => Action::PrevMode,
        KeyCode::Tab => Action::Complete,
        _ if ctrl('o') => Action::Drawer,
        _ => Action::Edit,
    }
}

/// `key` as the editor takes it, if it's one it does.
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

/// Where the menu goes in an `area` (from (0, 0)): the whole of it, a
/// box inside when it has a border, and whether it has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placed {
    outer: Rect,
    inner: Rect,
    border: bool,
}

impl Placed {
    fn of(area: Rect, frame: Frame) -> Self {
        let rows_and_line = |lines: u16| lines.saturating_add(1);
        if frame.centred {
            let width = (area.width.saturating_mul(3) / 5)
                .max(area.width.min(40))
                .min(area.width);
            let wanted = frame
                .lines
                .map_or(area.height.saturating_mul(3) / 5, |lines| {
                    rows_and_line(lines).saturating_add(2)
                });
            let height = wanted.max(3).min(area.height);
            let outer = Rect::new(
                (area.width - width) / 2,
                (area.height - height) / 2,
                width,
                height,
            );
            let border = width >= 3 && height >= 3;
            let inner = if border {
                Rect::new(outer.x + 1, outer.y + 1, width - 2, height - 2)
            } else {
                outer
            };
            return Self {
                outer,
                inner,
                border,
            };
        }
        let height = frame
            .lines
            .map_or(area.height, |lines| rows_and_line(lines).min(area.height));
        let y = if frame.bottom {
            area.height - height
        } else {
            0
        };
        let outer = Rect::new(0, y, area.width, height);
        Self {
            outer,
            inner: outer,
            border: false,
        }
    }

    /// The rows it has room for under the typed line.
    fn rows(&self) -> usize {
        usize::from(self.inner.height.saturating_sub(1))
    }
}

/// The menu's state, as each key changes it.
#[derive(Clone)]
struct Keys {
    setup: Rc<Setup>,
    answer: Answer,
    runtime: Option<Runtime>,
    query: Ref<Editor>,
    edits: State<u64>,
    mode: State<usize>,
    cursor: State<usize>,
    /// What matches now, in the mode it's in.
    found: Rc<Vec<Found>>,
    /// The rows a page is.
    page: usize,
    /// Whether the drawer is in.
    drawer: State<bool>,
}

impl Keys {
    fn key(&self, key: &KeyEvent) -> Handled {
        let modes = self.setup.modes.len().max(1);
        let last = self.found.len().saturating_sub(1);
        let on = self.cursor.get().min(last);
        let times = usize::from(key.repeat.max(1));
        let page = self.page.max(1);
        match action(key, modes > 1) {
            Action::Pick => self.pick(false),
            Action::Typed => self.pick(true),
            Action::Cancel => self.end(Outcome::Cancelled),
            Action::Down => self.cursor.set(on.saturating_add(times).min(last)),
            Action::Up => self.cursor.set(on.saturating_sub(times)),
            Action::PageDown => self.cursor.set(on.saturating_add(page).min(last)),
            Action::PageUp => self.cursor.set(on.saturating_sub(page)),
            Action::First => self.cursor.set(0),
            Action::Last => self.cursor.set(last),
            Action::NextMode | Action::PrevMode => {
                let step = if action(key, true) == Action::NextMode {
                    1
                } else {
                    modes - 1
                };
                self.mode.set((self.mode.get() + step) % modes);
                self.cursor.set(0);
            }
            Action::Drawer => {
                if !self.setup.drawer.is_empty() {
                    self.drawer.set(true);
                }
            }
            Action::Complete => {
                if let Some(text) = self.row_text(on) {
                    self.query.borrow_mut().set_text(&text);
                    self.edited();
                }
            }
            Action::Edit => {
                if let Some(press) = press(key) {
                    let took = self.query.borrow_mut().press(press);
                    if took {
                        self.edited();
                    }
                }
            }
        }
        Handled::Yes
    }

    /// Pasted text typed in, its line ends as spaces.
    fn paste(&self, text: &str) -> Handled {
        self.query.borrow_mut().insert(&flat(text));
        self.edited();
        Handled::Yes
    }

    fn edited(&self) {
        self.cursor.set(0);
        self.edits.update(|n| *n = n.wrapping_add(1));
    }

    fn row_text(&self, on: usize) -> Option<String> {
        let listed = self.setup.modes.get(self.mode.get())?;
        let found = self.found.get(on)?;
        listed.items.get(found.index).cloned()
    }

    fn pick(&self, typed: bool) {
        let mode = self.mode.get();
        let text = self.query.borrow().text();
        let on = self.cursor.get();
        let row = (!typed)
            .then(|| self.found.get(on).map(|found| found.index))
            .flatten()
            .and_then(|index| {
                let listed = self.setup.modes.get(mode)?;
                Some(Choice::Row {
                    index,
                    text: listed.items.get(index)?.clone(),
                })
            });
        let choice = row.unwrap_or(Choice::Typed(text));
        self.end(Outcome::Picked { mode, choice });
    }

    fn end(&self, outcome: Outcome) {
        self.answer.set(outcome);
        if let Some(runtime) = &self.runtime {
            runtime.quit_anyway();
        }
    }
}

/// The menu: its list, and the drawer that slides over it on Ctrl+O.
/// The list has the focus as it starts and again as the drawer goes.
fn menu(cx: &mut Cx, p: &Props) -> Element {
    let focus = cx.use_focus();
    let open = cx.use_state(|| false);
    cx.use_effect(open.get(), move |open: &bool| {
        if !*open {
            focus.request();
        }
    });
    let list = list(cx, p, open);
    if p.setup.drawer.is_empty() {
        return list;
    }
    let panel = drawer::panel(
        Rc::clone(&p.setup),
        p.answer.clone(),
        open.get(),
        move || open.set(false),
    );
    Drawer::new(panel)
        .over(list)
        .edge(Edge::Right)
        .share(DRAWER_SHARE)
        .open(open.get())
        .on_close(move |_| open.set(false))
        .into()
}

/// How much of the menu's width the drawer covers, in percent.
const DRAWER_SHARE: u16 = 70;

/// The list: the typed line, and the rows that match under it.
fn list(cx: &mut Cx, p: &Props, drawer: State<bool>) -> Element {
    let theme = use_theme(cx);
    let plain = i3tui_components::use_look(cx).plain;
    let runtime = cx.use_context::<Runtime>();
    let area = cx.use_area();
    let query = cx.use_ref(|| Editor::line(""));
    let edits = cx.use_state(|| 0u64);
    let mode = cx.use_state(|| p.setup.start);
    let cursor = cx.use_state(|| 0usize);
    let top = cx.use_ref(|| 0usize);

    let setup = Rc::clone(&p.setup);
    let at = mode.get().min(setup.modes.len().saturating_sub(1));
    let (text, before, after) = split(&query.borrow());
    let empty = Listed {
        name: String::new(),
        items: Vec::new(),
    };
    let listed = setup.modes.get(at).unwrap_or(&empty);
    let found = {
        let setup = Rc::clone(&setup);
        cx.use_memo((at, text.clone()), move || {
            let items = setup.modes.get(at).map_or(&[][..], |l| &l.items[..]);
            Rc::new(find(&text, items, setup.insensitive))
        })
    };
    let placed = Placed::of(Rect::new(0, 0, area.width, area.height), setup.frame);
    let room = placed.rows();
    let on = cursor.get().min(found.len().saturating_sub(1));
    let first = scrolled(*top.borrow(), on, room, found.len());
    *top.borrow_mut() = first;

    let looks = Looks::of(&theme, plain);
    let rows = found
        .iter()
        .enumerate()
        .skip(first)
        .take(room)
        .map(|(i, f)| Line::new(&listed.items[f.index], "", f.hits.clone(), i == on))
        .collect();
    let prompt = setup.prompt.clone().unwrap_or_else(|| {
        if listed.name == "dmenu" {
            String::new()
        } else {
            format!("{}:", listed.name)
        }
    });
    let mut right = vec![(
        format!("{}/{}", found.len(), listed.items.len()),
        looks.muted,
    )];
    if setup.modes.len() > 1 {
        for (i, other) in setup.modes.iter().enumerate() {
            let style = if i == at { looks.cursor } else { looks.muted };
            right.push((format!(" {} ", other.name), style));
        }
    }
    let view = View {
        frame: setup.frame,
        typed: Typed {
            prompt,
            before,
            after,
            right,
        },
        rows,
        looks,
    };
    let keys = Keys {
        setup,
        answer: p.answer.clone(),
        runtime,
        query,
        edits,
        mode,
        cursor,
        found,
        page: room,
        drawer,
    };
    let pasted = keys.clone();
    leaf(view)
        .focusable(true)
        .on_key(move |key| keys.key(key))
        .on_paste(move |text| pasted.paste(text))
}

/// The editor's text, and its parts before the cursor and from it on.
pub(crate) fn split(editor: &Editor) -> (String, String, String) {
    let (before, after) = editor.split();
    (editor.text(), before.to_owned(), after.to_owned())
}

/// Pasted text as one line: its line ends and other controls spaces.
pub(crate) fn flat(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The first row shown, so the cursor's row `on` of `count` is in the
/// `room` rows from it: kept where it was when it already is.
pub(crate) fn scrolled(top: usize, on: usize, room: usize, count: usize) -> usize {
    let top = top.min(count.saturating_sub(room.max(1)));
    if on < top {
        on
    } else if room > 0 && on >= top + room {
        on + 1 - room
    } else {
        top
    }
}

/// The styles the menu draws with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Looks {
    pub(crate) text: Style,
    pub(crate) muted: Style,
    /// A matched letter.
    pub(crate) hit: Style,
    /// The cursor's row, and the mode it's in.
    pub(crate) cursor: Style,
    pub(crate) prompt: Style,
    pub(crate) border: Style,
}

impl Looks {
    pub(crate) fn of(theme: &i3tui_theme::Theme, plain: bool) -> Self {
        let ink = |role: Role| {
            if plain {
                Style::new()
            } else {
                Style::new().fg(theme.colour(role))
            }
        };
        let bold = Modifier::BOLD;
        Self {
            text: ink(Role::Text),
            muted: ink(Role::Muted),
            hit: ink(Role::Indicator).add_modifier(bold),
            cursor: if plain {
                Style::new().add_modifier(Modifier::REVERSED)
            } else {
                Style::new()
                    .bg(theme.colour(Role::Column))
                    .fg(theme.colour(Role::Scope))
                    .add_modifier(bold)
            },
            prompt: ink(Role::Scope).add_modifier(bold),
            border: ink(Role::Scope),
        }
    }

    /// These looks with the text muted, for a hint.
    pub(crate) const fn muted(self) -> Self {
        Self {
            text: self.muted,
            ..self
        }
    }
}

/// A row as drawn: its text, and muted after it its detail. The hits
/// count the characters of the text, two spaces, then the detail's,
/// as the drawer matches them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    text: String,
    detail: String,
    hits: Vec<usize>,
    on: bool,
}

impl Line {
    /// A row of `text` and `detail`, controls in them as spaces, `hits`
    /// lit, the cursor on it when `on`.
    pub(crate) fn new(text: &str, detail: &str, hits: Vec<usize>, on: bool) -> Self {
        Self {
            text: flat(text),
            detail: flat(detail),
            hits,
            on,
        }
    }

    /// The row drawn in `at`.
    pub(crate) fn draw(&self, c: &mut Canvas<'_>, at: Rect, looks: Looks) {
        let lay = |style: Style| {
            if self.on {
                style.patch(looks.cursor)
            } else {
                style
            }
        };
        if self.on {
            c.style(at, looks.cursor);
            c.cell((at.x, at.y), "▌", looks.cursor);
        }
        let mut parts = vec![(self.text.as_str(), looks.text)];
        if !self.detail.is_empty() {
            parts.push(("  ", looks.muted));
            parts.push((self.detail.as_str(), looks.muted));
        }
        let mut x = at.x + 1;
        let mut bytes = [0u8; 4];
        let chars = parts
            .iter()
            .flat_map(|(text, style)| text.chars().map(move |ch| (ch, *style)));
        for (i, (ch, style)) in chars.enumerate() {
            let one = CellStr::new(ch.encode_utf8(&mut bytes));
            if x >= at.right() || !one.fits(at.right() - x) {
                break;
            }
            // The hits are in order, each once.
            let lit = self.hits.binary_search(&i).is_ok();
            let style = if lit { looks.hit } else { style };
            x += u16::from(c.text((x, at.y), &one, lay(style)));
        }
    }
}

/// A typed line as drawn: the prompt, what's typed around the cursor,
/// and what's at its right.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Typed {
    pub(crate) prompt: String,
    /// What's typed before the cursor, and from it on.
    pub(crate) before: String,
    pub(crate) after: String,
    /// At the right: the count, then the modes.
    pub(crate) right: Vec<(String, Style)>,
}

impl Typed {
    /// The line drawn on `inner`'s first row, the cursor put in it.
    pub(crate) fn draw(&self, c: &mut Canvas<'_>, inner: Rect, looks: Looks) {
        let (y, end) = (inner.y, inner.right());
        let mut x = inner.x + 1;
        let put = |c: &mut Canvas<'_>, x: &mut u16, text: &str, style: Style| {
            if *x < end {
                let cut = CellStr::new(text).cut(end - *x);
                *x += u16::from(c.text((*x, y), &cut, style));
            }
        };
        if !self.prompt.is_empty() {
            put(c, &mut x, &self.prompt, looks.prompt);
            x += 1;
        }
        put(c, &mut x, &self.before, looks.text);
        let at = x.min(end.saturating_sub(1));
        put(c, &mut x, &self.after, looks.text);
        let wide: u16 = self
            .right
            .iter()
            .map(|(text, _)| u16::from(CellStr::new(text).width()))
            .fold(1, u16::saturating_add);
        if x.saturating_add(wide).saturating_add(1) <= end {
            let mut rx = end - wide;
            for (text, style) in &self.right {
                put(c, &mut rx, text, *style);
            }
        }
        c.cursor_at((at, y), i3tui_kernel::CursorShape::Bar);
    }
}

/// Everything the menu draws, in one leaf.
#[derive(Debug, Clone, PartialEq)]
struct View {
    frame: Frame,
    typed: Typed,
    rows: Vec<Line>,
    looks: Looks,
}

impl Draw for View {
    fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
        let placed = Placed::of(c.area(), self.frame);
        if placed.inner.is_empty() {
            return;
        }
        if placed.border {
            border(c, placed.outer, self.looks.border);
        }
        let inner = placed.inner;
        self.typed.draw(c, inner, self.looks);
        for (y, line) in (inner.y + 1..inner.bottom()).zip(&self.rows) {
            line.draw(c, Rect::new(inner.x, y, inner.width, 1), self.looks);
        }
    }
}

/// A thin box around `area`.
fn border(c: &mut Canvas<'_>, area: Rect, style: Style) {
    let (left, top) = (area.x, area.y);
    let (right, bottom) = (area.right() - 1, area.bottom() - 1);
    for x in left + 1..right {
        c.cell((x, top), "─", style);
        c.cell((x, bottom), "─", style);
    }
    for y in top + 1..bottom {
        c.cell((left, y), "│", style);
        c.cell((right, y), "│", style);
    }
    c.cell((left, top), "┌", style);
    c.cell((right, top), "┐", style);
    c.cell((left, bottom), "└", style);
    c.cell((right, bottom), "┘", style);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode, mods: Mods) -> KeyEvent {
        KeyEvent::new(code, mods)
    }

    #[test]
    fn enter_picks_the_row_and_with_a_modifier_what_is_typed() {
        assert_eq!(
            action(&key(KeyCode::Enter, Mods::NONE), false),
            Action::Pick
        );
        for mods in [Mods::SHIFT, Mods::CTRL, Mods::ALT] {
            assert_eq!(action(&key(KeyCode::Enter, mods), false), Action::Typed);
        }
    }

    #[test]
    fn esc_and_ctrl_c_cancel() {
        assert_eq!(
            action(&key(KeyCode::Esc, Mods::NONE), false),
            Action::Cancel
        );
        assert_eq!(
            action(&key(KeyCode::Char('c'), Mods::CTRL), false),
            Action::Cancel
        );
        assert_eq!(
            action(&key(KeyCode::Char('g'), Mods::CTRL), false),
            Action::Cancel
        );
        assert_eq!(
            action(&key(KeyCode::Char('c'), Mods::NONE), false),
            Action::Edit
        );
        assert_eq!(
            action(&key(KeyCode::Char('q'), Mods::NONE), false),
            Action::Edit
        );
    }

    #[test]
    fn tab_goes_through_the_modes_or_completes() {
        assert_eq!(
            action(&key(KeyCode::Tab, Mods::NONE), true),
            Action::NextMode
        );
        assert_eq!(
            action(&key(KeyCode::BackTab, Mods::SHIFT), true),
            Action::PrevMode
        );
        assert_eq!(
            action(&key(KeyCode::Tab, Mods::NONE), false),
            Action::Complete
        );
        assert_eq!(
            action(&key(KeyCode::BackTab, Mods::SHIFT), false),
            Action::Edit
        );
    }

    #[test]
    fn the_arrows_move_the_rows_not_the_line() {
        assert_eq!(action(&key(KeyCode::Down, Mods::NONE), false), Action::Down);
        assert_eq!(
            action(&key(KeyCode::Char('p'), Mods::CTRL), false),
            Action::Up
        );
        assert_eq!(action(&key(KeyCode::Left, Mods::NONE), false), Action::Edit);
        assert_eq!(
            action(&key(KeyCode::Home, Mods::CTRL), false),
            Action::First
        );
        assert_eq!(action(&key(KeyCode::Home, Mods::NONE), false), Action::Edit);
    }

    #[test]
    fn the_cursor_s_row_stays_in_sight() {
        assert_eq!(scrolled(0, 0, 5, 100), 0);
        assert_eq!(scrolled(0, 4, 5, 100), 0);
        assert_eq!(scrolled(0, 5, 5, 100), 1);
        assert_eq!(scrolled(10, 3, 5, 100), 3);
        // Fewer rows than before: the top comes back.
        assert_eq!(scrolled(10, 0, 5, 3), 0);
    }

    #[test]
    fn centred_is_a_box_in_the_middle() {
        let area = Rect::new(0, 0, 100, 30);
        let frame = |lines, centred, bottom| Frame {
            lines,
            centred,
            bottom,
        };
        let placed = Placed::of(area, frame(Some(5), true, false));
        assert_eq!(placed.outer, Rect::new(20, 11, 60, 8));
        assert_eq!(placed.inner, Rect::new(21, 12, 58, 6));
        assert_eq!(placed.rows(), 5);
        let placed = Placed::of(area, frame(Some(5), false, true));
        assert_eq!(
            (placed.outer, placed.border),
            (Rect::new(0, 24, 100, 6), false)
        );
        let placed = Placed::of(area, frame(None, false, false));
        assert_eq!(placed.rows(), 29);
        // Too small for a border: none.
        let placed = Placed::of(Rect::new(0, 0, 2, 2), frame(None, true, false));
        assert!(!placed.border);
    }
}
