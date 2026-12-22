//! A series' bars: set in order, and updated as lightweight-charts does.

#[path = "support/bars.rs"]
#[allow(dead_code)]
mod bars;
use bars::{at, bars};

use i3tui_charts::{MOST_BARS, Ohlc, Series, Updated, point};

#[test]
fn set_data_puts_bars_in_time_order_and_keeps_the_last_of_a_time() {
    let mut given = bars(5);
    given.reverse();
    given.push(point(at(2), 7.0));
    let series = Series::candlestick("eth").data(&given);
    let times: Vec<_> = series.bars().iter().map(|b| b.time).collect();
    assert_eq!(times, (0..5).map(at).collect::<Vec<_>>());
    assert_eq!(series.at(at(2)).map(|b| b.close.get()), Some(7.0));
}

#[test]
fn update_replaces_the_newest_at_its_time_and_appends_after_it() {
    let mut series = Series::candlestick("eth").data(bars(3));
    let tick = Ohlc::new(at(2), 1.0, 2.0, 0.5, 1.5);
    assert_eq!(series.update(tick), Updated::Replaced);
    assert_eq!(series.bars().len(), 3);
    assert_eq!(series.bars().last(), Some(&tick));
    let next = point(at(3), 9.0);
    assert_eq!(series.update(next), Updated::Appended);
    assert_eq!(series.bars().len(), 4);
    assert_eq!(series.update(point(at(1), 5.0)), Updated::Older);
    assert_eq!(series.bars().len(), 4);
    assert_eq!(
        series.at(at(1)).map(|b| b.close.get()),
        bars(3).get(1).map(|b| b.close.get())
    );
}

#[test]
fn update_on_an_empty_series_appends() {
    let mut series = Series::candlestick("eth");
    assert_eq!(series.update(point(at(0), 1.0)), Updated::Appended);
    assert_eq!(series.bars().len(), 1);
}

#[test]
fn only_the_newest_bars_are_kept() {
    let many: Vec<Ohlc> = (0..i64::try_from(MOST_BARS).unwrap_or(0) + 5)
        .map(|i| point(at(i), 1.0))
        .collect();
    let mut series = Series::candlestick("eth").data(&many);
    assert_eq!(series.bars().len(), MOST_BARS);
    assert_eq!(series.bars().first().map(|b| b.time), Some(at(5)));
    series.update(point(at(i64::try_from(MOST_BARS).unwrap_or(0) + 5), 2.0));
    assert_eq!(series.bars().len(), MOST_BARS);
    assert_eq!(series.bars().first().map(|b| b.time), Some(at(6)));
}

#[test]
fn a_price_that_is_not_a_number_is_held_finite() {
    let bar = Ohlc::new(at(0), f64::NAN, f64::INFINITY, f64::NAN, 3.0);
    assert!(bar.open.get().is_finite() && bar.high.get().is_finite());
    let series = Series::candlestick("eth").data([bar]);
    assert!(series.bars().iter().all(|b| b.low.get().is_finite()));
}
