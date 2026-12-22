//! The terminal, when stdin is a pipe and stdout is read by a script.
//!
//! The runner reads keys from stdin's terminal and draws on stdout, and
//! refuses to start when either isn't one. dmenu's contract has the
//! choices on stdin and the answer on stdout. So, once stdin is read,
//! stdout is kept aside for the answer and `/dev/tty` is put on both:
//! the menu draws on the terminal and reads its keys there, and the
//! script reads only the answer.

use std::fs::{File, OpenOptions};
use std::io::{self, Write as _};
use std::os::fd::AsFd as _;

/// The terminal on stdin and stdout, and the stdout it had, for the
/// answer.
#[derive(Debug)]
pub struct Tty {
    answer: File,
}

impl Tty {
    /// Opens the controlling terminal and puts it on stdin and stdout,
    /// keeping a copy of stdout as it was.
    ///
    /// # Errors
    ///
    /// No controlling terminal (started by a key binding with no
    /// terminal around it), or a descriptor couldn't be copied.
    pub fn take() -> io::Result<Self> {
        let tty = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/tty")
            .map_err(|why| {
                io::Error::new(
                    why.kind(),
                    format!("no terminal to draw on ({why}): run it in one, as `alacritty -e i3tui-menu`"),
                )
            })?;
        io::stdout().flush()?;
        let answer = File::from(io::stdout().as_fd().try_clone_to_owned()?);
        rustix::stdio::dup2_stdin(&tty)?;
        rustix::stdio::dup2_stdout(&tty)?;
        Ok(Self { answer })
    }

    /// Where the answer goes: stdout as it was before.
    pub fn answer(&mut self) -> &mut File {
        &mut self.answer
    }
}

/// The terminal's title set to `title` (OSC 2), the one it had pushed
/// on its stack first (xterm's `CSI 22;2t`), for an i3 rule to find the
/// window by.
pub fn push_title(title: &str) {
    let title: String = title.chars().filter(|c| !c.is_control()).collect();
    let mut out = io::stdout();
    let _ = write!(out, "\u{1b}[22;2t\u{1b}]2;{title}\u{7}");
    let _ = out.flush();
}

/// The title the terminal had before [`push_title`], back.
pub fn pop_title() {
    let mut out = io::stdout();
    let _ = write!(out, "\u{1b}[23;2t");
    let _ = out.flush();
}
