//! A headless harness for an [`Application`]'s tests: keys handed to it,
//! its screen drawn as text at a size, and a wait for the screen to show
//! something while its background work goes on. No terminal, no clock of
//! its own: the application is handed `Instant::now()` as the runner
//! would.
//!
//! [`Terminal`] goes further: it runs an app in the runner's own loop,
//! the terminal's events handed in through the loop's queue as the
//! terminal's reader hands them, and the screen drawn on a test backend.
//! A click there goes the way a real one does.
//!
//! ```
//! use i3tui_app::Application;
//! use i3tui_app::testing::{draw, type_text, until};
//!
//! /// A test of any application: a table opened by its command.
//! fn opens_people<T: Application>(app: &mut T) {
//!     type_text(app, ":open people");
//!     let shown = until(app, |app| draw(app, 100, 24), |shown| shown.contains("NAME"));
//!     assert!(shown.contains("people"));
//! }
//! ```

use std::collections::VecDeque;
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::style::Modifier;

use crate::turn::{Outside, Queue, Turned};
use crate::{Application, Builder, Error};

/// How long [`until`] waits for the screen before it fails.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// Hands `app` the key `code` with `mods`.
pub fn key<T: Application>(app: &mut T, code: KeyCode, mods: KeyModifiers) {
    app.event(
        i3tui_tiles::Event::Key(KeyEvent::new(code, mods)),
        Instant::now(),
    );
}

/// Hands `app` each of `codes`, no modifiers.
pub fn press<T: Application>(app: &mut T, codes: &[KeyCode]) {
    for code in codes {
        key(app, *code, KeyModifiers::NONE);
    }
}

/// Types `text` into `app`, a capital with Shift as a terminal sends it.
pub fn type_text<T: Application>(app: &mut T, text: &str) {
    for c in text.chars() {
        let mods = if c.is_uppercase() {
            KeyModifiers::SHIFT
        } else {
            KeyModifiers::NONE
        };
        key(app, KeyCode::Char(c), mods);
    }
}

/// `app`'s screen at `width` by `height`, as text: a line a row, each
/// trimmed at its end.
pub fn draw<T: Application>(app: &mut T, width: u16, height: u16) -> String {
    rows(app, width, height, false)
}

/// As [`draw`], a row drawn reversed (a cursor's row) ending in ` ▸`, so
/// a test can find it in the text.
pub fn draw_marked<T: Application>(app: &mut T, width: u16, height: u16) -> String {
    rows(app, width, height, true)
}

fn rows<T: Application>(app: &mut T, width: u16, height: u16, marked: bool) -> String {
    let Ok(mut terminal) = ratatui::Terminal::new(TestBackend::new(width, height));
    let drawn = terminal.draw(|frame| app.manager().view(frame));
    assert!(drawn.is_ok(), "drawn on a test terminal");
    text_of(terminal.backend().buffer(), marked)
}

/// `buffer` as text: a line a row, each trimmed at its end, a reversed
/// row ending in ` ▸` when `marked`.
fn text_of(buffer: &Buffer, marked: bool) -> String {
    let (width, height) = (buffer.area.width, buffer.area.height);
    (0..height)
        .map(|y| {
            let text = (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned();
            let reversed =
                marked && (0..width).any(|x| buffer[(x, y)].modifier.contains(Modifier::REVERSED));
            if reversed {
                format!("{text} ▸")
            } else {
                text
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The screen once `ready` holds of it: `app` ticked and drawn by
/// `draw`, a moment apart, while its background work goes on, for up to
/// [`PATIENCE`]. A test waits on what it checks, not on one draw.
///
/// # Panics
///
/// When the screen never shows it, with the screen last drawn.
pub fn until<T: Application>(
    app: &mut T,
    mut draw: impl FnMut(&mut T) -> String,
    ready: impl Fn(&str) -> bool,
) -> String {
    let deadline = Instant::now() + PATIENCE;
    let mut shown = String::new();
    while Instant::now() < deadline {
        app.tick(Instant::now());
        shown = draw(app);
        if ready(&shown) {
            return shown;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the screen never showed it:\n{shown}");
}

/// A terminal for tests, with no terminal behind it. The app runs in the
/// runner's loop, and every event goes into the loop's queue as the
/// terminal's reader puts it there. So a click goes the way a real one
/// does: the queue, the app's `hand`, the kernel or the tiles, the pane.
/// Each call runs the loop until it has handed everything and drawn.
///
/// Coordinates are cells from the top left, from 0, as crossterm has
/// them. The terminal's own byte reading is crossterm's, and the
/// runner's pty test covers it.
pub struct Terminal {
    app: Box<dyn Turned>,
    screen: ratatui::Terminal<TestBackend>,
    /// What the loop put on the clipboard, oldest first.
    copied: Vec<String>,
    /// The URLs the loop opened in the browser, oldest first.
    browsed: Vec<String>,
}

impl Terminal {
    /// A kernel app from `builder`, at `width` by `height`, its first
    /// frame drawn. Its config is read with no command-line flags.
    ///
    /// # Errors
    ///
    /// What [`Builder::run`] would refuse before it reaches the terminal.
    pub fn app(builder: Builder, width: u16, height: u16) -> Result<Self, Error> {
        let hosted = builder.host(Some((width, height)))?;
        Ok(Self::new(Box::new(hosted), width, height))
    }

    /// A tiled application, at `width` by `height`, its first frame drawn.
    #[must_use]
    pub fn tiled<T: Application + 'static>(app: T, width: u16, height: u16) -> Self {
        Self::new(Box::new(app), width, height)
    }

    fn new(app: Box<dyn Turned>, width: u16, height: u16) -> Self {
        let Ok(screen) = ratatui::Terminal::new(TestBackend::new(width, height));
        let mut terminal = Self {
            app,
            screen,
            copied: Vec::new(),
            browsed: Vec::new(),
        };
        terminal.send([]);
        terminal
    }

    /// Hands `events` to the loop, in order, then lets it draw.
    ///
    /// # Panics
    ///
    /// When the app panics, or its draw fails.
    pub fn send(&mut self, events: impl IntoIterator<Item = Event>) {
        let mut outside = Scripted {
            events: events.into_iter().collect(),
            screen: &mut self.screen,
            copied: &mut self.copied,
            browsed: &mut self.browsed,
            queue: None,
            drawn: false,
            idle: 0,
        };
        let mut driven = Driven {
            app: &mut *self.app,
            done: false,
        };
        let ran = crate::turn::run_with(&mut driven, &mut outside);
        assert!(ran.is_ok(), "the loop ran: {ran:?}");
    }

    /// What the loop has put on the clipboard, oldest first.
    #[must_use]
    pub fn copied(&self) -> &[String] {
        &self.copied
    }

    /// The URLs the loop has opened in the browser, oldest first. Only
    /// those the runner lets through ([`crate::browsable`]) are kept.
    #[must_use]
    pub fn browsed(&self) -> &[String] {
        &self.browsed
    }

    /// A left click at `(x, y)`: a press and a release.
    pub fn click(&mut self, x: u16, y: u16) {
        self.send(click_events(MouseButton::Left, x, y));
    }

    /// A right click at `(x, y)`: a press and a release.
    pub fn right_click(&mut self, x: u16, y: u16) {
        self.send(click_events(MouseButton::Right, x, y));
    }

    /// One turn of the wheel at `(x, y)`, down or up.
    pub fn wheel(&mut self, x: u16, y: u16, down: bool) {
        let kind = if down {
            MouseEventKind::ScrollDown
        } else {
            MouseEventKind::ScrollUp
        };
        self.send([mouse(kind, x, y)]);
    }

    /// The key `code` with `mods`.
    pub fn key(&mut self, code: KeyCode, mods: KeyModifiers) {
        self.send([Event::Key(KeyEvent::new(code, mods))]);
    }

    /// The screen as text, a line a row, each trimmed at its end.
    #[must_use]
    pub fn screen(&self) -> String {
        text_of(self.screen.backend().buffer(), false)
    }

    /// The cells last drawn, colours and all.
    #[must_use]
    pub fn buffer(&self) -> &ratatui::buffer::Buffer {
        self.screen.backend().buffer()
    }

    /// As [`Terminal::screen`], a reversed row ending in ` ▸`.
    #[must_use]
    pub fn screen_marked(&self) -> String {
        text_of(self.screen.backend().buffer(), true)
    }

    /// The screen once `ready` holds of it, the loop run a moment at a
    /// time while background work goes on, for up to [`PATIENCE`].
    ///
    /// # Panics
    ///
    /// When the screen never shows it, with the screen last drawn.
    pub fn until(&mut self, ready: impl Fn(&str) -> bool) -> String {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let shown = self.screen();
            if ready(&shown) {
                return shown;
            }
            assert!(
                Instant::now() < deadline,
                "the screen never showed it:\n{shown}"
            );
            self.send([]);
        }
    }
}

impl Drop for Terminal {
    /// Saves, and stops what the app started, as the runner does at its end.
    fn drop(&mut self) {
        self.app.save();
    }
}

/// A press and a release of `button` at `(x, y)`.
fn click_events(button: MouseButton, x: u16, y: u16) -> [Event; 2] {
    [
        mouse(MouseEventKind::Down(button), x, y),
        mouse(MouseEventKind::Up(button), x, y),
    ]
}

fn mouse(kind: MouseEventKind, column: u16, row: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    })
}

/// The app as one [`Terminal::send`] runs it: the loop's end is the
/// call's, not the app's, so it neither exits nor saves.
struct Driven<'a> {
    app: &'a mut dyn Turned,
    done: bool,
}

impl Turned for Driven<'_> {
    fn wake_with(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.app.wake_with(wake);
    }

    fn minute(&mut self, clock: &str) {
        self.app.minute(clock);
    }

    fn animating(&mut self, now: Instant) -> bool {
        self.app.animating(now)
    }

    fn stale(&mut self) -> bool {
        self.app.stale()
    }

    fn due(&mut self, now: Instant) -> Option<Duration> {
        self.app.due(now)
    }

    fn cursor_shape(&mut self) -> i3tui_kernel::CursorShape {
        self.app.cursor_shape()
    }

    fn view(&mut self, frame: &mut ratatui::Frame<'_>) {
        self.app.view(frame);
    }

    fn take_clipboard(&mut self) -> Option<String> {
        self.app.take_clipboard()
    }

    fn copy_refused(&mut self, why: String) {
        self.app.copy_refused(why);
    }

    fn take_browse(&mut self) -> Option<String> {
        self.app.take_browse()
    }

    fn browse_refused(&mut self, why: &str) {
        self.app.browse_refused(why);
    }

    fn record(&mut self, drawn: Instant, now: Instant, keyed: Option<Instant>) {
        self.app.record(drawn, now, keyed);
    }

    fn hand(&mut self, read: &Event, now: Instant) -> bool {
        self.app.hand(read, now)
    }

    fn tick(&mut self, now: Instant) -> bool {
        self.app.tick(now)
    }

    fn exiting(&self) -> bool {
        self.done || self.app.exiting()
    }

    fn exit(&mut self) {
        self.done = true;
    }

    fn save(&mut self) {}
}

/// The world one [`Terminal::send`] gives the loop: its events in the
/// queue, a test backend to draw on, and an end once it's all drawn.
struct Scripted<'a> {
    events: VecDeque<Event>,
    screen: &'a mut ratatui::Terminal<TestBackend>,
    copied: &'a mut Vec<String>,
    browsed: &'a mut Vec<String>,
    queue: Option<Arc<Queue>>,
    /// Drawn with nothing left in the queue.
    drawn: bool,
    /// Waits with nothing left in the queue: a loop with nothing to draw
    /// ends after a few.
    idle: u32,
}

impl Scripted<'_> {
    fn empty(&self) -> bool {
        self.queue.as_ref().is_none_or(|queue| queue.waiting() == 0)
    }
}

impl<T: Turned> Outside<T> for Scripted<'_> {
    fn hook(&mut self) {}

    fn set_up(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn listen(&mut self, queue: Arc<Queue>) {
        for event in self.events.drain(..) {
            queue.push(&event);
        }
        self.queue = Some(queue);
    }

    fn stop(&self) -> bool {
        self.drawn || self.idle > 3
    }

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn clock(&self, _: i3tui_theme::Zone) -> (String, Duration) {
        ("00:00".to_owned(), Duration::from_secs(60))
    }

    fn draw(&mut self, app: &mut T) -> io::Result<()> {
        let Ok(_) = self.screen.draw(|frame| app.view(frame));
        if self.empty() {
            self.drawn = true;
        }
        Ok(())
    }

    fn copy(&mut self, text: &str) -> Result<(), String> {
        self.copied.push(text.to_owned());
        Ok(())
    }

    fn browse(&mut self, url: &str) -> Result<(), String> {
        crate::browsable(url)?;
        self.browsed.push(url.to_owned());
        Ok(())
    }

    fn wait(&mut self, queue: &Queue, timeout: Duration, heed_wake: bool) {
        if self.empty() {
            self.idle += 1;
        }
        queue.wait(timeout.min(Duration::from_millis(20)), heed_wake);
    }

    fn restore(&mut self) {}
}
