//! A config read again while an overlay is open: what it says holds once
//! the overlay is gone.

use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{Config, Theme};

use crate::support::{manager, press, screen};

fn amber() -> Config {
    match Config::parse("keys i3\ntheme amber\n") {
        Ok(config) => config,
        Err(err) => panic!("{err}"),
    }
}

#[test]
fn a_theme_read_while_the_colours_tab_is_open_stays_when_it_closes() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let _ = m.run("settings");
    press(&mut m, "Tab");
    let shown = screen(&mut m, 120, 24);
    assert!(shown.contains("Settings · Colours"), "{shown}");
    m.set_config(amber());
    let read = *m.theme();
    assert_eq!(read.ground, Theme::of(&amber()).ground);
    press(&mut m, "Escape");
    assert_eq!(*m.theme(), read, "the theme read again is kept");
}

#[test]
fn a_change_in_the_colours_tab_after_a_reload_is_over_the_new_theme() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    let _ = m.run("settings");
    press(&mut m, "Tab");
    m.set_config(amber());
    let read = *m.theme();
    // `r` puts the role back as the config has it: amber's, not the one
    // the tab opened over.
    press(&mut m, "r");
    assert_eq!(m.theme().ground, read.ground);
    press(&mut m, "Escape");
    assert_eq!(*m.theme(), read);
}
