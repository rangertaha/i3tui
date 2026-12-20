//! Image: a picture drawn in half blocks, its sides in proportion. See
//! docs/components/image.md.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use i3tui_content::image::{Halves, Picture};
use i3tui_kernel::{Canvas, Component, Cx, Draw, DrawCx, Element, Task, element, leaf};
use i3tui_theme::Role;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};

use crate::base::{Common, Skin, common_options, put};

/// A picture, from a file or from pixels you have.
#[derive(Clone)]
pub struct Image {
    props: Props,
    common: Common,
}

/// Where the picture comes from.
#[derive(Clone)]
enum Origin {
    /// A file, read off the UI thread.
    Path(PathBuf),
    /// Pixels already read.
    Picture(Arc<Picture>),
}

#[derive(Clone)]
struct Props {
    from: Origin,
    alt: Option<String>,
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        let same = match (&self.from, &other.from) {
            (Origin::Path(a), Origin::Path(b)) => a == b,
            (Origin::Picture(a), Origin::Picture(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        same && self.alt == other.alt
    }
}

impl Image {
    /// The image at `path`: PNG, JPEG, GIF or WebP. It's read through the
    /// bounded file reader, so a pipe or a device is refused.
    #[must_use]
    pub fn open(path: impl Into<PathBuf>) -> Self {
        Self::of(Origin::Path(path.into()))
    }

    /// `picture`, already read.
    #[must_use]
    pub fn picture(picture: Picture) -> Self {
        Self::of(Origin::Picture(Arc::new(picture)))
    }

    fn of(from: Origin) -> Self {
        Self {
            props: Props { from, alt: None },
            common: Common::default(),
        }
    }

    /// What it shows, in words: drawn in its place without colour, and
    /// while it's read.
    #[must_use]
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.props.alt = Some(alt.into());
        self
    }

    common_options!();
}

impl From<Image> for Element {
    fn from(image: Image) -> Self {
        image.common.apply(element(imp::Image, image.props))
    }
}

/// The longer side of the picture kept to draw from, in pixels: more than
/// a terminal's cells show, two pixels a cell. Fitting it to the area
/// reads every pixel kept, and a big photo's millions read again on each
/// resize held up the screen.
const KEPT: u32 = 1024;

/// A picture as read, its own size, and a copy no bigger than [`KEPT`]
/// to draw from.
#[derive(Debug)]
struct Kept {
    size: (u32, u32),
    small: Picture,
}

impl Kept {
    fn of(picture: &Picture) -> Self {
        Self {
            size: picture.size(),
            small: picture.shrunk(KEPT),
        }
    }
}

/// The cells of a picture fitted to its area, and how they're drawn.
#[derive(Clone, Debug)]
struct Cells(Rc<Halves>);

impl PartialEq for Cells {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Draw for Cells {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        let halves = &self.0;
        let area = area.intersection(buf.area);
        if area.is_empty() || halves.width == 0 {
            return;
        }
        // Centred in its area.
        let x = area.x + area.width.saturating_sub(halves.width) / 2;
        let y = area.y + area.height.saturating_sub(halves.height) / 2;
        draw_halves(
            buf,
            Rect::new(x, y, area.right() - x, area.bottom() - y),
            halves,
        );
    }
}

/// `halves` from the top left of `area`, as far as it goes: a cell with
/// both halves seen is `▀` on a ground, one with only its top `▀`, one
/// with only its bottom `▄`, and one with neither is left as it was.
pub(crate) fn draw_halves(buf: &mut Buffer, area: Rect, halves: &Halves) {
    let rgb = |(r, g, b): (u8, u8, u8)| Color::Rgb(r, g, b);
    let width = halves.width.max(1);
    for (at, (top, bottom)) in halves.cells.iter().enumerate() {
        let at = u16::try_from(at).unwrap_or(u16::MAX);
        let (x, y) = (area.x + at % width, area.y + at / width);
        if x >= area.right() || y >= area.bottom() {
            continue;
        }
        let (glyph, style) = match (top, bottom) {
            (Some(top), Some(bottom)) => ("▀", Style::new().fg(rgb(*top)).bg(rgb(*bottom))),
            (Some(top), None) => ("▀", Style::new().fg(rgb(*top))),
            (None, Some(bottom)) => ("▄", Style::new().fg(rgb(*bottom))),
            (None, None) => continue,
        };
        if let Some(cell) = buf.cell_mut((x, y)) {
            cell.set_symbol(glyph).set_style(style);
        }
    }
}

/// A line of words in place of the picture: its alt text, why it can't
/// be shown, or that it's still being read.
#[derive(Clone, Debug, PartialEq)]
struct Words {
    text: String,
    style: Style,
}

impl Draw for Words {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        let y = area.y + area.height.saturating_sub(1) / 2;
        put(buf, area, area.x, y, &self.text, area.width, self.style);
    }
}

/// The alt text, or the file's name, with the size when it's known.
fn words(props: &Props, path: Option<&Path>, size: Option<(u32, u32)>) -> String {
    let name = props
        .alt
        .clone()
        .unwrap_or_else(|| path.map_or_else(|| "image".to_owned(), i3tui_content::paths::name_of));
    match size {
        Some((w, h)) => format!("[{name}, {w}×{h}]"),
        None => format!("[{name}]"),
    }
}

mod imp {
    use super::{
        Arc, Cells, Component, Cx, Element, Kept, Origin, Picture, Props, Rc, Role, Skin, Task,
        Words, leaf, words,
    };

    pub(super) struct Image;

    impl Component for Image {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let path = match &p.from {
                Origin::Path(path) => Some(path.clone()),
                Origin::Picture(_) => None,
            };
            let read = cx.use_task(path.clone(), |path| {
                let path = path.clone();
                async move {
                    path.map(|path| {
                        Picture::open(&path).map(|picture| Arc::new(Kept::of(&picture)))
                    })
                }
            });
            let given = match &p.from {
                Origin::Picture(picture) => Some(Arc::clone(picture)),
                Origin::Path(_) => None,
            };
            let given_key = given.as_ref().map(|picture| Arc::as_ptr(picture) as usize);
            let given = cx.use_memo(given_key, move || {
                given.map(|picture| Arc::new(Kept::of(&picture)))
            });
            // None while it's still being read.
            let picture: Option<Result<Arc<Kept>, String>> = match (given, read) {
                (Some(kept), _) => Some(Ok(kept)),
                (None, Task::Done(Some(read))) => Some(read),
                (None, _) => None,
            };
            // A hook, so before any way out.
            let (w, h) = (area.width, area.height);
            let shown = picture.clone().and_then(Result::ok);
            let key = shown.as_ref().map(|picture| Arc::as_ptr(picture) as usize);
            let halves = cx.use_memo((key, w, h), move || {
                Rc::new(
                    shown
                        .map(|kept| kept.small.halves(w, h))
                        .unwrap_or_default(),
                )
            });
            let picture = match picture {
                None => {
                    let text = format!("{} reading…", words(p, path.as_deref(), None));
                    return leaf(Words {
                        text,
                        style: skin.muted(),
                    });
                }
                Some(Err(why)) => {
                    let text = format!("{} can't be shown: {why}", words(p, path.as_deref(), None));
                    return leaf(Words {
                        text,
                        style: skin.ink(skin.role(Role::Danger)),
                    });
                }
                Some(Ok(picture)) => picture,
            };
            if skin.look.plain {
                return leaf(Words {
                    text: words(p, path.as_deref(), Some(picture.size)),
                    style: skin.text(),
                });
            }
            leaf(Cells(halves))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_name_the_file_or_say_the_alt_text() {
        let props = Props {
            from: Origin::Path(PathBuf::from("/tmp/cat.png")),
            alt: None,
        };
        assert_eq!(
            words(&props, Some(Path::new("/tmp/cat.png")), Some((4, 2))),
            "[cat.png, 4×2]"
        );
        let props = Props {
            alt: Some("a cat".to_owned()),
            ..props
        };
        assert_eq!(words(&props, None, None), "[a cat]");
    }

    #[test]
    fn a_big_picture_is_drawn_from_a_small_copy_its_size_kept() {
        let big = Picture::from_rgba(4000, 2000, vec![255; 4000 * 2000 * 4]);
        let kept = Kept::of(&big);
        assert_eq!(kept.size, (4000, 2000));
        assert_eq!(kept.small.size(), (KEPT, KEPT / 2));
    }
}
