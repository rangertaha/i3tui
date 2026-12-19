//! i3's lines as i3 4.x reads them. i3 skips `window`, `container` and
//! `to` after `move`, in any order, and reads `fullscreen global` as
//! `fullscreen toggle global`, so each way of writing a line is read as
//! the others are. A name of i3tui's own that starts as one of i3's is
//! still its own, and a line of i3bar's is listed, not refused.

use i3tui_core::command::Command;
use i3tui_core::config::{Config, DEFAULT_MODE};
use i3tui_core::keys::Chord;

fn read(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|err| panic!("{text}: {err}"))
}

fn bound(config: &Config, key: &str) -> Option<String> {
    let chord: Chord = key.parse().unwrap_or_else(|err| panic!("{err}"));
    config
        .binding(DEFAULT_MODE, &chord)
        .map(ToString::to_string)
}

#[test]
fn i3_s_move_reads_the_same_with_or_without_its_noise_words() {
    for (text, command) in [
        ("move container left", "move left"),
        ("move window right 10 px", "move right"),
        ("move to workspace 3", "move container to workspace 3"),
        ("move workspace 3", "move container to workspace 3"),
        (
            "move window to workspace number 4",
            "move container to workspace 4",
        ),
        ("fullscreen global", "fullscreen toggle"),
    ] {
        assert_eq!(
            text.parse::<Command>().map(|it| it.to_string()),
            Ok(command.to_owned()),
            "{text}"
        );
        let config = read(&format!("bindsym Ctrl+F9 {text}\n"));
        assert_eq!(
            bound(&config, "Ctrl+F9").as_deref(),
            Some(command),
            "{text}"
        );
    }
}

#[test]
fn i3_s_move_with_noise_words_that_i3tui_has_nothing_like_is_listed() {
    for text in [
        "move to scratchpad",
        "move window to scratchpad",
        "move to output right",
        "move window to output right",
        "move window to position center",
        "move container to mark x",
        "move to mark x",
        "move --no-auto-back-and-forth container to workspace 3",
        "move workspace to output left",
    ] {
        let config = read(&format!("bindsym Ctrl+F9 {text}\n"));
        assert_eq!(config.ignored.len(), 1, "{text}: {:?}", config.ignored);
        assert_eq!(bound(&config, "Ctrl+F9"), None, "{text}");
        assert!(text.parse::<Command>().is_err(), "{text}");
    }
}

#[test]
fn workspace_previous_is_still_i3tui_s_name_for_the_one_before() {
    assert_eq!(
        "workspace previous".parse::<Command>(),
        "workspace prev".parse::<Command>()
    );
    let config = read("bindsym Ctrl+F9 workspace previous\n");
    assert_eq!(bound(&config, "Ctrl+F9").as_deref(), Some("workspace prev"));
}

#[test]
fn a_bar_s_socket_path_is_i3bar_s_and_listed() {
    let config = read("bar {\n    socket_path /tmp/i3-ipc.sock\n}\n");
    assert_eq!(config.ignored.len(), 1, "{:?}", config.ignored);
}
