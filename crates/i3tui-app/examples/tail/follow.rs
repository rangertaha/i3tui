//! Following a file as it grows: its new bytes read each poll and cut
//! into lines for an inbox the pane empties as it draws.

use std::collections::VecDeque;
use std::fs::Metadata;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

/// The longest line kept whole, in bytes: a file that writes no newline
/// is shown in lines this long, never held in memory as it grows.
pub(crate) const LONGEST: usize = 64 * 1024;

/// How much is read at a time, in bytes.
const CHUNK: u64 = 1024 * 1024;

/// A file removed as this is dropped: the demo log, gone when the
/// example ends rather than left in the temporary folder run after run.
pub(crate) struct Removed(pub(crate) PathBuf);

impl Drop for Removed {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Lines read and not yet shown: the newest `most` of them, and how many
/// older ones were dropped to keep to that (a pane hidden for long).
#[derive(Debug)]
pub(crate) struct Inbox {
    most: usize,
    lines: VecDeque<String>,
    dropped: u64,
}

impl Inbox {
    /// An empty inbox that keeps at most `most` lines.
    pub(crate) fn new(most: usize) -> Self {
        Self {
            most: most.max(1),
            lines: VecDeque::new(),
            dropped: 0,
        }
    }

    /// `line` in, the oldest out when it is full.
    pub(crate) fn push(&mut self, line: String) {
        if self.lines.len() == self.most {
            self.lines.pop_front();
            self.dropped += 1;
        }
        self.lines.push_back(line);
    }

    /// The lines waiting, oldest first, taken.
    pub(crate) fn take(&mut self) -> Vec<String> {
        self.lines.drain(..).collect()
    }

    /// How many lines were dropped in all.
    pub(crate) const fn dropped(&self) -> u64 {
        self.dropped
    }
}

/// A file followed: where its read is up to, and which file it was.
#[derive(Debug)]
pub(crate) struct Follower {
    path: PathBuf,
    offset: u64,
    /// The file read, as its device and inode: another one at the path
    /// (rotated) is read from its start, whatever its size.
    id: Option<(u64, u64)>,
    /// The unended line's bytes: a character cut across two reads is
    /// read whole, never as two halves replaced. Never a newline in it.
    partial: Vec<u8>,
    /// Only its last lines taken: the first time it is there.
    first: bool,
    /// How many of a file's last lines are read as it opens.
    last: usize,
}

impl Follower {
    /// Follows `path`, its last `last` lines first.
    pub(crate) fn new(path: PathBuf, last: usize) -> Self {
        Self {
            path,
            offset: 0,
            id: None,
            partial: Vec::new(),
            first: true,
            last,
        }
    }

    /// How many bytes of an unended line are held.
    #[allow(dead_code, reason = "the tests read it")]
    pub(crate) fn pending(&self) -> usize {
        self.partial.len()
    }

    /// Reads what was written since, its lines into `inbox`.
    pub(crate) fn poll(&mut self, inbox: &Mutex<Inbox>) {
        let Ok(mut file) = std::fs::File::open(&self.path) else {
            return;
        };
        let meta = file.metadata().ok();
        let size = meta.as_ref().map_or(0, Metadata::len);
        let id = meta.as_ref().and_then(identity);
        if size < self.offset || (self.id.is_some() && id != self.id) {
            self.offset = 0;
            self.partial.clear();
        }
        self.id = id;
        let mut kept: VecDeque<String> = VecDeque::new();
        while size > self.offset && file.seek(SeekFrom::Start(self.offset)).is_ok() {
            let mut bytes = Vec::new();
            let want = (size - self.offset).min(CHUNK);
            if (&mut file).take(want).read_to_end(&mut bytes).is_err() || bytes.is_empty() {
                break;
            }
            self.offset += bytes.len() as u64;
            let lines = self.cut(&bytes);
            if self.first {
                kept.extend(lines);
                let over = kept.len().saturating_sub(self.last);
                kept.drain(..over);
            } else {
                let mut inbox = inbox.lock().unwrap_or_else(PoisonError::into_inner);
                for line in lines {
                    inbox.push(line);
                }
            }
        }
        if self.first {
            let mut inbox = inbox.lock().unwrap_or_else(PoisonError::into_inner);
            for line in kept {
                inbox.push(line);
            }
        }
        // Its last lines taken once it is there: a file made later starts
        // at its last lines too.
        self.first = false;
    }

    /// The lines `bytes` end, after what was held. Each byte is looked at
    /// once: the held part has no newline in it.
    fn cut(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        let mut pieces = bytes.split(|byte| *byte == b'\n').peekable();
        while let Some(piece) = pieces.next() {
            self.partial.extend_from_slice(piece);
            if pieces.peek().is_some() {
                lines.push(String::from_utf8_lossy(&self.partial).into_owned());
                self.partial.clear();
            } else {
                while self.partial.len() >= LONGEST {
                    let at = boundary(&self.partial, LONGEST);
                    let rest = self.partial.split_off(at);
                    lines.push(String::from_utf8_lossy(&self.partial).into_owned());
                    self.partial = rest;
                }
            }
        }
        lines
    }
}

/// Where to cut `bytes` at most `at` in: not inside a UTF-8 character.
fn boundary(bytes: &[u8], at: usize) -> usize {
    let mut cut = at.min(bytes.len());
    while cut > at.saturating_sub(3) && cut > 0 && bytes.get(cut).is_some_and(|b| b & 0xC0 == 0x80)
    {
        cut -= 1;
    }
    if cut == 0 { at.min(bytes.len()) } else { cut }
}

/// Which file `meta` is, where the system says.
#[cfg(unix)]
#[allow(
    clippy::unnecessary_wraps,
    reason = "none where the system does not say"
)]
fn identity(meta: &Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt as _;
    Some((meta.dev(), meta.ino()))
}

/// Which file `meta` is: not said here, so only a shrink is seen.
#[cfg(not(unix))]
fn identity(_: &Metadata) -> Option<(u64, u64)> {
    None
}
