//! A tree of kernel components in a pane.
//!
//! [`ComponentPane`] holds a kernel of its own with one view the size of
//! the pane's inside. Each draw renders that view and copies it in. The
//! pane hands the kernel what tiling hands it:
//!
//! - every key but tiling's `$mod` keys, which stay with tiling
//! - the mouse, from the pane's inside top-left
//! - the pane's focus, as the kernel's focus events, so a pane you've
//!   left draws no focus and no cursor
//! - pastes, and the pane's size
//! - the theme tiling draws in, so a theme change reaches the tree
//! - the clock: the kernel's next tick is the pane's [`Component::due`],
//!   so the host wakes for `use_tick_when` and tasks
//!
//! The kernel's cursor ([`i3tui_kernel::Canvas::cursor_at`]) becomes the
//! pane's, so a hosted Input shows the terminal's cursor where you type.
//!
//! ```
//! use i3tui_kernel::Text;
//! use i3tui_tiles::{Component, ComponentPane, NoApp};
//!
//! let pane = ComponentPane::new("hello", Text::new("Hello"));
//! assert_eq!(Component::<NoApp>::title(&pane), "hello");
//! ```

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use i3tui_kernel::{
    CursorShape, Cx, Element, Event, HandedKeys, Kernel, KeyCode, KeyEvent, Mods, MouseButton,
    MouseEvent, MouseKind, Provider, Sender, ViewId, Viewport, component,
};
use i3tui_theme::{Rgb, Source, ThemeProvider};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{self as term, KeyModifiers, MouseEventKind};
use ratatui::layout::{Position, Rect};
use ratatui::style::Color;

use crate::app::App;
use crate::component::{Component, Outcome, PaneCtx, PaneView};
use crate::keys::{Chord, Key};
use crate::theme::Theme;

/// What the hosted kernel's clock reads: the time since it started.
pub type Clock = Rc<dyn Fn() -> Duration>;

/// A pane that shows a tree of kernel components.
pub struct ComponentPane {
    title: String,
    kernel: RefCell<Kernel>,
    view: ViewId,
    viewport: Viewport,
    /// What the view drew last, at its own size, from 0, 0.
    screen: RefCell<Buffer>,
    /// Where the pane's inside was last drawn on the screen.
    origin: Position,
    clock: Clock,
    /// The pane's focus as the kernel was last told it.
    focused: Option<bool>,
    /// Where the pointer last was, for a wheel turned with no place.
    pointer: Cell<(u16, u16)>,
    /// The theme the tree draws in, and how to tell it it changed.
    theme: Rc<ThemeSlot>,
    /// The tiling theme it was last handed.
    handed: Option<Theme>,
    /// Keys sent once the first frame is drawn.
    first: Vec<KeyEvent>,
    /// What a session saves of it, to make it again.
    saved: serde_json::Value,
    /// What the tree tells of the pane: keys for help.
    notes: i3tui_components::PaneNotes,
    /// What its components copy, handed on as [`Outcome::Copy`].
    clipboard: i3tui_kernel::Clipboard,
    /// The URLs its components follow, handed on as [`Outcome::Browse`].
    browser: i3tui_kernel::Browser,
    /// Keys no component took, for the host to hand on.
    unheard: Rc<RefCell<Vec<KeyEvent>>>,
}

impl ComponentPane {
    /// `root` in a pane titled `title`, its clock started now.
    #[must_use]
    pub fn new(title: impl Into<String>, root: impl Into<Element>) -> Self {
        let started = Instant::now();
        let mut kernel = Kernel::new();
        let theme = Rc::new(ThemeSlot::default());
        let notes = i3tui_components::PaneNotes::default();
        let clipboard = i3tui_kernel::Clipboard::new();
        let browser = i3tui_kernel::Browser::new();
        let unheard = Rc::new(RefCell::new(Vec::new()));
        let root = component(
            themed,
            Themed {
                slot: Rc::clone(&theme),
                child: Rc::new(root.into()),
                notes: notes.clone(),
                clipboard: clipboard.clone(),
                browser: browser.clone(),
                unheard: Rc::clone(&unheard),
            },
        );
        let viewport = Viewport::new(1, 1);
        let view = kernel.add_view(root, viewport);
        Self {
            title: title.into(),
            kernel: RefCell::new(kernel),
            view,
            viewport,
            screen: RefCell::new(Buffer::empty(Rect::new(0, 0, 1, 1))),
            origin: Position::new(0, 0),
            clock: Rc::new(move || started.elapsed()),
            focused: None,
            pointer: Cell::new((0, 0)),
            theme,
            handed: None,
            first: Vec::new(),
            saved: serde_json::Value::Null,
            notes,
            clipboard,
            browser,
            unheard,
        }
    }

    /// The keys sent since last asked that no component took, Tab aside,
    /// oldest first: a host hands them on, to the program behind the
    /// pane say.
    #[must_use]
    pub fn take_unheard(&self) -> Vec<KeyEvent> {
        std::mem::take(&mut *self.unheard.borrow_mut())
    }

    /// What a key or a click did: a copy its components asked for, a
    /// link they followed, else taken. A link followed with a copy waits
    /// for the next one.
    fn outcome<A: App>(&self) -> Outcome<A> {
        if let Some(text) = self.clipboard.take() {
            return Outcome::Copy(text);
        }
        self.browser
            .take()
            .map_or(Outcome::Handled, Outcome::Browse)
    }

    /// With its components' keys remapped as `keymap` says.
    #[must_use]
    pub fn with_keymap(self, keymap: i3tui_kernel::Keymap) -> Self {
        self.kernel.borrow_mut().set_keymap(keymap);
        self
    }

    /// Its components' keys remapped as `keymap` says, from the next key.
    pub fn set_keymap(&self, keymap: i3tui_kernel::Keymap) {
        self.kernel.borrow_mut().set_keymap(keymap);
    }

    /// With its clock read from `clock`, a test's or a picture's.
    #[must_use]
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// With the kernel's own keys for moving round its tree on or off
    /// ([`Kernel::set_tree_keys`]). On by default. A host that hands on
    /// what [`ComponentPane::take_unheard`] gives turns them off, else
    /// such a key, a digit say, is both its program's and the tree's.
    #[must_use]
    pub fn tree_keys(self, on: bool) -> Self {
        self.kernel.borrow_mut().set_tree_keys(on);
        self
    }

    /// With `wake` called from the kernel's own threads when something
    /// lands, a shell's output say, so the host draws again.
    #[must_use]
    pub fn with_waker(self, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.kernel.borrow_mut().set_waker(wake);
        self
    }

    /// With the first thing you can focus focused once it first draws.
    #[must_use]
    pub fn focus_first(self) -> Self {
        self.then(KeyEvent::new(KeyCode::Tab, Mods::NONE))
    }

    /// With `key` sent once it first draws, after any before it.
    #[must_use]
    pub fn then(mut self, key: KeyEvent) -> Self {
        self.first.push(key);
        self
    }

    /// With `saved` as what a session keeps of it, handed back to make it
    /// again when the session is restored. Nothing by default.
    #[must_use]
    pub fn saved(mut self, saved: serde_json::Value) -> Self {
        self.saved = saved;
        self
    }

    /// Its kernel's view, for [`ComponentPane::with_kernel`].
    #[must_use]
    pub const fn view(&self) -> ViewId {
        self.view
    }

    /// What keys mean in its tree now: `Visual` while a table in it
    /// chooses rows, `Input` while a field takes text.
    #[must_use]
    pub fn key_mode(&self) -> i3tui_kernel::KeyMode {
        self.kernel.borrow().key_mode(self.view)
    }

    /// Runs `f` on its kernel, its clock set to now first.
    pub fn with_kernel<R>(&self, f: impl FnOnce(&mut Kernel) -> R) -> R {
        let mut kernel = self.kernel.borrow_mut();
        kernel.advance((self.clock)());
        f(&mut kernel)
    }

    /// Brings its tree up to date with no host drawing it: laid out at
    /// `width` × `height` if it was never drawn, its first keys sent, and
    /// what landed since its last frame drawn. A host calls it before it
    /// hands on a key or a command for a pane no one is looking at (a
    /// session with no client), so they reach a tree that's there.
    pub fn draw_unseen(&mut self, width: u16, height: u16) {
        let kernel = self.kernel.get_mut();
        kernel.advance((self.clock)());
        let viewport = Viewport::new(width.max(1), height.max(1));
        if self.viewport == Viewport::new(1, 1) && viewport != self.viewport {
            self.viewport = viewport;
            kernel.resize(self.view, viewport);
            *self.screen.get_mut() =
                Buffer::empty(Rect::new(0, 0, viewport.width, viewport.height));
        }
        let screen = self.screen.get_mut();
        kernel.frame(self.view, screen);
        for key in self.first.drain(..) {
            kernel.event(self.view, Event::Key(key));
            kernel.frame(self.view, screen);
        }
        for _ in 0..4 {
            if !kernel.needs_frame() {
                break;
            }
            kernel.frame(self.view, screen);
        }
    }

    fn send(&self, event: Event) {
        let view = self.view;
        self.with_kernel(|kernel| kernel.event(view, event));
    }

    /// Tells the kernel the pane's focus when it changed.
    fn focus(&mut self, focused: bool) {
        if self.focused != Some(focused) {
            self.focused = Some(focused);
            self.send(if focused {
                Event::FocusGained
            } else {
                Event::FocusLost
            });
        }
    }
}

impl<A: App> Component<A> for ComponentPane {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.title)
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, pane: &PaneView<'_>) {
        if area.is_empty() {
            return;
        }
        self.focus(pane.focused);
        self.origin = area.as_position();
        let now = (self.clock)();
        let kernel = self.kernel.get_mut();
        kernel.advance(now);
        let viewport = Viewport::new(area.width, area.height);
        if viewport != self.viewport {
            self.viewport = viewport;
            kernel.resize(self.view, viewport);
            *self.screen.get_mut() = Buffer::empty(Rect::new(0, 0, area.width, area.height));
        }
        let screen = self.screen.get_mut();
        kernel.frame(self.view, screen);
        if !self.first.is_empty() {
            for key in self.first.drain(..) {
                kernel.event(self.view, Event::Key(key));
                kernel.frame(self.view, screen);
            }
            // A feed read on another thread may need a frame or two more.
            for _ in 0..4 {
                if !kernel.needs_frame() {
                    break;
                }
                kernel.frame(self.view, screen);
            }
        }
        for y in 0..area.height {
            for x in 0..area.width {
                if let (Some(to), Some(from)) =
                    (buf.cell_mut((area.x + x, area.y + y)), screen.cell((x, y)))
                {
                    *to = from.clone();
                }
            }
        }
    }

    fn stale(&self) -> bool {
        self.with_kernel(|kernel| {
            if !kernel.needs_frame() {
                return false;
            }
            // A pane in a hidden tab or workspace isn't drawn. Its frame
            // is taken here, else its tick stays due and the host wakes
            // for it again at once, round and round.
            kernel.frame(self.view, &mut self.screen.borrow_mut());
            true
        })
    }

    fn due(&self) -> Option<Duration> {
        let now = (self.clock)();
        let due = self.kernel.borrow().next_deadline()?;
        Some(due.saturating_sub(now))
    }

    fn focus_lost(&mut self) {
        self.focus(false);
    }

    fn set_keymap(&mut self, keymap: &i3tui_kernel::Keymap) {
        self.kernel.borrow_mut().set_keymap(keymap.clone());
    }

    fn set_theme(&mut self, theme: &Theme) {
        if self.handed.as_ref() == Some(theme) {
            return;
        }
        self.handed = Some(*theme);
        self.theme.set(kernel_theme(theme), theme.zone);
    }

    fn cursor(&self) -> Option<Position> {
        let at = self.kernel.borrow().cursor(self.view)?;
        Some(Position::new(
            self.origin.x.saturating_add(at.x),
            self.origin.y.saturating_add(at.y),
        ))
    }

    fn cursor_shape(&self) -> CursorShape {
        self.kernel
            .borrow()
            .cursor(self.view)
            .map_or(CursorShape::Bar, |at| at.shape)
    }

    fn shown_mode(&self) -> i3tui_kernel::KeyMode {
        self.key_mode()
    }

    fn raw_keys(&self) -> bool {
        true
    }

    fn takes_paste(&self) -> bool {
        true
    }

    fn own_keys(&self) -> Vec<(String, String)> {
        // A linked program's keys, as it told them, or the focused
        // component's, as the kernel remaps them.
        let told = self.notes.keys();
        if !told.is_empty() {
            return told;
        }
        self.kernel
            .borrow()
            .focused_keys(self.view)
            .into_iter()
            .map(|hint| (hint.keys.join(", "), hint.does.to_owned()))
            .collect()
    }

    fn save(&self) -> serde_json::Value {
        self.saved.clone()
    }

    fn key(&mut self, chord: Chord, _pane: &mut PaneCtx<'_>) -> Outcome<A> {
        self.send(Event::Key(key_event(chord)));
        self.outcome()
    }

    fn paste(&mut self, text: &str, _pane: &mut PaneCtx<'_>) {
        self.send(Event::Paste(text.to_owned()));
    }

    fn mouse(&mut self, mouse: term::MouseEvent) -> bool {
        let Some(event) = mouse_event(mouse) else {
            return false;
        };
        self.pointer.set((event.x, event.y));
        self.send(Event::Mouse(event));
        true
    }

    fn asked(&mut self) -> Outcome<A> {
        self.outcome()
    }

    fn click(&mut self, at: Position, _double: bool, _pane: &mut PaneCtx<'_>) -> Outcome<A> {
        // A click on a pane that wasn't focused: tiling focused it, and
        // the press and release go to what's under it, as in one that was.
        self.focus(true);
        self.pointer.set((at.x, at.y));
        for kind in [MouseKind::Down, MouseKind::Up] {
            let event = MouseEvent::new(kind, at.x, at.y).with_button(MouseButton::Left);
            self.send(Event::Mouse(event));
        }
        self.outcome()
    }

    fn scroll_at(
        &mut self,
        at: Position,
        down: bool,
        lines: usize,
        pane: &mut PaneCtx<'_>,
    ) -> Outcome<A> {
        self.pointer.set((at.x, at.y));
        Component::<A>::scroll(self, down, lines, pane)
    }

    fn scroll(&mut self, down: bool, lines: usize, _pane: &mut PaneCtx<'_>) -> Outcome<A> {
        let kind = if down {
            MouseKind::ScrollDown
        } else {
            MouseKind::ScrollUp
        };
        let (x, y) = self.pointer.get();
        for _ in 0..lines {
            self.send(Event::Mouse(MouseEvent::new(kind, x, y)));
        }
        self.outcome()
    }
}

/// The theme a hosted tree draws in, and the root's sender, posted to
/// when it changes so the root renders again.
#[derive(Default)]
struct ThemeSlot {
    theme: RefCell<Option<i3tui_theme::Theme>>,
    zone: std::cell::Cell<i3tui_theme::Zone>,
    root: RefCell<Option<Sender>>,
}

impl ThemeSlot {
    fn set(&self, theme: i3tui_theme::Theme, zone: i3tui_theme::Zone) {
        *self.theme.borrow_mut() = Some(theme);
        self.zone.set(zone);
        if let Some(root) = self.root.borrow().as_ref() {
            root.post(Box::new(ThemeChanged));
        }
    }
}

/// Posted to the root when the theme changed.
struct ThemeChanged;

/// The root's props: the slot, and the tree it wraps.
#[derive(Clone)]
struct Themed {
    slot: Rc<ThemeSlot>,
    child: Rc<Element>,
    notes: i3tui_components::PaneNotes,
    clipboard: i3tui_kernel::Clipboard,
    browser: i3tui_kernel::Browser,
    unheard: Rc<RefCell<Vec<KeyEvent>>>,
}

impl PartialEq for Themed {
    // Elements can't be compared, so the same ones are the same props.
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.slot, &other.slot) && Rc::ptr_eq(&self.child, &other.child)
    }
}

/// The hosted tree under the theme tiling draws in.
fn themed(cx: &mut Cx, props: &Themed) -> Element {
    let _ = cx.use_posted::<ThemeChanged>();
    if props.slot.root.borrow().is_none() {
        *props.slot.root.borrow_mut() = Some(cx.sender());
    }
    let theme = props.slot.theme.borrow().clone().unwrap_or_default();
    // Tiling kept the keys that are its own before it sends one here,
    // so a key held with `$mod` is the tree's: a shell's Alt+b say.
    let hands = Provider::new(props.clipboard.clone())
        .child(Provider::new(props.browser.clone()).child((*props.child).clone()));
    let told = Provider::new(props.notes.clone()).child(hands);
    let keys = Provider::new(HandedKeys).child(told);
    // The config's `timezone`, for every time the tree shows.
    let zoned = Provider::new(props.slot.zone.get()).child(keys);
    // A key that gets up here no component took: kept for the host, and
    // still not taken, so Tab moves the focus as ever.
    let unheard = Rc::clone(&props.unheard);
    Element::from(ThemeProvider::new(theme).child(zoned))
        .transparent()
        .on_key(move |key: &KeyEvent| {
            let tab = matches!(key.code, KeyCode::Tab | KeyCode::BackTab);
            if !tab {
                unheard.borrow_mut().push(*key);
            }
            i3tui_kernel::Handled::No
        })
}

/// The tiling theme as the kernel's: each role in the colour tiling draws
/// it in. A role in a colour that's no RGB, a terminal's own say, keeps
/// the built-in theme's.
///
/// Tiling's selected colour is a chip's, bright with dark text on it. The
/// kernel's is a ground the theme's text sits on, so it's mixed towards
/// the ground until the text reads on it.
pub(crate) fn kernel_theme(theme: &Theme) -> i3tui_theme::Theme {
    i3tui_theme::Role::all().fold(i3tui_theme::Theme::default(), |kernel, role| {
        let colour = match role {
            i3tui_theme::Role::Selected => readable_ground(theme),
            _ => theme.colour(role),
        };
        match colour {
            Color::Rgb(r, g, b) => kernel.with_role(role, Source::Rgb(Rgb(r, g, b))),
            Color::Reset => kernel.with_role(role, Source::Clear),
            _ => kernel,
        }
    })
}

/// The theme tiling's own chrome draws its components in: as a pane's,
/// but the row you're on (the cursor's tint, in a finder's list) in
/// tiling's selected colour, `client.selected` as the config set it,
/// mixed towards the ground until the cursor's text (the scope's glow)
/// reads on it.
pub(crate) fn chrome_theme(theme: &Theme) -> i3tui_theme::Theme {
    use i3tui_theme::Role;
    let kernel = kernel_theme(theme);
    let (glow, ground) = (theme.colour(Role::Scope), theme.colour(Role::Ground));
    let selected = theme.colour(Role::Selected);
    let readable = (0..=10)
        .map(|step| i3tui_theme::mix(selected, ground, step * 10))
        .find(|colour| i3tui_theme::contrast(glow, *colour) >= 4.5);
    match readable {
        Some(Color::Rgb(r, g, b)) => kernel.with_role(Role::Column, Source::Rgb(Rgb(r, g, b))),
        _ => kernel,
    }
}

/// Tiling's selected colour, mixed towards its ground until the theme's
/// text reads on it (4.5:1).
fn readable_ground(theme: &Theme) -> Color {
    use i3tui_theme::Role;
    let (text, ground) = (theme.colour(Role::Text), theme.colour(Role::Ground));
    let selected = theme.colour(Role::Selected);
    (0..=10)
        .map(|step| i3tui_theme::mix(selected, ground, step * 10))
        .find(|colour| i3tui_theme::contrast(text, *colour) >= 4.5)
        .unwrap_or(ground)
}

/// The tiling manager's key as the kernel's. Letters come lower case with
/// Shift held, and the kernel wants them upper case, as a terminal sends
/// them.
pub(crate) fn key_event(chord: Chord) -> KeyEvent {
    let code = match chord.key {
        Key::Char(c) if chord.shift && c.is_alphabetic() => {
            KeyCode::Char(c.to_uppercase().next().unwrap_or(c))
        }
        Key::Char(c) => KeyCode::Char(c),
        Key::Space => KeyCode::Char(' '),
        Key::Enter => KeyCode::Enter,
        Key::Esc => KeyCode::Esc,
        Key::Tab if chord.shift => KeyCode::BackTab,
        Key::Tab => KeyCode::Tab,
        Key::Backspace => KeyCode::Backspace,
        Key::Delete => KeyCode::Delete,
        Key::Left => KeyCode::Left,
        Key::Right => KeyCode::Right,
        Key::Up => KeyCode::Up,
        Key::Down => KeyCode::Down,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
        Key::F(n) => KeyCode::F(n),
        Key::Insert => KeyCode::Insert,
    };
    let mut mods = Mods::NONE;
    // Shift on a character is in the character already, `?` or `A`.
    let shifted = chord.shift && !matches!(chord.key, Key::Char(_) | Key::Space | Key::Tab);
    for (held, add) in [
        (chord.ctrl, Mods::CTRL),
        (chord.alt || chord.modifier, Mods::ALT),
        (shifted, Mods::SHIFT),
    ] {
        if held {
            mods |= add;
        }
    }
    KeyEvent::new(code, mods)
}

/// The terminal's mouse event, from the pane's inside top-left, as the
/// kernel's.
pub(crate) fn mouse_event(mouse: term::MouseEvent) -> Option<MouseEvent> {
    let button = |b: term::MouseButton| match b {
        term::MouseButton::Left => MouseButton::Left,
        term::MouseButton::Right => MouseButton::Right,
        term::MouseButton::Middle => MouseButton::Middle,
    };
    let (kind, b) = match mouse.kind {
        MouseEventKind::Down(b) => (MouseKind::Down, button(b)),
        MouseEventKind::Up(b) => (MouseKind::Up, button(b)),
        MouseEventKind::Drag(b) => (MouseKind::Drag, button(b)),
        MouseEventKind::Moved => (MouseKind::Move, MouseButton::Left),
        MouseEventKind::ScrollDown => (MouseKind::ScrollDown, MouseButton::Left),
        MouseEventKind::ScrollUp => (MouseKind::ScrollUp, MouseButton::Left),
        _ => return None,
    };
    let mut event = MouseEvent::new(kind, mouse.column, mouse.row).with_button(b);
    for (from, to) in [
        (KeyModifiers::SHIFT, Mods::SHIFT),
        (KeyModifiers::CONTROL, Mods::CTRL),
        (KeyModifiers::ALT, Mods::ALT),
    ] {
        if mouse.modifiers.contains(from) {
            event.mods |= to;
        }
    }
    Some(event)
}

#[cfg(test)]
mod tests {
    use i3tui_kernel::{Event, KeyCode, KeyEvent, Mods};

    use super::ComponentPane;

    /// A pane no host has drawn is laid out by `draw_unseen`, so a key
    /// sent to it then reaches its component.
    #[test]
    fn a_pane_never_drawn_takes_keys_once_drawn_unseen() {
        let pressed = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = std::rc::Rc::clone(&pressed);
        let button = i3tui_components::Button::new("Go")
            .autofocus(true)
            .on_press(move || seen.set(true));
        let mut pane = ComponentPane::new("t", button);
        pane.draw_unseen(20, 3);
        assert_eq!(pane.screen.borrow().area.width, 20, "laid out at its size");
        pane.send(Event::Key(KeyEvent::new(KeyCode::Enter, Mods::NONE)));
        assert!(pressed.get(), "Enter pressed the button");
    }

    /// A key no component takes is kept for the host; one a component
    /// takes, and Tab, are not.
    #[test]
    fn keys_no_component_takes_are_kept_for_the_host() {
        let pressed = std::rc::Rc::new(std::cell::Cell::new(false));
        let seen = std::rc::Rc::clone(&pressed);
        let button = i3tui_components::Button::new("Go")
            .autofocus(true)
            .on_press(move || seen.set(true));
        let pane = ComponentPane::new("t", button);
        let (view, mut screen) = (pane.view, pane.screen.borrow().clone());
        pane.with_kernel(|kernel| {
            kernel.resize(view, i3tui_kernel::Viewport::new(20, 3));
            screen = ratatui::buffer::Buffer::empty(ratatui::layout::Rect::new(0, 0, 20, 3));
            kernel.frame(view, &mut screen);
            kernel.frame(view, &mut screen);
        });
        for code in [KeyCode::Char('z'), KeyCode::Enter, KeyCode::Tab] {
            pane.send(Event::Key(KeyEvent::new(code, Mods::NONE)));
        }
        assert!(pressed.get(), "Enter pressed the button");
        let codes: Vec<KeyCode> = pane.take_unheard().iter().map(|k| k.code).collect();
        assert_eq!(codes, [KeyCode::Char('z')]);
        assert_eq!(pane.take_unheard(), Vec::<KeyEvent>::new());
    }

    /// With the tree's keys off, a digit is the host's alone: it makes no
    /// count, so the next key comes once.
    #[test]
    fn with_the_tree_s_keys_off_a_digit_is_the_host_s_alone() {
        for (on, times) in [(true, 5), (false, 1)] {
            let heard = std::rc::Rc::new(std::cell::Cell::new(0));
            let seen = std::rc::Rc::clone(&heard);
            let root = i3tui_kernel::Element::from(i3tui_kernel::Text::new("a"))
                .focusable(true)
                .on_key(move |key| {
                    if key.code != KeyCode::Char('j') {
                        return i3tui_kernel::Handled::No;
                    }
                    seen.set(key.repeat);
                    i3tui_kernel::Handled::Yes
                });
            let mut pane = ComponentPane::new("t", root).tree_keys(on).focus_first();
            pane.draw_unseen(20, 3);
            for c in ['5', 'j'] {
                pane.send(Event::Key(KeyEvent::new(KeyCode::Char(c), Mods::NONE)));
            }
            assert_eq!(heard.get(), times);
            assert_eq!(pane.take_unheard().len(), 1, "the digit");
        }
    }

    /// With the tree's keys off, `[`, `]` and `gt` in tabs are the host's
    /// alone, the tabs staying where they are.
    #[test]
    fn with_the_tree_s_keys_off_the_tabs_keys_are_the_host_s_alone() {
        for (on, moved) in [(true, 3), (false, 0)] {
            let heard = std::rc::Rc::new(std::cell::Cell::new(0));
            let seen = std::rc::Rc::clone(&heard);
            let tabs = ["One", "Two", "Three"]
                .into_iter()
                .fold(i3tui_components::Tabs::new(), |tabs, name| {
                    tabs.tab(name, i3tui_kernel::Text::new(name))
                })
                .on_change(move |_| seen.set(seen.get() + 1));
            let mut pane = ComponentPane::new("t", tabs).tree_keys(on).focus_first();
            pane.draw_unseen(40, 5);
            for c in ['[', ']', 'g', 't'] {
                pane.send(Event::Key(KeyEvent::new(KeyCode::Char(c), Mods::NONE)));
            }
            assert_eq!(heard.get(), moved);
            assert_eq!(pane.take_unheard().len(), 4, "the host gets them");
        }
    }

    /// Rows pushed to a pane nobody looks at are there once it's drawn
    /// unseen, so the key sent next acts on them.
    #[test]
    fn rows_pushed_before_draw_unseen_take_the_next_key() {
        for _ in 0..200 {
            let (out, changes) = i3tui_components::feed_channel();
            let picked = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
            let told = std::rc::Rc::clone(&picked);
            let table = i3tui_components::StreamTable::new([i3tui_components::Column::new("Name")])
                .stream(changes)
                .autofocus(true)
                .on_pick(move |key| key.clone_into(&mut told.borrow_mut()));
            let mut pane = ComponentPane::new("t", table);
            pane.draw_unseen(40, 8);
            out.send(serde_json::json!({"rows": [
                {"key": "a", "name": "Red"}, {"key": "b", "name": "Blue"}
            ]}));
            pane.draw_unseen(40, 8);
            pane.send(Event::Key(KeyEvent::new(KeyCode::Char('j'), Mods::NONE)));
            pane.send(Event::Key(KeyEvent::new(KeyCode::Enter, Mods::NONE)));
            assert_eq!(*picked.borrow(), "b");
        }
    }
}
