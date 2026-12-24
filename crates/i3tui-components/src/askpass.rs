//! The password for a program run as root: `sudo -A` runs the program
//! `SUDO_ASKPASS` names when, and only when, it needs a password, and
//! reads the password from what that prints. Ours is a script in a
//! folder only you can open, reading a pipe there. A thread of ours waits
//! to open the pipe to write, which it can only once the script opens it
//! to read: then sudo is asking, and the Terminal is told. Your answer is
//! written into the pipe, never to a file. Sudo that still remembers your
//! password asks nothing, so neither does the Terminal.

use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use rustix::fd::OwnedFd;
use rustix::fs::{CWD, FileType, Mode, OFlags};

/// Each Askpass's folder of its own within this process.
static MADE: AtomicU32 = AtomicU32::new(0);

/// What the thread and the Terminal share.
#[derive(Default)]
struct Shared {
    /// The pipe, open to write, while sudo is asking.
    asking: Option<OwnedFd>,
    /// Answered, and a new pipe made: the thread waits on it next.
    again: bool,
    /// The Terminal is gone.
    stop: bool,
}

type Link = Arc<(Mutex<Shared>, Condvar)>;

/// The pipe a sudo's password goes through, and the script reading it.
pub(crate) struct Askpass {
    folder: PathBuf,
    pipe: PathBuf,
    script: PathBuf,
    link: Link,
}

impl Askpass {
    /// A folder only you can open, with the script and its pipe in it,
    /// and a thread calling `asked` each time sudo asks.
    pub(crate) fn new(asked: impl Fn() + Send + 'static) -> io::Result<Self> {
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("i3tui-askpass-{}-{n}", std::process::id()));
        std::fs::DirBuilder::new().mode(0o700).create(&folder)?;
        let made = Self {
            pipe: folder.join("pipe"),
            script: folder.join("askpass"),
            folder,
            link: Link::default(),
        };
        new_pipe(&made.pipe)?;
        std::fs::write(&made.script, script_for(&made.pipe))?;
        std::fs::set_permissions(&made.script, std::fs::Permissions::from_mode(0o700))?;
        let (pipe, link) = (made.pipe.clone(), Arc::clone(&made.link));
        std::thread::Builder::new()
            .name("i3tui-askpass".to_owned())
            .spawn(move || watch(&pipe, &link, &asked))?;
        Ok(made)
    }

    /// The script, for `SUDO_ASKPASS`.
    pub(crate) fn script(&self) -> &Path {
        &self.script
    }

    /// Hands sudo `password`, then blanks it where it lies. A wrong one,
    /// sudo asks again.
    #[allow(
        clippy::disallowed_methods,
        reason = "bytes to have room for, not cells"
    )]
    pub(crate) fn answer(&self, password: &mut String) {
        let (lock, wake) = &*self.link;
        let mut shared = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pipe) = shared.asking.take() {
            // Room for the newline too: a string that grows moves, and
            // leaves the password where it was.
            let mut line = String::with_capacity(password.len() + 1);
            line.push_str(password);
            line.push('\n');
            let _ = rustix::io::write(&pipe, line.as_bytes());
            blank(&mut line);
            drop(pipe);
            let _ = new_pipe(&self.pipe);
            shared.again = true;
            wake.notify_all();
        }
        blank(password);
    }

    /// Hands sudo nothing: it takes that as no password and gives up.
    pub(crate) fn refuse(&self) {
        let (lock, wake) = &*self.link;
        let mut shared = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if shared.asking.take().is_some() {
            let _ = new_pipe(&self.pipe);
            shared.again = true;
            wake.notify_all();
        }
    }
}

impl Drop for Askpass {
    fn drop(&mut self) {
        let (lock, wake) = &*self.link;
        {
            let mut shared = lock.lock().unwrap_or_else(PoisonError::into_inner);
            shared.stop = true;
            shared.asking = None;
            wake.notify_all();
        }
        // A thread still waiting to open the pipe is let through by a
        // reader, sees it's to stop, and ends.
        let _ = rustix::fs::open(
            &self.pipe,
            OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        );
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The thread: waits for the script to open `pipe`, says so, and waits
/// for the answer and a new pipe before waiting again.
fn watch(pipe: &Path, link: &Link, asked: &dyn Fn()) {
    let (lock, wake) = &**link;
    loop {
        // Waits here till a reader opens it.
        let Ok(open) = rustix::fs::open(pipe, OFlags::WRONLY | OFlags::CLOEXEC, Mode::empty())
        else {
            return;
        };
        {
            let mut shared = lock.lock().unwrap_or_else(PoisonError::into_inner);
            if shared.stop {
                return;
            }
            shared.asking = Some(open);
            shared.again = false;
        }
        asked();
        let mut shared = lock.lock().unwrap_or_else(PoisonError::into_inner);
        while !shared.again && !shared.stop {
            shared = wake.wait(shared).unwrap_or_else(PoisonError::into_inner);
        }
        if shared.stop {
            return;
        }
    }
}

/// A pipe of its own at `pipe`, in place of the last: a script answered
/// still reads the old one, so only a script started after this opens
/// this one, and an ask is never taken for the one just answered.
fn new_pipe(pipe: &Path) -> io::Result<()> {
    let _ = std::fs::remove_file(pipe);
    rustix::fs::mknodat(CWD, pipe, FileType::Fifo, Mode::RUSR | Mode::WUSR, 0)?;
    Ok(())
}

/// The script: prints what comes through `pipe`, and that is all.
fn script_for(pipe: &Path) -> String {
    let quoted = pipe.to_string_lossy().replace('\'', r"'\''");
    format!("#!/bin/sh\nexec cat '{quoted}'\n")
}

/// `text`'s bytes written over with zeros where they lie, then emptied.
#[allow(
    clippy::disallowed_methods,
    reason = "its bytes are what is written over, not cells on a screen"
)]
fn blank(text: &mut String) {
    let zeros = "\0".repeat(text.len());
    text.replace_range(.., &zeros);
    text.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    fn until(done: &AtomicBool) -> bool {
        let start = Instant::now();
        while !done.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(2));
        }
        done.load(Ordering::SeqCst)
    }

    fn read_by_script(askpass: &Askpass) -> std::process::Child {
        let Ok(reader) = std::process::Command::new(askpass.script())
            .stdout(std::process::Stdio::piped())
            .spawn()
        else {
            panic!("runs")
        };
        reader
    }

    #[test]
    fn the_script_prints_the_answer_only_once_it_is_asked_and_again_when_asked_again() {
        let told = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&told);
        let Ok(askpass) = Askpass::new(move || flag.store(true, Ordering::SeqCst)) else {
            panic!("made")
        };
        std::thread::sleep(Duration::from_millis(30));
        assert!(!told.load(Ordering::SeqCst), "nothing asked yet");
        for password in ["first", "second"] {
            told.store(false, Ordering::SeqCst);
            let reader = read_by_script(&askpass);
            assert!(until(&told), "told it asked");
            let mut typed = password.to_owned();
            askpass.answer(&mut typed);
            assert_eq!(typed, "");
            let Ok(out) = reader.wait_with_output() else {
                panic!("ends")
            };
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                format!("{password}\n")
            );
        }
    }

    #[test]
    fn refused_the_script_prints_nothing() {
        let told = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&told);
        let Ok(askpass) = Askpass::new(move || flag.store(true, Ordering::SeqCst)) else {
            panic!("made")
        };
        let reader = read_by_script(&askpass);
        assert!(until(&told));
        askpass.refuse();
        let Ok(out) = reader.wait_with_output() else {
            panic!("ends")
        };
        assert_eq!(out.stdout, b"");
    }

    #[test]
    fn its_folder_is_yours_alone_and_goes_with_it() {
        let Ok(askpass) = Askpass::new(|| ()) else {
            panic!("made")
        };
        let folder = askpass.folder.clone();
        let mode = std::fs::metadata(&folder).map(|m| m.permissions().mode() & 0o777);
        assert_eq!(mode.ok(), Some(0o700));
        drop(askpass);
        assert!(!folder.exists());
    }

    #[test]
    fn blanking_leaves_nothing() {
        let mut text = "hunter2".to_owned();
        blank(&mut text);
        assert_eq!(text, "");
    }
}
