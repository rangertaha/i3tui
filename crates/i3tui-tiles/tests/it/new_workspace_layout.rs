//! i3's `default_orientation` and `workspace_layout`: how the panes of a
//! new workspace open, the first one included.

use crate::shape::now;
use crate::support::{manager_with, press};

#[test]
fn default_orientation_vertical_opens_a_new_workspace_s_panes_one_below_another() {
    let mut m = manager_with("default_orientation vertical\n");
    press(&mut m, "$mod+Return $mod+Return");
    assert_eq!(now(m.tree()), "v[1 2*]");
    // A workspace gone to opens a pane of its own.
    press(&mut m, "$mod+3 $mod+Return");
    assert_eq!(now(m.tree()), "v[3 4*]");
}

#[test]
fn workspace_layout_tabbed_opens_a_new_workspace_s_panes_in_tabs() {
    let mut m = manager_with("workspace_layout tabbed\n");
    press(&mut m, "$mod+Return");
    assert_eq!(now(m.tree()), "h[t[1*]]");
    press(&mut m, "$mod+2");
    assert_eq!(now(m.tree()), "h[t[2*]]");
}

#[test]
fn workspace_layout_default_and_orientation_auto_keep_the_split_across() {
    let mut m = manager_with("workspace_layout default\ndefault_orientation auto\n");
    press(&mut m, "$mod+Return $mod+Return");
    assert_eq!(now(m.tree()), "h[1 2*]");
}

#[test]
fn a_config_read_again_changes_how_new_workspaces_open() {
    let mut m = manager_with("");
    let Ok(config) = i3tui_tiles::Config::parse("keys i3\ndefault_orientation vertical\n") else {
        panic!("it reads");
    };
    m.set_config(config);
    press(&mut m, "$mod+Return $mod+Return");
    assert_eq!(now(m.tree()), "v[1 2*]");
}

#[test]
fn a_workspace_with_panes_keeps_its_layout_when_the_config_changes() {
    let mut m = manager_with("");
    press(&mut m, "$mod+Return $mod+Return");
    let Ok(config) = i3tui_tiles::Config::parse("keys i3\ndefault_orientation vertical\n") else {
        panic!("it reads");
    };
    m.set_config(config);
    press(&mut m, "$mod+Return");
    assert_eq!(now(m.tree()), "h[1 2 3*]");
}
