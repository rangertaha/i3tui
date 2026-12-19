//! A file previewed, never read whole: a folder's listing, a JSON file
//! laid out, a zip's or a tar's members, text (highlighted, with the
//! `highlight` feature), or a binary file's size.
//!
//! Archives are listed from their own headers (a zip's central
//! directory, a tar's 512-byte headers): no dependency is needed, and a
//! compressed tar (`.tar.gz`) says what it is instead.
//!
//! A file previewed is anyone's, so everything read of it is in a
//! [`Budget`]: bytes read, members listed, headers gone through, a name's
//! length, JSON's depth, lines and their width. An archive's [`Listing`]
//! says where and why it was cut. Folders and links are read through
//! [`crate::paths`], so a link, a loop or a pipe is handled the same
//! everywhere.
//!
//! ```
//! use i3tui_content::preview::{listing_of_zip, of_text};
//!
//! let text = of_text("fn main() {}\n", Some("rs"));
//! assert_eq!(text.lines.len(), 1);
//! assert!(listing_of_zip(b"not a zip").is_none());
//! ```

mod archive;
mod read;

use std::fs;
use std::io::{self, Cursor, Read as _};
use std::path::Path;

pub use archive::{Format, Listing, Member, NotArchive, list_tar, list_zip};
pub use read::{Budget, Cut};

use crate::doc::{Document, Line, Role};
use crate::paths::{self, Entry, Kind};

/// The most of a file read for its preview.
pub const READ: usize = 64 * 1024;

/// The entries of folder `dir`, folders (a link to one included) first,
/// then files, each by name. Hidden ones (a leading `.`) are left out
/// unless `hidden`. At most `most` are read.
///
/// # Errors
///
/// `dir` can't be read.
pub fn folder(dir: &Path, hidden: bool, most: usize) -> io::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = paths::listing(dir, most)?
        .into_iter()
        .filter(|entry| hidden || !entry.name.starts_with('.'))
        .collect();
    entries.sort_by(|a, b| {
        b.folder()
            .cmp(&a.folder())
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(entries)
}

/// The first `most` bytes of the file at `path`, and its length in all.
/// Only a file is opened: a folder, a broken link, a pipe, a socket or a
/// device is refused, as a named pipe's open waits for a writer.
///
/// # Errors
///
/// It isn't a file, or it can't be read.
pub fn head(path: &Path, most: usize) -> io::Result<(Vec<u8>, u64)> {
    let (file, len) = open_file(path)?;
    let mut bytes = Vec::with_capacity(most.min(READ));
    file.take(u64::try_from(most).unwrap_or(u64::MAX))
        .read_to_end(&mut bytes)?;
    Ok((bytes, len))
}

/// The file at `path` opened to read, and its length: the one way a
/// preview opens a file. What it is gets looked at first, so a device is
/// never opened. Then it's opened without waiting and looked at again
/// through the handle, so a pipe put in its place in between is refused,
/// not waited on.
fn open_file(path: &Path) -> io::Result<(fs::File, u64)> {
    let entry = paths::resolve(path);
    match entry.kind {
        Kind::File => {}
        Kind::Folder => return Err(io::Error::other("a folder, not a file")),
        Kind::Broken if entry.link => return Err(io::Error::other("a broken link")),
        Kind::Broken => return Err(io::Error::new(io::ErrorKind::NotFound, "not found")),
        Kind::Other => return Err(not_a_file()),
    }
    open_checked(path)
}

/// `path` opened without waiting, and refused unless the handle is a
/// file's.
fn open_checked(path: &Path) -> io::Result<(fs::File, u64)> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // A pipe opens at once with no writer, and a terminal swapped in
        // never becomes this process's.
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(not_a_file());
    }
    Ok((file, meta.len()))
}

fn not_a_file() -> io::Error {
    io::Error::other("not a file: a pipe, a socket or a device")
}

/// `bytes` as text, or none when they're binary (they hold a 0 byte). A
/// byte-order mark is left out, and so is a character the read cut in
/// two at the end.
#[must_use]
pub fn text_of(bytes: &[u8]) -> Option<std::borrow::Cow<'_, str>> {
    if bytes.contains(&0) {
        return None;
    }
    // serde_json refuses a leading byte order mark, and drawn it's a
    // stray cell.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let whole = match std::str::from_utf8(bytes) {
        Err(error) if error.error_len().is_none() => &bytes[..error.valid_up_to()],
        _ => bytes,
    };
    Some(String::from_utf8_lossy(whole))
}

/// A line of `text` in `role`.
pub(crate) fn line(text: &str, role: Role) -> Line {
    Line {
        spans: vec![(text.to_owned(), role)],
    }
}

/// A preview of the file at `path`, by what it holds.
#[must_use]
pub fn of_file(path: &Path) -> Document {
    of_file_in(path, &Budget::PREVIEW)
}

/// A preview of the file at `path` within `budget`.
#[must_use]
pub fn of_file_in(path: &Path, budget: &Budget) -> Document {
    let entry = paths::resolve(path);
    match entry.kind {
        Kind::Folder => {
            return folder(path, false, budget.entries).map_or_else(
                |_| Document::plain("cannot be read"),
                |entries| Document {
                    lines: entries
                        .iter()
                        .map(|entry| {
                            if entry.folder() {
                                line(&format!("{}/", entry.name), Role::Heading(3))
                            } else {
                                line(&entry.name, Role::Plain)
                            }
                        })
                        .collect(),
                },
            );
        }
        Kind::Broken if entry.link => return Document::plain("a broken link: nothing to show"),
        Kind::Broken => return Document::plain("cannot be read"),
        // A pipe, a socket, a device: nothing to show, and never opened
        // (a named pipe's open waits for a writer, the browser with it).
        Kind::Other => return Document::plain("not a file: nothing to show"),
        Kind::File => {}
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if named(&name, ".tar.gz") || named(&name, ".tgz") || named(&name, ".gz") {
        return Document::plain(&format!(
            "compressed, {}: listed once unpacked",
            size_text(entry.size)
        ));
    }
    // Archives listed from their headers read where they are: never the
    // whole file, which may be gigabytes, read a frame.
    let listed = |list: fn(&mut fs::File, &Budget) -> Result<Listing, NotArchive>| {
        open_file(path)
            .ok()
            .and_then(|(mut file, _)| list(&mut file, budget).ok())
            .map(|listing| listing.document())
    };
    if named(&name, ".zip")
        && let Some(listing) = listed(list_zip)
    {
        return listing;
    }
    if named(&name, ".tar")
        && let Some(listing) = listed(list_tar)
    {
        return listing;
    }
    let Ok((bytes, len)) = head(path, READ) else {
        return Document::plain("cannot be read");
    };
    of_bytes(&bytes, &name, len, budget)
}

/// A preview of `bytes`, the head of a file called `name` of `len`
/// bytes in all: a binary file's size, JSON laid out, or text, within
/// `budget`'s lines and their width.
#[must_use]
pub fn of_bytes(bytes: &[u8], name: &str, len: u64, budget: &Budget) -> Document {
    let Some(text) = text_of(bytes) else {
        return Document::plain(&format!("binary, {}", size_text(len)));
    };
    let extension = Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str());
    if named(name, ".json")
        && let Some(laid_out) = json_layout(&text, budget)
    {
        return bounded(&laid_out, Some("json"), budget);
    }
    bounded(&text, extension, budget)
}

/// JSON `text` laid out, if it is JSON no deeper than `budget.depth`.
fn json_layout(text: &str, budget: &Budget) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(text).ok()?;
    // Laid out, each level is indented: deep JSON would come out many
    // times the size it went in.
    let mut stack = vec![(&value, 1usize)];
    while let Some((value, depth)) = stack.pop() {
        if depth > budget.depth {
            return None;
        }
        match value {
            serde_json::Value::Array(items) => {
                stack.extend(items.iter().map(|item| (item, depth + 1)));
            }
            serde_json::Value::Object(fields) => {
                stack.extend(fields.values().map(|item| (item, depth + 1)));
            }
            _ => {}
        }
    }
    serde_json::to_string_pretty(&value).ok()
}

/// `text` as [`of_text`] shows it, its first `budget.lines` lines, each
/// cut to `budget.line` cells; a last line says if any was cut.
fn bounded(text: &str, extension: Option<&str>, budget: &Budget) -> Document {
    let mut kept = String::with_capacity(text.len().min(READ));
    let mut cut = false;
    for (at, line) in text.lines().enumerate() {
        if at == budget.lines {
            cut = true;
            break;
        }
        let short = crate::text::cut(line, budget.line);
        cut |= short.len() < line.len();
        kept.push_str(short);
        kept.push('\n');
    }
    let mut document = of_text(&kept, extension);
    if cut {
        document.lines.push(line(
            &format!(
                "cut: lines past {} or wider than {} cells",
                budget.lines, budget.line
            ),
            Role::Muted,
        ));
    }
    document
}

/// Whether file `name` ends in `suffix` (`.tar.gz`), case ignored.
fn named(name: &str, suffix: &str) -> bool {
    name.len()
        .checked_sub(suffix.len())
        .and_then(|from| name.get(from..))
        .is_some_and(|end| end.eq_ignore_ascii_case(suffix))
}

/// `bytes` as people read a size: `812 B`, `3.4 KiB`, `1.2 MiB`.
#[must_use]
pub fn size_text(bytes: u64) -> String {
    i3tui_rows::num::size(bytes)
}

/// `text`, highlighted as its `extension`'s language says (with the
/// `highlight` feature), else plain.
#[must_use]
pub fn of_text(text: &str, extension: Option<&str>) -> Document {
    #[cfg(feature = "highlight")]
    if let Some(document) =
        extension.and_then(|extension| crate::highlight::highlighted(text, extension))
    {
        return document;
    }
    let _ = extension;
    Document::plain(text)
}

/// A zip's members, from its central directory: each its size and name.
#[must_use]
pub fn listing_of_zip(bytes: &[u8]) -> Option<Document> {
    list_zip(&mut Cursor::new(bytes), &Budget::PREVIEW)
        .ok()
        .map(|listing| listing.document())
}

/// A tar's members, from its 512-byte headers (as far as `bytes` go):
/// each its size and name.
#[must_use]
pub fn listing_of_tar(bytes: &[u8]) -> Option<Document> {
    list_tar(&mut Cursor::new(bytes), &Budget::PREVIEW)
        .ok()
        .map(|listing| listing.document())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zip of `members` (name, stored bytes), made by hand.
    fn zip(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in members {
            let offset = u32::try_from(out.len()).unwrap_or(0);
            let size = u32::try_from(data.len()).unwrap_or(0);
            let name_len = u16::try_from(name.len()).unwrap_or(0);
            out.extend([0x50, 0x4b, 0x03, 0x04]);
            out.extend([0; 14]);
            out.extend(size.to_le_bytes());
            out.extend(size.to_le_bytes());
            out.extend(name_len.to_le_bytes());
            out.extend([0, 0]);
            out.extend(name.as_bytes());
            out.extend(*data);
            central.extend([0x50, 0x4b, 0x01, 0x02]);
            central.extend([0; 16]);
            central.extend(size.to_le_bytes());
            central.extend(size.to_le_bytes());
            central.extend(name_len.to_le_bytes());
            central.extend([0; 12]);
            central.extend(offset.to_le_bytes());
            central.extend(name.as_bytes());
        }
        let start = u32::try_from(out.len()).unwrap_or(0);
        let count = u16::try_from(members.len()).unwrap_or(0);
        let length = u32::try_from(central.len()).unwrap_or(0);
        out.extend(&central);
        out.extend([0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0]);
        out.extend(count.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend(length.to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    /// A tar of `members` (name, bytes), its headers made by hand.
    fn tar(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, data) in members {
            let mut header = [0_u8; 512];
            header[..name.len()].copy_from_slice(name.as_bytes());
            let size = format!("{:011o}", data.len());
            header[124..135].copy_from_slice(size.as_bytes());
            header[257..262].copy_from_slice(b"ustar");
            out.extend(header);
            out.extend(*data);
            out.resize(out.len().div_ceil(512) * 512, 0);
        }
        out.extend([0; 1024]);
        out
    }

    fn folder_entries(dir: &Path) -> Vec<Entry> {
        folder(dir, false, usize::MAX).unwrap_or_default()
    }

    fn texts(document: &Document) -> Vec<String> {
        document.lines.iter().map(Line::text).collect()
    }

    #[test]
    #[cfg(unix)]
    fn a_named_pipe_is_never_opened() {
        let Ok(dir) = tempfile::tempdir() else {
            return;
        };
        let fifo = dir.path().join("pipe");
        let made = std::process::Command::new("mkfifo").arg(&fifo).status();
        if !made.is_ok_and(|made| made.success()) {
            return;
        }
        // Opened, it would wait here for a writer for ever.
        let shown = of_file(&fifo);
        assert_eq!(shown.lines.len(), 1);
    }

    #[test]
    #[cfg(unix)]
    fn a_pipe_put_in_a_files_place_after_its_look_is_refused_at_once() {
        let Ok(dir) = tempfile::tempdir() else {
            return;
        };
        let fifo = dir.path().join("pipe");
        let made = std::process::Command::new("mkfifo").arg(&fifo).status();
        if !made.is_ok_and(|made| made.success()) {
            return;
        }
        // The open after the look, as it goes when the file was swapped
        // for a pipe in between: on a thread, so a wait fails the test.
        let (send, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(open_checked(&fifo).map(|(_, len)| len).ok());
        });
        let opened = heard.recv_timeout(std::time::Duration::from_secs(5));
        assert_eq!(opened, Ok(None), "a pipe is refused, not waited on");
    }

    #[test]
    fn a_zip_and_a_tar_list_their_members() {
        let listed = listing_of_zip(&zip(&[("a.txt", b"hello"), ("dir/b.json", b"{}")]));
        assert_eq!(
            listed.as_ref().map(texts),
            Some(vec![
                "zip, 2 members".to_owned(),
                "       5 B  a.txt".to_owned(),
                "       2 B  dir/b.json".to_owned(),
            ])
        );
        let listed = listing_of_tar(&tar(&[("notes.md", &[b'x'; 600]), ("b", b"")]));
        assert_eq!(
            listed.as_ref().map(texts),
            Some(vec![
                "tar, 2 members".to_owned(),
                "     600 B  notes.md".to_owned(),
                "       0 B  b".to_owned()
            ])
        );
        assert!(listing_of_tar(b"plain text").is_none());
    }

    #[test]
    fn files_are_previewed_by_what_they_hold() {
        let Ok(folder) = tempfile::tempdir() else {
            panic!("a folder");
        };
        let write = |name: &str, bytes: &[u8]| {
            let _ = fs::write(folder.path().join(name), bytes);
        };
        write("story.json", br#"{"title":"Port deal","sources":6}"#);
        write("blob.bin", &[0, 1, 2, 3]);
        write("notes.txt", b"one\ntwo");
        // Archives past the head read for text: listed whole.
        let big = vec![b'x'; 100_000];
        write(
            "big.tar",
            &tar(&[("first", &big), ("second", b"2"), ("third", b"")]),
        );
        write("big.zip", &zip(&[("first", &big), ("second", b"2")]));
        let _ = fs::create_dir(folder.path().join("sub"));
        let preview = |name: &str| texts(&of_file(&folder.path().join(name)));
        assert_eq!(preview("story.json")[1].trim(), "\"title\": \"Port deal\",");
        assert_eq!(preview("blob.bin"), ["binary, 4 B"]);
        assert_eq!(preview("notes.txt"), ["one", "two"]);
        assert_eq!(preview("big.tar")[0], "tar, 3 members");
        assert_eq!(preview("big.zip")[0], "zip, 2 members");
        assert!(preview("big.zip")[2].ends_with("second"));
        let listed = folder_entries(folder.path());
        let keys: Vec<&str> = listed.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(
            keys,
            [
                "sub",
                "big.tar",
                "big.zip",
                "blob.bin",
                "notes.txt",
                "story.json"
            ],
            "folders first"
        );
    }

    #[test]
    fn a_json_file_with_a_bom_is_read_as_json() {
        let Ok(folder) = tempfile::tempdir() else {
            panic!("a folder");
        };
        let path = folder.path().join("story.json");
        let _ = fs::write(&path, b"\xEF\xBB\xBF{\"title\":\"Port deal\"}");
        let shown = texts(&of_file(&path));
        assert_eq!(shown[0], "{", "{shown:?}");
        assert_eq!(shown[1].trim(), "\"title\": \"Port deal\"");
        let path = folder.path().join("notes.txt");
        let _ = fs::write(&path, b"\xEF\xBB\xBFone");
        assert_eq!(texts(&of_file(&path)), ["one"]);
    }

    #[test]
    fn a_size_that_rounds_up_takes_the_next_unit() {
        assert_eq!(size_text(1_048_575), "1.0 MiB");
        assert_eq!(size_text(1_073_741_823), "1.0 GiB");
        assert_eq!(size_text(1_048_524), "1023.9 KiB");
        assert_eq!(size_text(1023), "1023 B");
    }

    #[test]
    fn sizes_read_as_people_read_them() {
        assert_eq!(size_text(812), "812 B");
        assert_eq!(size_text(3_500), "3.4 KiB");
        assert_eq!(size_text(5_000_000), "4.8 MiB");
    }
}
