//! A countdown as drawn.
use std::time::{Duration, Instant};

use i3tui_tiles::Theme;
use i3tui_widgets::timer::{Timer, TimerView};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// The time as text: too little room for segments.
fn text(timer: &Timer, now: Instant, tenths: bool) -> String {
    let theme = Theme::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 2));
    TimerView::new(timer, &theme, now)
        .tenths(tenths)
        .render(buf.area, &mut buf);
    (0..30)
        .map(|x| buf[(x, 0)].symbol())
        .collect::<String>()
        .trim()
        .to_owned()
}

#[test]
fn a_countdown_shows_zero_only_once_it_gets_there() {
    let start = Instant::now();
    let timer = Timer::countdown(Duration::from_secs(30), start);
    let at = |ms: u64| start + Duration::from_millis(ms);
    assert_eq!(text(&timer, at(0), false), "00:00:30");
    assert_eq!(
        text(&timer, at(500), false),
        "00:00:30",
        "a whole second to go"
    );
    assert_eq!(text(&timer, at(29_500), false), "00:00:01");
    assert_eq!(text(&timer, at(30_000), false), "00:00:00");
    assert_eq!(text(&timer, at(29_950), true), "00:00:00.1");
}

#[test]
fn a_stopwatch_shows_only_whole_seconds_gone() {
    let start = Instant::now();
    let timer = Timer::stopwatch(start);
    assert_eq!(
        text(&timer, start + Duration::from_millis(1_900), false),
        "00:00:01"
    );
}
