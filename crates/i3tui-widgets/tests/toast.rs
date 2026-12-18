//! A toast of wide text cut keeps its ellipsis.
use i3tui_tiles::Theme;
use i3tui_widgets::toast::{Level, Toasts, ToastsView};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use std::time::Instant;

#[test]
fn wide_text_cut_ends_in_an_ellipsis() {
    let mut toasts = Toasts::default();
    toasts.push(
        Level::Ok,
        "日本語の文字です日本語の文字です日本語の文字です日本語の文字です",
        Instant::now(),
    );
    let theme = Theme::default();
    let area = Rect::new(0, 0, 30, 3);
    let mut buf = Buffer::empty(area);
    ToastsView::new(&toasts, &theme).render(area, &mut buf);
    let row: String = (0..30).map(|x| buf[(x, 1)].symbol().to_owned()).collect();
    assert!(row.contains('…'), "cut, and said so: {row:?}");
}
