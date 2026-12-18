//! A zip's or a tar's members, read from their headers where they are
//! (the members between never read), through one [`Reader`] that keeps
//! every read in the file and in its [`Budget`]. A listing says what was
//! cut and why, and how much it read and went through to get there.

use std::io::{Read, Seek};

use super::read::{Budget, Cut, Reader, le, name};
use super::{line, size_text};
use crate::textview::{Document, Line, Role};

/// An archive's format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// A zip, listed from its central directory.
    Zip,
    /// A tar, listed from its 512-byte headers.
    Tar,
}

/// A member listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Its size, unpacked, in bytes.
    pub size: u64,
    /// Its path in the archive, as shown.
    pub name: String,
}

/// An archive's members, as far as its budget went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// Its format.
    pub format: Format,
    /// The members read, in order.
    pub members: Vec<Member>,
    /// How many members it says it holds (a zip says, a tar doesn't).
    pub said: Option<u64>,
    /// Why it stopped before its end, if it did.
    pub cut: Option<Cut>,
    /// Bytes read.
    pub read: u64,
    /// Headers gone through.
    pub steps: usize,
}

impl Listing {
    /// The listing as a preview shows it: a line that says what it is,
    /// then a member a line.
    #[must_use]
    pub fn document(&self) -> Document {
        let listed = self.members.len();
        let count = self.said.unwrap_or(listed as u64);
        let said = match (self.format, self.cut) {
            (Format::Zip, None) => format!("zip, {count} members"),
            (Format::Zip, Some(Cut::Entries)) => {
                format!("zip, {count} members, the first {listed} listed")
            }
            (Format::Zip, Some(cut)) => {
                format!("zip, {count} members, {listed} listed: {}", cut.why())
            }
            (Format::Tar, None) => format!("tar, {listed} members"),
            (Format::Tar, Some(Cut::Entries)) => format!("tar, its first {listed} members"),
            (Format::Tar, Some(cut)) => format!("tar, {listed} members: {}", cut.why()),
        };
        let mut lines = Vec::with_capacity(listed + 1);
        lines.push(line(&said, Role::Muted));
        lines.extend(self.members.iter().map(|member| Line {
            spans: vec![
                (format!("{:>10}  ", size_text(member.size)), Role::Muted), // ascii: a size
                (member.name.clone(), Role::Plain),
            ],
        }));
        Document { lines }
    }
}

/// Not the archive it was read as: no end record, no `ustar` mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotArchive;

/// The most of a zip's end read for its end record: the record and the
/// longest comment.
const ZIP_TAIL: usize = 22 + 65_535;
/// A zip's fields that say "in the zip64 record instead".
const ZIP64_16: u64 = 0xffff;
const ZIP64_32: u64 = 0xffff_ffff;

/// A zip in `file`, listed from its end record and its central
/// directory, within `budget`.
///
/// # Errors
///
/// [`NotArchive`]: there is no end record to read.
pub fn list_zip(file: &mut (impl Read + Seek), budget: &Budget) -> Result<Listing, NotArchive> {
    let mut reader = Reader::new(file, budget.bytes).ok_or(NotArchive)?;
    let len = reader.len();
    let tail_from = len.saturating_sub(ZIP_TAIL as u64);
    let tail = reader.upto(tail_from, ZIP_TAIL).map_err(|_| NotArchive)?;
    // The end of central directory record: its signature, from the end.
    let end = (0..tail.len().saturating_sub(21))
        .rev()
        .find(|at| tail[*at..].starts_with(&[0x50, 0x4b, 0x05, 0x06]))
        .ok_or(NotArchive)?;
    let field = |at: usize, wide: usize| match wide {
        2 => le::<2>(&tail, end + at),
        _ => le::<4>(&tail, end + at),
    };
    let (Some(mut count), Some(mut size), Some(mut from)) =
        (field(10, 2), field(12, 4), field(16, 4))
    else {
        return Err(NotArchive);
    };
    let mut listing = Listing {
        format: Format::Zip,
        members: Vec::new(),
        said: Some(count),
        cut: None,
        read: 0,
        steps: 0,
    };
    // Past 65 535 members or 4 GiB, the zip64 end record says, found by
    // the locator just before this one.
    if count == ZIP64_16 || size == ZIP64_32 || from == ZIP64_32 {
        let zip64 = end
            .checked_sub(20)
            .and_then(|at| tail.get(at..end))
            .filter(|locator| locator.starts_with(&[0x50, 0x4b, 0x06, 0x07]))
            .and_then(|locator| le::<8>(locator, 8));
        if let Some(at) = zip64 {
            match reader.exact(at, 56) {
                Ok(record) if record.starts_with(&[0x50, 0x4b, 0x06, 0x06]) => {
                    count = le::<8>(&record, 32).unwrap_or(count);
                    size = le::<8>(&record, 40).unwrap_or(size);
                    from = le::<8>(&record, 48).unwrap_or(from);
                    listing.said = Some(count);
                }
                Ok(_) => listing.cut = Some(Cut::Broken),
                Err(cut) => listing.cut = Some(cut),
            }
        }
    }
    if listing.cut.is_none() {
        listing.cut = zip_members(&mut reader, budget, count, from, size, &mut listing);
    }
    listing.read = reader.read();
    Ok(listing)
}

/// The `count` members of a zip's central directory, `size` bytes at
/// `from`, into `listing`: why they stopped early, if they did.
fn zip_members(
    reader: &mut Reader<'_, impl Read + Seek>,
    budget: &Budget,
    count: u64,
    from: u64,
    size: u64,
    listing: &mut Listing,
) -> Option<Cut> {
    let Some(stop) = from.checked_add(size).filter(|stop| *stop <= reader.len()) else {
        return Some(Cut::Outside);
    };
    let mut at = from;
    for _ in 0..count {
        if listing.members.len() >= budget.entries {
            return Some(Cut::Entries);
        }
        if listing.steps >= budget.steps {
            return Some(Cut::Steps);
        }
        listing.steps += 1;
        if at.checked_add(46).is_none_or(|end| end > stop) {
            return Some(Cut::Ends);
        }
        let header = match reader.exact(at, 46) {
            Ok(header) => header,
            Err(cut) => return Some(cut),
        };
        if !header.starts_with(&[0x50, 0x4b, 0x01, 0x02]) {
            return Some(Cut::Broken);
        }
        let mut unpacked = le::<4>(&header, 24).unwrap_or_default();
        let short = |at: usize| u16::from_le_bytes([header[at], header[at + 1]]);
        let (name_len, extra_len, comment_len) = (short(28), short(30), short(32));
        // Each part at most 65 535 bytes, and `at` is in the file: no sum
        // of them overflows.
        let name_at = at + 46;
        let extra_at = name_at + u64::from(name_len);
        let next = extra_at + u64::from(extra_len) + u64::from(comment_len);
        if next > stop {
            return Some(Cut::Ends);
        }
        debug_assert!(next > at, "a zip's directory goes forward");
        // Only the name's end is kept, and a few bytes more so as not to
        // start inside a character.
        let kept = usize::from(name_len).min(budget.name.saturating_add(3));
        let skipped = usize::from(name_len) - kept;
        let raw = match reader.exact(name_at + skipped as u64, kept) {
            Ok(raw) => raw,
            Err(cut) => return Some(cut),
        };
        let mut shown = name(&raw, budget.name);
        if skipped > 0 && !shown.starts_with('…') {
            shown.insert(0, '…');
        }
        // A size past 4 GiB: in the zip64 extra field, its first number.
        if unpacked == ZIP64_32 {
            let extra = match reader.exact(extra_at, usize::from(extra_len)) {
                Ok(extra) => extra,
                Err(cut) => return Some(cut),
            };
            unpacked = zip64_size(&extra).unwrap_or(unpacked);
        }
        listing.members.push(Member {
            size: unpacked,
            name: shown,
        });
        at = next;
    }
    None
}

/// The unpacked size in a zip64 extra field (id 1), from `extra`'s
/// fields (each an id, a length, then that many bytes).
fn zip64_size(extra: &[u8]) -> Option<u64> {
    let mut at = 0usize;
    // Each field is at least four bytes: this ends.
    while let (Some(id), Some(len)) = (le::<2>(extra, at), le::<2>(extra, at + 2)) {
        let data = at + 4;
        if id == 1 {
            return le::<8>(extra, data);
        }
        at = data + usize::try_from(len).ok()?;
    }
    None
}

/// The longest pax or long name entry read, in bytes: the records a
/// member's path and size are in.
const PAX_MOST: usize = 64 * 1024;

/// A tar in `file`, listed from its headers within `budget`.
///
/// # Errors
///
/// [`NotArchive`]: the first header has no `ustar` mark.
pub fn list_tar(file: &mut (impl Read + Seek), budget: &Budget) -> Result<Listing, NotArchive> {
    let mut reader = Reader::new(file, budget.bytes).ok_or(NotArchive)?;
    let first = reader.exact(0, 512).map_err(|_| NotArchive)?;
    if first.get(257..262) != Some(b"ustar") {
        return Err(NotArchive);
    }
    let mut listing = Listing {
        format: Format::Tar,
        members: Vec::new(),
        said: None,
        cut: None,
        read: 0,
        steps: 0,
    };
    listing.cut = tar_members(&mut reader, budget, &mut listing);
    listing.read = reader.read();
    Ok(listing)
}

/// A tar's members into `listing`: why they stopped early, if they did.
fn tar_members(
    reader: &mut Reader<'_, impl Read + Seek>,
    budget: &Budget,
    listing: &mut Listing,
) -> Option<Cut> {
    let mut at = 0u64;
    // The next member's name and size, as an entry before it gave them
    // (a GNU long name, a pax `path` and `size`).
    let mut named: Option<String> = None;
    let mut sized: Option<u64> = None;
    loop {
        // A tar may end with no zero blocks: its end is its end.
        if at == reader.len() {
            return None;
        }
        if listing.steps >= budget.steps {
            return Some(Cut::Steps);
        }
        listing.steps += 1;
        let header = match reader.exact(at, 512) {
            Ok(header) => header,
            Err(cut) => return Some(cut),
        };
        let short = field_text(&header[0..100]);
        if short.is_empty() {
            return None;
        }
        let Some(size) = sized.take().or_else(|| tar_size(&header[124..136])) else {
            return Some(Cut::Broken);
        };
        let data = at + 512;
        // Past what a u64 offset holds, the next header can't be found:
        // wrapped, it would read an earlier one again, for ever.
        let next = size
            .div_ceil(512)
            .checked_mul(512)
            .and_then(|blocks| data.checked_add(blocks));
        debug_assert!(next.is_none_or(|next| next > at), "a tar goes forward");
        // Entries that describe the next member, never members.
        let kind = header[156];
        if matches!(kind, b'L' | b'x') {
            let len = usize::try_from(size).map_or(PAX_MOST, |size| size.min(PAX_MOST));
            let said = match reader.exact(data, len) {
                Ok(said) => said,
                Err(cut) => return Some(cut),
            };
            if kind == b'L' {
                let end = said
                    .iter()
                    .position(|byte| *byte == 0)
                    .unwrap_or(said.len());
                named = Some(name(&said[..end], budget.name));
            } else {
                if let Some(path) = pax_record(&said, b"path") {
                    named = Some(name(path, budget.name));
                }
                if let Some(size) = pax_record(&said, b"size")
                    .and_then(|size| std::str::from_utf8(size).ok()?.parse().ok())
                {
                    sized = Some(size);
                }
            }
        } else if !matches!(kind, b'g' | b'K') {
            if listing.members.len() >= budget.entries {
                return Some(Cut::Entries);
            }
            // A ustar path past 100 bytes: its folders in the prefix field.
            let name = named.take().unwrap_or_else(|| {
                let prefix = field_text(&header[345..500]);
                let whole = if prefix.is_empty() {
                    short
                } else {
                    [prefix, b"/".to_vec(), short].concat()
                };
                name(&whole, budget.name)
            });
            listing.members.push(Member { size, name });
        }
        match next {
            Some(next) if next <= reader.len() => at = next,
            Some(_) => return Some(Cut::Ends),
            None => return Some(Cut::TooBig),
        }
    }
}

/// A header's text field: up to its first NUL, spaces trimmed.
fn field_text(raw: &[u8]) -> Vec<u8> {
    let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
    raw[..end].trim_ascii().to_vec()
}

/// The value of record `key` in a pax entry's records, each
/// `<length> <key>=<value>\n`, the length counting the whole record. A
/// length that doesn't land on a record's end is read past to the line's
/// end, as tools that wrote it wrong meant.
fn pax_record<'a>(mut records: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    while !records.is_empty() {
        let space = records.iter().position(|byte| *byte == b' ')?;
        let said = std::str::from_utf8(&records[..space])
            .ok()
            .and_then(|len| len.parse::<usize>().ok())
            .filter(|len| *len > space + 1 && records.get(len - 1) == Some(&b'\n'));
        let end = said.unwrap_or_else(|| {
            records[space + 1..]
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(records.len(), |at| space + at + 2)
        });
        // Each record takes at least its length and its space off: this
        // ends.
        debug_assert!(end > space, "a pax record goes forward");
        let record = &records[space + 1..end];
        let record = record.strip_suffix(b"\n").unwrap_or(record);
        if let Some(value) = record
            .strip_prefix(key)
            .and_then(|rest| rest.strip_prefix(b"="))
        {
            return Some(value);
        }
        records = &records[end..];
    }
    None
}

/// A tar header's size field: octal digits, or (GNU, for 8 GiB and up)
/// the first byte's high bit set and the size big-endian in the rest. A
/// negative base-256 size (its next bit set too) or digits that aren't
/// octal are none: the header is not one.
fn tar_size(field: &[u8]) -> Option<u64> {
    match field.split_first() {
        // Base 256: the high bit marks it, the next is the sign.
        Some((first, rest)) if first & 0xc0 == 0x80 => {
            Some(rest.iter().fold(u64::from(first & 0x3f), |size, byte| {
                size.saturating_mul(256).saturating_add(u64::from(*byte))
            }))
        }
        Some((first, _)) if first & 0x80 != 0 => None,
        _ => {
            let digits = field_text(field);
            if digits.is_empty() {
                return Some(0);
            }
            u64::from_str_radix(std::str::from_utf8(&digits).ok()?, 8).ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pax_records_are_read_by_their_lengths() {
        let records = b"20 path=a-long.txt\n13 size=2000\n";
        assert_eq!(pax_record(records, b"size"), Some(&b"2000"[..]));
        assert_eq!(pax_record(records, b"path"), Some(&b"a-long.txt"[..]));
        // A path with a newline in it, read whole by its length.
        assert_eq!(pax_record(b"12 path=a\nb\n", b"path"), Some(&b"a\nb"[..]));
        // A length that lies: the line read instead.
        for lying in [
            &b"0 path=x\n"[..],
            b"99 path=x\n",
            b"x path=x\n",
            b"20 path=x",
        ] {
            assert_eq!(pax_record(lying, b"path"), Some(&b"x"[..]));
        }
        for broken in [&b"3 "[..], b"path=x", b"\n\n\n"] {
            assert_eq!(pax_record(broken, b"path"), None);
        }
    }

    #[test]
    fn a_size_field_is_octal_or_base_256() {
        assert_eq!(tar_size(b"00000001750\0"), Some(1000));
        assert_eq!(tar_size(&[0; 12]), Some(0));
        let mut field = [0u8; 12];
        field[0] = 0x80;
        field[10..].copy_from_slice(&2000u16.to_be_bytes());
        assert_eq!(tar_size(&field), Some(2000));
        assert_eq!(tar_size(&[0xff; 12]), None, "negative");
        assert_eq!(tar_size(b"0000000999\0\0"), None, "not octal");
        assert_eq!(zip64_size(&[1, 0, 8, 0, 5, 0, 0, 0, 0, 0, 0, 0]), Some(5));
        assert_eq!(zip64_size(&[9, 0, 0xff, 0xff, 1, 0]), None);
    }
}
