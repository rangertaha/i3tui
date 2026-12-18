//! The ladder's cursor when its price level goes.
use i3tui_tiles::{Chord, Key, Theme};
use i3tui_widgets::ladder::Ladder;
use serde_json::json;

fn ladder() -> Ladder {
    let mut ladder = Ladder::new(Theme::default());
    let book = json!({"bids": [[99.0, 1], [98.0, 1], [97.0, 1], [96.0, 1]], "asks": [[100.0, 1]]});
    assert_eq!(ladder.apply(&book), Ok(()));
    ladder.key(Chord::plain(Key::Char('j')));
    ladder.key(Chord::plain(Key::Char('j')));
    assert_eq!(ladder.cursor_price(), Some(97.0));
    // The level the cursor is on goes.
    let book = json!({"bids": [[99.0, 1], [98.0, 1], [96.0, 1]]});
    assert_eq!(ladder.apply(&book), Ok(()));
    ladder
}

#[test]
fn a_step_from_a_level_that_went_moves_to_the_one_beside_it() {
    let mut down = ladder();
    down.key(Chord::plain(Key::Char('j')));
    assert_eq!(down.cursor_price(), Some(96.0));
    let mut up = ladder();
    up.key(Chord::plain(Key::Char('k')));
    assert_eq!(up.cursor_price(), Some(98.0));
}
