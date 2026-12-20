//! Snapshots: what a session keeps, and bringing it back.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::Cell;

use i3tui_kernel::{
    Children, Cx, Element, Event, Kernel, KeyCode, KeyEvent, Layout, Limits, Module, Mount,
    Registry, RestoreError, Scroll, SharedId, Size, Snapshot, Stack, State, Text, ViewId, Viewport,
    VirtualList, component, registered,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use serde_json::{Value, json};

thread_local! {
    static COUNT: Cell<Option<State<u32>>> = const { Cell::new(None) };
    static PANE: Cell<Option<State<Option<SharedId>>>> = const { Cell::new(None) };
    static NOTE: Cell<Option<State<String>>> = const { Cell::new(None) };
}

fn count() -> State<u32> {
    COUNT
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the app rendered"))
}

fn pane() -> State<Option<SharedId>> {
    PANE.with(Cell::get)
        .unwrap_or_else(|| panic!("the app rendered"))
}

fn note_state() -> State<String> {
    NOTE.with(Cell::get)
        .unwrap_or_else(|| panic!("the note rendered"))
}

/// Child `i` on row `i`, as wide as the area.
struct Lines;

impl Layout for Lines {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let height = u16::try_from(children.len()).unwrap_or(u16::MAX);
        limits.clamp(Size {
            width: limits.max.width,
            height,
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            let y = area.y + u16::try_from(i).unwrap_or(u16::MAX);
            out.push(Rect::new(area.x, y, area.width, 1));
        }
    }
}

fn lines(children: impl IntoIterator<Item = Element>) -> Element {
    let mut stack = Stack::new();
    for child in children {
        stack = stack.child(child);
    }
    Element::from(stack).layout(Lines)
}

/// Draws `view` into a buffer of its size and gives the screen as text.
fn frame(kernel: &mut Kernel, view: ViewId, width: u16, height: u16) -> String {
    let mut buf = Buffer::empty(Rect::new(0, 0, width, height));
    kernel.frame(view, &mut buf);
    let mut rows = Vec::new();
    for y in 0..height {
        let mut row = String::new();
        for x in 0..width {
            row.push_str(buf[(x, y)].symbol());
        }
        rows.push(row.trim_end().to_owned());
    }
    rows.join("\n")
}

fn key(kernel: &mut Kernel, view: ViewId, code: KeyCode) {
    kernel.event(view, Event::Key(KeyEvent::from(code)));
}

/// A note that keeps its text, opened by name.
fn note(cx: &mut Cx, _: &Value) -> Element {
    let text = cx.use_persisted("text", || "blank".to_owned());
    NOTE.with(|note| note.set(Some(text)));
    Text::new(text.get()).into()
}

fn open_note(props: Value) -> Element {
    component(note, props)
}

struct Notes;

impl Module for Notes {
    fn name(&self) -> &'static str {
        "notes"
    }

    fn register(&self, reg: &mut Registry) {
        reg.component("note", open_note);
    }
}

/// A count it keeps, and the note it shows if it has one.
fn app(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_persisted("n", || 0_u32);
    let shown = cx.use_persisted("pane", || None::<SharedId>);
    COUNT.with(|count| count.set(Some(n)));
    PANE.with(|pane| pane.set(Some(shown)));
    let mut rows = vec![Text::new(format!("n={}", n.get())).into()];
    if let Some(id) = shown.get() {
        rows.push(Mount::of(id));
    }
    lines(rows)
}

/// Something else at the root, with nothing kept.
fn other(_cx: &mut Cx, _: &()) -> Element {
    Text::new("other").into()
}

#[test]
fn persisted_values_come_back_after_restore() {
    let mut kernel = Kernel::new();
    kernel.module(Notes).unwrap_or_else(|e| panic!("{e}"));
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 2));
    assert_eq!(frame(&mut kernel, view, 10, 2), "n=0\n");
    let id = kernel.spawn(registered("note", json!({"title": "todo"})));
    count().set(5);
    pane().set(Some(id));
    assert_eq!(frame(&mut kernel, view, 10, 2), "n=5\nblank");
    note_state().set("hello".to_owned());
    assert_eq!(frame(&mut kernel, view, 10, 2), "n=5\nhello");

    let snap = kernel.snapshot();
    assert_eq!(snap.version, 1);
    let json = serde_json::to_string(&snap).unwrap_or_else(|e| panic!("{e}"));
    let snap: Snapshot = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{e}"));
    drop(kernel);

    let mut kernel = Kernel::new();
    kernel.module(Notes).unwrap_or_else(|e| panic!("{e}"));
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 2));
    kernel.restore(&snap).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        frame(&mut kernel, view, 10, 2),
        "n=5\nhello",
        "the count, the shared note and its text came back"
    );
    // The restored note is the same container, by the same id and path.
    assert_eq!(pane().get(), Some(id));
    assert_eq!(kernel.snapshot(), snap, "nothing changed, nothing moved");
}

/// A focusable row that shows `*` while it has focus.
fn item(cx: &mut Cx, name: &&'static str) -> Element {
    let mark = if cx.use_focus_holds() { "*" } else { " " };
    Element::from(Text::new(format!("{mark}{name}"))).focusable(true)
}

/// Its viewport, then two items.
fn desk(cx: &mut Cx, _: &()) -> Element {
    let size = cx.use_context::<Viewport>().unwrap_or_default();
    lines([
        Text::new(format!("{}x{}", size.width, size.height)).into(),
        component(item, "a"),
        component(item, "b"),
    ])
}

#[test]
fn focus_and_mode_come_back() {
    let mut kernel = Kernel::new();
    let laptop = kernel.add_view(component(desk, ()), Viewport::new(20, 3));
    let phone = kernel.add_view(component(desk, ()), Viewport::new(10, 3));
    frame(&mut kernel, laptop, 20, 3);
    frame(&mut kernel, phone, 10, 3);
    key(&mut kernel, laptop, KeyCode::Tab);
    key(&mut kernel, laptop, KeyCode::Tab);
    key(&mut kernel, phone, KeyCode::Tab);
    kernel.set_mode(laptop, "insert");
    kernel.resize(phone, Viewport::new(12, 3));
    assert_eq!(frame(&mut kernel, laptop, 20, 3), "20x3\n a\n*b");
    assert_eq!(frame(&mut kernel, phone, 12, 3), "12x3\n*a\n b");
    let snap = kernel.snapshot();
    assert_eq!(snap.views.len(), 2);
    assert_eq!(
        snap.views[0].focus.as_deref(),
        Some("root/desk/Stack/item[1]/Text")
    );
    drop(kernel);

    let mut kernel = Kernel::new();
    let laptop = kernel.add_view(component(desk, ()), Viewport::new(80, 24));
    let phone = kernel.add_view(component(desk, ()), Viewport::new(80, 24));
    kernel.restore(&snap).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(frame(&mut kernel, laptop, 20, 3), "20x3\n a\n*b");
    assert_eq!(frame(&mut kernel, phone, 12, 3), "12x3\n*a\n b");
    assert_eq!(kernel.mode(laptop), "insert");
    assert_eq!(kernel.mode(phone), "normal");

    // A focus path that's gone, or can't take focus, is skipped.
    let mut gone = snap.clone();
    gone.views[0].focus = Some("root/desk/Stack/item[7]".to_owned());
    // A label is shown but takes no focus.
    gone.views[1].focus = Some("root/desk/Stack/Text".to_owned());
    let mut kernel = Kernel::new();
    let laptop = kernel.add_view(component(desk, ()), Viewport::new(80, 24));
    let phone = kernel.add_view(component(desk, ()), Viewport::new(80, 24));
    kernel.restore(&gone).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(frame(&mut kernel, laptop, 20, 3), "20x3\n a\n b");
    assert_eq!(frame(&mut kernel, phone, 12, 3), "12x3\n a\n b");

    // A view the snapshot doesn't have starts fresh.
    let mut kernel = Kernel::new();
    let only = kernel.add_view(component(desk, ()), Viewport::new(80, 24));
    let mut short = snap.clone();
    short.views.truncate(1);
    short.views[0].index = 0;
    let extra = kernel.add_view(component(desk, ()), Viewport::new(9, 3));
    kernel.restore(&short).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(frame(&mut kernel, only, 20, 3), "20x3\n a\n*b");
    assert_eq!(frame(&mut kernel, extra, 9, 3), "9x3\n a\n b");
    assert_eq!(kernel.mode(extra), "normal");
}

#[test]
fn a_missing_path_keeps_its_values_for_later() {
    let mut kernel = Kernel::new();
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    frame(&mut kernel, view, 10, 1);
    count().set(7);
    assert_eq!(frame(&mut kernel, view, 10, 1), "n=7");
    let first = kernel.snapshot();
    drop(kernel);

    // Another app has no `root/app`: the values wait.
    let mut kernel = Kernel::new();
    let view = kernel.add_view(component(other, ()), Viewport::new(10, 1));
    kernel.restore(&first).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(frame(&mut kernel, view, 10, 1), "other");
    let second = kernel.snapshot();
    assert_eq!(second.views[0].values["root/app"]["n"], json!(7));
    drop(kernel);

    let mut kernel = Kernel::new();
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    kernel.restore(&second).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(frame(&mut kernel, view, 10, 1), "n=7");
}

#[test]
fn a_value_of_the_wrong_type_starts_fresh_without_failing() {
    let mut kernel = Kernel::new();
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    frame(&mut kernel, view, 10, 1);
    count().set(3);
    frame(&mut kernel, view, 10, 1);
    let mut snap = kernel.snapshot();
    drop(kernel);
    let values = snap.views[0]
        .values
        .get_mut("root/app")
        .unwrap_or_else(|| panic!("the app kept values"));
    values.insert("n".to_owned(), json!("three"));

    let mut kernel = Kernel::new();
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    assert_eq!(kernel.restore(&snap), Ok(()));
    assert_eq!(frame(&mut kernel, view, 10, 1), "n=0");
    // The bad value isn't kept, the fresh one is saved in its place.
    let snap = kernel.snapshot();
    assert_eq!(snap.views[0].values["root/app"]["n"], json!(0));
}

#[test]
fn restore_after_the_first_frame_is_refused() {
    let mut kernel = Kernel::new();
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    let snap = kernel.snapshot();
    frame(&mut kernel, view, 10, 1);
    assert_eq!(kernel.restore(&snap), Err(RestoreError::AfterFirstFrame));

    // A newer snapshot than this kernel reads is refused too.
    let mut kernel = Kernel::new();
    kernel.add_view(component(app, ()), Viewport::new(10, 1));
    let mut newer = snap;
    newer.version = 2;
    assert_eq!(kernel.restore(&newer), Err(RestoreError::Version(2)));
}

/// Adds a step to the list a module keeps.
fn step(mark: &str, old: Value) -> Value {
    let mut list = match old {
        Value::Array(list) => list,
        _ => Vec::new(),
    };
    list.push(Value::from(mark));
    Value::Array(list)
}

struct Upgraded;

impl Module for Upgraded {
    fn name(&self) -> &'static str {
        "upgraded"
    }

    fn register(&self, reg: &mut Registry) {
        // Out of order on purpose: they run by version.
        reg.migrate("tiling", 3, |old| step("to 3", old));
        reg.migrate("tiling", 2, |old| step("to 2", old));
    }
}

#[test]
fn migrations_run_in_order() {
    // Saved before any migration: version 1.
    let mut kernel = Kernel::new();
    kernel.add_view(component(other, ()), Viewport::new(10, 1));
    kernel.set_module_data("tiling", json!(["v1"]));
    let old = kernel.snapshot();
    assert_eq!(old.modules["tiling"].version, 1);
    drop(kernel);

    let mut kernel = Kernel::new();
    kernel.module(Upgraded).unwrap_or_else(|e| panic!("{e}"));
    kernel.add_view(component(other, ()), Viewport::new(10, 1));
    kernel.restore(&old).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        kernel.module_data("tiling"),
        Some(&json!(["v1", "to 2", "to 3"]))
    );
    let new = kernel.snapshot();
    assert_eq!(new.modules["tiling"].version, 3);

    // Data at version 2 only takes the step to 3.
    let mut at_two = old.clone();
    at_two
        .modules
        .get_mut("tiling")
        .unwrap_or_else(|| panic!("tiling saved"))
        .version = 2;
    let mut kernel = Kernel::new();
    kernel.module(Upgraded).unwrap_or_else(|e| panic!("{e}"));
    kernel.restore(&at_two).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(kernel.module_data("tiling"), Some(&json!(["v1", "to 3"])));

    // A module's data is saved at its newest version.
    let mut kernel = Kernel::new();
    kernel.module(Upgraded).unwrap_or_else(|e| panic!("{e}"));
    kernel.set_module_data("tiling", json!([]));
    assert_eq!(kernel.snapshot().modules["tiling"].version, 3);
}

#[test]
fn each_view_keeps_its_own_values() {
    let mut kernel = Kernel::new();
    let a = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    let b = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    frame(&mut kernel, a, 10, 1);
    // Rendered last, so it's the second view's count.
    count().set(2);
    assert_eq!(frame(&mut kernel, b, 10, 1), "n=2");
    assert_eq!(frame(&mut kernel, a, 10, 1), "n=0");
    let snap = kernel.snapshot();
    drop(kernel);

    let mut kernel = Kernel::new();
    let a = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    let b = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    kernel.restore(&snap).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(frame(&mut kernel, a, 10, 1), "n=0");
    assert_eq!(frame(&mut kernel, b, 10, 1), "n=2");
}

/// A snapshot with one shared note, as `persisted_values_come_back_after_restore` makes.
fn with_a_note() -> Snapshot {
    let mut kernel = Kernel::new();
    kernel.module(Notes).unwrap_or_else(|e| panic!("{e}"));
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 2));
    frame(&mut kernel, view, 10, 2);
    let id = kernel.spawn(registered("note", json!({})));
    pane().set(Some(id));
    frame(&mut kernel, view, 10, 2);
    kernel.snapshot()
}

/// `snap` as JSON with its first shared container's id set to `id`.
fn with_shared_id(snap: &Snapshot, id: u64) -> Snapshot {
    let mut json = serde_json::to_value(snap).unwrap_or_else(|e| panic!("{e}"));
    json["shared"][0]["id"] = json!(id);
    serde_json::from_value(json).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_shared_id_out_of_range_is_refused() {
    let snap = with_shared_id(&with_a_note(), u64::MAX);
    let mut kernel = Kernel::new();
    kernel.module(Notes).unwrap_or_else(|e| panic!("{e}"));
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 2));
    let id = snap.shared[0].id;
    assert_eq!(
        kernel.restore(&snap),
        Err(RestoreError::SharedIdOutOfRange(id))
    );
    // Nothing changed: a fresh app, and spawns still number from 0.
    assert_eq!(kernel.snapshot().shared.len(), 0);
    let first = kernel.spawn(registered("note", json!({})));
    assert_eq!(serde_json::to_value(first).ok(), Some(json!(0)));
    assert_eq!(frame(&mut kernel, view, 10, 2), "n=0\n");
}

#[test]
fn a_shared_id_twice_is_refused() {
    let mut snap = with_a_note();
    let twin = snap.shared[0].clone();
    snap.shared.push(twin.clone());
    let mut kernel = Kernel::new();
    kernel.module(Notes).unwrap_or_else(|e| panic!("{e}"));
    let view = kernel.add_view(component(app, ()), Viewport::new(10, 2));
    assert_eq!(
        kernel.restore(&snap),
        Err(RestoreError::DuplicateShared(twin.id))
    );
    assert_eq!(kernel.snapshot().shared.len(), 0, "nothing was spawned");
    assert_eq!(frame(&mut kernel, view, 10, 2), "n=0\n");
}

#[test]
fn views_with_nowhere_to_go_are_kept() {
    let mut kernel = Kernel::new();
    let a = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    let b = kernel.add_view(component(desk, ()), Viewport::new(20, 3));
    frame(&mut kernel, a, 10, 1);
    count().set(4);
    frame(&mut kernel, a, 10, 1);
    key(&mut kernel, b, KeyCode::Tab);
    kernel.set_mode(b, "insert");
    frame(&mut kernel, b, 20, 3);
    let first = kernel.snapshot();
    drop(kernel);

    // Only one view this time: the second waits.
    let mut kernel = Kernel::new();
    let a = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    kernel.restore(&first).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(frame(&mut kernel, a, 10, 1), "n=4");
    let second = kernel.snapshot();
    assert_eq!(second, first, "the second view came through as it was");

    let mut kernel = Kernel::new();
    let a = kernel.add_view(component(app, ()), Viewport::new(10, 1));
    let b = kernel.add_view(component(desk, ()), Viewport::new(80, 24));
    kernel.restore(&second).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(frame(&mut kernel, a, 10, 1), "n=4");
    assert_eq!(frame(&mut kernel, b, 20, 3), "20x3\n*a\n b");
    assert_eq!(kernel.mode(b), "insert");
}

/// A hundred focusable rows in a list.
fn focusable_list() -> Element {
    VirtualList::new(100, |i| {
        Element::from(Text::new(format!("row {i}"))).focusable(true)
    })
    .focusable_rows(|_| true)
    .into()
}

/// Ten focusable lines in a plain scrolling container.
fn focusable_scroll() -> Element {
    let mut stack = Stack::new();
    for i in 0..10u64 {
        stack = stack.child(
            Element::from(Text::new(format!("row {i}")))
                .key(i)
                .focusable(true),
        );
    }
    Element::from(stack).scroll(Scroll::Vertical)
}

/// The focus a view saves after three Tabs, and what a new kernel
/// restored from that snapshot has after two frames.
fn focus_round_trip(make: fn() -> Element) -> (Option<String>, Option<String>) {
    let mut kernel = Kernel::new();
    let view = kernel.add_view(make(), Viewport::new(20, 5));
    frame(&mut kernel, view, 20, 5);
    for _ in 0..3 {
        kernel.events(view, vec![Event::Key(KeyEvent::from(KeyCode::Tab))]);
        frame(&mut kernel, view, 20, 5);
    }
    let snap = kernel.snapshot();
    let saved = snap.views[0].focus.clone();
    let mut kernel = Kernel::new();
    let view = kernel.add_view(make(), Viewport::new(20, 5));
    kernel
        .restore(&snap)
        .unwrap_or_else(|error| panic!("{error}"));
    frame(&mut kernel, view, 20, 5);
    frame(&mut kernel, view, 20, 5);
    (saved, kernel.snapshot().views[0].focus.clone())
}

#[test]
fn focus_on_a_list_row_comes_back_after_restore() {
    let (saved, back) = focus_round_trip(focusable_list);
    assert!(saved.is_some());
    assert_eq!(back, saved);
}

#[test]
fn focus_in_a_scrolling_container_comes_back_after_restore() {
    let (saved, back) = focus_round_trip(focusable_scroll);
    assert!(saved.is_some());
    assert_eq!(back, saved);
}

#[test]
fn a_shared_id_spawned_and_gone_before_the_restore_is_refused() {
    let snap = with_a_note();
    let mut kernel = Kernel::new();
    kernel.module(Notes).unwrap_or_else(|e| panic!("{e}"));
    let _view = kernel.add_view(component(app, ()), Viewport::new(10, 2));
    let gone = kernel.spawn(Text::new("t").into());
    kernel.despawn(gone);
    let id = snap.shared[0].id;
    assert_eq!(id, gone, "the snapshot's note has the number spawned");
    assert_eq!(kernel.restore(&snap), Err(RestoreError::SharedTaken(id)));
    assert_eq!(
        kernel.snapshot().shared.len(),
        0,
        "its number names nothing"
    );
}

thread_local! {
    static FAIL: Cell<bool> = const { Cell::new(false) };
    static TICK: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

/// Fails before its hooks while `FAIL` is set; else shows the count it
/// keeps.
fn shaky(cx: &mut Cx, _tick: &u32) -> Element {
    assert!(!FAIL.with(Cell::get), "failing on purpose");
    let n = cx.use_persisted("n", || 0_u32);
    Text::new(format!("n={}", n.get())).into()
}

fn ticking(cx: &mut Cx, _: &()) -> Element {
    let tick = cx.use_state(|| 0_u32);
    TICK.with(|t| t.set(Some(tick)));
    component(shaky, tick.get())
}

#[test]
fn a_value_restored_waits_past_a_first_render_that_failed() {
    FAIL.with(|f| f.set(false));
    let mut kernel = Kernel::new();
    let view = kernel.add_view(component(ticking, ()), Viewport::new(10, 1));
    frame(&mut kernel, view, 10, 1);
    let snap = {
        let mut json = serde_json::to_value(kernel.snapshot()).unwrap_or_else(|e| panic!("{e}"));
        let text = json.to_string().replace("\"n\":0", "\"n\":7");
        json = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
        serde_json::from_value::<Snapshot>(json).unwrap_or_else(|e| panic!("{e}"))
    };
    let mut kernel = Kernel::new();
    let view = kernel.add_view(component(ticking, ()), Viewport::new(10, 1));
    kernel.restore(&snap).unwrap_or_else(|e| panic!("{e}"));
    FAIL.with(|f| f.set(true));
    frame(&mut kernel, view, 10, 1);
    FAIL.with(|f| f.set(false));
    TICK.with(Cell::get)
        .unwrap_or_else(|| panic!("the app rendered"))
        .update(|t| *t += 1);
    assert_eq!(frame(&mut kernel, view, 10, 1), "n=7");
}
