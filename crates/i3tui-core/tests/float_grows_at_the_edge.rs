//! A floating pane against the right or bottom edge still grows: it takes
//! the room from its left or top, as i3 moves it.

use i3tui_core::note::Note;
use i3tui_core::ops::Dimension;
use i3tui_core::tree::Tree;

#[test]
fn a_float_at_the_right_edge_grows_to_the_left() {
    let mut tree = Tree::new();
    let pane = tree.new_pane();
    tree.add_float(pane, (60, 0, 40, 30));
    assert_eq!(
        tree.resize(Dimension::Width, true),
        Some(Note::FloatSize(44, 30))
    );
    let float = tree.float_of(pane).map(|f| (f.x, f.w));
    assert_eq!(float, Some((56, 44)));
}

#[test]
fn a_float_at_the_bottom_edge_grows_upward() {
    let mut tree = Tree::new();
    let pane = tree.new_pane();
    tree.add_float(pane, (0, 70, 40, 30));
    assert_eq!(
        tree.resize(Dimension::Height, true),
        Some(Note::FloatSize(40, 34))
    );
    let float = tree.float_of(pane).map(|f| (f.y, f.h));
    assert_eq!(float, Some((66, 34)));
}

#[test]
fn a_float_the_whole_width_stays_it() {
    let mut tree = Tree::new();
    let pane = tree.new_pane();
    tree.add_float(pane, (0, 0, 100, 30));
    tree.resize(Dimension::Width, true);
    let float = tree.float_of(pane).map(|f| (f.x, f.w));
    assert_eq!(float, Some((0, 100)));
}
