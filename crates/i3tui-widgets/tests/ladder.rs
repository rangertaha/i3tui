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

#[test]
fn keys_on_a_level_that_went_do_nothing() {
    let mut ladder = ladder();
    for key in ['b', 's', 'x'] {
        assert!(ladder.key(Chord::plain(Key::Char(key))));
    }
    assert!(ladder.key(Chord::plain(Key::Enter)));
    assert!(ladder.take_events().is_empty(), "no order at 97");
    // On a level that is there they act.
    ladder.key(Chord::plain(Key::Char('j')));
    ladder.key(Chord::plain(Key::Char('b')));
    assert_eq!(ladder.take_events().len(), 1);
}

#[test]
fn a_ladder_of_only_orders_moves_its_cursor() {
    let mut ladder = Ladder::new(Theme::default());
    let orders = json!({"orders": [
        {"price": 100.0, "side": "buy", "qty": 1},
        {"price": 99.0, "side": "buy", "qty": 1}
    ]});
    assert_eq!(ladder.apply(&orders), Ok(()));
    assert_eq!(ladder.cursor_price(), Some(100.0));
    ladder.key(Chord::plain(Key::Char('j')));
    assert_eq!(ladder.cursor_price(), Some(99.0));
}

#[test]
fn levels_a_tick_apart_at_a_large_price_stay_apart() {
    let mut ladder = Ladder::new(Theme::default());
    let book = json!({
        "bids": [[20_000_000.00, 1], [19_999_999.99, 2]],
        "asks": [[20_000_000.01, 3]],
        "tick": 0.01,
    });
    assert_eq!(ladder.apply(&book), Ok(()));
    assert_eq!(ladder.prices().len(), 3, "{:?}", ladder.prices());
}

/// A side sent with a price twice drew one of its sizes on the price's
/// row while the head counted both.
#[test]
fn a_price_sent_twice_is_one_level_holding_both_sizes() {
    let mut ladder = Ladder::new(Theme::default());
    let book = json!({"bids": [[99.0, 1], [98.0, 4], [99.0, 2]], "asks": [[100, 5], ["100.0", 6]]});
    assert_eq!(ladder.apply(&book), Ok(()));
    assert_eq!(ladder.inside(), (Some((99.0, 3.0)), Some((100.0, 11.0))));
    assert_eq!(
        ladder.as_text(),
        "Bid\tPrice\tAsk\n\t100.00\t11\n3\t99.00\t\n4\t98.00\t"
    );
}
