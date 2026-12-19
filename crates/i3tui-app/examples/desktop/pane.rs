//! A kernel element in a tiling pane. The pane holds a kernel of its own
//! with one view the size of the pane's inside. Each draw renders that
//! view into a buffer and copies it in. Every key the tiling manager
//! hands the pane goes to the kernel as its event, and the mouse does too.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i3tui_components::Look;
use i3tui_kernel::{
    Element, Event, Kernel, KeyCode, KeyEvent, Mods, MouseButton, MouseEvent, MouseKind, Provider,
    ViewId, Viewport,
};
use i3tui_theme::{Theme, ThemeProvider};
use i3tui_tiles::{Chord, Component, Key, Outcome, PaneCtx, PaneView};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{self as term, KeyModifiers, MouseEventKind};
use ratatui::layout::Rect;

/// What the kernel's clock reads: the time since the desktop started.
pub(crate) type Clock = Rc<dyn Fn() -> Duration>;

/// A tiling pane that shows a kernel element.
pub(crate) struct KernelPane {
    title: String,
    kernel: RefCell<Kernel>,
    view: ViewId,
    viewport: Viewport,
    /// What the view drew last, at its own size, from 0, 0.
    screen: Buffer,
    clock: Clock,
    /// Keys sent once the first frame is drawn: a Tab to focus the
    /// element, and whatever it should open with.
    first: Vec<KeyEvent>,
}

impl KernelPane {
    /// `root` in a pane titled `title`. `wake` is called from the kernel's
    /// own threads when something lands, a shell's output say. `still`
    /// stops spinners and shimmers, for a picture.
    pub(crate) fn new(
        title: &str,
        root: impl Into<Element>,
        clock: Clock,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
        still: bool,
    ) -> Self {
        let mut kernel = Kernel::new();
        if let Some(wake) = wake {
            kernel.set_waker(wake);
        }
        let look = Look {
            plain: false,
            still,
        };
        let root =
            ThemeProvider::new(Theme::default()).child(Provider::new(look).child(root.into()));
        let viewport = Viewport::new(1, 1);
        let view = kernel.add_view(root.into(), viewport);
        Self {
            title: title.to_owned(),
            kernel: RefCell::new(kernel),
            view,
            viewport,
            screen: Buffer::empty(Rect::new(0, 0, 1, 1)),
            clock,
            first: vec![KeyEvent::new(KeyCode::Tab, Mods::NONE)],
        }
    }

    /// And `key` sent after the first frame, after the Tab that focuses.
    pub(crate) fn then(mut self, key: KeyEvent) -> Self {
        self.first.push(key);
        self
    }

    fn send(&self, event: Event) {
        let mut kernel = self.kernel.borrow_mut();
        kernel.advance((self.clock)());
        kernel.event(self.view, event);
    }
}

impl Component for KernelPane {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.title)
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, _pane: &PaneView<'_>) {
        if area.is_empty() {
            return;
        }
        let kernel = self.kernel.get_mut();
        kernel.advance((self.clock)());
        let viewport = Viewport::new(area.width, area.height);
        if viewport != self.viewport {
            self.viewport = viewport;
            kernel.resize(self.view, viewport);
            self.screen = Buffer::empty(Rect::new(0, 0, area.width, area.height));
        }
        kernel.frame(self.view, &mut self.screen);
        if !self.first.is_empty() {
            for key in self.first.drain(..) {
                kernel.event(self.view, Event::Key(key));
                kernel.frame(self.view, &mut self.screen);
            }
            // A feed read on another thread may need a frame or two more.
            for _ in 0..4 {
                if !kernel.needs_frame() {
                    break;
                }
                kernel.frame(self.view, &mut self.screen);
            }
        }
        for y in 0..area.height {
            for x in 0..area.width {
                buf[(area.x + x, area.y + y)] = self.screen[(x, y)].clone();
            }
        }
    }

    fn stale(&self) -> bool {
        let mut kernel = self.kernel.borrow_mut();
        kernel.advance((self.clock)());
        kernel.needs_frame()
    }

    fn raw_keys(&self) -> bool {
        true
    }

    fn takes_paste(&self) -> bool {
        true
    }

    fn key(&mut self, chord: Chord, _pane: &mut PaneCtx<'_>) -> Outcome {
        if let Some(key) = key_event(chord) {
            self.send(Event::Key(key));
        }
        Outcome::Handled
    }

    fn paste(&mut self, text: &str, _pane: &mut PaneCtx<'_>) {
        self.send(Event::Paste(text.to_owned()));
    }

    fn mouse(&mut self, mouse: term::MouseEvent) -> bool {
        let Some(event) = mouse_event(mouse) else {
            return false;
        };
        self.send(Event::Mouse(event));
        true
    }

    fn scroll(&mut self, down: bool, lines: usize, _pane: &mut PaneCtx<'_>) -> Outcome {
        let kind = if down {
            MouseKind::ScrollDown
        } else {
            MouseKind::ScrollUp
        };
        for _ in 0..lines {
            self.send(Event::Mouse(MouseEvent::new(kind, 0, 0)));
        }
        Outcome::Handled
    }
}

/// The tiling manager's key as the kernel's. Letters come lower case with
/// Shift held, and the kernel wants them upper case, as a terminal sends
/// them. Insert has no kernel key.
fn key_event(chord: Chord) -> Option<KeyEvent> {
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
        Key::Insert => return None,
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
    Some(KeyEvent::new(code, mods))
}

/// The terminal's mouse event, from the pane's top left, as the kernel's.
fn mouse_event(mouse: term::MouseEvent) -> Option<MouseEvent> {
    let button = |b: term::MouseButton| match b {
        term::MouseButton::Left => MouseButton::Left,
        term::MouseButton::Right => MouseButton::Right,
        term::MouseButton::Middle => MouseButton::Middle,
    };
    let (kind, b) = match mouse.kind {
        MouseEventKind::Down(b) => (MouseKind::Down, button(b)),
        MouseEventKind::Up(b) => (MouseKind::Up, button(b)),
        MouseEventKind::Drag(b) => (MouseKind::Drag, button(b)),
        MouseEventKind::ScrollDown => (MouseKind::ScrollDown, MouseButton::Left),
        MouseEventKind::ScrollUp => (MouseKind::ScrollUp, MouseButton::Left),
        _ => return None,
    };
    let mut event = MouseEvent::new(kind, mouse.column, mouse.row).with_button(b);
    if mouse.modifiers.contains(KeyModifiers::CONTROL) {
        event.mods |= Mods::CTRL;
    }
    if mouse.modifiers.contains(KeyModifiers::ALT) {
        event.mods |= Mods::ALT;
    }
    Some(event)
}
