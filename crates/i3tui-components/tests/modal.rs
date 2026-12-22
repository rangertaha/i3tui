//! The modal, the base of what floats: its backdrop, the reasons it's
//! asked to close, focus kept and given back. `make component C=modal`
//! runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!("modal", Modal::new().child(Text::new("inside")).open(true));

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Backdrop, Button, CloseReason, ComponentEvent, Modal};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Event, KeyCode, MouseEvent, MouseKind, Stack, Text, component};

/// What a test keeps: the reasons it was asked to close, the presses on
/// the button behind and the one inside.
#[derive(Clone, Default)]
struct Kept {
    closes: Rc<RefCell<Vec<CloseReason>>>,
    behind: Rc<RefCell<u32>>,
    inside: Rc<RefCell<u32>>,
}

impl PartialEq for Kept {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.closes, &other.closes)
    }
}

/// A button behind, and a modal over it with a button in it, closed by
/// the first reason it hears.
fn screen(kept: &Kept, backdrop: Backdrop) -> Element {
    component(drawn, (kept.clone(), backdrop))
}

fn drawn(cx: &mut Cx, (kept, backdrop): &(Kept, Backdrop)) -> Element {
    let open = cx.use_state(|| true);
    let (behind, inside, closes) = (
        Rc::clone(&kept.behind),
        Rc::clone(&kept.inside),
        Rc::clone(&kept.closes),
    );
    Stack::new()
        .child(Button::new("Behind").on_press(move || *behind.borrow_mut() += 1))
        .child(
            Modal::new()
                .child(Button::new("Inside").on_press(move || *inside.borrow_mut() += 1))
                .backdrop(*backdrop)
                .open(open.get())
                .on_close(move |reason| {
                    closes.borrow_mut().push(reason);
                    open.set(false);
                }),
        )
        .into()
}

fn click(t: &mut TestApp, (x, y): (u16, u16)) {
    let view = t.view();
    for kind in [MouseKind::Down, MouseKind::Up] {
        t.with(|k| k.event(view, Event::Mouse(MouseEvent::new(kind, x, y))));
    }
    t.frame();
}

#[test]
fn it_shows_its_child_in_the_middle_and_takes_the_keys() {
    let kept = Kept::default();
    let mut t = app(screen(&kept, Backdrop::Dim), 40, 9);
    t.frame();
    t.frame();
    let screen = t.screen();
    let row = screen.lines().position(|l| l.contains("Inside"));
    assert!(matches!(row, Some(3..=5)), "{screen}");
    // Enter presses the button inside, not the one behind.
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!((*kept.inside.borrow(), *kept.behind.borrow()), (1, 0));
}

#[test]
fn esc_asks_it_to_close_and_focus_goes_back() {
    let kept = Kept::default();
    let mut t = app(screen(&kept, Backdrop::Dim), 40, 9);
    t.frame();
    t.frame();
    t.press(KeyCode::Esc);
    t.frame();
    t.frame();
    assert_eq!(kept.closes.borrow().as_slice(), [CloseReason::Esc]);
    assert!(!t.screen().contains("Inside"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(*kept.behind.borrow(), 1);
}

#[test]
fn a_click_on_the_backdrop_is_a_click_away() {
    for backdrop in [Backdrop::Dim, Backdrop::Clear] {
        let kept = Kept::default();
        let mut t = app(screen(&kept, backdrop), 40, 9);
        t.frame();
        t.frame();
        click(&mut t, (1, 0));
        assert_eq!(
            kept.closes.borrow().as_slice(),
            [CloseReason::Outside],
            "{backdrop:?}"
        );
        // It took the click: the button behind wasn't pressed.
        assert_eq!(*kept.behind.borrow(), 0, "{backdrop:?}");
    }
}

#[test]
fn with_no_backdrop_a_click_away_does_not_close_it() {
    let kept = Kept::default();
    let mut t = app(screen(&kept, Backdrop::None), 40, 9);
    t.frame();
    t.frame();
    click(&mut t, (1, 0));
    assert_eq!(kept.closes.borrow().as_slice(), []);
    assert!(t.screen().contains("Inside"), "{}", t.screen());
}

#[test]
fn on_event_hears_the_reason() {
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = Rc::clone(&heard);
    let modal =
        Modal::new()
            .child(Text::new("inside"))
            .open(true)
            .on_event(move |e: &ComponentEvent| {
                log.borrow_mut().push(format!("{} {}", e.event, e.value));
            });
    let mut t = app(modal, 30, 6);
    t.frame();
    t.frame();
    t.press(KeyCode::Esc);
    t.frame();
    assert_eq!(heard.borrow().as_slice(), ["close \"esc\""]);
}

#[test]
fn closed_it_shows_nothing() {
    let mut t = app(Modal::new().child(Text::new("inside")), 30, 6);
    t.frame();
    assert!(!t.screen().contains("inside"), "{}", t.screen());
}

/// A dialog's keys remap under `dialog`, and a modal's under `modal`.
#[test]
fn a_dialog_s_keys_remap_under_dialog() -> Result<(), i3tui_kernel::BadKey> {
    use i3tui_components::{Answer, Dialog};
    let answers: Rc<RefCell<Vec<Answer>>> = Rc::default();
    let log = Rc::clone(&answers);
    let mut keymap = i3tui_kernel::Keymap::new();
    keymap.kind("Dialog", "yes", ["o"])?;
    let dialog = Dialog::new("Go?")
        .button("No", Answer::No)
        .button_primary("Yes", Answer::Yes)
        .open(true)
        .on_answer(move |a| log.borrow_mut().push(a));
    let mut t = app(dialog, 40, 9);
    t.kernel_mut().set_keymap(keymap);
    t.frame();
    t.frame();
    t.press(KeyCode::Char('o'));
    t.frame();
    assert_eq!(answers.borrow().as_slice(), [Answer::Yes]);
    Ok(())
}
