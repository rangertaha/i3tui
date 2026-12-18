//! Stepping the chart's cursor, and counting values into buckets.
use i3tui_widgets::chart::{Plot, Series, histogram};

fn series(xs: &[f64]) -> Vec<Series> {
    vec![Series::new("s", xs.iter().map(|x| (*x, 0.0)).collect())]
}

/// A plot with its cursor on x = 2, then fed points either side of it.
fn fed() -> Plot {
    let mut plot = Plot::new(series(&[0.0, 2.0, 4.0]));
    plot.step(1);
    plot.step(1);
    assert_eq!(plot.cursor(), Some(2.0));
    plot.set_series(series(&[1.0, 3.0, 5.0]));
    plot
}

#[test]
fn a_step_from_between_points_lands_on_the_next_one() {
    let mut plot = fed();
    plot.step(1);
    assert_eq!(plot.cursor(), Some(3.0));
    let mut plot = fed();
    plot.step(-1);
    assert_eq!(plot.cursor(), Some(1.0));
}

#[test]
fn a_histogram_leaves_out_values_that_are_not_finite() {
    let counted = histogram(&[1.0, 2.0, 3.0, f64::INFINITY, f64::NAN], 2);
    let total: u64 = counted.iter().map(|(_, count)| count).sum();
    assert_eq!(total, 3);
    assert!(
        counted
            .iter()
            .all(|(label, _)| label != "NaN" && label != "inf"),
        "{counted:?}"
    );
}

#[test]
fn a_step_from_before_every_point_lands_on_the_first() {
    let mut plot = Plot::new(series(&[-2.0, 0.0]));
    plot.step(1);
    plot.set_series(series(&[1.0, 3.0]));
    plot.step(1);
    assert_eq!(plot.cursor(), Some(1.0));
}
