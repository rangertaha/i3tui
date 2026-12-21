//! Clicks and the wheel, end to end: crossterm's events go into the
//! runner's queue and through its loop, as a terminal's would, to a
//! kernel app and to kernel components hosted in tiled panes.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]
#![allow(dead_code, unreachable_pub)]

#[path = "../examples/support/mod.rs"]
mod support;

use i3tui_app::App;
use i3tui_app::testing::Terminal;
use i3tui_components::{
    Border, Button, Card, Column, List, ListItem, Offcanvas, Overlays, RuntimeUi, StreamTable,
};
use i3tui_kernel::{Cx, Element, Stack, Text, component};
use i3tui_layout::{Col, Row};
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use serde_json::json;

fn fruit() -> List {
    List::new(
        [
            "Apple", "Banana", "Cherry", "Damson", "Elder", "Fig", "Grape", "Hazel", "Ice",
            "Jujube", "Kiwi", "Lime", "Mango", "Nectar", "Olive", "Peach",
        ]
        .map(ListItem::new),
    )
    .border(Border::None)
}

fn people() -> StreamTable {
    StreamTable::new([Column::new("Name"), Column::new("Town").fill()])
        .rows([
            json!({"key": "ada", "name": "Ada", "town": "Lagos"}),
            json!({"key": "bo", "name": "Bo", "town": "Malmo"}),
            json!({"key": "chen", "name": "Chen", "town": "Wuhan"}),
        ])
        .border(Border::None)
}

/// A page as the trading desk lays one out: cards side by side, under a
/// closed panel in a stack, and the quit dialog around it all.
fn page(cx: &mut Cx, _: &()) -> Element {
    let pressed = cx.use_state(|| 0u32);
    let picked = cx.use_state(String::new);
    let (on_fruit, on_people) = (picked, picked);
    let cards = Row::new()
        .child(
            Col::new(4).child(
                Card::new()
                    .title("Fruit")
                    .child(fruit().on_select(move |key| on_fruit.set(format!("fruit {key}")))),
            ),
        )
        .child(
            Col::new(4).child(
                Card::new()
                    .title("People")
                    .child(people().on_select(move |key| on_people.set(format!("person {key}")))),
            ),
        )
        .child(
            Col::new(4).child(
                Card::new()
                    .title("Press")
                    .child(Button::new("Press me").on_press(move || pressed.set(pressed.get() + 1)))
                    .child(Text::new(format!("pressed {}", pressed.get())))
                    .child(Text::new(format!("picked {}", picked.get()))),
            ),
        );
    let panel = Offcanvas::new(Text::new("units"))
        .title("Units")
        .open(false);
    Stack::new().child(cards).child(panel).into()
}

fn desk() -> Terminal {
    let builder = App::builder()
        .module(Overlays)
        .module(RuntimeUi)
        .root(component(page, ()));
    match Terminal::app(builder, 100, 12) {
        Ok(terminal) => terminal,
        Err(why) => panic!("the app builds: {why}"),
    }
}

fn tiled() -> Terminal {
    let registry = support::Registry::new(vec![
        ("fruit", "Fruit", |_| {
            Box::new(support::pane("Fruit", fruit()))
        }),
        ("people", "People", |_| {
            Box::new(support::pane("People", people()))
        }),
    ]);
    let mut demo = support::Demo::new(registry, "", "");
    demo.command("open fruit");
    demo.command("open people");
    Terminal::tiled(demo, 100, 14)
}

/// Whether `screen` shows the cursor on `row`.
fn on(screen: &str, row: &str) -> bool {
    screen.contains(&format!("▌{row}"))
}

#[test]
fn a_click_picks_a_list_row_and_a_table_row_in_cards() {
    let mut t = desk();
    t.click(4, 3);
    let shown = t.screen();
    assert!(on(&shown, "Cherry"), "{shown}");
    assert!(shown.contains("picked fruit"), "{shown}");
    t.click(38, 3);
    let shown = t.screen();
    assert!(on(&shown, "Chen"), "{shown}");
    assert!(shown.contains("picked person chen"), "{shown}");
}

#[test]
fn a_click_on_a_card_without_focus_takes_the_keys_there() {
    let mut t = desk();
    t.click(38, 2);
    t.key(KeyCode::Down, KeyModifiers::NONE);
    let shown = t.screen();
    assert!(on(&shown, "Chen"), "the table has the keys now: {shown}");
    assert!(on(&shown, "Apple"), "the list kept its row: {shown}");
}

#[test]
fn a_click_inside_a_card_presses_its_button() {
    let mut t = desk();
    t.click(70, 1);
    let shown = t.screen();
    assert!(shown.contains("pressed 1"), "{shown}");
}

#[test]
fn the_wheel_scrolls_the_list_under_the_pointer() {
    let mut t = desk();
    for _ in 0..6 {
        t.wheel(4, 5, true);
    }
    let shown = t.screen();
    assert!(!shown.contains("Apple"), "{shown}");
    assert!(shown.contains("Kiwi"), "{shown}");
}

#[test]
fn a_click_on_a_tiled_pane_without_focus_picks_its_row_and_takes_the_keys() {
    let mut t = tiled();
    let shown = t.screen();
    assert!(shown.trim_end().ends_with("New pane: People"), "{shown}");
    t.click(1, 3);
    let shown = t.screen();
    assert!(on(&shown, "Cherry"), "{shown}");
    t.key(KeyCode::Down, KeyModifiers::NONE);
    let shown = t.screen();
    assert!(
        on(&shown, "Damson"),
        "the fruit pane has the keys now: {shown}"
    );
    assert!(on(&shown, "Ada"), "the people pane kept its row: {shown}");
}

#[test]
fn a_click_on_a_table_row_in_a_tiled_pane_picks_it() {
    let mut t = tiled();
    t.click(51, 4);
    let shown = t.screen();
    assert!(on(&shown, "Chen"), "{shown}");
}

#[test]
fn the_wheel_scrolls_a_tiled_pane_under_the_pointer() {
    let mut t = tiled();
    for _ in 0..6 {
        t.wheel(5, 6, true);
    }
    let shown = t.screen();
    assert!(!shown.contains("Apple"), "{shown}");
    assert!(shown.contains("Peach"), "{shown}");
}
