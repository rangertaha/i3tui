//! A setting changed at run time is kept as the config line `NAME VALUE`
//! in the config file: a value that would join the file's next line is
//! refused.

use i3tui_core::config::Config;

#[test]
fn a_value_ending_in_a_backslash_is_refused() {
    let config = Config::default();
    // Written to the file, the line would go on onto the next one.
    let Err(why) = config.with_setting("editor", "code\\") else {
        panic!("a value ending in \\ is refused");
    };
    assert!(why.contains('\\'), "{why}");
    assert!(config.with_setting("editor", "code --wait").is_ok());
}
