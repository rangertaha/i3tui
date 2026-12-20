//! The grid as it's drawn.

use i3tui_kernel::Text;
use i3tui_kernel::testing::TestApp;
use i3tui_layout::{Col, Row};

fn screen(row: Row, width: u16, height: u16) -> String {
    let mut app = TestApp::new(row.into()).size(width, height);
    app.frame();
    app.screen()
}

#[test]
fn auto_columns_that_dont_fit_wrap() {
    let word = |w: &str| Col::auto().child(Text::new(w.repeat(10)));
    let row = Row::new()
        .child(word("a"))
        .child(word("b"))
        .child(word("c"));
    let shown = screen(row, 25, 3);
    assert_eq!(shown, "aaaaaaaaaa bbbbbbbbbb\ncccccccccc\n", "{shown}");
}

#[test]
fn a_span_after_an_auto_column_that_would_run_off_wraps() {
    let row = Row::new()
        .child(Col::auto().child(Text::new("a".repeat(16))))
        .child(Col::new(6).child(Text::new("b".repeat(10))));
    let shown = screen(row, 20, 3);
    assert_eq!(shown, "aaaaaaaaaaaaaaaa\nbbbbbbbbbb\n", "{shown}");
}

#[test]
fn an_auto_column_wider_than_its_row_is_cut_to_it() {
    let row = Row::new()
        .child(Col::auto().offset(6).child(Text::new("a".repeat(30))))
        .child(Col::auto().child(Text::new("b")));
    let shown = screen(row, 20, 3);
    assert_eq!(shown, "           aaaaaaaa…\nb\n", "{shown}");
}

fn probe(_cx: &mut i3tui_kernel::Cx, text: &&'static str) -> i3tui_kernel::Element {
    Text::new(*text).into()
}

#[test]
fn a_row_at_no_width_or_one_cell_lays_out_inside_itself() {
    use i3tui_kernel::component;
    use i3tui_layout::{Align, Justify};
    let row = |justify: Justify, align: Align, gutter: u16, fill: bool| {
        let row = Row::new()
            .gutter(gutter, gutter)
            .justify(justify)
            .align(align)
            .child(
                Col::new(5)
                    .offset(3)
                    .child(component(probe, "aaaa").key("a")),
            )
            .child(
                Col::auto()
                    .offset(11)
                    .child(component(probe, "字字").key("b")),
            )
            .child(Col::fill().child(component(probe, "ccc").key("c")))
            .child(Col::new(12).child(component(probe, "d").key("d")));
        if fill { row.fill() } else { row }
    };
    for justify in [
        Justify::Start,
        Justify::End,
        Justify::Center,
        Justify::Between,
        Justify::Around,
        Justify::Evenly,
    ] {
        for align in [Align::Stretch, Align::Start, Align::Center, Align::End] {
            for gutter in [0, 1, 3, u16::MAX] {
                for fill in [false, true] {
                    for (width, height) in [(0, 0), (0, 3), (1, 0), (1, 1), (1, 5), (2, 2), (3, 1)]
                    {
                        let mut app = TestApp::new(row(justify, align, gutter, fill).into())
                            .size(width, height);
                        app.frame();
                        for (i, key) in ["a", "b", "c", "d"].into_iter().enumerate() {
                            let rect = app.rect(&format!("root/Stack/Stack[{i}]/probe#{key}"));
                            let inside = rect.area() == 0
                                || (rect.right() <= width && rect.bottom() <= height);
                            assert!(
                                inside,
                                "{key} at {rect:?} in {width}x{height}, {justify:?} {align:?} {gutter} {fill}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_row_of_auto_columns_in_an_auto_column_is_only_as_wide_as_them() {
    let inner = Row::new()
        .child(Col::auto().child(Text::new("ab")))
        .child(Col::auto().child(Text::new("cd")));
    let row = Row::new()
        .child(Col::auto().child(inner))
        .child(Col::auto().child(Text::new("ef")));
    let shown = screen(row, 20, 3);
    assert_eq!(shown, "ab cd ef\n\n", "{shown}");
}

#[test]
fn a_row_with_a_span_still_takes_all_its_given() {
    let inner = Row::new().child(Col::new(6).child(Text::new("ab")));
    let row = Row::new()
        .child(Col::auto().child(inner))
        .child(Col::auto().child(Text::new("ef")));
    let shown = screen(row, 20, 3);
    assert_eq!(shown, "ab\nef\n", "{shown}");
}
