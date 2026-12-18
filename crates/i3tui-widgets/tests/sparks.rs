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

#[test]
fn a_total_too_long_for_its_column_is_shortened_not_cut() {
    use i3tui_tiles::Theme;
    use i3tui_widgets::sparks::SparksView;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::widgets::Widget;

    let sparks = Sparks::new(vec![
        ("net".to_owned(), vec![1e8, 23_456_789.0]),
        ("loss".to_owned(), vec![-12_345_678.0]),
        ("disk".to_owned(), vec![42.0]),
    ]);
    let theme = Theme::default();
    let area = Rect::new(0, 0, 40, 3);
    let mut buf = Buffer::empty(area);
    SparksView::new(&sparks, &theme).render(area, &mut buf);
    let row = |y: u16| -> String {
        (0..40)
            .map(|x| buf[(x, y)].symbol())
            .collect::<String>()
            .trim_end()
            .to_owned()
    };
    assert!(row(0).ends_with(" 123.5M"), "{}", row(0));
    assert!(row(1).ends_with(" 42"), "{}", row(1));
    assert!(row(2).ends_with(" -12.3M"), "{}", row(2));
}

#[test]
fn an_infinite_value_is_a_full_bar_and_the_rest_scale_to_the_finite_highest() {
    use i3tui_widgets::sparks::sparkline;

    assert_eq!(sparkline(&[1.0, f64::INFINITY], 2), "██");
    assert_eq!(sparkline(&[2.0, 4.0, f64::INFINITY], 3), "▅██");
    assert_eq!(sparkline(&[f64::INFINITY], 1), "█");
    // A NaN or a minus infinity is drawn like a nought: blank.
    assert_eq!(sparkline(&[f64::NAN, 1.0, f64::NEG_INFINITY], 3), " █ ");
}
