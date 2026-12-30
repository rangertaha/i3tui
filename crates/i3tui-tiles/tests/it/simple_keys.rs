//! `keys simple`, the default: no mode to learn first. Typing goes to the
//! focused pane from the start and as the focus moves; every action is a
//! `$mod` key; `$mod+Space` is the menu; the shell's own Alt keys are left
//! to it; `keys i3` gives i3's keys back.

use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{Config, INPUT_MODE};

use crate::support::{press, simple_manager};

#[test]
fn a_session_starts_in_input_and_stays_there_as_the_focus_moves() {
    let mut m = simple_manager();
    assert_eq!(m.mode(), INPUT_MODE, "typing goes to the pane at once");
    press(&mut m, "$mod+Return $mod+Return");
    assert_eq!(m.tree().panes().len(), 2);
    assert_eq!(m.mode(), INPUT_MODE, "a new pane is typed into too");
    press(&mut m, "$mod+Left");
    assert_eq!(m.mode(), INPUT_MODE, "the focus moved, typing goes on");
    // $mod+Escape and $mod+i are the program's: no COMMAND to fall into.
    press(&mut m, "$mod+Escape $mod+i");
    assert_eq!(m.mode(), INPUT_MODE);
}

#[test]
fn the_basic_keys_open_zoom_close_and_the_menu() {
    let mut m = simple_manager();
    press(&mut m, "$mod+Return $mod+Return");
    // Zoom and back.
    press(&mut m, "$mod+z");
    let zoomed =
        |m: &i3tui_tiles::Manager| m.tree().workspace(1).and_then(|ws| ws.fullscreen).is_some();
    assert!(zoomed(&m), "zoomed");
    press(&mut m, "$mod+z");
    assert!(!zoomed(&m), "back");
    // Close asks first.
    press(&mut m, "$mod+x");
    assert!(m.overlay_open(), "asked");
    press(&mut m, "y");
    assert_eq!(m.tree().panes().len(), 1);
    assert_eq!(m.mode(), INPUT_MODE, "typing again after the question");
    // $mod+Space: the menu of every action (the leader's: f f the
    // launcher).
    press(&mut m, "$mod+space f f");
    assert!(m.overlay_open(), "the launcher, from the menu");
}

#[test]
fn the_i3_keys_are_bound_and_the_shell_keeps_readline_s() {
    let config = Config::default();
    for (key, command) in [
        ("$mod+h", "focus left"),
        ("$mod+l", "focus right"),
        ("$mod+f", "fullscreen toggle"),
        ("$mod+b", "split h"),
    ] {
        let chord = key.parse().unwrap_or_else(|_| panic!("{key}"));
        assert_eq!(
            config
                .mode_binding(i3tui_tiles::DEFAULT_MODE, &chord)
                .map(ToString::to_string)
                .as_deref(),
            Some(command),
            "{key}"
        );
    }
    // A shell pane keeps readline's, i3's h and j not among them.
    let kept = |key: &str| config.shell_keeps(&key.parse().unwrap_or_else(|_| panic!("{key}")));
    assert!(kept("$mod+f") && kept("$mod+l") && kept("$mod+BackSpace"));
    assert!(!kept("$mod+h") && !kept("$mod+j") && !kept("$mod+Return"));
}

#[test]
fn resize_and_visual_end_back_in_input() {
    let mut m = simple_manager();
    press(&mut m, "$mod+Return $mod+r");
    assert_eq!(m.mode(), "resize");
    press(&mut m, "Escape");
    assert_eq!(m.mode(), INPUT_MODE, "out of RESIZE, typing again");
}

#[test]
fn keys_i3_gives_i3_s_keys_and_command_first() {
    let mut config = Config::default();
    assert!(config.extend("keys i3").is_ok());
    let m = i3tui_tiles::Manager::new(config, Box::new(crate::support::Registry));
    assert_eq!(m.mode(), i3tui_tiles::DEFAULT_MODE);
    let chord = "$mod+f".parse().unwrap_or_else(|_| panic!("chord"));
    assert!(
        m.config()
            .mode_binding(i3tui_tiles::DEFAULT_MODE, &chord)
            .is_some()
    );
}

#[test]
fn the_menu_shows_each_action_s_own_key_beside_it() {
    let mut m = simple_manager();
    press(&mut m, "$mod+Return $mod+space");
    let shown = crate::support::screen(&mut m, 120, 30);
    assert!(shown.contains("open · Alt+Return"), "{shown}");
    // The window group: close, zoom, float, each with its $mod key.
    press(&mut m, "w");
    let shown = crate::support::screen(&mut m, 120, 30);
    for row in [
        "kill · Alt+x",
        "fullscreen toggle · Alt+z",
        "floating back · Alt+Shift+f",
    ] {
        assert!(shown.contains(row), "{row}: {shown}");
    }
    press(&mut m, "z");
    assert!(
        m.tree().workspace(1).and_then(|ws| ws.fullscreen).is_some(),
        "SPC w z zooms"
    );
}

#[test]
fn notes_and_menus_name_keys_that_work_while_typing() {
    let mut m = simple_manager();
    press(&mut m, "$mod+Return");
    let key = |m: &i3tui_tiles::Manager, text: &str| {
        let command: i3tui_tiles::Command = text.parse().unwrap_or_else(|_| panic!("{text}"));
        m.key_of(&command)
    };
    // A $mod key, never COMMAND's plain one (typed into the pane here).
    assert_eq!(key(&m, "kill").as_deref(), Some("Alt+x"));
    assert_eq!(key(&m, "open").as_deref(), Some("Alt+Return"));
    // Else its place under the leader, from $mod+Space.
    assert_eq!(key(&m, "layout cards").as_deref(), Some("Alt+Space l c"));
    // A shell pane keeps `$mod+f`: fullscreen's $mod key is $mod+z.
    let fullscreen: i3tui_tiles::Command = "fullscreen toggle".parse().unwrap_or_else(|_| panic!());
    assert_eq!(m.mod_key_of(&fullscreen).as_deref(), Some("Alt+z"));
    // The floats and the tiling, a key away in the window group.
    let toggle: i3tui_tiles::Command = "focus mode_toggle".parse().unwrap_or_else(|_| panic!());
    assert!(
        m.key_of(&toggle)
            .is_some_and(|key| key.starts_with("Alt+Space w "))
    );
}

#[test]
fn a_prefix_mod_keeps_i3_s_letters_as_no_shell_key_clashes() {
    let mut config = Config::default();
    assert!(config.extend("set $mod Ctrl+b\n").is_ok());
    for (key, command) in [("$mod+h", "focus left"), ("$mod+f", "fullscreen toggle")] {
        let chord = key.parse().unwrap_or_else(|_| panic!("{key}"));
        assert_eq!(
            config
                .mode_binding(i3tui_tiles::DEFAULT_MODE, &chord)
                .map(ToString::to_string)
                .as_deref(),
            Some(command),
            "{key}"
        );
    }
    assert_eq!(config.home, INPUT_MODE, "still typing first");
}

#[test]
fn a_preset_s_keys_bound_again_after_it_are_not_said_twice() {
    let mut config = Config::default();
    assert!(
        config
            .extend("keys i3\nbindsym $mod+f floating toggle\n")
            .is_ok()
    );
    assert!(config.doubled.is_empty(), "{:?}", config.doubled);
}

#[test]
fn home_is_no_mode_of_a_config_s_own() {
    assert!(Config::parse("mode \"home\" {\n    bindsym x nop\n}\n").is_err());
}

#[test]
fn the_tour_ends_on_the_menu() {
    let mut m = simple_manager();
    assert!(m.run("tour").is_ok());
    press(&mut m, "$mod+Return");
    assert!(m.run("split v").is_ok());
    press(&mut m, "$mod+Return $mod+Up $mod+2 $mod+1");
    assert_eq!(m.tour(), Some(4), "the last step");
    press(&mut m, "$mod+space");
    assert_eq!(m.tour(), None, "done on the menu");
}

#[test]
fn with_hints_on_the_basic_keys_show_until_each_is_learned() {
    let mut config = Config::default();
    assert!(config.extend("hints on\n").is_ok());
    let mut m = i3tui_tiles::Manager::new(config, Box::new(crate::support::Registry));
    press(&mut m, "$mod+Return");
    // The row is the message's while there is one: a key typed into the
    // pane clears it.
    let line = |m: &mut i3tui_tiles::Manager| {
        press(m, "a");
        let shown = crate::support::screen(m, 120, 24);
        shown
            .split('\n')
            .nth(23)
            .unwrap_or_default()
            .trim_end()
            .to_owned()
    };
    assert_eq!(
        line(&mut m),
        " Alt+Space menu · Alt+Return new pane · Alt+arrows to a pane · Alt+x close · Alt+z zoom"
    );
    // Pressed three times, a key is learned and its hint goes.
    press(&mut m, "$mod+z $mod+z $mod+z $mod+z");
    assert!(!line(&mut m).contains("zoom"), "{}", line(&mut m));
    press(&mut m, "$mod+Left $mod+Right $mod+Left");
    assert!(!line(&mut m).contains("arrows"), "{}", line(&mut m));
    for _ in 0..3 {
        press(&mut m, "$mod+space Escape");
    }
    assert_eq!(line(&mut m), " Alt+Return new pane · Alt+x close");
    // Off by default, as every hint is.
    let mut plain = simple_manager();
    press(&mut plain, "$mod+Return");
    assert_eq!(line(&mut plain), "");
}

#[test]
fn the_leader_names_its_own_key_when_one_is_not_bound() {
    let mut m = simple_manager();
    press(&mut m, "$mod+Return $mod+space z");
    assert_eq!(m.message(), Some("Alt+Space z: not bound"));
}

#[test]
fn a_reload_from_i3_s_keys_to_the_simple_ones_leaves_command_for_input() {
    // In COMMAND under `keys i3`; the line taken out and read again:
    // typing again, never COMMAND's plain keys run while typing.
    let mut config = Config::default();
    assert!(config.extend("keys i3").is_ok());
    let mut m = i3tui_tiles::Manager::new(config, Box::new(crate::support::Registry));
    assert_eq!(m.mode(), i3tui_tiles::DEFAULT_MODE);
    m.set_config(Config::default());
    assert_eq!(m.mode(), INPUT_MODE);
    // Another view, swapped out, as well.
    let mut config = Config::default();
    assert!(config.extend("keys i3").is_ok());
    let mut m = i3tui_tiles::Manager::new(config.clone(), Box::new(crate::support::Registry));
    let mut other = m.new_view();
    m.set_config(Config::default());
    m.reconfigure_view(&mut other);
    m.swap_view(&mut other);
    assert_eq!(m.mode(), INPUT_MODE, "the other view's too");
    // A mode of the person's own choosing kept: RESIZE stays RESIZE.
    let mut m = simple_manager();
    press(&mut m, "$mod+Return $mod+r");
    m.set_config(config);
    assert_eq!(m.mode(), "resize");
}

#[test]
fn the_basic_keys_never_cover_a_pane_s_last_row() {
    // With no status line the command line is the tiling's last row, a
    // shell's prompt: the keys to begin with are not drawn over it.
    let mut config = Config::default();
    assert!(config.extend("hints on\nstatusbars off\n").is_ok());
    let mut m = i3tui_tiles::Manager::new(config, Box::new(crate::support::Registry));
    press(&mut m, "$mod+Return a");
    let shown = crate::support::screen(&mut m, 120, 24);
    assert!(!shown.contains("Alt+Space menu"), "{shown}");
}
