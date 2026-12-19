//! Progress as a gauge: a reading against its range, its bar to the
//! eighth of a cell, coloured by where it stands.

use i3tui_components::{Gauge, Look, Progress};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Provider};
use i3tui_theme::{Role, Theme};

fn disk(value: f64) -> Gauge {
    Gauge::new("disk", 0.0, 100.0)
        .unit("%")
        .warn_at(80.0)
        .danger_at(95.0)
        .at(value)
}

fn app(root: impl Into<Element>, width: u16, height: u16) -> TestApp {
    TestApp::new(root.into()).size(width, height)
}

#[test]
fn on_one_line_the_label_the_bar_and_the_reading() {
    let t = app(Progress::gauge(disk(50.0)), 20, 1);
    let line = t.screen();
    assert!(line.starts_with("disk █"), "{line}");
    assert!(line.trim_end().ends_with(" 50%"), "{line}");
    assert!(line.contains('░'), "the rest is track: {line}");
}

#[test]
fn the_reading_takes_the_colour_of_where_it_stands() {
    let theme = Theme::default();
    for (value, role) in [
        (50.0, Role::Ok),
        (85.0, Role::Warning),
        (97.0, Role::Danger),
    ] {
        let mut t = app(Progress::gauge(disk(value)), 20, 1);
        t.frame();
        let buf = t.buffer();
        let x = (0..20).rev().find(|x| buf[(*x, 0)].symbol() == "%");
        let x = x.unwrap_or_else(|| panic!("a reading: {}", t.screen()));
        assert_eq!(buf[(x, 0)].fg, theme.colour(role), "{value}");
    }
}

#[test]
fn tall_puts_the_label_and_reading_over_the_bar() {
    let t = app(Progress::gauge(disk(97.0)).tall(true), 20, 2);
    let screen = t.screen();
    let lines: Vec<&str> = screen.lines().collect();
    assert!(
        lines[0].starts_with("disk") && lines[0].ends_with("97%"),
        "{screen}"
    );
    assert!(lines[1].starts_with("███"), "{screen}");
}

#[test]
fn without_colour_a_warning_says_so() {
    let look = Look {
        plain: true,
        still: true,
    };
    let t = app(
        Provider::new(look).child(Progress::gauge(disk(85.0))),
        30,
        1,
    );
    assert!(t.screen().contains("85% WARNING"), "{}", t.screen());
}
