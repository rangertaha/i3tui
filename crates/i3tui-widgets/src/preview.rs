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

use std::path::{Path, PathBuf};

use i3tui_tiles::paths;

pub use i3tui_content::preview::{
    Budget, Cut, Format, Listing, Member, NotArchive, READ, list_tar, list_zip, listing_of_tar,
    listing_of_zip, of_bytes, of_file, of_file_in, of_text, size_text,
};

use crate::miller::Previewer;
use crate::textview::Document;
use crate::tree::{Node, TreeSource};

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
    /// shows as. None for a key nothing under the root shows as.
    #[must_use]
    pub fn at(&self, path: &[String]) -> Option<PathBuf> {
        path.iter()
            .try_fold(self.root.clone(), |at, part| paths::child(&at, part))
    }
}

/// The nodes of folder `dir`, folders (a link to one included) first.
fn nodes(dir: &Path) -> std::io::Result<Vec<Node>> {
    Ok(i3tui_content::preview::folder(dir, false, usize::MAX)?
        .into_iter()
        .map(|entry| Node::new(&entry.name, &entry.name, entry.folder()))
        .collect())
}

impl TreeSource for Files {
    fn children(&self, path: &[String]) -> Vec<Node> {
        self.at(path)
            .and_then(|dir| nodes(&dir).ok())
            .unwrap_or_default()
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
        self.files
            .at(path)
            .map_or_else(|| Document::plain("not found"), |at| of_file(&at))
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
        let Some(at) = self.files.at(path) else {
            return false;
        };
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
