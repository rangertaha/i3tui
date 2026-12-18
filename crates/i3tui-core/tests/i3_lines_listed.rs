//! i3's lines for what a terminal has no use for read, and each is listed
//! with why, so an i3 config loads whole and says what it left.

use i3tui_core::config::{Config, DEFAULT_MODE};
use i3tui_core::keys::Chord;

fn listed(text: &str) -> Vec<(usize, String)> {
    match Config::parse(text) {
        Ok(config) => config.ignored,
        Err(err) => panic!("{text}: {err}"),
    }
}

#[test]
fn i3_s_window_and_mouse_lines_are_read_and_listed() {
    for line in [
        "floating_modifier Mod1",
        "floating_modifier $mod",
        "tiling_drag modifier titlebar",
        "tiling_drag off",
        "hide_edge_borders smart",
        "default_border pixel 1",
        "default_floating_border normal",
        "gaps inner 5",
        "gaps outer current plus 5",
        "smart_gaps on",
        "focus_follows_mouse no",
        "mouse_warping none",
        "focus_on_window_activation smart",
        "popup_during_fullscreen smart",
        "include ~/.config/i3/more",
    ] {
        let ignored = listed(&format!("{line}\n"));
        assert_eq!(ignored.len(), 1, "{line}: {ignored:?}");
        let word = line.split_whitespace().next().unwrap_or_default();
        assert!(ignored[0].1.starts_with(word), "{line}: {ignored:?}");
    }
}

#[test]
fn a_bar_s_status_command_is_read_and_listed() {
    let ignored = listed("bar {\nstatus_command i3status\nposition top\n}\n");
    assert_eq!(ignored.len(), 1, "{ignored:?}");
    assert_eq!(ignored[0].0, 2);
}

#[test]
fn a_media_key_or_a_mouse_button_binding_is_read_and_listed() {
    let ignored = listed(
        "bindsym XF86AudioMute exec pactl set-sink-mute 0 toggle\n\
         bindsym --whole-window $mod+button2 kill\n\
         bindsym button3 kill\n",
    );
    let lines: Vec<usize> = ignored.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [1, 2, 3], "{ignored:?}");
}

#[test]
fn whole_window_and_border_flags_bind_the_key_as_release_does() {
    let Ok(config) = Config::parse("bindsym --whole-window --border $mod+x kill\n") else {
        panic!("it reads");
    };
    let chord: Chord = "$mod+x"
        .parse()
        .unwrap_or(Chord::plain(i3tui_core::keys::Key::F(12)));
    assert_eq!(
        config
            .mode_binding(DEFAULT_MODE, &chord)
            .map(ToString::to_string),
        Some("kill".to_owned())
    );
}

#[test]
fn i3_s_reload_restart_and_scratchpad_keys_are_read_and_listed() {
    let ignored = listed(
        "bindsym $mod+Shift+c reload\n\
         bindsym $mod+Shift+r restart\n\
         bindsym $mod+minus scratchpad show\n\
         bindsym $mod+Shift+minus move scratchpad\n\
         bindsym $mod+Shift+e exec i3-msg exit\n",
    );
    let lines: Vec<usize> = ignored.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [1, 2, 3, 4], "{ignored:?}");
}

#[test]
fn a_line_i3_does_not_have_either_still_does_not_read() {
    assert!(Config::parse("floating_modifer Mod1\n").is_err());
    assert!(Config::parse("bindsym $mod+x reloadd\n").is_err());
}

#[test]
fn a_font_extra_client_colours_and_a_workspace_output_are_listed() {
    for line in [
        "font pango:monospace 8",
        "client.focused_inactive #333333 #5f676a #ffffff #484e50 #5f676a",
        "client.urgent #2f343a #900000 #ffffff #900000 #900000",
        "workspace 1 output HDMI-1",
    ] {
        let config = i3tui_core::config::Config::load(line);
        assert!(config.skipped.is_empty(), "{line}: {:?}", config.skipped);
        assert_eq!(config.ignored.len(), 1, "{line}: {:?}", config.ignored);
    }
}
