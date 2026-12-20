//! The map's page keys.

use i3tui_tiles::Manager;
use i3tui_tiles::testing::Driver as _;

use crate::support::{manager, press, screen};

/// The map open over many panes, on its first row.
fn map() -> Manager {
    let mut m = manager();
    for _ in 0..40 {
        let _ = m.open_saved("table", &serde_json::Value::Null);
    }
    let _ = m.run("map");
    assert!(m.overlay_open(), "the map is open");
    let _ = screen(&mut m, 100, 30);
    press(&mut m, "g g");
    let _ = screen(&mut m, 100, 30);
    m
}

/// How many `j` reach where `keys` went from the first row, drawn after
/// each.
fn rows_moved(keys: &str) -> usize {
    let mut m = map();
    for key in keys.split_whitespace() {
        press(&mut m, key);
        let _ = screen(&mut m, 100, 30);
    }
    let to = m.tree().focus_state();
    let mut m = map();
    for steps in 0..200 {
        if m.tree().focus_state() == to {
            return steps;
        }
        press(&mut m, "j");
        let _ = screen(&mut m, 100, 30);
    }
    panic!("{keys} went nowhere j goes");
}

#[test]
fn page_keys_in_the_map_move_a_page_and_ctrl_d_half_of_one() {
    let half = rows_moved("Ctrl+d");
    let page = rows_moved("Next");
    assert!(half > 1, "half a page: {half}");
    assert!(page >= 2 * half, "a page {page}, half {half}");
    assert_eq!(rows_moved("Ctrl+f"), page);
    // Page Up and Ctrl+b come back a page.
    assert_eq!(rows_moved("Next Next Prior"), page);
    assert_eq!(rows_moved("Next Next Ctrl+b"), page);
}
