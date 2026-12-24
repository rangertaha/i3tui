//! What's clicked is what's under the pointer, and the cursor stays on
//! what it was on as a feed changes.

#![allow(clippy::unwrap_used, reason = "a test panics on it anyway")]

#[path = "support/app.rs"]
#[allow(dead_code)]
mod support;
use support::app;

use std::cell::RefCell;
use std::rc::Rc;

use chrono::NaiveDate;
use i3tui_components::calendar::Event as Meeting;
use i3tui_components::graph::{State, Zoom};
use i3tui_components::kanban::{Card, Column};
use i3tui_components::{Border, Calendar, DaySelected, Graph, Heatmap, Kanban};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Handled, KeyCode};

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
}

/// Where `text` is on the screen.
fn at(t: &TestApp, text: &str) -> (u16, u16) {
    let screen = t.screen();
    for (y, line) in screen.lines().enumerate() {
        if let Some(x) = line.find(text) {
            let x = line[..x].chars().count();
            return (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
        }
    }
    panic!("no {text}: {screen}");
}

/// With no border the days clicked were a cell off, most of them none.
#[test]
fn a_click_on_the_heatmap_picks_the_day_there_with_and_without_a_border() {
    for (border, edge) in [(Border::Auto, 1), (Border::None, 0)] {
        let picked = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&picked);
        // Weeks from Sunday, the 1st.
        let map = Heatmap::days((1..=28).map(|d| (day(d), 3)))
            .from(day(1))
            .to(day(28))
            .border(border);
        let root = Element::from(map).on(move |e: &DaySelected| {
            log.borrow_mut().push(e.date);
            Handled::No
        });
        let mut t = app(root, 40, 14);
        t.frame();
        // Five columns of day names, a row of months, two columns a week.
        t.click(edge + 5, edge + 1);
        t.frame();
        t.click(edge + 5 + 2, edge + 1 + 2);
        t.frame();
        assert_eq!(*picked.borrow(), [day(1), day(10)], "{}", t.screen());
    }
}

fn board() -> Kanban {
    Kanban::new()
        .column(Column::new("todo", "To do"))
        .column(Column::new("doing", "Doing"))
        .cards([
            Card::new("a", "First")
                .column("todo")
                .description("the first one"),
            Card::new("b", "Second").column("doing"),
        ])
}

/// The panel covers the second column: a click there took the card under
/// it.
#[test]
fn a_click_on_an_open_card_s_panel_goes_no_further() {
    let mut t = app(board(), 80, 20);
    t.frame();
    let under = at(&t, "Second");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    assert!(t.screen().contains("the first one"), "{}", t.screen());
    t.click(under.0, under.1);
    t.frame();
    t.frame();
    assert!(t.screen().contains("the first one"), "{}", t.screen());
}

/// Two in one hour were written over each other.
#[test]
fn two_events_in_an_hour_don_t_mix_their_titles() {
    let on = |h: u32, m: u32| day(5).and_hms_opt(h, m, 0).unwrap();
    let week = Calendar::week().today(day(5)).date(day(5)).events([
        Meeting::new("a", "Planning all", "meeting").at(on(9, 0), on(10, 0)),
        Meeting::new("b", "Retro", "meeting").at(on(9, 30), on(10, 0)),
    ]);
    let mut t = app(week, 140, 30);
    t.frame();
    let (x, y) = at(&t, "Retro");
    let screen = t.screen();
    let line = screen.lines().nth(usize::from(y)).unwrap();
    let after: String = line.chars().skip(usize::from(x) + 5).take(6).collect();
    assert_eq!(after.trim(), "", "{screen}");
}

/// Zoomed, the pane stayed where it was and the cursor's node left it.
#[test]
fn a_zoom_keeps_the_cursor_s_node_in_view() {
    // Its rows, without the bar, which names it too.
    let drawn = |t: &TestApp| t.screen().lines().take(10).collect::<String>();
    let mut graph = Graph::new().zoom(Zoom::Boxes);
    for i in 0..12 {
        graph = graph.node(&format!("n{i}"), &format!("step{i}"), State::Done);
        if i > 0 {
            graph = graph.edge(&format!("n{}", i - 1), &format!("n{i}"));
        }
    }
    let mut t = app(graph, 60, 12);
    t.press(KeyCode::Tab);
    for _ in 0..11 {
        t.press(KeyCode::Char('l'));
        t.frame();
    }
    assert!(drawn(&t).contains("step11"), "{}", t.screen());
    t.press(KeyCode::Char('-'));
    t.frame();
    t.frame();
    assert!(drawn(&t).contains("step11"), "{}", t.screen());
}

fn all_day(n: u32, d: u32) -> Meeting {
    Meeting::new(format!("e{n:02}"), format!("whole{n:02}"), "deadline").all_day(day(d))
}

/// `j` stepped onto them in the week, where they weren't drawn.
#[test]
fn all_day_events_show_in_the_week_and_are_clicked_there() {
    let on = |h: u32| day(5).and_hms_opt(h, 0, 0).unwrap();
    let mut events: Vec<Meeting> = (0..5).map(|n| all_day(n, 5)).collect();
    events.push(Meeting::new("m", "Standup", "meeting").at(on(9), on(10)));
    let week = Calendar::week().today(day(5)).date(day(5)).events(events);
    let mut t = app(week, 140, 24);
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("all day"), "{screen}");
    assert!(screen.contains("whole02"), "{screen}");
    assert!(!screen.contains("whole03"), "three rows of them: {screen}");
    // Its hour still beside its row.
    let line = screen.lines().find(|l| l.contains("Standup")).unwrap();
    assert!(line.contains("09:00"), "{screen}");
    let (x, y) = at(&t, "whole01");
    t.click(x, y);
    t.frame();
    t.frame();
    assert!(t.screen().contains("Esc close"), "{}", t.screen());
    // The cursor on one past the third brings it in view.
    t.press(KeyCode::Esc);
    for _ in 0..3 {
        t.press(KeyCode::Char('j'));
    }
    t.frame();
    t.frame();
    let screen = t.screen();
    assert_eq!(
        screen.matches("whole04").count(),
        2,
        "there and on the bar: {screen}"
    );
    assert!(!screen.contains("all day to"), "{screen}");
}

/// On a day longer than the pane the cursor went off the bottom.
#[test]
fn the_agenda_scrolls_to_the_cursor() {
    let agenda = Calendar::agenda()
        .today(day(5))
        .date(day(5))
        .events((0..30).map(|n| all_day(n, 5)));
    let mut t = app(agenda, 80, 12);
    t.press(KeyCode::Tab);
    for _ in 0..30 {
        t.press(KeyCode::Char('j'));
        t.frame();
    }
    t.frame();
    assert!(t.screen().contains("whole29"), "{}", t.screen());
}

/// On a narrow board a click on a column's tab folded it away.
#[test]
fn a_click_on_a_tab_of_a_narrow_board_shows_its_column() {
    let mut t = app(board(), 36, 12);
    t.frame();
    assert!(!t.screen().contains("Second"), "{}", t.screen());
    let (x, y) = at(&t, "Doing");
    t.click(x, y);
    t.frame();
    assert!(t.screen().contains("Second"), "{}", t.screen());
}

/// The wheel at the end of a column told of the same card at each notch.
#[test]
fn the_wheel_tells_of_a_card_once() {
    use i3tui_components::kanban::CardSelected;
    use i3tui_kernel::testing::Step;
    let told = Rc::new(RefCell::new(0));
    let log = Rc::clone(&told);
    let root = Element::from(board()).on(move |_: &CardSelected| {
        *log.borrow_mut() += 1;
        Handled::No
    });
    let mut t = app(root, 90, 12);
    t.frame();
    let (x, y) = at(&t, "First");
    t.click(x, y);
    t.frame();
    let before = *told.borrow();
    for _ in 0..3 {
        t.apply(Step::Wheel { x, y, down: false });
        t.frame();
    }
    assert_eq!(*told.borrow(), before);
}

/// Every node was marked new once the feed sent all its rows again.
#[test]
fn only_a_node_added_is_new_when_the_rows_all_come_again() {
    use i3tui_components::{Feed, feed_channel};
    use serde_json::json;
    let node = |k: &str| json!({"key": k, "label": k, "state": "done"});
    let (send, rows) = feed_channel();
    send.send(json!({"rows": [node("one"), node("two"), node("three")]}));
    let mut t = app(
        Graph::new().feed(Feed::stream(rows)).zoom(Zoom::Boxes),
        100,
        20,
    );
    assert!(support::frames_until(&mut t, "three"), "{}", t.screen());
    send.send(json!({"rows": [node("one"), node("two"), node("four")]}));
    assert!(support::frames_until(&mut t, "four"), "{}", t.screen());
    let screen = t.screen();
    assert!(screen.contains("1 new: four"), "{screen}");
}

/// A long label took the whole width and left no axis.
#[test]
fn a_long_label_leaves_room_for_the_timeline() {
    use i3tui_components::{Span, Timeline};
    let on = |h: u32| day(5).and_hms_opt(h, 0, 0).unwrap();
    let line = Timeline::new([Span::new(&"long ".repeat(30), on(9), on(12))]);
    let mut t = app(line, 100, 8);
    t.frame();
    assert!(t.screen().contains("10:00"), "{}", t.screen());
}

/// The outline showed a long document's first headings only.
#[test]
fn the_outline_follows_a_long_document() {
    use i3tui_components::Markdown;
    let parts: Vec<String> = (0..40)
        .map(|n| format!("# Part {n:02}\n\nsome text\n\n"))
        .collect();
    let text = parts.concat();
    let mut t = app(Markdown::new(text), 140, 14);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('G'));
    t.frame();
    // The heading above the top line, only in the outline.
    let screen = t.screen();
    assert!(screen.contains("Outline"), "{screen}");
    assert!(screen.contains("Part 36"), "{screen}");
}

/// The search went by the tiles' keys, not by what they say.
#[test]
fn a_treemap_is_searched_by_the_names_shown() {
    use i3tui_components::{TileSelected, Treemap};
    let told = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&told);
    let map = Treemap::new([("k1", "Apple", 5.0), ("k2", "Banana", 4.0)])
        .weight(|t: &(&str, &str, f64)| t.2)
        .label(|t| t.0.to_owned())
        .name(|t| t.1.to_owned());
    let root = Element::from(map).on(move |e: &TileSelected| {
        log.borrow_mut().push(e.key.clone());
        Handled::No
    });
    let mut t = app(root, 60, 16);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('/'));
    t.type_text("ban");
    t.frame();
    assert_eq!(told.borrow().last().map(String::as_str), Some("k2"));
}

/// What was cut from a password could be put back, and an emptied one
/// undone.
#[test]
fn a_password_is_not_kept_to_undo() {
    use i3tui_components::{Input, InputKind};
    use i3tui_kernel::Mods;
    use i3tui_kernel::testing::Step;
    let mut t = app(Input::new("").kind(InputKind::Password), 40, 5);
    t.press(KeyCode::Tab);
    t.type_text("hunter2");
    t.frame();
    assert!(t.screen().contains("•"), "{}", t.screen());
    // Cut, then put back, then undone.
    t.apply(Step::Key(KeyCode::Char('u'), Mods::CTRL));
    for c in ['y', 'z'] {
        t.apply(Step::Key(KeyCode::Char(c), Mods::CTRL));
        t.frame();
        assert!(!t.screen().contains("•"), "Ctrl-{c}: {}", t.screen());
    }
}

/// A tile heard on the channel but folded into `N more` put the cursor
/// on the biggest tile, another instrument.
#[test]
fn a_folded_tile_heard_on_the_channel_opens_its_group() {
    use i3tui_components::Treemap;
    use i3tui_fdc3::{Channel, Context, Fdc3, UseFdc3 as _};
    use i3tui_kernel::{Cx, component};
    use serde_json::json;
    #[allow(clippy::trivially_copy_pass_by_ref, reason = "a component's props")]
    fn beside(cx: &mut Cx, (): &()) -> Element {
        let desktop = cx.use_fdc3();
        let tiles = (0..40).map(|n| (format!("T{n:02}"), if n == 0 { 900.0 } else { 1.0 }));
        let map = Treemap::new(tiles)
            .weight(|t: &(String, f64)| t.1)
            .label(|t| t.0.clone())
            .group(|_| "tech".to_owned());
        Element::from(i3tui_kernel::Stack::new().child(map)).on_key(move |key| {
            if key.code != KeyCode::Char('!') {
                return Handled::No;
            }
            let said = json!({"type": "fdc3.instrument", "id": {"ticker": "T33"}});
            if let Ok(context) = Context::try_from(said) {
                desktop.broadcast(context);
            }
            Handled::Yes
        })
    }
    let mut kernel = i3tui_kernel::Kernel::new();
    kernel
        .module(Fdc3::default().channel(Channel::Red))
        .unwrap();
    let mut t = TestApp::from_kernel(kernel, component(beside, ())).size(60, 16);
    t.press(KeyCode::Tab);
    t.frame();
    assert!(!t.screen().contains("T33"), "{}", t.screen());
    t.press(KeyCode::Char('!'));
    t.frame();
    t.frame();
    assert!(t.screen().contains("T33"), "{}", t.screen());
}
