//! Text in the reader: tabs, and lists inside quotes.
use i3tui_tiles::Theme;
use i3tui_widgets::textview::{Document, Reader, ReaderView};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::widgets::Widget;

#[test]
fn search_mark_lands_on_the_match_after_a_tab() {
    let mut reader = Reader::new(Document::plain("\tfoo bar"));
    assert!(reader.search("foo"));
    let theme = Theme::default();
    let area = Rect::new(0, 0, 20, 1);
    let mut buf = Buffer::empty(area);
    ReaderView::new(&reader, &theme).render(area, &mut buf);
    let marked: String = (0..20)
        .filter(|x| buf[(*x, 0)].modifier.contains(Modifier::REVERSED))
        .map(|x| buf[(x, 0)].symbol().to_owned())
        .collect();
    assert_eq!(
        marked, "foo",
        "the mark is on the cells drawn for the match"
    );
}

#[test]
fn a_span_after_a_tab_starts_where_the_last_one_ended() {
    // Spans drawn one after another: the second starts right after the
    // first's cells as drawn, no stale cell between.
    let doc = Document {
        lines: vec![i3tui_widgets::textview::Line {
            spans: vec![
                ("a\tb".to_owned(), i3tui_widgets::textview::Role::Plain),
                ("c".to_owned(), i3tui_widgets::textview::Role::Code),
            ],
        }],
    };
    let reader = Reader::new(doc);
    let theme = Theme::default();
    let area = Rect::new(0, 0, 10, 1);
    let mut buf = Buffer::empty(area);
    for x in 0..10 {
        buf[(x, 0)].set_symbol("#");
    }
    ReaderView::new(&reader, &theme).render(area, &mut buf);
    let row: String = (0..10).map(|x| buf[(x, 0)].symbol().to_owned()).collect();
    assert!(!row[..4].contains('#'), "a cell left from before: {row:?}");
}

#[test]
fn a_list_in_a_quote_keeps_the_quote_s_bar() {
    let doc = Document::markdown("> said:\n>\n> - one\n> - two\n");
    let lines: Vec<String> = doc
        .lines
        .iter()
        .map(i3tui_widgets::textview::Line::text)
        .collect();
    let items: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("one") || line.contains("two"))
        .collect();
    assert_eq!(items.len(), 2, "{lines:?}");
    assert!(
        items.iter().all(|line| line.starts_with("│ ")),
        "each quoted line has the bar: {lines:?}"
    );
}

#[test]
fn a_wider_reader_still_shows_the_line_it_was_scrolled_into() {
    let mut reader = Reader::new(Document::plain("aa bb cc dd ee ff\nlast\nthird"));
    let theme = Theme::default();
    let narrow = Rect::new(0, 0, 6, 2);
    ReaderView::new(&reader, &theme).render(narrow, &mut Buffer::empty(narrow));
    reader.scroll(1);
    reader.scroll(1);
    let wide = Rect::new(0, 0, 40, 3);
    let mut buf = Buffer::empty(wide);
    ReaderView::new(&reader, &theme).render(wide, &mut buf);
    let top: String = (0..40).map(|x| buf[(x, 0)].symbol().to_owned()).collect();
    assert_eq!(top.trim_end(), "aa bb cc dd ee ff");
    reader.scroll(1);
    let mut buf = Buffer::empty(wide);
    ReaderView::new(&reader, &theme).render(wide, &mut buf);
    let top: String = (0..40).map(|x| buf[(x, 0)].symbol().to_owned()).collect();
    assert_eq!(top.trim_end(), "last", "one row down from there");
}
