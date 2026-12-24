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
