//! Candles: keys to the oldest and newest bar, Enter picking one, and bars
//! pushed from code down a feed channel.

#[path = "support/app.rs"]
mod support;

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Candles, Feed, feed_channel};
use i3tui_kernel::KeyCode;
use serde_json::{Value, json};
use support::{app, frames_until};

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!("candles", Candles::new([]));

fn bar(key: &str, time: &str, close: f64) -> Value {
    json!({"key": key, "time": time, "open": close - 1.0, "high": close + 1.0, "low": close - 2.0, "close": close})
}

/// Bars sent down a channel from code show, and a bar sent again under
/// its key ticks in place.
#[test]
fn bars_pushed_down_a_channel_show_and_tick() {
    let (send, lines) = feed_channel();
    send.send(json!({"rows": [
        bar("1", "2026-12-19T14:30:00", 120.0),
        bar("2", "2026-12-19T14:31:00", 130.0),
    ]}));
    let mut t = app(Candles::feed(Feed::stream(lines)).autofocus(true), 60, 14);
    assert!(frames_until(&mut t, "135"), "{}", t.screen());
    send.send(json!({"upsert": [bar("2", "2026-12-19T14:31:00", 150.0)]}));
    assert!(frames_until(&mut t, "150"), "{}", t.screen());
}

/// `g` goes to the oldest bar, Enter picks the one under the cursor, and
/// `G` follows the newest again, so Enter then picks the newest.
#[test]
fn g_and_enter_pick_the_oldest_then_the_newest() {
    let (send, lines) = feed_channel();
    send.send(json!({"rows": [
        bar("1", "2026-12-19T14:30:00", 120.0),
        bar("2", "2026-12-19T14:31:00", 130.0),
    ]}));
    let picked = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&picked);
    let candles = Candles::feed(Feed::stream(lines))
        .autofocus(true)
        .on_submit(move |bar| kept.borrow_mut().push(bar.close.get()));
    let mut t = app(candles, 60, 14);
    assert!(frames_until(&mut t, "135"), "{}", t.screen());
    t.press(KeyCode::Char('g'));
    t.press(KeyCode::Enter);
    t.press(KeyCode::Char('G'));
    t.press(KeyCode::Enter);
    assert_eq!(*picked.borrow(), [120.0, 130.0]);
}

/// The last price is marked on the axis and across the chart with the
/// places asked for, and a rise is red where that's the custom.
#[test]
fn the_last_price_is_marked_with_the_places_and_colours_asked_for() {
    let chart = |red_up: bool| {
        let (send, lines) = feed_channel();
        send.send(json!({"rows": [
            bar("1", "2026-12-19T14:30:00", 120.0),
            bar("2", "2026-12-19T14:31:00", 130.0),
        ]}));
        let candles = Candles::feed(Feed::stream(lines))
            .decimals(3)
            .red_up(red_up)
            .last_line(true)
            .last(125.5);
        let mut t = app(candles, 100, 14);
        assert!(frames_until(&mut t, "125.500"), "{}", t.screen());
        t
    };
    let row = |screen: &str| {
        let row = screen.lines().position(|line| line.contains("125.500"));
        row.unwrap_or_default()
    };
    let (green, red) = (chart(false), chart(true));
    let screen = green.screen();
    let at = row(&screen);
    let line = screen.lines().nth(at).unwrap_or_default();
    assert!(line.contains("╌╌╌"), "{screen}");
    assert!(screen.contains("C 130.000"), "{screen}");
    let ink = |t: &i3tui_kernel::testing::TestApp| {
        let y = u16::try_from(at).unwrap_or_default();
        let x = line.chars().position(|c| c == '1').unwrap_or_default();
        t.buffer()[(u16::try_from(x).unwrap_or_default(), y)].fg
    };
    assert_ne!(ink(&green), ink(&red));
}

/// Without the line asked for, nothing is drawn across.
#[test]
fn no_line_is_drawn_unless_asked_for() {
    let (send, lines) = feed_channel();
    send.send(json!({"rows": [bar("1", "2026-12-19T14:30:00", 120.0)]}));
    let mut t = app(Candles::feed(Feed::stream(lines)), 60, 14);
    assert!(frames_until(&mut t, "120"), "{}", t.screen());
    assert!(!t.screen().contains('╌'), "{}", t.screen());
}
