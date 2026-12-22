//! The status line: each bug found in it, or way it was asked to work,
//! kept with its test. `make component C=status_line` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!(
    "status_line",
    StatusLine::new().left(Segment::text("NORMAL", Tint::Text))
);

use i3tui_components::{Ground, Segment, StatusLine, Tint};
use i3tui_theme::{Role, Theme, Variant};
use ratatui_core::style::Color;

fn line() -> StatusLine {
    StatusLine::new()
        .left(Segment::text("COMMAND", Tint::Block(Variant::Primary)))
        .left(Segment::text("1>1>3", Tint::Text))
        .right(Segment::text("table", Tint::Plain))
        .right(Segment::text(
            "12:40 50%",
            Tint::Chip(Color::Rgb(200, 0, 200)),
        ))
}

/// The left's from the left edge, the right's up to the right edge.
#[test]
fn the_left_from_the_left_edge_the_right_up_to_the_right_edge() {
    let t = app(line(), 50, 1);
    let shown = t.screen();
    assert!(shown.starts_with(" COMMAND  1>1>3 "), "{shown}");
    // The screen as read has no trailing spaces.
    assert!(shown.trim_end().ends_with(" table  12:40 50%"), "{shown:?}");
}

/// Too narrow for all: the right's first segments give way, then the
/// left's last is cut short; the left's first always shows.
#[test]
fn the_right_gives_way_first_the_left_s_first_last() {
    let t = app(line(), 30, 1);
    let shown = t.screen();
    assert!(
        !shown.contains("table") && shown.contains("12:40"),
        "{shown}"
    );
    let t = app(line(), 12, 1);
    let shown = t.screen();
    assert!(
        shown.starts_with(" COMMAND ") && !shown.contains("12:40"),
        "{shown}"
    );
}

/// A chip of a colour of its own is a block of it; on a clear ground the
/// plain text is muted on the terminal's own background.
#[test]
fn a_chip_is_a_block_of_its_colour_and_a_clear_ground_is_the_terminal_s() {
    let t = app(line().ground(Ground::Clear), 50, 1);
    let buf = t.buffer();
    let at = |text: &str| {
        let row: String = (0..50).map(|x| buf[(x, 0)].symbol()).collect();
        u16::try_from(
            row[..row.find(text).unwrap_or_else(|| panic!("{text}"))]
                .chars()
                .count(),
        )
        .unwrap_or_default()
    };
    assert_eq!(buf[(at("12:40"), 0)].bg, Color::Rgb(200, 0, 200));
    let table = &buf[(at("table"), 0)];
    assert_eq!(table.bg, Color::Reset);
    assert_eq!(table.fg, Theme::default().colour(Role::Muted));
}

/// On the bar's ground every cell of the row is the bar's colour, its
/// plain text muted as on a clear ground.
#[test]
fn on_the_bar_the_whole_row_is_the_bar_s() {
    let t = app(
        StatusLine::new().left(Segment::text("x", Tint::Plain)),
        20,
        1,
    );
    let bar = Theme::default().colour(Role::Bar);
    let buf = t.buffer();
    assert!((0..20).all(|x| buf[(x, 0)].bg == bar), "{}", t.screen());
    assert_eq!(buf[(1, 0)].fg, Theme::default().colour(Role::Muted));
}
