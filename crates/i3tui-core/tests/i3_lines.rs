//! Lines of an i3 config a terminal has no use for, or reads its own
//! way, are read: they never stop the config.

use i3tui_core::config::{Config, Role};

fn read(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|err| panic!("{text}: {err:?}"))
}

#[test]
fn a_client_line_with_i3_s_five_colours_reads_its_border() {
    let config = read(
        "client.focused #4c7899 #285577 #ffffff #2e9ef4 #285577\n\
         client.unfocused #333333 #222222 #888888 #292d2e #222222\n",
    );
    assert_eq!(
        config.colours.get(&Role::Focused).map(|c| (c.0, c.1, c.2)),
        Some((0x4c, 0x78, 0x99))
    );
    assert_eq!(
        config
            .colours
            .get(&Role::Unfocused)
            .map(|c| (c.0, c.1, c.2)),
        Some((0x33, 0x33, 0x33))
    );
}

#[test]
fn i3_s_client_lines_with_no_role_here_are_read_and_left() {
    let config = read(
        "client.focused_inactive #333333 #5f676a #ffffff #484e50 #5f676a\n\
         client.focused_tab_title #333333 #5f676a #ffffff\n\
         client.urgent #2f343a #900000 #ffffff #900000 #900000\n\
         client.placeholder #000000 #0c0c0c #ffffff #000000 #0c0c0c\n",
    );
    assert!(config.colours.is_empty());
    assert_eq!(
        read("client.background #ffffff\n")
            .colours
            .get(&Role::Ground)
            .map(|c| (c.0, c.1, c.2)),
        Some((0xff, 0xff, 0xff)),
        "the window's background is the ground"
    );
}

#[test]
fn a_client_line_still_checks_its_colours() {
    assert!(Config::parse("client.focused #4c7899 nope\n").is_err());
    assert!(Config::parse("client.text #000000 #ffffff\n").is_err());
    assert!(Config::parse("client.nothing #000000\n").is_err());
}

#[test]
fn a_font_line_is_read() {
    assert!(Config::parse("font pango:monospace 8\n").is_ok());
}

#[test]
fn a_release_binding_binds_the_press() {
    let config = read("bindsym --release $mod+x kill\n");
    let plain = read("bindsym $mod+x kill\n");
    let chord = "$mod+x".parse().unwrap_or_else(|err| panic!("{err:?}"));
    assert_eq!(
        config
            .mode_binding(i3tui_core::config::DEFAULT_MODE, &chord)
            .map(ToString::to_string),
        plain
            .mode_binding(i3tui_core::config::DEFAULT_MODE, &chord)
            .map(ToString::to_string),
    );
    assert!(
        config
            .mode_binding(i3tui_core::config::DEFAULT_MODE, &chord)
            .is_some()
    );
}

#[test]
fn exec_for_window_assign_and_bindcode_lines_read_and_are_listed() {
    let config = read(
        "exec --no-startup-id nm-applet\n\
         exec_always ~/bin/x\n\
         for_window [class=\"x\"] floating enable\n\
         assign [class=\"Firefox\"] 2\n\
         bindcode 214 kill\n\
         mode \"resize\" {\n\
         \x20   bindcode 36 mode \"default\"\n\
         }\n\
         bindsym $mod+x kill\n",
    );
    let lines: Vec<usize> = config.ignored.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [1, 2, 3, 4, 5, 7], "{:?}", config.ignored);
    assert!(
        config.ignored[0].1.starts_with("exec"),
        "{:?}",
        config.ignored
    );
    assert!(config.host_lines.is_empty(), "nothing kept to run");
    let chord = "$mod+x".parse().unwrap_or_else(|err| panic!("{err:?}"));
    assert!(
        config
            .mode_binding(i3tui_core::config::DEFAULT_MODE, &chord)
            .is_some(),
        "the lines after them are read"
    );
}

#[test]
fn a_config_read_again_lists_only_its_own_ignored_lines() {
    let mut config = read("exec nm-applet\n");
    assert_eq!(config.ignored.len(), 1);
    config
        .extend("bindsym $mod+x kill\n")
        .unwrap_or_else(|err| panic!("{err:?}"));
    assert!(config.ignored.is_empty(), "{:?}", config.ignored);
}

#[test]
fn an_exec_line_in_the_system_s_os_block_is_listed_with_its_line() {
    let config = read("os nix {\n    exec nm-applet\n}\nos win {\n    exec x\n}\nos nix\n");
    let lines: Vec<usize> = config.ignored.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [2], "{:?}", config.ignored);
}

#[test]
fn a_binding_chained_with_commas_runs_each_command() {
    use i3tui_core::command::{Command, FocusArg};
    use i3tui_core::config::DEFAULT_MODE;
    use i3tui_core::tree::Direction;
    let config = read("bindsym $mod+x exec a, focus left\n");
    let chord = "$mod+x".parse().unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(
        config.binding(DEFAULT_MODE, &chord),
        Some(&Command::Chain(vec![
            Command::Host("exec a".into()),
            Command::Focus(FocusArg::Direction(Direction::Left)),
        ]))
    );
    // Criteria carried by a `,` are an X11 window's: the line isn't used.
    let config = read("bindsym $mod+x [class=\"x\"] kill, focus left\n");
    assert!(
        config
            .ignored
            .iter()
            .any(|(line, why)| *line == 1 && why.contains("X11 window")),
        "{:?}",
        config.ignored
    );
}
