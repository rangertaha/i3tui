//! What a preview may read of a file, and the one reader every format
//! reads through. A file previewed is anyone's: its headers can say any
//! size, point anywhere, or go round. Each read is checked here against
//! the file's end and the bytes left to read, so a format never works
//! out an offset by hand.

use std::io::{Read, Seek, SeekFrom};

/// What a preview may read and list of one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    /// The most bytes read, headers and names together.
    pub bytes: u64,
    /// The most members listed.
    pub entries: usize,
    /// The most headers gone through, members and the entries that only
    /// describe them.
    pub steps: usize,
    /// The most of a name read, in bytes: a longer one keeps its end.
    pub name: usize,
    /// The deepest JSON laid out; deeper is shown as it is.
    pub depth: usize,
    /// The most lines of text shown.
    pub lines: usize,
    /// The widest line of text shown, in cells.
    pub line: usize,
}

impl Budget {
    /// A browser's preview: never more than a frame's worth of work.
    pub const PREVIEW: Self = Self {
        bytes: 32 << 20,
        entries: 10_000,
        steps: 40_000,
        name: 4096,
        depth: 64,
        lines: 10_000,
        line: 1024,
    };
}

impl Default for Budget {
    fn default() -> Self {
        Self::PREVIEW
    }
}

/// Why a listing stopped before the archive's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cut {
    /// As many members as [`Budget::entries`] were listed.
    Entries,
    /// [`Budget::bytes`] were read.
    Bytes,
    /// [`Budget::steps`] headers were gone through.
    Steps,
    /// The file ends inside a header or a member.
    Ends,
    /// A header isn't one: a wrong signature, a size no format writes.
    Broken,
    /// A member too big to skip: past it is past what an offset holds.
    TooBig,
    /// The archive points past the file's end.
    Outside,
}

impl Cut {
    /// Why, as the listing says it.
    #[must_use]
    pub fn why(self) -> &'static str {
        match self {
            Self::Entries => "the rest not listed",
            Self::Bytes => "read as far as a preview reads",
            Self::Steps => "too many headers to go through",
            Self::Ends => "the file ends early",
            Self::Broken => "then a header that is not one",
            Self::TooBig => "then a member too big to skip",
            Self::Outside => "it points past the file's end",
        }
    }
}

/// A seekable file read at offsets, never past its end and never more
/// than its budget of bytes in all.
pub(super) struct Reader<'a, R> {
    file: &'a mut R,
    /// The file's length.
    len: u64,
    /// Bytes read so far.
    read: u64,
    /// The most bytes read.
    most: u64,
}

impl<'a, R: Read + Seek> Reader<'a, R> {
    /// A reader of `file`, which may read `most` bytes.
    pub(super) fn new(file: &'a mut R, most: u64) -> Option<Self> {
        let len = file.seek(SeekFrom::End(0)).ok()?;
        Some(Self {
            file,
            len,
            read: 0,
            most,
        })
    }

    /// The file's length.
    pub(super) fn len(&self) -> u64 {
        self.len
    }

    /// Bytes read so far.
    pub(super) fn read(&self) -> u64 {
        self.read
    }

    /// The `len` bytes at `at`, every one of them.
    pub(super) fn exact(&mut self, at: u64, len: usize) -> Result<Vec<u8>, Cut> {
        let wanted = u64::try_from(len).map_err(|_| Cut::Bytes)?;
        let end = at.checked_add(wanted).ok_or(Cut::Outside)?;
        if end > self.len {
            return Err(Cut::Ends);
        }
        self.take(at, len)
    }

    /// The bytes at `at`, at most `len`: fewer where the file ends.
    pub(super) fn upto(&mut self, at: u64, len: usize) -> Result<Vec<u8>, Cut> {
        let left = self.len.checked_sub(at).ok_or(Cut::Outside)?;
        let len = usize::try_from(left).map_or(len, |left| left.min(len));
        self.take(at, len)
    }

    /// `len` bytes at `at`, known to be in the file.
    fn take(&mut self, at: u64, len: usize) -> Result<Vec<u8>, Cut> {
        let wanted = u64::try_from(len).map_err(|_| Cut::Bytes)?;
        let read = self
            .read
            .checked_add(wanted)
            .filter(|read| *read <= self.most)
            .ok_or(Cut::Bytes)?;
        let mut bytes = vec![0; len];
        self.file.seek(SeekFrom::Start(at)).map_err(|_| Cut::Ends)?;
        self.file.read_exact(&mut bytes).map_err(|_| Cut::Ends)?;
        self.read = read;
        Ok(bytes)
    }
}

/// A little-endian number of `N` bytes at `at` in `bytes`, if they are
/// there.
pub(super) fn le<const N: usize>(bytes: &[u8], at: usize) -> Option<u64> {
    let part = bytes.get(at..at.checked_add(N)?)?;
    Some(
        part.iter()
            .rev()
            .fold(0, |sum, byte| (sum << 8) | u64::from(*byte)),
    )
}

/// A name of `raw` bytes as shown: lossy where it isn't UTF-8, control
/// characters taken out, and at most `most` bytes of it kept, its end
/// (a path's file name is what tells it apart).
pub(super) fn name(raw: &[u8], most: usize) -> String {
    let (mark, kept) = if raw.len() > most {
        let mut from = raw.len() - most;
        // Not from the middle of a character: past its continuation
        // bytes, at most three.
        for _ in 0..3 {
            if raw.get(from).is_some_and(|byte| byte & 0xc0 == 0x80) {
                from += 1;
            }
        }
        ("…", raw.get(from..).unwrap_or_default())
    } else {
        ("", raw)
    };
    let text = String::from_utf8_lossy(kept);
    format!("{mark}{}", i3tui_tiles::text::printable(&text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn a_read_past_the_end_or_the_budget_is_refused() {
        let mut file = Cursor::new(vec![1u8; 100]);
        let Some(mut reader) = Reader::new(&mut file, 60) else {
            panic!("a reader");
        };
        assert_eq!(reader.len(), 100);
        assert_eq!(reader.exact(90, 20), Err(Cut::Ends));
        assert_eq!(reader.exact(u64::MAX, 2), Err(Cut::Outside));
        assert_eq!(reader.upto(200, 2), Err(Cut::Outside));
        assert_eq!(reader.upto(90, 20).map(|bytes| bytes.len()), Ok(10));
        assert_eq!(reader.exact(0, 50), Ok(vec![1; 50]));
        assert_eq!(reader.exact(0, 1), Err(Cut::Bytes), "60 read");
        assert_eq!(reader.read(), 60);
    }

    #[test]
    fn a_long_name_keeps_its_end_whole_characters_and_no_controls() {
        assert_eq!(name(b"a/b\x1b[31mc", 64), "a/bc");
        assert_eq!(name("dir/été".as_bytes(), 4), "…té");
        assert_eq!(name(b"caf\xe9", 64), "caf\u{fffd}");
        assert_eq!(le::<4>(&[1, 0], usize::MAX), None);
    }
}
