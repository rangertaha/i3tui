//! Sparklines sorted with a NaN among the totals.
use i3tui_widgets::sparks::Sparks;

#[test]
fn a_nan_total_never_panics_the_sort() {
    // Fifty series, every third a NaN (a rate of 0 / 0): the comparator
    // calls NaN equal to everything, not a total order, and the standard
    // sort panics on it.
    let series: Vec<(String, Vec<f64>)> = (0..50)
        .map(|i| {
            let value = if i % 3 == 0 {
                f64::NAN
            } else {
                f64::from((i * 7919) % 101)
            };
            (format!("s{i}"), vec![value])
        })
        .collect();
    let sparks = std::panic::catch_unwind(|| Sparks::new(series));
    assert!(sparks.is_ok(), "Sparks::new panicked");
}
