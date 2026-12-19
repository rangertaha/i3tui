//! The state file: one JSON document, written atomically, and set aside
//! when it no longer reads.
//!
//! The host decides where the file is and when to write it (after an
//! [`Effect::Save`], debounced). Reading never restores by itself: the
//! host hands what was read to [`Manager::offer`], and the person
//! chooses to restore it.
//!
//! [`Effect::Save`]: crate::Effect::Save
//! [`Manager::offer`]: crate::Manager::offer

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::state::{State, StateError};

/// The most of a state file read: one bigger is refused, not read.
pub const LARGEST: u64 = 64 * 1024 * 1024;

/// What reading the state file found.
#[derive(Debug)]
pub enum Loaded {
    /// There is no file: nothing was saved yet.
    Missing,
    /// A session, read and checked.
    Session(Box<State>),
    /// The file does not hold a session this build reads. It was moved
    /// aside, to `to`, so the next save does not write over it.
    SetAside {
        /// Where the file is now.
        to: PathBuf,
        /// Why it was refused.
        why: StateError,
    },
}

/// Reads the state file at `path`.
///
/// # Errors
///
/// The file exists and cannot be read, or cannot be moved aside. One
/// over [`LARGEST`] bytes, or a pipe or a device in its place, is an
/// error, left where it is.
pub fn load(path: &Path) -> io::Result<Loaded> {
    let bytes = match i3tui_text::file::read(path, LARGEST) {
        Ok(bytes) => bytes,
        Err(missing) if missing.kind() == io::ErrorKind::NotFound => return Ok(Loaded::Missing),
        Err(other) => return Err(other),
    };
    // A file that is not UTF-8 is one that does not read, set aside as
    // any other rather than an error that stops the start.
    let read = String::from_utf8(bytes)
        .map_err(|bad| {
            let good = &bad.as_bytes()[..bad.utf8_error().valid_up_to()];
            let line_start = good
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |at| at + 1);
            StateError::Unreadable {
                line: good.split(|b| *b == b'\n').count(),
                column: good.len() - line_start + 1,
            }
        })
        .and_then(|text| State::from_json(&text));
    match read {
        Ok(state) => Ok(Loaded::Session(Box::new(state))),
        Err(why) => {
            let to = aside(path);
            fs::rename(path, &to)?;
            Ok(Loaded::SetAside { to, why })
        }
    }
}

/// Where a file that does not read is moved: beside it, `.unreadable`
/// added to its name, and a number after that when a file set aside
/// before already has the name, so none is written over.
fn aside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".unreadable");
    let first = path.with_file_name(&name);
    if !first.exists() {
        return first;
    }
    let numbered = |n: u128| {
        let mut numbered = name.clone();
        numbered.push(format!(".{n}"));
        path.with_file_name(numbered)
    };
    (1..=999)
        .map(numbered)
        .find(|candidate| !candidate.exists())
        // Every number taken: the time's, never one set aside before.
        .unwrap_or_else(|| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_nanos());
            numbered(now)
        })
}

/// Writes `state` to the state file at `path`, making its folder: to a
/// file beside it first, then renamed over it, so a reader finds the old
/// document or the new one, never part of one.
///
/// # Errors
///
/// The folder or the file cannot be written.
pub fn save(path: &Path, state: &State) -> io::Result<()> {
    let text = state
        .to_json()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "the state is not JSON"))?;
    save_text(path, &text)
}

/// [`save`] for a state the host made JSON itself (once, to tell whether
/// it changed): `text` written as [`save`] writes.
///
/// # Errors
///
/// The folder or the file cannot be written.
pub fn save_text(path: &Path, text: &str) -> io::Result<()> {
    i3tui_text::save::write(path, text.as_bytes())
}
