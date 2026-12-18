//! A spec's parts as described.
use std::time::Instant;

use i3tui_tiles::Theme;
use i3tui_widgets::spec;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use serde_json::{Value, json};

fn drawn(ui: &Value) -> (Vec<String>, spec::Drawn) {
    let area = Rect::new(0, 0, 30, 5);
    let mut buf = Buffer::empty(area);
    let drawn = spec::draw(ui, area, &Theme::default(), Instant::now(), &mut buf);
    let lines = (0..5)
        .map(|y| (0..30).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect();
    (lines, drawn)
}

#[test]
fn a_list_with_its_selection_past_its_end_still_shows() {
    let (lines, drawn) = drawn(&json!({"list": ["a", "b", "c"], "selected": 10}));
    assert!(lines[0].starts_with('a'), "{lines:?}");
    assert!(lines[2].starts_with('c'), "{lines:?}");
    let Some(hit) = drawn.at(Position::new(0, 1)) else {
        panic!("line b answers a click");
    };
    assert_eq!(hit.value, json!(1));
}

#[test]
fn a_button_s_label_that_is_no_string_keeps_its_place() {
    let (lines, drawn) = drawn(&json!({"buttons": [1, "OK", "Cancel"], "chosen": 1}));
    assert!(lines[0].starts_with("[ 1 ] [ OK ] [ Cancel ]"), "{lines:?}");
    let Some(hit) = drawn.at(Position::new(7, 0)) else {
        panic!("OK answers a click");
    };
    assert_eq!(hit.value, json!("OK"));
}
