//! Moving the cursor in a finder's query.
use i3tui_tiles::testing::Driver as _;

use crate::support::{manager, press, terminal, type_in};

fn drawn(m: &mut i3tui_tiles::Manager) -> ratatui::buffer::Buffer {
    terminal(m, 100, 40).backend().buffer().clone()
}

#[test]
fn moving_in_help_s_query_keeps_the_row_on() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    assert!(m.run("help").is_ok());
    type_in(&mut m, "focus");
    press(&mut m, "Ctrl+a");
    let first = drawn(&mut m);
    press(&mut m, "Down Down");
    let moved = drawn(&mut m);
    assert_ne!(first, moved, "Down moved the row on");
    press(&mut m, "Ctrl+e");
    assert_eq!(drawn(&mut m), moved, "the row on stays");
}
