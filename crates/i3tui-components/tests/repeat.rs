//! `.` in components as they are: an action that asks asks again, and a
//! count typed into a table counts for it.

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Column, DataTable, List, ListItem, MemorySource};
use i3tui_kernel::KeyCode;
use serde_json::json;

#[test]
fn a_tables_delete_asks_again() {
    let rows = (0..9).map(|i| json!({"key": format!("k{i}"), "name": format!("row {i}")}));
    let table = DataTable::new([Column::new("Name")], MemorySource::new(rows)).editable(true);
    let mut t = app(table, 70, 8);
    assert!(frames_until(&mut t, "row 1 of 9"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('D'));
    // The answer isn't the action, the delete is.
    t.press(KeyCode::Char('y'));
    assert!(frames_until(&mut t, "of 8"), "{}", t.screen());
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('.'));
    assert!(frames_until(&mut t, "delete row k"), "{}", t.screen());
    // Nor does it answer.
    t.press(KeyCode::Char('.'));
    assert!(frames_until(&mut t, "kept k"), "{}", t.screen());
    assert!(t.screen().contains("of 8"), "{}", t.screen());
}

#[test]
fn a_list_row_is_picked_again_as_many_times_as_counted() {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&picked);
    let items = ["a", "b", "c"].map(ListItem::new);
    let list = List::new(items).on_pick(move |key| log.borrow_mut().push(key.to_owned()));
    let mut t = app(list, 30, 8);
    assert!(frames_until(&mut t, "c"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('.'));
    // The list keeps its own count.
    t.press(KeyCode::Char('2'));
    t.press(KeyCode::Char('.'));
    assert_eq!(*picked.borrow(), ["0", "1", "1", "1"]);
}
