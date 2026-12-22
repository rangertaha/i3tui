//! The time scale and the price scale: fitting, log, pan and zoom.

#[path = "support/bars.rs"]
#[allow(dead_code)]
mod bars;
use bars::{at, bars, times};

use i3tui_charts::{Anchor, PriceScale, TimeScale};

#[test]
fn it_follows_the_newest_bar_at_the_right_edge() {
    let times = times(&bars(100));
    let scale = TimeScale::new();
    assert!(scale.following());
    // 40 columns, 2 a bar: 20 bars, the newest in the last slot.
    assert_eq!(scale.visible(&times, 40), 80..100);
    assert_eq!(scale.x_of(99, &times, 40), Some(39));
    assert_eq!(scale.x_of(80, &times, 40), Some(1));
    assert_eq!(scale.x_of(79, &times, 40), None);
}

#[test]
fn a_column_and_its_bar_find_each_other() {
    let times = times(&bars(100));
    let scale = TimeScale::new().spacing(3);
    for index in scale.visible(&times, 40) {
        let x = scale.x_of(index, &times, 40);
        assert_eq!(x.and_then(|x| scale.index_at(x, &times, 40)), Some(index));
    }
    assert_eq!(scale.index_at(40, &times, 40), None);
}

#[test]
fn a_new_bar_moves_the_view_only_while_it_follows() {
    let mut times = times(&bars(100));
    let following = TimeScale::new();
    let mut back = TimeScale::new();
    back.pan(-10, &times, 40);
    assert_eq!(back.anchor(), Anchor::At(at(89)));
    let (was_following, was_back) = (following.visible(&times, 40), back.visible(&times, 40));
    times.push(at(100));
    assert_eq!(
        following.visible(&times, 40),
        was_following.start + 1..was_following.end + 1
    );
    assert_eq!(back.visible(&times, 40), was_back);
}

#[test]
fn panning_stops_at_the_oldest_and_half_a_view_past_the_newest() {
    let times = times(&bars(100));
    let mut scale = TimeScale::new();
    scale.pan(-1000, &times, 40);
    assert_eq!(scale.right(&times), 0);
    assert_eq!(scale.visible(&times, 40), 0..1);
    scale.pan(2000, &times, 40);
    assert_eq!(scale.anchor(), Anchor::Newest { blank: 10 });
    assert!(scale.following());
    scale.pan(-10, &times, 40);
    assert_eq!(scale.anchor(), Anchor::Newest { blank: 0 });
    scale.oldest(&times, 40);
    assert_eq!(scale.visible(&times, 40), 0..20);
    scale.newest();
    assert_eq!(scale.visible(&times, 40), 80..100);
}

#[test]
fn zooming_keeps_the_bar_under_the_mouse_in_place() {
    let times = times(&bars(200));
    let mut scale = TimeScale::new();
    scale.pan(-50, &times, 40);
    let x = 21;
    let under = scale.index_at(x, &times, 40);
    scale.zoom(true, Some(x), &times, 40);
    assert_eq!(scale.bar_spacing(), 3);
    assert_eq!(scale.index_at(x, &times, 40), under);
    scale.zoom(false, Some(x), &times, 40);
    scale.zoom(false, Some(x), &times, 40);
    assert_eq!(scale.bar_spacing(), 1);
    assert_eq!(scale.index_at(x, &times, 40), under);
    // At the narrowest it stays.
    scale.zoom(false, Some(x), &times, 40);
    assert_eq!(scale.bar_spacing(), 1);
}

#[test]
fn zooming_from_the_keys_keeps_the_right_edge() {
    let times = times(&bars(200));
    let mut scale = TimeScale::new();
    scale.zoom(true, None, &times, 40);
    assert!(scale.following());
    assert_eq!(scale.visible(&times, 40), 187..200);
    let mut back = TimeScale::new();
    back.pan(-30, &times, 40);
    let right = back.right(&times);
    back.zoom(true, None, &times, 40);
    assert_eq!(back.right(&times), right);
}

#[test]
fn with_no_bars_nothing_is_in_view() {
    let scale = TimeScale::new();
    assert_eq!(scale.visible(&[], 40), 0..0);
    assert_eq!(scale.index_at(3, &[], 40), None);
    let mut moved = scale;
    moved.pan(-5, &[], 40);
    moved.zoom(true, Some(3), &[], 40);
    assert_eq!(moved.visible(&[], 40), 0..0);
}

#[test]
fn a_price_scale_fits_the_prices_with_room_above_and_below() {
    let scale = PriceScale::fit([100.0, 110.0, 105.0], false).unwrap_or_else(|| unreachable!());
    assert_eq!(scale.range(), (100.0, 110.0));
    // A tenth of the height free above and below.
    let top = scale.fraction(110.0);
    let bottom = scale.fraction(100.0);
    assert!((top - 0.9).abs() < 1e-9, "{top}");
    assert!((bottom - 0.1).abs() < 1e-9, "{bottom}");
    assert_eq!(scale.row(111.0, 13), 0);
    assert_eq!(scale.row(99.0, 13), 12);
    assert_eq!(scale.row(105.0, 13), 6);
    let y = scale.y(103.0, 13);
    assert!((scale.price_at(y, 13) - 103.0).abs() < 1e-9);
}

#[test]
fn a_price_scale_keeps_no_room_where_asked() {
    let scale = PriceScale::fit([0.0, 50.0], false)
        .unwrap_or_else(|| unreachable!())
        .margins(0.2, 0.0);
    assert!(scale.fraction(0.0).abs() < 1e-9);
    assert!((scale.fraction(50.0) - 0.8).abs() < 1e-9);
    // Along the bottom quarter, as volume under candles sits.
    let low = PriceScale::fit([0.0, 50.0], false)
        .unwrap_or_else(|| unreachable!())
        .margins(0.75, 0.0);
    assert!((low.fraction(50.0) - 0.25).abs() < 1e-9);
}

#[test]
fn a_log_scale_gives_equal_moves_in_percent_equal_heights() {
    let scale = PriceScale::fit([10.0, 1000.0], true).unwrap_or_else(|| unreachable!());
    assert!(scale.is_log());
    let (low, high) = scale.range();
    assert!((low - 10.0).abs() < 1e-9 && (high - 1000.0).abs() < 1e-6);
    let mid = scale.fraction(100.0);
    assert!((mid - 0.5).abs() < 1e-9, "{mid}");
    let linear = PriceScale::fit([10.0, 1000.0], false).unwrap_or_else(|| unreachable!());
    assert!(linear.fraction(100.0) < 0.2);
}

#[test]
fn a_log_scale_leaves_out_prices_at_or_below_zero() {
    let scale = PriceScale::fit([-5.0, 0.0, 10.0, 20.0], true).unwrap_or_else(|| unreachable!());
    assert!(scale.is_log());
    assert!((scale.range().0 - 10.0).abs() < 1e-9);
    // None above zero: linear.
    let scale = PriceScale::fit([-5.0, 0.0], true).unwrap_or_else(|| unreachable!());
    assert!(!scale.is_log());
}

#[test]
fn one_price_sits_in_the_middle_and_no_price_fits_nothing() {
    let scale = PriceScale::fit([42.0], false).unwrap_or_else(|| unreachable!());
    assert!((scale.fraction(42.0) - 0.5).abs() < 1e-9);
    assert!(PriceScale::fit([], false).is_none());
    assert!(PriceScale::fit([f64::NAN, f64::INFINITY], false).is_none());
}

#[test]
fn linear_labels_are_round_prices_on_their_own_rows() {
    let scale = PriceScale::fit([96.0, 112.0], false).unwrap_or_else(|| unreachable!());
    let (ticks, step) = scale.ticks(13);
    let step = step.unwrap_or_default();
    assert!(step > 0.0);
    assert!(ticks.len() >= 3, "{ticks:?}");
    assert!(ticks.windows(2).all(|w| w[0].0 < w[1].0));
    for (row, price) in &ticks {
        assert!(
            ((price / step).round() * step - price).abs() < 1e-9,
            "{price} on {step}"
        );
        assert_eq!(scale.row(*price, 13), *row);
    }
    let (_, log_step) = PriceScale::fit([10.0, 100.0], true)
        .unwrap_or_else(|| unreachable!())
        .ticks(13);
    assert!(log_step.is_none());
}
