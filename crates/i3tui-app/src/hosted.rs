//! A kernel root in the loop: the terminal's keys, mouse and pastes as
//! the kernel's events, its frames drawn at the terminal's size.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use i3tui_kernel::{
    BusCx, Event, Handled, Kernel, KeyCode, KeyEvent, Mods, Module, MouseButton, MouseEvent,
    MouseKind, Registry, ViewId, Viewport,
};
use ratatui::crossterm::event::{self as term, KeyEventKind, KeyModifiers, MouseEventKind};

use crate::turn::Turned;

/// One view of a kernel, run until `q` or `Ctrl+C` comes through with
/// nothing to take it.
pub(crate) struct Hosted {
    kernel: Kernel,
    view: ViewId,
    viewport: Viewport,
    /// What the kernel's clock counts from.
    started: Instant,
    /// Set by [`Quit`]'s keymap.
    quit: Rc<Cell<bool>>,
    exiting: bool,
}

impl Hosted {
    /// Runs `view` of `kernel`, drawn at `viewport` until the terminal
    /// says otherwise. `quit` is what [`Quit`] sets.
    pub(crate) fn new(
        kernel: Kernel,
        view: ViewId,
        viewport: Viewport,
        quit: Rc<Cell<bool>>,
    ) -> Self {
        Self {
            kernel,
            view,
            viewport,
            started: Instant::now(),
            quit,
            exiting: false,
        }
    }

    /// Sets the kernel's clock to `now`.
    fn advance(&mut self, now: Instant) {
        self.kernel
            .advance(now.saturating_duration_since(self.started));
    }
}

impl Turned for Hosted {
    fn wake_with(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.kernel.set_waker(wake);
    }

    fn minute(&mut self, _: &str) {}

    /// While the kernel needs a frame the loop draws one each
    /// [`crate::turn::FRAME`]: something moves, or a tick is due.
    fn animating(&mut self, now: Instant) -> bool {
        self.advance(now);
        self.kernel.needs_frame()
    }

    fn stale(&mut self) -> bool {
        false
    }

    fn due(&self, now: Instant) -> Option<Duration> {
        let since = now.saturating_duration_since(self.started);
        self.kernel
            .next_deadline()
            .map(|due| due.saturating_sub(since))
    }

    fn view(&mut self, frame: &mut ratatui::Frame<'_>) {
        // A resize only sets a flag in the queue, so the size is read here.
        let area = frame.area();
        let viewport = Viewport::new(area.width, area.height);
        if viewport != self.viewport {
            self.viewport = viewport;
            self.kernel.resize(self.view, viewport);
        }
        self.kernel.frame(self.view, frame.buffer_mut());
    }

    fn take_clipboard(&mut self) -> Option<String> {
        None
    }

    fn copy_refused(&mut self, _: String) {}

    fn take_browse(&mut self) -> Option<String> {
        None
    }

    fn browse_refused(&mut self, _: &str) {}

    fn record(&mut self, _: Instant, _: Instant, _: Option<Instant>) {}

    fn hand(&mut self, read: &term::Event, now: Instant) -> bool {
        let Some(event) = kernel_event(read) else {
            return false;
        };
        // Double clicks are timed by the kernel's clock.
        self.advance(now);
        self.kernel.event(self.view, event);
        if self.quit.get() {
            self.exiting = true;
        }
        true
    }

    fn tick(&mut self, now: Instant) -> bool {
        self.advance(now);
        false
    }

    fn exiting(&self) -> bool {
        self.exiting || self.quit.get()
    }

    fn exit(&mut self) {
        self.exiting = true;
    }

    fn save(&mut self) {}
}

/// The runner's own keymap, after every other module's: `q` or `Ctrl+C`
/// that nothing focused took ends the run.
pub(crate) struct Quit(pub(crate) Rc<Cell<bool>>);

impl Module for Quit {
    fn name(&self) -> &'static str {
        "i3tui-app"
    }

    fn register(&self, reg: &mut Registry) {
        let quit = Rc::clone(&self.0);
        reg.fallback(move |key: &KeyEvent, _: &mut BusCx| {
            let quits = matches!(
                (key.code, key.mods),
                (KeyCode::Char('q'), Mods::NONE) | (KeyCode::Char('c'), Mods::CTRL)
            );
            if quits {
                quit.set(true);
                Handled::Yes
            } else {
                Handled::No
            }
        });
    }
}

/// The terminal's event as the kernel's. A key let go, a resize (read
/// as the frame is drawn) and the window's focus have none.
pub(crate) fn kernel_event(read: &term::Event) -> Option<Event> {
    match read {
        term::Event::Key(key) if key.kind != KeyEventKind::Release => {
            let code = key_code(key.code)?;
            Some(Event::Key(KeyEvent::new(code, mods(key.modifiers))))
        }
        term::Event::Mouse(mouse) => mouse_event(*mouse).map(Event::Mouse),
        term::Event::Paste(text) => Some(Event::Paste(text.clone())),
        _ => None,
    }
}

fn key_code(code: term::KeyCode) -> Option<KeyCode> {
    Some(match code {
        term::KeyCode::Char(c) => KeyCode::Char(c),
        term::KeyCode::Enter => KeyCode::Enter,
        term::KeyCode::Esc => KeyCode::Esc,
        term::KeyCode::Tab => KeyCode::Tab,
        term::KeyCode::BackTab => KeyCode::BackTab,
        term::KeyCode::Backspace => KeyCode::Backspace,
        term::KeyCode::Delete => KeyCode::Delete,
        term::KeyCode::Up => KeyCode::Up,
        term::KeyCode::Down => KeyCode::Down,
        term::KeyCode::Left => KeyCode::Left,
        term::KeyCode::Right => KeyCode::Right,
        term::KeyCode::Home => KeyCode::Home,
        term::KeyCode::End => KeyCode::End,
        term::KeyCode::PageUp => KeyCode::PageUp,
        term::KeyCode::PageDown => KeyCode::PageDown,
        term::KeyCode::F(n) => KeyCode::F(n),
        _ => return None,
    })
}

fn mods(held: KeyModifiers) -> Mods {
    let mut mods = Mods::NONE;
    for (from, to) in [
        (KeyModifiers::SHIFT, Mods::SHIFT),
        (KeyModifiers::CONTROL, Mods::CTRL),
        (KeyModifiers::ALT, Mods::ALT),
        (KeyModifiers::SUPER, Mods::SUPER),
    ] {
        if held.contains(from) {
            mods |= to;
        }
    }
    mods
}

/// The terminal's mouse event as the kernel's, with its button, so a
/// right-click is told from a left one. A move or a scroll says Left.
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
        MouseEventKind::Moved => (MouseKind::Move, MouseButton::Left),
        MouseEventKind::ScrollDown => (MouseKind::ScrollDown, MouseButton::Left),
        MouseEventKind::ScrollUp => (MouseKind::ScrollUp, MouseButton::Left),
        _ => return None,
    };
    let mut event = MouseEvent::new(kind, mouse.column, mouse.row).with_button(b);
    event.mods = mods(mouse.modifiers);
    Some(event)
}
