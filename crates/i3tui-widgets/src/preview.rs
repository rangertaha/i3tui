//! Previews of files, for a browser's third column: a folder's listing,
//! a JSON file laid out, a zip's or a tar's members, text (highlighted,
//! with the `highlight` feature), or a binary file's size.
//!
//! [`Files`] is a [`TreeSource`] over a folder (folders first, hidden
//! files left out); [`FilePreviewer`] previews its leaves with
//! [`of_file`]. Archives are listed from their own headers (a zip's
//! central directory, a tar's 512-byte headers): no dependency is
//! needed, and a compressed tar (`.tar.gz`) says what it is instead.
//!
//! A file previewed is anyone's, so everything read of it is in a
//! [`Budget`]: bytes read, members listed, headers gone through, a name's
//! length, JSON's depth, lines and their width. An archive's [`Listing`]
//! says where and why it was cut. Folders and links are read through
//! [`i3tui_tiles::paths`], as the explorer reads them.
//!
//! ```
//! use i3tui_widgets::preview::{listing_of_zip, of_text};
//!
//! let text = of_text("fn main() {}\n", Some("rs"));
//! assert_eq!(text.lines.len(), 1);
//! assert!(listing_of_zip(b"not a zip").is_none());
//! ```

mod archive;
mod read;

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use i3tui_tiles::paths::{self, Kind};

pub use archive::{Format, Listing, Member, NotArchive, list_tar, list_zip};
pub use read::{Budget, Cut};

use crate::miller::Previewer;
use crate::textview::{Document, Line, Role};
use crate::tree::{Node, TreeSource};

/// The most of a file read for its preview.
pub const READ: usize = 64 * 1024;

/// The files under a folder: folders first, then files, by name; hidden
/// ones (a leading `.`) left out.
#[derive(Debug, Clone)]
pub struct Files {
    root: PathBuf,
}

impl Files {
    /// The files under `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Where `path` (keys from the root) is on disk. A key is its file's
    /// name as shown: one not UTF-8 (`caf\xe9`) is found by the name it
    /// shows as.
    #[must_use]
    pub fn at(&self, path: &[String]) -> PathBuf {
        path.iter()
            .fold(self.root.clone(), |at, part| paths::child(&at, part))
    }
}

/// The nodes of folder `dir`, folders (a link to one included) first.
fn nodes(dir: &Path) -> std::io::Result<Vec<Node>> {
    let mut nodes: Vec<Node> = paths::listing(dir, usize::MAX)?
        .into_iter()
        .filter(|entry| !entry.name.starts_with('.'))
        .map(|entry| Node::new(&entry.name, &entry.name, entry.folder()))
        .collect();
    nodes.sort_by(|a, b| b.branch.cmp(&a.branch).then_with(|| a.key.cmp(&b.key)));
    Ok(nodes)
}

impl TreeSource for Files {
    fn children(&self, path: &[String]) -> Vec<Node> {
        nodes(&self.at(path)).unwrap_or_default()
    }
}

/// Previews [`Files`]' leaves by what they hold; with the `images`
/// feature and `FilePreviewer::with_pictures`, images drawn (the last
/// one read kept).
pub struct FilePreviewer {
    files: Files,
    #[cfg(feature = "images")]
    pictures: Option<crate::image::Pictures>,
    #[cfg(feature = "images")]
    shown: std::cell::RefCell<Option<(PathBuf, Result<crate::image::Picture, String>)>>,
}

impl FilePreviewer {
    /// Previews of the files under `root`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            files: Files::new(root),
            #[cfg(feature = "images")]
            pictures: None,
            #[cfg(feature = "images")]
            shown: std::cell::RefCell::new(None),
        }
    }

    /// Images drawn as `pictures` draws them.
    #[cfg(feature = "images")]
    #[must_use]
    pub fn with_pictures(mut self, pictures: crate::image::Pictures) -> Self {
        self.pictures = Some(pictures);
        self
    }
}

impl Previewer for FilePreviewer {
    fn preview(&self, path: &[String], _node: &Node) -> Document {
        of_file(&self.files.at(path))
    }

    /// An image, drawn; anything else, its text.
    #[cfg(feature = "images")]
    fn draw(
        &self,
        path: &[String],
        node: &Node,
        area: ratatui::layout::Rect,
        buf: &mut ratatui::buffer::Buffer,
    ) -> bool {
        let Some(pictures) = &self.pictures else {
            return false;
        };
        if !crate::image::is_image(&node.key) {
            return false;
        }
        let at = self.files.at(path);
        let mut shown = self.shown.borrow_mut();
        if shown.as_ref().is_none_or(|(was, _)| *was != at) {
            *shown = Some((at.clone(), pictures.open(&at)));
        }
        match shown.as_mut().map(|(_, picture)| picture) {
            Some(Ok(picture)) => {
                crate::image::PictureView::new(picture).render(area, buf);
                true
            }
            _ => false,
        }
    }
}

/// A line of `text` in `role`.
fn line(text: &str, role: Role) -> Line {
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
            return nodes(path).map_or_else(
                |_| Document::plain("cannot be read"),
                |names| Document {
                    lines: names
                        .iter()
                        .map(|node| {
                            if node.branch {
                                line(&format!("{}/", node.key), Role::Heading(3))
                            } else {
                                line(&node.key, Role::Plain)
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
        fs::File::open(path)
            .ok()
            .and_then(|mut file| list(&mut file, budget).ok())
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
    let Ok(bytes) = read_head(path) else {
        return Document::plain("cannot be read");
    };
    of_bytes(&bytes, &name, entry.size, budget)
}

/// A preview of `bytes`, the head of a file called `name` of `len`
/// bytes in all: a binary file's size, JSON laid out, or text, within
/// `budget`'s lines and their width.
#[must_use]
pub fn of_bytes(bytes: &[u8], name: &str, len: u64, budget: &Budget) -> Document {
    if bytes.contains(&0) {
        return Document::plain(&format!("binary, {}", size_text(len)));
    }
    // serde_json refuses a leading byte order mark, and drawn it's a
    // stray cell.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    // A head read cut inside a character: the character left out, not
    // shown as one that isn't.
    let whole = match std::str::from_utf8(bytes) {
        Err(error) if error.error_len().is_none() => &bytes[..error.valid_up_to()],
        _ => bytes,
    };
    let text = String::from_utf8_lossy(whole);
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
        let short = i3tui_tiles::text::cut(line, budget.line);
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

/// The first [`READ`] bytes of the file at `path`.
fn read_head(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut bytes = Vec::with_capacity(READ);
    fs::File::open(path)?
        .take(READ as u64)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// `bytes` as people read a size: `812 B`, `3.4 KiB`, `1.2 MiB`.
#[must_use]
pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    #[allow(clippy::cast_precision_loss)]
    let mut size = bytes as f64 / 1024.0;
    // The unit is picked after rounding to a tenth: 1023.95 KiB reads
    // 1.0 MiB, not 1024.0 KiB.
    for unit in ["KiB", "MiB"] {
        if size < 1023.95 {
            return format!("{size:.1} {unit}");
        }
        size /= 1024.0;
    }
    format!("{size:.1} GiB")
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
        let listed = Files::new(folder.path()).children(&[]);
        let keys: Vec<&str> = listed.iter().map(|node| node.key.as_str()).collect();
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
