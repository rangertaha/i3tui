//! Bugs found in the components, each kept with the test that showed it.

// Bytes here are bytes: headers, digits and source offsets, nothing drawn.
#![allow(clippy::disallowed_methods)]

use std::io::Cursor;
use std::time::Duration;

use i3tui_components::Notifications;
use i3tui_kernel::Element;
use i3tui_kernel::testing::TestApp;

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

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
    use i3tui_components::{Column, StreamTable};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    use serde_json::json;
    let rows = [
        json!({"key": "a", "name": "a"}),
        json!({"key": "b", "name": "b"}),
    ];
    let mut t = app(StreamTable::new([Column::new("name")]).rows(rows), 30, 8);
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
    use i3tui_components::{Column, StreamTable};
    use serde_json::json;
    let rows = [
        json!({"key": "a", "name": "", "change": -0.422_087_788_551_975}),
        json!({"key": "b", "name": "漢字かな交じり文", "change": null}),
    ];
    let table = StreamTable::new([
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
    use i3tui_components::{Column, StreamTable};
    use i3tui_kernel::{KeyCode, Mods};
    use serde_json::json;
    let rows = [json!({"key": "a", "name": "a"})];
    let mut t = app(StreamTable::new([Column::new("name")]).rows(rows), 20, 6);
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

/// A still tape turns its page at each whole step from the start, so
/// its tick has to come then too, not a step after it began.
#[test]
fn a_still_tape_turns_its_page_on_time() {
    use i3tui_components::{Feed, TickerTape};
    use i3tui_kernel::testing::Step;
    let rows = (0..6).map(|i| serde_json::json!({"key": format!("S{i}"), "last": i}));
    let mut t = app(TickerTape::quotes(Feed::rows(rows)), 80, 1);
    t.apply(Step::Advance(Duration::from_millis(900)));
    // Too narrow to fit, so it starts stepping 0.9s in.
    t.apply(Step::Resize(6, 1));
    let first = t.screen();
    // The page turns 4s from the start.
    t.apply(Step::Advance(Duration::from_millis(3100)));
    assert_ne!(t.screen(), first, "the page never turned");
}

/// A key the search line doesn't take changes nothing, so a frame drawn
/// for some other reason shows what was there.
#[test]
fn a_key_the_history_search_leaves_changes_nothing() {
    use i3tui_components::{Entry, History};
    use i3tui_kernel::testing::Step;
    use i3tui_kernel::{Cx, KeyCode, component};
    #[derive(Clone, PartialEq)]
    struct Given;
    fn shown(cx: &mut Cx, _: &Given) -> Element {
        let store = cx.use_state(Vec::<Entry>::new);
        History::of(&store).now_at(1_800_000_000).into()
    }
    let mut t = app(component(shown, Given), 10, 6);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Left);
    let before = t.screen();
    t.apply(Step::Resize(140, 6));
    t.apply(Step::Resize(10, 6));
    assert_eq!(t.screen(), before);
}

/// The layout goes from unified to split as a diff widens, and the
/// cursor stays on its line, then comes back to it when it narrows.
#[test]
fn a_diff_keeps_its_line_through_a_change_of_layout() {
    use i3tui_components::Diff;
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let a = "one\ntwo\nthree\nfour".to_owned();
    let b = "one\nTWO\nthree\nfour".to_owned();
    let mut t = app(Diff::strings(a, b), 40, 12);
    assert!(frames_until(&mut t, "@@"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::End);
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Char('k'));
    let cursor = |t: &TestApp| {
        t.screen()
            .lines()
            .find(|l| l.contains('▌'))
            .unwrap_or_default()
            .to_owned()
    };
    let narrow = cursor(&t);
    assert!(narrow.contains("TWO"), "{}", t.screen());
    t.apply(Step::Resize(140, 12));
    assert!(cursor(&t).contains("TWO"), "{}", t.screen());
    t.apply(Step::Resize(40, 12));
    assert_eq!(cursor(&t), narrow, "{}", t.screen());
}

/// From `Md` the inspector's bar takes two of its rows, so a wider pane
/// shows fewer of them. Back at the width it was, it shows the rows it
/// showed.
#[test]
fn an_inspector_shows_its_rows_again_after_a_resize() {
    use i3tui_components::Inspector;
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let value = serde_json::json!({"a": 1, "b": 2, "c": 3, "d": 4});
    let mut t = app(Inspector::new(value), 30, 6);
    t.press(KeyCode::Tab);
    for _ in 0..3 {
        t.press(KeyCode::Char('j'));
    }
    let before = t.screen();
    t.apply(Step::Resize(140, 6));
    t.apply(Step::Resize(30, 6));
    assert_eq!(t.screen(), before);
}

/// Narrow, a timeline gives each span two rows, so fewer show. Back at
/// the width it was, it shows the spans it showed.
#[test]
fn a_timeline_shows_its_spans_again_after_a_resize() {
    use i3tui_components::{Span, Timeline};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let spans = (0..12).map(|i| {
        let at = noon() + chrono::TimeDelta::minutes(i * 10);
        Span::new(&format!("job {i}"), at, at + chrono::TimeDelta::minutes(5))
    });
    let mut t = app(Timeline::new(spans).now(false), 120, 10);
    t.press(KeyCode::Tab);
    for _ in 0..6 {
        t.press(KeyCode::Char('j'));
    }
    let before = t.screen();
    t.apply(Step::Resize(30, 10));
    t.apply(Step::Resize(120, 10));
    assert_eq!(t.screen(), before);
}

/// A panel with no room inside doesn't render what's in it, so that
/// keeps what it last showed. The panel takes its size from its edges
/// alone then, not from what it showed at some other width.
#[test]
fn a_menu_with_no_room_is_the_same_size_after_a_resize() {
    use i3tui_components::{Column, StreamTable};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let rows = [serde_json::json!({"key": "a", "name": "a"})];
    let table = StreamTable::new([Column::new("name")]).rows(rows);
    let mut t = app(table, 1, 1);
    t.press(KeyCode::Tab);
    t.type_text("m3");
    t.apply(Step::Resize(1, 10));
    t.press(KeyCode::Left);
    let before = t.screen();
    t.apply(Step::Resize(140, 10));
    t.apply(Step::Resize(1, 10));
    assert_eq!(t.screen(), before);
}

/// A table's menu sits by the table, and moves with it when a resize
/// moves the table.
#[test]
fn a_menu_moves_with_its_table() {
    use i3tui_components::{Column, StreamTable};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    use i3tui_layout::Container;
    let rows = (0..5).map(|i| serde_json::json!({"key": format!("r{i}"), "name": "x"}));
    let table = StreamTable::new([Column::new("name")]).rows(rows);
    let mut t = app(Container::fixed().child(table), 100, 20);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('m'));
    let from_table = |t: &TestApp| {
        let screen = t.screen();
        let col = |c: char| {
            screen
                .lines()
                .find_map(|l| l.chars().position(|x| x == c))
                .unwrap_or(0)
        };
        col('▔').abs_diff(col('┌'))
    };
    let before = from_table(&t);
    t.apply(Step::Resize(150, 20));
    assert_eq!(from_table(&t), before, "{}", t.screen());
}

/// Taking the last letter off a search finds nothing to go to, and the
/// line still shows the letter gone.
#[test]
fn a_search_emptied_shows_it_at_once() {
    use i3tui_components::{Diff, Inspector, Tree};
    use i3tui_kernel::KeyCode;
    let tree = Tree::new(0usize)
        .children(|i| if *i == 0 { vec![1, 2] } else { vec![] })
        .label(|i| format!("node{i}"))
        .branch(|i| *i == 0);
    let roots: [(&str, Element); 3] = [
        ("tree", tree.into()),
        (
            "inspector",
            Inspector::new(serde_json::json!({"a": 1})).into(),
        ),
        (
            "diff",
            Diff::strings("a\nb".to_owned(), "a\nc".to_owned()).into(),
        ),
    ];
    for (name, root) in roots {
        let mut t = app(root, 60, 8);
        if name == "diff" {
            assert!(frames_until(&mut t, "@@"), "{}", t.screen());
        }
        t.press(KeyCode::Tab);
        t.type_text("/q");
        assert!(t.screen().contains("/ q"), "{name}:\n{}", t.screen());
        t.press(KeyCode::Backspace);
        assert!(!t.screen().contains("/ q"), "{name}:\n{}", t.screen());
    }
}

/// Tab reaches the menu's export path on the Sources tab and comes back
/// to the rows, and on another tab it leaves what's shown alone.
#[test]
fn tab_reaches_the_menus_export_path() {
    use i3tui_components::{Column, StreamTable};
    use i3tui_kernel::KeyCode;
    let rows = [serde_json::json!({"key": "a", "name": "a"})];
    let table = StreamTable::new([Column::new("name")]).rows(rows);
    let mut t = app(table, 80, 20);
    t.press(KeyCode::Tab);
    t.type_text("m");
    let columns = t.screen();
    t.press(KeyCode::Tab);
    assert_eq!(t.screen(), columns);
    // Columns, Sort, Alerts, then Sources.
    for _ in 0..3 {
        t.press(KeyCode::Right);
    }
    t.press(KeyCode::Tab);
    let focus = t.focused().unwrap_or_default();
    assert!(focus.contains("Path/Stack/Input/Stack"), "{focus}");
    t.press(KeyCode::Tab);
    let focus = t.focused().unwrap_or_default();
    assert!(focus.ends_with("StreamTable/Stack/Body"), "{focus}");
    assert!(t.screen().contains("Save to"), "{}", t.screen());
}

/// A table too narrow for its columns scrolls them sideways. Back at the
/// width it was after a wider one, it shows the columns it showed.
#[test]
fn a_table_shows_its_columns_again_after_a_resize() {
    use i3tui_components::{Column, StreamTable};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let rows = (0..3).map(|i| {
        serde_json::json!({"key": format!("r{i}"), "aaaa": "one", "bbbb": "two", "cccc": "three", "dddd": "four", "eeee": "five"})
    });
    let columns = ["aaaa", "bbbb", "cccc", "dddd", "eeee"].map(|c| Column::new(c).width(10));
    let mut t = app(StreamTable::new(columns).rows(rows), 30, 8);
    t.press(KeyCode::Tab);
    for key in [KeyCode::Right; 4].into_iter().chain([KeyCode::Left; 2]) {
        t.press(key);
    }
    let before = t.screen();
    t.apply(Step::Resize(140, 8));
    t.apply(Step::Resize(30, 8));
    assert_eq!(t.screen(), before);
}

/// A narrow table leaves out its low-priority columns. The cursor's
/// column is kept while it's left out, so it's there again after.
#[test]
fn a_table_keeps_its_cursor_column_while_a_narrow_pane_hides_it() {
    use i3tui_components::{Column, StreamTable};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let rows =
        (0..3).map(|i| serde_json::json!({"key": format!("r{i}"), "name": "one", "note": "two"}));
    let columns = [
        Column::new("name").width(10),
        Column::new("note").width(10).priority(3),
    ];
    let mut t = app(StreamTable::new(columns).rows(rows), 60, 8);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Up);
    t.press(KeyCode::Right);
    t.apply(Step::Resize(16, 8));
    t.apply(Step::Resize(60, 8));
    // Enter on the headings sorts by the cursor's column.
    t.press(KeyCode::Enter);
    assert!(t.screen().contains("note ▴"), "{}", t.screen());
}

/// A navbar folds its links into a menu when narrow. What's at its end
/// keeps the focus when a resize folds or unfolds it.
#[test]
fn a_navbar_keeps_the_focus_when_it_folds() {
    use i3tui_components::{Button, Navbar};
    use i3tui_kernel::testing::Step;
    use i3tui_kernel::{KeyCode, Mods};
    let bar = Navbar::new()
        .brand("Desk")
        .link("Home", true, || {})
        .link("Help", false, || {})
        .end(Button::new("Sign in"));
    let mut t = app(bar, 40, 3);
    t.press_with(KeyCode::BackTab, Mods::NONE);
    let focus = t.focused().unwrap_or_default();
    assert!(focus.contains("Button"), "{focus}");
    t.apply(Step::Resize(140, 3));
    assert_eq!(t.focused().unwrap_or_default(), focus);
    t.apply(Step::Resize(40, 3));
    assert_eq!(t.focused().unwrap_or_default(), focus);
}

/// Tabs set down the side from `Sm` go back on top when narrower. What
/// was typed in a tab is still there after, and still has the focus.
#[test]
fn tabs_keep_what_was_typed_when_they_move() {
    use i3tui_components::{Input, Tabs};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let tabs = Tabs::new()
        .vertical(true)
        .tab("One", Input::new(""))
        .tab("Two", Input::new(""));
    let mut t = app(tabs, 100, 6);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    t.type_text("hello");
    assert!(t.screen().contains("hello"), "{}", t.screen());
    let focus = t.focused().unwrap_or_default();
    t.apply(Step::Resize(30, 6));
    assert!(t.screen().contains("hello"), "{}", t.screen());
    t.apply(Step::Resize(100, 6));
    assert!(t.screen().contains("hello"), "{}", t.screen());
    assert_eq!(t.focused().unwrap_or_default(), focus);
}

/// A range's value is written as the other numbers are, so `-0.0` and a
/// value that rounds to zero read `0`.
#[test]
fn a_range_shows_no_minus_zero() {
    use i3tui_components::Range;
    for value in [-0.0, -0.001] {
        let t = app(
            Range::new(-1.0..=1.0)
                .value(value)
                .step(0.1)
                .show_value(true),
            40,
            3,
        );
        assert!(!t.screen().contains("-0"), "{}", t.screen());
    }
}

/// A countdown paused part way through a second turns its next second on
/// time once it goes again, not a whole tick after.
#[test]
fn a_resumed_countdown_turns_on_time() {
    use i3tui_components::Timer;
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let mut t = app(Timer::down(Duration::from_secs(10)), 40, 5);
    t.press(KeyCode::Tab);
    t.apply(Step::Advance(Duration::from_millis(400)));
    t.press(KeyCode::Char(' '));
    t.apply(Step::Advance(Duration::from_millis(300)));
    t.press(KeyCode::Char(' '));
    let before = t.screen();
    // 9.6s left, so the shown second turns 0.6s on.
    t.apply(Step::Advance(Duration::from_millis(700)));
    assert_ne!(t.screen(), before, "{}", t.screen());
}

/// An open select's list sits under its field, and moves with it when a
/// resize moves the field.
#[test]
fn a_select_list_moves_with_its_field() {
    use i3tui_components::{Layers, Select};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    use i3tui_layout::Container;
    let select = Select::new(["one", "two", "three"]).width(20);
    let mut t = app(Layers::new(Container::fixed().child(select)), 100, 20);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char(' '));
    let offset = |t: &TestApp| {
        let screen = t.screen();
        let col = |c: char| {
            screen
                .lines()
                .find_map(|l| l.chars().position(|x| x == c))
                .unwrap_or(0)
        };
        col('▔').abs_diff(col('┌'))
    };
    let before = offset(&t);
    t.apply(Step::Resize(150, 20));
    assert_eq!(offset(&t), before, "{}", t.screen());
}

/// A diff's key hints sit at the right of its bar only where they clear
/// what the bar says, so a narrow pane on a wide screen never has them
/// over its counts.
#[test]
fn key_hints_never_cover_a_bar() {
    use i3tui_components::Diff;
    use i3tui_layout::{Col, Row};
    let a = "one\ntwo\nthree".to_owned();
    let b = "one\nTWO\nthree\nfour".to_owned();
    let page = Row::new()
        .child(Col::new(3).child(Diff::strings(a, b)))
        .child(Col::new(9));
    let mut t = app(page, 160, 12);
    assert!(frames_until(&mut t, "@@"), "{}", t.screen());
    let screen = t.screen();
    let bar = screen
        .lines()
        .find(|l| l.contains("hunk"))
        .unwrap_or_default();
    assert!(bar.contains("+2 -1 ") || !bar.contains("]c"), "{screen}");
}

/// A select keeps the focus when a resize crosses `Md`, where it gets a
/// cap on its width.
#[test]
fn a_select_keeps_the_focus_across_its_cap() {
    use i3tui_components::{Layers, Select};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let mut t = app(
        Layers::new(Select::new(["one", "two"]).label("Pick")),
        100,
        4,
    );
    t.press(KeyCode::Tab);
    let focus = t.focused();
    assert!(focus.is_some());
    t.apply(Step::Resize(60, 4));
    t.apply(Step::Resize(100, 4));
    assert_eq!(t.focused(), focus, "{}", t.screen());
}

#[derive(Clone, Default, PartialEq)]
struct Account {
    name: String,
    port: u16,
    region: String,
    notes: String,
    city: String,
    backups: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn account_form(cx: &mut i3tui_kernel::Cx, (): &()) -> Element {
    use i3tui_components::{Check, Form, Input, Select, UseForm};
    let form = cx.use_form(Account::default());
    Form::new(&form)
        .title("Account")
        .field("Name", Input::bind(form.field(|s| &mut s.name)))
        .field("Port", Input::bind(form.field(|s| &mut s.port)))
        .field(
            "Region",
            Select::bind(form.field(|s| &mut s.region), vec!["eu".to_owned()]),
        )
        .field("Notes", Input::bind(form.field(|s| &mut s.notes)))
        .field("City", Input::bind(form.field(|s| &mut s.city)))
        .field_bare(Check::bind(form.field(|s| &mut s.backups), "Back up"))
        .submit("Create")
        .into()
}

/// A field in a form keeps the focus when a resize puts its label beside
/// it and back.
#[test]
fn a_form_field_keeps_the_focus_when_its_label_moves() {
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let mut t = app(i3tui_kernel::component(account_form, ()), 60, 40);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    let focus = t.focused();
    assert!(focus.as_deref().is_some_and(|f| f.contains("Input")));
    t.apply(Step::Resize(140, 40));
    assert_eq!(t.focused(), focus, "{}", t.screen());
    t.apply(Step::Resize(60, 40));
    assert_eq!(t.focused(), focus, "{}", t.screen());
}

/// A form taller than its pane scrolls, so Tab reaches its last field
/// and its button.
#[test]
fn tab_reaches_a_tall_forms_button() {
    use i3tui_kernel::KeyCode;
    let mut t = app(i3tui_kernel::component(account_form, ()), 60, 16);
    let mut reached = false;
    for _ in 0..8 {
        t.press(KeyCode::Tab);
        reached |= t.focused().is_some_and(|f| f.contains("Button"));
    }
    assert!(reached, "{}", t.screen());
}

/// A range given NaN, which is never equal to itself, draws its track
/// instead of rendering again and again.
#[test]
fn a_range_of_nan_draws() {
    use i3tui_components::Range;
    for range in [
        Range::new(0.0..=8.0).value(f64::NAN),
        Range::new(f64::NAN..=f64::NAN),
    ] {
        let t = app(range, 40, 3);
        assert!(!t.screen().contains("render loop"), "{}", t.screen());
        assert!(t.screen().contains('├'), "{}", t.screen());
    }
}

/// A form's Cancel keeps the focus when a resize across `Sm` stacks the
/// buttons or puts them side by side.
#[test]
fn a_form_button_keeps_the_focus_when_the_buttons_move() {
    use i3tui_components::{Form, Input, UseForm};
    use i3tui_kernel::testing::Step;
    use i3tui_kernel::{KeyCode, Mods};
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn shown(cx: &mut i3tui_kernel::Cx, (): &()) -> Element {
        let form = cx.use_form(Account::default());
        Form::new(&form)
            .field("Name", Input::bind(form.field(|s| &mut s.name)))
            .submit("Create")
            .cancel("Cancel")
            .into()
    }
    let mut t = app(i3tui_kernel::component(shown, ()), 30, 20);
    t.press_with(KeyCode::BackTab, Mods::NONE);
    let focus = t.focused();
    assert!(
        focus.as_deref().is_some_and(|f| f.contains("cancel")),
        "{focus:?}"
    );
    t.apply(Step::Resize(140, 20));
    assert_eq!(t.focused(), focus, "{}", t.screen());
    t.apply(Step::Resize(30, 20));
    assert_eq!(t.focused(), focus, "{}", t.screen());
}

/// A range or a date picker in a form with its labels beside the fields
/// leaves the label to the form, so it's drawn once.
#[test]
fn a_label_beside_a_field_is_drawn_once() {
    use i3tui_components::{DatePicker, Form, FormLayout, Range, UseForm};
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn shown(cx: &mut i3tui_kernel::Cx, (): &()) -> Element {
        let form = cx.use_form(0.0f64);
        Form::new(&form)
            .layout(FormLayout::Horizontal)
            .field("CPU", Range::bind(form.field(|v| v), 0.0..=8.0))
            .field("Day", DatePicker::new(chrono::NaiveDate::default()))
            .into()
    }
    let t = app(i3tui_kernel::component(shown, ()), 140, 30);
    let screen = t.screen();
    assert_eq!(screen.matches("CPU").count(), 1, "{screen}");
    assert_eq!(screen.matches("Day").count(), 1, "{screen}");
}

/// A key past an input's most takes back only itself, not the run of
/// typing before it.
#[test]
fn a_full_input_keeps_what_was_typed() {
    use i3tui_components::Input;
    use i3tui_kernel::KeyCode;
    let mut t = app(Input::new("ab").max_len(5), 40, 4);
    t.press(KeyCode::Tab);
    t.type_text("cde");
    t.type_text("f");
    t.frame();
    assert!(t.screen().contains("abcde"), "{}", t.screen());
    t.apply(i3tui_kernel::testing::Step::Resize(41, 4));
    assert!(t.screen().contains("abcde"), "{}", t.screen());
}

/// A list whose view starts a row down, under its header, shows the same
/// rows after a resize there and back. A first row of 0 under a header
/// isn't the very top.
#[test]
fn a_list_under_its_header_keeps_its_rows_through_a_resize() {
    use i3tui_components::{Feed, List};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let rows = (0..5).map(|i| serde_json::json!({"key": format!("r{i}"), "name": format!("n{i}")}));
    let mut t = app(List::feed(Feed::rows(rows)).title("rows"), 1, 1);
    t.press(KeyCode::Tab);
    t.press(KeyCode::PageDown);
    t.apply(Step::Resize(6, 7));
    t.press(KeyCode::Down);
    let before = t.screen();
    t.apply(Step::Resize(140, 7));
    t.apply(Step::Resize(6, 7));
    assert_eq!(t.screen(), before);
}

/// A diff a resize switches from split to unified and back shows the rows
/// it showed, though the unified rows had to scroll to keep the cursor.
#[test]
fn a_diff_switched_by_a_resize_and_back_keeps_its_view() {
    use i3tui_components::Diff;
    use i3tui_kernel::testing::Step;
    let a = (0..8)
        .map(|i| format!("a{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let b = (0..19)
        .map(|i| format!("b{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut t = app(Diff::strings(a, b), 100, 22);
    assert!(frames_until(&mut t, "@@"), "{}", t.screen());
    t.press(i3tui_kernel::KeyCode::Tab);
    for _ in 0..17 {
        t.press(i3tui_kernel::KeyCode::Char('j'));
    }
    let before = t.screen();
    t.apply(Step::Resize(60, 22));
    t.apply(Step::Resize(100, 22));
    assert_eq!(t.screen(), before);
}

/// A still tape pages by whole items, so the edge never cuts a price
/// into another number.
#[test]
fn a_still_tape_never_cuts_a_price() {
    use i3tui_components::{Feed, TickerTape};
    let rows = (0..6).map(|i| {
        serde_json::json!({"key": format!("s{i}"), "name": format!("s{i}"), "last": -0.4186, "change": -0.42})
    });
    for width in 10..60 {
        let t = app(TickerTape::quotes(Feed::rows(rows.clone())), width, 1);
        let screen = t.screen();
        let cut = screen
            .split_whitespace()
            .any(|w| w.starts_with('▼') && !w.ends_with('%'));
        assert!(!cut, "{width}: {screen}");
    }
}

/// A treemap's footer too short for the change it says ends before the
/// number, not in it.
#[test]
fn a_treemap_footer_never_cuts_a_change() {
    use i3tui_components::Treemap;
    let map = Treemap::new([("éä".to_owned(), 1e300, -0.4985)])
        .label(|i| i.0.clone())
        .weight(|i| i.1)
        .change(|i| i.2);
    let t = app(map, 24, 5);
    assert!(!t.screen().contains("-0│"), "{}", t.screen());
}

/// A diff compares on its task's thread, so a big one doesn't hold up
/// the frame it's first drawn in.
#[test]
fn a_big_diff_is_compared_off_the_ui_thread() {
    use std::time::Instant;

    use i3tui_components::Diff;
    let a = (0..100_000)
        .map(|i| format!("a{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let b = (0..100_000)
        .map(|i| format!("b{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let start = Instant::now();
    let mut t = app(Diff::strings(a, b), 80, 20);
    let first = start.elapsed();
    assert!(frames_until(&mut t, "@@"), "{}", t.screen());
    let done = start.elapsed();
    assert!(first * 3 < done, "first frame {first:?}, compared {done:?}");
}

/// A reader wrapped again for a resize stays on the match it was on, so
/// there and back it's still on it.
#[test]
fn a_reader_keeps_its_match_through_a_resize() {
    use i3tui_components::Markdown;
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    let p = "x".repeat(400);
    let doc = [
        "# Head\n\n- ",
        &p,
        "\n\n> ",
        &p,
        "\n\n```\n",
        &p,
        "\n```\n\n| a | b |\n|---|---|\n| ",
        &p,
        " | x |\n\n",
    ]
    .concat();
    let mut t = app(Markdown::new(doc), 39, 17);
    t.click(0, 0);
    t.type_text("/ ");
    t.press(KeyCode::Enter);
    t.press(KeyCode::Down);
    let before = t.screen();
    t.apply(Step::Resize(140, 17));
    t.apply(Step::Resize(39, 17));
    assert_eq!(t.screen(), before);
}

/// Every label down a chart's axis has the same places, so `121` never
/// sits over `120.50`.
#[test]
fn an_axis_says_its_labels_alike() {
    use i3tui_components::{Candles, Ohlc};
    let bars: Vec<Ohlc> = (0..30)
        .map(|i| {
            let p = 120.0 + f64::from(i % 10) / 10.0;
            Ohlc::new(
                noon() + chrono::TimeDelta::minutes(i64::from(i)),
                p,
                p + 0.05,
                p - 0.05,
                p,
            )
        })
        .collect();
    for h in 5..14 {
        let t = app(Candles::new(bars.clone()), 60, h);
        let places: std::collections::HashSet<usize> = t
            .screen()
            .lines()
            .filter_map(|l| l.split('┤').next().filter(|_| l.contains('┤')))
            .map(|label| {
                let label = label.trim_start_matches('│').trim();
                label.split_once('.').map_or(0, |(_, d)| d.len())
            })
            .collect();
        assert!(places.len() <= 1, "{h}: {}", t.screen());
    }
}

/// What a ticket sends, or why it won't, after `keys` and `Ctrl+s`.
fn ticket_after(keys: &str) -> Result<String, String> {
    ticket_sends(i3tui_components::OrderTicket::new("AAPL"), keys)
}

/// What `ticket` on AAPL at 188.77 sends, or why it won't, after `keys`
/// and `Ctrl+s`.
fn ticket_sends(ticket: i3tui_components::OrderTicket, keys: &str) -> Result<String, String> {
    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_components::Feed;
    use i3tui_components::order_ticket::{OrderDenied, OrderSubmitted};
    use i3tui_kernel::{Handled, KeyCode, Mods};
    use serde_json::json;

    let said: Rc<RefCell<Option<Result<String, String>>>> = Rc::default();
    let (sent, denied) = (Rc::clone(&said), Rc::clone(&said));
    let quotes = Feed::rows([json!({"key": "AAPL", "bid": 188.76, "ask": 188.78, "last": 188.77})]);
    let root = Element::from(ticket.quote(quotes))
        .on::<OrderSubmitted>(move |o| {
            *sent.borrow_mut() = Some(Ok(o.context.to_string()));
            Handled::Yes
        })
        .on::<OrderDenied>(move |d| {
            *denied.borrow_mut() = Some(Err(d.reason.clone()));
            Handled::Yes
        });
    let mut t = app(root, 60, 20);
    assert!(frames_until(&mut t, "188.77"), "{}", t.screen());
    t.click(20, 3);
    for c in keys.chars() {
        match c {
            '\t' => t.press(KeyCode::Tab),
            '\x1b' => t.press(KeyCode::Esc),
            '\x08' => t.press(KeyCode::Backspace),
            c => t.press(KeyCode::Char(c)),
        }
    }
    t.press_with(KeyCode::Char('s'), Mods::CTRL);
    said.take()
        .unwrap_or_else(|| Err(format!("nothing said\n{}", t.screen())))
}

/// A sell stop is below the last price and a buy stop above it, or it
/// fills the moment it's sent.
#[test]
fn a_stop_on_the_wrong_side_of_the_last_is_refused() {
    let sell = ticket_after("\x1bst\t\t\t\t\x1b190");
    assert!(sell.is_err(), "a sell stop at 190 went: {sell:?}");
    let buy = ticket_after("\x1bbt\t\t\t\t\x1b180");
    assert!(buy.is_err(), "a buy stop at 180 went: {buy:?}");
    let ok = ticket_after("\x1bst\t\t\t\t\x1b187.5");
    assert!(ok.is_ok(), "a sell stop at 187.5 was refused: {ok:?}");
}

/// The band holds a stop price as it holds a limit price.
#[test]
fn a_stop_past_the_band_is_refused() {
    let far = ticket_after("\x1bbt\t\t\t\t\x1b500");
    assert!(far.is_err(), "a buy stop at 500 went: {far:?}");
}

/// A price of `nan` or `inf` parses as a float, and isn't a price.
#[test]
fn a_ticket_refuses_a_price_that_isnt_a_number() {
    for price in ["nan", "inf"] {
        let sent = ticket_after(&format!("\t\t\t\t\x1b1\x08{price}"));
        assert!(sent.is_err(), "a limit at {price} went: {sent:?}");
    }
}

/// The price a ticket starts at is the last on a tick, not the last to
/// two places.
#[test]
fn a_ticket_starts_its_price_on_a_tick() {
    use i3tui_components::OrderTicket;
    let quarter = ticket_sends(OrderTicket::new("AAPL").tick(0.25), "");
    assert!(
        quarter.as_ref().is_ok_and(|o| o.contains("188.75")),
        "{quarter:?}"
    );
    let fine = ticket_sends(OrderTicket::new("AAPL").tick(0.001), "");
    assert!(fine.is_ok(), "{fine:?}");
}

/// `+` on the largest quantity stays there, and doesn't overflow.
#[test]
fn a_ticket_steps_the_largest_quantity() {
    let sent = ticket_after("\x1b\t\t\x1b9223372036854775807\x1b+");
    assert!(sent.is_ok(), "{sent:?}");
}

/// Candles `around` a price, a little apart, for the axis tests.
fn candles_near(around: f64, apart: f64) -> Vec<i3tui_components::Ohlc> {
    (0..30)
        .map(|i| {
            let p = around + f64::from(i % 10) * apart;
            i3tui_components::Ohlc::new(
                noon() + chrono::TimeDelta::minutes(i64::from(i)),
                p,
                p + apart / 2.0,
                p - apart / 2.0,
                p + apart / 4.0,
            )
        })
        .collect()
}

/// A tick finer than a cent still has room for its labels down the axis.
#[test]
fn an_axis_of_fine_ticks_has_room_for_its_labels() {
    use i3tui_components::Candles;
    let t = app(Candles::new(candles_near(1.085, 0.0002)), 80, 14);
    let screen = t.screen();
    let labels: Vec<&str> = screen
        .lines()
        .filter_map(|l| l.split('┤').next().filter(|_| l.contains('┤')))
        .map(|l| l.trim_start_matches('│').trim())
        .collect();
    assert!(!labels.is_empty(), "{screen}");
    assert!(
        labels.iter().all(|l| l.parse::<f64>().is_ok()),
        "{labels:?}\n{screen}"
    );
}

/// The readout under candles says its prices to as many places as the
/// axis beside it, or more.
#[test]
fn the_candles_readout_has_the_axis_places() {
    use i3tui_components::Candles;
    let t = app(Candles::new(candles_near(120.0, 0.1)), 100, 16);
    let screen = t.screen();
    let axis = screen
        .lines()
        .filter_map(|l| l.split('┤').next().filter(|_| l.contains('┤')))
        .map(|l| {
            let l = l.trim_start_matches('│').trim();
            l.split_once('.').map_or(0, |(_, d)| d.len())
        })
        .max()
        .unwrap_or(0);
    let readout = screen
        .lines()
        .find_map(|l| l.split("C ").nth(1).filter(|_| l.contains("O ")))
        .unwrap_or_default();
    let said = readout.split_whitespace().next().unwrap_or_default();
    let places = said.split_once('.').map_or(0, |(_, d)| d.len());
    assert!(places >= axis, "{said} beside {axis} places\n{screen}");
}

/// A chart's legend says its values to the axis's places, so a value of
/// 0.0012 isn't said as 0.0.
#[test]
fn a_chart_legend_says_small_values() {
    use i3tui_components::{Chart, Series};
    let points: Vec<_> = (0..20)
        .map(|i| {
            (
                noon() + chrono::TimeDelta::minutes(i),
                0.0012 + f64::from(i32::try_from(i).unwrap_or(0)) * 0.00003,
            )
        })
        .collect();
    let t = app(Chart::new().series(Series::new("rate", points)), 80, 20);
    let screen = t.screen();
    let said = screen
        .lines()
        .find_map(|l| l.split(" rate ").nth(1))
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or_default();
    let value: f64 = said.parse().unwrap_or(0.0);
    assert!(value > 0.0015, "{said:?}\n{screen}");
}

/// A ticket too narrow for its error on one line wraps it, so the end of
/// it isn't cut off.
#[test]
fn a_narrow_ticket_says_its_whole_error() {
    use i3tui_components::{Feed, OrderTicket};
    use i3tui_kernel::KeyCode;
    use serde_json::json;

    let quotes = Feed::rows([json!({"key": "AAPL", "bid": 188.76, "ask": 188.78, "last": 188.77})]);
    let mut t = app(OrderTicket::new("AAPL").quote(quotes), 39, 20);
    assert!(frames_until(&mut t, "188.77"), "{}", t.screen());
    t.click(20, 3);
    for key in [KeyCode::Esc, KeyCode::Char('s'), KeyCode::Char('t')] {
        t.press(key);
    }
    let screen = t.screen();
    let words: Vec<&str> = screen.split_whitespace().filter(|w| *w != "│").collect();
    let said = words.join(" ");
    assert!(said.contains("sell stop is below the last"), "{screen}");
}

/// Tab past a ticket's last spot goes on to what's after it, and
/// Shift+Tab past its first to what's before, so the ticket is no trap.
#[test]
fn tab_leaves_an_order_ticket() {
    use i3tui_components::{Input, OrderTicket};
    use i3tui_kernel::KeyCode;
    use i3tui_layout::{Col, Row};

    let root = Row::new()
        .child(Col::new(8).child(OrderTicket::new("AAPL")))
        .child(Col::new(4).child(Input::new("")));
    let mut t = app(root, 100, 24);
    t.click(20, 3);
    t.press(KeyCode::Esc);
    for _ in 0..8 {
        t.press(KeyCode::Tab);
    }
    t.type_text("zz");
    let screen = t.screen();
    let typed = screen
        .lines()
        .find(|l| l.contains("zz"))
        .unwrap_or_default();
    assert!(!typed.contains("Symbol"), "{screen}");
    assert!(!typed.is_empty(), "{screen}");
}

/// A table of 8 rows in 3 groups, each row its account and a number.
fn grouped_table() -> i3tui_components::StreamTable {
    use i3tui_components::{Column, StreamTable};
    use serde_json::json;
    let rows = (0..8usize).map(|i| {
        let acct = ["a", "b", "c"][i % 3];
        json!({"key": format!("r{i}"), "sym": format!("S{i}"), "acct": acct})
    });
    StreamTable::new([
        Column::new("Sym").key("sym"),
        Column::new("Acct").key("acct"),
    ])
    .rows(rows)
    .group_by("acct")
    .multi(true)
}

/// The bar counts rows, not the groups' lines, so the last row of 8 is
/// 8/8 and not 11/8.
#[test]
fn a_grouped_tables_bar_counts_rows() {
    use i3tui_kernel::KeyCode;
    let mut t = app(grouped_table(), 40, 16);
    t.click(5, 3);
    t.press(KeyCode::Char('G'));
    assert!(t.screen().contains("8/8"), "{}", t.screen());
}

/// Rows chosen in a grouped table copy in the order shown, group by
/// group, and a closed group's chosen rows too.
#[test]
fn a_grouped_table_copies_in_the_order_shown() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_kernel::{KeyCode, Mods};
    let copied: Rc<RefCell<String>> = Rc::default();
    let into = Rc::clone(&copied);
    let table = grouped_table().on_event(move |e| {
        if e.event == "copy" {
            *into.borrow_mut() = e
                .values
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default();
        }
    });
    let mut t = app(table, 40, 16);
    t.click(5, 3);
    // Choose S7 in group b and S2 in group c, then close group b.
    t.press(KeyCode::Char('G'));
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Char(' '));
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Char(' '));
    for _ in 0..3 {
        t.press(KeyCode::Char('k'));
    }
    t.press(KeyCode::Char(' '));
    assert!(t.screen().contains("▸ b"), "{}", t.screen());
    t.press_with(KeyCode::Char('c'), Mods::CTRL);
    let text = copied.borrow().clone();
    let (s7, s2) = (text.find("S7"), text.find("S2"));
    assert!(
        s7.is_some() && s2.is_some() && s7 < s2,
        "{text}\n{}",
        t.screen()
    );
}

/// Ctrl+c in a table puts the text on the app's clipboard itself, not
/// only out as an event the app has to copy.
#[test]
fn a_tables_copy_reaches_the_clipboard() {
    use i3tui_kernel::{KeyCode, Mods};
    let clipboard = i3tui_kernel::Clipboard::new();
    let page: i3tui_kernel::Element = i3tui_kernel::Provider::new(clipboard.clone())
        .child(grouped_table())
        .into();
    let mut t = app(page, 40, 16);
    t.click(5, 3);
    t.press(KeyCode::Char('G'));
    t.press_with(KeyCode::Char('c'), Mods::CTRL);
    let text = clipboard.take().unwrap_or_default();
    assert!(text.contains('S'), "copied: {text:?}\n{}", t.screen());
    assert!(text.contains('\t') || text.lines().count() >= 2, "{text:?}");
}

/// A card moved down while a search hides some cards goes below the next
/// card shown, not to a place among the hidden ones where it doesn't
/// move at all.
#[test]
fn a_card_moves_among_the_cards_a_search_shows() {
    use i3tui_components::Kanban;
    use i3tui_components::kanban::{Card, Column};
    use i3tui_kernel::{KeyCode, Mods};
    let board = Kanban::new().column(Column::new("a", "TODO")).cards([
        Card::new("A", "apple").column("a"),
        Card::new("B", "berry x").column("a"),
        Card::new("C", "cherry").column("a"),
        Card::new("D", "date x").column("a"),
    ]);
    let mut t = app(board, 40, 20);
    t.click(5, 3);
    t.press(KeyCode::Esc);
    t.press(KeyCode::Char('/'));
    t.type_text("x");
    t.press(KeyCode::Enter);
    t.press(KeyCode::Char('g'));
    t.press(KeyCode::Char('g'));
    t.press_with(KeyCode::Char('J'), Mods::ALT | Mods::SHIFT);
    let screen = t.screen();
    let (b, d) = (screen.find("berry"), screen.find("date"));
    assert!(b.is_some() && d.is_some() && d < b, "{screen}");
}

/// `j` past the last hours a week can scroll to does nothing, so the
/// first `k` after scrolls back at once.
#[test]
fn a_week_scrolls_back_at_the_first_k() {
    use i3tui_components::Calendar;
    use i3tui_kernel::KeyCode;
    let week = Calendar::week().today(noon().date());
    let mut t = app(week, 80, 14);
    t.click(40, 6);
    for _ in 0..30 {
        t.press(KeyCode::Char('j'));
    }
    let bottom = t.screen();
    t.press(KeyCode::Char('k'));
    assert_ne!(t.screen(), bottom, "{bottom}");
}

/// `L` past the end of a wide graph stops there, so the first `H` after
/// pans back at once.
#[test]
fn a_graph_pans_back_at_the_first_h() {
    use i3tui_components::Graph;
    use i3tui_components::graph::State;
    use i3tui_kernel::KeyCode;
    let mut graph = Graph::new();
    for i in 0..12 {
        graph = graph.node(&format!("n{i}"), &format!("step {i}"), State::Done);
        if i > 0 {
            graph = graph.edge(&format!("n{}", i - 1), &format!("n{i}"));
        }
    }
    let mut t = app(graph, 60, 12);
    t.click(30, 5);
    for _ in 0..60 {
        t.press(KeyCode::Char('L'));
    }
    let end = t.screen();
    t.press(KeyCode::Char('H'));
    assert_ne!(t.screen(), end, "{end}");
}

/// A search finds a muted source's notifications in the list by time too,
/// as it does in groups.
#[test]
fn a_search_by_time_finds_a_muted_source() {
    use i3tui_kernel::{KeyCode, Mods};
    let lines = "{\"notify\": {\"level\": \"warn\", \"source\": \"disk\", \"text\": \"alpha\"}}\n\
                 {\"notify\": {\"level\": \"info\", \"source\": \"backup\", \"text\": \"beta\"}}\n";
    let centre = Notifications::new()
        .json_lines(Cursor::new(lines.as_bytes().to_vec()))
        .around(i3tui_components::Input::new(""));
    let mut t = app(centre, 70, 14);
    t.click(5, 1);
    for _ in 0..50 {
        t.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    t.press_with(KeyCode::Char('n'), Mods::ALT);
    assert!(t.screen().contains("beta"), "{}", t.screen());
    t.frame();
    t.press(KeyCode::Char('t'));
    assert!(t.screen().contains("by time"), "{}", t.screen());
    let row = t
        .screen()
        .lines()
        .position(|l| l.contains("beta"))
        .unwrap_or_default();
    t.click(30, u16::try_from(row).unwrap_or(0));
    t.press(KeyCode::Char('m'));
    assert!(!t.screen().contains("beta"), "{}", t.screen());
    t.press(KeyCode::Char('/'));
    t.type_text("beta");
    t.press(KeyCode::Enter);
    assert!(t.screen().contains("beta"), "{}", t.screen());
}

/// A card moved down its column is drawn there at once.
#[test]
fn a_card_moved_down_is_drawn_there() {
    use i3tui_components::Kanban;
    use i3tui_components::kanban::{Card, Column};
    use i3tui_kernel::{KeyCode, Mods};
    let board = Kanban::new().column(Column::new("a", "TODO")).cards([
        Card::new("A", "apple").column("a"),
        Card::new("B", "berry").column("a"),
    ]);
    let mut t = app(board, 40, 20);
    t.click(5, 3);
    t.press(KeyCode::Esc);
    t.press(KeyCode::Char('g'));
    t.press(KeyCode::Char('g'));
    t.press_with(KeyCode::Char('J'), Mods::ALT | Mods::SHIFT);
    let screen = t.screen();
    let (a, b) = (screen.find("apple"), screen.find("berry"));
    assert!(a.is_some() && b.is_some() && b < a, "{screen}");
}

/// What a terminal holding `bytes` copies after `keys` in command mode.
fn terminal_copies(bytes: &[u8], keys: &str) -> String {
    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_components::Terminal;
    use i3tui_components::terminal::TerminalCopied;
    use i3tui_kernel::{Handled, KeyCode, Mods};

    let copied: Rc<RefCell<String>> = Rc::default();
    let into = Rc::clone(&copied);
    let root = Element::from(Terminal::output(bytes.to_vec())).on::<TerminalCopied>(move |c| {
        into.borrow_mut().clone_from(&c.text);
        Handled::Yes
    });
    let mut t = app(root, 40, 8);
    t.click(5, 3);
    t.press_with(KeyCode::Esc, Mods::ALT);
    for c in keys.chars() {
        match c {
            '\n' => t.press(KeyCode::Enter),
            c => t.press(KeyCode::Char(c)),
        }
    }
    copied.borrow().clone()
}

/// The terminal's cursor is in cells, so a selection over wide letters
/// copies the letters under it, and `$` goes to the last of them.
#[test]
fn a_terminal_copies_wide_letters_by_cell() {
    let line = "漢字かな交じり文\r\n".as_bytes();
    assert_eq!(terminal_copies(line, "g0vlllly"), "漢字か");
    assert_eq!(terminal_copies(line, "g$vy"), "文");
}

/// A match found after wide letters puts the cursor on it.
#[test]
fn a_terminal_search_lands_on_the_match_after_wide_letters() {
    let line = "漢字needle\r\n".as_bytes();
    assert_eq!(terminal_copies(line, "g/needle\nv$y"), "needle");
    // `İ` is longer lowered, which mustn't move the match.
    let line = "İİ needle\r\n".as_bytes();
    assert_eq!(terminal_copies(line, "g/needle\nv$y"), "needle");
}

/// A tall form at the foot of a short pane, its select last.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn select_at_the_foot(cx: &mut i3tui_kernel::Cx, (): &()) -> Element {
    use i3tui_components::{Form, Input, Select, UseForm};
    let form = cx.use_form((String::new(), String::new(), String::new()));
    Form::new(&form)
        .field("A", Input::bind(form.field(|s| &mut s.0)))
        .field("B", Input::bind(form.field(|s| &mut s.1)))
        .field(
            "Region",
            Select::bind(form.field(|s| &mut s.2), ["eu", "us", "ap"]),
        )
        .into()
}

/// Over its field a select's list runs bottom up, so the arrows go the
/// way they point on the screen: `Up` to the option drawn above.
#[test]
fn a_select_open_above_follows_the_arrows() {
    use i3tui_kernel::{KeyCode, component};
    let pick = |arrow: KeyCode| {
        let mut t = app(component(select_at_the_foot, ()), 60, 10);
        t.click(10, 2);
        t.press(KeyCode::Tab);
        t.press(KeyCode::Tab);
        t.press(KeyCode::Enter);
        let open = t.screen();
        let (us, eu) = (open.find("us"), open.find("eu"));
        assert!(
            us.is_some() && eu.is_some() && us < eu,
            "not open above\n{open}"
        );
        t.press(arrow);
        t.press(KeyCode::Enter);
        t.screen()
    };
    let up = pick(KeyCode::Up);
    assert!(up.contains("us"), "{up}");
    let down = pick(KeyCode::Down);
    assert!(!down.contains("us"), "{down}");
}

/// A table scrolled to its last column fills its width with the columns
/// before it, leaving no empty room at the right.
#[test]
fn a_pinned_table_at_its_last_column_leaves_no_room() {
    use i3tui_components::{Column, StreamTable};
    use i3tui_kernel::KeyCode;
    let rows = (0..3).map(|i| {
        serde_json::json!({"key": format!("r{i}"), "pin": "pp", "aaaa": "aaaa", "bbbb": "bbbb", "cccc": "cccc", "dddd": "dddd", "eeee": "eeee"})
    });
    let columns = ["pin", "aaaa", "bbbb", "cccc", "dddd", "eeee"].map(|c| Column::new(c).width(8));
    let mut t = app(StreamTable::new(columns).rows(rows).pin_columns(1), 38, 8);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Down);
    for _ in 0..6 {
        t.press(KeyCode::Right);
    }
    let screen = t.screen();
    let row = screen
        .lines()
        .find(|l| l.contains("eeee") && l.contains("pp"))
        .unwrap_or("");
    // Room for the pin and three columns: pp, cccc, dddd and eeee.
    assert!(row.contains("cccc") && row.contains("dddd"), "{screen}");
}

/// With a field inside another shown on the rows, the row's level is
/// titled by that field, not the row's key.
#[test]
fn a_level_is_titled_by_a_nested_shown_field() {
    use i3tui_components::{Feed, List};
    use i3tui_kernel::KeyCode;
    let rows = [
        serde_json::json!({"key": "r1", "headline": "Probe opened", "author": {"name": "Ann Lee", "desk": "Autos"}}),
    ];
    let mut t = app(List::feed(Feed::rows(rows)).show("headline"), 70, 12);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    // To author, into it, then show its name on the rows.
    for key in [
        KeyCode::Char('j'),
        KeyCode::Enter,
        KeyCode::Char('a'),
        KeyCode::Char('d'),
    ] {
        t.press(key);
    }
    t.press(KeyCode::Esc);
    t.press(KeyCode::Esc);
    t.press(KeyCode::Enter);
    let screen = t.screen();
    assert!(
        screen.contains("│ Ann Lee") && !screen.contains("r1"),
        "{screen}"
    );
}

/// A time axis over years says the year, so two labels a year apart
/// never read the same.
#[test]
fn a_timeline_over_years_labels_its_axis_with_the_year() {
    use chrono::NaiveDate;
    use i3tui_components::{Span, Timeline};
    let at = |y| {
        NaiveDate::from_ymd_opt(y, 3, 1)
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .unwrap_or_default()
    };
    let spans = [Span::new("build", at(2024), at(2027))];
    let mut t = app(Timeline::new(spans).now(false), 60, 6);
    t.frame();
    let screen = t.screen();
    let axis = screen.lines().nth(1).unwrap_or("");
    assert!(axis.contains("2025") && axis.contains("2026"), "{screen}");
}

#[test]
fn a_table_beside_another_part_of_a_card_keeps_its_lines() {
    // A card's only child drew no lines of its own, and the word went to
    // everything under it: a StreamTable in a column with a heading lost its.
    use i3tui_components::{Card, Column, StreamTable};
    use serde_json::json;
    let table = || {
        StreamTable::new([Column::new("name")])
            .rows([json!({"name": "alpha"})])
            .title("Rows")
    };
    let column = i3tui_layout::Container::new()
        .child(i3tui_kernel::Text::new("heading"))
        .child(table());
    let mut t = app(Card::new().padding(0, 0).child(column), 40, 10);
    t.frame();
    t.frame();
    let screen = t.screen();
    let tops = |screen: &str| screen.lines().filter(|l| l.contains('┌')).count();
    assert_eq!(tops(&screen), 2, "the table's own top line:\n{screen}");
    // Alone in the card it still draws none: the card's lines are its.
    let mut t = app(Card::new().padding(0, 0).child(table()), 40, 10);
    t.frame();
    t.frame();
    let screen = t.screen();
    assert_eq!(tops(&screen), 1, "{screen}");
}

/// Shift+Tab from a tag input with chips leaves it, back to the field
/// before, as Tab leaves it the other way: `Left` steps onto the chips.
#[test]
fn shift_tab_leaves_a_tag_input_with_chips() {
    use i3tui_components::{Input, TagInput};
    use i3tui_kernel::{Children, KeyCode, Layout, Limits, Mods, Size, Stack};
    use ratatui_core::layout::Rect;
    /// Its children five rows each, one under the other.
    struct Fives;
    impl Layout for Fives {
        fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
            limits.max
        }
        fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
            for i in 0..u16::try_from(children.len()).unwrap_or(0) {
                out.push(Rect::new(area.x, area.y + i * 5, area.width, 5));
            }
        }
    }
    let form = Element::from(
        Stack::new()
            .child(Input::new("").label("Name"))
            .child(TagInput::new(["a".to_owned()]).label("Tags")),
    )
    .layout(Fives);
    let mut t = app(form, 30, 10);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    assert!(t.focused().unwrap_or_default().contains("TagInput"));
    t.press_with(KeyCode::BackTab, Mods::NONE);
    let focus = t.focused().unwrap_or_default();
    assert!(
        focus.contains("Input") && !focus.contains("TagInput"),
        "{focus}"
    );
}

/// End takes a range to its most though no step ends on it, and leaves it
/// there.
#[test]
fn a_range_reaches_a_most_between_steps() {
    use i3tui_components::Range;
    use i3tui_kernel::KeyCode;
    let mut t = app(Range::new(0.0..=10.0).step(3.0).show_value(true), 40, 3);
    t.press(KeyCode::Tab);
    for _ in 0..2 {
        t.press(KeyCode::End);
        assert!(t.screen().contains("  10"), "{}", t.screen());
    }
    // Back to the last step under it, by the wheel as by a key.
    t.press(KeyCode::Left);
    assert!(t.screen().contains("  9"), "{}", t.screen());
}

/// A form made too short for all its fields keeps the one typed in shown.
#[test]
fn a_form_made_short_shows_the_field_with_the_focus() {
    use i3tui_components::{Form, Input};
    use i3tui_kernel::KeyCode;
    use i3tui_kernel::testing::Step;
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn shown(cx: &mut i3tui_kernel::Cx, (): &()) -> Element {
        use i3tui_components::UseForm;
        let form = cx.use_form(Account::default());
        (0..6)
            .fold(Form::new(&form), |form, n| {
                form.field(format!("Field {n}"), Input::new(format!("value-{n}")))
            })
            .submit("Create")
            .into()
    }
    let mut t = app(i3tui_kernel::component(shown, ()), 60, 50);
    for _ in 0..5 {
        t.press(KeyCode::Tab);
    }
    t.type_text("zz");
    assert!(t.screen().contains("zz"), "{}", t.screen());
    t.apply(Step::Resize(60, 9));
    assert!(t.screen().contains("zz"), "{}", t.screen());
}

/// `text` pasted in `t`.
fn paste(t: &mut TestApp, text: &str) {
    let view = t.view();
    t.with(|kernel| kernel.event(view, i3tui_kernel::Event::Paste(text.into())));
    t.frame();
}

/// A paste searches a Select, opening it, and an Autocomplete's options.
#[test]
fn a_paste_goes_in_the_pickers_search() {
    use i3tui_components::{Autocomplete, Layers, Select};
    use i3tui_kernel::KeyCode;
    let options = ["paris", "tokyo", "berlin"];
    let mut t = app(Layers::new(Select::new(options).search(true)), 60, 14);
    t.press(KeyCode::Tab);
    paste(&mut t, "tok\n");
    let screen = t.screen();
    assert!(
        screen.contains("tokyo") && !screen.contains("berlin"),
        "{screen}"
    );
    let mut t = app(Layers::new(Autocomplete::new(options)), 60, 14);
    t.press(KeyCode::Tab);
    paste(&mut t, "tok\n");
    let screen = t.screen();
    assert!(
        screen.contains("tokyo") && !screen.contains("berlin"),
        "{screen}"
    );
}

/// An open list draws a character of several as one: an accent written
/// apart, an emoji joined of others.
#[test]
fn an_open_list_draws_joined_characters_whole() {
    use i3tui_components::{Layers, Select};
    use i3tui_kernel::KeyCode;
    let options = ["cafe\u{301} noir", "👨\u{200d}👩\u{200d}👧 home"];
    let mut t = app(Layers::new(Select::new(options)), 60, 14);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    for option in options {
        assert!(t.screen().contains(option), "{option:?}: {}", t.screen());
    }
}

/// A text area shorter than its text shows every character of its rows,
/// the scrollbar beside them.
#[test]
fn a_short_textarea_hides_no_column_under_its_scrollbar() {
    use i3tui_components::Textarea;
    let text: String = ('a'..='z').chain('A'..='Z').chain('0'..='9').collect();
    let t = app(Textarea::new(text.repeat(2)).rows(3).max_rows(20), 24, 6);
    let screen = t.screen();
    let shown: String = screen.chars().filter(char::is_ascii_alphanumeric).collect();
    assert!(
        !shown.is_empty() && text.repeat(2).contains(&shown),
        "{screen}"
    );
}

/// A narrow board shows a collapsed column's cards when the cursor is on
/// it, and a second search filters as it's typed.
#[test]
fn a_narrow_kanban_shows_a_collapsed_column_and_searches_again() {
    use i3tui_components::Kanban;
    use i3tui_components::kanban::{Card, Column};
    use i3tui_kernel::KeyCode;
    let board = Kanban::new()
        .column(Column::new("todo", "Todo"))
        .column(Column::new("done", "Done").collapsed(true))
        .cards([
            Card::new("a", "apple").column("todo"),
            Card::new("b", "pear").column("todo"),
            Card::new("c", "cherry").column("done"),
        ]);
    let mut t = app(board, 36, 24);
    t.press(KeyCode::Tab);
    t.type_text("/apple");
    t.press(KeyCode::Enter);
    t.type_text("/pear");
    t.frame();
    let screen = t.screen();
    let cards = screen.lines().take(20).collect::<String>();
    assert!(
        cards.contains("pear") && !cards.contains("apple"),
        "{screen}"
    );
    t.press(KeyCode::Esc);
    t.press(KeyCode::Esc);
    t.press(KeyCode::Char('l'));
    t.frame();
    let screen = t.screen();
    let cards = screen.lines().take(20).collect::<String>();
    assert!(
        cards.contains("cherry") && !cards.contains("apple"),
        "{screen}"
    );
}

/// Every level switched off shows no line.
#[test]
fn a_log_with_every_level_off_shows_none() {
    use i3tui_components::LogView;
    use i3tui_kernel::KeyCode;
    let mut t = app(LogView::new(["INFO alpha", "ERROR beta"]), 60, 8);
    assert!(frames_until(&mut t, "beta"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for key in ['e', 'w', 'i', 'd', 't'] {
        t.press(KeyCode::Char(key));
        t.frame();
    }
    let screen = t.screen();
    assert!(
        !screen.contains("alpha") && !screen.contains("beta"),
        "{screen}"
    );
}

/// A stepper left with fewer steps than the one it was on goes back.
#[test]
fn a_stepper_with_fewer_steps_goes_back() {
    use i3tui_components::{Step, Stepper};
    use i3tui_kernel::testing::Step as Do;
    use i3tui_kernel::{Cx, KeyCode, Mods, component};
    use std::time::Duration;
    #[derive(Clone, PartialEq)]
    struct Steps;
    fn shrinking(cx: &mut Cx, _: &Steps) -> i3tui_kernel::Element {
        let _ = cx.use_tick_when(Duration::from_secs(1), true);
        let n = if cx.now() >= Duration::from_secs(1) {
            3
        } else {
            5
        };
        (0..n)
            .fold(Stepper::new().linear(false), |s, i| {
                s.step(
                    Step::new(format!("step{i}"))
                        .content(i3tui_kernel::Text::new(format!("body{i}"))),
                )
            })
            .into()
    }
    let mut t = app(component(shrinking, Steps), 80, 12);
    t.press(KeyCode::Tab);
    for _ in 0..4 {
        t.press_with(KeyCode::Char('n'), Mods::CTRL);
    }
    assert!(t.screen().contains("body4"), "{}", t.screen());
    t.apply(Do::Advance(Duration::from_secs(1)));
    assert!(t.screen().contains("body2"), "{}", t.screen());
    t.press_with(KeyCode::Char('p'), Mods::CTRL);
    assert!(t.screen().contains("body1"), "{}", t.screen());
}

/// A viewer focused while its file is read has the focus once it's shown,
/// a Markdown file's view being another than the one that said `reading`.
#[test]
fn a_file_viewer_keeps_the_focus_as_its_file_arrives() {
    use i3tui_components::FileViewer;
    use i3tui_kernel::KeyCode;
    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    for name in ["a.md", "a.txt", "a.json", "a.csv"] {
        let file = dir.path().join(name);
        assert!(std::fs::write(&file, "[1, 2]\n\nneedle\n").is_ok());
        let mut t = app(FileViewer::new().path(&file), 60, 12);
        t.press(KeyCode::Tab);
        assert!(t.focused().is_some(), "{name}: {}", t.screen());
        assert!(frames_until(&mut t, "2"), "{name}: {}", t.screen());
        assert!(t.focused().is_some(), "{name}: {}", t.screen());
    }
}

/// The month's cursor on an event with no room shows it.
#[test]
fn a_calendar_s_month_shows_the_event_the_cursor_is_on() {
    use i3tui_components::calendar::Event;
    use i3tui_components::{Calendar, Date};
    use i3tui_kernel::KeyCode;
    let day = Date::from_ymd_opt(2026, 1, 14).unwrap_or_default();
    let events = (1..=8).map(|n| Event::new(format!("{n}"), format!("ev{n}"), "x").all_day(day));
    let mut t = app(
        Calendar::month().today(day).date(day).events(events),
        100,
        24,
    );
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    for _ in 0..12 {
        t.press(KeyCode::Char('j'));
        t.frame();
        if t.screen().contains("ev6") {
            return;
        }
    }
    panic!("{}", t.screen());
}

/// A menu bar's wide titles are drawn whole, one after another.
#[test]
fn a_menu_bar_draws_wide_titles_whole() {
    use i3tui_components::MenuBar;
    let t = app(MenuBar::new(["文件", "編集", "e\u{301}t"]), 40, 3);
    let screen = t.screen();
    let shown: String = screen.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(shown.starts_with("文件編集e\u{301}t"), "{screen}");
}
