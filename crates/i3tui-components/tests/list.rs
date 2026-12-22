//! The list: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=list` runs these.

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

use i3tui_components::{Border, Feed, List, ListItem};
use serde_json::json;

/// A feed of a schema, then `n` rows one line each, `row-000` first.
fn lines(n: usize) -> Feed {
    let mut text = json!({"schema": {"columns": ["key", "name"]}}).to_string();
    for at in 0..n {
        let name = format!("row-{at:03}");
        text.push('\n');
        text.push_str(&json!({"upsert": [{"key": name, "name": name}]}).to_string());
    }
    text.push('\n');
    Feed::json_lines(std::io::Cursor::new(text.into_bytes()))
}

/// Keeping its newest five, a list fed fifty shows the newest, and no
/// more than five and the one row over it before a batch goes.
#[test]
fn a_list_keeping_its_newest_shows_only_them() {
    let mut t = app(List::feed(lines(50)).keep_last(5), 60, 24);
    assert!(frames_until(&mut t, "row-049"), "{}", t.screen());
    let screen = t.screen();
    let shown = (0..50)
        .filter(|at| screen.contains(&format!("row-{at:03}")))
        .count();
    assert!((5..=6).contains(&shown), "{shown} rows shown\n{screen}");
    assert!(!screen.contains("row-000"), "{screen}");
}

/// The column `text` starts at on the row that holds it.
fn find_on_screen(t: &i3tui_kernel::testing::TestApp, text: &str) -> Option<(u16, u16)> {
    let buf = t.buffer();
    (0..buf.area.height).find_map(|y| {
        let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
        let at = line.find(text)?;
        Some((u16::try_from(line[..at].chars().count()).ok()?, y))
    })
}

/// The letters a search matched, marked: bold, in another colour than
/// the rest of the text.
#[test]
fn marked_letters_stand_out_from_the_rest() {
    // Off the cursor's row, which is bold all across.
    let list = i3tui_components::List::new([
        i3tui_components::ListItem::new("plain"),
        i3tui_components::ListItem::new("picker launch").marked([0, 2]),
    ]);
    let mut t = app(list, 40, 6);
    t.frame();
    let Some((x, y)) = find_on_screen(&t, "picker launch") else {
        panic!("{}", t.screen())
    };
    let buf = t.buffer();
    // "picker": the p and the c marked, the i between them not.
    let (first, between, third) = (&buf[(x, y)], &buf[(x + 1, y)], &buf[(x + 2, y)]);
    let bold = ratatui_core::style::Modifier::BOLD;
    assert!(
        first.modifier.contains(bold) && third.modifier.contains(bold),
        "marked bold"
    );
    assert!(!between.modifier.contains(bold), "unmarked plain");
    assert_ne!(first.fg, between.fg, "marked in another colour");
    assert_eq!(first.fg, third.fg);
}

/// Cut short with `…`, a mark past the cut isn't drawn over the `…`.
#[test]
fn a_mark_past_the_cut_isnt_drawn() {
    let list = i3tui_components::List::new([
        i3tui_components::ListItem::new("plain"),
        i3tui_components::ListItem::new("abcdefghijklmnopqrstuvwxyz").marked([25]),
    ]);
    let mut t = app(list, 12, 4);
    t.frame();
    let buf = t.buffer();
    let bold = ratatui_core::style::Modifier::BOLD;
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            let cell = &buf[(x, y)];
            if cell.symbol() == "…" || cell.symbol() == "z" {
                assert!(
                    !cell.modifier.contains(bold),
                    "marked at {x},{y}: {}",
                    t.screen()
                );
            }
        }
    }
}

/// Run up from the bottom, the first row is on the last line and the
/// next above it; Up goes to the next row, as in a finder, and a click
/// picks the row drawn where it lands.
#[test]
fn from_the_bottom_the_first_row_is_last_and_up_goes_to_the_next() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_components::ListItem;
    use i3tui_kernel::KeyCode;

    let picked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&picked);
    let list = List::new([
        ListItem::new("first"),
        ListItem::new("second"),
        ListItem::new("third"),
    ])
    .border(i3tui_components::Border::None)
    .from_bottom(true)
    .on_select(move |key| log.borrow_mut().push(key.to_owned()))
    .autofocus(true);
    let mut t = app(list, 30, 8);
    t.frame();
    t.frame();
    let row = |t: &i3tui_kernel::testing::TestApp, word| find_on_screen(t, word).map(|(_, y)| y);
    let (Some(a), Some(b), Some(c)) = (row(&t, "first"), row(&t, "second"), row(&t, "third"))
    else {
        panic!("{}", t.screen())
    };
    assert_eq!(
        (a, b, c),
        (7, 6, 5),
        "up from the last line:\n{}",
        t.screen()
    );
    t.press(KeyCode::Up);
    t.frame();
    assert_eq!(
        picked.borrow().last().map(String::as_str),
        Some("1"),
        "{:?}",
        picked.borrow()
    );
    t.click(3, 5);
    t.frame();
    assert_eq!(
        picked.borrow().last().map(String::as_str),
        Some("2"),
        "{:?}",
        picked.borrow()
    );
}

/// A row's detail sits at its right, cut short to half the row at
/// most, and gives way on a row too narrow for even that.
#[test]
fn a_detail_sits_at_the_right_and_gives_way_when_narrow() {
    use i3tui_components::ListItem;
    let list = |detail: &str| {
        List::new([ListItem::new("split").detail(detail)]).border(i3tui_components::Border::None)
    };
    let mut t = app(list("tree"), 30, 2);
    t.frame();
    let (Some((text_x, y)), Some((detail_x, dy))) =
        (find_on_screen(&t, "split"), find_on_screen(&t, "tree"))
    else {
        panic!("{}", t.screen())
    };
    assert_eq!(y, dy);
    assert!(detail_x > text_x + 10, "at the right:\n{}", t.screen());
    let mut cut = app(list("a long way from here"), 20, 2);
    cut.frame();
    assert!(
        find_on_screen(&cut, "split").is_some() && find_on_screen(&cut, "a long").is_some(),
        "both, the detail cut short:\n{}",
        cut.screen()
    );
    let mut narrow = app(list("tree"), 6, 2);
    narrow.frame();
    assert!(
        find_on_screen(&narrow, "tr").is_none(),
        "{}",
        narrow.screen()
    );
}

/// On the cursor's row the detail takes the row's colours: muted on the
/// cursor's ground would not read.
#[test]
fn on_the_cursor_row_the_detail_takes_the_rows_colours() {
    use i3tui_components::ListItem;
    let list = List::new([
        ListItem::new("one").detail("here"),
        ListItem::new("two").detail("there"),
    ])
    .border(i3tui_components::Border::None);
    let mut t = app(list, 30, 3);
    t.frame();
    let (Some((one, y1)), Some((here, _)), Some((two, y2)), Some((there, _))) = (
        find_on_screen(&t, "one"),
        find_on_screen(&t, "here"),
        find_on_screen(&t, "two"),
        find_on_screen(&t, "there"),
    ) else {
        panic!("{}", t.screen())
    };
    let buf = t.buffer();
    assert_eq!(buf[(here, y1)].fg, buf[(one, y1)].fg, "on the cursor's row");
    assert_ne!(buf[(there, y2)].fg, buf[(two, y2)].fg, "muted off it");
}

/// From the bottom, a click picks the row drawn where it lands.
#[test]
fn from_the_bottom_a_click_picks_the_row_drawn_there() {
    use i3tui_components::ListItem;
    use std::cell::RefCell;
    use std::rc::Rc;
    let picked = Rc::new(RefCell::new(Vec::<String>::new()));
    let seen = Rc::clone(&picked);
    let list = List::new([
        ListItem::new("one").key("0"),
        ListItem::new("two").key("1"),
        ListItem::new("three").key("2"),
    ])
    .from_bottom(true)
    .border(i3tui_components::Border::None)
    .on_pick(move |key| seen.borrow_mut().push(key.to_owned()));
    let mut t = app(list, 20, 8);
    t.frame();
    let Some((x, y)) = find_on_screen(&t, "two") else {
        panic!("{}", t.screen())
    };
    t.click(x, y);
    t.frame();
    assert_eq!(*picked.borrow(), ["1"], "{}", t.screen());
}

/// A chip is a word before the text on its variant's colour; the texts
/// of every row line up past the widest chip.
#[test]
fn a_chip_sits_before_the_text_and_the_texts_line_up() {
    use i3tui_components::ListItem;
    use i3tui_theme::Variant;
    let list = List::new([
        ListItem::new("web").chip("running", Variant::Success),
        ListItem::new("db").chip("off", Variant::Danger),
        ListItem::new("cache"),
    ])
    .border(i3tui_components::Border::None);
    let mut t = app(list, 30, 4);
    t.frame();
    let at =
        |word: &str| find_on_screen(&t, word).unwrap_or_else(|| panic!("{word}: {}", t.screen()));
    let ((run_x, y), (web_x, _), (db_x, _), (cache_x, _)) =
        (at("running"), at("web"), at("db"), at("cache"));
    assert!(run_x < web_x, "the chip first:\n{}", t.screen());
    assert_eq!(
        (web_x, db_x),
        (cache_x, cache_x),
        "lined up:\n{}",
        t.screen()
    );
    let buf = t.buffer();
    assert_ne!(buf[(run_x, y)].bg, buf[(web_x, y)].bg, "on its colour");
}

/// A detail shorter than three cells shows when it fits whole: a key
/// like `w` beside its command.
#[test]
fn a_short_detail_that_fits_whole_shows() {
    let list = List::new([ListItem::new("layout tabbed").detail("w")]).border(Border::None);
    let t = app(list, 30, 2);
    assert!(
        t.screen()
            .lines()
            .next()
            .is_some_and(|row| row.trim_end().ends_with(" w")),
        "{}",
        t.screen()
    );
}

/// Unlit, no row is marked, though the cursor keeps its place.
#[test]
fn unlit_marks_no_row() {
    let items = || [ListItem::new("one"), ListItem::new("two")];
    let t = app(List::new(items()).border(Border::None).unlit(true), 20, 3);
    assert!(!t.screen().contains('▌'), "{}", t.screen());
    let t = app(List::new(items()).border(Border::None), 20, 3);
    assert!(t.screen().contains('▌'), "{}", t.screen());
}

/// A row's level slides in from the right as it opens, and out as it
/// closes, unless motion is reduced: its Drawer moves it.
#[test]
fn a_level_slides_in_and_out_unless_motion_is_reduced() {
    use i3tui_components::Look;
    use i3tui_kernel::testing::TestApp;
    use i3tui_kernel::{Element, KeyCode, Provider};
    use i3tui_theme::Theme;
    use std::time::Duration;
    for still in [false, true] {
        let rows = [json!({"key": "r0", "name": "NVDA", "deep": {"note": "hi"}})];
        let list = List::feed(Feed::rows(rows)).title("rows").autofocus(true);
        let root: Element = Provider::new(Theme::default())
            .child(
                Provider::new(Look {
                    plain: false,
                    still,
                })
                .child(list),
            )
            .into();
        let mut t = TestApp::new(root).size(60, 10);
        assert!(frames_until(&mut t, "NVDA"), "{}", t.screen());
        t.press(KeyCode::Enter);
        t.frame();
        let first = find_on_screen(&t, "deep").map(|at| at.0);
        t.advance(Duration::from_millis(500));
        t.frame();
        let done = find_on_screen(&t, "deep").map(|at| at.0);
        assert!(done.is_some(), "the level opened:\n{}", t.screen());
        if still {
            assert_eq!(first, done, "reduced motion: in at once");
        } else {
            assert!(
                first.is_none_or(|x| Some(x) > done),
                "sliding in: {first:?} then {done:?}"
            );
        }
        t.press(KeyCode::Esc);
        t.frame();
        let closing = find_on_screen(&t, "deep").map(|at| at.0);
        t.advance(Duration::from_millis(500));
        t.frame();
        assert!(
            find_on_screen(&t, "deep").is_none(),
            "closed:\n{}",
            t.screen()
        );
        if still {
            assert!(closing.is_none(), "reduced motion: out at once");
        } else {
            assert!(
                closing.is_some_and(|x| Some(x) >= done),
                "sliding out: {closing:?}"
            );
        }
    }
}
