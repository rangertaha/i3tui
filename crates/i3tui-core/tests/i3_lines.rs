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
