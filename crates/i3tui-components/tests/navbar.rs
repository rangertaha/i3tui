//! The navbar: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=navbar` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!(
    "navbar",
    Navbar::new().brand("sysmon").link("Overview", true, || {})
);

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{NavLink, Navbar};
use i3tui_layout::Breakpoint;
use i3tui_theme::{Theme, Variant};

/// The column `text` starts at on the row that holds it.
fn find_on_screen(t: &i3tui_kernel::testing::TestApp, text: &str) -> Option<(u16, u16)> {
    let buf = t.buffer();
    (0..buf.area.height).find_map(|y| {
        let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
        let at = line.find(text)?;
        Some((u16::try_from(line[..at].chars().count()).ok()?, y))
    })
}

/// What was clicked, in order.
#[derive(Clone, Default)]
struct Heard(Rc<RefCell<Vec<String>>>);

impl Heard {
    fn note(&self, what: &str) -> impl Fn() + 'static {
        let (heard, what) = (self.clone(), what.to_owned());
        move || heard.0.borrow_mut().push(what.clone())
    }

    fn said(&self) -> Vec<String> {
        self.0.borrow().clone()
    }
}

/// A link in a colour of its own has its text in it, and in a block of
/// it while active: a workspace with errors, in the danger colour.
#[test]
fn a_link_s_variant_colours_its_text_and_its_block() {
    let bar = Navbar::new()
        .collapse_below(Breakpoint::Xs)
        .item(NavLink::new("errs").variant(Variant::Danger))
        .item(NavLink::new("here").variant(Variant::Danger).active(true))
        .item(NavLink::new("plain"));
    let t = app(bar, 60, 1);
    let danger = Theme::default().variant(Variant::Danger);
    let cell = |text: &str| {
        let (x, y) = find_on_screen(&t, text).unwrap_or_else(|| panic!("{text}: {}", t.screen()));
        t.buffer()[(x, y)].clone()
    };
    assert_eq!(cell("errs").fg, danger, "its text");
    assert_eq!(cell("here").bg, danger, "its block");
    assert_ne!(cell("plain").fg, danger);
}

/// A click on a link made with `NavLink` calls it, and on the brand calls
/// its link when it has one.
#[test]
fn a_click_on_the_brand_or_a_link_calls_it() {
    let heard = Heard::default();
    let bar = Navbar::new()
        .collapse_below(Breakpoint::Xs)
        .brand("MENU")
        .brand_link(heard.note("brand"))
        .item(NavLink::new("one").on_press(heard.note("one")));
    let mut t = app(bar, 40, 1);
    for text in ["MENU", "one"] {
        let (x, y) = find_on_screen(&t, text).unwrap_or_else(|| panic!("{}", t.screen()));
        t.click(x, y);
    }
    assert_eq!(heard.said(), ["brand", "one"]);
}

/// Collapsed below `Xs`, never: the links stay on a narrow screen.
#[test]
fn collapsed_below_xs_the_links_never_fold() {
    let bar = Navbar::new()
        .collapse_below(Breakpoint::Xs)
        .brand("app")
        .link("one", true, || {})
        .link("two", false, || {});
    let t = app(bar, 30, 1);
    let shown = t.screen();
    assert!(
        shown.contains("one") && shown.contains("two") && !shown.contains('≡'),
        "{shown}"
    );
}

/// A link pressed is said on the event stream as `press`, with its label.
#[test]
fn a_link_pressed_is_said_as_press_with_its_label() {
    let heard: Rc<RefCell<Vec<(String, serde_json::Value)>>> = Rc::default();
    let log = Rc::clone(&heard);
    let bar = Navbar::new()
        .collapse_below(Breakpoint::Xs)
        .link("one", false, || {})
        .on_event(move |e: &i3tui_components::ComponentEvent| {
            log.borrow_mut().push((e.event.to_owned(), e.value.clone()));
        });
    let mut t = app(bar, 40, 1);
    let (x, y) = find_on_screen(&t, "one").unwrap_or_else(|| panic!("{}", t.screen()));
    t.click(x, y);
    t.frame();
    assert_eq!(
        *heard.borrow(),
        [("press".to_owned(), serde_json::json!("one"))]
    );
}

/// A bar of the terminal's own colour (`transparent`) writes in the
/// theme's text colour: white was drawn on it, and on a light terminal
/// its name read white on white.
#[test]
fn on_the_terminal_s_own_colour_the_bar_writes_in_the_text_colour() {
    use i3tui_kernel::Provider;
    use i3tui_theme::{Role, Source};
    let theme = Theme::named("bootstrap-light")
        .unwrap_or_default()
        .with_role(Role::Bar, Source::Clear);
    let root: i3tui_kernel::Element = Provider::new(theme.clone())
        .child(
            Provider::new(i3tui_components::Look {
                plain: false,
                still: true,
            })
            .child(Navbar::new().brand("MENU")),
        )
        .into();
    let t = i3tui_kernel::testing::TestApp::new(root).size(20, 1);
    let (x, y) = find_on_screen(&t, "MENU").unwrap_or_else(|| panic!("{}", t.screen()));
    assert_eq!(t.buffer()[(x, y)].fg, theme.colour(Role::Text));
}
