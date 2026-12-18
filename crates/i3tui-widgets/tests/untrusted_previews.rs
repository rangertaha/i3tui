//! Previews of files from anywhere: valid tars, zips and JSON, broken
//! the ways a file can be (cut short, sizes past any file, base-256 and
//! pax sizes, negative or odd headers, long names, a zip's directory
//! pointing out of the file, NULs and bytes that aren't UTF-8). Each is
//! read in a small budget, and must come back without a panic, in no
//! more steps or bytes than the budget gives, and with a listing that
//! agrees with it. The cases come from a seeded generator: a failure is
//! the same on every run.

use std::io::Cursor;

use i3tui_tiles::text::width;
use i3tui_widgets::preview::{Budget, Cut, Listing, Member, list_tar, list_zip, of_bytes};
use i3tui_widgets::textview::Line;

/// xorshift64*: the same cases on every run, no dependency.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A number below `below` (never 0).
    fn below(&mut self, below: usize) -> usize {
        usize::try_from(self.next() % below as u64).unwrap_or(0)
    }

    fn byte(&mut self) -> u8 {
        self.next().to_le_bytes()[0]
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}

/// A small budget, so that every limit is met somewhere.
const SMALL: Budget = Budget {
    bytes: 16 * 1024,
    entries: 6,
    steps: 12,
    name: 48,
    depth: 6,
    lines: 40,
    line: 30,
};

/// A ustar header for `name` of type `kind`, then `data` padded to its
/// block. Where the header starts is added to `headers`.
fn member(out: &mut Vec<u8>, headers: &mut Vec<usize>, name: &[u8], kind: u8, data: &[u8]) {
    headers.push(out.len());
    let mut header = [0u8; 512];
    let name = &name[..name.len().min(100)];
    header[..name.len()].copy_from_slice(name);
    let size = format!("{:011o}", data.len());
    header[124..135].copy_from_slice(size.as_bytes());
    header[156] = kind;
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    out.extend_from_slice(&header);
    out.extend_from_slice(data);
    out.resize(out.len().div_ceil(512) * 512, 0);
}

/// A tar of a few members, a pax entry, a long name and one under a
/// prefix, and where its headers are.
fn tar() -> (Vec<u8>, Vec<usize>) {
    let mut out = Vec::new();
    let mut headers = Vec::new();
    member(&mut out, &mut headers, b"a.txt", b'0', b"hello");
    member(
        &mut out,
        &mut headers,
        b"PaxHeaders.0/b",
        b'x',
        b"18 path=b-long.md\n13 size=1000\n",
    );
    member(&mut out, &mut headers, b"b", b'0', &[b'b'; 1000]);
    member(
        &mut out,
        &mut headers,
        b"././@LongLink",
        b'L',
        b"some/very/long/name.txt\0",
    );
    member(&mut out, &mut headers, b"some/very/lo", b'0', b"c");
    member(&mut out, &mut headers, b"dir/", b'5', b"");
    let at = out.len();
    member(&mut out, &mut headers, b"inside.txt", b'0', &[b'd'; 700]);
    out[at + 345..at + 349].copy_from_slice(b"deep");
    out.extend_from_slice(&[0; 1024]);
    (out, headers)
}

/// A zip of `names`, each holding `data`, its central directory after
/// them; the offsets of its directory entries and of its end record.
fn zip(names: &[&[u8]], data: &[u8]) -> (Vec<u8>, Vec<usize>, usize) {
    let mut out = Vec::new();
    let mut central = Vec::new();
    let mut entries = Vec::new();
    let size = u32::try_from(data.len()).unwrap_or(0);
    for name in names {
        let offset = u32::try_from(out.len()).unwrap_or(0);
        let name_len = u16::try_from(name.len()).unwrap_or(0);
        out.extend([0x50, 0x4b, 0x03, 0x04]);
        out.extend([0; 14]);
        out.extend(size.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend(name_len.to_le_bytes());
        out.extend([0, 0]);
        out.extend(*name);
        out.extend(data);
        entries.push(central.len());
        central.extend([0x50, 0x4b, 0x01, 0x02]);
        central.extend([0; 16]);
        central.extend(size.to_le_bytes());
        central.extend(size.to_le_bytes());
        central.extend(name_len.to_le_bytes());
        central.extend([0; 12]);
        central.extend(offset.to_le_bytes());
        central.extend(*name);
    }
    let start = out.len();
    let entries = entries.into_iter().map(|at| at + start).collect();
    let count = u16::try_from(names.len()).unwrap_or(0);
    out.extend(&central);
    let end = out.len();
    out.extend([0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(u32::try_from(central.len()).unwrap_or(0).to_le_bytes());
    out.extend(u32::try_from(start).unwrap_or(0).to_le_bytes());
    out.extend([0, 0]);
    (out, entries, end)
}

/// Bytes a field is set to: none of them a size or a name any tool
/// writes.
fn odd_bytes(seeded: &mut Seeded, len: usize) -> Vec<u8> {
    let choices: [&[u8]; 6] = [b"\xff", b"\x00", b"\x1b[2J", b"\xe9\x80", b"7", b" "];
    (0..len)
        .flat_map(|_| seeded.pick(&choices).to_vec())
        .take(len)
        .collect()
}

fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    for (offset, byte) in value.iter().enumerate() {
        if let Some(slot) = bytes.get_mut(at + offset) {
            *slot = *byte;
        }
    }
}

/// `bytes` broken one way or another; `headers` are where to aim.
fn break_tar(seeded: &mut Seeded, bytes: &mut Vec<u8>, headers: &[usize]) {
    let header = *seeded.pick(headers);
    match seeded.below(9) {
        // Cut short anywhere.
        0 => bytes.truncate(seeded.below(bytes.len() + 1)),
        // A size past any file, in octal and in base 256.
        1 => put(bytes, header + 124, b"77777777777\0"),
        2 => {
            put(bytes, header + 124, &[0x80]);
            put(bytes, header + 125, &[0xff; 11]);
        }
        // Negative in base 256, and digits that aren't octal.
        3 => put(bytes, header + 124, &[0xff; 12]),
        4 => put(bytes, header + 124, b"99999999999\0"),
        // A pax size or path past any file, or records that lie.
        5 => {
            let records = *seeded.pick(&[
                &b"30 size=99999999999999999999\n"[..],
                b"26 size=18446744073709551615\n",
                b"99999 path=x\n",
                b"5 path=\n",
                b"0 \n",
            ]);
            put(bytes, headers[1] + 512, records);
            put(
                bytes,
                headers[1] + 124,
                format!("{:011o}\0", records.len()).as_bytes(),
            );
        }
        // A long name with no end, controls and bytes not UTF-8.
        6 => {
            let name = odd_bytes(seeded, 100);
            put(bytes, header, &name);
            let prefix = odd_bytes(seeded, 155);
            put(bytes, header + 345, &prefix);
        }
        // An odd type, or a header repeated over and over.
        7 => put(bytes, header + 156, &[seeded.byte()]),
        _ => {
            let block = bytes[header..header + 512].to_vec();
            for _ in 0..seeded.below(40) {
                bytes.splice(header..header, block.iter().copied());
            }
        }
    }
    // And any bytes anywhere.
    for _ in 0..seeded.below(4) {
        let at = seeded.below(bytes.len().max(1));
        if let Some(byte) = bytes.get_mut(at) {
            *byte = seeded.byte();
        }
    }
}

fn break_zip(seeded: &mut Seeded, bytes: &mut Vec<u8>, entries: &[usize], end: usize) {
    let entry = *seeded.pick(entries);
    let wide = |seeded: &mut Seeded| -> [u8; 4] {
        let value = *seeded.pick(&[0u32, 1, 0xffff_ffff, 0x7fff_ffff, u32::MAX - 21]);
        value.wrapping_add(u32::from(seeded.byte())).to_le_bytes()
    };
    match seeded.below(8) {
        0 => bytes.truncate(seeded.below(bytes.len() + 1)),
        // The directory's place and size, out of the file.
        1 => {
            let value = wide(seeded);
            put(bytes, end + 16, &value);
        }
        2 => {
            let value = wide(seeded);
            put(bytes, end + 12, &value);
        }
        // More members than there are, or the zip64 mark.
        3 => {
            let count = *seeded.pick(&[0xffff_u16, 0x7fff, 60_000]);
            put(bytes, end + 10, &count.to_le_bytes());
        }
        // An entry whose name, extra or comment runs past the directory.
        4 => {
            let at = entry + 28 + 2 * seeded.below(3);
            put(bytes, at, &[0xff, 0xff]);
        }
        // A size that says zip64, with no extra field to say more.
        5 => put(bytes, entry + 24, &[0xff; 4]),
        // A name of controls and bytes not UTF-8.
        6 => {
            let name = odd_bytes(seeded, 4);
            put(bytes, entry + 46, &name);
        }
        // A broken signature.
        _ => put(bytes, entry + seeded.below(4), &[seeded.byte()]),
    }
    for _ in 0..seeded.below(3) {
        let at = seeded.below(bytes.len().max(1));
        if let Some(byte) = bytes.get_mut(at) {
            *byte = seeded.byte();
        }
    }
}

/// Everything a listing promises of its budget.
fn within(listing: &Listing, budget: &Budget, case: usize) {
    assert!(listing.steps <= budget.steps, "case {case}: {listing:?}");
    assert!(listing.read <= budget.bytes, "case {case}: {listing:?}");
    assert!(
        listing.members.len() <= budget.entries,
        "case {case}: {listing:?}"
    );
    if listing.cut == Some(Cut::Entries) {
        assert_eq!(listing.members.len(), budget.entries, "case {case}");
    }
    if listing.cut == Some(Cut::Steps) {
        assert_eq!(listing.steps, budget.steps, "case {case}");
    }
    for Member { name, .. } in &listing.members {
        // The name's kept end, a character at most a byte read, and the
        // mark that says it was cut.
        let kept = name.chars().count(); // not drawn: a byte budget's check
        assert!(kept <= budget.name + 1, "case {case}: {name:?}");
        assert!(!name.chars().any(char::is_control), "case {case}: {name:?}");
    }
    let document = listing.document();
    assert_eq!(
        document.lines.len(),
        listing.members.len() + 1,
        "case {case}"
    );
}

#[test]
fn a_broken_tar_is_listed_within_its_budget() {
    let mut seeded = Seeded(0x5eed_7a12);
    let (whole, headers) = tar();
    let Ok(listed) = list_tar(&mut Cursor::new(&whole), &Budget::PREVIEW) else {
        panic!("the sample is a tar");
    };
    assert_eq!(listed.cut, None, "{listed:?}");
    let names: Vec<&str> = listed.members.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "a.txt",
            "b-long.md",
            "some/very/long/name.txt",
            "dir/",
            "deep/inside.txt"
        ]
    );
    let mut cuts = std::collections::HashSet::new();
    for case in 0..4000 {
        let mut bytes = whole.clone();
        break_tar(&mut seeded, &mut bytes, &headers);
        let budget = if case % 4 == 0 {
            Budget::PREVIEW
        } else {
            SMALL
        };
        if let Ok(listing) = list_tar(&mut Cursor::new(&bytes), &budget) {
            within(&listing, &budget, case);
            cuts.insert(listing.cut);
        }
    }
    // Every way a tar's listing ends was met.
    for cut in [
        None,
        Some(Cut::Entries),
        Some(Cut::Steps),
        Some(Cut::Ends),
        Some(Cut::Broken),
        Some(Cut::TooBig),
    ] {
        assert!(cuts.contains(&cut), "{cut:?} never met: {cuts:?}");
    }
}

#[test]
fn a_broken_zip_is_listed_within_its_budget() {
    let mut seeded = Seeded(0x21b_5eed);
    let names: Vec<Vec<u8>> = (0..9)
        .map(|at| format!("dir/file{at}.txt").into_bytes())
        .collect();
    let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let (whole, entries, end) = zip(&names, b"data");
    let Ok(listed) = list_zip(&mut Cursor::new(&whole), &Budget::PREVIEW) else {
        panic!("the sample is a zip");
    };
    assert_eq!((listed.members.len(), listed.cut), (9, None));
    let mut cuts = std::collections::HashSet::new();
    for case in 0..4000 {
        let mut bytes = whole.clone();
        break_zip(&mut seeded, &mut bytes, &entries, end);
        let budget = if case % 4 == 0 {
            Budget::PREVIEW
        } else {
            SMALL
        };
        if let Ok(listing) = list_zip(&mut Cursor::new(&bytes), &budget) {
            within(&listing, &budget, case);
            cuts.insert(listing.cut);
        }
    }
    for cut in [
        None,
        Some(Cut::Entries),
        Some(Cut::Ends),
        Some(Cut::Broken),
        Some(Cut::Outside),
    ] {
        assert!(cuts.contains(&cut), "{cut:?} never met: {cuts:?}");
    }
}

#[test]
fn a_zip64_lists_its_members_by_its_zip64_records() {
    let (mut bytes, entries, end) = zip(&[b"big.iso", b"after"], b"");
    // The first member's size in its zip64 extra field.
    let first = entries[0];
    put(&mut bytes, first + 24, &[0xff; 4]);
    put(&mut bytes, first + 30, &12u16.to_le_bytes());
    let mut extra = vec![1, 0, 8, 0];
    extra.extend((5u64 << 32).to_le_bytes());
    bytes.splice(first + 46 + 7..first + 46 + 7, extra);
    let end = end + 12;
    let size = u64::try_from(end - entries[0]).unwrap_or(0);
    // The end record says "see zip64"; the zip64 record and its locator
    // go just before it.
    let at = u64::try_from(end).unwrap_or(0);
    let mut record = vec![0x50, 0x4b, 0x06, 0x06];
    record.extend(44u64.to_le_bytes());
    record.extend([0; 20]);
    record.extend(2u64.to_le_bytes());
    record.extend(size.to_le_bytes());
    record.extend(u64::try_from(entries[0]).unwrap_or(0).to_le_bytes());
    let mut locator = vec![0x50, 0x4b, 0x06, 0x07, 0, 0, 0, 0];
    locator.extend(at.to_le_bytes());
    locator.extend([1, 0, 0, 0]);
    let mut tail = bytes.split_off(end);
    put(&mut tail, 10, &[0xff; 10]);
    bytes.extend(record);
    bytes.extend(locator);
    bytes.extend(tail);
    let Ok(listing) = list_zip(&mut Cursor::new(&bytes), &Budget::PREVIEW) else {
        panic!("a zip");
    };
    assert_eq!(listing.cut, None, "{listing:?}");
    assert_eq!(listing.said, Some(2));
    assert_eq!(
        listing.members,
        [
            Member {
                size: 5 << 32,
                name: "big.iso".to_owned()
            },
            Member {
                size: 0,
                name: "after".to_owned()
            },
        ]
    );
}

#[test]
fn a_zip_whose_directory_is_out_of_the_file_says_so() {
    let (mut bytes, _, end) = zip(&[b"a"], b"x");
    put(&mut bytes, end + 16, &u32::MAX.to_le_bytes());
    let Ok(listing) = list_zip(&mut Cursor::new(&bytes), &Budget::PREVIEW) else {
        panic!("a zip");
    };
    assert_eq!(
        (listing.members.len(), listing.cut),
        (0, Some(Cut::Outside))
    );
    let heading = listing.document().lines[0].text();
    assert!(heading.contains("past the file's end"), "{heading}");
}

#[test]
fn a_tar_cut_short_lists_what_came_before() {
    let (mut bytes, headers) = tar();
    bytes.truncate(headers[2] + 600);
    let Ok(listing) = list_tar(&mut Cursor::new(&bytes), &Budget::PREVIEW) else {
        panic!("a tar");
    };
    assert_eq!(listing.members.len(), 2, "{listing:?}");
    assert_eq!(listing.cut, Some(Cut::Ends));
    let heading = listing.document().lines[0].text();
    assert_eq!(heading, "tar, 2 members: the file ends early");
}

fn lines_of(bytes: &[u8], budget: &Budget) -> Vec<Line> {
    of_bytes(bytes, "data.json", bytes.len() as u64, budget).lines
}

#[test]
fn broken_json_and_text_are_shown_within_their_budget() {
    let mut seeded = Seeded(0x150_5eed);
    let sample = br#"{"title": "Port deal", "sources": [1, 2, {"deep": [[["x"]]]}], "ok": true, "text": "caf\u00e9"}"#;
    for case in 0..3000 {
        let mut bytes = sample.to_vec();
        match seeded.below(6) {
            0 => bytes.truncate(seeded.below(bytes.len() + 1)),
            1 => {
                let at = seeded.below(bytes.len());
                bytes.insert(at, *seeded.pick(&[0u8, 0xff, 0xe9, 0x1b, b'\n']));
            }
            2 => {
                let deep = seeded.below(200);
                bytes = [vec![b'['; deep], vec![b']'; deep]].concat();
            }
            3 => bytes = vec![b'x'; seeded.below(5000)],
            4 => bytes = b"\n".repeat(seeded.below(200)),
            _ => {
                let at = seeded.below(bytes.len());
                bytes[at] = seeded.byte();
            }
        }
        let budget = if case % 3 == 0 {
            Budget::PREVIEW
        } else {
            SMALL
        };
        let lines = lines_of(&bytes, &budget);
        assert!(
            lines.len() <= budget.lines + 1,
            "case {case}: {}",
            lines.len()
        );
        for line in &lines {
            let text = line.text();
            // The note that says it was cut may be wider than a line.
            if !text.starts_with("cut: ") {
                assert!(width(&text) <= budget.line, "case {case}: {text:?}");
            }
        }
    }
}

#[test]
fn json_deeper_than_the_budget_is_shown_as_it_is() {
    let deep = |depth: usize| [vec![b'['; depth], vec![b']'; depth]].concat();
    let shallow = lines_of(&deep(3), &SMALL);
    assert_eq!(shallow.len(), 5, "laid out a level a line");
    let too_deep = lines_of(&deep(10), &SMALL);
    assert_eq!(too_deep.len(), 1, "shown as it is");
    assert_eq!(too_deep[0].text(), "[".repeat(10) + &"]".repeat(10));
}

#[test]
fn a_head_cut_inside_a_character_leaves_it_out() {
    let lines = of_bytes(
        "café"
            .as_bytes()
            .split_last()
            .map_or(&[][..], |(_, head)| head),
        "a.txt",
        5,
        &Budget::PREVIEW,
    )
    .lines;
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text(), "caf");
}
