//! Bugs found in the components, each kept with the test that showed it.

use std::io::Cursor;
use std::time::Duration;

use i3tui_components::{Look, Notifications};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Provider};
use i3tui_theme::Theme;

fn app(root: impl Into<Element>, width: u16, height: u16) -> TestApp {
    let look = Look {
        plain: false,
        still: true,
    };
    let root: Element = Provider::new(Theme::default())
        .child(Provider::new(look).child(root.into()))
        .into();
    TestApp::new(root).size(width, height)
}

/// Draws frames until the screen holds `text`, for what a feed's thread
/// brings. False when it never does.
fn frames_until(t: &mut TestApp, text: &str) -> bool {
    for _ in 0..400 {
        t.frame();
        if t.screen().contains(text) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

#[test]
fn the_unread_badge_counts_what_the_feed_brought() {
    let lines = "{\"notify\": {\"level\": \"warn\", \"source\": \"disk\", \"text\": \"a\"}}\n\
                 {\"notify\": {\"level\": \"error\", \"source\": \"build\", \"text\": \"b\"}}\n";
    let root = Notifications::new()
        .json_lines(Cursor::new(lines.as_bytes().to_vec()))
        .around(Notifications::badge());
    let mut t = app(root, 20, 1);
    assert!(frames_until(&mut t, "2"), "the badge says {:?}", t.screen());
}

fn noon() -> chrono::NaiveDateTime {
    chrono::NaiveDate::from_ymd_opt(2026, 12, 19)
        .and_then(|d| d.and_hms_opt(12, 0, 0))
        .unwrap_or_default()
}

#[test]
fn candles_of_a_huge_price_draw_their_axis() {
    use i3tui_components::{Candles, Ohlc};
    let bars = [Ohlc::new(noon(), 1e300, 1e300, 1e300, 1e300)];
    let t = app(Candles::new(bars), 60, 12);
    assert!(t.screen().contains('┤'), "{}", t.screen());
}

#[test]
fn a_chart_from_the_start_of_time_to_its_end_draws() {
    use chrono::NaiveDateTime;
    use i3tui_components::{Chart, Series};
    let points = [(NaiveDateTime::MIN, 1.0), (NaiveDateTime::MAX, 2.0)];
    let mut t = app(Chart::new().series(Series::new("a", points)), 80, 20);
    for key in ['-', '-', 'H', 'L', '+'] {
        t.press(i3tui_kernel::KeyCode::Char(key));
    }
    assert!(t.screen().contains('┤'), "{}", t.screen());
}

/// `.on::<E>()` on the element a component gives catches what it emits,
/// as each component's page shows. Events start at the emitter's parent,
/// so the component sits one container below the element you get.
#[test]
fn a_components_own_element_catches_its_events() {
    use std::cell::Cell;
    use std::rc::Rc;

    use i3tui_components::Timer;
    use i3tui_components::timer::TimerZero;
    use i3tui_kernel::Handled;

    let heard = Rc::new(Cell::new(false));
    let caught = Rc::clone(&heard);
    let root = Element::from(Timer::down(Duration::from_secs(1))).on::<TimerZero>(move |_| {
        caught.set(true);
        Handled::Yes
    });
    let mut t = app(root, 30, 6);
    for _ in 0..4 {
        t.advance(Duration::from_millis(600));
    }
    assert!(heard.get(), "TimerZero never reached the Timer's element");
}

/// A Terminal with no room, in a tab not shown or a split shut, keeps its
/// size: the program isn't told it's one column wide, so what it prints
/// doesn't wrap.
#[cfg(all(unix, feature = "terminal"))]
#[test]
fn a_terminal_with_no_room_keeps_its_size() {
    use i3tui_components::Terminal;
    use i3tui_kernel::testing::Step;

    let term = Terminal::command("/bin/sh", ["-c", "sleep 0.5; stty size; sleep 5"]);
    let mut t = app(term, 40, 12);
    t.apply(Step::Resize(0, 0));
    for _ in 0..100 {
        t.frame();
        std::thread::sleep(Duration::from_millis(10));
    }
    t.apply(Step::Resize(40, 12));
    let said = frames_until(&mut t, " 38");
    assert!(said, "the program saw another size:\n{}", t.screen());
}

/// The symbol the ticket below is for, for the test that changes it.
static TICKET_SYMBOL: std::sync::Mutex<&str> = std::sync::Mutex::new("AAPL");

/// A ticket moved to another symbol drops the old one's price and takes
/// the new one's last.
#[test]
fn a_ticket_on_a_new_symbol_takes_its_price() {
    use i3tui_components::{Feed, OrderTicket};
    use i3tui_kernel::{Cx, component};
    use serde_json::json;

    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn ticket(cx: &mut Cx, (): &()) -> Element {
        let _ = cx.use_tick(Duration::from_millis(5));
        let symbol = *TICKET_SYMBOL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let quotes = cx.use_memo((), || {
            Feed::rows([
                json!({"key": "AAPL", "bid": 188.76, "ask": 188.78, "last": 188.77}),
                json!({"key": "MSFT", "bid": 411.17, "ask": 411.19, "last": 411.18}),
            ])
        });
        OrderTicket::new(symbol).quote(quotes).into()
    }

    let mut t = app(component(ticket, ()), 60, 20);
    t.advance(Duration::from_millis(10));
    assert!(t.screen().contains("188.77"), "{}", t.screen());
    *TICKET_SYMBOL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = "MSFT";
    t.advance(Duration::from_millis(10));
    t.advance(Duration::from_millis(10));
    let screen = t.screen();
    assert!(
        screen.contains("411.18") && !screen.contains("188.7"),
        "{screen}"
    );
    assert!(screen.contains("MSFT order"), "{screen}");
}

/// A file the built-in editor couldn't read is never saved over: what it
/// holds isn't the file.
#[test]
fn the_editor_never_saves_over_a_file_it_couldnt_read() {
    use i3tui_components::Editor;
    use i3tui_kernel::{KeyCode, Mods};

    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let path = dir.path().join("latin.txt");
    std::fs::write(&path, b"caf\xe9\n").unwrap_or_else(|e| panic!("{e}"));
    let mut t = app(Editor::builtin(&path), 60, 10);
    assert!(
        frames_until(&mut t, "UTF-8") || frames_until(&mut t, "stream"),
        "{}",
        t.screen()
    );
    t.press(KeyCode::Tab);
    t.type_text("ix");
    t.press_with(KeyCode::Char('s'), Mods::CTRL);
    let kept = std::fs::read(&path).unwrap_or_default();
    assert_eq!(kept, b"caf\xe9\n");
}

/// A line that isn't UTF-8 doesn't end a log read from a reader.
#[test]
fn a_log_reads_on_past_a_line_that_isnt_utf8() {
    use i3tui_components::LogView;
    let bytes = b"first\ncaf\xe9\nlast line\n".to_vec();
    let mut t = app(LogView::reader(Cursor::new(bytes)), 60, 10);
    assert!(frames_until(&mut t, "last line"), "{}", t.screen());
}

/// Files past what a diff reads are refused, not cut, as cut they would
/// say there are no changes when the change is past the cut.
#[test]
fn a_diff_of_files_too_big_says_so() {
    use i3tui_components::Diff;
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let (a, b) = (dir.path().join("a.txt"), dir.path().join("b.txt"));
    let mut text = "line\n".repeat(17 << 18).into_bytes();
    std::fs::write(&a, &text).unwrap_or_else(|e| panic!("{e}"));
    text.extend_from_slice(b"one more\n");
    std::fs::write(&b, &text).unwrap_or_else(|e| panic!("{e}"));
    let mut t = app(Diff::files(&a, &b), 80, 10);
    assert!(frames_until(&mut t, "too big"), "{}", t.screen());
}

/// A graph with a loop in it lays out once and draws.
#[test]
fn a_graph_with_a_loop_draws() {
    use i3tui_components::Graph;
    use i3tui_components::graph::State;
    let g = Graph::new()
        .node("a", "a", State::Run)
        .node("b", "b", State::Run)
        .node("c", "c", State::Run)
        .edge("a", "b")
        .edge("b", "c")
        .edge("c", "a");
    let t = app(g, 60, 12);
    assert!(t.screen().contains('b'), "{}", t.screen());
}

/// A board scrolled to show a column takes the scroll back once it's
/// wide enough for every column, so a resize there and back is the same.
#[test]
fn a_board_shows_every_column_again_when_it_fits() {
    use i3tui_components::Kanban;
    use i3tui_components::kanban::{Card, Column};
    use i3tui_kernel::testing::Step;
    let board = Kanban::new()
        .column(Column::new("a", "TODO"))
        .column(Column::new("b", "DOING"))
        .column(Column::new("c", "DONE"))
        .cards([
            Card::new("c0", "x").column("c"),
            Card::new("c1", "y").column("c"),
        ]);
    let mut t = app(board, 117, 15);
    t.click(80, 2);
    let before = t.screen();
    t.apply(Step::Resize(60, 15));
    t.apply(Step::Resize(117, 15));
    assert_eq!(t.screen(), before);
}

#[test]
fn a_chart_of_a_huge_value_draws_its_axis() {
    use i3tui_components::{Chart, Series};
    let points = [
        (noon(), 1e300),
        (noon() + chrono::TimeDelta::minutes(1), 1e300),
    ];
    let t = app(Chart::new().series(Series::new("a", points)), 60, 12);
    assert!(t.screen().contains('┤'), "{}", t.screen());
}

/// A sparkline's last value with too little room shows `…`, never a cut
/// number that reads as another.
#[test]
fn a_spark_value_is_never_cut_into_another_number() {
    use i3tui_components::Sparks;
    for w in 1..12 {
        let t = app(Sparks::new([1.0, -0.1]).last_value(true), w, 1);
        let screen = t.screen();
        assert!(
            !screen.contains("-0.") || screen.contains("-0.1"),
            "{w}: {screen:?}"
        );
    }
}

/// A heatmap made wide and narrow again shows the weeks it showed.
#[test]
fn a_heatmap_scrolls_back_after_a_resize() {
    use i3tui_components::Heatmap;
    use i3tui_kernel::testing::Step;
    let mut t = app(Heatmap::days([]), 76, 6);
    t.click(10, 2);
    let before = t.screen();
    t.apply(Step::Resize(140, 6));
    t.apply(Step::Resize(76, 6));
    assert_eq!(t.screen(), before);
}

/// A Markdown reader scrolled to its end, made big enough for it all and
/// small again, is at its end again.
#[test]
fn a_reader_scrolls_back_after_a_resize() {
    use i3tui_components::Markdown;
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let text = (0..30).fold(String::new(), |all, i| {
        all + "line " + &i.to_string() + "\n\n"
    });
    let mut t = app(Markdown::new(text), 30, 8);
    t.press(KeyCode::Tab);
    t.press(KeyCode::End);
    let before = t.screen();
    t.apply(Step::Resize(30, 80));
    t.apply(Step::Resize(30, 8));
    assert_eq!(t.screen(), before);
}

/// A table on its headings, made too short for them and tall again, is
/// still on its headings.
#[test]
fn a_table_stays_on_its_headings_through_a_resize() {
    use i3tui_components::{Column, Table};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    use serde_json::json;
    let rows = [
        json!({"key": "a", "name": "a"}),
        json!({"key": "b", "name": "b"}),
    ];
    let mut t = app(Table::new([Column::new("name")]).rows(rows), 30, 8);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Up);
    let before = t.screen();
    t.apply(Step::Resize(30, 3));
    t.apply(Step::Resize(30, 8));
    assert_eq!(t.screen(), before);
}

/// A number column too narrow for its number shows `…`, never the number
/// cut into another, `-0.42` into `-0…`.
#[test]
fn a_table_never_cuts_a_number_into_another() {
    use i3tui_components::{Column, Table};
    use serde_json::json;
    let rows = [
        json!({"key": "a", "name": "", "change": -0.422_087_788_551_975}),
        json!({"key": "b", "name": "漢字かな交じり文", "change": null}),
    ];
    let table = Table::new([
        Column::new("name"),
        Column::number("change").sign(true).trend(true),
    ]);
    for w in 8..30 {
        let t = app(table.clone().rows(rows.clone()), w, 4);
        let screen = t.screen();
        assert!(
            !screen.contains("-0…") && !screen.contains("-0 "),
            "{w}:\n{screen}"
        );
    }
}

/// The wheel on a heatmap scrolls from the weeks it shows.
#[test]
fn a_heatmap_scrolls_from_what_it_shows() {
    use i3tui_components::Heatmap;
    let mut t = app(Heatmap::days([]), 60, 6);
    let before = t.screen();
    t.scroll(10, 2, false);
    assert_ne!(t.screen(), before);
    t.scroll(10, 2, true);
    assert_eq!(t.screen(), before);
}

/// A key that takes a table off its headings draws it off them, even one
/// nothing else takes.
#[test]
fn a_table_leaving_its_headings_draws_at_once() {
    use i3tui_components::{Column, Table};
    use i3tui_kernel::{KeyCode, Mods};
    use serde_json::json;
    let rows = [json!({"key": "a", "name": "a"})];
    let mut t = app(Table::new([Column::new("name")]).rows(rows), 20, 6);
    t.press(KeyCode::Tab);
    let on_row = t.screen();
    t.press(KeyCode::Up);
    assert_ne!(t.screen(), on_row);
    t.press_with(KeyCode::Up, Mods::SHIFT);
    assert_eq!(t.screen(), on_row);
}

/// A box with no room inside draws no scrollbar on its border.
#[test]
fn a_scrollbar_never_lands_on_the_border() {
    use i3tui_components::Inspector;
    use serde_json::json;
    let value = json!({"a": [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]});
    let t = app(Inspector::new(value).open_depth(3), 2, 6);
    let screen = t.screen();
    assert!(!screen.contains('┃'), "{screen}");
}

/// A log moved off its end says it's paused at once, even with no lines
/// to move through.
#[test]
fn a_log_says_paused_at_once() {
    use i3tui_components::LogView;
    use i3tui_kernel::KeyCode;
    let mut t = app(LogView::new(Vec::<String>::new()), 60, 4);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Home);
    assert!(t.screen().contains("paused"), "{}", t.screen());
}

/// The inspector shows a JSON `-0.0` as `0`.
#[test]
fn the_inspector_shows_no_minus_zero() {
    use i3tui_components::Inspector;
    let value = serde_json::json!({"change": -0.0});
    let t = app(Inspector::new(value).open_depth(2), 40, 6);
    assert!(!t.screen().contains("-0"), "{}", t.screen());
}

/// A chart's legend never cuts its value into another number.
#[test]
fn a_chart_legend_never_cuts_a_number() {
    use i3tui_components::{Chart, Series};
    let points = [
        (noon(), 1.0),
        (noon() + chrono::TimeDelta::minutes(1), -0.329),
    ];
    for w in 1..20 {
        let t = app(Chart::new().series(Series::new("a", points)), w, 6);
        let bars = app(
            Chart::new()
                .series(Series::new("a", points))
                .kind(i3tui_components::ChartKind::Bars),
            w,
            6,
        );
        assert!(!bars.screen().contains("-0 "), "{}", bars.screen());
        for mut drawn in [t, bars] {
            let checked = i3tui_kernel::testing::compose::check(&mut drawn);
            assert!(checked.is_ok(), "{w}: {checked:?}");
        }
        let t = app(Chart::new().series(Series::new("a", points)), w, 6);
        let screen = t.screen();
        assert!(
            !screen.contains("-0 ") && !screen.contains("-0│"),
            "{w}:\n{screen}"
        );
    }
}
