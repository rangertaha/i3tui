//! The runner: [`run`] an [`Application`] in the terminal until it ends.

use std::io::{self, IsTerminal as _, Write as _};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ratatui::crossterm::cursor::SetCursorStyle;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::turn::{Outside, Panics, Queue, Turned};

/// Whether the run asked the terminal for keys it can tell apart, so
/// putting the terminal back takes that back. Read from the panic hook.
static ENHANCED: AtomicBool = AtomicBool::new(false);

/// How often the terminal's reader looks whether the loop has ended.
const READER: Duration = Duration::from_millis(50);

/// Asks the terminal's reader to stop reading, while a program it was
/// handed over to reads the keys itself.
static PAUSE: AtomicBool = AtomicBool::new(false);

/// The reader's answer: it has stopped, and reads nothing until
/// [`PAUSE`] goes off again.
static PARKED: AtomicBool = AtomicBool::new(false);

/// Whether the application goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Goes on.
    Continue,
    /// Ends: the person asked to leave.
    Exit,
}

/// What the runner needs of an application.
pub trait Application {
    /// The application, as i3tui knows it: the messages its panes send it.
    type App: i3tui_tiles::App;

    /// The manager it holds.
    fn manager(&mut self) -> &mut i3tui_tiles::Manager<Self::App>;

    /// Hands it `event` at `now`: whether it goes on.
    fn event(&mut self, event: i3tui_tiles::Event, now: Instant) -> Flow;

    /// Its work as time passes (a save due, settings changed on disk):
    /// whether the screen changed by it.
    fn tick(&mut self, now: Instant) -> bool {
        let _ = now;
        false
    }

    /// The clock's minute changed: `clock` as `HH:MM`, for the bar.
    fn minute(&mut self, clock: &str) {
        self.manager().set_clock(clock.to_owned());
    }

    /// Whether it is ending.
    fn exiting(&self) -> bool;

    /// It ends: the person asked to leave, or a signal did.
    fn exit(&mut self);

    /// What it has to say on the bar's last line, if anything: shown while
    /// nothing else is there.
    fn notice(&self) -> Option<&str> {
        None
    }

    /// Text it copied, for the clipboard.
    fn take_clipboard(&mut self) -> Option<String> {
        None
    }

    /// A URL to open in the system's browser ([`i3tui_tiles::Effect::Browse`]).
    /// Only http, https and mailto URLs open ([`browsable`]).
    fn take_browse(&mut self) -> Option<String> {
        None
    }

    /// The runner would not open a URL: `why`, to show. By default it is
    /// said on the command line.
    fn browse_refused(&mut self, why: &str) {
        self.manager().say(why);
    }

    /// Writes what it keeps, however the loop ended.
    fn save(&mut self) {}

    /// How long from now until a pane's own work is due, a hosted
    /// component's next tick say: the loop sleeps no longer. By default
    /// the soonest of the manager's panes ([`i3tui_tiles::Manager::due`]).
    fn due(&mut self) -> Option<Duration> {
        self.manager().due()
    }

    /// What its background work wakes the loop with when it lands: the
    /// runner says what waking does. None: the loop finds such work at
    /// its slow look.
    fn waker(&self) -> Option<i3tui_data::waker::Waker> {
        None
    }
}

impl<T: Application> Turned for T {
    fn wake_with(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        if let Some(waker) = self.waker() {
            waker.set(move || wake());
        }
    }

    fn minute(&mut self, clock: &str) {
        Application::minute(self, clock);
    }

    fn zone(&mut self) -> i3tui_theme::Zone {
        self.manager().theme().zone
    }

    fn animating(&mut self, _: Instant) -> bool {
        self.manager().animating()
    }

    fn stale(&mut self) -> bool {
        self.manager().stale()
    }

    fn due(&mut self, _: Instant) -> Option<Duration> {
        Application::due(self)
    }

    fn cursor_shape(&mut self) -> i3tui_kernel::CursorShape {
        self.manager().cursor_shape()
    }

    fn view(&mut self, frame: &mut ratatui::Frame<'_>) {
        self.manager().view(frame);
        if let Some(notice) = self.notice() {
            put_notice(frame.buffer_mut(), notice);
        }
    }

    fn take_clipboard(&mut self) -> Option<String> {
        Application::take_clipboard(self)
    }

    fn copy_refused(&mut self, why: String) {
        self.manager().say(why);
    }

    fn take_browse(&mut self) -> Option<String> {
        Application::take_browse(self)
    }

    fn browse_refused(&mut self, why: &str) {
        Application::browse_refused(self, why);
    }

    /// Adds the frame's costs to the metrics, while they record: the draw
    /// and the flush, the time from the first input it answers, and the
    /// memory held.
    fn record(&mut self, drawn: Instant, now: Instant, keyed: Option<Instant>) {
        let book = self.manager().metrics_mut();
        if !book.on() {
            return;
        }
        book.time("frame.draw+flush", now.duration_since(drawn), now);
        if let Some(keyed) = keyed {
            book.time("key.to-frame", now.duration_since(keyed), now);
        }
        if let Some(megabytes) = crate::turn::resident_megabytes() {
            book.record("memory.resident-mb", megabytes, now);
        }
    }

    fn hand(&mut self, read: &event::Event, now: Instant) -> bool {
        let handed = match read {
            event::Event::Key(key) => i3tui_tiles::Event::Key(*key),
            event::Event::Mouse(mouse) => i3tui_tiles::Event::Mouse(*mouse),
            event::Event::Paste(text) => i3tui_tiles::Event::Paste(text.clone()),
            event::Event::Resize(..) => return true,
            _ => return false,
        };
        if self.event(handed, now) == Flow::Exit {
            Application::exit(self);
        }
        true
    }

    fn tick(&mut self, now: Instant) -> bool {
        Application::tick(self, now)
    }

    fn exiting(&self) -> bool {
        Application::exiting(self)
    }

    fn exit(&mut self) {
        Application::exit(self);
    }

    fn save(&mut self) {
        Application::save(self);
    }
}

/// Why the runner could not run, or stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunError {
    /// Standard input or output is not a terminal.
    NotATerminal,
    /// The terminal could not be drawn on or read from.
    Terminal,
}

/// Runs `app` in the terminal until it ends: a key to leave, a signal to
/// end, or an error. The terminal is put back however it ends, a panic
/// included, and the application saves.
///
/// # Errors
///
/// Standard input or output is not a terminal, or the terminal fails.
pub fn run<T: Application>(app: &mut T) -> Result<(), RunError> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(RunError::NotATerminal);
    }
    app.manager().check_environment();
    run_turned(app)
}

/// Runs what the loop drives in the real terminal.
pub(crate) fn run_turned<T: Turned>(app: &mut T) -> Result<(), RunError> {
    crate::turn::run_with(app, &mut Real::default())
}

/// A panic hook, as `std::panic::take_hook` gives it.
type PanicHook = dyn Fn(&std::panic::PanicHookInfo<'_>) + Sync + Send + 'static;

/// What panicked on threads other than the loop's while the run went
/// on: told once the terminal is put back.
static BACKGROUND_PANICS: Mutex<Panics> = Mutex::new(Panics::new());

/// The real terminal, clock and signals.
#[derive(Default)]
struct Real {
    terminal: Option<ratatui::DefaultTerminal>,
    /// The cursor's shape as last set.
    shape: Option<i3tui_kernel::CursorShape>,
    /// The panic hook as it was before the run.
    before: Option<Arc<PanicHook>>,
    ending: Option<Ending>,
    reader: Option<std::thread::JoinHandle<()>>,
}

impl<T: Turned> Outside<T> for Real {
    /// A panic on the loop's thread puts the terminal back, then is
    /// reported as before. Putting the terminal back for another
    /// thread's panic would leave the interface running in a terminal no
    /// longer set up for it, so that panic is kept and told at the end.
    /// Set before the terminal is: a background panic in between would
    /// put it back under the running interface.
    fn hook(&mut self) {
        let before: Arc<PanicHook> = Arc::from(std::panic::take_hook());
        self.before = Some(Arc::clone(&before));
        let main = std::thread::current().id();
        std::panic::set_hook(Box::new(move |info| {
            if std::thread::current().id() == main {
                put_back_terminal();
                before(info);
            } else {
                let thread = std::thread::current();
                BACKGROUND_PANICS
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .keep(format!(
                        "thread '{}' {info}",
                        thread.name().unwrap_or("<unnamed>")
                    ));
            }
        }));
    }

    /// Raw mode and the alternate screen, without the panic hook ratatui
    /// would set; mouse reports, bracketed paste, and a blinking bar for
    /// a cursor (a terminal that cannot report the mouse still takes the
    /// keys); keys sent so they can be told apart, where the terminal
    /// can; the signals to end watched.
    fn set_up(&mut self) -> io::Result<()> {
        ratatui::crossterm::terminal::enable_raw_mode()?;
        execute!(
            io::stdout(),
            ratatui::crossterm::terminal::EnterAlternateScreen
        )?;
        self.terminal = Some(ratatui::Terminal::new(
            ratatui::backend::CrosstermBackend::new(io::stdout()),
        )?);
        enter_modes();
        self.ending = Some(ending_signals());
        Ok(())
    }

    /// The reader parked, the terminal put back, `command` run on it to
    /// its end, then the terminal set up again and drawn afresh.
    fn hand_over(&mut self, command: &[String]) -> Result<(), String> {
        let Some((program, args)) = command.split_first() else {
            return Err("no program to run".to_owned());
        };
        park_reader(true);
        put_back_terminal();
        let ran = i3tui_runtime::run_attached(&i3tui_runtime::Program::new(program).args(args));
        let back = ratatui::crossterm::terminal::enable_raw_mode().and_then(|()| {
            execute!(
                io::stdout(),
                ratatui::crossterm::terminal::EnterAlternateScreen
            )
        });
        enter_modes();
        if let Some(terminal) = self.terminal.as_mut() {
            let _ = terminal.clear();
        }
        park_reader(false);
        back.map_err(|e| format!("the terminal didn't come back: {e}"))?;
        match ran {
            Ok(exit) if exit.ok() => Ok(()),
            Ok(exit) => Err(format!("{program} ended with {}", exit.said)),
            Err(e) => Err(format!("{program} didn't run: {e}")),
        }
    }

    fn listen(&mut self, queue: Arc<Queue>) {
        if let Some(ending) = self.ending.as_mut() {
            ending.wake(Arc::clone(&queue));
        }
        self.reader = Some(read_input(queue));
    }

    fn stop(&self) -> bool {
        self.ending
            .as_ref()
            .is_some_and(|ending| ending.stop.load(Ordering::Relaxed))
    }

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn clock(&self, zone: i3tui_theme::Zone) -> (String, Duration) {
        let now = zone.now();
        let next = Duration::from_secs(60 - u64::from(chrono::Timelike::second(&now)));
        (now.format("%H:%M").to_string(), next)
    }

    fn draw(&mut self, app: &mut T) -> io::Result<()> {
        let Some(terminal) = self.terminal.as_mut() else {
            return Ok(());
        };
        terminal.draw(|frame| app.view(frame))?;
        let shape = app.cursor_shape();
        if self.shape != Some(shape) {
            self.shape = Some(shape);
            let _ = execute!(io::stdout(), cursor_style(shape));
        }
        Ok(())
    }

    fn copy(&mut self, text: &str) -> Result<(), String> {
        copy(text)
    }

    /// The browser opened apart: the loop does not wait on it, and a
    /// failure to open is the opener's to say.
    fn browse(&mut self, url: &str) -> Result<(), String> {
        browse(url)
    }

    fn wait(&mut self, queue: &Queue, timeout: Duration, heed_wake: bool) {
        queue.wait(timeout, heed_wake);
    }

    fn restore(&mut self) {
        put_back_terminal();
        self.terminal = None;
        // The queue is closed by now: the reader ends within READER, and
        // never takes a key meant for whatever runs after.
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        self.ending = None;
        if let Some(before) = self.before.take() {
            std::panic::set_hook(Box::new(move |info| before(info)));
        }
        let told = BACKGROUND_PANICS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .tell();
        let mut stderr = io::stderr();
        for said in told {
            let _ = writeln!(stderr, "{said}");
        }
    }
}

/// The terminal's blinking cursor in `shape`.
const fn cursor_style(shape: i3tui_kernel::CursorShape) -> SetCursorStyle {
    match shape {
        i3tui_kernel::CursorShape::Bar => SetCursorStyle::BlinkingBar,
        i3tui_kernel::CursorShape::Block => SetCursorStyle::BlinkingBlock,
        i3tui_kernel::CursorShape::Underline => SetCursorStyle::BlinkingUnderScore,
    }
}

/// Mouse reports, bracketed paste, focus in and out, a blinking bar for a cursor, and keys
/// sent so they can be told apart where the terminal can: what the run
/// asks of the terminal past raw mode and the alternate screen.
fn enter_modes() {
    let _ = execute!(
        io::stdout(),
        EnableMouseCapture,
        EnableBracketedPaste,
        EnableFocusChange,
        SetCursorStyle::BlinkingBar
    );
    // Without it Alt+Esc comes as ESC ESC, which reads as a plain Esc.
    // Asked while the reader isn't reading, as the answer is read from
    // the keys.
    if ratatui::crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false)
        && execute!(
            io::stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        )
        .is_ok()
    {
        ENHANCED.store(true, Ordering::Relaxed);
    }
}

/// Parks the terminal's reader, waiting until it has stopped (no longer
/// than a second), or lets it read again.
fn park_reader(park: bool) {
    PAUSE.store(park, Ordering::SeqCst);
    if park {
        let until = Instant::now() + Duration::from_secs(1);
        while !PARKED.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Puts the terminal back as it was before the run: keys sent as before,
/// mouse reports and bracketed paste off, the cursor's own shape, raw
/// mode off, the main screen. Done twice (a panic's hook, then the run's
/// end) it does no harm.
fn put_back_terminal() {
    // Popped once: a second pop would take off what the shell pushed.
    if ENHANCED.swap(false, Ordering::Relaxed) {
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
    }
    let _ = execute!(
        io::stdout(),
        DisableMouseCapture,
        DisableBracketedPaste,
        DisableFocusChange,
        SetCursorStyle::DefaultUserShape
    );
    ratatui::restore();
}

/// The signals that ask a program to end, watched while [`run`] runs:
/// the first sets the flag the loop ends on; a second, the loop not
/// having ended (a hung draw, a hung `save`), ends the process, as the
/// signal would have. Let go when dropped, the signals' own way back.
struct Ending {
    stop: Arc<AtomicBool>,
    ids: Vec<signal_hook::SigId>,
    /// The thread that wakes the loop when a signal to end comes, and
    /// what stops it.
    #[cfg(unix)]
    waking: Option<(signal_hook::iterator::Handle, std::thread::JoinHandle<()>)>,
}

impl Ending {
    /// Wakes `queue` when a signal to end comes, so the loop sees the
    /// flag at once and not at its next slow look. A handler can't take
    /// the queue's lock, so a thread does it: signal-hook's iterator hands
    /// the signal over through a pipe. Without one (Windows, or no pipe)
    /// the loop still ends, within [`crate::turn::SLOW`].
    fn wake(&mut self, queue: Arc<Queue>) {
        #[cfg(unix)]
        {
            if self.waking.is_some() {
                return;
            }
            let Ok(mut signals) = signal_hook::iterator::Signals::new(ENDING_SIGNALS) else {
                return;
            };
            let handle = signals.handle();
            let thread = std::thread::spawn(move || {
                for _ in signals.forever() {
                    queue.wake();
                }
            });
            self.waking = Some((handle, thread));
        }
        #[cfg(not(unix))]
        let _ = queue;
    }
}

impl Drop for Ending {
    fn drop(&mut self) {
        #[cfg(unix)]
        if let Some((handle, thread)) = self.waking.take() {
            handle.close();
            let _ = thread.join();
        }
        for id in self.ids.drain(..) {
            signal_hook::low_level::unregister(id);
        }
        if let Some(between) = BETWEEN_RUNS.get() {
            between.store(true, Ordering::SeqCst);
        }
    }
}

/// Set while no run watches the signals to end. signal-hook keeps its
/// handler once its actions are let go, so without this a signal to end
/// would do nothing after a run, not end the process.
static BETWEEN_RUNS: std::sync::OnceLock<Arc<AtomicBool>> = std::sync::OnceLock::new();

/// The signals that ask a program to end.
#[cfg(unix)]
const ENDING_SIGNALS: [std::ffi::c_int; 3] = [
    signal_hook::consts::SIGTERM,
    signal_hook::consts::SIGINT,
    signal_hook::consts::SIGHUP,
];
#[cfg(not(unix))]
const ENDING_SIGNALS: [std::ffi::c_int; 2] =
    [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT];

/// A flag the signals that ask a program to end set: SIGTERM, SIGINT
/// (sent from outside: in the terminal Ctrl+C is a key), and SIGHUP where
/// there is one. A signal that cannot be watched is only not watched.
fn ending_signals() -> Ending {
    let signals = ENDING_SIGNALS;
    let stop = Arc::new(AtomicBool::new(false));
    let between = BETWEEN_RUNS.get_or_init(|| {
        let between = Arc::new(AtomicBool::new(true));
        for signal in signals {
            let _ = signal_hook::flag::register_conditional_default(signal, Arc::clone(&between));
        }
        between
    });
    between.store(false, Ordering::SeqCst);
    let mut ids = Vec::new();
    for signal in signals {
        // The flag already set (a signal before this one): the process
        // ends. Watched first, so the first signal only sets it.
        ids.extend(signal_hook::flag::register_conditional_shutdown(
            signal,
            1,
            Arc::clone(&stop),
        ));
        ids.extend(signal_hook::flag::register(signal, Arc::clone(&stop)));
    }
    Ending {
        stop,
        ids,
        #[cfg(unix)]
        waking: None,
    }
}

/// The terminal's reader: hands each event to the loop until the loop
/// has ended (it looks every [`READER`]). However it stops, the loop is
/// told the terminal is gone, so a reader that panics does not leave the
/// loop waiting for keys that never come.
fn read_input(queue: Arc<Queue>) -> std::thread::JoinHandle<()> {
    /// Tells the loop the terminal is gone when dropped.
    struct Gone(Arc<Queue>);

    impl Drop for Gone {
        fn drop(&mut self) {
            self.0.gone();
        }
    }

    std::thread::spawn(move || {
        let gone = Gone(queue);
        let queue = &gone.0;
        while !queue.closed() {
            if PAUSE.load(Ordering::SeqCst) {
                PARKED.store(true, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            PARKED.store(false, Ordering::SeqCst);
            match event::poll(READER) {
                Ok(true) => match event::read() {
                    Ok(read) => {
                        if !queue.push(&read) {
                            return;
                        }
                    }
                    Err(_) => return,
                },
                // A poll that ends at once with nothing: the terminal
                // hung up, if it no longer answers for its size.
                Ok(false) => {
                    if ratatui::crossterm::terminal::size().is_err() {
                        return;
                    }
                }
                Err(_) => return,
            }
        }
    })
}

/// Writes `notice` on the bar's last line of `buf`, when nothing else is
/// on it: the command line, a question or a message there come first.
fn put_notice(buf: &mut ratatui::buffer::Buffer, notice: &str) {
    let area = buf.area;
    let line = Rect::new(
        area.x,
        area.y + area.height.saturating_sub(1),
        area.width,
        1,
    );
    if line.is_empty() || (line.x..line.right()).any(|x| buf[(x, line.y)].symbol() != " ") {
        return;
    }
    let room = usize::from(line.width.saturating_sub(1));
    buf.set_stringn(line.x + 1, line.y, notice, room, Style::default());
}

/// Whether the runner opens `url` in the system's browser: only an http
/// or https URL with a host, or a mailto URL with an address. The
/// opener would run anything else it is handed, a local file or a
/// `file://` URL included, so anything else is refused with why.
///
/// # Errors
///
/// Why `url` is not opened, to show the person.
pub fn browsable(url: &str) -> Result<(), String> {
    let refused = || {
        Err(format!(
            "not opened, only http, https and mailto links: {url:?}"
        ))
    };
    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return refused();
    }
    // The scheme as RFC 3986 spells it: a letter, then letters, digits,
    // `+`, `-` or `.`, up to the first colon.
    let Some((scheme, rest)) = url.split_once(':') else {
        return refused();
    };
    let spelled = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !spelled {
        return refused();
    }
    let scheme = scheme.to_ascii_lowercase();
    let fine = match scheme.as_str() {
        "http" | "https" => rest
            .strip_prefix("//")
            .and_then(|after| after.split(['/', '?', '#']).next())
            .is_some_and(|host| !host.is_empty()),
        "mailto" => !rest.is_empty(),
        _ => false,
    };
    if fine { Ok(()) } else { refused() }
}

/// Opens `url` in the system's browser if [`browsable`] lets it: the one
/// place the opener is called, so no URL reaches it unchecked.
fn browse(url: &str) -> Result<(), String> {
    browsable(url)?;
    let _ = open::that_detached(url);
    Ok(())
}

/// The most base64 bytes sent in one OSC 52: many terminals drop or cut
/// a longer one.
const CLIPBOARD_MOST: usize = 100_000;

/// What puts `text` on the system clipboard: OSC 52, the terminal's own,
/// so over SSH too. Under tmux (`tmux`) it goes in tmux's passthrough,
/// which hands it to the terminal outside.
///
/// # Errors
///
/// Text whose base64 is over 100 000 bytes is not sent: why, to show.
pub fn clipboard_sequence(text: &str, tmux: bool) -> Result<String, String> {
    use base64::Engine as _;
    let encoded = base64::engine::general_purpose::STANDARD.encode(text);
    if encoded.len() > CLIPBOARD_MOST {
        return Err("Too large to copy".to_owned());
    }
    let osc = format!("\u{1b}]52;c;{encoded}\u{7}");
    Ok(if tmux {
        // tmux's passthrough: every ESC inside doubled, ended by ST.
        format!(
            "\u{1b}Ptmux;{}\u{1b}\\",
            osc.replace('\u{1b}', "\u{1b}\u{1b}")
        )
    } else {
        osc
    })
}

/// Puts `text` on the system clipboard ([`clipboard_sequence`]); why not
/// when it is too large.
fn copy(text: &str) -> Result<(), String> {
    let tmux = std::env::var_os("TMUX").is_some_and(|tmux| !tmux.is_empty());
    let sequence = clipboard_sequence(text, tmux)?;
    let _ = execute!(io::stdout(), ratatui::crossterm::style::Print(sequence));
    Ok(())
}

#[cfg(test)]
mod notice_tests {
    use super::*;
    use ratatui::backend::TestBackend;

    struct Nothing;

    impl i3tui_tiles::Components for Nothing {
        fn names(&self) -> Vec<String> {
            Vec::new()
        }

        fn default_name(&self) -> String {
            String::new()
        }

        fn title(&self, _: &str) -> Option<String> {
            None
        }

        fn create(
            &mut self,
            _: &str,
            _: Option<&serde_json::Value>,
        ) -> Option<Box<dyn i3tui_tiles::Component>> {
            None
        }
    }

    fn last_line(manager: &mut i3tui_tiles::Manager) -> String {
        let Ok(mut terminal) = ratatui::Terminal::new(TestBackend::new(40, 6));
        let drawn = terminal.draw(|frame| {
            manager.view(frame);
            put_notice(frame.buffer_mut(), "the hint");
        });
        assert!(drawn.is_ok());
        let buf = terminal.backend().buffer();
        (0..40).map(|x| buf[(x, 5)].symbol()).collect()
    }

    #[test]
    fn the_notice_gives_way_to_the_command_line_and_a_message() {
        let mut manager =
            i3tui_tiles::Manager::new(i3tui_tiles::Config::default(), Box::new(Nothing));
        assert!(last_line(&mut manager).contains("the hint"), "shown idle");
        let _ = manager.command("cmdline");
        let line = last_line(&mut manager);
        assert!(
            line.starts_with(':') && !line.contains("the hint"),
            "{line:?}"
        );
        let mut manager =
            i3tui_tiles::Manager::new(i3tui_tiles::Config::default(), Box::new(Nothing));
        manager.say("saved".to_owned());
        let line = last_line(&mut manager);
        assert!(
            line.contains("saved") && !line.contains("the hint"),
            "{line:?}"
        );
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_first_signal_only_sets_the_flag_and_is_let_go_after() {
        let ending = ending_signals();
        assert!(!ending.ids.is_empty(), "watched");
        assert!(signal_hook::low_level::raise(signal_hook::consts::SIGINT).is_ok());
        assert!(ending.stop.load(Ordering::SeqCst), "the loop told to end");
        // Still here: the first signal ended nothing. Dropped, every
        // handler let go.
        drop(ending);
    }
}
