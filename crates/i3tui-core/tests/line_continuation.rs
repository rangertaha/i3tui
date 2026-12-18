//! A config line ending in `\` goes on on the next line, as i3 reads it.

use i3tui_core::config::{Config, DEFAULT_MODE};

fn bound(config: &Config, keys: &str) -> Option<String> {
    let chord = keys.parse().unwrap_or_else(|err| panic!("{err:?}"));
    config
        .mode_binding(DEFAULT_MODE, &chord)
        .map(ToString::to_string)
}

#[test]
fn a_line_ending_in_a_backslash_goes_on_on_the_next() {
    let config = Config::parse("bindsym $mod+x \\\n    kill\nbindsym $mod+y \\\nsplit \\\nv\n")
        .unwrap_or_else(|err| panic!("{err:?}"));
    assert_eq!(bound(&config, "$mod+x").as_deref(), Some("kill"));
    assert_eq!(bound(&config, "$mod+y").as_deref(), Some("split v"));
}

#[test]
fn a_joined_line_s_error_names_the_line_it_starts_on() {
    let err = Config::parse("hints on\nbindsym $mod+x \\\n  no-such-thing\n")
        .err()
        .unwrap_or_else(|| panic!("reads"));
    assert_eq!(err.line, 2, "{err:?}");
}

#[test]
fn a_comment_s_backslash_joins_nothing() {
    let config = Config::parse("# a comment \\\nbindsym $mod+x kill\n")
        .unwrap_or_else(|err| panic!("{err:?}"));
    assert_eq!(bound(&config, "$mod+x").as_deref(), Some("kill"));
}

#[test]
fn a_backslash_with_a_space_after_it_joins_nothing() {
    assert!(Config::parse("bindsym $mod+x \\ \nkill\n").is_err());
}

#[test]
fn the_lines_after_a_joined_one_keep_their_numbers() {
    let err = Config::parse("bindsym $mod+x \\\n  kill\nhints maybe\n")
        .err()
        .unwrap_or_else(|| panic!("reads"));
    assert_eq!(err.line, 3, "{err:?}");
}

#[test]
fn a_joined_line_in_an_os_block_reads() {
    let config = Config::parse("os nix {\n  bindsym $mod+x \\\n    kill\n}\nos nix\n")
        .unwrap_or_else(|err| panic!("{err:?}"));
    assert_eq!(bound(&config, "$mod+x").as_deref(), Some("kill"));
}
