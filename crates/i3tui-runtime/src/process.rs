//! The one place a unit's program starts: a path and its arguments,
//! never a line for a shell, its output read a line at a time.

use std::io::{self, BufReader};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::Arc;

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

/// A program that started: its process, which the caller waits on and
/// stops.
pub(crate) struct Started {
    child: Child,
    /// The threads reading its output.
    readers: Vec<std::thread::JoinHandle<()>>,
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

impl Started {
    /// Its standard input, the first time, when it was started with one.
    pub(crate) fn stdin(&mut self) -> Option<ChildStdin> {
        self.child.stdin.take()
    }

    /// Its process id.
    pub(crate) fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Its exit, when it has ended. Doesn't wait.
    pub(crate) fn ended(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    /// Whether anything is left in the process group it led. Ask once it
    /// has ended: the group outlives it while what it started runs.
    pub(crate) fn group_left(&self) -> bool {
        #[cfg(unix)]
        {
            use rustix::process::{Pid, test_kill_process_group};
            i32::try_from(self.pid())
                .ok()
                .and_then(Pid::from_raw)
                .is_some_and(|pid| test_kill_process_group(pid).is_ok())
        }
        #[cfg(not(unix))]
        false
    }

    /// Waits up to `wait` for its output to be read to the end, so every
    /// line it wrote is in before its exit is. Something that left its
    /// group and holds the pipe can keep it open, hence the bound.
    pub(crate) fn drain(&mut self, wait: std::time::Duration) {
        let end = std::time::Instant::now() + wait;
        while self.readers.iter().any(|r| !r.is_finished()) && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for reader in std::mem::take(&mut self.readers) {
            if reader.is_finished() {
                let _ = reader.join();
            }
        }
    }
}

/// Starts `program` with its output read on threads of their own, each
/// line handed to `sink`. Standard input is closed unless `io` says
/// otherwise. On unix it leads a process group of its own, so a stop
/// reaches what it starts too, and what it leaves behind as it ends goes
/// with it.
pub(crate) fn start(program: &Program, sink: &Sink, io: Io) -> io::Result<Started> {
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
    let mut readers = Vec::new();
    if let Some(out) = child.stdout.take() {
        readers.extend(read_lines(out, Stream::Out, Arc::clone(sink), io.longest));
    }
    if let Some(err) = child.stderr.take() {
        readers.extend(read_lines(err, Stream::Err, Arc::clone(sink), io.longest));
    }
    Ok(Started { child, readers })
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

/// Asks the process group `pid` leads to end: TERM, or KILL when `hard`.
/// Where there are no groups, `hard` kills the process alone.
pub(crate) fn signal(started: &mut Started, hard: bool) {
    #[cfg(unix)]
    {
        use rustix::process::{Pid, Signal, kill_process_group};
        let sig = if hard { Signal::KILL } else { Signal::TERM };
        let pid = i32::try_from(started.pid()).ok().and_then(Pid::from_raw);
        let sent = pid.is_some_and(|pid| kill_process_group(pid, sig).is_ok());
        if !sent && hard {
            let _ = started.child.kill();
        }
    }
    #[cfg(not(unix))]
    if hard {
        let _ = started.child.kill();
    }
}

/// How an exit reads in a log and a health line: `exit 0`, `exit 3`,
/// `killed by signal 9`.
pub(crate) fn describe(status: ExitStatus) -> (Option<i32>, String) {
    if let Some(code) = status.code() {
        return (Some(code), format!("exit {code}"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return (None, format!("killed by signal {sig}"));
        }
    }
    (None, "ended".to_owned())
}
