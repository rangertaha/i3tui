//! A tar's listing: long paths whole, and no entries that only describe
//! the next member.
use i3tui_widgets::preview::listing_of_tar;

/// A ustar header for `name` (under `prefix`), of type `kind` and
/// `size` bytes, then the data padded to its block.
fn member(out: &mut Vec<u8>, prefix: &str, name: &str, kind: u8, data: &[u8]) {
    let mut header = [0u8; 512];
    header[..name.len()].copy_from_slice(name.as_bytes());
    let size = format!("{:011o}", data.len());
    header[124..135].copy_from_slice(size.as_bytes());
    header[156] = kind;
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    header[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(data);
    out.resize(out.len().div_ceil(512) * 512, 0);
}

fn listed(bytes: &[u8]) -> Vec<String> {
    let Some(document) = listing_of_tar(bytes) else {
        panic!("a tar");
    };
    document
        .lines
        .iter()
        .map(|line| line.spans.iter().map(|(text, _)| text.as_str()).collect())
        .collect()
}

#[test]
fn a_member_under_a_prefix_is_listed_by_its_whole_path() {
    let mut tar = Vec::new();
    member(&mut tar, "some/deep/folder", "file.txt", b'0', b"hi");
    tar.extend_from_slice(&[0; 1024]);
    let lines = listed(&tar);
    assert!(
        lines
            .iter()
            .any(|line| line.ends_with("some/deep/folder/file.txt")),
        "{lines:?}"
    );
}

#[test]
fn pax_and_long_name_entries_are_not_members() {
    let mut tar = Vec::new();
    member(
        &mut tar,
        "",
        "PaxHeaders.0/a.txt",
        b'x',
        b"20 path=a-long.txt\n",
    );
    member(&mut tar, "", "a.txt", b'0', b"a");
    member(
        &mut tar,
        "",
        "././@LongLink",
        b'L',
        b"a/very/long/name.txt\0",
    );
    member(&mut tar, "", "a/very/long/na", b'0', b"b");
    tar.extend_from_slice(&[0; 1024]);
    let lines = listed(&tar);
    assert_eq!(lines.len(), 3, "a heading and two members: {lines:?}");
    assert!(lines[0].contains("2 members"), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.ends_with("a/very/long/name.txt")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.ends_with("a-long.txt")),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains("PaxHeaders")),
        "{lines:?}"
    );
}

#[test]
fn a_size_in_base_256_or_from_pax_is_read_and_the_next_member_found() {
    let data = vec![7u8; 2000];
    let mut tar = Vec::new();
    // GNU's form for a size past what eleven octal digits hold: the
    // first byte's high bit set, the size big-endian in the rest.
    member(&mut tar, "", "big.iso", b'0', &data);
    let header = tar.len() - 2048 - 512;
    tar[header + 124..header + 136].fill(0);
    tar[header + 124] = 0x80;
    tar[header + 134..header + 136].copy_from_slice(&2000u16.to_be_bytes());
    // pax gives the size; the header's own field says nothing.
    member(
        &mut tar,
        "",
        "PaxHeaders.0/huge.iso",
        b'x',
        b"13 size=2000\n",
    );
    member(&mut tar, "", "huge.iso", b'0', &data);
    let header = tar.len() - 2048 - 512;
    tar[header + 124..header + 136].fill(0);
    member(&mut tar, "", "after.txt", b'0', b"hi");
    tar.extend_from_slice(&[0; 1024]);
    let lines = listed(&tar);
    assert!(lines[0].contains("3 members"), "{lines:?}");
    assert!(
        lines
            .iter()
            .filter(|line| line.contains("iso"))
            .all(|line| line.contains("2.0 KiB")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.ends_with("after.txt")),
        "{lines:?}"
    );
}

#[test]
fn a_member_too_big_to_skip_is_listed_and_the_listing_ends() {
    let mut tar = Vec::new();
    member(&mut tar, "", "huge.iso", b'0', b"");
    // Base 256, every bit of the size set: past what a u64 offset holds.
    tar[124] = 0x80;
    tar[125..136].fill(0xff);
    tar.extend_from_slice(&[0; 1024]);
    let lines = listed(&tar);
    assert!(
        lines.iter().any(|line| line.ends_with("huge.iso")),
        "{lines:?}"
    );
    // A global pax header that big is not a member, and is not read again.
    tar[156] = b'g';
    let lines = listed(&tar);
    assert!(
        !lines.iter().any(|line| line.ends_with("huge.iso")),
        "{lines:?}"
    );
}
