//! The ladder and the order ticket send orders, so each key and click
//! does what it says and no more: every way one sent the wrong order.
#![allow(clippy::unwrap_used, reason = "tests")]

#[path = "support/app.rs"]
mod support;

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::ladder::{OrderCancelRequested, OrderRequested};
use i3tui_components::order_ticket::{Order, OrderSubmitted};
use i3tui_components::{Feed, Ladder, OrderTicket};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Event, Handled, KeyCode, MouseButton, MouseEvent, MouseKind};
use serde_json::json;
use support::{app, frames_until};

type Said = Rc<RefCell<Vec<String>>>;

/// A ladder of five bids under five asks a cent apart, 100.00 the best
/// bid, one of mine at 99.98, and what it asks for.
fn ladder(rows: Vec<serde_json::Value>) -> (TestApp, Said) {
    let said = Said::default();
    let (order, cancel) = (Rc::clone(&said), Rc::clone(&said));
    let root = Element::from(
        Ladder::new("AAA")
            .tick(0.01)
            .lot(10)
            .qty(10)
            .feed(Feed::rows(rows)),
    )
    .on::<OrderRequested>(move |o| {
        let line = format!("{:?} {} at {:.2}", o.side, o.qty, f64::from(o.price));
        order.borrow_mut().push(line);
        Handled::Yes
    })
    .on::<OrderCancelRequested>(move |o| {
        let line = format!("cancel at {:.2}", f64::from(o.price));
        cancel.borrow_mut().push(line);
        Handled::Yes
    });
    let mut t = app(root, 60, 16);
    assert!(frames_until(&mut t, "100.00"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.frame();
    (t, said)
}

fn book() -> Vec<serde_json::Value> {
    let mut rows = Vec::new();
    for i in 0..5 {
        let cent = f64::from(i) / 100.0;
        rows.push(json!({"side": "bid", "price": 100.0 - cent, "size": 5}));
        rows.push(json!({"side": "ask", "price": 100.01 + cent, "size": 5}));
    }
    rows
}

fn typed(t: &mut TestApp, keys: &str) {
    for c in keys.chars() {
        t.press(KeyCode::Char(c));
        t.frame();
    }
}

fn press_at(t: &mut TestApp, button: MouseButton, x: u16, y: u16) {
    let mut mouse = MouseEvent::new(MouseKind::Down, x, y);
    mouse.button = button;
    let view = t.view();
    t.kernel_mut().event(view, Event::Mouse(mouse));
    t.frame();
}

/// `5j` went one price down, so the order after it was four prices off.
#[test]
fn a_count_moves_the_ladder_s_cursor_that_far() {
    let (mut t, said) = ladder(book());
    typed(&mut t, "3jb");
    assert_eq!(*said.borrow(), ["Buy 10 at 99.97"], "{}", t.screen());
    typed(&mut t, "2k3+s");
    assert_eq!(said.borrow()[1], "Sell 40 at 99.99", "{}", t.screen());
}

/// Any button sent an order, the right one too, and so did the border.
#[test]
fn only_a_left_click_on_a_price_s_row_orders() {
    let (mut t, said) = ladder(book());
    let screen = t.screen();
    let y = screen.lines().position(|l| l.contains("99.99")).unwrap();
    let y = u16::try_from(y).unwrap();
    press_at(&mut t, MouseButton::Right, 3, y);
    press_at(&mut t, MouseButton::Middle, 3, y);
    assert!(said.borrow().is_empty(), "{:?}", said.borrow());
    if screen.contains('│') {
        press_at(&mut t, MouseButton::Left, 0, y);
        press_at(&mut t, MouseButton::Left, 59, y);
        assert!(said.borrow().is_empty(), "{:?}", said.borrow());
    }
    press_at(&mut t, MouseButton::Left, 3, y);
    assert_eq!(said.borrow().len(), 1, "{:?}", said.borrow());
}

/// `h` on Buy turned the order into a sell. It leaves the ticket now, as
/// at any edge, and `h` on Sell goes to Buy.
#[test]
fn h_on_the_ticket_never_turns_a_buy_into_a_sell() {
    for (keys, side) in [
        ("b", "Buy"),
        ("bh", "Buy"),
        ("bhh", "Buy"),
        ("sh", "Buy"),
        ("b ", "Sell"),
    ] {
        let sent: Rc<RefCell<Vec<Order>>> = Rc::default();
        let put = Rc::clone(&sent);
        let ticket = OrderTicket::new("AAA").lot(10);
        let root = Element::from(ticket).on::<OrderSubmitted>(move |o| {
            put.borrow_mut().push(o.order.clone());
            Handled::Yes
        });
        let mut t = app(root, 60, 20);
        t.press(KeyCode::Tab);
        t.frame();
        // Out of the symbol, which it starts in.
        t.press(KeyCode::Esc);
        t.frame();
        to_side(&mut t);
        typed(&mut t, keys);
        typed(&mut t, "m+");
        t.press_with(KeyCode::Char('s'), i3tui_kernel::Mods::CTRL);
        t.frame();
        let sent = sent.borrow();
        let said: Vec<String> = sent.iter().map(|o| format!("{:?}", o.side)).collect();
        assert_eq!(said, [side], "{keys:?}: {}", t.screen());
    }
}

/// Down from the first field until Space turns the side over.
fn to_side(t: &mut TestApp) {
    for _ in 0..8 {
        let before = t.screen();
        typed(t, " ");
        if t.screen() != before {
            typed(t, " ");
            return;
        }
        typed(t, "j");
    }
    panic!("no side field: {}", t.screen());
}
