//! The runner: [`run`] an [`Application`] in the terminal until it ends.

use std::io::{self, IsTerminal as _};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use ratatui::crossterm::cursor::SetCursorStyle;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// The longest the loop sleeps with nothing to wake it: it looks again
/// at what changed by itself without saying (work that has no waker).
/// Input and woken work wake it at once.
const SLOW: Duration = Duration::from_millis(250);
/// How often the terminal's reader looks whether the loop has ended.
const READER: Duration = Duration::from_millis(50);
/// How soon it draws again while a motion is drawn in steps.
const FRAME: Duration = Duration::from_millis(16);
/// The longest the loop takes keys already waiting before it draws: a
/// held key or a paste is answered by one frame, not one a key.
const DRAIN: Duration = Duration::from_millis(12);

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

    /// What its background work wakes the loop with when it lands: the
    /// runner says what waking does. None: the loop finds such work at
    /// its slow look.
    fn waker(&self) -> Option<i3tui_data::waker::Waker> {
        None
    }
}

/// What wakes the loop.
enum Wake {
    /// The terminal sent something: a key, the mouse, a resize.
    Input(event::Event),
    /// Background work landed.
    Data,
    /// The terminal is gone (hung up, closed): nothing more comes.
    Gone,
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
    // The hook as it was, put back when the run ends: a panic on any
    // thread after it is reported again, as before it.
    let before: std::sync::Arc<PanicHook> = std::sync::Arc::from(std::panic::take_hook());
    let put_back = {
        let before = std::sync::Arc::clone(&before);
        move || {
            let before = std::sync::Arc::clone(&before);
            std::panic::set_hook(Box::new(move |info| before(info)));
        }
    };
    // The hook in place before the terminal is set up: a background
    // panic in between would put it back under the running interface.
    restore_only_from_main(Arc::clone(&before));
    let mut terminal = set_up().map_err(|_| {
        ratatui::restore();
        put_back();
        RunError::Terminal
    })?;
    let ending = ending_signals();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _mouse = MouseCapture::on();
        turn(&mut terminal, app, &ending.stop)
    }));
    // However the loop ended (a key, a signal, an error, a panic), what
    // is not yet written is written.
    app.save();
    ratatui::restore();
    put_back();
    let (told, more) = BACKGROUND_PANICS
        .lock()
        .map(|mut panics| {
            (
                std::mem::take(&mut panics.told),
                std::mem::take(&mut panics.more),
            )
        })
        .unwrap_or_default();
    for said in told {
        eprintln!("{said}");
    }
    if more > 0 {
        eprintln!("and {more} more background panics");
    }
    let outcome = outcome.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    outcome.map_err(|_| RunError::Terminal)
}

/// A panic hook, as `std::panic::take_hook` gives it.
type PanicHook = dyn Fn(&std::panic::PanicHookInfo<'_>) + Sync + Send + 'static;

/// What panicked on threads other than the main one while the run
/// went on: told on stderr once the terminal is put back.
static BACKGROUND_PANICS: std::sync::Mutex<Panics> = std::sync::Mutex::new(Panics {
    told: Vec::new(),
    more: 0,
});

/// Background panics kept for the end of the run: the first
/// [`Panics::MOST`] in full, then only counted, so work that panics
/// again and again (a task restarted) grows nothing for a long run.
struct Panics {
    told: Vec<String>,
    more: usize,
}

impl Panics {
    const MOST: usize = 20;
}

/// The terminal as ratatui sets it up (raw mode, the alternate screen),
/// without the panic hook it would set: [`restore_only_from_main`] is
/// the one.
fn set_up() -> io::Result<ratatui::DefaultTerminal> {
    ratatui::crossterm::terminal::enable_raw_mode()?;
    execute!(
        io::stdout(),
        ratatui::crossterm::terminal::EnterAlternateScreen
    )?;
    ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(io::stdout()))
}

/// A panic on the main thread puts the terminal back, then is reported
/// by `report`. Putting the terminal back for a background thread's
/// panic would leave the interface running in a terminal no longer set
/// up for it. A background panic is kept instead, and told when the run
/// ends: never lost, as printing it now (over the screen) would be.
fn restore_only_from_main(report: Arc<PanicHook>) {
    let main = std::thread::current().id();
    std::panic::set_hook(Box::new(move |info| {
        if std::thread::current().id() == main {
            ratatui::restore();
            report(info);
        } else if let Ok(mut panics) = BACKGROUND_PANICS.lock() {
            if panics.told.len() >= Panics::MOST {
                panics.more += 1;
                return;
            }
            let thread = std::thread::current();
            panics.told.push(format!(
                "thread '{}' {info}",
                thread.name().unwrap_or("<unnamed>")
            ));
        }
    }));
}

/// The terminal's mouse reports, on while this lives: turned off on the
/// way out, a panic included, the cursor's shape with them.
struct MouseCapture;

impl MouseCapture {
    fn on() -> Self {
        // A terminal that cannot report the mouse still takes the keys.
        // Where text is typed, the cursor is a blinking bar.
        let _ = execute!(
            io::stdout(),
            EnableMouseCapture,
            EnableBracketedPaste,
            SetCursorStyle::BlinkingBar
        );
        Self
    }
}

impl Drop for MouseCapture {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            DisableMouseCapture,
            DisableBracketedPaste,
            SetCursorStyle::DefaultUserShape
        );
    }
}

/// The signals that ask a program to end, watched while [`run`] runs:
/// the first sets the flag the loop ends on; a second, the loop not
/// having ended (a hung draw, a hung `save`), ends the process, as the
/// signal would have. Let go when dropped, the signals' own way back.
struct Ending {
    stop: Arc<AtomicBool>,
    ids: Vec<signal_hook::SigId>,
}

impl Drop for Ending {
    fn drop(&mut self) {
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

/// A flag the signals that ask a program to end set: SIGTERM, SIGINT
/// (sent from outside: in the terminal Ctrl+C is a key), and SIGHUP where
/// there is one. A signal that cannot be watched is only not watched.
fn ending_signals() -> Ending {
    use signal_hook::consts::{SIGINT, SIGTERM};
    let stop = Arc::new(AtomicBool::new(false));
    #[cfg(unix)]
    let signals = [SIGTERM, SIGINT, signal_hook::consts::SIGHUP];
    #[cfg(not(unix))]
    let signals = [SIGTERM, SIGINT];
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
    Ending { stop, ids }
}

/// The loop: draw when something changed, then sleep until something
/// wakes it (a key, background work, a frame of a motion, the clock's
/// minute, the slow look); until a key to leave or a signal to end.
fn turn<T: Application>(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut T,
    stop: &AtomicBool,
) -> io::Result<()> {
    let (sender, wakes) = mpsc::channel();
    let ended = Arc::new(AtomicBool::new(false));
    let _reader = Reader {
        thread: Some(read_input(sender.clone(), Arc::clone(&ended))),
        ended,
    };
    // One wake on its way at most: work that wakes faster than the loop
    // turns would queue wakes without end, and the keys behind them.
    let woken = Arc::new(AtomicBool::new(false));
    if let Some(waker) = app.waker() {
        let woken = Arc::clone(&woken);
        waker.set(move || {
            if !woken.swap(true, Ordering::SeqCst) {
                let _ = sender.send(Wake::Data);
            }
        });
    }
    turn_until_ended(terminal, app, stop, &wakes, &woken)
}

/// The terminal's reader, told to end and waited for when dropped: on
/// any way out of the loop, a panic too, so it never goes on taking
/// keys meant for whatever runs after.
struct Reader {
    thread: Option<std::thread::JoinHandle<()>>,
    ended: Arc<AtomicBool>,
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The terminal's reader: sends each event to the loop, until the loop
/// has ended (it looks every [`READER`], so it never takes a key meant
/// for whatever runs after), or the terminal is gone, which it says.
fn read_input(sender: mpsc::Sender<Wake>, ended: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while !ended.load(Ordering::SeqCst) {
            let read = match event::poll(READER) {
                Ok(true) => event::read().map(Some),
                Ok(false) => Ok(None),
                Err(err) => Err(err),
            };
            match read {
                Ok(Some(read)) => {
                    if sender.send(Wake::Input(read)).is_err() {
                        return;
                    }
                }
                // A poll that ends at once with nothing: the terminal
                // hung up, if it no longer answers for its size.
                Ok(None) => {
                    if ratatui::crossterm::terminal::size().is_err() {
                        let _ = sender.send(Wake::Gone);
                        return;
                    }
                }
                Err(_) => {
                    let _ = sender.send(Wake::Gone);
                    return;
                }
            }
        }
    })
}

fn turn_until_ended<T: Application>(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut T,
    stop: &AtomicBool,
    wakes: &mpsc::Receiver<Wake>,
    woken: &AtomicBool,
) -> io::Result<()> {
    let mut dirty = true;
    let mut minute = String::new();
    // When the first key not yet drawn came: what key-to-frame measures.
    let mut waiting: Option<Instant> = None;
    loop {
        if stop.load(Ordering::Relaxed) {
            app.exit();
            return Ok(());
        }
        let now = chrono::Local::now();
        let clock = now.format("%H:%M").to_string();
        if clock != minute {
            app.minute(&clock);
            minute = clock;
            dirty = true;
        }
        if dirty || app.manager().animating() || app.manager().stale() {
            dirty = false;
            let drawn = Instant::now();
            let keyed = waiting.take();
            draw(terminal, app)?;
            if let Some(text) = app.take_clipboard()
                && let Err(why) = copy(&text)
            {
                app.manager().say(why);
                dirty = true;
            }
            // The browser opened apart: the loop does not wait on it, and
            // a failure to open is the opener's to say.
            if let Some(url) = app.take_browse()
                && let Err(why) = browse(&url)
            {
                app.browse_refused(&why);
                dirty = true;
            }
            record(app, drawn, keyed);
        }
        // Asleep until a key, woken work, a motion's next frame, or the
        // clock's next minute, at the longest the slow look.
        let next_minute = Duration::from_secs(60 - u64::from(chrono::Timelike::second(&now)));
        let wait = if app.manager().animating() {
            FRAME
        } else {
            SLOW.min(next_minute)
        };
        match wakes.recv_timeout(wait) {
            Ok(Wake::Input(read)) => {
                waiting.get_or_insert_with(Instant::now);
                dirty |= hand(app, &read);
                dirty |= drain(app, wakes, woken);
                if app.exiting() {
                    return Ok(());
                }
            }
            Ok(Wake::Data) => woken.store(false, Ordering::SeqCst),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            // Nobody to show it to: it ends, as a signal would end it.
            Ok(Wake::Gone) => {
                app.exit();
                return Ok(());
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(io::Error::other("the terminal's reader stopped"));
            }
        }
        dirty |= app.tick(Instant::now());
        // Its own work may end it (the last of its panes gone).
        if app.exiting() {
            return Ok(());
        }
    }
}

/// Draws the screen, the application's notice over the bar's last line.
fn draw<T: Application>(terminal: &mut ratatui::DefaultTerminal, app: &mut T) -> io::Result<()> {
    terminal.draw(|frame| {
        app.manager().view(frame);
        if let Some(notice) = app.notice() {
            put_notice(frame.buffer_mut(), notice);
        }
    })?;
    Ok(())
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

/// Adds a frame's costs to the metrics, while they record: the draw and
/// the flush since `drawn`, the time from `keyed` (the first key it
/// answers) to now, and the memory held.
fn record<T: Application>(app: &mut T, drawn: Instant, keyed: Option<Instant>) {
    let book = app.manager().metrics_mut();
    if !book.on() {
        return;
    }
    let now = Instant::now();
    book.time("frame.draw+flush", now.duration_since(drawn), now);
    if let Some(keyed) = keyed {
        book.time("key.to-frame", now.duration_since(keyed), now);
    }
    if let Some(megabytes) = resident_megabytes() {
        book.record("memory.resident-mb", megabytes, now);
    }
}

/// The memory the process holds, in megabytes: Linux's resident set, by
/// `/proc/self/statm` (none elsewhere).
fn resident_megabytes() -> Option<f64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: f64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096.0 / (1024.0 * 1024.0))
}

/// Hands the application every event already waiting, for up to
/// [`DRAIN`]: a held key or a paste answered by one frame. Whether any
/// was one the screen answers.
fn drain<T: Application>(app: &mut T, wakes: &mpsc::Receiver<Wake>, woken: &AtomicBool) -> bool {
    let began = Instant::now();
    let mut dirty = false;
    while !app.exiting() && began.elapsed() < DRAIN {
        match wakes.try_recv() {
            Ok(Wake::Input(read)) => dirty |= hand(app, &read),
            Ok(Wake::Data) => woken.store(false, Ordering::SeqCst),
            Ok(Wake::Gone) => app.exit(),
            Err(_) => break,
        }
    }
    dirty
}

/// Hands `read` over: whether it was one the screen answers (a key, the
/// mouse, a resize).
fn hand<T: Application>(app: &mut T, read: &event::Event) -> bool {
    let handed = match read {
        event::Event::Key(key) => Some(i3tui_tiles::Event::Key(*key)),
        event::Event::Mouse(mouse) => Some(i3tui_tiles::Event::Mouse(*mouse)),
        event::Event::Paste(text) => Some(i3tui_tiles::Event::Paste(text.clone())),
        event::Event::Resize(..) => return true,
        _ => None,
    };
    let Some(handed) = handed else {
        return false;
    };
    if app.event(handed, Instant::now()) == Flow::Exit {
        app.exit();
    }
    true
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
