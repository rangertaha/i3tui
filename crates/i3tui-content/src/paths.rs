//! Files and folders on disk as i3tui shows them: what a link is, a name
//! made safe to draw, and a name shown found on disk again. The explorer
//! and the widgets' file browser both read folders through here, so a
//! link, a loop or a name that isn't UTF-8 is handled the same in both.
//!
//! A link is what it points at: a link to a folder is a folder, a link to
//! a file a file. One that points nowhere, or round in a loop, is
//! [`Kind::Broken`], never followed. A walk down the tree never goes into
//! a link ([`Entry::walked`]), as one back up would go round for ever.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// What a path is, a link's by what it points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A folder.
    Folder,
    /// A file.
    File,
    /// A pipe, a socket or a device: never opened, as a named pipe's open
    /// waits for a writer.
    Other,
    /// Nothing there to read: a link to nothing or round in a loop, or a
    /// path that can't be looked at.
    Broken,
}

/// A path on disk, resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Where it is, as listed (a link's own path, not its target's).
    pub path: PathBuf,
    /// Its name as shown: [`shown`].
    pub name: String,
    /// What it is.
    pub kind: Kind,
    /// Whether it is a link.
    pub link: bool,
    /// A file's size in bytes (a link's, its target's), else 0.
    pub size: u64,
}

impl Entry {
    /// Whether it opens as a folder.
    #[must_use]
    pub fn folder(&self) -> bool {
        self.kind == Kind::Folder
    }

    /// Whether a walk down the tree goes into it: a folder, but not by a
    /// link.
    #[must_use]
    pub fn walked(&self) -> bool {
        self.folder() && !self.link
    }
}

/// `name` as drawn: not UTF-8 read lossily, control characters (an
/// escape in a file name included) taken out.
#[must_use]
pub fn shown(name: &OsStr) -> String {
    crate::text::printable(&name.to_string_lossy()).into_owned()
}

/// The name of `path` as drawn, or the whole path for one with no name
/// (`/`).
#[must_use]
pub fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || crate::text::printable(&path.display().to_string()).into_owned(),
        shown,
    )
}

/// `path` resolved: a link by what it points at.
#[must_use]
pub fn resolve(path: &Path) -> Entry {
    let own = fs::symlink_metadata(path);
    let link = own.as_ref().is_ok_and(fs::Metadata::is_symlink);
    let target = if link { fs::metadata(path) } else { own };
    entry(path.to_path_buf(), link, target.ok())
}

/// The entries of `dir`, the first `most` it gives, in the order read.
///
/// # Errors
///
/// `dir` can't be read.
pub fn listing(dir: &Path, most: usize) -> io::Result<Vec<Entry>> {
    Ok(fs::read_dir(dir)?
        .filter_map(Result::ok)
        .take(most)
        .map(|found| {
            let path = found.path();
            // An entry's own metadata never follows a link; only a link
            // is followed, to what it points at.
            if found.file_type().is_ok_and(|kind| kind.is_symlink()) {
                let target = fs::metadata(&path).ok();
                entry(path, true, target)
            } else {
                let meta = found.metadata().ok();
                entry(path, false, meta)
            }
        })
        .collect())
}

/// Where `shown` (a name as [`shown`] gives it) is in `dir`: the path of
/// that name if it's a plain file name, else the entry it was shown for
/// (one not UTF-8, `caf\xe9`, or with a control character in it). None
/// when no entry shows as it and it isn't a plain name.
///
/// The path found is always in `dir`. A name with a control character
/// in it can show as `..`, `.` or nothing, and joined as it shows it
/// would be the folder above, or `dir` itself.
#[must_use]
pub fn child(dir: &Path, shown_as: &str) -> Option<PathBuf> {
    if plain(shown_as) {
        let joined = dir.join(shown_as);
        if fs::symlink_metadata(&joined).is_ok() {
            return Some(joined);
        }
    }
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .find(|found| shown(&found.file_name()) == shown_as)
        .map(|found| found.path())
        .or_else(|| plain(shown_as).then(|| dir.join(shown_as)))
}

/// Whether `name` is one file name: not empty, not `.` or `..`, and no
/// separator in it.
fn plain(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!(parts.next(), Some(std::path::Component::Normal(part)) if part == name)
        && parts.next().is_none()
}

fn entry(path: PathBuf, link: bool, meta: Option<fs::Metadata>) -> Entry {
    let (kind, size) = match meta {
        None => (Kind::Broken, 0),
        Some(meta) if meta.is_dir() => (Kind::Folder, 0),
        Some(meta) if meta.is_file() => (Kind::File, meta.len()),
        Some(_) => (Kind::Other, 0),
    };
    Entry {
        name: name_of(&path),
        path,
        kind,
        link,
        size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_name_shown_as_dots_or_nothing_never_leaves_its_folder() {
        use std::os::unix::ffi::OsStrExt;
        let Ok(dir) = tempfile::tempdir() else {
            panic!("a folder");
        };
        let root = dir.path().join("root");
        let _ = fs::create_dir(&root);
        // Shown, these read `..`, `.`, nothing and `../x`.
        for raw in [&b".\x01."[..], b"\x01.", b"\x1b", b"\x01"] {
            let _ = fs::write(root.join(OsStr::from_bytes(raw)), "x");
        }
        for shown_as in ["..", ".", "", "../root", "/etc", "a/../..", "a/", "x"] {
            let Some(found) = child(&root, shown_as) else {
                continue;
            };
            assert_eq!(
                found.parent(),
                Some(root.as_path()),
                "{shown_as:?}: {found:?}"
            );
            assert!(found.file_name().is_some(), "{shown_as:?}: {found:?}");
        }
        let at = |raw: &[u8]| Some(root.join(OsStr::from_bytes(raw)));
        assert_eq!(child(&root, ".."), at(b".\x01."));
        assert_eq!(child(&root, "."), at(b"\x01."));
        assert_eq!(child(&root, "/etc"), None);
        assert_eq!(
            child(&root, "new"),
            Some(root.join("new")),
            "a plain name not there yet"
        );
    }
}
