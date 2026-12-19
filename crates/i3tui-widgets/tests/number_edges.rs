//! Numbers at their edges, each a bug that was drawn, printed or that
//! panicked before the widgets took their numbers through `num`.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use i3tui_tiles::Theme;
use i3tui_widgets::candles::CandleChart;
use i3tui_widgets::chart::{Plot, PlotView, Series};
use i3tui_widgets::datepick::{DatePicker, RangePicker};
use i3tui_widgets::gauge::Gauge;
use i3tui_widgets::input::{DateInput, FieldInput, NumberInput, SliderInput};
use i3tui_widgets::ladder::Ladder;
use i3tui_widgets::preview::size_text;
use i3tui_widgets::sparks::{Sparks, SparksView};
use i3tui_widgets::table::model::shown;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use serde_json::json;

fn screen(buf: &Buffer) -> String {
    let area = buf.area;
    (area.top()..area.bottom())
        .map(|y| {
            (area.left()..area.right())
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                + "\n"
        })
        .collect()
}

#[test]
fn a_sparkline_s_total_leaves_out_a_nan() {
    let sparks = Sparks::new(vec![("cpu".to_owned(), vec![1.0, f64::NAN, 2.0])]);
    let theme = Theme::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 1));
    SparksView::new(&sparks, &theme).render(buf.area, &mut buf);
    let line = screen(&buf);
    assert!(!line.contains("NaN"), "{line}");
    assert!(
        line.trim_end().ends_with('3'),
        "the total of the numbers: {line}"
    );
}

#[test]
fn a_gauge_reading_that_is_no_number_is_a_gap() {
    let gauge = Gauge::new("load", 0.0, 1.0).unit("%").at(f64::NAN);
    assert_eq!(gauge.reading(), "—%");
}

#[test]
fn a_line_across_most_of_an_f64_is_drawn_and_does_not_hang() {
    let (done, finished) = mpsc::channel();
    std::thread::spawn(move || {
        let plot = Plot::new(vec![Series::new(
            "wide",
            vec![(-f64::MAX, -f64::MAX), (0.0, 1.0), (f64::MAX, f64::MAX)],
        )]);
        let theme = Theme::default();
        let mut buf = Buffer::empty(Rect::new(0, 0, 45, 20));
        PlotView::new(&plot, &theme).render(buf.area, &mut buf);
        let _ = done.send(screen(&buf));
    });
    let Ok(drawn) = finished.recv_timeout(Duration::from_secs(20)) else {
        panic!("not drawn in time");
    };
    assert!(!drawn.contains("NaN") && !drawn.contains("inf"), "{drawn}");
}

#[test]
fn a_cursor_on_a_gap_reads_a_dash() {
    let mut plot = Plot::new(vec![Series::new("s", vec![(0.0, f64::NAN), (1.0, 2.0)])]);
    plot.step(1);
    assert_eq!(plot.values_at_cursor(), [("s".to_owned(), None)]);
    let theme = Theme::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));
    PlotView::new(&plot, &theme).render(buf.area, &mut buf);
    let drawn = screen(&buf);
    assert!(drawn.contains("s —") && !drawn.contains("NaN"), "{drawn}");
}

#[test]
fn a_time_axis_far_out_does_not_overflow() {
    let plot = Plot::new(vec![Series::new("t", vec![(0.0, 1.0)])]).time(i64::MAX);
    let _ = plot.x_text(1e300);
    let _ = plot.x_text(-1e300);
}

#[test]
fn a_window_panned_and_zoomed_out_past_an_f64_stays_finite() {
    let mut plot = Plot::new(vec![Series::new(
        "s",
        vec![(-f64::MAX, 0.0), (f64::MAX, 1.0)],
    )]);
    for _ in 0..50 {
        plot.pan(true);
        plot.zoom(false);
    }
    let (from, to) = plot.window();
    assert!(
        from.is_finite() && to.is_finite() && to > from,
        "{from} {to}"
    );
    let mut one = Plot::new(vec![Series::new("s", vec![(f64::MAX, 0.0)])]);
    one.zoom(true);
    let (from, to) = one.window();
    assert!(
        from.is_finite() && to.is_finite() && to > from,
        "{from} {to}"
    );
}

#[test]
fn a_histogram_s_labels_are_not_cut_to_a_minus_zero() {
    let plot = Plot::of_histogram(&[-7.25, 0.0], 14);
    let theme = Theme::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 42, 4));
    PlotView::new(&plot, &theme).render(buf.area, &mut buf);
    let drawn = screen(&buf);
    assert!(!drawn.contains("-0 "), "{drawn}");
}

#[test]
fn a_candle_s_change_near_nothing_has_no_sign_and_a_huge_one_no_infinity() {
    let mut chart = CandleChart::new(Theme::default());
    let candles = json!({"decimals": 2, "candles": [
        {"time": "a", "open": 100_000, "high": 100_000, "low": 99999.999, "close": 99999.999, "volume": 1},
    ]});
    assert_eq!(chart.apply(&candles), Ok(()));
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 8));
    chart.render(buf.area, &mut buf);
    let drawn = screen(&buf);
    assert!(drawn.contains("+0.00%"), "{drawn}");
    let mut chart = CandleChart::new(Theme::default());
    let candles = json!({"candles": [
        {"time": "b", "open": 1e-300, "high": 1e300, "low": 1e-300, "close": 1e300, "volume": 1},
    ]});
    assert_eq!(chart.apply(&candles), Ok(()));
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 8));
    chart.render(buf.area, &mut buf);
    let drawn = screen(&buf);
    assert!(!drawn.contains("inf"), "{drawn}");
}

#[test]
fn candles_across_most_of_an_f64_draw_numbers_on_their_axis() {
    let mut chart = CandleChart::new(Theme::default());
    let candles = json!({"candles": [
        {"time": "a", "open": -1e308, "high": 1e308, "low": -1.7e308, "close": 1e308, "volume": 1},
    ]});
    assert_eq!(chart.apply(&candles), Ok(()));
    let mut buf = Buffer::empty(Rect::new(0, 0, 60, 12));
    chart.render(buf.area, &mut buf);
    let drawn = screen(&buf);
    assert!(!drawn.contains("NaN") && !drawn.contains("inf"), "{drawn}");
}

#[test]
fn a_volume_that_rounds_to_a_thousand_k_is_a_million() {
    let mut chart = CandleChart::new(Theme::default());
    let candles = json!({"candles": [
        {"time": "a", "open": 1, "high": 1, "low": 1, "close": 1, "volume": 999_960},
    ]});
    assert_eq!(chart.apply(&candles), Ok(()));
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 8));
    chart.render(buf.area, &mut buf);
    let drawn = screen(&buf);
    assert!(drawn.contains("V 1.0M"), "{drawn}");
}

#[test]
fn a_ladder_size_that_rounds_to_a_thousand_k_is_a_million() {
    let mut ladder = Ladder::new(Theme::default());
    let book = json!({"bids": [[10.0, 999_600.0]], "asks": [[11.0, 1.0]]});
    assert_eq!(ladder.apply(&book), Ok(()));
    let text = ladder.as_text();
    assert!(text.contains("1.0M") && !text.contains("1000k"), "{text}");
}

#[test]
fn a_ladder_s_tiny_tick_shows_no_more_than_ten_places() {
    let mut ladder = Ladder::new(Theme::default());
    let book = json!({"bids": [[1.0, 1.0]], "tick": 1e-30});
    assert_eq!(ladder.apply(&book), Ok(()));
    let text = ladder.as_text();
    assert!(text.contains("\t1.0000000000\t"), "{text}");
}

#[test]
fn a_slider_from_minus_zero_reads_zero_and_its_number_is_never_cut() {
    let theme = Theme::default();
    let slider = SliderInput::new(-0.0, 10.0, 1.0);
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 1));
    slider.draw(buf.area, &theme, false, &mut buf);
    let line = screen(&buf);
    assert!(!line.contains("-0"), "{line}");
    let slider = SliderInput::new(-0.004, 0.0, 0.0).at(-0.00004);
    let mut buf = Buffer::empty(Rect::new(0, 0, 30, 1));
    slider.draw(buf.area, &theme, false, &mut buf);
    let line = screen(&buf);
    assert!(!line.contains("-0.000"), "cut to a wrong number: {line}");
    let slider = SliderInput::new(f64::NAN, 1.0, 0.5);
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 1));
    slider.draw(buf.area, &theme, false, &mut buf);
    assert!(!screen(&buf).contains("NaN"));
}

#[test]
fn a_number_field_s_range_is_said_without_a_minus_zero() {
    let field = NumberInput::new(-0.0, 9.0).with_text("12");
    assert_eq!(field.value("Qty"), Err("Qty is from 0 to 9".to_owned()));
}

#[test]
fn a_size_past_a_gibibyte_takes_its_own_unit() {
    assert_eq!(size_text(1 << 40), "1.0 TiB");
    assert_eq!(size_text((1 << 40) - 1), "1.0 TiB");
    assert_eq!(size_text(u64::MAX), "16.0 EiB");
}

#[test]
fn a_picker_s_today_far_outside_the_years_is_held_to_them() {
    let picker = DatePicker::new(i64::MAX);
    assert_eq!(picker.text(), "9999-12-31");
    let _ = picker.time();
    let mut range = RangePicker::new(i64::MIN);
    range.preset(i64::MAX);
    range.step_month(i64::MAX);
    let days = range.days();
    assert!(days.is_some_and(|(from, until)| from == until), "{days:?}");
    let mut picker = DatePicker::new(0).with_time(0);
    picker.step_time(i64::MAX);
}

#[test]
fn a_date_field_held_past_the_years_steps_and_says_why_in_them() {
    let mut input = DateInput::new(i64::MAX).between(Some(i64::MIN), Some(i64::MAX));
    input.key(i3tui_tiles::Chord::plain(i3tui_tiles::Key::PageUp));
    assert!(input.value("Day").is_ok());
    let input = DateInput::new(0)
        .between(Some(i64::MAX), None)
        .with_text("2000-01-01");
    assert_eq!(
        input.value("Day"),
        Err("Day is from 9999-12-31 to …".to_owned())
    );
}

#[test]
fn a_table_cell_of_minus_zero_has_no_sign() {
    let Ok(value) = serde_json::from_str::<serde_json::Value>("-0.0") else {
        panic!("JSON");
    };
    assert_eq!(shown(Some(&value)), "0.0");
}

#[test]
fn a_progress_bar_s_time_left_past_a_day_reads_in_days() {
    let start = Instant::now();
    let mut work = i3tui_widgets::progress::Progress::new("w", Some(1_000_000), start);
    work.set(1, start + Duration::from_secs(1));
    let theme = Theme::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, 80, 1));
    i3tui_widgets::progress::ProgressBar::new(&work, &theme, start).render(buf.area, &mut buf);
    let line = screen(&buf);
    assert!(line.contains("11d 13h left"), "{line}");
}
