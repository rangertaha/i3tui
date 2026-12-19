//! i3's lines that were read half, or not at all, are now read whole or
//! listed with why: none names a workspace, a mode or a key it was not
//! meant to.

use i3tui_core::command::{Command, WorkspaceArg};
use i3tui_core::config::{Config, DEFAULT_MODE};
use i3tui_core::keys::{Chord, ModKey};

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
fn a_workspace_s_gaps_line_names_no_workspace() {
    let config = read("workspace 3 gaps inner 0\n");
    assert_eq!(config.workspaces.get(&3), None);
    assert_eq!(config.ignored.len(), 1, "{:?}", config.ignored);
}

#[test]
fn a_named_workspace_s_output_line_is_listed() {
    let config = read("workspace \"2: vim\" output VGA1\n");
    assert_eq!(config.ignored.len(), 1, "{:?}", config.ignored);
}

#[test]
fn a_mode_with_pango_markup_is_read_by_its_name() {
    let config = read("mode --pango_markup \"<b>move</b>\" {\n    bindsym q mode \"default\"\n}\n");
    assert!(
        config.modes.contains_key("<b>move</b>"),
        "{:?}",
        config.modes.keys()
    );
}

#[test]
fn i3_s_super_mod_is_listed_and_mod_stays() {
    let config = read("set $mod Mod4\nbindsym $mod+x kill\nbindsym Mod4+y kill\n");
    assert_eq!(config.modkey, ModKey::Alt);
    let lines: Vec<usize> = config.ignored.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [1, 3], "{:?}", config.ignored);
    assert_eq!(bound(&config, "$mod+x").as_deref(), Some("kill"));
}

#[test]
fn a_bar_s_own_keys_are_listed() {
    let config = read("bar {\n    bindsym button4 nop\n    bindsym --release button1 nop\n}\n");
    assert_eq!(config.ignored.len(), 2, "{:?}", config.ignored);
}

#[test]
fn a_line_of_a_bar_s_colours_i3_has_not_is_refused() {
    assert!(Config::parse("bar {\n    colors {\n        background #000000\n    }\n}\n").is_ok());
    assert!(Config::parse("bar {\n    colors {\n        nonsense #000000\n    }\n}\n").is_err());
}

#[test]
fn set_from_resource_takes_its_fallback() {
    let config = read("set_from_resource $term i3wm.term open\nbindsym $mod+x $term\n");
    assert_eq!(bound(&config, "$mod+x").as_deref(), Some("open"));
    assert!(Config::parse("set_from_resource $term i3wm.term\n").is_err());
}

#[test]
fn i3_s_commands_with_nothing_like_them_bind_nothing_and_are_listed() {
    for command in [
        "floating enable",
        "floating disable",
        "fullscreen enable",
        "fullscreen disable",
        "split toggle",
        "layout toggle",
        "layout toggle all",
        "layout toggle splith splitv tabbed",
        "move container to workspace back_and_forth",
        "move container to workspace next",
        "move container to workspace prev_on_output",
        "floating enable; move position center",
    ] {
        let config = read(&format!("bindsym Ctrl+F9 {command}\n"));
        assert_eq!(config.ignored.len(), 1, "{command}: {:?}", config.ignored);
        assert_eq!(bound(&config, "Ctrl+F9"), None, "{command}");
        assert!(command.parse::<Command>().is_err(), "{command}");
    }
}

#[test]
fn i3_s_other_ways_of_writing_a_command_i3tui_has_read_as_it() {
    for (text, command) in [
        ("workspace next_on_output", "workspace next"),
        ("workspace prev_on_output", "workspace prev"),
        ("kill window", "kill"),
        ("kill client", "kill"),
        ("fullscreen toggle global", "fullscreen toggle"),
        ("move left 20 px", "move left"),
        ("nop no key here", "nop"),
    ] {
        assert_eq!(
            text.parse::<Command>().map(|it| it.to_string()),
            Ok(command.to_owned()),
            "{text}"
        );
    }
    assert_eq!(
        "workspace next_on_output".parse::<Command>(),
        Ok(Command::Workspace(WorkspaceArg::Next))
    );
}
