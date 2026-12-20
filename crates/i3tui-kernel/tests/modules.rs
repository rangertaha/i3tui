//! Modules, the registry and the bus.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    BusCx, Children, Cx, Element, Handled, Kernel, KeyCode, Layout, Limits, Module, ModuleError,
    Registry, Size, Stack, State, Text, Viewport, component, registered,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use serde_json::{Value, json};

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn log(line: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(line.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// Rows of `buf` as text, trailing spaces cut.
fn screen(buf: &Buffer) -> String {
    let width = usize::from(buf.area.width);
    buf.content()
        .chunks(width)
        .map(|row| {
            let row: String = row.iter().map(ratatui_core::buffer::Cell::symbol).collect();
            row.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn greeting(props: Value) -> Element {
    // Taken apart as a factory would, it gets its props to keep.
    let name = match props {
        Value::Object(mut map) => map.remove("name"),
        _ => None,
    };
    let name = name.as_ref().and_then(Value::as_str).unwrap_or("nobody");
    Text::new(format!("hi {name}")).into()
}

struct Greeter;

impl Module for Greeter {
    fn name(&self) -> &'static str {
        "greeter"
    }

    fn register(&self, reg: &mut Registry) {
        reg.component("greeting", greeting);
    }
}

#[test]
fn a_module_s_component_opens_by_name() {
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Greeter), Ok(()));
    let mut t = TestApp::from_kernel(kernel, registered("greeting", json!({"name": "you"})));
    assert_eq!(t.screen().lines().next(), Some("hi you"));
    assert!(t.mounted("root/greeting/Text"));
    t.frame();
    assert_eq!(t.renders("root/greeting"), 1);
}

#[test]
fn an_unknown_name_shows_a_placeholder() {
    let t = TestApp::new(registered("nope", Value::Null)).size(20, 1);
    assert_eq!(t.screen(), "no component \"nope\"");
}

/// Counts its registrations, to show a refused module never registers.
struct Counted(&'static str);

thread_local! {
    static REGISTERED: Cell<u32> = const { Cell::new(0) };
}

impl Module for Counted {
    fn name(&self) -> &'static str {
        self.0
    }

    fn register(&self, _reg: &mut Registry) {
        REGISTERED.with(|n| n.set(n.get() + 1));
    }
}

#[test]
fn duplicate_module_names_are_refused() {
    REGISTERED.with(|n| n.set(0));
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Counted("a")), Ok(()));
    assert_eq!(
        kernel.module(Counted("a")),
        Err(ModuleError::DuplicateModule("a"))
    );
    assert_eq!(kernel.module(Counted("b")), Ok(()));
    kernel.add_view(
        Text::new("x").into(),
        Viewport {
            width: 1,
            height: 1,
        },
    );
    assert_eq!(
        kernel.module(Counted("c")),
        Err(ModuleError::ModuleAfterView("c"))
    );
    assert_eq!(REGISTERED.with(Cell::get), 2);
    assert_eq!(
        ModuleError::DuplicateModule("a").to_string(),
        "a module named \"a\" is already added"
    );
}

fn bar(_cx: &mut Cx, _: &()) -> Element {
    Text::new("bar").into()
}

/// The user's root first, the bar drawn over its first cells.
fn with_bar(root: Element) -> Element {
    Stack::new().child(root).child(component(bar, ())).into()
}

struct StatusBar;

impl Module for StatusBar {
    fn name(&self) -> &'static str {
        "status_bar"
    }

    fn register(&self, reg: &mut Registry) {
        reg.wrap_root(with_bar);
    }
}

fn app(_cx: &mut Cx, label: &&'static str) -> Element {
    Text::new(format!("....{label}")).into()
}

#[test]
fn wrap_root_wraps_every_view_s_root() {
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(StatusBar), Ok(()));
    let viewport = Viewport {
        width: 8,
        height: 1,
    };
    let one = kernel.add_view(component(app, "one"), viewport);
    let two = kernel.add_view(component(app, "two"), viewport);
    let mut buf = Buffer::empty(Rect::new(0, 0, 8, 1));
    kernel.frame(one, &mut buf);
    assert_eq!(screen(&buf), "bar.one");
    kernel.frame(two, &mut buf);
    assert_eq!(screen(&buf), "bar.two");

    // The wrapper's Stack adds nothing to paths.
    let t = TestApp::from_kernel(
        {
            let mut kernel = Kernel::new();
            assert_eq!(kernel.module(StatusBar), Ok(()));
            kernel
        },
        component(app, "x"),
    );
    assert!(t.mounted("root/app"));
    assert!(t.mounted("root/bar"));
}

fn mark_a(_cx: &mut Cx, _: &()) -> Element {
    Text::new("a").into()
}

fn mark_bb(_cx: &mut Cx, _: &()) -> Element {
    Text::new("bb").into()
}

/// The root with `a` drawn over its first cell.
fn with_a(root: Element) -> Element {
    Stack::new().child(root).child(component(mark_a, ())).into()
}

/// The root with `bb` drawn over its first two cells.
fn with_bb(root: Element) -> Element {
    Stack::new()
        .child(root)
        .child(component(mark_bb, ()))
        .into()
}

struct Wraps(&'static str, fn(Element) -> Element);

impl Module for Wraps {
    fn name(&self) -> &'static str {
        self.0
    }

    fn register(&self, reg: &mut Registry) {
        reg.wrap_root(self.1);
    }
}

#[test]
fn a_later_module_s_wrap_goes_around_an_earlier_one_s() {
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Wraps("first", with_a)), Ok(()));
    assert_eq!(kernel.module(Wraps("second", with_bb)), Ok(()));
    let view = kernel.add_view(
        component(app, "x"),
        Viewport {
            width: 6,
            height: 1,
        },
    );
    let mut buf = Buffer::empty(Rect::new(0, 0, 6, 1));
    kernel.frame(view, &mut buf);
    // The outermost wrap draws last, so its `bb` covers the `a`.
    assert_eq!(screen(&buf), "bb..x");
}

#[derive(Clone, Debug, PartialEq)]
struct Accent(&'static str);

struct Provides(&'static str, Accent);

impl Module for Provides {
    fn name(&self) -> &'static str {
        self.0
    }

    fn register(&self, reg: &mut Registry) {
        reg.provide(self.1.clone());
    }
}

fn accent(cx: &mut Cx, _: &()) -> Element {
    let accent = cx.use_context::<Accent>().map_or("none", |a| a.0);
    Text::new(accent).into()
}

fn nested(_cx: &mut Cx, _: &()) -> Element {
    Stack::new()
        .child(Stack::new().child(component(accent, ())))
        .into()
}

#[test]
fn provide_reaches_every_container() {
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Provides("first", Accent("red"))), Ok(()));
    // A later module's value is nearer, so it wins.
    assert_eq!(kernel.module(Provides("second", Accent("blue"))), Ok(()));
    let viewport = Viewport {
        width: 6,
        height: 1,
    };
    let one = kernel.add_view(component(accent, ()), viewport);
    let two = kernel.add_view(component(nested, ()), viewport);
    let mut buf = Buffer::empty(Rect::new(0, 0, 6, 1));
    kernel.frame(one, &mut buf);
    assert_eq!(screen(&buf), "blue");
    kernel.frame(two, &mut buf);
    assert_eq!(screen(&buf), "blue");

    // The providers add nothing to paths.
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Provides("first", Accent("red"))), Ok(()));
    let t = TestApp::from_kernel(kernel, component(nested, ()));
    assert!(t.mounted("root/nested/Stack/Stack/accent"));
}

#[derive(Debug)]
struct Ping(u8);

#[derive(Debug)]
struct Pong;

struct Listens(&'static str);

impl Module for Listens {
    fn name(&self) -> &'static str {
        self.0
    }

    fn register(&self, reg: &mut Registry) {
        let name = self.0;
        reg.provide(Accent(name));
        reg.subscribe(move |ping: &Ping, bus: &mut BusCx| {
            let accent = bus.context::<Accent>().map_or("none", |a| a.0);
            log(format!("{name}:{} sees {accent}", ping.0));
            if ping.0 == 1 && name == "first" {
                bus.send(Pong);
            }
        });
    }
}

fn listener(cx: &mut Cx, name: &&'static str) -> Element {
    let name = *name;
    cx.use_subscribe(move |ping: &Ping| log(format!("{name}:{}", ping.0)));
    cx.use_subscribe(move |_: &Pong| log(format!("{name}:pong")));
    Text::new(name).into()
}

fn sender(cx: &mut Cx, _: &()) -> Element {
    let bus = cx.use_bus();
    cx.use_effect((), move |()| {
        bus.send(Ping(1));
        bus.send(Ping(2));
    });
    // b comes before a in the tree, though it's deeper.
    Stack::new()
        .child(Stack::new().child(component(listener, "b")))
        .child(component(listener, "a"))
        .into()
}

#[test]
fn a_message_reaches_subscribers_in_order() {
    take_log();
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Listens("first")), Ok(()));
    assert_eq!(kernel.module(Listens("second")), Ok(()));
    let mut t = TestApp::from_kernel(kernel, component(sender, ()));
    t.settle();
    // Modules first in module order, then containers in tree order. Pong
    // was sent while Ping 1 was delivered, so it waits for the batch.
    assert_eq!(
        take_log(),
        [
            "first:1 sees second",
            "second:1 sees second",
            "b:1",
            "a:1",
            "first:2 sees second",
            "second:2 sees second",
            "b:2",
            "a:2",
            "b:pong",
            "a:pong",
        ]
    );
}

thread_local! {
    static HEARD: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn chatty(cx: &mut Cx, _: &()) -> Element {
    let bus = cx.use_bus();
    bus.send(Ping(7));
    Text::new("chatty").into()
}

fn counter(cx: &mut Cx, _: &()) -> Element {
    let heard = cx.use_state(|| 0u32);
    HEARD.with(|h| h.set(Some(heard)));
    cx.use_subscribe(move |ping: &Ping| heard.update(|n| *n += u32::from(ping.0)));
    Text::new(format!("heard {}", heard.get())).into()
}

#[test]
fn a_message_sent_during_render_arrives_after_the_pass() {
    // The counter draws over the sender. The sender is a level down, so
    // the counter renders, and subscribes, before it sends: a message
    // nobody subscribes to yet is dropped.
    let mut t = TestApp::new(
        Stack::new()
            .child(Stack::new().child(component(chatty, ())))
            .child(component(counter, ()))
            .into(),
    );
    // In the first frame the counter heard it and rendered again, and
    // sending didn't render the sender again.
    assert_eq!(t.renders("root/Stack/Stack/chatty"), 1);
    assert_eq!(t.renders("root/Stack/counter"), 2);
    assert!(t.screen().starts_with("heard 7"));
    t.settle();
    assert_eq!(t.renders("root/Stack/Stack/chatty"), 1);
    let heard = HEARD.with(Cell::get).map(|h| h.get());
    assert_eq!(heard, Some(7));
}

thread_local! {
    static SHOWN: Cell<Option<State<u8>>> = const { Cell::new(None) };
}

fn newest(cx: &mut Cx, _: &()) -> Element {
    let shown = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(shown)));
    let n = shown.get();
    cx.use_subscribe(move |_: &Pong| log(format!("saw {n}")));
    Text::new(format!("{n}")).into()
}

#[test]
fn use_subscribe_calls_the_newest_closure() {
    take_log();
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Fallbacks), Ok(()));
    let mut t = TestApp::from_kernel(kernel, component(newest, ()));
    if let Some(shown) = SHOWN.with(Cell::get) {
        shown.set(3);
    }
    t.frame();
    // The fallback module sends a Pong for any key.
    t.press(KeyCode::Char('p'));
    t.settle();
    assert_eq!(take_log(), ["saw 3"]);
}

thread_local! {
    static ON: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

fn maybe(cx: &mut Cx, _: &()) -> Element {
    let on = cx.use_state(|| true);
    ON.with(|o| o.set(Some(on)));
    if on.get() {
        component(listener, "gone")
    } else {
        Text::new("off").into()
    }
}

#[test]
fn an_unmounted_subscriber_hears_nothing() {
    take_log();
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Fallbacks), Ok(()));
    let mut t = TestApp::from_kernel(kernel, component(maybe, ()));
    t.press(KeyCode::Char('x'));
    t.settle();
    assert_eq!(take_log(), ["gone:pong"]);
    if let Some(on) = ON.with(Cell::get) {
        on.set(false);
    }
    t.frame();
    assert!(!t.mounted("root/maybe/listener"));
    t.press(KeyCode::Char('x'));
    t.settle();
    assert_eq!(take_log(), Vec::<String>::new());
}

struct Fallbacks;

impl Module for Fallbacks {
    fn name(&self) -> &'static str {
        "pong"
    }

    fn register(&self, reg: &mut Registry) {
        reg.fallback(|_, bus| {
            bus.send(Pong);
            Handled::No
        });
    }
}

struct Keys(&'static str, Handled);

impl Module for Keys {
    fn name(&self) -> &'static str {
        self.0
    }

    fn register(&self, reg: &mut Registry) {
        let (name, handled) = (self.0, self.1);
        reg.fallback(move |key, bus| {
            log(format!("{name}:{:?}", key.code));
            bus.send(Ping(0));
            handled
        });
    }
}

#[test]
fn an_unhandled_key_reaches_the_fallbacks_in_module_order() {
    take_log();
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Keys("a", Handled::No)), Ok(()));
    assert_eq!(kernel.module(Keys("b", Handled::Yes)), Ok(()));
    assert_eq!(kernel.module(Keys("c", Handled::No)), Ok(()));
    let mut t = TestApp::from_kernel(kernel, component(listener, "l"));
    t.press(KeyCode::Char('q'));
    t.settle();
    // c never hears it, b handled it. Each sent a Ping on the bus.
    assert_eq!(take_log(), ["a:Char('q')", "b:Char('q')", "l:0", "l:0"]);

    // A key a container handles reaches no fallback.
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Keys("a", Handled::No)), Ok(()));
    let mut t = TestApp::from_kernel(
        kernel,
        Element::from(Text::new("f")).focusable(true).on_key(|key| {
            if key.code == KeyCode::Char('q') {
                Handled::Yes
            } else {
                Handled::No
            }
        }),
    );
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('q'));
    assert_eq!(take_log(), Vec::<String>::new());
}

/// Gives every child nothing, so they're all hidden.
struct Nothing;

impl Layout for Nothing {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.min
    }

    fn arrange(&self, _area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.extend(std::iter::repeat_n(Rect::ZERO, children.len()));
    }
}

fn nothing(_config: &Value) -> Box<dyn Layout> {
    Box::new(Nothing)
}

struct Layouts;

impl Module for Layouts {
    fn name(&self) -> &'static str {
        "layouts"
    }

    fn register(&self, reg: &mut Registry) {
        reg.layout("nothing", nothing);
    }
}

#[test]
fn a_module_s_layout_is_made_by_name() {
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Layouts), Ok(()));
    assert!(kernel.make_layout("other", &Value::Null).is_none());
    let Some(layout) = kernel.make_layout("nothing", &Value::Null) else {
        panic!("no layout named nothing");
    };
    let t = TestApp::from_kernel(
        kernel,
        Element::from(Stack::new().child(Text::new("hidden"))).layout(layout),
    )
    .size(6, 1);
    assert_eq!(t.screen(), "");
}

struct Again;

thread_local! {
    static AGAIN: Cell<u32> = const { Cell::new(0) };
}

struct Echo;

impl Module for Echo {
    fn name(&self) -> &'static str {
        "echo"
    }

    fn register(&self, reg: &mut Registry) {
        reg.subscribe(|_: &Again, bus: &mut BusCx| {
            AGAIN.with(|n| n.set(n.get() + 1));
            bus.send(Again);
        });
    }
}

fn starts_echo(cx: &mut Cx, _: &()) -> Element {
    let bus = cx.use_bus();
    cx.use_effect((), move |()| bus.send(Again));
    Text::new("echo").into()
}

#[test]
fn a_frame_delivers_at_most_fifty_batches() {
    AGAIN.with(|n| n.set(0));
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Echo), Ok(()));
    let mut t = TestApp::from_kernel(kernel, component(starts_echo, ()));
    t.frame();
    assert_eq!(AGAIN.with(Cell::get), 50);
    assert!(t.with(|kernel| kernel.needs_frame()));
    t.frame();
    assert_eq!(AGAIN.with(Cell::get), 100);
}

fn mounted_once(cx: &mut Cx, _: &()) -> Element {
    let _ = cx.use_ref(|| log("mounted"));
    Text::new("row").into()
}

/// Its root in a Stack of its own, which adds nothing to paths.
struct Boxed;

impl Module for Boxed {
    fn name(&self) -> &'static str {
        "boxed"
    }

    fn register(&self, reg: &mut Registry) {
        reg.wrap_root(|root| Stack::new().child(root).into());
    }
}

/// Its root twice, rows of a scroll.
struct Twice;

impl Module for Twice {
    fn name(&self) -> &'static str {
        "twice"
    }

    fn register(&self, reg: &mut Registry) {
        reg.wrap_root(|root| {
            Element::from(
                Stack::new()
                    .child(root.clone())
                    .child(root)
                    .child(Text::new("three"))
                    .child(Text::new("four"))
                    .child(Text::new("five")),
            )
            .scroll(i3tui_kernel::Scroll::Vertical)
            .overscan(1)
            .focusable(true)
        });
    }
}

#[test]
fn two_rows_that_add_nothing_to_paths_keep_a_node_each() {
    take_log();
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Boxed), Ok(()));
    assert_eq!(kernel.module(Twice), Ok(()));
    let mut t = TestApp::from_kernel(kernel, component(mounted_once, ())).size(20, 2);
    assert_eq!(take_log(), ["mounted", "mounted"]);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Down);
    t.frame();
    assert_eq!(t.screen(), "row\nthree");
    assert_eq!(take_log(), Vec::<String>::new(), "neither mounted again");
}

#[derive(Clone, PartialEq)]
struct Lined(u8);

/// Says what's lent to it.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn says_lent(cx: &mut Cx, (): &()) -> Element {
    let lent = cx.use_lent::<Lined>().map_or(0, |l| l.0);
    Text::new(format!("lent {lent}")).into()
}

struct Lender;

impl Module for Lender {
    fn name(&self) -> &'static str {
        "lender"
    }

    fn register(&self, reg: &mut Registry) {
        reg.component("says", |_| component(says_lent, ()));
    }
}

#[test]
fn a_lend_on_a_component_opened_by_name_reaches_it() {
    let mut kernel = Kernel::new();
    assert_eq!(kernel.module(Lender), Ok(()));
    let t = TestApp::from_kernel(kernel, registered("says", Value::Null).lend(Lined(4)));
    assert_eq!(t.screen().lines().next(), Some("lent 4"));
}
