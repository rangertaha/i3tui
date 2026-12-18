//! A config text read from a file saved with a byte-order mark (Notepad
//! and its kin) reads its first line as written.

use i3tui_core::config::Config;

#[test]
fn a_text_starting_with_a_byte_order_mark_reads_its_first_line() {
    let config = Config::parse("\u{feff}hints on\r\nnumbers on\r\n");
    assert!(
        config
            .as_ref()
            .is_ok_and(|config| config.hints && config.numbers),
        "{config:?}"
    );
    let loaded = Config::load("\u{feff}hints on\n");
    assert!(
        loaded.hints && loaded.skipped.is_empty(),
        "{:?}",
        loaded.skipped
    );
}
