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
use i3tui_runtime::Runtime;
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
    /// The app's units, stopped however the run ends.
    runtime: Runtime,
    /// Told where the focus is after each frame, when linked to a host.
    focus_to: Option<crate::linked::FocusTo>,
    /// A keymap the config changed to, for the kernel.
    keymap: crate::app::KeymapSlot,
    /// The app's own keymap, under the config's.
    base: i3tui_kernel::Keymap,
    /// What the components copied.
    clipboard: i3tui_kernel::Clipboard,
    /// The URL a component asked to open.
    browser: i3tui_kernel::Browser,
    /// The program a component asked to run on the terminal.
    hand_over: i3tui_kernel::HandOver,
    /// Where what the kernel records is written, if anywhere.
    export: Option<crate::export::Export>,
    /// Told where the focus is after each frame, and paints its guess.
    intent: Option<crate::Intent>,
    /// The game teaching the keys, played after each frame once started.
    tutor: Option<crate::Tutor>,
}

impl Hosted {
    /// Runs `view` of `kernel`, drawn at `viewport` until the terminal
    /// says otherwise. `quit` is what [`Quit`] sets, and `runtime`'s
    /// units all stop as it ends.
    pub(crate) fn new(
        kernel: Kernel,
        view: ViewId,
        viewport: Viewport,
        quit: Rc<Cell<bool>>,
        runtime: Runtime,
    ) -> Self {
        Self {
            kernel,
            view,
            viewport,
            started: Instant::now(),
            quit,
            exiting: false,
            runtime,
            focus_to: None,
            keymap: crate::app::KeymapSlot::default(),
            base: i3tui_kernel::Keymap::default(),
            clipboard: i3tui_kernel::Clipboard::new(),
            browser: i3tui_kernel::Browser::new(),
            hand_over: i3tui_kernel::HandOver::new(),
            export: None,
            intent: None,
            tutor: None,
        }
    }

    /// Telling `intent` where the focus is after each frame.
    pub(crate) fn intent(mut self, intent: Option<crate::Intent>) -> Self {
        self.intent = intent;
        self
    }

    /// Playing `tutor` after each frame.
    pub(crate) fn tutor(mut self, tutor: Option<crate::Tutor>) -> Self {
        self.tutor = tutor;
        self
    }

    /// Writing what the kernel records to the file at `path`.
    pub(crate) fn export(mut self, path: Option<&std::path::Path>) -> std::io::Result<Self> {
        if let Some(path) = path {
            self.export = Some(crate::export::Export::open(path)?);
        }
        Ok(self)
    }

    /// Writes what was recorded since last time, if it's time or `last`.
    fn export_now(&mut self, now: Instant, last: bool) {
        let Some(export) = &mut self.export else {
            return;
        };
        if last || export.due(now) {
            let drained = self.kernel.drain();
            // A file that can't be written loses the record, not the app.
            let _ = export.write(&drained, now, last);
        }
    }

    /// Giving the kernel each keymap the config changes to in `slot`,
    /// over the app's own `base`.
    pub(crate) fn keymap(
        mut self,
        slot: crate::app::KeymapSlot,
        base: i3tui_kernel::Keymap,
    ) -> Self {
        self.keymap = slot;
        self.base = base;
        self
    }

    /// Taking what the components copy from `clipboard`, for the run
    /// loop to put on the system's.
    pub(crate) fn clipboard(mut self, clipboard: i3tui_kernel::Clipboard) -> Self {
        self.clipboard = clipboard;
        self
    }

    /// Taking the URLs the components ask to open from `browser`, for
    /// the run loop to hand the system's browser.
    pub(crate) fn browser(mut self, browser: i3tui_kernel::Browser) -> Self {
        self.browser = browser;
        self
    }

    /// Taking the programs the components ask to run on the terminal
    /// from `hand_over`, for the run loop to run.
    pub(crate) fn hand_over(mut self, hand_over: i3tui_kernel::HandOver) -> Self {
        self.hand_over = hand_over;
        self
    }

    /// Telling `focus_to` where the focus is after each frame.
    pub(crate) fn focus_to(mut self, focus_to: Option<crate::linked::FocusTo>) -> Self {
        self.focus_to = focus_to;
        self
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

    fn due(&mut self, now: Instant) -> Option<Duration> {
        let since = now.saturating_duration_since(self.started);
        self.kernel
            .next_deadline()
            .map(|due| due.saturating_sub(since))
    }

    fn cursor_shape(&mut self) -> i3tui_kernel::CursorShape {
        self.kernel
            .cursor(self.view)
            .map_or(i3tui_kernel::CursorShape::Bar, |at| at.shape)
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
        // Where a line of text is being typed, the terminal's own cursor.
        if let Some(at) = self.kernel.cursor(self.view) {
            frame.set_cursor_position((at.x, at.y));
        }
        if let Some(keymap) = self.keymap.borrow_mut().take() {
            self.kernel.set_keymap(self.base.clone().with(&keymap));
        }
        if let Some(focus_to) = &self.focus_to {
            focus_to.focused(&self.kernel.focused_keys(self.view));
        }
        if let Some(intent) = &self.intent {
            if let Some(c) = self.kernel.focused_component(self.view) {
                intent.focus(i3tui_intent::Component {
                    kind: c.kind,
                    id: c.id,
                    key: c.key,
                    path: c.path,
                });
            }
            let kernel = &self.kernel;
            let go = intent.after_frame(|path| {
                kernel
                    .keys_at(path)
                    .into_iter()
                    .map(|k| (k.keys.join(", "), k.does.to_owned()))
                    .collect()
            });
            intent.paint(frame.buffer_mut(), |path| kernel.rect_of(path));
            if let Some(path) = go {
                // Drawn on the next frame, which this asks for.
                self.kernel.focus_path(self.view, &path);
            }
        }
        if let Some(tutor) = &self.tutor {
            tutor.after_frame(&self.kernel, self.view);
            tutor.paint(frame.buffer_mut(), &self.kernel);
        }
    }

    fn take_clipboard(&mut self) -> Option<String> {
        self.clipboard.take()
    }

    fn copy_refused(&mut self, _: String) {}

    fn take_browse(&mut self) -> Option<String> {
        self.browser.take()
    }

    fn browse_refused(&mut self, _: &str) {}

    fn take_hand_over(&mut self) -> Option<i3tui_kernel::Asked> {
        self.hand_over.take()
    }

    fn record(&mut self, _: Instant, _: Instant, _: Option<Instant>) {}

    fn hand(&mut self, read: &term::Event, now: Instant) -> bool {
        let Some(event) = kernel_event(read) else {
            return false;
        };
        // Double clicks are timed by the kernel's clock.
        self.advance(now);
        if let (Event::Key(key), Some(intent)) = (&event, &self.intent) {
            intent.typed(key);
        }
        self.kernel.event(self.view, event);
        if self.quit.get() || self.runtime.quit_confirmed() {
            self.exiting = true;
        }
        true
    }

    fn tick(&mut self, now: Instant) -> bool {
        self.advance(now);
        self.export_now(now, false);
        false
    }

    fn exiting(&self) -> bool {
        self.exiting || self.quit.get() || self.runtime.quit_confirmed()
    }

    fn exit(&mut self) {
        self.exiting = true;
    }

    /// The one way out for units: a quit, a signal, the terminal gone or
    /// a panic all come here, and nobody is asked.
    fn save(&mut self) {
        if let Some(intent) = &self.intent {
            intent.save();
        }
        self.export_now(Instant::now(), true);
        self.runtime.stop_all();
    }
}

/// The runner's own keymap, after every other module's: `q` or `Ctrl+C`
/// that nothing focused took ends the run. With work in flight and a quit
/// dialog mounted it asks first, and a second one while it asks quits.
/// It gives the app's runtime to everything, module wrappers included.
pub(crate) struct Quit {
    quit: Rc<Cell<bool>>,
    runtime: Runtime,
}

impl Quit {
    pub(crate) const fn new(quit: Rc<Cell<bool>>, runtime: Runtime) -> Self {
        Self { quit, runtime }
    }
}

impl Module for Quit {
    fn name(&self) -> &'static str {
        "i3tui-app"
    }

    fn register(&self, reg: &mut Registry) {
        reg.provide(self.runtime.clone());
        let quit = Rc::clone(&self.quit);
        let runtime = self.runtime.clone();
        reg.fallback(move |key: &KeyEvent, _: &mut BusCx| {
            let quits = matches!(
                (key.code, key.mods),
                (KeyCode::Char('q'), Mods::NONE) | (KeyCode::Char('c'), Mods::CTRL)
            );
            if !quits {
                return Handled::No;
            }
            if !runtime.ask_quit() {
                quit.set(true);
            }
            Handled::Yes
        });
    }
}

/// The terminal's event as the kernel's. A key let go and a resize (read
/// as the frame is drawn) have none.
pub(crate) fn kernel_event(read: &term::Event) -> Option<Event> {
    match read {
        term::Event::Key(key) if key.kind != KeyEventKind::Release => {
            let code = key_code(key.code)?;
            Some(Event::Key(KeyEvent::new(code, mods(key.modifiers))))
        }
        term::Event::Mouse(mouse) => mouse_event(*mouse).map(Event::Mouse),
        term::Event::Paste(text) => Some(Event::Paste(text.clone())),
        term::Event::FocusGained => Some(Event::FocusGained),
        term::Event::FocusLost => Some(Event::FocusLost),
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
        term::KeyCode::Insert => KeyCode::Insert,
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

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::{
        KeyEventState, MediaKeyCode, ModifierKeyCode, MouseButton as TermButton,
    };

    fn codes() -> Vec<term::KeyCode> {
        let mut codes = vec![
            term::KeyCode::Backspace,
            term::KeyCode::Enter,
            term::KeyCode::Left,
            term::KeyCode::Right,
            term::KeyCode::Up,
            term::KeyCode::Down,
            term::KeyCode::Home,
            term::KeyCode::End,
            term::KeyCode::PageUp,
            term::KeyCode::PageDown,
            term::KeyCode::Tab,
            term::KeyCode::BackTab,
            term::KeyCode::Delete,
            term::KeyCode::Insert,
            term::KeyCode::Null,
            term::KeyCode::Esc,
            term::KeyCode::CapsLock,
            term::KeyCode::ScrollLock,
            term::KeyCode::NumLock,
            term::KeyCode::PrintScreen,
            term::KeyCode::Pause,
            term::KeyCode::Menu,
            term::KeyCode::KeypadBegin,
            term::KeyCode::Media(MediaKeyCode::Play),
            term::KeyCode::Modifier(ModifierKeyCode::LeftShift),
        ];
        codes.extend([0, 1, 12, 24, 255].map(term::KeyCode::F));
        codes.extend(
            ['a', 'Q', ' ', '\u{0}', '\u{1b}', '\u{7f}', '字', '\u{301}'].map(term::KeyCode::Char),
        );
        codes
    }

    #[test]
    fn every_key_is_the_kernel_s_or_dropped() {
        let all = KeyModifiers::all();
        for code in codes() {
            for bits in 0..=all.bits() {
                let held = KeyModifiers::from_bits_truncate(bits);
                for kind in [
                    KeyEventKind::Press,
                    KeyEventKind::Repeat,
                    KeyEventKind::Release,
                ] {
                    let key = term::KeyEvent {
                        code,
                        modifiers: held,
                        kind,
                        state: KeyEventState::NONE,
                    };
                    let read = kernel_event(&term::Event::Key(key));
                    match read {
                        None => assert!(kind == KeyEventKind::Release || key_code(code).is_none()),
                        Some(Event::Key(got)) => {
                            assert_ne!(kind, KeyEventKind::Release);
                            assert_eq!(Some(got.code), key_code(code));
                            assert_eq!(
                                got.mods.contains(Mods::CTRL),
                                held.contains(KeyModifiers::CONTROL)
                            );
                            assert_eq!(
                                got.mods.contains(Mods::SHIFT),
                                held.contains(KeyModifiers::SHIFT)
                            );
                            assert_eq!(
                                got.mods.contains(Mods::ALT),
                                held.contains(KeyModifiers::ALT)
                            );
                        }
                        Some(other) => panic!("{code:?} read as {other:?}"),
                    }
                }
            }
        }
    }

    #[test]
    fn every_mouse_event_is_the_kernel_s_or_dropped() {
        let buttons = [TermButton::Left, TermButton::Right, TermButton::Middle];
        let mut kinds = vec![
            MouseEventKind::Moved,
            MouseEventKind::ScrollDown,
            MouseEventKind::ScrollUp,
            MouseEventKind::ScrollLeft,
            MouseEventKind::ScrollRight,
        ];
        for b in buttons {
            kinds.extend([
                MouseEventKind::Down(b),
                MouseEventKind::Up(b),
                MouseEventKind::Drag(b),
            ]);
        }
        for kind in kinds {
            for (column, row) in [(0, 0), (u16::MAX, u16::MAX), (7, 3)] {
                let mouse = term::MouseEvent {
                    kind,
                    column,
                    row,
                    modifiers: KeyModifiers::all(),
                };
                match kernel_event(&term::Event::Mouse(mouse)) {
                    None => assert!(matches!(
                        kind,
                        MouseEventKind::ScrollLeft | MouseEventKind::ScrollRight
                    )),
                    Some(Event::Mouse(got)) => {
                        assert_eq!((got.x, got.y), (column, row));
                        let button = match kind {
                            MouseEventKind::Down(b)
                            | MouseEventKind::Up(b)
                            | MouseEventKind::Drag(b) => b,
                            _ => TermButton::Left,
                        };
                        let want = match button {
                            TermButton::Left => MouseButton::Left,
                            TermButton::Right => MouseButton::Right,
                            TermButton::Middle => MouseButton::Middle,
                        };
                        assert_eq!(got.button, want);
                    }
                    Some(other) => panic!("{kind:?} read as {other:?}"),
                }
            }
        }
        assert_eq!(kernel_event(&term::Event::Resize(0, 0)), None);
        assert_eq!(
            kernel_event(&term::Event::FocusLost),
            Some(Event::FocusLost)
        );
        assert_eq!(
            kernel_event(&term::Event::FocusGained),
            Some(Event::FocusGained)
        );
        assert_eq!(
            kernel_event(&term::Event::Paste("\u{1b}[31m".into())),
            Some(Event::Paste("\u{1b}[31m".into()))
        );
    }
}

#[cfg(test)]
mod quit_tests;
