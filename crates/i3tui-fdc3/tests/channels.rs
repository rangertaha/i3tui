//! Listeners on channels: what a container reads as it moves between
//! them, and intents nothing takes.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};

use i3tui_fdc3::{Channel, Context, Desktop, Fdc3, OnChannel, ResolveError, UseFdc3};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Kernel, Stack, State, Text, component};

thread_local! {
    static SENDER: RefCell<Option<Desktop>> = const { RefCell::new(None) };
    static ON: Cell<Option<State<u8>>> = const { Cell::new(None) };
}

fn ticker(name: &str) -> Context {
    Context::instrument().ticker(name).into()
}

fn sends(cx: &mut Cx, _: &()) -> Element {
    let desktop = cx.use_fdc3();
    SENDER.with(|s| *s.borrow_mut() = Some(desktop));
    Text::new("").into()
}

fn reads(cx: &mut Cx, _: &()) -> Element {
    let heard = cx.use_context_listener("fdc3.instrument");
    let name = heard
        .get()
        .and_then(|context| context.id("ticker"))
        .unwrap_or_else(|| "-".to_owned());
    Text::new(name).into()
}

fn desk(cx: &mut Cx, _: &()) -> Element {
    let on = cx.use_state(|| 0u8);
    ON.with(|o| o.set(Some(on)));
    let channel = if on.get() == 0 {
        Channel::Red
    } else {
        Channel::Blue
    };
    Stack::new()
        .child(OnChannel::new(Channel::Red).child(component(sends, ())))
        .child(OnChannel::new(channel).child(component(reads, ())))
        .into()
}

fn broadcast(name: &str) {
    SENDER.with(|s| {
        s.borrow()
            .as_ref()
            .unwrap_or_else(|| unreachable!())
            .broadcast(ticker(name));
    });
}

fn app(root: Element) -> TestApp {
    let mut kernel = Kernel::new();
    kernel
        .module(Fdc3::default())
        .unwrap_or_else(|err| panic!("{err}"));
    TestApp::from_kernel(kernel, root).size(10, 1)
}

#[test]
fn a_container_back_on_a_channel_reads_what_was_broadcast_while_it_was_away() {
    let mut t = app(component(desk, ()));
    broadcast("AAPL");
    t.frame();
    assert_eq!(t.screen(), "AAPL");
    let on = ON.with(Cell::get).unwrap_or_else(|| unreachable!());
    on.set(1);
    t.frame();
    assert_eq!(t.screen(), "-", "nothing on blue yet");
    broadcast("MSFT");
    t.frame();
    on.set(0);
    t.frame();
    assert_eq!(t.screen(), "MSFT", "red's newest, not what it heard before");
}

fn raiser(cx: &mut Cx, _: &()) -> Element {
    let desktop = cx.use_fdc3();
    let raised = desktop
        .raise_intent("ViewChart", ticker("AAPL"))
        .into_inner();
    Text::new(match raised {
        Err(ResolveError::NoAppsFound) => "none".to_owned(),
        other => format!("{other:?}"),
    })
    .into()
}

#[test]
fn an_intent_nothing_takes_says_no_apps_found() {
    let t = app(component(raiser, ()));
    assert_eq!(t.screen(), "none");
}
