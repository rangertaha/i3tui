//! What i3tui's file and text views read, shared by the components and
//! the tiling engine's widgets so a fix lands once. Nothing here draws or
//! touches a terminal.
//!
//! - [`text`]: text measured and cut grapheme by grapheme, as the buffer
//!   draws it, and made safe to draw.
//! - [`paths`]: files and folders on disk, links resolved and never
//!   followed out of a walk.
//! - [`doc`]: lines of styled spans, from plain text or Markdown, wrapped
//!   and searched.
//! - [`preview`]: a file's head read within a budget: text, JSON laid
//!   out, a zip's or a tar's members, or a binary file's size.
//! - `image`: images read and fitted to half blocks (the `images`
//!   feature).
//! - [`tree`]: nodes read as they open, and the lines the open ones show.
//! - [`inspect`]: a JSON value as lines, by path.
//! - [`log`]: a log line's level and time.
//! - [`diff`]: what changed between two texts, line by line and word by
//!   word, and unified diffs read back.
//!
//! ```
//! use i3tui_content::diff::Compared;
//!
//! let diff = Compared::strings("a\nb\nc\n", "a\nB\nc\n", 3, false);
//! assert_eq!(diff.files[0].hunks.len(), 1);
//! assert_eq!(diff.totals(), (1, 1));
//! ```
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod diff;
pub mod doc;
#[cfg(feature = "highlight")]
pub mod highlight;
#[cfg(feature = "images")]
pub mod image;
pub mod inspect;
pub mod log;
pub mod paths;
pub mod preview;
pub mod text;
pub mod tree;
