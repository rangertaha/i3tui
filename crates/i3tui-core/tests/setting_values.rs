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

#[test]
fn a_value_with_a_variable_s_name_is_refused() {
    let Ok(config) = Config::parse("set $x vim\n") else {
        panic!("it reads");
    };
    // Kept as `setting editor $x`, it would read back as vim.
    let Err(why) = config.with_setting("editor", "$x") else {
        panic!("a value with $x is refused");
    };
    assert!(why.contains("variable"), "{why}");
    assert!(config.with_setting("editor", "code --flag=a_$").is_ok());
    assert!(config.with_setting("editor", "ed $ ok").is_ok());
    // A name the config does not set is kept as written, a shell's own.
    for value in ["$HOME/bin/ed", "sh -c 'vim \"$1\"' --", "$xy"] {
        let Ok(set) = config.with_setting("editor", value) else {
            panic!("{value} is taken");
        };
        assert_eq!(set.editor.as_deref(), Some(value));
    }
}

#[test]
fn a_setting_changed_at_run_time_wins_over_an_os_block_s() {
    let Ok(config) =
        Config::parse("os nix {\nhints on\n}\nos mac {\nhints on\n}\nos win {\nhints on\n}\n")
    else {
        panic!("it reads");
    };
    assert!(config.hints);
    let Ok(set) = config.with_setting("hints", "off") else {
        panic!("hints off is a setting");
    };
    assert!(!set.hints, "the setting set is the one in use");
}
