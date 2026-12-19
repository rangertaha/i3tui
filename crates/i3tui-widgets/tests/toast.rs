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

#[test]
fn a_toast_said_again_comes_to_the_front() {
    let start = Instant::now();
    let mut toasts = Toasts::default();
    for text in ["a", "b", "c", "d"] {
        toasts.push(Level::Error, text, start);
    }
    toasts.push(Level::Error, "a", start);
    let theme = Theme::default();
    let area = Rect::new(0, 0, 50, 12);
    let mut buf = Buffer::empty(area);
    ToastsView::new(&toasts, &theme).render(area, &mut buf);
    let screen: String = (0..12)
        .map(|y| {
            (0..50)
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect::<String>()
                + "\n"
        })
        .collect();
    assert!(
        screen.contains("a ×2"),
        "the toast said again shows: {screen}"
    );
    toasts.dismiss_newest();
    let left: Vec<&str> = toasts.showing().map(|toast| toast.text.as_str()).collect();
    assert_eq!(
        left,
        ["b", "c", "d"],
        "the newest dismissed is the one said last"
    );
}

#[test]
fn emoji_with_their_selectors_cut_end_in_an_ellipsis() {
    let mut toasts = Toasts::default();
    toasts.push(Level::Ok, &"❤\u{fe0f}".repeat(30), Instant::now());
    let theme = Theme::default();
    let area = Rect::new(0, 0, 20, 3);
    let mut buf = Buffer::empty(area);
    ToastsView::new(&toasts, &theme).render(area, &mut buf);
    let row: String = (0..20).map(|x| buf[(x, 1)].symbol().to_owned()).collect();
    assert!(row.contains('…'), "cut, and said so: {row:?}");
}
