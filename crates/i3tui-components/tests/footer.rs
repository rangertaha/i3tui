//! The footer: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=footer` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!(
    "footer",
    Footer::new()
        .left(Text::new("sysmon"))
        .right(Link::new("Help").on_press(|| {}))
);

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Footer, Link};
use i3tui_kernel::{Element, KeyCode, KeyMode, Mods, Text};
use i3tui_theme::{Role, Theme, Variant};
use ratatui_core::style::Modifier;

/// The row `y` of the screen as drawn, trailing spaces kept.
fn row(t: &i3tui_kernel::testing::TestApp, y: u16) -> String {
    let buf = t.buffer();
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

/// The column `text` starts at on row `y`.
fn column(t: &i3tui_kernel::testing::TestApp, y: u16, text: &str) -> Option<usize> {
    let line = row(t, y);
    // A byte offset into the row, turned to a column by its chars.
    #[allow(clippy::disallowed_methods)]
    let at = line.find(text)?;
    Some(line[..at].chars().count())
}

fn bar() -> Footer {
    Footer::new()
        .left(Text::new("LEFT"))
        .center(Text::new("MIDDLE"))
        .right(Text::new("RIGHT"))
}

/// The left from the left edge, the centre in the middle, the right up
/// to the right edge, a cell clear at each end, on the bar's ground.
#[test]
fn the_sides_sit_left_centre_and_right_on_the_bar() {
    let t = app(bar(), 42, 1);
    assert_eq!(column(&t, 0, "LEFT"), Some(1));
    assert_eq!(column(&t, 0, "MIDDLE"), Some(18));
    assert_eq!(column(&t, 0, "RIGHT"), Some(36));
    let ground = Theme::default().colour(Role::Bar);
    assert!((0..40).all(|x| t.buffer()[(x, 0)].bg == ground));
}

/// Too narrow for all, the right gives way first, then the centre; the
/// left stays.
#[test]
fn the_right_gives_way_first_then_the_centre() {
    // LEFT, MIDDLE and RIGHT with two gaps take 19 cells, and a cell
    // clear at each end.
    let t = app(bar(), 21, 1);
    assert!(row(&t, 0).contains("RIGHT"), "{}", row(&t, 0));
    let t = app(bar(), 20, 1);
    let shown = row(&t, 0);
    assert!(
        shown.contains("MIDDLE") && !shown.contains("RIGHT"),
        "{shown}"
    );
    let t = app(bar(), 13, 1);
    let shown = row(&t, 0);
    assert!(
        shown.starts_with(" LEFT") && !shown.contains("MID"),
        "{shown}"
    );
}

/// Key hints follow the left's content: the key bold in the accent, what
/// it does muted. One that doesn't fit whole is left off.
#[test]
fn key_hints_follow_the_left_and_drop_whole() {
    let footer = Footer::new()
        .left(Text::new("app"))
        .hint("q", "quit")
        .hint("?", "help");
    let t = app(footer.clone(), 30, 1);
    assert!(
        row(&t, 0).starts_with(" app  q quit  ? help"),
        "{}",
        row(&t, 0)
    );
    let theme = Theme::default();
    let q = &t.buffer()[(6, 0)];
    assert_eq!(q.fg, theme.colour(Role::Focused));
    assert!(q.modifier.contains(Modifier::BOLD));
    assert_eq!(t.buffer()[(8, 0)].fg, theme.colour(Role::Muted));
    let t = app(footer, 18, 1);
    let shown = row(&t, 0);
    assert!(shown.contains("q quit") && !shown.contains('?'), "{shown}");
}

/// A small line sits under the bar, centred and muted.
#[test]
fn a_small_line_sits_under_it_centred() {
    let footer = Footer::new()
        .left(Text::new("app"))
        .small("(C) 2026 Someone");
    let t = app(footer, 30, 3);
    assert_eq!(column(&t, 1, "(C) 2026"), Some(7));
    assert_eq!(t.buffer()[(7, 1)].fg, Theme::default().colour(Role::Muted));
    assert_eq!(row(&t, 2).trim(), "");
}

/// Its links take the focus with Tab and follow with Enter; one on a
/// side given way gets no room, so Tab passes it.
#[test]
fn its_links_take_the_focus_and_follow() {
    let pressed = Rc::new(RefCell::new(Vec::new()));
    let link = |label: &'static str| {
        let log = Rc::clone(&pressed);
        Link::new(label).on_press(move || log.borrow_mut().push(label))
    };
    let footer = Footer::new()
        .left(link("Home"))
        .center(link("Docs"))
        .right(link("Wide right link"));
    let mut t = app(footer.clone(), 60, 1);
    for _ in 0..3 {
        t.press(KeyCode::Tab);
        t.press(KeyCode::Enter);
    }
    t.frame();
    assert_eq!(*pressed.borrow(), ["Home", "Docs", "Wide right link"]);
    pressed.borrow_mut().clear();
    // At 22 cells the right gives way.
    let mut t = app(footer, 22, 1);
    for _ in 0..3 {
        t.press(KeyCode::Tab);
        t.press(KeyCode::Enter);
    }
    t.frame();
    assert_eq!(*pressed.borrow(), ["Home", "Docs", "Home"]);
}

/// A page over a footer, one row each, the rest of the screen the page's.
struct PageOverFooter;

impl i3tui_kernel::Layout for PageOverFooter {
    fn measure(
        &self,
        limits: i3tui_kernel::Limits,
        _: &mut i3tui_kernel::Children<'_>,
    ) -> i3tui_kernel::Size {
        limits.max
    }

    fn arrange(
        &self,
        area: ratatui_core::layout::Rect,
        _: &mut i3tui_kernel::Children<'_>,
        out: &mut Vec<ratatui_core::layout::Rect>,
    ) {
        let page = area.height.saturating_sub(1);
        out.push(ratatui_core::layout::Rect {
            height: page,
            ..area
        });
        out.push(ratatui_core::layout::Rect {
            y: area.y + page,
            height: area.height.min(1),
            ..area
        });
    }
}

/// What the line said, in order: `change:…`, `submit:…`, `cancel`.
type Heard = Rc<RefCell<Vec<String>>>;

/// A footer with a line that logs what it says to `heard`.
fn with_line(heard: &Heard) -> Footer {
    let (change, submit, cancel) = (Rc::clone(heard), Rc::clone(heard), Rc::clone(heard));
    Footer::new()
        .left(Text::new("app"))
        .placeholder("search, or : for a command")
        .on_change(move |s| change.borrow_mut().push(format!("change:{s}")))
        .on_submit(move |s| submit.borrow_mut().push(format!("submit:{s}")))
        .on_cancel(move || cancel.borrow_mut().push("cancel".to_owned()))
}

/// `page`, focused by the first Tab, over `footer`.
fn over(page: impl Into<i3tui_kernel::Element>, footer: Footer, width: u16) -> TestApp {
    let root =
        i3tui_kernel::Element::from(i3tui_kernel::Stack::new().child(page.into()).child(footer))
            .layout(PageOverFooter);
    let mut t = app(root, width, 3);
    t.press(KeyCode::Tab);
    t
}

/// A focusable line of text, which takes no keys.
fn page() -> i3tui_kernel::Element {
    i3tui_kernel::Element::from(Text::new("page"))
        .key("page")
        .focusable(true)
}

use i3tui_kernel::testing::TestApp;

/// `:` opens the line from the page beside it, typed in as its first
/// character; what's typed after goes there too, Enter sends it, and
/// focus goes back to the page.
#[test]
fn a_colon_opens_the_line_from_anywhere_and_enter_sends_it() {
    let heard = Heard::default();
    let mut t = over(page(), with_line(&heard), 40);
    let on_page = t.focused();
    assert!(
        row(&t, 2).contains("search, or : for a command"),
        "{}",
        row(&t, 2)
    );
    t.press(KeyCode::Char(':'));
    t.type_text("feed x");
    t.frame();
    assert!(row(&t, 2).contains(":feed x"), "{}", row(&t, 2));
    assert_ne!(t.focused(), on_page, "the line has focus");
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.borrow().first().map(String::as_str), Some("change::"));
    assert_eq!(
        heard.borrow().last().map(String::as_str),
        Some("submit::feed x")
    );
    assert_eq!(t.focused(), on_page, "focus went back");
    // Closed, keys go to the page again, and `:` opens it again.
    heard.borrow_mut().clear();
    t.press(KeyCode::Char('x'));
    assert_eq!(*heard.borrow(), Vec::<String>::new());
    t.press(KeyCode::Char(':'));
    assert_eq!(*heard.borrow(), ["change::"]);
}

/// Esc clears the line and closes it unsent; so does rubbing out its
/// last character.
#[test]
fn esc_or_rubbing_it_all_out_closes_it_unsent() {
    let heard = Heard::default();
    let mut t = over(page(), with_line(&heard), 40);
    let on_page = t.focused();
    t.press(KeyCode::Char(':'));
    t.type_text("q");
    t.press(KeyCode::Esc);
    t.frame();
    assert_eq!(
        *heard.borrow(),
        ["change::", "change::q", "change:", "cancel"]
    );
    assert_eq!(t.focused(), on_page);
    assert!(row(&t, 2).contains("search, or :"), "{}", row(&t, 2));

    heard.borrow_mut().clear();
    t.press(KeyCode::Char(':'));
    t.press(KeyCode::Backspace);
    t.frame();
    assert_eq!(*heard.borrow(), ["change::", "change:", "cancel"]);
    assert_eq!(t.focused(), on_page);
}

/// A focused input takes `:` as typing: the line never hears it.
#[test]
fn a_focused_input_keeps_its_colon() {
    let heard = Heard::default();
    let typed = Rc::new(RefCell::new(String::new()));
    let into = Rc::clone(&typed);
    let input = i3tui_components::Input::new("").on_change(move |s| *into.borrow_mut() = s);
    let mut t = over(input, with_line(&heard), 40);
    t.press(KeyCode::Char(':'));
    t.frame();
    assert_eq!(*typed.borrow(), ":");
    assert_eq!(*heard.borrow(), Vec::<String>::new());
}

/// Keys given to `open_on` open it instead of `:`.
#[test]
fn open_on_picks_the_keys_that_open_it() {
    let heard = Heard::default();
    let mut t = over(page(), with_line(&heard).open_on('/'), 40);
    t.press(KeyCode::Char(':'));
    assert_eq!(*heard.borrow(), Vec::<String>::new());
    t.press(KeyCode::Char('/'));
    t.type_text("port");
    t.press(KeyCode::Enter);
    assert_eq!(
        heard.borrow().last().map(String::as_str),
        Some("submit:/port")
    );
}

/// The line takes the row up to the right's content, and a value set
/// from outside shows in it.
#[test]
fn the_line_takes_the_free_row_and_shows_a_value_set_from_outside() {
    let footer = Footer::new()
        .left(Text::new("app"))
        .value("/deploy")
        .right(Text::new("v1"));
    let mut t = app(footer, 40, 1);
    assert!(row(&t, 0).starts_with(" app  /deploy"), "{}", row(&t, 0));
    assert_eq!(column(&t, 0, "v1"), Some(37));
    // Far past its text, two cells short of `v1`, is still the line: a
    // click there opens it.
    assert_eq!(t.focused(), None);
    t.click(34, 0);
    t.frame();
    assert!(t.focused().is_some(), "the line took the click");
}

/// Without a line, `:` is no key of the footer's.
#[test]
fn without_a_line_a_colon_does_nothing() {
    let footer = Footer::new().left(Text::new("app"));
    let mut t = over(page(), footer, 40);
    let on_page = t.focused();
    t.press(KeyCode::Char(':'));
    t.frame();
    assert_eq!(t.focused(), on_page);
    assert!(!row(&t, 2).contains(':'), "{}", row(&t, 2));
}

/// The open line puts the terminal's cursor where the next letter goes,
/// on the bar drawn there.
#[test]
fn the_open_line_holds_the_terminals_cursor() {
    let heard = Heard::default();
    let mut t = over(page(), with_line(&heard), 40);
    t.press(KeyCode::Char(':'));
    t.type_text("ab");
    t.frame();
    let line = row(&t, 2);
    let bar = line.chars().position(|c| c == '▏');
    let cursor = t.kernel().cursor(t.view()).map(|c| (usize::from(c.x), c.y));
    assert_eq!(cursor, bar.map(|x| (x, 2)), "{line}");
}

/// The box over the line is as wide as its rows, and a command given
/// with keys shows them at the right of its row.
#[test]
fn the_commands_offered_show_their_keys_in_a_box_their_width() {
    let heard = Heard::default();
    let footer = with_line(&heard)
        .command_keys("feeds", "go to FEEDS", "Alt-4")
        .command("find", "search for words");
    let root = i3tui_kernel::Element::from(i3tui_kernel::Stack::new().child(page()).child(footer))
        .layout(PageOverFooter);
    let mut t = app(root, 60, 8);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char(':'));
    t.type_text("f");
    t.frame();
    let rows: Vec<String> = (0..8).map(|y| row(&t, y)).collect();
    let feeds = rows
        .iter()
        .find(|r| r.contains("feeds"))
        .map_or("", String::as_str);
    assert!(
        feeds.contains("go to FEEDS") && feeds.trim_end().contains("Alt-4"),
        "{rows:#?}"
    );
    let find = rows
        .iter()
        .find(|r| r.contains("find"))
        .map_or("", String::as_str);
    // The box ends a little past its widest row, not at the edge.
    let edge = feeds.trim_end().chars().count();
    assert!(edge < 45, "{rows:#?}");
    assert!(find.trim_end().chars().count() <= edge, "{rows:#?}");
}

/// With commands to offer, a line with a word after the command still
/// goes out on Enter.
#[test]
fn a_command_with_words_after_it_is_sent_on_enter() {
    let heard = Heard::default();
    let footer = with_line(&heard)
        .command_keys("fold", "fold articles", "Space z")
        .command("find", "search for words");
    let root = i3tui_kernel::Element::from(i3tui_kernel::Stack::new().child(page()).child(footer))
        .layout(PageOverFooter);
    let mut t = app(root, 60, 8);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char(':'));
    t.type_text("fold day");
    t.frame();
    t.press(KeyCode::Enter);
    t.frame();
    assert!(
        heard.borrow().iter().any(|h| h == "submit::fold day"),
        "{:?}",
        heard.borrow()
    );
}

/// Cut corners: the top right cell is half a cell of
/// the ground, on a diagonal.
#[test]
fn cut_corners_draw_a_diagonal_at_the_top_right() {
    let footer = i3tui_components::Footer::new()
        .hint("q", "quit")
        .small("v1")
        .cut_corners(true);
    let mut t = i3tui_kernel::testing::TestApp::new(footer.into()).size(20, 2);
    t.frame();
    let rows: Vec<String> = t.screen().lines().map(str::to_owned).collect();
    assert!(rows[0].ends_with('◣'), "{rows:?}");
    assert!(!rows[1].starts_with('◥'), "{rows:?}");
}

#[test]
fn border_top_underlines_the_row_above_the_bar() {
    use ratatui_core::style::Modifier;
    let footer = i3tui_components::Footer::new()
        .hint("q", "quit")
        .border_top(true);
    let mut t = i3tui_kernel::testing::TestApp::new(footer.into()).size(20, 2);
    t.frame();
    let rows: Vec<String> = t.screen().lines().map(str::to_owned).collect();
    assert!(
        rows[0].trim().is_empty() && rows[1].contains("q quit"),
        "{rows:?}"
    );
    let buf = t.buffer();
    for x in 0..20 {
        let (line, bar) = (&buf[(x, 0)], &buf[(x, 1)]);
        assert!(line.modifier.contains(Modifier::UNDERLINED), "{x}");
        assert_ne!(
            line.underline_color,
            ratatui_core::style::Color::Reset,
            "{x}"
        );
        assert!(!bar.modifier.contains(Modifier::UNDERLINED), "{x}");
    }
}

/// The badge's cell with its letter, and the colour it's on.
fn badge(t: &TestApp) -> (String, ratatui_core::style::Color) {
    let cell = &t.buffer()[(2, 2)];
    (cell.symbol().to_owned(), cell.bg)
}

/// The badge follows the key mode by itself, a colour for each.
#[test]
fn the_mode_badge_follows_the_key_mode() {
    let theme = Theme::default();
    let mut seen = Vec::new();
    for (mode, letter, variant) in [
        (KeyMode::Normal, "N", Variant::Primary),
        (KeyMode::Visual, "V", Variant::Warning),
        (KeyMode::Input, "I", Variant::Success),
        (KeyMode::Command, "C", Variant::Info),
        (KeyMode::Resize, "R", Variant::Danger),
    ] {
        let page = page().key_mode(mode);
        let mut t = over(page, Footer::new().mode_badge(true), 40);
        t.frame();
        let shown = badge(&t);
        assert_eq!(shown, (letter.to_owned(), theme.variant(variant)));
        assert!(!seen.contains(&shown.1), "{letter} has another's colour");
        seen.push(shown.1);
    }
    // The same footer, as resize mode comes and goes.
    let mut t = over(page(), Footer::new().mode_badge(true), 40);
    t.press_with(KeyCode::Char('r'), Mods::ALT);
    t.frame();
    assert_eq!(badge(&t).0, "R");
    t.press(KeyCode::Esc);
    t.frame();
    assert_eq!(badge(&t).0, "N");
}

/// While its own line is open the mode is Command, not Input, and goes
/// back as it closes.
#[test]
fn the_open_line_reads_as_command() {
    let heard = Heard::default();
    let mut t = over(page(), with_line(&heard).mode_badge(true), 40);
    t.frame();
    assert_eq!(badge(&t).0, "N");
    t.press(KeyCode::Char(':'));
    t.type_text("q");
    t.frame();
    assert_eq!(badge(&t).0, "C", "{}", row(&t, 2));
    t.press(KeyCode::Esc);
    t.frame();
    assert_eq!(badge(&t).0, "N");
}

/// Off unless asked for, and a mode given wins over it.
#[test]
fn a_mode_given_wins_over_the_badge() {
    let mut t = over(page(), Footer::new().left(Text::new("app")), 40);
    t.frame();
    assert!(row(&t, 2).starts_with(" app"), "{}", row(&t, 2));
    let given = Footer::new().mode("REC", Variant::Danger).mode_badge(true);
    let mut t = over(page(), given, 40);
    t.frame();
    assert_eq!(row(&t, 2).trim(), "REC");
    // An empty one is none given.
    let empty = Footer::new().mode("", Variant::Danger).mode_badge(true);
    let mut t = over(page(), empty, 40);
    t.frame();
    assert_eq!(row(&t, 2).trim(), "N");
}

/// With no colour the badge is its letter, bold.
#[test]
fn without_colour_the_badge_is_bold() {
    let look = i3tui_components::Look {
        plain: true,
        still: true,
    };
    let root: Element = i3tui_kernel::Provider::new(look)
        .child(Footer::new().mode_badge(true))
        .into();
    let mut t = TestApp::new(root).size(20, 1);
    t.frame();
    let cell = &t.buffer()[(2, 0)];
    assert_eq!(cell.symbol(), "N");
    assert_eq!(cell.bg, ratatui_core::style::Color::Reset);
    assert!(cell.modifier.contains(Modifier::BOLD));
}
