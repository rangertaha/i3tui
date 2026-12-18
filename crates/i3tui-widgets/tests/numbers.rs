//! The numbers that broke widgets before, thrown at every numeric widget
//! at random sizes: NaN, both infinities, the largest and smallest
//! finite values, zero and minus zero, huge counts, and empty and
//! one-value series. None may panic, and nothing drawn may read `NaN`,
//! `inf` or a minus zero.

use std::time::{Duration, Instant};

use i3tui_tiles::Theme;
use i3tui_widgets::candles::CandleChart;
use i3tui_widgets::chart::{Plot, PlotView, Series, histogram};
use i3tui_widgets::datepick::{DatePicker, DatePickerView, RangePicker, RangePickerView};
use i3tui_widgets::gauge::{Gauge, GaugeView};
use i3tui_widgets::input::{DateInput, FieldInput, NumberInput, SliderInput};
use i3tui_widgets::ladder::Ladder;
use i3tui_widgets::num;
use i3tui_widgets::progress::{Progress, ProgressBar, ProgressGroup};
use i3tui_widgets::sparks::{Sparks, SparksView, sparkline};
use i3tui_widgets::spec;
use proptest::prelude::*;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use serde_json::json;

/// The values that have broken a widget, and some plain ones.
const EDGES: &[f64] = &[
    f64::NAN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::MAX,
    -f64::MAX,
    f64::MIN_POSITIVE,
    -f64::MIN_POSITIVE,
    0.0,
    -0.0,
    -0.004,
    1e15,
    -1e300,
    0.5,
    1.0,
    42.0,
    -7.25,
    999.96,
    1_048_575.0,
];

fn value() -> impl Strategy<Value = f64> {
    prop_oneof![
        3 => proptest::sample::select(EDGES),
        1 => any::<f64>(),
        1 => -1e6..1e6_f64,
    ]
}

/// A finite value: what JSON can hold.
fn finite() -> impl Strategy<Value = f64> {
    value().prop_map(|v| if v.is_finite() { v } else { 0.0 })
}

fn series() -> impl Strategy<Value = Vec<f64>> {
    prop_oneof![
        Just(Vec::new()),
        value().prop_map(|v| vec![v]),
        proptest::collection::vec(value(), 2..40),
    ]
}

fn count() -> impl Strategy<Value = u64> {
    prop_oneof![
        Just(0),
        Just(1),
        Just(u64::MAX),
        Just(u64::MAX - 1),
        Just(1 << 53),
        any::<u64>(),
        0..1000_u64,
    ]
}

fn size() -> impl Strategy<Value = (u16, u16)> {
    let side = prop_oneof![Just(0_u16), Just(1), Just(2), 3..90_u16];
    (side.clone(), side)
}

/// What is wrong with a drawn screen's text, if anything.
fn wrong(screen: &str) -> Option<String> {
    for bad in ["NaN", "inf", "Inf"] {
        if screen.contains(bad) {
            return Some(format!("{bad} drawn"));
        }
    }
    let chars: Vec<char> = screen.chars().collect();
    for (at, c) in chars.iter().enumerate() {
        if *c != '-' || chars.get(at + 1) != Some(&'0') {
            continue;
        }
        // A date's or a range's dash comes after a digit or a letter.
        if at > 0 && chars[at - 1].is_alphanumeric() {
            continue;
        }
        let mut next = at + 1;
        while chars.get(next).is_some_and(|c| *c == '0' || *c == '.') {
            next += 1;
        }
        // Running into the row's end it is a number cut at the edge.
        let cut = chars.get(next).is_none_or(|c| *c == '\n');
        if !cut && !chars.get(next).is_some_and(char::is_ascii_digit) {
            return Some("a minus zero drawn".to_owned());
        }
    }
    None
}

fn text_of(buf: &Buffer, area: Rect) -> String {
    (area.top()..area.bottom())
        .map(|y| {
            (area.left()..area.right())
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                + "\n"
        })
        .collect()
}

/// `draw` into `size` cells inside a buffer one cell wider each way: the
/// screen checked, and the cells around it left blank.
fn drawn(size: (u16, u16), draw: impl FnOnce(Rect, &mut Buffer)) -> Result<(), TestCaseError> {
    let area = Rect::new(1, 1, size.0, size.1);
    let mut buf = Buffer::empty(Rect::new(0, 0, size.0 + 2, size.1 + 2));
    draw(area, &mut buf);
    let screen = text_of(&buf, area);
    if let Some(why) = wrong(&screen) {
        return Err(TestCaseError::fail(format!("{why}:\n{screen}")));
    }
    let all = buf.area;
    for y in all.top()..all.bottom() {
        for x in all.left()..all.right() {
            let outside = !area.contains(ratatui::layout::Position::new(x, y));
            if outside && buf[(x, y)].symbol() != " " {
                let whole = text_of(&buf, all);
                return Err(TestCaseError::fail(format!(
                    "drawn outside its area at ({x}, {y}):\n{whole}"
                )));
            }
        }
    }
    Ok(())
}

fn shown(text: &str) -> Result<(), TestCaseError> {
    if let Some(why) = wrong(text) {
        return Err(TestCaseError::fail(format!("{why}: {text:?}")));
    }
    Ok(())
}

proptest! {
    #[test]
    fn the_formatter_never_shows_a_minus_zero_or_not_a_number(v in value(), places in 0_usize..8, room in 0_usize..12, n in count()) {
        shown(&num::fixed(v, places))?;
        shown(&num::number(v, places))?;
        shown(&num::plain(v))?;
        shown(&num::compact(v, room))?;
        shown(&num::short(v, places))?;
        shown(&num::signed(v, places))?;
        shown(&num::percent(v))?;
        shown(&num::rate(v))?;
        shown(&num::size(n))?;
        let size = num::size(n);
        prop_assert!(!size.starts_with("1024"), "{size}");
        shown(&num::duration(Duration::from_secs(n)))?;
        prop_assert!(num::fraction(v, -v.abs(), v.abs()).is_finite());
        prop_assert!(num::sum(&[v, v, -v]).is_finite());
    }

    #[test]
    fn sparklines_draw_any_values(values in series(), more in series(), size in size(), width in 0_usize..50) {
        let line = sparkline(&values, width);
        prop_assert_eq!(i3tui_tiles::text::width(&line), width);
        let sparks = Sparks::new(vec![("a".to_owned(), values), ("b".to_owned(), more)]);
        let theme = Theme::default();
        drawn(size, |area, buf| SparksView::new(&sparks, &theme).render(area, buf))?;
    }

    #[test]
    fn a_gauge_draws_any_reading(v in value(), low in value(), high in value(), warn in value(), size in size()) {
        let theme = Theme::default();
        let gauge = Gauge::new("g", low, high).unit("%").warn_at(warn).at(v);
        prop_assert!((0.0..=1.0).contains(&gauge.fraction()));
        shown(&gauge.reading())?;
        drawn(size, |area, buf| GaugeView::new(&gauge, &theme).render(area, buf))?;
    }

    #[test]
    fn a_chart_draws_any_points(
        xs in series(),
        ys in series(),
        size in size(),
        moves in proptest::collection::vec(0_u8..6, 0..8),
        time in proptest::option::of(any::<i64>()),
        bars in any::<bool>(),
    ) {
        let points: Vec<(f64, f64)> = xs.iter().copied().zip(ys.iter().copied()).collect();
        let mut plot = Plot::new(vec![Series::new("s", points), Series::new("one", vec![(0.0, ys.first().copied().unwrap_or(f64::NAN))])]);
        if let Some(offset) = time {
            plot = plot.time(offset);
        }
        if bars {
            plot.toggle_look();
        }
        for step in moves {
            match step {
                0 => plot.step(1),
                1 => plot.step(-3),
                2 => plot.zoom(true),
                3 => plot.zoom(false),
                4 => plot.pan(true),
                _ => plot.pan(false),
            }
            let (from, to) = plot.window();
            prop_assert!(from.is_finite() && to.is_finite() && to > from, "{from} {to}");
        }
        let theme = Theme::default();
        drawn(size, |area, buf| PlotView::new(&plot, &theme).render(area, buf))?;
    }

    #[test]
    fn a_histogram_counts_any_values(values in series(), buckets in 0_usize..20, size in size()) {
        let counted = histogram(&values, buckets);
        let finite = values.iter().filter(|v| v.is_finite()).count();
        let total: u64 = counted.iter().map(|(_, n)| n).sum();
        prop_assert_eq!(total, finite as u64);
        for (label, _) in &counted {
            shown(label)?;
        }
        let plot = Plot::of_histogram(&values, buckets);
        let theme = Theme::default();
        drawn(size, |area, buf| PlotView::new(&plot, &theme).render(area, buf))?;
    }

    #[test]
    fn a_progress_bar_draws_any_counts(done in count(), total in proptest::option::of(count()), later in count(), size in size()) {
        let start = Instant::now();
        let mut work = Progress::new("p", total, start);
        work.set(done, start + Duration::from_millis(300));
        work.set(later, start + Duration::from_millis(900));
        let theme = Theme::default();
        let now = start + Duration::from_secs(2);
        drawn(size, |area, buf| ProgressBar::new(&work, &theme, now).render(area, buf))?;
        let group = [work.clone(), Progress::new("q", Some(0), start)];
        drawn(size, |area, buf| ProgressGroup::new(&group, &theme, now).render(area, buf))?;
    }

    #[test]
    fn candles_draw_any_prices(prices in proptest::collection::vec((finite(), finite(), finite()), 0..12), last in finite(), size in size(), decimals in 0_u64..12) {
        let candles: Vec<_> = prices
            .iter()
            .enumerate()
            .map(|(n, (a, b, volume))| {
                let (low, high) = if a <= b { (*a, *b) } else { (*b, *a) };
                json!({"time": format!("t{n}"), "open": low, "high": high, "low": low, "close": high, "volume": volume})
            })
            .collect();
        let mut chart = CandleChart::new(Theme::default());
        let _ = chart.apply(&json!({"title": "c", "decimals": decimals, "candles": candles, "last": last}));
        drawn(size, |area, buf| chart.render(area, buf))?;
    }

    #[test]
    fn a_ladder_draws_any_book(bids in proptest::collection::vec((finite(), finite()), 0..8), asks in proptest::collection::vec((finite(), finite()), 0..8), tick in finite(), last in finite(), size in size()) {
        let side = |levels: &[(f64, f64)]| levels.iter().map(|(p, s)| json!([p, s])).collect::<Vec<_>>();
        let mut ladder = Ladder::new(Theme::default());
        let _ = ladder.apply(&json!({"bids": side(&bids), "asks": side(&asks), "tick": tick, "last": last, "last_size": last}));
        drawn(size, |area, buf| ladder.render(area, buf))?;
    }

    #[test]
    fn a_slider_draws_any_range(min in value(), max in value(), step in value(), at in value(), clicks in proptest::collection::vec(0_u16..40, 0..4), size in size()) {
        let mut slider = SliderInput::new(min, max, step).at(at);
        let area = Rect::new(0, 0, size.0, 1);
        for x in clicks {
            slider.click(ratatui::layout::Position::new(x, 0), area);
            slider.key(i3tui_tiles::Chord::plain(i3tui_tiles::Key::PageUp));
        }
        prop_assert!(!slider.number().is_nan());
        let theme = Theme::default();
        drawn(size, |area, buf| {
            slider.draw(area, &theme, true, buf);
        })?;
    }

    #[test]
    fn a_number_field_says_its_range_plainly(min in value(), max in value()) {
        let field = NumberInput::new(min, max).with_text("x");
        if let Err(why) = field.value("N") {
            shown(&why)?;
        }
    }

    #[test]
    fn a_spec_draws_any_numbers(v in finite(), low in finite(), high in finite(), values in proptest::collection::vec(finite(), 0..20), size in size()) {
        let ui = json!({"rows": [
            {"gauge": v, "min": low, "max": high, "unit": "%"},
            {"progress": v},
            {"sparkline": values},
        ]});
        let theme = Theme::default();
        drawn(size, |area, buf| {
            spec::draw(&ui, area, &theme, Instant::now(), buf);
        })?;
    }

    #[test]
    fn dates_stay_in_the_years_0_to_9999(today in any::<i64>(), steps in proptest::collection::vec(any::<i64>(), 0..4), size in size()) {
        let mut picker = DatePicker::new(today);
        let mut range = RangePicker::new(today);
        for step in &steps {
            picker.step_day(*step);
            picker.step_month(*step);
            range.step_month(*step);
            range.preset(*step);
        }
        shown(&picker.text())?;
        let theme = Theme::default();
        drawn(size, |area, buf| DatePickerView::new(&picker, &theme).render(area, buf))?;
        drawn(size, |area, buf| RangePickerView::new(&range, &theme).render(area, buf))?;
        let mut input = DateInput::new(today).between(Some(today), steps.first().copied());
        for _ in &steps {
            input.key(i3tui_tiles::Chord { shift: true, ..i3tui_tiles::Chord::plain(i3tui_tiles::Key::PageUp) });
            input.key(i3tui_tiles::Chord::plain(i3tui_tiles::Key::PageDown));
        }
        drawn(size, |area, buf| {
            input.draw(area, &theme, true, buf);
        })?;
    }
}

#[test]
fn the_screen_check_finds_what_it_is_for() {
    assert!(wrong("x -0 y").is_some());
    assert!(wrong("(-0.00)").is_some());
    assert!(wrong("NaN%").is_some());
    assert!(wrong("+inf").is_some());
    assert_eq!(wrong("2026-01-05 -0.5 -10 0"), None);
}
