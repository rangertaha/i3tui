//! Hostile input to what reads a file someone else wrote: no panic, and
//! every budget kept.

use std::io::Cursor;

use i3tui_content::doc::{Document, found_in};
use i3tui_content::preview::{Budget, list_tar, list_zip, of_bytes};
use i3tui_text::cells;
use proptest::prelude::*;

/// A small budget, so a test reaches its edges.
const SMALL: Budget = Budget {
    bytes: 4096,
    entries: 20,
    steps: 40,
    name: 16,
    depth: 4,
    lines: 30,
    line: 40,
};

/// Bytes that look like a zip's or a tar's headers more often than
/// random bytes would.
fn archive_bytes() -> impl Strategy<Value = Vec<u8>> {
    let piece = prop_oneof![
        Just(b"PK\x01\x02".to_vec()),
        Just(b"PK\x05\x06".to_vec()),
        Just(b"PK\x06\x06".to_vec()),
        Just(b"PK\x06\x07".to_vec()),
        Just(b"ustar".to_vec()),
        Just(vec![0xff; 8]),
        Just(vec![0; 64]),
        Just(b"00000001000\x00".to_vec()),
        proptest::collection::vec(any::<u8>(), 0..32),
    ];
    proptest::collection::vec(piece, 0..40).prop_map(|pieces| pieces.concat())
}

/// A tar whose first header is a real one, the rest anything.
fn tar_bytes() -> impl Strategy<Value = Vec<u8>> {
    (
        proptest::collection::vec(any::<u8>(), 0..100),
        any::<u8>(),
        archive_bytes(),
    )
        .prop_map(|(name, kind, rest)| {
            let mut header = vec![0u8; 512];
            let name = if name.is_empty() { vec![b'a'] } else { name };
            header[..name.len()].copy_from_slice(&name);
            header[124..135].copy_from_slice(b"00000001000");
            header[156] = kind;
            header[257..262].copy_from_slice(b"ustar");
            header.extend(rest);
            header
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn an_archive_of_anything_lists_within_its_budget(bytes in archive_bytes(), tar in tar_bytes()) {
        for listing in [
            list_zip(&mut Cursor::new(&bytes), &SMALL),
            list_tar(&mut Cursor::new(&bytes), &SMALL),
            list_tar(&mut Cursor::new(&tar), &SMALL),
        ]
        .into_iter()
        .flatten()
        {
            prop_assert!(listing.read <= SMALL.bytes);
            prop_assert!(listing.members.len() <= SMALL.entries);
            prop_assert!(listing.steps <= SMALL.steps);
            for member in &listing.members {
                // The end kept, and a mark that it was cut. A byte that
                // isn't UTF-8 shows as U+FFFD, three bytes.
                prop_assert!(member.name.len() <= 3 * SMALL.name + "…".len());
                prop_assert!(!member.name.contains(char::is_control));
            }
            let _ = listing.document();
        }
    }

    #[test]
    fn a_preview_of_anything_keeps_its_lines_and_their_width(
        bytes in proptest::collection::vec(any::<u8>(), 0..2000),
        text in "(\\PC|[\\x00-\\x1f]|[{}\\[\\]\",:]|字|👍🏽){0,400}",
        json in any::<bool>(),
    ) {
        let name = if json { "x.json" } else { "x.txt" };
        for bytes in [&bytes[..], text.as_bytes()] {
            let shown = of_bytes(bytes, name, bytes.len() as u64, &SMALL);
            // The budget's lines, and one that says they were cut.
            prop_assert!(shown.lines.len() <= SMALL.lines + 1);
            for line in &shown.lines {
                prop_assert!(cells::width(&line.text()) <= SMALL.line.max(60));
            }
        }
    }

    #[test]
    fn markdown_of_anything_reads_and_wraps_within_its_width(
        text in "([#>*_`\\-+\\[\\]()!|~ \\n\\t]|[0-9]\\.|字|a|\\x1b){0,300}",
        width in 1usize..12,
    ) {
        let document = Document::markdown(&text);
        for (_, row) in document.wrapped(width) {
            // A grapheme wider than the row has a row of its own.
            prop_assert!(cells::width(&row.text()) <= width.max(2), "{row:?} at {width}");
        }
    }

    #[test]
    fn what_a_search_finds_is_in_the_text(
        wanted in "(a|A|İ|i|ß|ſ|K|K|字){1,3}",
        haystack in "(a|A|İ|i|ß|ſ|s|K|K|k|字| ){0,30}",
    ) {
        let mut last = 0;
        for (from, to) in found_in(&wanted, &haystack) {
            prop_assert!(from >= last && from < to && to <= haystack.len());
            prop_assert!(haystack.get(from..to).is_some());
            last = to;
        }
    }
}

#[test]
fn a_word_of_wide_letters_at_one_cell_wraps_a_letter_a_row() {
    let document = Document::plain("字字字");
    let rows = document.wrapped(1);
    assert_eq!(rows.len(), 3, "{rows:?}");
}

#[test]
fn a_huge_word_wraps_in_time_to_its_length() {
    // Each row of a cut word once measured the rest of it again, so a
    // word of 70k letters took minutes.
    let word = "x".repeat(200_000);
    let document = Document::markdown(&format!("a {word}\n"));
    let start = std::time::Instant::now();
    let rows = document.wrapped(40);
    assert!(
        start.elapsed() < std::time::Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(rows[0].1.text(), "a");
    assert!(
        rows.iter()
            .all(|(_, row)| cells::width(&row.text()) <= 40usize)
    );
    let letters: usize = rows.iter().map(|(_, row)| row.text().len()).sum();
    assert_eq!(letters, 200_001);
    let rows = Document::plain("ab 字字字 cd").wrapped(3);
    let rows: Vec<String> = rows.iter().map(|(_, row)| row.text()).collect();
    assert_eq!(rows, ["ab", "字", "字", "字", "cd"]);
}
