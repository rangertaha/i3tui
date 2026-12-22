//! The link: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=link` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!("link", Link::to("Docs", "https://example.com/docs"));

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{ComponentEvent, Footer, Layers, Link, Look};
use i3tui_kernel::{Browser, Element, KeyCode, Provider};
use i3tui_theme::{Role, Theme, Variant};
use ratatui_core::style::Modifier;

/// What was heard, in order.
#[derive(Clone, Default)]
struct Heard(Rc<RefCell<Vec<String>>>);

impl Heard {
    fn note(&self, what: &str) -> impl Fn() + 'static {
        let (heard, what) = (self.clone(), what.to_owned());
        move || heard.0.borrow_mut().push(what.clone())
    }

    fn url(&self) -> impl Fn(&str) + 'static {
        let heard = self.clone();
        move |url: &str| heard.0.borrow_mut().push(format!("open {url}"))
    }

    fn said(&self) -> Vec<String> {
        self.0.borrow().clone()
    }
}

/// Underlined, in the theme's link colour; a variant's colour when it
/// has one.
#[test]
fn it_is_underlined_in_the_link_colour() {
    let t = app(Link::new("Docs"), 20, 1);
    let cell = &t.buffer()[(0, 0)];
    assert_eq!(cell.symbol(), "D");
    assert!(cell.modifier.contains(Modifier::UNDERLINED));
    assert_eq!(cell.fg, Theme::default().colour(Role::Info));
    let t = app(Link::new("Docs").variant(Variant::Danger), 20, 1);
    assert_eq!(
        t.buffer()[(0, 0)].fg,
        Theme::default().variant(Variant::Danger)
    );
}

/// Without colour it is still underlined, so it reads as a link.
#[test]
fn without_colour_it_is_still_underlined() {
    let plain = Look {
        plain: true,
        still: true,
    };
    let t = app(Provider::new(plain).child(Link::new("Docs")), 20, 1);
    let cell = &t.buffer()[(0, 0)];
    assert!(cell.modifier.contains(Modifier::UNDERLINED));
    assert_eq!(cell.fg, ratatui_core::style::Color::Reset);
}

/// Enter on it or a click follows it: `on_press`, and `on_open` with
/// its URL. Space does not.
#[test]
fn enter_or_a_click_follows_it() {
    let heard = Heard::default();
    let link = Link::to("Docs", "https://example.com/docs")
        .on_press(heard.note("press"))
        .on_open(heard.url());
    let mut t = app(link, 30, 3);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char(' '));
    t.frame();
    assert!(heard.said().is_empty(), "{:?}", heard.said());
    t.press(KeyCode::Enter);
    t.frame();
    t.click(1, 0);
    t.frame();
    assert_eq!(
        heard.said(),
        [
            "open https://example.com/docs",
            "press",
            "open https://example.com/docs",
            "press"
        ]
    );
}

/// With no URL it only presses: nothing to open.
#[test]
fn with_no_url_it_only_presses() {
    let heard = Heard::default();
    let link = Link::new("Retry")
        .on_press(heard.note("press"))
        .on_open(heard.url());
    let mut t = app(link, 30, 1);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(heard.said(), ["press"]);
}

/// A browser provided above it gets the URL followed, for the host to
/// open; `on_open` isn't called then, so the app doesn't open it too.
#[test]
fn a_browser_above_it_gets_the_url() {
    let heard = Heard::default();
    let browser = Browser::new();
    let link = Link::to("Docs", "https://example.com/docs").on_open(heard.url());
    let root: Element = Provider::new(browser.clone()).child(link).into();
    let mut t = app(root, 30, 1);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(browser.take().as_deref(), Some("https://example.com/docs"));
    assert!(heard.said().is_empty(), "{:?}", heard.said());
}

/// Its events say `open` with the URL and `press` with its label.
#[test]
fn its_events_say_open_and_press() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    let link = Link::to("Docs", "https://example.com/docs")
        .id("docs")
        .on_event(move |e: &ComponentEvent| {
            log.borrow_mut()
                .push(format!("{} {} {}", e.id, e.event, e.value));
        });
    let mut t = app(link, 30, 1);
    t.click(0, 0);
    t.frame();
    assert_eq!(
        *heard.borrow(),
        [
            "docs open \"https://example.com/docs\"",
            "docs press \"Docs\""
        ]
    );
}

/// Its URL shows beside it while it has focus: here under it, in a
/// footer's row.
#[test]
fn its_url_shows_while_it_has_focus() {
    let link = Link::to("Docs", "https://example.com/docs");
    let mut t = app(Layers::new(Footer::new().left(link)), 40, 6);
    t.frame();
    assert!(!t.screen().contains("example.com"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.frame();
    assert!(
        t.screen().contains("https://example.com/docs"),
        "{}",
        t.screen()
    );
}
