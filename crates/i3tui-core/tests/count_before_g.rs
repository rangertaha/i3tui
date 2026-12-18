//! A count before `G` goes to that row.
use i3tui_core::keymap::Move;

#[test]
fn a_count_before_g_goes_to_that_row() {
    assert_eq!(Move::of("last", Some(5), 20), Some(Move::Row(4)));
    assert_eq!(Move::of("last", Some(1), 20), Some(Move::Row(0)));
    assert_eq!(Move::of("last", None, 20), Some(Move::Last));
}
