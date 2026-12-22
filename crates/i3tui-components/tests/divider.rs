//! The divider: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=divider` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!("divider", Divider::new().text("Section"));

use i3tui_components::{Divider, Look, TextAlign};
use i3tui_kernel::Provider;
use i3tui_theme::{Role, Theme};
use ratatui_core::style::{Color, Modifier};

/// The row `y` of the screen as drawn, trailing spaces kept.
fn row(t: &i3tui_kernel::testing::TestApp, y: u16) -> String {
    let buf = t.buffer();
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

/// Across the whole width, in the lines' colour sunk into the ground.
#[test]
fn a_line_runs_across_the_whole_width_and_sits_back() {
    let t = app(Divider::new(), 10, 1);
    assert_eq!(row(&t, 0), "─".repeat(10));
    let theme = Theme::default();
    assert_eq!(
        t.buffer()[(0, 0)].fg,
        theme.blended(theme.colour(Role::Unfocused))
    );
}

/// Words sit in the line, a space either side, at its centre by default,
/// or near its start or end.
#[test]
fn words_sit_at_the_centre_start_or_end() {
    let t = app(Divider::new().text("Logs"), 16, 1);
    assert_eq!(row(&t, 0), "───── Logs ─────");
    let t = app(Divider::new().text("Logs").align(TextAlign::Start), 16, 1);
    assert_eq!(row(&t, 0), "── Logs ────────");
    let t = app(Divider::new().text("Logs").align(TextAlign::End), 16, 1);
    assert_eq!(row(&t, 0), "──────── Logs ──");
}

/// Words longer than the line are cut, never drawn past it.
#[test]
fn long_words_are_cut_to_the_line() {
    let t = app(Divider::new().text("a very long heading"), 10, 1);
    let shown = row(&t, 0);
    assert!(shown.contains('…'), "{shown}");
    assert_eq!(shown.chars().count(), 10);
}

/// Inset leaves two cells at each end.
#[test]
fn inset_leaves_a_margin_each_end() {
    let t = app(Divider::new().inset(true), 10, 1);
    assert_eq!(row(&t, 0), format!("  {}  ", "─".repeat(6)));
}

/// Strong is a heavy line in the lines' full colour, its words bold.
#[test]
fn strong_is_heavy_and_its_words_bold() {
    let t = app(Divider::new().strong(true).text("Sum"), 11, 1);
    assert_eq!(row(&t, 0), "━━━ Sum ━━━");
    let theme = Theme::default();
    assert_eq!(t.buffer()[(0, 0)].fg, theme.colour(Role::Unfocused));
    let s = &t.buffer()[(4, 0)];
    assert_eq!(s.symbol(), "S");
    assert!(s.modifier.contains(Modifier::BOLD));
}

/// Down, a line a cell wide the whole height, its words a letter a row.
#[test]
fn a_vertical_line_runs_down_with_its_words_a_letter_a_row() {
    let t = app(Divider::vertical(), 5, 4);
    for y in 0..4 {
        assert_eq!(t.buffer()[(0, y)].symbol(), "│");
        assert_eq!(t.buffer()[(1, y)].symbol(), " ");
    }
    let t = app(Divider::vertical().text("ab").inset(true), 3, 8);
    let column: String = (0..8).map(|y| t.buffer()[(0, y)].symbol()).collect();
    assert_eq!(column, " │ ab │ ");
}

/// Without colour the line and words keep their glyphs and places.
#[test]
fn without_colour_it_keeps_its_glyphs() {
    let plain = Look {
        plain: true,
        still: true,
    };
    let t = app(
        Provider::new(plain).child(Divider::new().strong(true).text("x")),
        7,
        1,
    );
    assert_eq!(row(&t, 0), "━━ x ━━");
    assert_eq!(t.buffer()[(0, 0)].fg, Color::Reset);
}
