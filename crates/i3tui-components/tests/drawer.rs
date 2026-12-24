//! The drawer: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=drawer` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!(
    "drawer",
    Drawer::new(Text::new("panel"))
        .over(Text::new("under"))
        .open(true)
);

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use i3tui_components::{Button, CloseReason, ComponentEvent, Drawer, Edge, Look};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, KeyCode, Provider, Stack, Text, component};
use i3tui_theme::Theme;

/// What's under it: a word in each corner, and a button at the top left
/// that counts its presses.
fn under(pressed: &Rc<RefCell<u32>>) -> Element {
    let pressed = Rc::clone(pressed);
    Stack::new()
        .child(Button::new("Under").on_press(move || *pressed.borrow_mut() += 1))
        .into()
}

/// What a test keeps of the app: the closes counted and why, the presses
/// on the content's button, and the drawer's open state once rendered.
#[derive(Clone, Default)]
struct Kept {
    closes: Rc<RefCell<u32>>,
    why: Rc<RefCell<Vec<CloseReason>>>,
    pressed: Rc<RefCell<u32>>,
    open: Rc<RefCell<Option<i3tui_kernel::State<bool>>>>,
}

impl PartialEq for Kept {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.closes, &other.closes)
    }
}

#[derive(Clone, PartialEq)]
struct Demo {
    edge: Edge,
    share: u16,
    title: Option<&'static str>,
    kept: Kept,
}

/// A drawer kept open in the app's state, each close counted, and the
/// content's button presses counted too.
fn shown(cx: &mut Cx, p: &Demo) -> Element {
    let open = cx.use_state(|| true);
    *p.kept.open.borrow_mut() = Some(open);
    let closes = Rc::clone(&p.kept.closes);
    let why = Rc::clone(&p.kept.why);
    let mut drawer = Drawer::new(Text::new("PANEL"))
        .over(under(&p.kept.pressed))
        .edge(p.edge)
        .share(p.share)
        .open(open.get())
        .on_close(move |reason| {
            *closes.borrow_mut() += 1;
            why.borrow_mut().push(reason);
            open.set(false);
        });
    if let Some(title) = p.title {
        drawer = drawer.title(title);
    }
    drawer.into()
}

fn demo(p: Demo) -> Element {
    component(shown, p)
}

fn right(share: u16, kept: &Kept) -> Demo {
    Demo {
        edge: Edge::Right,
        share,
        title: None,
        kept: kept.clone(),
    }
}

/// The column the text `word` starts at on row `y`, if it's there.
fn column_of(t: &TestApp, y: u16, word: &str) -> Option<u16> {
    let buf = t.buffer();
    let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
    let at = line.find(word)?;
    // Each cell is one character here.
    u16::try_from(line[..at].chars().count()).ok()
}

/// The rows holding `word`.
fn rows_with(t: &TestApp, word: &str) -> Vec<u16> {
    let buf = t.buffer();
    (0..buf.area.height)
        .filter(|&y| {
            let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            line.contains(word)
        })
        .collect()
}

#[test]
fn open_it_covers_its_share_on_its_edge_and_the_rest_shows() {
    let kept = Kept::default();
    let root = demo(right(50, &kept));
    let mut t = app(root, 40, 6);
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("Under"), "{screen}");
    assert!(screen.contains("PANEL"), "{screen}");
    let Some(row) = rows_with(&t, "PANEL").first().copied() else {
        panic!("{screen}")
    };
    // Its frame starts at the middle; the panel's text inside it.
    let Some(x) = column_of(&t, row, "PANEL") else {
        panic!("{screen}")
    };
    assert!((20..24).contains(&x), "PANEL at {x}:\n{screen}");
}

#[test]
fn each_edge_puts_it_on_that_side() {
    let kept = Kept::default();
    for (edge, check) in [
        (Edge::Left, "left"),
        (Edge::Top, "top"),
        (Edge::Bottom, "bottom"),
    ] {
        let root = demo(Demo {
            edge,
            ..right(50, &kept)
        });
        let mut t = app(root, 40, 10);
        t.frame();
        let screen = t.screen();
        let rows = rows_with(&t, "PANEL");
        let Some(&row) = rows.first() else {
            panic!("{check}: no panel\n{screen}")
        };
        let x = column_of(&t, row, "PANEL").unwrap_or(u16::MAX);
        match check {
            "left" => assert!(x < 4, "{check}: at {x}\n{screen}"),
            "top" => assert!(row < 4, "{check}: row {row}\n{screen}"),
            _ => assert!(row >= 5, "{check}: row {row}\n{screen}"),
        }
    }
}

#[test]
fn its_title_is_its_first_row() {
    let kept = Kept::default();
    let root = demo(Demo {
        title: Some("Details"),
        ..right(60, &kept)
    });
    let mut t = app(root, 40, 6);
    t.frame();
    let title = rows_with(&t, "Details");
    let body = rows_with(&t, "PANEL");
    assert!(
        matches!((title.first(), body.first()), (Some(a), Some(b)) if a < b),
        "{}",
        t.screen()
    );
}

#[test]
fn esc_slides_it_away() {
    let kept = Kept::default();
    let root = demo(right(50, &kept));
    let mut t = app(root, 40, 6);
    t.frame();
    t.frame();
    t.press(KeyCode::Esc);
    t.frame();
    assert_eq!(*kept.closes.borrow(), 1);
    assert_eq!(*kept.why.borrow(), [CloseReason::Esc]);
    assert!(!t.screen().contains("PANEL"), "{}", t.screen());
}

/// A click outside it slides it away, and goes no further: the button
/// under it isn't pressed.
#[test]
fn a_click_outside_slides_it_away_and_reaches_nothing_under() {
    let kept = Kept::default();
    let root = demo(right(50, &kept));
    let mut t = app(root, 40, 6);
    t.frame();
    let Some(x) = column_of(&t, 0, "Under").or_else(|| column_of(&t, 1, "Under")) else {
        panic!("{}", t.screen())
    };
    let y = u16::from(column_of(&t, 0, "Under").is_none());
    t.click(x + 1, y);
    t.frame();
    assert_eq!(*kept.closes.borrow(), 1, "{}", t.screen());
    assert_eq!(*kept.why.borrow(), [CloseReason::Outside]);
    assert_eq!(*kept.pressed.borrow(), 0, "the click went under it");
    assert!(!t.screen().contains("PANEL"));
    // Closed, a click under reaches the button.
    t.click(x + 1, y);
    t.frame();
    assert_eq!(*kept.pressed.borrow(), 1);
}

#[test]
fn a_click_inside_keeps_it() {
    let kept = Kept::default();
    let root = demo(right(50, &kept));
    let mut t = app(root, 40, 6);
    t.frame();
    let Some(&row) = rows_with(&t, "PANEL").first() else {
        panic!("{}", t.screen())
    };
    let x = column_of(&t, row, "PANEL").unwrap_or(0);
    t.click(x, row);
    t.frame();
    assert_eq!(*kept.closes.borrow(), 0);
    assert!(t.screen().contains("PANEL"));
}

/// It takes the focus as it opens, and the focus leaving it (Tab to the
/// button under it) slides it away.
#[test]
fn the_focus_leaving_slides_it_away() {
    let kept = Kept::default();
    let root = demo(right(50, &kept));
    let mut t = app(root, 40, 6);
    t.frame();
    t.frame();
    assert_eq!(*kept.closes.borrow(), 0, "it closed as it took the focus");
    t.press(KeyCode::Tab);
    t.frame();
    t.frame();
    assert_eq!(*kept.closes.borrow(), 1, "{}", t.screen());
}

#[test]
fn opened_again_it_shows_again() {
    let kept = Kept::default();
    let root = demo(right(50, &kept));
    let mut t = app(root, 40, 6);
    t.frame();
    t.press(KeyCode::Esc);
    t.frame();
    assert!(!t.screen().contains("PANEL"));
    let Some(open) = *kept.open.borrow() else {
        panic!("rendered")
    };
    open.set(true);
    t.frame();
    t.frame();
    assert!(t.screen().contains("PANEL"), "{}", t.screen());
}

#[test]
fn its_close_is_an_event_too() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    let drawer = Drawer::new(Text::new("PANEL"))
        .over(Text::new("under"))
        .open(true)
        .id("details")
        .on_event(move |e: &ComponentEvent| log.borrow_mut().push((e.id.clone(), e.event)));
    let mut t = app(drawer, 40, 6);
    t.frame();
    t.frame();
    t.press(KeyCode::Esc);
    t.frame();
    assert_eq!(*heard.borrow(), vec![("details".to_owned(), "close")]);
}

/// Moving, it slides: part of the way in after a few frames, all the way
/// after the slide's time, and straight there when motion is reduced.
#[test]
fn it_slides_in_unless_motion_is_reduced() {
    for still in [false, true] {
        let root = component(
            |cx: &mut Cx, (): &()| {
                let open = cx.use_state(|| false);
                let drawer = Drawer::new(Text::new("PANEL"))
                    .over(Text::new("under"))
                    .share(100)
                    .open(open.get());
                let toggle = Button::new("open").on_press(move || open.set(true));
                Stack::new().child(drawer).child(toggle).into()
            },
            (),
        );
        let root: Element = Provider::new(Theme::default())
            .child(
                Provider::new(Look {
                    plain: false,
                    still,
                })
                .child(root),
            )
            .into();
        let mut t = TestApp::new(root).size(40, 4);
        t.frame();
        let Some(x) = column_of(&t, 0, "open") else {
            panic!("{}", t.screen())
        };
        t.click(x, 0);
        t.frame();
        let width_now = |t: &TestApp| {
            let buf = t.buffer();
            // The panel's fill: what's under it has none.
            let filled = (0..buf.area.width)
                .filter(|&x| buf[(x, 2)].bg != ratatui_core::style::Color::Reset)
                .count();
            u16::try_from(filled).unwrap_or(u16::MAX)
        };
        let first = width_now(&t);
        t.advance(Duration::from_millis(50));
        t.frame();
        let partway = width_now(&t);
        t.advance(Duration::from_millis(200));
        t.frame();
        let done = width_now(&t);
        if still {
            assert_eq!((first, partway, done), (40, 40, 40), "reduced motion");
        } else {
            assert!(
                first < 40 && partway > first && partway < 40,
                "{first} {partway}"
            );
            assert_eq!(done, 40, "after the slide");
        }
    }
}

/// Pushing, the content is squeezed into what the panel leaves: its
/// button, at its top left, moves to the right of a panel on the left,
/// where sliding over leaves it under the panel.
#[test]
fn pushing_squeezes_the_content_beside_it() {
    let at = |push: bool| {
        let pressed = Rc::new(RefCell::new(0));
        let drawer = Drawer::new(Text::new("PANEL"))
            .over(under(&pressed))
            .edge(Edge::Left)
            .share(50)
            .push(push)
            .open(true);
        let mut t = app(drawer, 40, 6);
        t.frame();
        let screen = t.screen();
        let row = rows_with(&t, "Under").first().copied();
        (row.and_then(|y| column_of(&t, y, "Under")), screen)
    };
    let (pushed, screen) = at(true);
    assert!(
        pushed.is_some_and(|x| x >= 20),
        "beside the panel at {pushed:?}:\n{screen}"
    );
    let (over, screen) = at(false);
    assert!(
        over.is_none_or(|x| x < 20),
        "under the panel at {over:?}:\n{screen}"
    );
}

/// Given cells, it covers that many, whatever its share; never more
/// than its area.
#[test]
fn given_cells_it_covers_that_many() {
    let at = |cells: u16| {
        let drawer = Drawer::new(Text::new("PANEL"))
            .over(Text::new("under"))
            .cells(cells)
            .bare(true)
            .open(true);
        let mut t = app(drawer, 40, 3);
        t.frame();
        column_of(&t, 0, "PANEL")
    };
    assert_eq!(at(10), Some(30));
    assert_eq!(at(25), Some(15));
    assert_eq!(at(99), Some(0), "held to its area");
}

/// Bare, it draws no frame nor title: what's in it starts at its edge.
#[test]
fn bare_it_draws_no_frame() {
    let framed = Drawer::new(Text::new("PANEL")).share(50).open(true);
    let mut t = app(framed, 40, 4);
    t.frame();
    // A line under the outline's top, and a blank one clear of it.
    assert_eq!(rows_with(&t, "PANEL"), [2], "framed: {}", t.screen());
    let bare = Drawer::new(Text::new("PANEL"))
        .title("Title")
        .share(50)
        .bare(true)
        .open(true);
    let mut t = app(bare, 40, 4);
    t.frame();
    assert_eq!(column_of(&t, 1, "PANEL"), Some(20), "{}", t.screen());
    assert!(!t.screen().contains('│'), "{}", t.screen());
}

/// Passive, it leaves the focus and the clicks where they are: a click
/// on the content reaches it, and the drawer stays.
#[test]
fn passive_it_leaves_the_clicks_and_the_focus_where_they_are() {
    let pressed = Rc::new(RefCell::new(0));
    let closes = Rc::new(RefCell::new(0));
    let count = Rc::clone(&closes);
    let drawer = Drawer::new(Text::new("PANEL"))
        .over(under(&pressed))
        .share(50)
        .passive(true)
        .open(true)
        .on_close(move |_| *count.borrow_mut() += 1);
    let mut t = app(drawer, 40, 6);
    t.frame();
    let Some(x) = column_of(&t, 0, "Under") else {
        panic!("{}", t.screen())
    };
    t.click(x + 1, 0);
    t.frame();
    assert_eq!(*pressed.borrow(), 1, "the click reached the content");
    assert_eq!(*closes.borrow(), 0, "and it stayed");
    assert!(t.screen().contains("PANEL"));
}

/// A field in it gets the focus once it has slid in, so what's typed goes
/// there at once; a drawer with no field takes the focus itself, for its
/// Esc. While it slides its fields have no room, so asking then would
/// pass them by.
#[test]
fn opening_it_focuses_its_first_field_or_else_itself() {
    use i3tui_components::{Form, Input, UseForm};

    thread_local! {
        static OPEN: std::cell::Cell<Option<i3tui_kernel::State<bool>>> =
            const { std::cell::Cell::new(None) };
    }
    let form = |cx: &mut Cx, (): &()| -> Element {
        let form = cx.use_form((String::new(), String::new()));
        Form::new(&form)
            .field(
                "Name",
                Input::bind(form.field(|v: &mut (String, String)| &mut v.0)),
            )
            .field(
                "Title",
                Input::bind(form.field(|v: &mut (String, String)| &mut v.1)),
            )
            .submit("Save")
            .cancel("Cancel")
            .autofocus(true)
            .into()
    };
    let page = move |cx: &mut Cx, field: &bool| -> Element {
        let open = cx.use_state(|| false);
        OPEN.with(|o| o.set(Some(open)));
        let body: Element = if *field {
            component(form, ())
        } else {
            Text::new("PANEL").into()
        };
        Drawer::new(body)
            .over(Text::new("list"))
            .open(open.get())
            .on_close(move |_| open.set(false))
            .into()
    };
    let open = || {
        let Some(open) = OPEN.with(std::cell::Cell::get) else {
            panic!("not rendered")
        };
        open
    };
    let app = |field: bool, still: bool| {
        let root: Element = Provider::new(Theme::default())
            .child(
                Provider::new(Look {
                    plain: false,
                    still,
                })
                .child(component(page, field)),
            )
            .into();
        let mut t = TestApp::new(root).size(80, 14);
        t.frame();
        open().set(true);
        // A frame each 16 ms, as a terminal draws it sliding.
        for _ in 0..20 {
            t.advance(Duration::from_millis(16));
            t.frame();
        }
        t
    };

    for still in [false, true] {
        let mut t = app(true, still);
        t.press(KeyCode::Char('x'));
        t.frame();
        assert!(t.screen().contains("x▏"), "still {still}: {}", t.screen());

        let mut t = app(false, still);
        assert!(
            t.focused().is_some_and(|f| f.contains("Panel")),
            "still {still}: {:?}",
            t.focused()
        );
        t.press(KeyCode::Esc);
        t.frame();
        assert!(!open().get(), "Esc closed it");
    }
}

/// Closed, it gives the focus back to what's under it, so the keys go
/// there, even when what had the focus in it went with the close; opened
/// again, it stays open, not taking the focus it gave up for the focus
/// leaving it. With motion, so it slides away first.
#[test]
fn closed_it_gives_the_focus_back_and_opens_again() {
    use i3tui_components::Input;

    thread_local! {
        static OPEN: std::cell::Cell<Option<i3tui_kernel::State<bool>>> =
            const { std::cell::Cell::new(None) };
        static WHY: std::cell::RefCell<Vec<CloseReason>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let page = |cx: &mut Cx, (): &()| -> Element {
        let open = cx.use_state(|| true);
        OPEN.with(|o| o.set(Some(open)));
        // What it shows goes with the close, as a page's record does.
        let body: Element = if open.get() {
            Input::new("").autofocus(true).into()
        } else {
            Text::new("").into()
        };
        Drawer::new(body)
            .over(Button::new("Under"))
            .open(open.get())
            .on_close(move |why| {
                WHY.with(|w| w.borrow_mut().push(why));
                open.set(false);
            })
            .into()
    };
    let root: Element = Provider::new(Theme::default())
        .child(
            Provider::new(Look {
                plain: false,
                still: false,
            })
            .child(component(page, ())),
        )
        .into();
    let mut t = TestApp::new(root).size(40, 6);
    let frames = |t: &mut TestApp| {
        for _ in 0..30 {
            t.advance(Duration::from_millis(16));
            t.frame();
        }
    };
    frames(&mut t);
    assert!(
        t.focused().is_some_and(|f| f.contains("Input")),
        "{:?}",
        t.focused()
    );
    t.press(KeyCode::Esc);
    frames(&mut t);
    assert!(
        t.focused().is_some_and(|f| f.contains("Button")),
        "the content's button: {:?}",
        t.focused()
    );
    let Some(open) = OPEN.with(std::cell::Cell::get) else {
        panic!("not rendered")
    };
    open.set(true);
    frames(&mut t);
    assert!(open.get(), "still open");
    WHY.with(|w| assert_eq!(*w.borrow(), [CloseReason::Esc]));
    assert!(
        t.focused().is_some_and(|f| f.contains("Input")),
        "{:?}",
        t.focused()
    );
}

/// Without its outline, what's in it starts at the panel's side, a line
/// down, and no edge is drawn.
#[test]
fn without_its_outline_its_body_fills_it() {
    let drawer = Drawer::new(Text::new("body"))
        .over(Text::new("under"))
        .edge(Edge::Right)
        .share(50)
        .outline(false)
        .open(true);
    let mut t = app(drawer, 40, 6);
    t.advance(Duration::from_millis(400));
    t.frame();
    let screen = t.screen();
    let first = screen.lines().nth(1).unwrap_or_default();
    assert!(first.contains("body"), "{screen}");
    assert_eq!(first.find("body"), Some(20), "{screen}");
    assert!(!screen.contains(['▔', '▁', '▏', '▕']), "{screen}");
}

#[test]
fn a_seam_draws_a_line_where_it_meets_the_content() {
    let drawer = Drawer::new(Text::new("body"))
        .over(Text::new("under"))
        .edge(Edge::Right)
        .share(50)
        .outline(false)
        .seam(true)
        .open(true);
    let mut t = app(drawer, 40, 6);
    t.advance(Duration::from_millis(400));
    t.frame();
    let screen = t.screen();
    for line in screen.lines().take(6) {
        assert_eq!(line.chars().nth(20), Some('▏'), "{screen}");
    }
    let first = screen.lines().nth(1).unwrap_or_default();
    assert_eq!(first.chars().position(|c| c == 'b'), Some(21), "{screen}");
    assert!(!screen.contains(['▔', '▁', '▕']), "{screen}");
}

/// Cut corners: the top and bottom of its inner side, each a thin
/// diagonal in the edge's colour, from the right and from the left.
#[test]
fn cut_corners_trim_the_inner_side_on_a_diagonal() {
    for (edge, top, bottom) in [(Edge::Right, "╱", "╲"), (Edge::Left, "╲", "╱")] {
        let drawer = Drawer::new(Text::new("panel"))
            .over(Text::new("content"))
            .edge(edge)
            .share(50)
            .cut_corners(true)
            .open(true);
        let mut t = app(drawer, 40, 10);
        t.advance(Duration::from_secs(1));
        t.frame();
        let buf = t.buffer();
        let x = (0..40u16)
            .find(|&x| buf[(x, 0)].symbol() == top)
            .unwrap_or_else(|| panic!("no cut on row 0:\n{}", t.screen()));
        assert_eq!(buf[(x, 9)].symbol(), bottom, "{}", t.screen());
        assert_ne!(buf[(x, 0)].fg, buf[(x, 0)].bg, "{}", t.screen());
    }
}

/// A notice: one line at its foot, in a thin box.
#[test]
fn a_notice_is_one_line_at_the_foot_in_a_thin_box() {
    let drawer = Drawer::new(Text::new("panel"))
        .over(Text::new("content"))
        .share(50)
        .notice("saved", i3tui_theme::Variant::Success)
        .open(true);
    let mut t = app(drawer, 40, 10);
    t.advance(Duration::from_secs(1));
    t.frame();
    let screen = t.screen();
    let rows: Vec<&str> = screen.lines().collect();
    // Inside its outline: the box's last line is the row over the
    // outline's foot.
    assert!(rows[7].contains("saved"), "{screen}");
    assert!(rows[6].contains("┌─") && rows[8].contains("└─"), "{screen}");
    assert!(rows[2].contains("panel"), "{screen}");
    // Empty, there's none.
    let drawer = Drawer::new(Text::new("panel"))
        .share(50)
        .notice(" ", i3tui_theme::Variant::Success)
        .open(true);
    let mut t = app(drawer, 40, 10);
    t.advance(Duration::from_secs(1));
    t.frame();
    assert!(!t.screen().contains('─'), "{}", t.screen());
}

/// On a side its content starts a line down, clear of the top; on the
/// top or bottom edge it doesn't.
#[test]
fn on_a_side_its_content_starts_a_line_down() {
    let row_of = |edge: Edge| {
        let drawer = Drawer::new(Text::new("body"))
            .over(Text::new("under"))
            .edge(edge)
            .cells(4)
            .outline(false)
            .open(true);
        let mut t = app(drawer, 40, 8);
        t.advance(Duration::from_secs(1));
        t.frame();
        rows_with(&t, "body")
    };
    assert_eq!(row_of(Edge::Right), [1]);
    assert_eq!(row_of(Edge::Left), [1]);
    assert_eq!(row_of(Edge::Bottom), [4]);
}

/// Its cut corners and top line are drawn over its edge and take no
/// clicks: a button in it is still pressed.
#[test]
fn cut_corners_leave_the_clicks_to_what_is_in_it() {
    let pressed = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = std::rc::Rc::clone(&pressed);
    let drawer =
        Drawer::new(i3tui_components::Button::new("Go").on_press(move || seen.set(seen.get() + 1)))
            .over(Text::new("content"))
            .outline(false)
            .seam(true)
            .share(50)
            .cut_corners(true)
            .top_line(true)
            .open(true);
    let mut t = app(drawer, 40, 10);
    t.advance(Duration::from_secs(1));
    t.frame();
    let (x, y) = (0..10u16)
        .flat_map(|y| (0..40u16).map(move |x| (x, y)))
        .find(|&at| t.buffer()[at].symbol() == "G")
        .unwrap_or_else(|| panic!("no button:\n{}", t.screen()));
    t.click(x, y);
    t.frame();
    assert_eq!(pressed.get(), 1, "{}", t.screen());
}

/// A line along its top, in the edge's colour, from the cut corner to
/// the far side; none unless asked.
#[test]
fn a_top_line_runs_from_the_corner_in_the_edge_s_colour() {
    for on in [true, false] {
        let drawer = Drawer::new(Text::new("panel"))
            .over(Text::new("content"))
            .outline(false)
            .seam(true)
            .share(50)
            .cut_corners(true)
            .top_line(on)
            .open(true);
        let mut t = app(drawer, 40, 10);
        t.advance(Duration::from_secs(1));
        t.frame();
        let buf = t.buffer();
        let from = (0..40u16)
            .find(|&x| buf[(x, 0)].symbol() == "╱")
            .unwrap_or_else(|| panic!("no corner:\n{}", t.screen()));
        let line = (from + 1..40).all(|x| {
            let cell = &buf[(x, 0)];
            cell.symbol() == "▔" && cell.fg == buf[(from, 4)].fg
        });
        assert_eq!(line, on, "{}", t.screen());
        assert!(t.screen().contains("panel"), "{}", t.screen());
    }
}

/// A line along its top, where a drawer from the top meets a navbar:
/// its first row, the body under it, and the seam's at its foot only
/// when that's asked for too.
#[test]
fn a_top_line_runs_along_a_drawer_from_any_edge() {
    let rows = |edge: Edge, top: bool, seam: bool| -> Vec<String> {
        let drawer = Drawer::new(Text::new("body"))
            .over(Text::new("under"))
            .edge(edge)
            .cells(4)
            .outline(false)
            .top_line(top)
            .seam(seam)
            .open(true);
        let mut t = app(drawer, 12, 8);
        t.frame();
        t.screen().lines().map(str::to_owned).collect()
    };
    let (over, under) = ("▔".repeat(12), "▁".repeat(12));

    let top = rows(Edge::Top, true, false);
    assert_eq!(top[0], over, "{top:?}");
    assert!(top[1].starts_with("body"), "{top:?}");
    assert!(!top.concat().contains('▁'), "{top:?}");

    let both = rows(Edge::Top, true, true);
    assert_eq!((&both[0], &both[3]), (&over, &under), "{both:?}");
    assert!(both[1].starts_with("body"), "{both:?}");

    // The seam alone stays at its foot, and neither draws neither.
    let seam = rows(Edge::Top, false, true);
    assert!(seam[0].starts_with("body"), "{seam:?}");
    assert_eq!(seam[3], under, "{seam:?}");
    let flat = rows(Edge::Top, false, false).concat();
    assert!(!flat.contains(['▔', '▁']), "{flat}");

    // At the bottom the seam is that line: one, not two.
    let bottom = rows(Edge::Bottom, true, true);
    assert_eq!(bottom[4], over, "{bottom:?}");
    assert!(bottom[5].starts_with("body"), "{bottom:?}");

    // On a side, both, the top's having the corner.
    let side = rows(Edge::Right, true, true);
    assert!(side[0].ends_with("▔▔▔▔"), "{side:?}");
    assert_eq!(side[1].chars().nth(8), Some('▏'), "{side:?}");
}

/// Outlined, its top is drawn already: the line changes nothing.
#[test]
fn a_top_line_leaves_an_outlined_drawer_as_it_is() {
    let screen = |top: bool| {
        let drawer = Drawer::new(Text::new("body"))
            .edge(Edge::Top)
            .cells(4)
            .top_line(top)
            .open(true);
        let mut t = app(drawer, 12, 8);
        t.frame();
        t.screen()
    };
    assert_eq!(screen(true), screen(false));
}
