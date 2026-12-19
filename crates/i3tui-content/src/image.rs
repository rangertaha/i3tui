//! Images read from disk and laid out in half blocks (the `images`
//! feature).
//!
//! [`read`] reads an image through the one bounded file reader, so a
//! pipe or a device is refused and never waited on, and decodes it within
//! limits, so a small file that claims a huge size can't eat the memory.
//! [`Picture`] keeps its pixels, and [`Picture::halves`] fits them to a
//! number of cells, two pixels a cell, top and bottom, its sides kept in
//! proportion.
//!
//! ```
//! use i3tui_content::image::{Picture, is_image};
//!
//! assert!(is_image("Photo.JPG") && !is_image("notes.txt"));
//! let picture = Picture::from_rgba(2, 2, vec![255; 16]);
//! let cells = picture.halves(4, 4);
//! assert_eq!((cells.width, cells.height), (4, 2), "square, so 4 by 4 halves");
//! ```

use std::path::Path;
use std::sync::Arc;

pub use image::DynamicImage;

/// The most of an image file read.
pub const LARGEST: u64 = 64 * 1024 * 1024;

/// The widest and tallest image decoded, in pixels.
pub const MOST_SIDE: u32 = 16_384;

/// The most pixels an image decoded may have, so its pixels as four
/// bytes each, what [`Picture`] keeps, take at most 256 MiB.
pub const MOST_PIXELS: u64 = 64 * 1024 * 1024;

/// The most memory a decode may take.
const MOST_ALLOC: u64 = 512 * 1024 * 1024;

/// Whether file `name` is an image this module reads, by its extension.
#[must_use]
pub fn is_image(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

/// The image at `path`, read and decoded. A file over [`LARGEST`] bytes,
/// a pipe or a device is refused, and so is an image past [`MOST_SIDE`]
/// on a side or with more than [`MOST_PIXELS`].
///
/// # Errors
///
/// Why it can't be read or decoded.
pub fn read(path: &Path) -> Result<DynamicImage, String> {
    let bytes = i3tui_text::file::read(path, LARGEST).map_err(|err| err.to_string())?;
    decode(&bytes)
}

/// `bytes` decoded as an image, within the limits [`read`] keeps.
///
/// # Errors
///
/// Why it can't be decoded.
pub fn decode(bytes: &[u8]) -> Result<DynamicImage, String> {
    let reader = || {
        image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|err| err.to_string())
    };
    // The decode's own limit lets a grey image four times the pixels of
    // a colour one through, and its pixels as four bytes each would take
    // four times that again. A small file can claim that many.
    let (width, height) = reader()?.into_dimensions().map_err(|err| err.to_string())?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MOST_PIXELS {
        return Err(format!(
            "{width} by {height} is too many pixels, the most is {MOST_PIXELS}"
        ));
    }
    let mut reader = reader()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MOST_SIDE);
    limits.max_image_height = Some(MOST_SIDE);
    limits.max_alloc = Some(MOST_ALLOC);
    reader.limits(limits);
    reader.decode().map_err(|err| err.to_string())
}

/// An image's pixels, ready to lay out at any size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    width: u32,
    height: u32,
    /// Four bytes a pixel, red, green, blue and alpha, row by row.
    // A Vec, not a slice, so a decoded image's pixels move in uncopied.
    rgba: Arc<Vec<u8>>,
}

/// A pixel a cell half shows: its colour, or none where it's see-through.
pub type Half = Option<(u8, u8, u8)>;

/// A picture fitted to cells: each cell's top and bottom halves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Halves {
    /// Columns.
    pub width: u16,
    /// Rows.
    pub height: u16,
    /// Row by row, each cell's top half and bottom half.
    pub cells: Vec<(Half, Half)>,
}

impl Picture {
    /// The image at `path`, as [`read`] reads it.
    ///
    /// # Errors
    ///
    /// Why it can't be read or decoded.
    pub fn open(path: &Path) -> Result<Self, String> {
        read(path).map(|image| Self::of(&image))
    }

    /// `image`'s pixels.
    #[must_use]
    pub fn of(image: &DynamicImage) -> Self {
        let rgba = image.to_rgba8();
        Self {
            width: rgba.width(),
            height: rgba.height(),
            rgba: Arc::new(rgba.into_raw()),
        }
    }

    /// A picture `width` by `height` of `rgba`, four bytes a pixel. Bytes
    /// short of a whole image read as see-through.
    #[must_use]
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self {
            width,
            height,
            rgba: Arc::new(rgba),
        }
    }

    /// Its size in pixels, width by height.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The pixel at `x`, `y`, none where it's mostly see-through.
    fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        let at = (u64::from(y) * u64::from(self.width) + u64::from(x)) * 4;
        let at = usize::try_from(at).ok()?;
        let p = self.rgba.get(at..at + 4)?;
        Some([p[0], p[1], p[2], p[3]])
    }

    /// The mean colour of the pixels from `x0`, `y0` up to `x1`, `y1`, none
    /// when most of them are see-through.
    fn mean(&self, (x0, y0): (u32, u32), (x1, y1): (u32, u32)) -> Half {
        let (mut r, mut g, mut b, mut seen, mut all) = (0u64, 0u64, 0u64, 0u64, 0u64);
        for y in y0..y1.max(y0 + 1) {
            for x in x0..x1.max(x0 + 1) {
                all += 1;
                if let Some([pr, pg, pb, alpha]) = self.pixel(x, y)
                    && alpha >= 128
                {
                    r += u64::from(pr);
                    g += u64::from(pg);
                    b += u64::from(pb);
                    seen += 1;
                }
            }
        }
        if seen == 0 || seen * 2 < all {
            return None;
        }
        let part = |sum: u64| u8::try_from(sum / seen).unwrap_or(u8::MAX);
        Some((part(r), part(g), part(b)))
    }

    /// It at most `most` pixels on its longer side, each pixel the mean
    /// of those it covers: a preview keeps this, so laying it out again
    /// on each draw reads few pixels. One no bigger is kept as it is.
    #[must_use]
    pub fn shrunk(&self, most: u32) -> Self {
        let longer = self.width.max(self.height);
        if longer <= most || most == 0 {
            return self.clone();
        }
        let side = |n: u32| {
            u32::try_from((u64::from(n) * u64::from(most)).div_ceil(u64::from(longer)))
                .unwrap_or(most)
                .max(1)
        };
        let (w, h) = (side(self.width), side(self.height));
        let src = |t: u32, of: u32, full: u32| {
            u32::try_from(u64::from(t) * u64::from(full) / u64::from(of)).unwrap_or(full)
        };
        let mut rgba =
            Vec::with_capacity(usize::try_from(u64::from(w) * u64::from(h) * 4).unwrap_or(0));
        for y in 0..h {
            for x in 0..w {
                let from = (src(x, w, self.width), src(y, h, self.height));
                let to = (src(x + 1, w, self.width), src(y + 1, h, self.height));
                match self.mean(from, to) {
                    Some((red, green, blue)) => rgba.extend_from_slice(&[red, green, blue, 255]),
                    None => rgba.extend_from_slice(&[0, 0, 0, 0]),
                }
            }
        }
        Self::from_rgba(w, h, rgba)
    }

    /// It fitted inside `cols` by `rows` cells, two pixels a cell, its
    /// sides in proportion. A cell is about twice as tall as it's wide,
    /// so each half is near square. Each half is the mean of the pixels
    /// it covers.
    #[must_use]
    pub fn halves(&self, cols: u16, rows: u16) -> Halves {
        if self.width == 0 || self.height == 0 || cols == 0 || rows == 0 {
            return Halves::default();
        }
        let (iw, ih) = (f64::from(self.width), f64::from(self.height));
        let (room_w, room_h) = (f64::from(cols), f64::from(rows) * 2.0);
        let scale = (room_w / iw).min(room_h / ih);
        // Inside the room after the min, so the casts lose nothing.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (tw, th) = (
            ((iw * scale).round() as u32).clamp(1, u32::from(cols)),
            ((ih * scale).round() as u32).clamp(1, u32::from(rows) * 2),
        );
        let src = |t: u32, of: u32, side: u32| {
            u32::try_from(u64::from(t) * u64::from(side) / u64::from(of)).unwrap_or(side)
        };
        let half = |hx: u32, hy: u32| {
            if hy >= th {
                return None;
            }
            let from = (src(hx, tw, self.width), src(hy, th, self.height));
            let to = (src(hx + 1, tw, self.width), src(hy + 1, th, self.height));
            self.mean(from, to)
        };
        let height = th.div_ceil(2);
        let mut cells = Vec::with_capacity(usize::try_from(tw * height).unwrap_or(0));
        for row in 0..height {
            for x in 0..tw {
                cells.push((half(x, row * 2), half(x, row * 2 + 1)));
            }
        }
        Halves {
            width: u16::try_from(tw).unwrap_or(cols),
            height: u16::try_from(height).unwrap_or(rows),
            cells,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture `w` by `h`, red on its left half and blue on its right.
    fn halves_of(w: u32, h: u32) -> Picture {
        let mut rgba = Vec::new();
        for _ in 0..h {
            for x in 0..w {
                rgba.extend_from_slice(if x < w / 2 {
                    &[255, 0, 0, 255]
                } else {
                    &[0, 0, 255, 255]
                });
            }
        }
        Picture::from_rgba(w, h, rgba)
    }

    #[test]
    fn a_picture_keeps_its_sides_in_proportion() {
        // 4 wide by 2 tall: in 8 by 8 cells it's 8 wide and 4 halves tall.
        let cells = halves_of(40, 20).halves(8, 8);
        assert_eq!((cells.width, cells.height), (8, 2));
        assert_eq!(cells.cells[0].0, Some((255, 0, 0)));
        assert_eq!(cells.cells[7].1, Some((0, 0, 255)));
        // Tall: the height is what holds it back.
        let cells = halves_of(10, 40).halves(20, 5);
        assert_eq!((cells.width, cells.height), (3, 5));
    }

    #[test]
    fn a_shrunk_picture_keeps_its_proportion_and_colours() {
        let small = halves_of(400, 200).shrunk(40);
        assert_eq!(small.size(), (40, 20));
        assert_eq!(small.pixel(0, 0), Some([255, 0, 0, 255]));
        assert_eq!(small.pixel(39, 19), Some([0, 0, 255, 255]));
        assert_eq!(halves_of(4, 2).shrunk(40).size(), (4, 2), "kept");
    }

    #[test]
    fn see_through_pixels_are_left_out_and_nothing_fits_in_nothing() {
        let clear = Picture::from_rgba(2, 2, vec![0; 16]);
        assert!(clear.halves(2, 1).cells.iter().all(|c| *c == (None, None)));
        assert_eq!(clear.halves(0, 3), Halves::default());
        assert_eq!(
            Picture::from_rgba(0, 0, Vec::new()).halves(3, 3),
            Halves::default()
        );
        // Short of bytes: see-through, not a panic.
        let short = Picture::from_rgba(4, 4, vec![255; 8]);
        assert_eq!(short.halves(4, 2).cells.len(), 8);
    }

    #[test]
    fn a_png_decodes_and_junk_says_why_not() {
        let mut png = Vec::new();
        let image = image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255]));
        let wrote = image::DynamicImage::ImageRgba8(image)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png);
        assert!(wrote.is_ok());
        let decoded = decode(&png).map(|image| Picture::of(&image).size());
        assert_eq!(decoded, Ok((3, 2)));
        assert!(decode(b"not an image").is_err());
    }

    /// A PNG's signature and header, claiming `width` by `height` in grey,
    /// and an empty data chunk after it.
    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut ihdr = b"IHDR".to_vec();
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        // Eight bits of grey, deflate, no filter, no interlace.
        ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(&ihdr);
        png.extend_from_slice(&crc(&ihdr).to_be_bytes());
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IDAT");
        png.extend_from_slice(&crc(b"IDAT").to_be_bytes());
        png
    }

    fn crc(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for byte in bytes {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    #[test]
    fn a_grey_image_whose_pixels_would_take_gigabytes_is_refused_before_it_decodes() {
        // 16384 by 16384 grey is 256 MiB to decode, under the decode's own
        // limit, and a gigabyte as a picture's four bytes a pixel. Its
        // zeros pack into a file a few hundred kilobytes long.
        let refused = decode(&png_header(MOST_SIDE, MOST_SIDE))
            .err()
            .unwrap_or_default();
        assert!(refused.contains("too many pixels"), "{refused}");
        let fine = decode(&png_header(64, 64)).err().unwrap_or_default();
        assert!(!fine.contains("too many pixels"), "{fine}");
    }

    #[test]
    #[cfg(unix)]
    fn a_pipe_where_an_image_was_is_refused_not_waited_on() {
        let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
        let pipe = dir.path().join("photo.png");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        if !made.is_ok_and(|done| done.success()) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let at = pipe.clone();
        std::thread::spawn(move || {
            let _ = tx.send(read(&at).is_err());
        });
        let refused = rx.recv_timeout(std::time::Duration::from_secs(5));
        if refused.is_err() {
            // Let the reader go before failing.
            let _ = std::fs::OpenOptions::new().write(true).open(&pipe);
        }
        assert_eq!(refused, Ok(true), "it waited on the pipe");
    }
}
