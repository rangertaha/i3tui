//! A zip's listing, from its central directory.

use i3tui_widgets::preview::listing_of_zip;
use i3tui_widgets::textview::Line;

/// A zip's central directory and end record for `names`, each an empty
/// member; nothing before them, as the listing never reads the members.
fn zip(names: &[String]) -> Vec<u8> {
    let mut central = Vec::new();
    for name in names {
        let name_len = u16::try_from(name.len()).unwrap_or(0);
        central.extend([0x50, 0x4b, 0x01, 0x02]);
        central.extend([0; 24]);
        central.extend(name_len.to_le_bytes());
        central.extend([0; 16]);
        central.extend(name.as_bytes());
    }
    let count = u16::try_from(names.len()).unwrap_or(0);
    let length = u32::try_from(central.len()).unwrap_or(0);
    let mut out = central;
    out.extend([0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(length.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend([0, 0]);
    out
}

fn texts(bytes: &[u8]) -> Vec<String> {
    let Some(document) = listing_of_zip(bytes) else {
        panic!("no listing");
    };
    document.lines.iter().map(Line::text).collect()
}

#[test]
fn a_zip_with_a_central_directory_over_16_mib_is_listed() {
    let names: Vec<String> = (0..300)
        .map(|at| format!("{}{at:03}", "d/".repeat(30_000)))
        .collect();
    let bytes = zip(&names);
    assert!(bytes.len() > 16 << 20);
    let lines = texts(&bytes);
    assert_eq!(lines.len(), 301);
    assert!(lines[0].contains("300 members"), "{}", lines[0]);
    assert!(lines[300].ends_with("299"));
}

#[test]
fn a_zip_of_many_members_lists_the_first_ten_thousand() {
    let names: Vec<String> = (0..10_005).map(|at| format!("f{at}")).collect();
    let lines = texts(&zip(&names));
    assert_eq!(lines.len(), 10_001);
    assert!(lines[0].contains("10005 members"), "{}", lines[0]);
    assert!(lines[0].contains("first 10000"), "{}", lines[0]);
    assert!(lines[10_000].ends_with("f9999"));
}
