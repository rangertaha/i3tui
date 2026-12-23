//! The one place a program starts: a path and its arguments, never a
//! line for a shell. A unit's has its output read a line at a time, a
//! Terminal's runs in a pseudo-terminal.
//!
//! Whatever starts is held as an [`OwnedChild`], and it's owned the way
//! a task is: it leads a process group of its own, and when the handle
//! is dropped or stopped the whole group is asked to end (TERM), then
//! killed (KILL) after [`GRACE`]. Nothing has to remember to stop it, so
//! a panic, an early return or a view dropped without its effects run
//! leaves nothing behind. The kernel's tasks follow the same rule: a
//! task's handle settles it when dropped.

use std::io::{self, BufReader};
use std::path::PathBuf;
use std::process::{ChildStdin, Command, ExitStatus, Stdio};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::runtime::GRACE;

use crate::unit::Stream;

/// The most bytes one line of output holds. A longer line is dropped and
/// the log says so.
pub const LONGEST_LINE: usize = 16 << 10;

/// A program to start: a path or a name on `$PATH`, and the arguments it
/// gets as they are. Nothing reads them as a shell would, so `;`, `|`,
/// `$(…)` and quotes reach the program as written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Program {
    /// The program: a path, or a name looked up on `$PATH`.
    pub command: String,
    /// Its arguments, each one passed as it is.
    pub args: Vec<String>,
    /// The folder it starts in, the app's own when `None`.
    pub cwd: Option<PathBuf>,
    /// Set on top of the app's environment.
    pub env: Vec<(String, String)>,
}

impl Program {
    /// `command` with no arguments.
    #[must_use]
    pub fn new(command: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            ..Self::default()
        }
    }

    /// Adds arguments.
    #[must_use]
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }
}

/// What a line of output is handed to, with the stream it came on.
pub(crate) type Sink = Arc<dyn Fn(Stream, String) + Send + Sync>;

/// How a program ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exit {
    /// Its exit code, none when a signal ended it.
    pub code: Option<i32>,
    /// How it reads in a log: `exit 0`, `killed by signal 9`.
    pub said: String,
}

impl Exit {
    /// Whether it ended with code 0.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }
}

/// A program's process, however it was started.
enum Proc {
    Plain(std::process::Child),
    #[cfg(feature = "pty")]
    Pty(Box<dyn portable_pty::Child + Send + Sync>),
}

impl Proc {
    fn wait(&mut self) -> Exit {
        match self {
            Self::Plain(child) => child.wait().map_or_else(|_| lost(), describe_exit),
            #[cfg(feature = "pty")]
            Self::Pty(child) => child.wait().map_or_else(|_| lost(), pty_exit),
        }
    }

    #[cfg(not(unix))]
    fn try_wait(&mut self) -> Option<Exit> {
        match self {
            Self::Plain(child) => child.try_wait().ok().flatten().map(describe_exit),
            #[cfg(feature = "pty")]
            Self::Pty(child) => child.try_wait().ok().flatten().map(pty_exit),
        }
    }

    #[cfg(not(unix))]
    fn kill(&mut self) {
        match self {
            Self::Plain(child) => drop(child.kill()),
            #[cfg(feature = "pty")]
            Self::Pty(child) => drop(child.kill()),
        }
    }
}

/// An exit that couldn't be read.
fn lost() -> Exit {
    Exit {
        code: None,
        said: "ended".to_owned(),
    }
}

#[cfg(feature = "pty")]
#[allow(clippy::needless_pass_by_value)] // as `map_or_else` hands it
fn pty_exit(status: portable_pty::ExitStatus) -> Exit {
    if let Some(sig) = status.signal() {
        return Exit {
            code: None,
            said: format!("killed by {sig}"),
        };
    }
    let code = i32::try_from(status.exit_code()).unwrap_or(i32::MAX);
    Exit {
        code: Some(code),
        said: format!("exit {code}"),
    }
}

/// The exit, once the thread that waits on the process has it.
#[derive(Default)]
struct Reaped {
    exit: Mutex<Option<Exit>>,
    done: Condvar,
    /// Asked to be killed, where there are no process groups to signal.
    #[cfg(not(unix))]
    kill: std::sync::atomic::AtomicBool,
}

impl Reaped {
    fn exit(&self) -> Option<Exit> {
        self.exit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn wait(&self, most: Duration) -> Option<Exit> {
        let now = Instant::now();
        let end = now
            .checked_add(most)
            .unwrap_or(now + Duration::from_secs(1 << 30));
        let mut exit = self.exit.lock().unwrap_or_else(PoisonError::into_inner);
        while exit.is_none() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            exit = self
                .done
                .wait_timeout(exit, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        exit.clone()
    }
}

/// Watches a program's exit without owning it, for a thread that reads
/// its output and says when it ended.
#[derive(Clone)]
pub struct ExitWatch(Arc<Reaped>);

impl ExitWatch {
    /// Its exit, waiting up to `most` for it.
    #[must_use]
    pub fn wait(&self, most: Duration) -> Option<Exit> {
        self.0.wait(most)
    }
}

/// A program that started, and its process group, owned. Dropped, the
/// group is asked to end and then killed after [`GRACE`], on a thread of
/// its own so the drop never waits. [`OwnedChild::stop`] does the same
/// and waits.
pub struct OwnedChild {
    pid: u32,
    reaped: Arc<Reaped>,
    /// The threads reading its output.
    /// At most two: its output and its errors.
    readers: Vec<std::thread::JoinHandle<()>>,
    stdin: Option<ChildStdin>,
    /// When it was first asked to end.
    asked: Option<Instant>,
}

/// How a program's standard streams are set up.
#[derive(Clone, Copy)]
pub(crate) struct Io {
    /// Its standard input is a pipe you write to, not closed.
    pub(crate) stdin: bool,
    /// The most bytes a line of its output holds.
    pub(crate) longest: usize,
}

impl Io {
    /// Standard input closed, lines up to [`LONGEST_LINE`].
    pub(crate) const UNIT: Self = Self {
        stdin: false,
        longest: LONGEST_LINE,
    };
}

impl OwnedChild {
    /// Owns `proc`, a thread waiting on it so its exit is known the
    /// moment it ends.
    fn own(proc: Proc, pid: u32) -> io::Result<Self> {
        let reaped = Arc::new(Reaped::default());
        let shared = Arc::clone(&reaped);
        let mut proc = proc;
        let waiter = std::thread::Builder::new()
            .name("i3tui-reap".to_owned())
            .spawn(move || {
                #[cfg(unix)]
                let exit = proc.wait();
                #[cfg(not(unix))]
                let exit = loop {
                    if let Some(exit) = proc.try_wait() {
                        break exit;
                    }
                    if shared.kill.load(std::sync::atomic::Ordering::Relaxed) {
                        proc.kill();
                        break proc.wait();
                    }
                    std::thread::sleep(Duration::from_millis(20));
                };
                *shared.exit.lock().unwrap_or_else(PoisonError::into_inner) = Some(exit);
                shared.done.notify_all();
            });
        let child = Self {
            pid,
            reaped,
            readers: Vec::new(),
            stdin: None,
            asked: None,
        };
        match waiter {
            Ok(_) => Ok(child),
            Err(err) => {
                // Nothing would ever reap it, so it doesn't run.
                child.signal(true);
                Err(err)
            }
        }
    }

    /// Its standard input, the first time, when it was started with one.
    pub(crate) fn stdin(&mut self) -> Option<ChildStdin> {
        self.stdin.take()
    }

    /// Its process id, which is also its process group's.
    #[must_use]
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Its exit, when it has ended. Doesn't wait.
    #[must_use]
    pub fn ended(&self) -> Option<Exit> {
        self.reaped.exit()
    }

    /// A watch on its exit, for another thread.
    #[must_use]
    pub fn watch(&self) -> ExitWatch {
        ExitWatch(Arc::clone(&self.reaped))
    }

    /// Whether anything is left in the process group it led. Ask once it
    /// has ended: the group outlives it while what it started runs.
    #[must_use]
    pub fn group_left(&self) -> bool {
        group_left(self.pid)
    }

    /// Asks the process group to end: TERM, or KILL when `hard`. Where
    /// there are no groups, `hard` kills the process alone.
    pub(crate) fn signal(&self, hard: bool) {
        signal(self.pid, &self.reaped, hard);
    }

    /// Asks the group to end (TERM), once. Gives when it was first asked.
    pub(crate) fn ask(&mut self) -> Instant {
        if self.asked.is_none() {
            self.signal(false);
        }
        *self.asked.get_or_insert_with(Instant::now)
    }

    /// Ends what the process left in its group once it ended itself, like
    /// a program that forks and exits, or one that ends on TERM before
    /// what it started does: TERM, then KILL once [`GRACE`] has passed
    /// since the first ask. Then its output is read to the end, up to
    /// `wait`, so its last lines come before its exit.
    pub(crate) fn settle(&mut self, wait: Duration) {
        let mut killed_at: Option<Instant> = None;
        while self.group_left() {
            let asked = self.ask();
            match killed_at {
                None if asked.elapsed() >= GRACE => {
                    self.signal(true);
                    killed_at = Some(Instant::now());
                }
                // A zombie whose parent hasn't waited yet still counts.
                Some(at) if at.elapsed() >= wait => break,
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.drain(wait);
    }

    /// Waits up to `wait` for its output to be read to the end, so every
    /// line it wrote is in before its exit is. Something that left its
    /// group and holds the pipe can keep it open, hence the bound.
    fn drain(&mut self, wait: Duration) {
        let end = Instant::now() + wait;
        while self.readers.iter().any(|r| !r.is_finished()) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        for reader in std::mem::take(&mut self.readers) {
            if reader.is_finished() {
                let _ = reader.join();
            }
        }
    }

    /// Stops it and waits: TERM to the group, KILL after [`GRACE`], and
    /// what's left read. Gives its exit.
    #[must_use = "this is how it ended"]
    pub fn stop(mut self) -> Option<Exit> {
        if self.ended().is_none() {
            let asked = self.ask();
            let left = GRACE.saturating_sub(asked.elapsed());
            if self.reaped.wait(left).is_none() {
                self.signal(true);
                self.reaped.wait(GRACE);
            }
        }
        self.settle(Duration::from_millis(500));
        self.ended()
    }
}

impl Drop for OwnedChild {
    fn drop(&mut self) {
        if self.ended().is_some() && !self.group_left() {
            return;
        }
        self.ask();
        let reaped = Arc::clone(&self.reaped);
        let pid = self.pid;
        // The kill comes later, on a thread, so a drop on the UI thread
        // never waits out the grace.
        let _ = std::thread::Builder::new()
            .name("i3tui-stop".to_owned())
            .spawn(move || {
                if reaped.wait(GRACE).is_none() || group_left(pid) {
                    signal(pid, &reaped, true);
                }
            });
    }
}

/// Whether anything is left in the process group `pid` leads.
fn group_left(pid: u32) -> bool {
    #[cfg(unix)]
    {
        use rustix::process::{Pid, test_kill_process_group};
        i32::try_from(pid)
            .ok()
            .and_then(Pid::from_raw)
            .is_some_and(|pid| test_kill_process_group(pid).is_ok())
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}

/// Asks the process group `pid` leads to end: TERM, or KILL when `hard`.
/// Where there are no groups, `hard` kills the process alone.
fn signal(pid: u32, reaped: &Reaped, hard: bool) {
    #[cfg(unix)]
    {
        use rustix::process::{Pid, Signal, kill_process_group};
        let _ = reaped;
        let sig = if hard { Signal::KILL } else { Signal::TERM };
        // Never 0: that would be this process's own group.
        if let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) {
            let _ = kill_process_group(pid, sig);
        }
    }
    #[cfg(not(unix))]
    if hard {
        let _ = pid;
        reaped
            .kill
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Starts `program` with its output read on threads of their own, each
/// line handed to `sink`. Standard input is closed unless `io` says
/// otherwise. It leads a process group of its own, so a stop reaches
/// what it starts too, and what it leaves behind as it ends goes with
/// it.
#[track_caller]
pub(crate) fn start(program: &Program, sink: &Sink, io: Io) -> io::Result<OwnedChild> {
    i3tui_text::render::check_no_io("a program started");
    if program.command.trim().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no command"));
    }
    let mut command = Command::new(&program.command);
    command
        .args(&program.args)
        .stdin(if io.stdin {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(cwd) = &program.cwd {
        command.current_dir(cwd);
    }
    for (key, value) in &program.env {
        command.env(key, value);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn()?;
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let pid = child.id();
    let mut owned = OwnedChild::own(Proc::Plain(child), pid)?;
    owned.stdin = stdin;
    if let Some(out) = stdout {
        owned
            .readers
            .extend(read_lines(out, Stream::Out, Arc::clone(sink), io.longest));
    }
    if let Some(err) = stderr {
        owned
            .readers
            .extend(read_lines(err, Stream::Err, Arc::clone(sink), io.longest));
    }
    Ok(owned)
}

/// Starts `program` and lets it go: its input and output closed, in a
/// process group of its own, not owned, so it runs on after the app
/// ends. For a launcher, whose picks outlive it.
///
/// # Errors
///
/// It didn't start.
#[track_caller]
pub fn launch(program: &Program) -> io::Result<()> {
    i3tui_text::render::check_no_io("a program launched");
    if program.command.trim().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no command"));
    }
    let mut command = Command::new(&program.command);
    command
        .args(&program.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(cwd) = &program.cwd {
        command.current_dir(cwd);
    }
    for (key, value) in &program.env {
        command.env(key, value);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command.spawn().map(drop)
}

/// Runs `program` on the app's own terminal, its input and output the
/// app's, and waits for it to end: an editor the app hands the screen
/// to. It stays in the app's process group, so the terminal is its
/// while it runs. Put the terminal back before, and set it up again
/// after.
///
/// # Errors
///
/// It didn't start.
#[track_caller]
pub fn run_attached(program: &Program) -> io::Result<Exit> {
    i3tui_text::render::check_no_io("a program run on the terminal");
    if program.command.trim().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no command"));
    }
    let mut command = Command::new(&program.command);
    command.args(&program.args);
    if let Some(cwd) = &program.cwd {
        command.current_dir(cwd);
    }
    for (key, value) in &program.env {
        command.env(key, value);
    }
    command.status().map(describe_exit)
}

/// What a fixed program wrote, read whole up to `most` bytes, with how
/// it ended. For a short command with set arguments, like `git status`.
/// It's killed with its group if it runs past `within`.
///
/// # Errors
///
/// It didn't start, or ran too long.
#[track_caller]
pub fn output(program: &Program, most: usize, within: Duration) -> io::Result<(Vec<u8>, Exit)> {
    let out = Arc::new(Mutex::new((Vec::new(), 0usize)));
    let kept = Arc::clone(&out);
    let sink: Sink = Arc::new(move |stream, line: String| {
        if stream != Stream::Out {
            return;
        }
        let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
        let (bytes, seen) = &mut *kept;
        *seen += line.len() + 1;
        if bytes.len() + line.len() < most {
            bytes.extend_from_slice(line.as_bytes());
            bytes.push(b'\n');
        }
    });
    let mut child = start(
        program,
        &sink,
        Io {
            stdin: false,
            longest: most,
        },
    )?;
    let Some(exit) = child.reaped.wait(within) else {
        drop(child.stop());
        return Err(io::Error::new(io::ErrorKind::TimedOut, "it ran too long"));
    };
    child.settle(within);
    let bytes = std::mem::take(&mut out.lock().unwrap_or_else(PoisonError::into_inner).0);
    Ok((bytes, exit))
}

/// A program in a pseudo-terminal: its process, the terminal's side you
/// read and write, and what resizes it.
#[cfg(feature = "pty")]
pub struct Pty {
    /// The program, owned: dropped, its group goes.
    pub child: OwnedChild,
    /// Resizes the terminal. Dropped, the program hears its terminal
    /// hang up.
    pub master: Box<dyn portable_pty::MasterPty + Send>,
    /// What the program writes.
    pub reader: Box<dyn io::Read + Send>,
    /// What the program reads.
    pub writer: Box<dyn io::Write + Send>,
}

/// Starts `program` in a pseudo-terminal `rows` by `cols`, `TERM` set to
/// `xterm-256color`. It leads a session and a process group of its own.
///
/// # Errors
///
/// No pseudo-terminal, or the program didn't start.
#[cfg(feature = "pty")]
#[track_caller]
pub fn start_pty(program: &Program, rows: u16, cols: u16) -> io::Result<Pty> {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};

    i3tui_text::render::check_no_io("a program started");
    if program.command.trim().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no command"));
    }
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: rows.max(1),
            cols: cols.max(1),
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| io::Error::other(format!("no pseudo-terminal: {e}")))?;
    let mut command = CommandBuilder::new(&program.command);
    command.args(&program.args);
    if let Some(cwd) = program.cwd.clone().or_else(|| std::env::current_dir().ok()) {
        command.cwd(cwd);
    }
    command.env("TERM", "xterm-256color");
    for (key, value) in &program.env {
        command.env(key, value);
    }
    let reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| io::Error::other(format!("the program's output: {e}")))?;
    let writer = pair
        .master
        .take_writer()
        .map_err(|e| io::Error::other(format!("the program's input: {e}")))?;
    let child = pair
        .slave
        .spawn_command(command)
        .map_err(|e| io::Error::other(format!("{}: {e}", program.command)))?;
    // The program holds the other end now, so its output ends with it.
    drop(pair.slave);
    let pid = child.process_id().unwrap_or(0);
    let child = OwnedChild::own(Proc::Pty(child), pid)?;
    Ok(Pty {
        child,
        master: pair.master,
        reader,
        writer,
    })
}

/// Reads `from` a line at a time on a thread, until it ends. A line past
/// `longest` bytes is dropped, and `sink` hears of it as a system line.
fn read_lines(
    from: impl io::Read + Send + 'static,
    stream: Stream,
    sink: Sink,
    longest: usize,
) -> Option<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("i3tui-unit-output".to_owned())
        .spawn(move || {
            let mut reader = BufReader::new(from);
            let mut line = Vec::new();
            loop {
                match i3tui_text::line::read_line(&mut reader, &mut line, longest) {
                    Ok(i3tui_text::line::LineRead::End) | Err(_) => return,
                    Ok(i3tui_text::line::LineRead::TooLong) => sink(
                        Stream::System,
                        format!("a line longer than {longest} bytes was dropped"),
                    ),
                    Ok(i3tui_text::line::LineRead::Line) => {
                        while matches!(line.last(), Some(b'\n' | b'\r')) {
                            line.pop();
                        }
                        sink(stream, String::from_utf8_lossy(&line).into_owned());
                    }
                }
            }
        })
        .ok()
}

/// How an exit reads in a log and a health line: `exit 0`, `exit 3`,
/// `killed by signal 9`.
fn describe_exit(status: ExitStatus) -> Exit {
    if let Some(code) = status.code() {
        return Exit {
            code: Some(code),
            said: format!("exit {code}"),
        };
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return Exit {
                code: None,
                said: format!("killed by signal {sig}"),
            };
        }
    }
    lost()
}

#[cfg(test)]
mod tests {
    use super::{Io, Program, Sink, output, start};
    use crate::unit::Stream;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn alive(pid: u32) -> bool {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
            && !std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .unwrap_or_default()
                .contains(") Z ")
    }

    /// Dropping the handle ends the program and what it started, with no
    /// stop asked for.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_dropped_child_takes_its_group_with_it() {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&lines);
        let sink: Sink = Arc::new(move |stream, line| {
            if stream == Stream::Out {
                kept.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(line);
            }
        });
        let program = Program::new("sh").args(["-c", "sleep 30 & echo $!; wait"]);
        let child = start(&program, &sink, Io::UNIT).unwrap_or_else(|e| panic!("{e}"));
        let end = Instant::now() + Duration::from_secs(5);
        let grandchild = loop {
            if let Some(pid) = lines
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .first()
                .and_then(|l| l.trim().parse::<u32>().ok())
            {
                break pid;
            }
            assert!(Instant::now() < end, "the program said nothing");
            std::thread::sleep(Duration::from_millis(10));
        };
        let leader = child.pid();
        assert!(alive(grandchild));
        drop(child);
        let end = Instant::now() + Duration::from_secs(5);
        while (alive(grandchild) || alive(leader)) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!alive(grandchild), "what it started outlived it");
        assert!(!alive(leader), "it outlived its handle");
    }

    /// A stopped child is gone when the stop returns.
    #[cfg(unix)]
    #[test]
    fn a_stopped_child_has_ended() {
        let sink: Sink = Arc::new(|_, _| {});
        let child = start(&Program::new("sleep").args(["30"]), &sink, Io::UNIT)
            .unwrap_or_else(|e| panic!("{e}"));
        let exit = child.stop();
        assert!(exit.is_some_and(|e| !e.ok()));
    }

    /// Every line comes in before the exit does, and no more than asked.
    #[cfg(unix)]
    #[test]
    fn output_is_read_whole_before_the_exit() {
        let program = Program::new("seq").args(["1", "2000"]);
        let (bytes, exit) =
            output(&program, 1 << 20, Duration::from_secs(10)).unwrap_or_else(|e| panic!("{e}"));
        assert!(exit.ok());
        assert_eq!(String::from_utf8_lossy(&bytes).lines().count(), 2000);
        let (bytes, _) =
            output(&program, 100, Duration::from_secs(10)).unwrap_or_else(|e| panic!("{e}"));
        assert!(bytes.len() <= 100);
    }
}
