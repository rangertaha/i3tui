//! A list's column cursor stays on a column drawn.
use i3tui_widgets::list::ListModel;

#[test]
fn the_column_stepped_to_is_always_drawn() {
    let headings: Vec<String> = (0..6).map(|n| format!("column{n}")).collect();
    let mut list = ListModel::new(headings);
    list.set_rows(vec![("1".to_owned(), vec!["x".repeat(18); 6])]);
    assert_eq!(list.fitted(50).first().map(|(column, _)| *column), Some(0));
    for _ in 0..4 {
        assert!(list.step_column(true));
    }
    let fitted = list.fitted(50);
    assert!(
        fitted
            .iter()
            .any(|(column, wide)| *column == 4 && *wide >= 18),
        "{fitted:?}"
    );
    // Back to the first: drawn from the first again.
    for _ in 0..4 {
        assert!(list.step_column(false));
    }
    assert_eq!(list.fitted(50).first().map(|(column, _)| *column), Some(0));
}
