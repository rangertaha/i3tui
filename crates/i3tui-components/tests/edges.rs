//! `h j k l` and the arrows leave a component at its edge, that way
//! through the tree, as i3 moves between its containers: each component
//! that takes them, with something to focus on every side of it.
#![allow(clippy::unwrap_used, reason = "tests")]

use i3tui_components::kanban::{Card, Column as Lane};
use i3tui_components::{
    Accordion, Breadcrumb, Button, ButtonGroup, Calendar, Column, DataTable, Diff, Feed, Heatmap,
    Inspector, Kanban, Ladder, List, ListItem, LogView, Markdown, MemorySource, Menu, MenuItem,
    Navbar, OrderTicket, Pagination, Radio, Range, Select, StreamTable, Tabs, Tree, Treemap,
};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Children, Element, KeyCode, Layout, Limits, Mods, Size, Stack, Text};
use ratatui_core::layout::Rect;
use serde_json::json;

/// One child in the middle, the others above, left, right and below it.
struct Round;

impl Layout for Round {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, a: Rect, _: &mut Children<'_>, out: &mut Vec<Rect>) {
        let (w, h) = (a.width - 16, a.height - 2);
        out.push(Rect::new(a.x + 8, a.y + 1, w, h));
        out.push(Rect::new(a.x, a.y, a.width, 1));
        out.push(Rect::new(a.x, a.y + 1, 8, h));
        out.push(Rect::new(a.x + 8 + w, a.y + 1, 8, h));
        out.push(Rect::new(a.x, a.y + 1 + h, a.width, 1));
    }
}

fn side(name: &'static str) -> Element {
    Element::from(Text::new(name)).focusable(true).key(name)
}

/// `what` in the middle, with the focus in it.
fn round(what: Element) -> TestApp {
    let root = Stack::new()
        .child(what.key("middle"))
        .child(side("above"))
        .child(side("left"))
        .child(side("right"))
        .child(side("below"));
    let mut t = TestApp::new(Element::from(root).layout(Round)).size(76, 16);
    settle(&mut t);
    t.press(KeyCode::Tab);
    settle(&mut t);
    t
}

fn settle(t: &mut TestApp) {
    for _ in 0..200 {
        t.frame();
        if t.with(|k| k.is_idle()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// Which side the focus is on, none while it's in the middle.
fn at(t: &TestApp) -> Option<&'static str> {
    let path = t.focused().unwrap_or_default();
    ["above", "left", "right", "below"]
        .into_iter()
        .find(|name| path.contains(name))
}

const WAYS: [(char, KeyCode, &str); 4] = [
    ('h', KeyCode::Left, "left"),
    ('j', KeyCode::Down, "below"),
    ('k', KeyCode::Up, "above"),
    ('l', KeyCode::Right, "right"),
];

type Make = fn() -> Element;

/// Each component, and the ways out of it. The rest are its own: `h` and
/// `l` where they fold stay, however little there is to fold.
#[allow(clippy::too_many_lines, reason = "a list, one after another")]
fn components() -> Vec<(&'static str, Make, &'static str)> {
    fn rows() -> impl Iterator<Item = serde_json::Value> {
        (0..5).map(|i| json!({"key": format!("k{i}"), "name": format!("row {i}"), "n": i}))
    }
    fn cols() -> [Column; 2] {
        [Column::new("Name"), Column::number("N")]
    }
    fn day(d: u32) -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
    }
    const DOC: &str = "# One\n\nTwo\n\n- three\n- four\n";
    vec![
        (
            "StreamTable",
            || StreamTable::new(cols()).rows(rows()).into(),
            "hjkl",
        ),
        (
            "DataTable",
            || DataTable::new(cols(), MemorySource::new(rows())).into(),
            "hjkl",
        ),
        (
            "List",
            || List::new(["a", "b", "c"].map(ListItem::new)).into(),
            "hjkl",
        ),
        (
            "Tree",
            || {
                Tree::new(0usize)
                    .children(|n| if *n < 3 { vec![n + 1] } else { vec![] })
                    .into()
            },
            "jk",
        ),
        (
            "Inspector",
            || Inspector::new(json!({"a": 1, "b": 2})).into(),
            "jk",
        ),
        ("Markdown", || Markdown::new(DOC).into(), "hjkl"),
        ("Diff", || Diff::strings("a\nb", "a\nc").into(), "jk"),
        (
            "LogView",
            || LogView::new(["one", "two", "three"]).into(),
            "hjkl",
        ),
        (
            "Accordion",
            || {
                Accordion::new()
                    .item("a", Text::new("x"))
                    .item("b", Text::new("y"))
                    .into()
            },
            "hjkl",
        ),
        (
            "Breadcrumb",
            || Breadcrumb::new(["a", "b", "c"]).into(),
            "hjkl",
        ),
        ("Pagination", || Pagination::new(4).into(), "hjkl"),
        ("Button", || Button::new("ok").into(), "hjkl"),
        (
            "ButtonGroup",
            || ButtonGroup::new(["a", "b"]).into(),
            "hjkl",
        ),
        ("Radio", || Radio::new(["a", "b", "c"]).into(), "hjkl"),
        ("Range", || Range::new(0.0..=10.0).into(), "hjkl"),
        (
            "Navbar",
            || {
                Navbar::new()
                    .link("a", true, || ())
                    .link("b", false, || ())
                    .into()
            },
            "hjkl",
        ),
        (
            "Heatmap",
            || {
                Heatmap::days((1..=28).map(|d| (day(d), 3)))
                    .from(day(1))
                    .to(day(28))
                    .into()
            },
            "hjkl",
        ),
        (
            "Tabs",
            || {
                Tabs::new()
                    .tab("a", Text::new("x"))
                    .tab("b", Text::new("y"))
                    .into()
            },
            "hjkl",
        ),
        (
            "Ladder",
            || {
                let rows = (0..3).map(|i| json!({"side": "bid", "price": 10 - i, "size": 1}));
                Ladder::new("AAA").tick(1.0).feed(Feed::rows(rows)).into()
            },
            "hjkl",
        ),
        (
            "Menu",
            || {
                Menu::new(["a", "b"].map(MenuItem::new))
                    .on_select(|_| ())
                    .into()
            },
            "jk",
        ),
        // Its days go on without end.
        ("Calendar", || Calendar::month().into(), ""),
    ]
}

#[test]
fn every_component_lets_the_focus_go_at_its_edge() {
    let mut wrong = Vec::new();
    for (name, make, out) in components() {
        for (letter, arrow, to) in WAYS {
            for code in [KeyCode::Char(letter), arrow] {
                let mut t = round(make());
                assert_eq!(at(&t), None, "{name} takes no focus: {:?}", t.focused());
                let mut presses = 0;
                while at(&t).is_none() && presses < 60 {
                    t.press(code);
                    settle(&mut t);
                    presses += 1;
                }
                let want = out.contains(letter).then_some(to);
                if at(&t) != want {
                    wrong.push(format!("{name} {code:?}: at {:?}, not {want:?}", at(&t)));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// With the tree's keys off a component keeps them at its edge, as taken.
#[test]
fn with_the_tree_s_keys_off_nothing_leaves() {
    for (name, make, _) in components() {
        let mut t = round(make());
        t.kernel_mut().set_tree_keys(false);
        for (letter, _, _) in WAYS {
            for _ in 0..20 {
                t.press(KeyCode::Char(letter));
                t.frame();
            }
        }
        assert_eq!(at(&t), None, "{name}");
    }
}

/// On a row of tabs `j` goes into the tab and `k` to what's above the
/// tabs, and `k` from the top of the tab comes back to the row.
#[test]
fn from_a_tab_down_goes_in_and_up_goes_above() {
    let tabs = Tabs::new()
        .tab("One", List::new(["a", "b"].map(ListItem::new)))
        .tab("Two", List::new(["c", "d"].map(ListItem::new)));
    let mut t = round(tabs.into());
    let row = t.focused().unwrap();
    let mut press = |c: char| {
        t.press(KeyCode::Char(c));
        settle(&mut t);
        (at(&t), t.focused().unwrap(), t.screen())
    };
    let (_, on, screen) = press('l');
    assert!(
        on == row && screen.contains('c'),
        "the second tab: {screen}"
    );
    let (_, inside, _) = press('j');
    assert!(inside != row && inside.contains("List"), "{inside}");
    // Down the list's two rows, then up them and out.
    press('j');
    assert_eq!(press('k').1, inside);
    assert_eq!(press('k').1, row);
    assert_eq!(press('k').0, Some("above"));
    assert_eq!(press('j').1, row);
}

/// Choosing rows, `j` at the last one stays: it's the choice that ends.
#[test]
fn visual_mode_stays_in_the_table() {
    let rows = (0..3).map(|i| json!({"key": format!("k{i}"), "name": i}));
    let table = StreamTable::new([Column::new("Name")]).rows(rows);
    let mut t = round(table.into());
    t.press_with(KeyCode::Char('v'), Mods::NONE);
    for _ in 0..8 {
        t.press(KeyCode::Char('j'));
        settle(&mut t);
    }
    assert_eq!(at(&t), None);
}

/// Where `h` and `l` fold they stay in the table, whether or not there's
/// anything to fold, and `j` that only ends a `z` stays too.
#[test]
fn a_nested_table_keeps_h_and_l() {
    let rows = [
        json!({"key": "a", "name": "alpha", "n": 1, "parent": ""}),
        json!({"key": "b", "name": "beta", "n": 2, "parent": "a"}),
        json!({"key": "c", "name": "gamma", "n": 3, "parent": ""}),
    ];
    let table = StreamTable::new([Column::new("Name"), Column::number("N")])
        .rows(rows)
        .nest_by("parent");
    let mut t = round(table.into());
    // On a folded row, then on one with nothing under it.
    for down in [0, 1] {
        for _ in 0..down {
            t.press(KeyCode::Char('j'));
            settle(&mut t);
        }
        for code in ['h', 'h', 'l', 'l', 'l', 'l', 'h', 'h', 'h'] {
            t.press(KeyCode::Char(code));
            settle(&mut t);
            assert_eq!(at(&t), None, "{code}: {}", t.screen());
        }
    }
    t.press(KeyCode::Char('G'));
    settle(&mut t);
    for code in ['z', 'j'] {
        t.press(KeyCode::Char(code));
        settle(&mut t);
    }
    assert_eq!(at(&t), None);
    t.press(KeyCode::Char('j'));
    settle(&mut t);
    assert_eq!(at(&t), Some("below"));
}

/// A list open over the page takes every move: at its ends one
/// went on to what's behind, which closed it.
#[test]
fn an_open_popup_keeps_the_moves_at_its_ends() {
    let select: Make = || Select::new(["a", "b", "c"]).into();
    let search: Make = || Select::new(["a", "b", "c"]).search(true).into();
    for (name, make) in [("Select", select), ("search", search)] {
        for (letter, arrow, _) in WAYS {
            let codes: &[KeyCode] = if name == "search" {
                &[arrow]
            } else {
                &[arrow, KeyCode::Char(letter)]
            };
            for code in codes.iter().filter(|_| "jk".contains(letter)) {
                let mut t = round(make());
                t.press(KeyCode::Enter);
                settle(&mut t);
                for _ in 0..6 {
                    t.press(*code);
                    settle(&mut t);
                }
                assert_eq!(at(&t), None, "{name} {code:?}: {}", t.screen());
            }
        }
    }
}

/// `l` is a limit order on the ticket, so only the arrows go right.
#[test]
fn the_order_ticket_lets_go_past_its_fields() {
    for (letter, arrow, to) in WAYS {
        for code in [KeyCode::Char(letter), arrow] {
            let mut t = round(OrderTicket::new("AAA").into());
            // Out of the symbol, which it starts in.
            t.press(KeyCode::Esc);
            for _ in 0..12 {
                t.press(code);
                settle(&mut t);
            }
            let want = (code != KeyCode::Char('l')).then_some(to);
            assert_eq!(at(&t), want, "{code:?}: {}", t.screen());
        }
    }
}

/// The treemap took the letters and not the arrows, and never let go.
#[test]
fn the_treemap_takes_the_arrows_and_lets_go() {
    for (letter, arrow, to) in WAYS {
        for code in [KeyCode::Char(letter), arrow] {
            let map = Treemap::new([5.0, 3.0, 2.0]).weight(|n| *n);
            let mut t = round(map.into());
            for _ in 0..8 {
                t.press(code);
                settle(&mut t);
            }
            assert_eq!(at(&t), Some(to), "{code:?}: {}", t.screen());
        }
    }
}

/// With a card open its keys are the card's: a move past the last card
/// left the board and closed it. Closed again, a move leaves.
#[test]
fn an_open_card_keeps_every_move() {
    let board = || {
        Kanban::new()
            .column(Lane::new("todo", "To do"))
            .cards([Card::new("a", "First").column("todo")])
    };
    for (letter, arrow, to) in WAYS {
        for code in [KeyCode::Char(letter), arrow] {
            let mut t = round(board().into());
            t.press(KeyCode::Enter);
            settle(&mut t);
            for _ in 0..3 {
                t.press(code);
                settle(&mut t);
                assert_eq!(at(&t), None, "{code:?}, open: {}", t.screen());
            }
            t.press(KeyCode::Esc);
            settle(&mut t);
            t.press(code);
            settle(&mut t);
            assert_eq!(at(&t), Some(to), "{code:?}, closed: {}", t.screen());
        }
    }
}

/// The agenda's last event open, `j` left the calendar and closed it.
#[test]
fn an_open_event_keeps_the_moves_past_the_last() {
    use i3tui_components::calendar::Event;
    let day = chrono::NaiveDate::from_ymd_opt(2026, 11, 5).unwrap();
    for code in [KeyCode::Char('j'), KeyCode::Down] {
        let agenda = Calendar::agenda()
            .today(day)
            .date(day)
            .events([Event::new("e", "Review", "meeting").all_day(day)]);
        let mut t = round(agenda.into());
        t.press(KeyCode::Char('j'));
        settle(&mut t);
        t.press(KeyCode::Enter);
        settle(&mut t);
        for _ in 0..3 {
            t.press(code);
            settle(&mut t);
            assert_eq!(at(&t), None, "{code:?}, open: {}", t.screen());
        }
        t.press(KeyCode::Esc);
        settle(&mut t);
        t.press(code);
        settle(&mut t);
        assert_eq!(at(&t), Some("below"), "{code:?}, closed: {}", t.screen());
    }
}
