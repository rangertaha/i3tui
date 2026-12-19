//! A config loaded with `Config::load` keeps every line that reads: a
//! line that does not is listed, with its number and why, and left out,
//! as i3 does.

use i3tui_core::config::{Config, DEFAULT_MODE};
use i3tui_core::keys::Chord;

fn bound(config: &Config, keys: &str) -> Option<String> {
    let chord: Chord = keys.parse().ok()?;
    config
        .mode_binding(DEFAULT_MODE, &chord)
        .map(ToString::to_string)
}

#[test]
fn a_bad_line_is_listed_and_the_rest_of_the_config_loads() {
    let config = Config::load("bindsym $mod+x kill\nnot_a_directive yes\nhints on\n");
    assert_eq!(bound(&config, "$mod+x").as_deref(), Some("kill"));
    assert!(config.hints, "the line after the bad one is read");
    let lines: Vec<usize> = config.skipped.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [2], "{:?}", config.skipped);
    assert!(
        config.skipped[0].1.contains("not_a_directive"),
        "{:?}",
        config.skipped
    );
    assert_eq!(config.lines_read, 2);
}

#[test]
fn parse_still_stops_at_the_first_bad_line() {
    let Err(err) = Config::parse("hints on\nnot_a_directive yes\n") else {
        panic!("parse refuses a bad line");
    };
    assert_eq!(err.line, 2);
}

#[test]
fn a_config_of_bad_lines_alone_is_the_defaults_with_each_listed() {
    let config = Config::load("nope one\nnope two\n");
    assert_eq!(config.skipped.len(), 2, "{:?}", config.skipped);
    assert_eq!(config.lines_read, 0);
    let defaults = Config::default();
    assert_eq!(config.modes, defaults.modes);
    assert_eq!(config.hints, defaults.hints);
}

#[test]
fn a_block_left_open_is_listed_and_its_lines_kept() {
    let config = Config::load("mode \"x\" {\nbindsym a kill\n");
    assert_eq!(
        config
            .skipped
            .iter()
            .map(|(line, _)| *line)
            .collect::<Vec<_>>(),
        [1],
        "{:?}",
        config.skipped
    );
    assert!(config.modes.contains_key("x"));
}

#[test]
fn a_bad_line_in_this_system_s_os_block_is_listed_at_its_own_line() {
    let config = Config::load("hints on\nos nix {\nnope\nnumbers on\n}\n");
    assert!(config.hints);
    assert!(config.numbers, "the block's good line is read");
    let lines: Vec<usize> = config.skipped.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [3], "{:?}", config.skipped);
}

#[test]
fn issues_list_bad_ignored_and_doubled_lines_by_number() {
    let config = Config::load("bindsym $mod+t kill\nexec nm-applet\nnope\nbindsym $mod+t open\n");
    let lines: Vec<usize> = config.issues().iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [2, 3, 4], "{:?}", config.issues());
}

#[test]
fn a_block_whose_first_line_is_bad_is_left_out_whole() {
    let config = Config::load(
        "mode \"resize\" --timeout soon {\n    bindsym $mod+h resize shrink width\n}\nhints on\n",
    );
    assert_eq!(
        bound(&config, "$mod+h"),
        bound(&Config::default(), "$mod+h")
    );
    assert!(config.hints, "the line after the block is read");
    let lines: Vec<usize> = config.skipped.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [1]);

    let config = Config::load("os freebsd {\n    theme amber\n    mode \"x\" {\n    }\n}\n");
    assert_eq!(config.theme, None);
    let lines: Vec<usize> = config.skipped.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [1]);
}

#[test]
fn a_channel_id_is_counted_in_characters() {
    let id = "中".repeat(22);
    let config = Config::load(&format!("channel \"{id}\" {{\n}}\n"));
    assert!(config.skipped.is_empty(), "{:?}", config.skipped);
    assert!(config.channels.iter().any(|def| def.id == id));
}

#[test]
fn a_loaded_config_with_a_bad_line_in_an_os_block_takes_a_setting_and_more_lines() {
    let config = Config::load("os nix {\n    bindsym $mod+t nosuch\n    bindsym $mod+y kill\n}\n");
    assert_eq!(config.skipped.len(), 1, "{:?}", config.skipped);
    let set = config.with_setting("os", "nix");
    assert!(set.is_ok(), "{set:?}");
    let mut more = config.clone();
    let read = more.extend("hints on\n");
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(bound(&more, "$mod+y").as_deref(), Some("kill"));
    let other = Config::load("os win {\n    bindsym $mod+t nosuch\n    bindsym $mod+y kill\n}\n");
    let lines: Vec<usize> = other.skipped.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [2], "{:?}", other.skipped);
    let win = other.with_setting("os", "win");
    assert_eq!(
        win.ok().and_then(|win| bound(&win, "$mod+y")).as_deref(),
        Some("kill")
    );
}

#[test]
fn a_bar_s_colors_block_is_listed_and_the_bar_read_on() {
    let config = Config::load(
        "bar {\n    status_command i3status\n    colors {\n        background #000000\n    }\n    position bottom\n}\nhints on\n",
    );
    assert!(config.skipped.is_empty(), "{:?}", config.skipped);
    assert_eq!(format!("{:?}", config.bar), "Bottom");
    assert!(config.hints);
    let lines: Vec<usize> = config.ignored.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [2, 3], "{:?}", config.ignored);
    assert!(i3tui_core::config::opens_a_block("    colors {"));
}

#[test]
fn an_intent_block_left_open_with_no_run_line_launches_nothing() {
    let open = Config::load("intent ViewChart fdc3.instrument {\n");
    assert_eq!(open.intent_launcher("ViewChart", "fdc3.instrument"), None);
    assert!(
        open.skipped
            .iter()
            .any(|(_, why)| why.contains("not closed")),
        "{:?}",
        open.skipped
    );
    let closed = Config::load("intent ViewChart fdc3.instrument {\n}\n");
    assert_eq!(closed.intent_launcher("ViewChart", "fdc3.instrument"), None);
}
