//! The data table: each bug found in it, or way it was asked to work,
//! kept with its test. `make component C=data_table` runs these.

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use i3tui_components::{
    Changed, Column, DataSource, DataTable, Dir, MemorySource, Page, Query, StreamTable,
    TableEvent, TableLayout, Watch,
};
use i3tui_kernel::KeyCode;
use serde_json::{Map, Value, json};

/// `n` rows, `key` and `n` from 0.
fn numbers(n: usize) -> MemorySource {
    MemorySource::new(
        (0..n).map(|i| json!({"key": format!("k{i}"), "n": i, "name": format!("row {i}")})),
    )
}

fn columns() -> [Column; 2] {
    [Column::new("Name"), Column::number("N")]
}

/// A source that counts the rows it hands out.
struct Counting {
    inner: MemorySource,
    rows: Arc<AtomicUsize>,
}

impl DataSource for Counting {
    fn query(&self, query: &Query) -> Result<Page, String> {
        let page = self.inner.query(query)?;
        self.rows.fetch_add(page.rows.len(), Ordering::SeqCst);
        Ok(page)
    }
    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        self.inner.update(key, changes)
    }
    fn insert(&self, row: &Value) -> Result<Value, String> {
        self.inner.insert(row)
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.inner.delete(key)
    }
}

/// A source whose every query fails.
struct Down;

impl DataSource for Down {
    fn query(&self, _: &Query) -> Result<Page, String> {
        Err("the service is down".into())
    }
    fn update(&self, _: &str, _: &Map<String, Value>) -> Result<Value, String> {
        Err("down".into())
    }
    fn insert(&self, _: &Value) -> Result<Value, String> {
        Err("down".into())
    }
    fn delete(&self, _: &str) -> Result<(), String> {
        Err("down".into())
    }
}

/// A source that answers only once let go.
struct Held {
    inner: MemorySource,
    gate: Arc<Mutex<()>>,
}

impl DataSource for Held {
    fn query(&self, query: &Query) -> Result<Page, String> {
        let _open = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        self.inner.query(query)
    }
    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        self.inner.update(key, changes)
    }
    fn insert(&self, row: &Value) -> Result<Value, String> {
        self.inner.insert(row)
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.inner.delete(key)
    }
}

/// Rows that change by themselves, slow to watch: how many times they'd
/// been asked for by the time they were watched.
struct SlowToWatch {
    inner: MemorySource,
    asked: Arc<AtomicUsize>,
    before: Arc<AtomicUsize>,
}

impl DataSource for SlowToWatch {
    fn query(&self, query: &Query) -> Result<Page, String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.inner.query(query)
    }
    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        self.inner.update(key, changes)
    }
    fn insert(&self, row: &Value) -> Result<Value, String> {
        self.inner.insert(row)
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.inner.delete(key)
    }
    fn watch(&self, changed: Changed) -> Option<Watch> {
        std::thread::sleep(std::time::Duration::from_millis(50));
        self.before
            .fetch_add(self.asked.load(Ordering::SeqCst), Ordering::SeqCst);
        self.inner.watch(changed)
    }
}

/// The rows are watched before they're first asked for: a change between
/// the two was missed, and the table stayed as it was till the next one.
#[test]
fn rows_are_watched_before_theyre_asked_for() {
    let (asked, before) = (Arc::default(), Arc::default());
    let source = SlowToWatch {
        inner: numbers(3),
        asked: Arc::clone(&asked),
        before: Arc::clone(&before),
    };
    let mut t = app(DataTable::new(columns(), source), 50, 8);
    assert!(frames_until(&mut t, "of 3"), "{}", t.screen());
    assert_eq!(before.load(Ordering::SeqCst), 0);
    assert!(asked.load(Ordering::SeqCst) > 0);
}

/// A page on its way is work under way, so what waits for the kernel to
/// be idle, a picture say, has the rows.
#[test]
fn a_page_on_its_way_keeps_the_kernel_from_idle() {
    let gate = Arc::new(Mutex::new(()));
    let closed = gate.lock().unwrap_or_else(PoisonError::into_inner);
    let source = Held {
        inner: numbers(3),
        gate: Arc::clone(&gate),
    };
    let mut t = app(DataTable::new(columns(), source), 50, 8);
    for _ in 0..5 {
        t.frame();
    }
    assert!(!t.with(|k| k.is_idle()), "{}", t.screen());
    drop(closed);
    assert!(frames_until(&mut t, "of 3"), "{}", t.screen());
}

/// The first rows show once their page is in, with where you are.
#[test]
fn the_first_rows_show_with_where_you_are() {
    let mut t = app(DataTable::new(columns(), numbers(100_000)), 50, 8);
    assert!(frames_until(&mut t, "row 1 of 100,000"), "{}", t.screen());
    let screen = t.screen();
    assert!(
        screen.contains("NAME") && screen.contains("row 0") && screen.contains("row 5"),
        "{screen}"
    );
}

/// Going to the end of a hundred thousand rows fetches the pages there,
/// not the ones on the way.
#[test]
fn the_end_of_a_long_table_fetches_only_the_pages_there() {
    let rows = Arc::new(AtomicUsize::new(0));
    let source = Counting {
        inner: numbers(100_000),
        rows: Arc::clone(&rows),
    };
    let mut t = app(DataTable::new(columns(), source), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('G'));
    assert!(frames_until(&mut t, "row 99999"), "{}", t.screen());
    assert!(
        t.screen().contains("row 100,000 of 100,000"),
        "{}",
        t.screen()
    );
    let fetched = rows.load(Ordering::SeqCst);
    assert!(fetched <= 400, "fetched {fetched} rows");
}

/// Moving down past the view scrolls it, and the wheel moves three rows.
#[test]
fn the_cursor_scrolls_the_view() {
    let mut t = app(DataTable::new(columns(), numbers(1_000)), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for _ in 0..10 {
        t.press(KeyCode::Char('j'));
    }
    assert!(frames_until(&mut t, "row 11 of 1,000"), "{}", t.screen());
    assert!(
        t.screen().contains("row 10") && !t.screen().contains("row 2 "),
        "{}",
        t.screen()
    );
    t.press(KeyCode::PageUp);
    assert!(frames_until(&mut t, "row 5 of 1,000"), "{}", t.screen());
}

/// The source sorts: the table shows the order it asked for.
#[test]
fn the_source_sorts_as_asked() {
    let table = DataTable::new(columns(), numbers(500)).sorted_by("n", Dir::Desc);
    let mut t = app(table, 50, 8);
    assert!(frames_until(&mut t, "row 499"), "{}", t.screen());
    assert!(!t.screen().contains("row 0 "), "{}", t.screen());
}

/// Enter gives the row's key.
#[test]
fn enter_gives_the_rows_key() {
    let picked = Rc::new(RefCell::new(String::new()));
    let put = Rc::clone(&picked);
    let table =
        DataTable::new(columns(), numbers(50)).on_select(move |key| *put.borrow_mut() = key);
    let mut t = app(table, 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Enter);
    assert_eq!(*picked.borrow(), "k2");
}

/// Enter on a cell, or a click on one, gives its row and column.
#[test]
fn a_cell_picked_gives_its_row_and_column() {
    let picked = Rc::new(RefCell::new(Vec::<(String, String)>::new()));
    let put = Rc::clone(&picked);
    let table = DataTable::new(columns(), numbers(50))
        .on_submit(move |row, col| put.borrow_mut().push((row, col)));
    let mut t = app(table, 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Enter);
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Enter);
    mouse(&mut t, i3tui_kernel::MouseKind::Down, 1, 3);
    t.frame();
    let want = [("k1", "name"), ("k1", "n"), ("k2", "name")];
    let want: Vec<(String, String)> = want
        .iter()
        .map(|(r, c)| ((*r).into(), (*c).into()))
        .collect();
    assert_eq!(*picked.borrow(), want);
}

/// A double click on a row picks it, as Enter does; one click doesn't.
#[test]
fn a_double_click_picks_the_row() {
    let picked = Rc::new(RefCell::new(Vec::<String>::new()));
    let put = Rc::clone(&picked);
    let table =
        DataTable::new(columns(), numbers(50)).on_select(move |row| put.borrow_mut().push(row));
    let mut t = app(table, 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    mouse(&mut t, i3tui_kernel::MouseKind::Down, 1, 3);
    t.frame();
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    mouse(&mut t, i3tui_kernel::MouseKind::Down, 1, 3);
    t.frame();
    assert_eq!(*picked.borrow(), ["k2"]);
}

/// The cursor's row is told as it comes to each, the first included.
#[test]
fn the_cursors_row_is_told_as_it_moves() {
    let seen = Rc::new(RefCell::new(Vec::<String>::new()));
    let put = Rc::clone(&seen);
    let table =
        DataTable::new(columns(), numbers(50)).on_cursor(move |key| put.borrow_mut().push(key));
    let mut t = app(table, 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.frame();
    t.press(KeyCode::Char('j'));
    t.frame();
    assert_eq!(*seen.borrow(), ["k0", "k1", "k2"]);
}

/// The cursor's row and the total are told as it moves.
#[test]
fn the_cursors_place_and_the_total_are_told() {
    let seen = Rc::new(RefCell::new(Vec::<(usize, usize)>::new()));
    let put = Rc::clone(&seen);
    let table = DataTable::new(columns(), numbers(50))
        .on_position(move |at, of| put.borrow_mut().push((at, of)));
    let mut t = app(table, 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.frame();
    assert_eq!(*seen.borrow(), [(1, 50), (2, 50)]);
}

/// A source that fails says why once, on the status line, not on every
/// row.
#[test]
fn a_failing_source_says_why_once() {
    let mut t = app(DataTable::new(columns(), Down), 60, 8);
    assert!(
        frames_until(&mut t, "the service is down"),
        "{}",
        t.screen()
    );
    assert_eq!(
        t.screen().matches("the service is down").count(),
        1,
        "{}",
        t.screen()
    );
}

/// With `on_error` the app is told once and the table leaves the reason
/// to it; when the rows come back it's told they did.
#[test]
fn a_failing_source_is_told_once_to_on_error() {
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Option<String>>::new()));
    let seen = std::rc::Rc::clone(&told);
    let table = DataTable::new(columns(), Down).on_error(move |why| seen.borrow_mut().push(why));
    let mut t = app(table, 60, 8);
    for _ in 0..20 {
        t.frame();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(*told.borrow(), [Some("the service is down".to_owned())]);
    assert!(
        !t.screen().contains("the service is down"),
        "{}",
        t.screen()
    );
}

/// No rows says so.
#[test]
fn no_rows_says_so() {
    let mut t = app(DataTable::new(columns(), numbers(0)), 50, 6);
    assert!(frames_until(&mut t, "no rows"), "{}", t.screen());
}

/// Rows on their way show as `…`, then as themselves.
#[test]
fn rows_on_their_way_show_as_placeholders() {
    let gate = Arc::new(Mutex::new(()));
    let closed = gate.lock().unwrap_or_else(PoisonError::into_inner);
    let source = Held {
        inner: numbers(30),
        gate: Arc::clone(&gate),
    };
    let mut t = app(DataTable::new(columns(), source), 50, 6);
    t.frame();
    assert!(
        t.screen().contains('…') && t.screen().contains("fetching"),
        "{}",
        t.screen()
    );
    drop(closed);
    assert!(frames_until(&mut t, "row 1 of 30"), "{}", t.screen());
    assert!(!t.screen().contains('…'), "{}", t.screen());
}

/// `s` asks the source for the cursor's column in order, then the other
/// way; the heading says which.
#[test]
fn s_sorts_the_cursors_column_in_the_source() {
    let mut t = app(DataTable::new(columns(), numbers(500)), 50, 8);
    assert!(frames_until(&mut t, "row 1 of 500"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Char('s'));
    t.press(KeyCode::Char('s'));
    assert!(frames_until(&mut t, "row 499"), "{}", t.screen());
    assert!(t.screen().contains("N ▼"), "{}", t.screen());
}

/// A search and a filter are asked of the source on Enter, and narrow
/// the rows; `F` brings them all back.
#[test]
fn search_and_filter_narrow_the_rows_in_the_source() {
    let mut t = app(DataTable::new(columns(), numbers(500)), 60, 8);
    assert!(frames_until(&mut t, "row 1 of 500"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for c in "/row 42".chars() {
        t.press(KeyCode::Char(c));
    }
    assert!(t.screen().contains("/row 42▏"), "{}", t.screen());
    t.press(KeyCode::Enter);
    // row 42 and row 420 to 429.
    assert!(frames_until(&mut t, "row 1 of 11"), "{}", t.screen());
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Char('f'));
    for c in "425".chars() {
        t.press(KeyCode::Char(c));
    }
    t.press(KeyCode::Enter);
    assert!(frames_until(&mut t, "row 1 of 1 "), "{}", t.screen());
    assert!(
        t.screen().contains("N≈") && t.screen().contains("row 425"),
        "{}",
        t.screen()
    );
    t.press(KeyCode::Char('F'));
    assert!(frames_until(&mut t, "row 1 of 500"), "{}", t.screen());
}

/// A click on a heading sorts by it.
#[test]
fn a_click_on_a_heading_sorts_by_it() {
    let mut t = app(DataTable::new(columns(), numbers(300)), 50, 8);
    assert!(frames_until(&mut t, "row 1 of 300"), "{}", t.screen());
    // The N column is the last 10 of the 50 cells.
    t.apply(i3tui_kernel::testing::Step::Click(45, 0));
    t.apply(i3tui_kernel::testing::Step::Click(45, 0));
    assert!(frames_until(&mut t, "row 299"), "{}", t.screen());
}

/// While the source works out a new order, the rows shown stay, and the
/// line under them says the new order is on its way.
#[test]
fn the_old_rows_stay_while_a_new_order_is_asked_for() {
    let gate = Arc::new(Mutex::new(()));
    let source = Held {
        inner: numbers(300),
        gate: Arc::clone(&gate),
    };
    let mut t = app(DataTable::new(columns(), source), 50, 8);
    assert!(frames_until(&mut t, "row 1 of 300"), "{}", t.screen());
    let closed = gate.lock().unwrap_or_else(PoisonError::into_inner);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Char('s'));
    t.press(KeyCode::Char('s'));
    t.frame();
    let screen = t.screen();
    let placeholders = screen.lines().skip(1).take(6).any(|l| l.contains('…'));
    assert!(screen.contains("row 3") && !placeholders, "{screen}");
    assert!(screen.contains("asking for the new order"), "{screen}");
    drop(closed);
    assert!(frames_until(&mut t, "row 299"), "{}", t.screen());
    assert!(!t.screen().contains("asking"), "{}", t.screen());
}

/// Headings are upper case unless asked otherwise.
#[test]
fn headings_are_upper_case_unless_asked_not_to_be() {
    let mut t = app(
        DataTable::new(columns(), numbers(10)).upper_headings(false),
        50,
        6,
    );
    assert!(frames_until(&mut t, "row 1 of 10"), "{}", t.screen());
    assert!(t.screen().starts_with("Name"), "{}", t.screen());
}

/// With autofocus its keys work at once, without Tab first.
#[test]
fn autofocus_takes_the_keys_at_once() {
    let mut t = app(
        DataTable::new(columns(), numbers(50)).autofocus(true),
        50,
        6,
    );
    assert!(frames_until(&mut t, "row 1 of 50"), "{}", t.screen());
    t.press(KeyCode::Char('G'));
    assert!(frames_until(&mut t, "row 50 of 50"), "{}", t.screen());
}

/// A source that refuses every change, saying why.
struct Refusing {
    inner: MemorySource,
}

impl DataSource for Refusing {
    fn query(&self, query: &Query) -> Result<Page, String> {
        self.inner.query(query)
    }
    fn update(&self, _: &str, _: &Map<String, Value>) -> Result<Value, String> {
        Err("read only".into())
    }
    fn insert(&self, row: &Value) -> Result<Value, String> {
        self.inner.insert(row)
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.inner.delete(key)
    }
}

/// A query for every row.
fn everything() -> Query {
    Query {
        limit: 1000,
        ..Query::default()
    }
}

/// The name of row `key` in `source`, as it is there now.
fn name_in(source: &MemorySource, key: &str) -> Option<String> {
    let page = source.query(&everything()).ok()?;
    page.rows
        .iter()
        .find(|row| row["key"] == key)
        .and_then(|row| row["name"].as_str().map(str::to_owned))
}

/// Shared with the test, the source the table edits.
fn editable(source: &Arc<MemorySource>) -> DataTable {
    let shared: Arc<dyn DataSource> = Arc::clone(source) as Arc<dyn DataSource>;
    DataTable::shared(columns(), shared).editable(true)
}

/// Enter edits the cell, typing changes it, Enter saves it to the source
/// and goes down a row.
#[test]
fn enter_edits_a_cell_and_enter_saves_it() {
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Enter);
    assert!(t.screen().contains("Enter saves"), "{}", t.screen());
    t.press(KeyCode::End);
    t.type_text(" edited");
    t.press(KeyCode::Enter);
    assert!(frames_until(&mut t, "row 3 of"), "{}", t.screen());
    assert!(t.screen().contains("row 1 edited"), "{}", t.screen());
    for _ in 0..50 {
        if name_in(&source, "k1").as_deref() == Some("row 1 edited") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        t.frame();
    }
    panic!("not saved: {:?}", name_in(&source, "k1"));
}

/// Esc leaves a cell as it was, the source asked nothing.
#[test]
fn esc_leaves_a_cell_as_it_was() {
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::F(2));
    t.type_text("zzz");
    assert!(t.screen().contains("zzz"), "{}", t.screen());
    t.press(KeyCode::Esc);
    t.frame();
    let screen = t.screen();
    assert!(
        !screen.contains("zzz") && screen.contains("row 1 of"),
        "{screen}"
    );
    assert_eq!(name_in(&source, "k0").as_deref(), Some("row 0"));
}

/// A change the source refuses is taken back, and why is said.
#[test]
fn a_refused_change_is_taken_back_and_says_why() {
    let table = DataTable::new(columns(), Refusing { inner: numbers(20) }).editable(true);
    let mut t = app(table, 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('i'));
    t.type_text("X");
    t.press(KeyCode::Enter);
    assert!(
        frames_until(&mut t, "not saved: read only"),
        "{}",
        t.screen()
    );
    let screen = t.screen();
    assert!(
        screen.contains("row 0") && !screen.contains("Xrow 0") && !screen.contains("row 0X"),
        "{screen}"
    );
}

/// A number column takes numbers: anything else is refused before the
/// source is asked; a number is saved as one.
#[test]
fn a_number_column_takes_only_numbers() {
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Enter);
    t.press(KeyCode::Backspace);
    t.type_text("abc");
    t.press(KeyCode::Enter);
    assert!(frames_until(&mut t, "not a number: abc"), "{}", t.screen());
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Enter);
    t.press(KeyCode::Backspace);
    t.type_text("42");
    t.press(KeyCode::Enter);
    for _ in 0..50 {
        let page = source.query(&everything()).ok();
        let n = page.and_then(|p| {
            p.rows
                .iter()
                .find(|r| r["key"] == "k0")
                .map(|r| r["n"].clone())
        });
        if n == Some(json!(42)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        t.frame();
    }
    panic!("not saved as a number");
}

/// Not editable, Enter picks the row as before, and F2 does nothing.
#[test]
fn not_editable_enter_still_picks() {
    let mut t = app(DataTable::new(columns(), numbers(20)), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::F(2));
    t.press(KeyCode::Enter);
    assert!(!t.screen().contains("Enter saves"), "{}", t.screen());
}

/// `table` under a clipboard, as its host gives it.
fn with_clipboard(table: DataTable, clipboard: &i3tui_kernel::Clipboard) -> i3tui_kernel::Element {
    i3tui_kernel::Provider::new(clipboard.clone())
        .child(table)
        .into()
}

/// Pastes `text` as a terminal does, then draws.
fn paste(t: &mut i3tui_kernel::testing::TestApp, text: &str) {
    let view = t.view();
    t.with(|k| k.event(view, i3tui_kernel::Event::Paste(text.to_owned())));
    t.frame();
}

/// Row `key`'s `field` in `source`, as it is there now.
fn field_in(source: &MemorySource, key: &str, field: &str) -> Value {
    source
        .query(&everything())
        .ok()
        .and_then(|page| page.rows.into_iter().find(|row| row["key"] == key))
        .map_or(Value::Null, |row| row[field].clone())
}

/// Frames until `ok` holds of `source`, as saves land on their thread.
fn saved(
    t: &mut i3tui_kernel::testing::TestApp,
    source: &MemorySource,
    ok: impl Fn(&MemorySource) -> bool,
) -> bool {
    for _ in 0..100 {
        if ok(source) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        t.frame();
    }
    false
}

/// `y` copies the cursor's cell as shown, `Y` its row apart by tabs, and
/// the host has it for the clipboard; a table not editable copies too.
#[test]
fn y_copies_the_cell_and_capital_y_the_row() {
    let clipboard = i3tui_kernel::Clipboard::new();
    let told = Rc::new(RefCell::new(Vec::new()));
    let tell = Rc::clone(&told);
    let table =
        DataTable::new(columns(), numbers(20)).on_copy(move |text| tell.borrow_mut().push(text));
    let mut t = app(with_clipboard(table, &clipboard), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('y'));
    assert_eq!(clipboard.take().as_deref(), Some("row 1"));
    assert!(t.screen().contains("copied the cell"), "{}", t.screen());
    t.press(KeyCode::Char('Y'));
    assert_eq!(clipboard.take().as_deref(), Some("row 1\t1"));
    t.press_with(KeyCode::Char('c'), i3tui_kernel::Mods::CTRL);
    assert_eq!(clipboard.take().as_deref(), Some("row 1"));
    assert_eq!(*told.borrow(), ["row 1", "row 1\t1", "row 1"]);
}

/// Lines and tabs pasted fill the cells from the cursor's, as a
/// spreadsheet's copy does, each row saved.
#[test]
fn a_pasted_block_fills_the_cells_from_the_cursor() {
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    paste(&mut t, "alpha\t50\nbeta\t60\n");
    assert!(t.screen().contains("pasted 4 cells"), "{}", t.screen());
    assert!(
        t.screen().contains("alpha") && t.screen().contains("beta"),
        "{}",
        t.screen()
    );
    assert!(
        saved(&mut t, &source, |s| field_in(s, "k0", "name")
            == json!("alpha")
            && field_in(s, "k0", "n") == json!(50)
            && field_in(s, "k1", "name") == json!("beta")
            && field_in(s, "k1", "n") == json!(60)),
        "{:?} {:?}",
        field_in(&source, "k0", "n"),
        field_in(&source, "k1", "name")
    );
}

/// A pasted cell a column can't take is left, the rest saved, and why is
/// said.
#[test]
fn a_paste_leaves_what_a_column_cant_take() {
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 70, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    paste(&mut t, "gamma\tlots");
    let screen = t.screen();
    assert!(
        screen.contains("pasted 1 cell, 1 not")
            && screen.contains("N not saved: not a number: lots"),
        "{screen}"
    );
    assert!(saved(&mut t, &source, |s| field_in(s, "k0", "name")
        == json!("gamma")));
    assert_eq!(field_in(&source, "k0", "n"), json!(0));
}

/// Ctrl+Z takes the last change back in the source, Ctrl+Y makes it
/// again, a paste as one step.
#[test]
fn ctrl_z_takes_a_change_back_and_ctrl_y_makes_it_again() {
    use i3tui_kernel::Mods;
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    paste(&mut t, "one\ntwo");
    assert!(saved(&mut t, &source, |s| field_in(s, "k1", "name")
        == json!("two")));
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Enter);
    t.type_text("X");
    t.press(KeyCode::Enter);
    assert!(saved(&mut t, &source, |s| field_in(s, "k2", "name")
        == json!("row 2X")));
    t.press_with(KeyCode::Char('z'), Mods::CTRL);
    assert!(t.screen().contains("undid 1 cell"), "{}", t.screen());
    assert!(saved(&mut t, &source, |s| field_in(s, "k2", "name")
        == json!("row 2")));
    t.press_with(KeyCode::Char('z'), Mods::CTRL);
    assert!(saved(&mut t, &source, |s| field_in(s, "k0", "name")
        == json!("row 0")
        && field_in(s, "k1", "name") == json!("row 1")));
    t.press_with(KeyCode::Char('z'), Mods::CTRL);
    assert!(t.screen().contains("nothing to undo"), "{}", t.screen());
    t.press_with(KeyCode::Char('y'), Mods::CTRL);
    assert!(saved(&mut t, &source, |s| field_in(s, "k0", "name")
        == json!("one")));
    t.press_with(KeyCode::Char('y'), Mods::CTRL);
    assert!(saved(&mut t, &source, |s| field_in(s, "k2", "name")
        == json!("row 2X")));
}

/// How many rows `source` has.
fn count(source: &MemorySource) -> usize {
    source.query(&everything()).map_or(0, |page| page.total)
}

/// `o` adds a row to the source, and the rows are fetched again.
#[test]
fn o_adds_a_row() {
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 60, 8);
    assert!(frames_until(&mut t, "row 1 of 20"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('o'));
    assert!(saved(&mut t, &source, |s| count(s) == 21), "{}", t.screen());
    assert!(frames_until(&mut t, "of 21"), "{}", t.screen());
}

/// `D` asks first: `y` deletes the row, any other key keeps it.
#[test]
fn d_deletes_a_row_once_asked() {
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 70, 8);
    assert!(frames_until(&mut t, "row 1 of 20"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('D'));
    assert!(t.screen().contains("delete row k1?"), "{}", t.screen());
    t.press(KeyCode::Char('n'));
    assert!(t.screen().contains("kept k1"), "{}", t.screen());
    t.press(KeyCode::Delete);
    t.press(KeyCode::Char('y'));
    assert!(saved(&mut t, &source, |s| count(s) == 19), "{}", t.screen());
    assert_eq!(name_in(&source, "k1"), None);
    assert!(frames_until(&mut t, "of 19"), "{}", t.screen());
    assert!(!t.screen().contains("row 1 "), "{}", t.screen());
}

/// Ctrl+Z brings a deleted row back as it was, and takes an added one
/// away; Ctrl+Y does them again.
#[test]
fn undo_brings_a_deleted_row_back_and_takes_an_added_one_away() {
    use i3tui_kernel::Mods;
    let source = Arc::new(numbers(5));
    let mut t = app(editable(&source), 70, 10);
    assert!(frames_until(&mut t, "row 1 of 5"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('D'));
    t.press(KeyCode::Char('y'));
    assert!(saved(&mut t, &source, |s| count(s) == 4));
    // Undo takes back what the table has heard was done, not what the
    // source did before the answer came.
    assert!(frames_until(&mut t, "deleted k0"), "{}", t.screen());
    t.press_with(KeyCode::Char('z'), Mods::CTRL);
    assert!(saved(&mut t, &source, |s| name_in(s, "k0").as_deref()
        == Some("row 0")));
    assert!(frames_until(&mut t, "undid deleting k0"), "{}", t.screen());
    t.press_with(KeyCode::Char('y'), Mods::CTRL);
    assert!(saved(&mut t, &source, |s| count(s) == 4
        && name_in(s, "k0").is_none()));
    t.press(KeyCode::Char('o'));
    assert!(saved(&mut t, &source, |s| count(s) == 5));
    // The add's answer comes on the table's thread: once the note says
    // so, it's a step to take back.
    assert!(frames_until(&mut t, "added"), "{}", t.screen());
    t.press_with(KeyCode::Char('z'), Mods::CTRL);
    assert!(saved(&mut t, &source, |s| count(s) == 4), "{}", t.screen());
}

/// A delete the source refuses keeps the row and says why.
#[test]
fn a_refused_delete_says_why() {
    struct NoDelete(MemorySource);
    impl DataSource for NoDelete {
        fn query(&self, query: &Query) -> Result<Page, String> {
            self.0.query(query)
        }
        fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
            self.0.update(key, changes)
        }
        fn insert(&self, row: &Value) -> Result<Value, String> {
            self.0.insert(row)
        }
        fn delete(&self, _: &str) -> Result<(), String> {
            Err("locked".into())
        }
    }
    let table = DataTable::new(columns(), NoDelete(numbers(5))).editable(true);
    let mut t = app(table, 70, 8);
    assert!(frames_until(&mut t, "row 1 of 5"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('D'));
    t.press(KeyCode::Char('y'));
    assert!(
        frames_until(&mut t, "k0 not deleted: locked"),
        "{}",
        t.screen()
    );
    assert!(t.screen().contains("row 0"), "{}", t.screen());
}

/// Not editable, `o` and `D` do nothing.
#[test]
fn not_editable_rows_stay() {
    let source = Arc::new(numbers(5));
    let shared: Arc<dyn DataSource> = Arc::clone(&source) as Arc<dyn DataSource>;
    let mut t = app(DataTable::shared(columns(), shared), 70, 8);
    assert!(frames_until(&mut t, "row 1 of 5"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('o'));
    t.press(KeyCode::Char('D'));
    t.press(KeyCode::Char('y'));
    t.frame();
    assert_eq!(count(&source), 5);
    assert!(!t.screen().contains("delete row"), "{}", t.screen());
}

/// Shift and the arrows select a block; `y` copies it as lines of cells
/// apart by tabs, as a spreadsheet takes them.
#[test]
fn a_selected_block_copies_as_lines_and_tabs() {
    use i3tui_kernel::Mods;
    let clipboard = i3tui_kernel::Clipboard::new();
    let table = DataTable::new(columns(), numbers(20));
    let mut t = app(with_clipboard(table, &clipboard), 60, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.press_with(KeyCode::Down, Mods::SHIFT);
    t.press_with(KeyCode::Right, Mods::SHIFT);
    t.press(KeyCode::Char('y'));
    assert_eq!(clipboard.take().as_deref(), Some("row 1\t1\nrow 2\t2"));
    assert!(
        t.screen().contains("copied the selection"),
        "{}",
        t.screen()
    );
    // A plain move lets it go: `y` is one cell again, the cursor's, in
    // the column Shift+Right took it to.
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Char('y'));
    assert_eq!(clipboard.take().as_deref(), Some("1"));
}

/// The selected cells are drawn on a ground of their own, the rest not.
#[test]
fn a_selection_is_drawn() {
    use i3tui_kernel::Mods;
    let mut t = app(DataTable::new(columns(), numbers(20)), 60, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    let ground = |t: &i3tui_kernel::testing::TestApp, y: u16| t.buffer()[(1, y)].bg;
    let plain = ground(&t, 3);
    t.press_with(KeyCode::Down, Mods::SHIFT);
    t.press_with(KeyCode::Down, Mods::SHIFT);
    // Rows 1 and 2 of the screen's rows are picked; the cursor is on the
    // last, row 3 of the screen.
    assert_ne!(ground(&t, 1), plain, "the first row picked");
    assert_ne!(ground(&t, 2), plain, "the second row picked");
    assert_eq!(ground(&t, 4), plain, "a row not picked");
}

/// Ctrl+D fills each selected column down from its top row, as one step
/// Ctrl+Z takes back; Delete empties the selection.
#[test]
fn ctrl_d_fills_down_and_delete_empties_the_selection() {
    use i3tui_kernel::Mods;
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 60, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for _ in 0..2 {
        t.press_with(KeyCode::Down, Mods::SHIFT);
    }
    t.press_with(KeyCode::Right, Mods::SHIFT);
    t.press_with(KeyCode::Char('d'), Mods::CTRL);
    assert!(t.screen().contains("filled 4 cells"), "{}", t.screen());
    assert!(saved(&mut t, &source, |s| field_in(s, "k2", "name")
        == json!("row 0")
        && field_in(s, "k1", "n") == json!(0)
        && field_in(s, "k2", "n") == json!(0)));
    assert_eq!(
        field_in(&source, "k3", "name"),
        json!("row 3"),
        "past the selection"
    );
    t.press_with(KeyCode::Char('z'), Mods::CTRL);
    assert!(saved(&mut t, &source, |s| field_in(s, "k2", "name")
        == json!("row 2")
        && field_in(s, "k1", "n") == json!(1)));
    // Undo moved the cursor and let the selection go: pick again.
    t.press(KeyCode::Home);
    t.press_with(KeyCode::Down, Mods::SHIFT);
    t.press(KeyCode::Delete);
    assert!(t.screen().contains("cleared 2 cells"), "{}", t.screen());
    assert!(saved(&mut t, &source, |s| field_in(s, "k0", "name")
        .is_null()
        && field_in(s, "k1", "name").is_null()));
}

/// Rows with a yes or no, a pick of three sizes and a date.
fn typed_rows() -> Arc<MemorySource> {
    Arc::new(MemorySource::new((0..3).map(|i| {
        json!({"key": format!("k{i}"), "name": format!("row {i}"),
               "on": i == 1, "size": "M", "due": "2026-12-22"})
    })))
}

fn typed_table(source: &Arc<MemorySource>) -> DataTable {
    let shared: Arc<dyn DataSource> = Arc::clone(source) as Arc<dyn DataSource>;
    DataTable::shared(
        [
            Column::new("Name"),
            Column::check("On"),
            Column::pick("Size", ["S", "M", "L"]),
            Column::date("Due"),
        ],
        shared,
    )
    .editable(true)
}

/// A yes or no shows `[x]` or `[ ]`, and Space or Enter turns it over
/// and saves it as true or false.
#[test]
fn a_check_cell_turns_over_with_space_or_enter() {
    let source = typed_rows();
    let mut t = app(typed_table(&source), 70, 8);
    assert!(frames_until(&mut t, "row 1 of 3"), "{}", t.screen());
    assert!(
        t.screen().contains("[ ]") && t.screen().contains("[x]"),
        "{}",
        t.screen()
    );
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Char(' '));
    assert!(
        saved(&mut t, &source, |s| field_in(s, "k0", "on") == json!(true)),
        "{}",
        t.screen()
    );
    t.press(KeyCode::Enter);
    assert!(
        saved(&mut t, &source, |s| field_in(s, "k0", "on") == json!(false)),
        "{}",
        t.screen()
    );
}

/// A pick cell goes through its options in place of typing: Space the
/// next, Left the one before, a letter the next starting with it.
#[test]
fn a_pick_cell_goes_through_its_options() {
    let source = typed_rows();
    let mut t = app(typed_table(&source), 70, 8);
    assert!(frames_until(&mut t, "row 1 of 3"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Enter);
    assert!(t.screen().contains("‹M›"), "{}", t.screen());
    t.press(KeyCode::Char(' '));
    assert!(t.screen().contains("‹L›"), "{}", t.screen());
    t.press(KeyCode::Char(' '));
    assert!(
        t.screen().contains("‹S›"),
        "round at the end\n{}",
        t.screen()
    );
    t.press(KeyCode::Left);
    t.press(KeyCode::Char('m'));
    assert!(t.screen().contains("‹M›"), "{}", t.screen());
    t.press(KeyCode::Char('s'));
    t.press(KeyCode::Enter);
    assert!(
        saved(&mut t, &source, |s| field_in(s, "k0", "size") == json!("S")),
        "{}",
        t.screen()
    );
}

/// A date cell takes a date or nothing, and says so of anything else,
/// the row kept as it was.
#[test]
fn a_date_cell_takes_only_a_date() {
    let source = typed_rows();
    let mut t = app(typed_table(&source), 70, 8);
    assert!(frames_until(&mut t, "row 1 of 3"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for _ in 0..3 {
        t.press(KeyCode::Char('l'));
    }
    t.press(KeyCode::Enter);
    for _ in 0..10 {
        t.press(KeyCode::Backspace);
    }
    t.type_text("soon");
    t.press(KeyCode::Enter);
    assert!(frames_until(&mut t, "not a date: soon"), "{}", t.screen());
    assert_eq!(field_in(&source, "k0", "due"), json!("2026-12-22"));
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Enter);
    for _ in 0..10 {
        t.press(KeyCode::Backspace);
    }
    t.type_text("2027-01-05");
    t.press(KeyCode::Enter);
    assert!(
        saved(&mut t, &source, |s| field_in(s, "k0", "due")
            == json!("2027-01-05")),
        "{}",
        t.screen()
    );
}

/// A change made to the source elsewhere, by another table or by code,
/// shows without a key pressed: the source says its rows changed.
#[test]
fn a_change_made_elsewhere_shows_by_itself() {
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    let mut changes = Map::new();
    changes.insert("name".into(), json!("changed elsewhere"));
    assert!(source.update("k2", &changes).is_ok());
    assert!(frames_until(&mut t, "changed elsewhere"), "{}", t.screen());
    // Shown as it came, not dimmed as a new order is.
    assert!(t.screen().contains("row 1 of 20"), "{}", t.screen());
}

/// Rows added elsewhere count in the total by themselves.
#[test]
fn rows_added_elsewhere_count_by_themselves() {
    let source = Arc::new(numbers(3));
    let mut t = app(editable(&source), 50, 8);
    assert!(frames_until(&mut t, "row 1 of 3"), "{}", t.screen());
    assert!(source.insert(&json!({"name": "a new one", "n": 9})).is_ok());
    assert!(frames_until(&mut t, "row 1 of 4"), "{}", t.screen());
    assert!(t.screen().contains("a new one"), "{}", t.screen());
}

/// Sends a mouse `kind` at `(x, y)` and draws.
fn mouse(t: &mut i3tui_kernel::testing::TestApp, kind: i3tui_kernel::MouseKind, x: u16, y: u16) {
    let view = t.view();
    t.kernel_mut().event(
        view,
        i3tui_kernel::Event::Mouse(i3tui_kernel::MouseEvent::new(kind, x, y)),
    );
    t.frame();
}

/// A heading dragged onto another moves its column there, and says the
/// new layout; it doesn't sort.
#[test]
fn a_heading_dragged_moves_its_column() {
    use i3tui_kernel::MouseKind;
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::<TableLayout>::new()));
    let seen = std::rc::Rc::clone(&told);
    let table = DataTable::new(columns(), numbers(3)).on_layout(move |l| seen.borrow_mut().push(l));
    let mut t = app(table, 40, 6);
    assert!(frames_until(&mut t, "row 2"), "{}", t.screen());
    let heads = t.screen().lines().next().unwrap_or_default().to_owned();
    let x = |at: Option<usize>| u16::try_from(at.unwrap_or(0)).unwrap_or(0);
    let name_x = x(heads.find("NAME"));
    // The number column's heading is set right: its N.
    let n_x = x(heads.rfind(" N").map(|i| i + 1));
    mouse(&mut t, MouseKind::Down, name_x, 0);
    mouse(&mut t, MouseKind::Drag, n_x, 0);
    mouse(&mut t, MouseKind::Up, n_x, 0);
    let heads = t.screen().lines().next().unwrap_or_default().to_owned();
    assert!(
        heads.find(" N").unwrap_or(99) < heads.find("NAME").unwrap_or(0),
        "{heads}"
    );
    let last = told.borrow().last().cloned().unwrap_or_default();
    assert_eq!(last.order, ["n", "name"]);
    assert_eq!(last.sort, None, "a drag doesn't sort");
}

/// A layout given back shows the table as it was left.
#[test]
fn a_layout_given_back_shows_the_table_as_it_was() {
    let layout = TableLayout {
        order: vec!["n".into(), "name".into()],
        sort: Some("n".into()),
        descending: true,
        narrowed: false,
    };
    let mut t = app(DataTable::new(columns(), numbers(3)).layout(layout), 40, 6);
    assert!(frames_until(&mut t, "row 2"), "{}", t.screen());
    let screen = t.screen();
    let lines: Vec<&str> = screen.lines().collect();
    assert!(
        lines[0].find(" N").unwrap_or(99) < lines[0].find("NAME").unwrap_or(0),
        "{screen}"
    );
    assert!(lines[1].contains("row 2"), "sorted down by n:\n{screen}");
}

/// Vim motions: a count before `j`, `G` and `g g` to a row, a half page
/// with `Ctrl-d`, and `H`, `L` to the top and bottom in view.
#[test]
fn a_count_and_vim_motions_move_the_cursor() {
    let mut t = app(DataTable::new(columns(), numbers(50)), 50, 12);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for key in ['5', 'j'] {
        t.press(KeyCode::Char(key));
    }
    t.frame();
    assert!(t.screen().contains("row 6 of"), "{}", t.screen());
    for key in ['2', '0', 'G'] {
        t.press(KeyCode::Char(key));
    }
    t.frame();
    assert!(t.screen().contains("row 20 of"), "{}", t.screen());
    t.press(KeyCode::Char('g'));
    t.press(KeyCode::Char('g'));
    t.frame();
    assert!(t.screen().contains("row 1 of"), "{}", t.screen());
    t.press_with(KeyCode::Char('d'), i3tui_kernel::Mods::CTRL);
    t.frame();
    assert!(!t.screen().contains("row 1 of"), "{}", t.screen());
    t.press(KeyCode::Char('H'));
    t.frame();
    assert!(t.screen().contains("row 1 of"), "{}", t.screen());
    t.press(KeyCode::Char('L'));
    t.frame();
    assert!(!t.screen().contains("row 1 of"), "{}", t.screen());
}

/// With its bar off, a table has no status line, until a search is typed.
#[test]
fn a_table_without_its_bar_shows_it_only_while_searching() {
    let mut t = app(DataTable::new(columns(), numbers(50)).bar(false), 50, 8);
    assert!(frames_until(&mut t, "row 0"), "{}", t.screen());
    assert!(!t.screen().contains("row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('/'));
    t.frame();
    assert!(t.screen().contains("Enter searches"), "{}", t.screen());
}

/// With metrics on, a table says what it fetched and how many rows there
/// are, and times building its rows.
#[test]
fn a_table_reports_its_fetches_and_rows_as_metrics() {
    let table = DataTable::new(columns(), numbers(50));
    let mut t = support::app_at(i3tui_kernel::Level::Metrics, table, 50, 8);
    assert!(frames_until(&mut t, "row 1 of 50"), "{}", t.screen());
    t.frame();
    let drained = t.with(i3tui_kernel::Kernel::drain);
    let (path, m) = drained
        .metrics
        .containers
        .iter()
        .find(|(_, m)| m.counters.contains_key("pages"))
        .unwrap_or_else(|| {
            let seen: Vec<_> = drained.metrics.containers.keys().collect();
            panic!(
                "no container counting pages: {seen:?} {:?}",
                drained.metrics.app
            )
        });
    assert!(path.contains("DataTable"), "{path}");
    assert!(m.counters["pages"] >= 1);
    assert_eq!(m.counters.get("fetch_errors").copied().unwrap_or(0), 0);
    assert!(m.histograms["fetch"].count >= 1);
    assert!((m.gauges["rows_total"] - 50.0).abs() < f64::EPSILON);
    assert!(m.spans["rows"].count >= 1);
}

/// The filter row: `f`, letters into the cursor's column's box, shown
/// as typed; Enter asks the source for only the rows that match.
#[test]
fn the_filter_row_shows_what_is_typed_and_filters_the_rows() {
    let mut t = app(DataTable::new(columns(), numbers(20)), 50, 10);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('f'));
    t.type_text("row 1");
    t.frame();
    assert!(
        t.screen().contains("row 1▏") || t.screen().contains("row 1"),
        "{}",
        t.screen()
    );
    t.press(KeyCode::Enter);
    assert!(frames_until(&mut t, "row 10"), "{}", t.screen());
    assert!(
        !t.screen().contains("row 2 "),
        "only rows with `row 1`:\n{}",
        t.screen()
    );
}

/// The events a table sent, as JSON.
type Heard = Rc<RefCell<Vec<Value>>>;

/// A list of events, and the closure that adds to it.
fn hears() -> (Heard, impl Fn(&TableEvent) + 'static) {
    let heard = Heard::default();
    let put = Rc::clone(&heard);
    let add = move |e: &TableEvent| {
        put.borrow_mut()
            .push(serde_json::to_value(e).unwrap_or_default());
    };
    (heard, add)
}

/// The states of the `mode` events heard, in order.
fn modes(heard: &Heard) -> Vec<Value> {
    let heard = heard.borrow();
    let modes = heard.iter().filter(|e| e["event"] == "mode");
    modes.map(|e| e["state"].clone()).collect()
}

/// The keys of the rows picked last, in visual mode.
fn chosen(heard: &Heard) -> Value {
    let heard = heard.borrow();
    let pick = heard.iter().rfind(|e| e["event"] == "pick");
    pick.map_or(Value::Null, |e| e["values"]["chosen"].clone())
}

fn keys(t: &mut i3tui_kernel::testing::TestApp, typed: &str) {
    for c in typed.chars() {
        t.press(KeyCode::Char(c));
        t.frame();
    }
}

fn key_mode(t: &mut i3tui_kernel::testing::TestApp) -> i3tui_kernel::KeyMode {
    let view = t.view();
    t.with(|k| k.key_mode(view))
}

/// A `StreamTable` and a `DataTable` of the same rows, given the same
/// keys, say the same: the events and the key mode after each key.
#[test]
fn visual_mode_says_what_a_stream_tables_does() {
    let rows =
        || (0..20).map(|i| json!({"key": format!("k{i}"), "n": i, "name": format!("row {i}")}));
    let run = |table: i3tui_kernel::Element, heard: &Heard| {
        let mut t = app(table, 60, 12);
        assert!(frames_until(&mut t, "row 1"), "{}", t.screen());
        let mut said = Vec::new();
        for key in [
            "l", "v", "j", "2", "j", "k", "\n", "v", "k", "y", "v", "j", "\u{1b}", "v", "v", "\n",
        ] {
            t.press(match key {
                "\n" => KeyCode::Enter,
                "\u{1b}" => KeyCode::Esc,
                key => KeyCode::Char(key.chars().next().unwrap_or(' ')),
            });
            t.frame();
            said.push(key_mode(&mut t));
        }
        let mut heard = heard.borrow().clone();
        // A StreamTable's copy starts with its headings.
        for copy in heard.iter_mut().filter(|e| e["event"] == "copy") {
            let text = copy["values"]["text"].as_str().unwrap_or_default();
            copy["values"]["text"] = text.trim_start_matches("Name\tN\n").into();
        }
        (heard, said)
    };
    let (heard, add) = hears();
    let stream = StreamTable::new(columns())
        .rows(rows())
        .autofocus(true)
        .on_event(add);
    let stream = run(stream.into(), &heard);
    let (heard, add) = hears();
    let data = DataTable::new(columns(), MemorySource::new(rows()))
        .autofocus(true)
        .on_event(add);
    let data = run(data.into(), &heard);
    assert_eq!(stream, data);
    let (events, said) = data;
    assert_eq!(said[1], i3tui_kernel::KeyMode::Visual);
    assert_eq!(
        events[..3],
        [
            json!({"event": "mode", "state": "visual"}),
            json!({"event": "mode", "state": "normal"}),
            json!({"event": "pick", "row": "k2", "path": ["n"],
                "cells": {"name": "row 2", "n": 2},
                "values": {"chosen": ["k0", "k1", "k2"], "cells": [
                    {"name": "row 0", "n": 0}, {"name": "row 1", "n": 1},
                    {"name": "row 2", "n": 2}]}}),
        ]
    );
    assert_eq!(events[4]["values"]["text"], "row 1\t1\nrow 2\t2");
}

/// The rows chosen are drawn on a ground of their own and counted, `y`
/// puts them on the clipboard, and `events_to` writes each event a line.
#[test]
fn visual_mode_shows_and_copies_the_rows_chosen() {
    #[derive(Clone, Default)]
    struct Lines(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Lines {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            held.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let clipboard = i3tui_kernel::Clipboard::new();
    let lines = Lines::default();
    let table = DataTable::new(columns(), numbers(20))
        .autofocus(true)
        .events_to(lines.clone());
    let mut t = app(with_clipboard(table, &clipboard), 60, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    let plain = t.buffer()[(1, 4)].bg;
    keys(&mut t, "vj");
    assert_ne!(t.buffer()[(1, 1)].bg, plain, "chosen");
    assert_eq!(t.buffer()[(1, 4)].bg, plain, "not chosen");
    assert!(t.screen().contains("2 chosen"), "{}", t.screen());
    // Ctrl+c copies them too, and stays.
    t.press_with(KeyCode::Char('c'), i3tui_kernel::Mods::CTRL);
    assert_eq!(clipboard.take().as_deref(), Some("row 0\t0\nrow 1\t1"));
    assert!(t.screen().contains("2 chosen"), "{}", t.screen());
    keys(&mut t, "y");
    assert_eq!(clipboard.take().as_deref(), Some("row 0\t0\nrow 1\t1"));
    assert!(t.screen().contains("copied 2 rows"), "{}", t.screen());
    assert_eq!(t.buffer()[(1, 1)].bg, plain, "let go");
    let wrote = lines.0.lock().unwrap_or_else(PoisonError::into_inner);
    let wrote = String::from_utf8_lossy(&wrote);
    let last = wrote.lines().last();
    assert_eq!(last, Some(r#"{"event":"mode","state":"normal"}"#));
    assert_eq!(wrote.lines().count(), 4, "{wrote}");
}

/// A range and visual mode are never on together: each key starts its
/// own at the cursor, and Esc lets go of the one that's on.
#[test]
fn a_range_and_visual_mode_take_over_from_each_other() {
    use i3tui_kernel::Mods;
    let clipboard = i3tui_kernel::Clipboard::new();
    let (heard, add) = hears();
    let table = DataTable::new(columns(), numbers(20))
        .autofocus(true)
        .on_event(add);
    let mut t = app(with_clipboard(table, &clipboard), 60, 12);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    // Ctrl+v is a block of cells, no mode.
    t.press_with(KeyCode::Char('v'), Mods::CTRL);
    keys(&mut t, "jy");
    assert_eq!(clipboard.take().as_deref(), Some("row 0\nrow 1"));
    assert_eq!(modes(&heard), [Value::Null; 0]);
    // `v` lets the block go and chooses from the cursor's row.
    keys(&mut t, "v");
    t.press_with(KeyCode::Down, Mods::SHIFT);
    assert!(t.screen().contains("2 chosen"), "{}", t.screen());
    keys(&mut t, "V");
    assert_eq!(modes(&heard), ["visual", "normal"]);
    keys(&mut t, "v");
    t.press(KeyCode::Enter);
    assert_eq!(chosen(&heard), json!(["k2"]));
    // Another order, and the rows chosen by place would be others.
    keys(&mut t, "vjs");
    assert_eq!(modes(&heard).last(), Some(&json!("normal")));
    assert_eq!(key_mode(&mut t), i3tui_kernel::KeyMode::Normal);
}

/// While a cell is edited `v`, `y` and Enter are the cell's; in visual
/// mode Enter picks where it would edit, and an edit started ends it.
#[test]
fn visual_mode_leaves_an_edit_alone() {
    let source = Arc::new(numbers(20));
    let (heard, add) = hears();
    let mut t = app(editable(&source).autofocus(true).on_event(add), 60, 12);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    t.press(KeyCode::Enter);
    keys(&mut t, "vy");
    assert!(t.screen().contains("row 0vy"), "{}", t.screen());
    assert_eq!(key_mode(&mut t), i3tui_kernel::KeyMode::Input);
    t.press(KeyCode::Enter);
    assert!(saved(&mut t, &source, |s| field_in(s, "k0", "name")
        == json!("row 0vy")));
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
    keys(&mut t, "vj");
    t.press(KeyCode::Enter);
    assert_eq!(chosen(&heard), json!(["k1", "k2"]));
    assert!(!t.screen().contains("Enter saves"), "{}", t.screen());
    keys(&mut t, "vji");
    assert!(t.screen().contains("Enter saves"), "{}", t.screen());
    assert_eq!(modes(&heard), ["visual", "normal", "visual", "normal"]);
    keys(&mut t, "v");
    assert!(t.screen().contains("row 3v"), "{}", t.screen());
}

/// No key changes the rows chosen: Ctrl+D moves, Space does nothing, and
/// Delete and a paste end visual mode and mean the cursor's row and cell.
#[test]
fn visual_mode_changes_no_cell() {
    let source = typed_rows();
    let (heard, add) = hears();
    let mut t = app(typed_table(&source).autofocus(true).on_event(add), 70, 8);
    assert!(frames_until(&mut t, "row 1 of 3"), "{}", t.screen());
    keys(&mut t, "lv");
    t.press(KeyCode::Char(' '));
    t.press_with(KeyCode::Char('d'), i3tui_kernel::Mods::CTRL);
    assert!(t.screen().contains("3 chosen"), "{}", t.screen());
    t.press(KeyCode::Delete);
    assert!(t.screen().contains("delete row k2?"), "{}", t.screen());
    assert_eq!(modes(&heard), ["visual", "normal"]);
    keys(&mut t, "nhgg");
    keys(&mut t, "vj");
    paste(&mut t, "pasted");
    assert_eq!(modes(&heard).len(), 4);
    assert!(saved(&mut t, &source, |s| field_in(s, "k1", "name")
        == json!("pasted")));
    // The paste is the last job asked: nothing before it was a change.
    assert_eq!(field_in(&source, "k0", "name"), json!("row 0"));
    assert_eq!(field_in(&source, "k0", "on"), json!(false));
    assert_eq!(count(&source), 3);
}

/// Rows chosen over pages not here are never left out: the copy or the
/// pick waits, says so, and the pages come without scrolling to them.
#[test]
fn rows_chosen_that_are_not_here_are_said_and_fetched() {
    let gate = Arc::new(Mutex::new(()));
    let source = Held {
        inner: numbers(500),
        gate: Arc::clone(&gate),
    };
    let clipboard = i3tui_kernel::Clipboard::new();
    let (heard, add) = hears();
    let table = DataTable::new(columns(), source)
        .page_size(20)
        .bar(false)
        .autofocus(true)
        .on_event(add);
    let mut t = app(with_clipboard(table, &clipboard), 70, 8);
    assert!(frames_until(&mut t, "row 5"), "{}", t.screen());
    keys(&mut t, "vG");
    assert!(frames_until(&mut t, "row 499"), "{}", t.screen());
    // Pages 0 and 24 are here: 25 pages are more than are held.
    keys(&mut t, "y");
    assert!(
        t.screen().contains("500 rows chosen, 380 at most"),
        "{}",
        t.screen()
    );
    keys(&mut t, "200G");
    assert!(frames_until(&mut t, "row 199"), "{}", t.screen());
    let closed = gate.lock().unwrap_or_else(PoisonError::into_inner);
    t.press(KeyCode::Enter);
    t.frame();
    assert!(
        t.screen().contains("of 200 chosen rows not here yet"),
        "{}",
        t.screen()
    );
    assert_eq!(modes(&heard), ["visual"], "still on");
    assert_eq!((chosen(&heard), clipboard.take()), (Value::Null, None));
    drop(closed);
    assert!(
        frames_until(&mut t, "200 chosen rows here now"),
        "{}",
        t.screen()
    );
    t.press(KeyCode::Enter);
    let want: Vec<String> = (0..200).map(|i| format!("k{i}")).collect();
    assert_eq!(chosen(&heard), json!(want));
    assert_eq!(modes(&heard), ["visual", "normal"]);
}

/// A chosen page the source can't give is said, nothing taken.
#[test]
fn chosen_rows_that_cant_be_fetched_say_why() {
    struct Hole(MemorySource);
    impl DataSource for Hole {
        fn query(&self, query: &Query) -> Result<Page, String> {
            if query.offset == 40 {
                return Err("no page three".into());
            }
            self.0.query(query)
        }
        fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
            self.0.update(key, changes)
        }
        fn insert(&self, row: &Value) -> Result<Value, String> {
            self.0.insert(row)
        }
        fn delete(&self, key: &str) -> Result<(), String> {
            self.0.delete(key)
        }
    }
    let (heard, add) = hears();
    let table = DataTable::new(columns(), Hole(numbers(200)))
        .page_size(20)
        .autofocus(true)
        .on_event(add);
    let mut t = app(table, 70, 8);
    assert!(frames_until(&mut t, "row 5"), "{}", t.screen());
    keys(&mut t, "vG");
    assert!(frames_until(&mut t, "row 199"), "{}", t.screen());
    keys(&mut t, "y");
    assert!(
        frames_until(&mut t, "nothing taken, can't fetch rows: no page three"),
        "{}",
        t.screen()
    );
    assert_eq!(modes(&heard), ["visual"]);
    t.press(KeyCode::Esc);
    assert_eq!(modes(&heard), ["visual", "normal"]);
}

/// A double click in visual mode picks the rows up to the one clicked,
/// as Enter does; with no rows `v` does nothing.
#[test]
fn a_double_click_picks_the_rows_chosen() {
    use i3tui_kernel::MouseKind;
    let (heard, add) = hears();
    let table = DataTable::new(columns(), numbers(20))
        .autofocus(true)
        .on_event(add);
    let mut t = app(table, 60, 10);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    keys(&mut t, "v");
    for _ in 0..2 {
        mouse(&mut t, MouseKind::Down, 1, 3);
    }
    assert_eq!(chosen(&heard), json!(["k0", "k1", "k2"]));
    assert_eq!(modes(&heard), ["visual", "normal"]);

    let (heard, add) = hears();
    let table = DataTable::new(columns(), numbers(0))
        .autofocus(true)
        .on_event(add);
    let mut t = app(table, 60, 8);
    assert!(frames_until(&mut t, "no rows"), "{}", t.screen());
    keys(&mut t, "v");
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}

/// `visual` and `yank` take other keys from the config.
#[test]
fn visual_mode_s_keys_are_remapped_by_name() {
    let clipboard = i3tui_kernel::Clipboard::new();
    let table = DataTable::new(columns(), numbers(20)).autofocus(true);
    let mut t = app(with_clipboard(table, &clipboard), 60, 8);
    let mut keymap = i3tui_kernel::Keymap::new();
    assert!(keymap.kind("DataTable", "visual", ["x"]).is_ok());
    assert!(keymap.kind("DataTable", "yank", ["c"]).is_ok());
    t.with(|k| k.set_keymap(keymap));
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    keys(&mut t, "xjc");
    assert_eq!(clipboard.take().as_deref(), Some("row 0\t0\nrow 1\t1"));
}

/// Drags the name heading onto the number's.
fn drag_name_away(t: &mut i3tui_kernel::testing::TestApp) {
    use i3tui_kernel::MouseKind;
    let heads = t.screen().lines().next().unwrap_or_default().to_owned();
    let x = |at: Option<usize>| u16::try_from(at.unwrap_or(0)).unwrap_or(0);
    let (name, n) = (x(heads.find("NAME")), x(heads.rfind(" N").map(|i| i + 1)));
    mouse(t, MouseKind::Down, name, 0);
    mouse(t, MouseKind::Drag, n, 0);
    mouse(t, MouseKind::Up, n, 0);
}

/// Types ` edited` at the end of the cell and saves it.
fn edit_name(t: &mut i3tui_kernel::testing::TestApp) {
    t.press(KeyCode::F(2));
    t.press(KeyCode::End);
    t.type_text(" edited");
    t.press(KeyCode::Enter);
    t.frame();
}

/// A step to take back was kept by its column's place, so once a heading
/// was dragged, undo wrote the old value into another field.
#[test]
fn undo_after_a_column_is_dragged_writes_the_same_field() {
    let source = Arc::new(numbers(5));
    let mut t = app(editable(&source), 60, 9);
    assert!(frames_until(&mut t, "row 1 of 5"), "{}", t.screen());
    t.press(KeyCode::Tab);
    edit_name(&mut t);
    assert!(saved(&mut t, &source, |s| {
        name_in(s, "k0").as_deref() == Some("row 0 edited")
    }));
    drag_name_away(&mut t);
    t.press(KeyCode::Char('u'));
    assert!(saved(&mut t, &source, |s| name_in(s, "k0").as_deref()
        == Some("row 0")));
    assert_eq!(field_in(&source, "k0", "n"), json!(0));
}

/// An edit was saved to whatever row was at its place by then: a row
/// added elsewhere while typing, and the one before it got the text.
#[test]
fn an_edit_is_saved_to_its_own_row_after_the_rows_move() {
    let source = Arc::new(numbers(5));
    let table = editable(&source).sorted_by("name", Dir::Asc);
    let mut t = app(table, 60, 12);
    assert!(frames_until(&mut t, "row 1 of 5"), "{}", t.screen());
    t.press(KeyCode::Tab);
    keys(&mut t, "jj");
    t.press(KeyCode::F(2));
    t.press(KeyCode::End);
    t.type_text(" edited");
    let first = json!({"key": "a", "name": "a first one", "n": 9});
    assert!(source.insert(&first).is_ok());
    assert!(frames_until(&mut t, "a first one"), "{}", t.screen());
    t.press(KeyCode::Enter);
    assert!(
        saved(&mut t, &source, |s| {
            name_in(s, "k2").as_deref() == Some("row 2 edited")
        }),
        "{}",
        t.screen()
    );
    assert_eq!(name_in(&source, "k1").as_deref(), Some("row 1"));
}

/// The row kept for undo was the cursor's, not the one deleted: moved
/// with the wheel before the answer, undo brought back the wrong row.
#[test]
fn undo_brings_back_the_row_deleted_wherever_the_cursor_went() {
    let source = Arc::new(numbers(20));
    let mut t = app(editable(&source), 60, 12);
    assert!(frames_until(&mut t, "row 1 of 20"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('D'));
    mouse(&mut t, i3tui_kernel::MouseKind::ScrollDown, 5, 3);
    t.press(KeyCode::Char('y'));
    assert!(saved(&mut t, &source, |s| name_in(s, "k0").is_none()));
    assert!(frames_until(&mut t, "deleted k0"), "{}", t.screen());
    t.press(KeyCode::Char('u'));
    assert!(saved(&mut t, &source, |s| name_in(s, "k0").as_deref()
        == Some("row 0")));
    assert_eq!(count(&source), 20);
}

/// `r` only marked the rows old: nothing drew, so nothing was fetched.
#[test]
fn r_fetches_the_rows_again() {
    let rows = Arc::new(AtomicUsize::new(0));
    let source = Counting {
        inner: numbers(5),
        rows: Arc::clone(&rows),
    };
    let mut t = app(DataTable::new(columns(), source), 60, 9);
    assert!(frames_until(&mut t, "row 1 of 5"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.frame();
    let before = rows.load(Ordering::SeqCst);
    t.press(KeyCode::Char('r'));
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while rows.load(Ordering::SeqCst) == before && std::time::Instant::now() < end {
        t.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(rows.load(Ordering::SeqCst), before + 5);
}

/// What was done to one source's rows was undone in the next one's: the
/// steps to take back outlived the source.
#[test]
fn a_new_source_has_nothing_to_undo() {
    use i3tui_kernel::{Cx, Element, component};
    use std::time::Duration;
    #[derive(Clone)]
    struct Two(Arc<MemorySource>, Arc<MemorySource>);
    impl PartialEq for Two {
        fn eq(&self, other: &Self) -> bool {
            Arc::ptr_eq(&self.0, &other.0)
        }
    }
    fn shown(cx: &mut Cx, two: &Two) -> Element {
        let _ = cx.use_tick_when(Duration::from_secs(1), true);
        let second = cx.now() >= Duration::from_secs(1);
        editable(if second { &two.1 } else { &two.0 }).into()
    }
    let (one, two) = (Arc::new(numbers(5)), Arc::new(numbers(7)));
    let root = component(shown, Two(Arc::clone(&one), Arc::clone(&two)));
    let mut t = app(root, 60, 10);
    assert!(frames_until(&mut t, "row 1 of 5"), "{}", t.screen());
    t.press(KeyCode::Tab);
    edit_name(&mut t);
    assert!(saved(&mut t, &one, |s| {
        name_in(s, "k0").as_deref() == Some("row 0 edited")
    }));
    assert!(
        two.update("k0", &{
            let mut changes = Map::new();
            changes.insert("name".into(), json!("its own"));
            changes
        })
        .is_ok()
    );
    t.advance(Duration::from_secs(1));
    assert!(frames_until(&mut t, "of 7"), "{}", t.screen());
    t.press(KeyCode::Char('u'));
    t.frame();
    assert!(t.screen().contains("nothing to undo"), "{}", t.screen());
    assert_eq!(name_in(&two, "k0").as_deref(), Some("its own"));
}

/// A source that says no when told to, one change at a time.
struct Asking {
    inner: MemorySource,
    gate: Arc<Mutex<()>>,
}

impl DataSource for Asking {
    fn query(&self, query: &Query) -> Result<Page, String> {
        self.inner.query(query)
    }
    fn update(&self, key: &str, fields: &Map<String, Value>) -> Result<Value, String> {
        let _open = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        if fields["name"]
            .as_str()
            .is_some_and(|name| name.contains('!'))
        {
            return Err("no".into());
        }
        self.inner.update(key, fields)
    }
    fn insert(&self, row: &Value) -> Result<Value, String> {
        self.inner.insert(row)
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.inner.delete(key)
    }
}

/// A cell changed twice before the source refused the first shows what the
/// source has, and undo takes back the change before them.
#[test]
fn two_refused_changes_leave_the_cell_as_the_source_has_it() {
    use i3tui_kernel::Mods;
    let gate = Arc::new(Mutex::new(()));
    let source = Asking {
        inner: numbers(20),
        gate: Arc::clone(&gate),
    };
    let mut t = app(DataTable::new(columns(), source).editable(true), 50, 8);
    assert!(frames_until(&mut t, "row 1 of"), "{}", t.screen());
    let edit = |t: &mut i3tui_kernel::testing::TestApp, text: &str| {
        t.press(KeyCode::Enter);
        t.press(KeyCode::End);
        t.type_text(text);
        t.press(KeyCode::Enter);
        t.press(KeyCode::Char('k'));
        t.frame();
    };
    t.press(KeyCode::Tab);
    edit(&mut t, " good");
    let closed = gate.lock().unwrap_or_else(PoisonError::into_inner);
    edit(&mut t, "!one");
    edit(&mut t, "!two");
    assert!(t.screen().contains("good!one!two"), "{}", t.screen());
    drop(closed);
    assert!(frames_until(&mut t, "not saved: no"), "{}", t.screen());
    for _ in 0..100 {
        t.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let screen = t.screen();
    assert!(
        screen.contains("row 0 good") && !screen.contains('!'),
        "{screen}"
    );
    t.press_with(KeyCode::Char('z'), Mods::CTRL);
    t.frame();
    assert!(!t.screen().contains("good"), "{}", t.screen());
    t.press_with(KeyCode::Char('z'), Mods::CTRL);
    t.frame();
    assert!(t.screen().contains("nothing to undo"), "{}", t.screen());
    // A change made on one refused after it is taken back to what the
    // source had.
    let closed = gate.lock().unwrap_or_else(PoisonError::into_inner);
    edit(&mut t, "!");
    t.press(KeyCode::Enter);
    t.press(KeyCode::End);
    t.press(KeyCode::Backspace);
    t.type_text("5");
    t.press(KeyCode::Enter);
    t.press(KeyCode::Char('k'));
    drop(closed);
    for _ in 0..100 {
        t.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(t.screen().contains("row 05"), "{}", t.screen());
    t.press_with(KeyCode::Char('z'), Mods::CTRL);
    for _ in 0..100 {
        t.frame();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let screen = t.screen();
    assert!(
        !screen.contains("row 05") && !screen.contains("not saved"),
        "{screen}"
    );
}
