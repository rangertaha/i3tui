//! Events, callbacks, focus and Tab order.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Children, Cx, Element, Event, Focus, Handled, Kernel, KeyCode, KeyEvent, Layout, Limits, Mods,
    MouseEvent, MouseKind, Size, Stack, State, Text, Viewport, component,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static SHOWN: Cell<Option<State<u8>>> = const { Cell::new(None) };
    static FOCUS: Cell<Option<Focus>> = const { Cell::new(None) };
}

fn log(line: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(line.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn shown() -> State<u8> {
    SHOWN
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the component rendered"))
}

/// Children one under another, each as tall as it measures.
struct Rows;

impl Layout for Rows {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let mut height = 0u16;
        for i in 0..children.len() {
            height = height.saturating_add(children.measure(i, limits).height);
        }
        Size {
            width: limits.max.width,
            height,
        }
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut y = area.y;
        for i in 0..children.len() {
            let limits = Limits {
                min: Size::default(),
                max: Size {
                    width: area.width,
                    height: area.bottom().saturating_sub(y),
                },
            };
            let height = children.measure(i, limits).height;
            out.push(Rect::new(area.x, y, area.width, height));
            y = y.saturating_add(height);
        }
    }
}

fn rows(children: impl IntoIterator<Item = Element>) -> Element {
    let mut stack = Stack::new();
    for child in children {
        stack = stack.child(child);
    }
    Element::from(stack).layout(Rows)
}

/// A focusable line of text keyed by its name.
fn item(name: &str) -> Element {
    Element::from(Text::new(name)).key(name).focusable(true)
}

fn center(t: &TestApp, path: &str) -> (u16, u16) {
    let rect = t.rect(path);
    (rect.x + rect.width / 2, rect.y + rect.height / 2)
}

fn focused(t: &TestApp) -> String {
    t.focused().unwrap_or_else(|| "nothing".to_owned())
}

#[test]
fn tab_and_back_tab_visit_focusables_in_tree_order_and_reverse() {
    let mut t = TestApp::new(rows([
        item("a"),
        Text::new("plain").into(),
        rows([item("b"), item("x").hidden(true), item("c")]).key("group"),
        item("d"),
    ]))
    .size(20, 6);
    assert_eq!(t.focused(), None);

    let mut forward = Vec::new();
    for _ in 0..5 {
        t.press(KeyCode::Tab);
        forward.push(focused(&t));
    }
    assert_eq!(
        forward,
        [
            "root/Stack/Text#a",
            "root/Stack/Stack#group/Text#b",
            "root/Stack/Stack#group/Text#c",
            "root/Stack/Text#d",
            "root/Stack/Text#a",
        ]
    );

    let mut back = Vec::new();
    for _ in 0..4 {
        t.press(KeyCode::BackTab);
        back.push(focused(&t));
    }
    assert_eq!(
        back,
        [
            "root/Stack/Text#d",
            "root/Stack/Stack#group/Text#c",
            "root/Stack/Stack#group/Text#b",
            "root/Stack/Text#a",
        ]
    );

    // Shift+Tab reads the same as BackTab.
    t.press_with(KeyCode::Tab, Mods::SHIFT);
    assert_eq!(focused(&t), "root/Stack/Text#d");
}

#[test]
fn click_and_tab_reach_the_same_container() {
    let mut t = TestApp::new(rows([
        item("a"),
        Text::new("plain").into(),
        rows([item("b"), item("c")]).key("group"),
        // A focusable component: its text is under the pointer, the
        // component is what takes focus.
        component(label, "d").key("d").focusable(true),
    ]))
    .size(20, 6);

    let mut by_tab = Vec::new();
    for _ in 0..4 {
        t.press(KeyCode::Tab);
        by_tab.push(focused(&t));
    }
    assert_eq!(
        by_tab.last().map(String::as_str),
        Some("root/Stack/label#d")
    );

    // Clicked in reverse, so each click moves focus.
    for path in by_tab.iter().rev() {
        let (x, y) = center(&t, path);
        t.click(x, y);
        assert_eq!(&focused(&t), path, "clicked at ({x}, {y})");
    }
}

#[test]
fn a_button_down_on_the_topmost_container_focuses_it() {
    let mut t = TestApp::new(
        Stack::new()
            .child(item("under"))
            .child(Stack::new().child(item("over")))
            .into(),
    )
    .size(10, 1);
    let view = t.view();
    let up = Event::Mouse(MouseEvent::new(MouseKind::Up, 2, 0));
    t.with(|kernel| kernel.event(view, up));
    assert_eq!(t.focused(), None, "only a button going down focuses");

    let down = Event::Mouse(MouseEvent::new(MouseKind::Down, 2, 0));
    t.with(|kernel| kernel.event(view, down));
    assert_eq!(focused(&t), "root/Stack/Stack/Text#over");
}

fn label(_cx: &mut Cx, name: &&'static str) -> Element {
    Text::new(*name).into()
}

/// A focusable line that logs the keys it gets and handles `handles`.
fn logs_keys(name: &'static str, handles: char, element: Element) -> Element {
    element.on_key(move |key| {
        let KeyCode::Char(c) = key.code else {
            return Handled::No;
        };
        log(format!("{name}:{c}"));
        if c == handles {
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[test]
fn a_key_bubbles_until_handled() {
    let mut t = TestApp::new(logs_keys(
        "outer",
        'q',
        Stack::new()
            .child(logs_keys(
                "list",
                'x',
                rows([
                    logs_keys("a", 'i', item("a")),
                    logs_keys("b", 'i', item("b")),
                ]),
            ))
            .into(),
    ))
    .size(10, 3);
    t.press(KeyCode::Tab);
    take_log();

    t.press(KeyCode::Char('i'));
    assert_eq!(take_log(), ["a:i"]);
    t.press(KeyCode::Char('x'));
    assert_eq!(take_log(), ["a:x", "list:x"]);
    t.press(KeyCode::Char('q'));
    assert_eq!(take_log(), ["a:q", "list:q", "outer:q"]);
    t.press(KeyCode::Char('z'));
    assert_eq!(take_log(), ["a:z", "list:z", "outer:z"]);

    // A Tab nobody handles moves focus.
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), "root/Stack/Stack/Text#b");
}

fn counter(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    Element::from(Text::new(format!("n={}", n.get())))
        .focusable(true)
        .on_key(move |key| {
            if key.code == KeyCode::Enter {
                n.update(|n| *n += 1);
                Handled::Yes
            } else {
                Handled::No
            }
        })
}

#[test]
fn a_callback_writes_state_and_the_next_frame_shows_it() {
    let mut t = TestApp::new(component(counter, ())).size(10, 1);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    assert_eq!(t.screen(), "n=1");
    // The newest closure gets the key, its state still the same.
    t.press(KeyCode::Enter);
    assert_eq!(t.screen(), "n=2");
}

fn logs_clicks(name: &'static str, element: Element) -> Element {
    element.on_click(move |_| {
        log(format!("{name} clicked"));
        Handled::Yes
    })
}

#[test]
fn a_focus_scope_keeps_tab_inside_but_clicks_move_focus_out() {
    let mut t = TestApp::new(rows([
        logs_clicks("a", item("a")),
        rows([item("m1"), item("m2")]).key("pane").focus_scope(),
        item("b"),
    ]))
    .size(10, 4);

    let (x, y) = center(&t, "root/Stack/Stack#pane/Text#m1");
    t.click(x, y);
    assert_eq!(focused(&t), "root/Stack/Stack#pane/Text#m1");

    let mut visited = Vec::new();
    for _ in 0..3 {
        t.press(KeyCode::Tab);
        visited.push(focused(&t));
    }
    assert_eq!(
        visited,
        [
            "root/Stack/Stack#pane/Text#m2",
            "root/Stack/Stack#pane/Text#m1",
            "root/Stack/Stack#pane/Text#m2",
        ]
    );
    t.press(KeyCode::BackTab);
    assert_eq!(focused(&t), "root/Stack/Stack#pane/Text#m1");

    // A click outside the pane moves focus out, and is heard.
    let (x, y) = center(&t, "root/Stack/Text#a");
    t.click(x, y);
    assert_eq!(focused(&t), "root/Stack/Text#a");
    assert_eq!(take_log(), ["a clicked"]);
    // Out of the pane, Tab goes over everything again.
    t.press(KeyCode::BackTab);
    assert_eq!(focused(&t), "root/Stack/Text#b");
}

/// Items `a` and `b` around a modal of `m1` and `m2`, hidden while the
/// state is 1.
fn with_modal(cx: &mut Cx, _: &()) -> Element {
    let hidden = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(hidden)));
    rows([
        logs_clicks("a", item("a")),
        rows([item("m1"), item("m2")])
            .key("modal")
            .modal(true)
            .hidden(hidden.get() == 1),
        logs_clicks("b", item("b")),
    ])
}

#[test]
fn a_modal_keeps_tab_and_clicks_inside() {
    let mut t = TestApp::new(component(with_modal, ())).size(10, 4);
    let modal = "root/with_modal/Stack/Stack#modal";

    // It took focus as it opened.
    assert_eq!(focused(&t), format!("{modal}/Text#m1"));
    let mut visited = Vec::new();
    for _ in 0..3 {
        t.press(KeyCode::Tab);
        visited.push(focused(&t));
    }
    assert_eq!(
        visited,
        [
            format!("{modal}/Text#m2"),
            format!("{modal}/Text#m1"),
            format!("{modal}/Text#m2"),
        ]
    );
    t.press(KeyCode::BackTab);
    assert_eq!(focused(&t), format!("{modal}/Text#m1"));

    // Outside it: focus stays and nothing there hears the click.
    let (x, y) = center(&t, "root/with_modal/Stack/Text#a");
    t.click(x, y);
    assert_eq!(focused(&t), format!("{modal}/Text#m1"));
    assert_eq!(take_log(), Vec::<String>::new());
    let (x, y) = center(&t, &format!("{modal}/Text#m2"));
    t.click(x, y);
    assert_eq!(focused(&t), format!("{modal}/Text#m2"));

    // Hidden, it traps nothing.
    shown().set(1);
    t.frame();
    let (x, y) = center(&t, "root/with_modal/Stack/Text#b");
    t.click(x, y);
    assert_eq!(focused(&t), "root/with_modal/Stack/Text#b");
    assert_eq!(take_log(), ["b clicked"]);
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), "root/with_modal/Stack/Text#a");
}

/// Items `a` and `b`, and a modal of `m1` and `m2`: unmounted while the
/// state is 0, shown at 1, hidden at 2.
fn dialog(cx: &mut Cx, _: &()) -> Element {
    let mode = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(mode)));
    let mut children = vec![item("a"), item("b")];
    if mode.get() != 0 {
        children.push(
            rows([item("m1"), item("m2")])
                .key("modal")
                .modal(true)
                .hidden(mode.get() == 2),
        );
    }
    rows(children)
}

#[test]
fn a_modal_takes_focus_when_it_opens_and_gives_it_back() {
    let mut t = TestApp::new(component(dialog, ())).size(10, 4);
    // a, not b: b is the sibling just before the modal, which a plain
    // hand-off would pick.
    let a = "root/dialog/Stack/Text#a";
    let m1 = "root/dialog/Stack/Stack#modal/Text#m1";
    let (x, y) = center(&t, a);
    t.click(x, y);

    let mut steps = Vec::new();
    // Mounted, Tab inside, unmounted, mounted, hidden, shown again.
    for mode in [1, 9, 0, 1, 2, 1] {
        if mode == 9 {
            t.press(KeyCode::Tab);
        } else {
            shown().set(mode);
            t.frame();
        }
        steps.push(focused(&t));
    }
    assert_eq!(
        steps,
        [m1, "root/dialog/Stack/Stack#modal/Text#m2", a, m1, a, m1]
    );
}

/// `a` with a modal over it while the state is 1. The modal has nothing
/// focusable, so it takes focus itself.
fn behind(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(open)));
    let mut children = vec![logs_keys("a", '?', item("a"))];
    if open.get() == 1 {
        children.push(logs_keys(
            "modal",
            '?',
            Element::from(Text::new("sure?")).key("modal").modal(true),
        ));
    }
    logs_keys("root", '?', rows(children))
}

#[test]
fn keys_never_reach_what_is_behind_an_open_modal() {
    let mut t = TestApp::new(component(behind, ())).size(10, 2);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('x'));
    assert_eq!(take_log(), ["a:x", "root:x"]);

    shown().set(1);
    t.frame();
    assert_eq!(focused(&t), "root/behind/Stack/Text#modal");
    t.press(KeyCode::Char('x'));
    assert_eq!(take_log(), ["modal:x"]);
    // Nothing to Tab to inside it, and nothing outside it is reached.
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), "root/behind/Stack/Text#modal");
    take_log();

    shown().set(0);
    t.frame();
    assert_eq!(focused(&t), "root/behind/Stack/Text#a");
    t.press(KeyCode::Char('x'));
    assert_eq!(take_log(), ["a:x", "root:x"]);
}

/// `a`, a modal holding `p1`, and inside it a second modal holding `q1`,
/// as many levels as the state says.
fn nested(cx: &mut Cx, _: &()) -> Element {
    let level = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(level)));
    let level = level.get();
    let mut children = vec![item("a")];
    if level >= 1 {
        let mut outer = vec![item("p1")];
        if level >= 2 {
            outer.push(rows([item("q1")]).key("inner").modal(true));
        }
        children.push(rows(outer).key("outer").modal(true));
    }
    rows(children)
}

#[test]
fn nested_modals_return_focus_in_order() {
    let mut t = TestApp::new(component(nested, ())).size(10, 4);
    t.press(KeyCode::Tab);
    let mut steps = vec![focused(&t)];
    for level in [1, 2, 1, 0] {
        shown().set(level);
        t.frame();
        steps.push(focused(&t));
    }
    assert_eq!(
        steps,
        [
            "root/nested/Stack/Text#a",
            "root/nested/Stack/Stack#outer/Text#p1",
            "root/nested/Stack/Stack#outer/Stack#inner/Text#q1",
            "root/nested/Stack/Stack#outer/Text#p1",
            "root/nested/Stack/Text#a",
        ]
    );
}

/// `x` and `y`, then side by side modals `A` holding `p` and `B` holding
/// `q`, as many as the state says.
fn siblings(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(open)));
    let open = open.get();
    let mut children = vec![item("x"), item("y")];
    if open >= 1 {
        children.push(rows([item("p")]).key("A").modal(true));
    }
    if open >= 2 {
        children.push(rows([item("q")]).key("B").modal(true));
    }
    rows(children)
}

#[test]
fn sibling_modals_closed_together_give_focus_back_to_before_the_first() {
    let mut t = TestApp::new(component(siblings, ())).size(10, 4);
    t.press(KeyCode::Tab);
    let mut steps = vec![focused(&t)];
    for open in [1, 2, 0] {
        shown().set(open);
        t.frame();
        steps.push(focused(&t));
    }
    assert_eq!(
        steps,
        [
            "root/siblings/Stack/Text#x",
            "root/siblings/Stack/Stack#A/Text#p",
            "root/siblings/Stack/Stack#B/Text#q",
            "root/siblings/Stack/Text#x",
        ]
    );
}

#[test]
fn on_click_hears_only_presses_and_on_mouse_hears_everything() {
    let root: Element = Stack::new()
        .child(
            Element::from(Text::new("here"))
                .on_click(|mouse| {
                    log(format!("click {:?}", mouse.kind));
                    Handled::No
                })
                .on_mouse(|mouse| {
                    log(format!("mouse {:?} x{}", mouse.kind, mouse.repeat));
                    Handled::No
                }),
        )
        .into();
    let root = root.on_mouse(|mouse| {
        log(format!("parent {:?}", mouse.kind));
        Handled::Yes
    });
    let mut kernel = Kernel::new();
    let view = kernel.add_view(
        root,
        Viewport {
            width: 10,
            height: 2,
        },
    );
    kernel.frame(view, &mut Buffer::empty(Rect::new(0, 0, 10, 2)));
    let mouse = |kind| Event::Mouse(MouseEvent::new(kind, 1, 1));
    kernel.events(
        view,
        [
            mouse(MouseKind::Down),
            mouse(MouseKind::Up),
            mouse(MouseKind::Drag),
            mouse(MouseKind::ScrollDown),
            mouse(MouseKind::ScrollDown),
            mouse(MouseKind::Move),
        ],
    );
    assert_eq!(
        take_log(),
        [
            "click Down",
            "mouse Down x1",
            "parent Down",
            "mouse Up x1",
            "parent Up",
            "mouse Drag x1",
            "parent Drag",
            "mouse ScrollDown x2",
            "parent ScrollDown",
            "mouse Move x1",
            "parent Move",
        ]
    );
}

/// Items `a`, a group of `b1` to `b3`, and `c`. Each bit of the state
/// that's clear unmounts one: a, b1, b2, b3, c from the low bit up.
fn list(cx: &mut Cx, _: &()) -> Element {
    let shown_bits = cx.use_state(|| 0b1_1111u8);
    SHOWN.with(|s| s.set(Some(shown_bits)));
    let bits = shown_bits.get();
    let on = |bit: u8| bits & (1 << bit) != 0;
    let group = ["b1", "b2", "b3"]
        .into_iter()
        .zip(1..)
        .filter(|(_, bit)| on(*bit))
        .map(|(name, _)| item(name));
    let mut top = Vec::new();
    if on(0) {
        top.push(item("a"));
    }
    top.push(rows(group).key("group"));
    if on(4) {
        top.push(item("c"));
    }
    rows(top)
}

#[test]
fn unmounting_the_focused_container_moves_focus_to_a_sibling() {
    let mut t = TestApp::new(component(list, ())).size(10, 5);
    let (x, y) = center(&t, "root/list/Stack/Stack#group/Text#b3");
    t.click(x, y);
    let mut steps = Vec::new();
    // b3, b2, b1, a, then c.
    for bits in [0b1_0111, 0b1_0011, 0b1_0001, 0b1_0000, 0] {
        shown().set(bits);
        t.frame();
        steps.push(focused(&t));
    }
    assert_eq!(
        steps,
        [
            // The previous sibling, not the first one.
            "root/list/Stack/Stack#group/Text#b2",
            "root/list/Stack/Stack#group/Text#b1",
            // None left in the group, so up a level: the group's
            // previous sibling.
            "root/list/Stack/Text#a",
            // No previous sibling with a focusable: the next one.
            "root/list/Stack/Text#c",
            // Nothing left to focus.
            "nothing",
        ]
    );
}

fn hides(cx: &mut Cx, _: &()) -> Element {
    let hidden = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(hidden)));
    rows([item("a"), item("b").hidden(hidden.get() == 1), item("c")])
}

#[test]
fn a_hidden_focused_container_hands_focus_over_and_gets_it_back() {
    let mut t = TestApp::new(component(hides, ())).size(10, 3);
    let b = "root/hides/Stack/Text#b";
    let (x, y) = center(&t, b);
    t.click(x, y);
    assert_eq!(focused(&t), b);

    shown().set(1);
    t.frame();
    assert_eq!(focused(&t), "root/hides/Stack/Text#a");
    shown().set(0);
    t.frame();
    assert_eq!(focused(&t), b, "shown again, it gets focus back");

    // Once the user moves focus, it stays where they put it.
    shown().set(1);
    t.frame();
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), "root/hides/Stack/Text#c");
    shown().set(0);
    t.frame();
    assert_eq!(focused(&t), "root/hides/Stack/Text#c");
}

#[test]
fn repeated_keys_coalesce_into_one_event_with_a_count() {
    let root = Element::from(Text::new("here"))
        .on_key(|key| {
            log(format!("{:?} x{}", key.code, key.repeat));
            Handled::Yes
        })
        .on_mouse(|mouse| {
            log(format!(
                "{:?} at {},{} x{}",
                mouse.kind, mouse.x, mouse.y, mouse.repeat
            ));
            Handled::Yes
        });
    let mut kernel = Kernel::new();
    let view = kernel.add_view(
        root,
        Viewport {
            width: 10,
            height: 2,
        },
    );
    let mut buf = Buffer::empty(Rect::new(0, 0, 10, 2));
    kernel.frame(view, &mut buf);

    let key = |code| Event::Key(KeyEvent::new(code, Mods::NONE));
    let scroll = |x, y| Event::Mouse(MouseEvent::new(MouseKind::ScrollDown, x, y));
    kernel.events(
        view,
        [
            key(KeyCode::Down),
            key(KeyCode::Down),
            key(KeyCode::Down),
            Event::Key(KeyEvent::new(KeyCode::Down, Mods::SHIFT)),
            key(KeyCode::Down),
            scroll(1, 1),
            scroll(1, 1),
            scroll(2, 1),
        ],
    );
    assert_eq!(
        take_log(),
        [
            "Down x3",
            "Down x1",
            "Down x1",
            "ScrollDown at 1,1 x2",
            "ScrollDown at 2,1 x1",
        ]
    );

    // One at a time, nothing merges.
    kernel.event(view, key(KeyCode::PageUp));
    kernel.event(view, key(KeyCode::PageUp));
    assert_eq!(take_log(), ["PageUp x1", "PageUp x1"]);
}

#[test]
fn typed_characters_are_never_merged() {
    let mut t = TestApp::new(Element::from(Text::new("here")).on_key(|key| {
        log(format!("{:?} x{}", key.code, key.repeat));
        Handled::Yes
    }))
    .size(6, 1);
    let view = t.view();
    let key = |code| Event::Key(KeyEvent::new(code, Mods::NONE));
    t.with(|kernel| {
        kernel.events(
            view,
            [
                key(KeyCode::Char('a')),
                key(KeyCode::Char('a')),
                key(KeyCode::Char('a')),
                key(KeyCode::Enter),
                key(KeyCode::Enter),
                key(KeyCode::Tab),
                key(KeyCode::Tab),
                key(KeyCode::BackTab),
                key(KeyCode::BackTab),
            ],
        );
    });
    assert_eq!(
        take_log(),
        [
            "Char('a') x1",
            "Char('a') x1",
            "Char('a') x1",
            "Enter x1",
            "Enter x1",
            "Tab x1",
            "Tab x1",
            "BackTab x1",
            "BackTab x1",
        ]
    );
}

#[test]
fn paste_reaches_the_focused_container_and_bubbles() {
    let mut t = TestApp::new(
        rows([
            item("a").on_paste(|text| {
                log(format!("a:{text}"));
                if text == "mine" {
                    Handled::Yes
                } else {
                    Handled::No
                }
            }),
            item("b"),
        ])
        .on_paste(|text| {
            log(format!("rows:{text}"));
            Handled::No
        }),
    )
    .size(10, 2);
    let view = t.view();
    t.press(KeyCode::Tab);
    t.with(|kernel| kernel.event(view, Event::Paste("mine".to_owned())));
    assert_eq!(take_log(), ["a:mine"]);
    t.with(|kernel| kernel.event(view, Event::Paste("other".to_owned())));
    assert_eq!(take_log(), ["a:other", "rows:other"]);
    // From b, a's handler isn't on the way up.
    t.press(KeyCode::Tab);
    t.with(|kernel| kernel.event(view, Event::Paste("x".to_owned())));
    assert_eq!(take_log(), ["rows:x"]);
}

/// A focusable line that hands out its focus handle.
fn hands_out_focus(cx: &mut Cx, _: &()) -> Element {
    FOCUS.with(|f| f.set(Some(cx.use_focus())));
    Text::new("hid").into()
}

/// `a`, whose `r` key asks for focus for a container in a Stack hidden
/// while the state is 1.
fn hidden_target(cx: &mut Cx, _: &()) -> Element {
    let hidden = cx.use_state(|| 1u8);
    SHOWN.with(|s| s.set(Some(hidden)));
    rows([
        item("a").on_key(|key| {
            if key.code == KeyCode::Char('r') {
                if let Some(focus) = FOCUS.with(Cell::get) {
                    focus.request();
                }
                Handled::Yes
            } else {
                Handled::No
            }
        }),
        Element::from(Stack::new().child(component(hands_out_focus, ()).focusable(true)))
            .hidden(hidden.get() == 1),
    ])
}

#[test]
fn a_request_for_a_hidden_container_is_dropped() {
    let mut t = TestApp::new(component(hidden_target, ())).size(10, 2);
    t.press(KeyCode::Tab);
    let a = "root/hidden_target/Stack/Text#a";
    assert_eq!(focused(&t), a);
    t.press(KeyCode::Char('r'));
    assert_eq!(focused(&t), a);

    // Shown later, it doesn't take focus it never had.
    shown().set(0);
    t.frame();
    assert_eq!(focused(&t), a);
}

/// `a`, and while the state is 1 a modal holding `m1` and a field that
/// asks for focus as it mounts.
fn autofocus(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(open)));
    let mut children = vec![item("a"), item("b")];
    if open.get() == 1 {
        children.push(
            rows([
                item("m1"),
                component(field, ("f", true)).key("f").focusable(true),
            ])
            .key("modal")
            .modal(true),
        );
    }
    rows(children)
}

#[test]
fn a_field_that_asks_for_focus_in_a_modal_gets_it_and_closing_gives_it_back() {
    let mut t = TestApp::new(component(autofocus, ())).size(10, 4);
    let a = "root/autofocus/Stack/Text#a";
    let (x, y) = center(&t, a);
    t.click(x, y);

    shown().set(1);
    t.frame();
    assert_eq!(focused(&t), "root/autofocus/Stack/Stack#modal/field#f");
    shown().set(0);
    t.frame();
    assert_eq!(focused(&t), a);
}

#[test]
fn a_click_outside_every_focusable_keeps_focus() {
    let mut t = TestApp::new(
        rows([
            item("a"),
            Element::from(Text::new("plain")).on_click(|_| {
                log("plain");
                Handled::No
            }),
            item("b"),
        ])
        .on_click(|_| {
            log("rows");
            Handled::Yes
        }),
    )
    .size(10, 5);
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), "root/Stack/Text#a");

    let (x, y) = center(&t, "root/Stack/Text");
    t.click(x, y);
    assert_eq!(focused(&t), "root/Stack/Text#a");
    assert_eq!(take_log(), ["plain", "rows"]);

    // Below every row: the rows container is still under the pointer.
    t.click(3, 4);
    assert_eq!(focused(&t), "root/Stack/Text#a");
    assert_eq!(take_log(), ["rows"]);
}

/// Shows `[name]` while it has focus. `wants` asks for focus on mount.
fn field(cx: &mut Cx, props: &(&'static str, bool)) -> Element {
    let (name, wants) = *props;
    let focus = cx.use_focus();
    let holds = cx.use_focus_holds();
    let first = cx.use_state(|| true);
    if wants && first.get() {
        first.set(false);
        focus.request();
    }
    let text = if holds {
        format!("[{name}]")
    } else {
        name.to_owned()
    };
    Text::new(text).into()
}

#[test]
fn use_focus_says_who_has_focus_and_asks_for_it() {
    let mut t = TestApp::new(rows([
        component(field, ("a", false)).key("a").focusable(true),
        component(field, ("b", true)).key("b").focusable(true),
    ]))
    .size(10, 2);
    assert_eq!(focused(&t), "root/Stack/field#b");
    assert_eq!(t.screen(), "a\n[b]");

    t.press(KeyCode::Tab);
    assert_eq!(t.screen(), "[a]\nb");
}

#[test]
fn a_request_focuses_the_first_focusable_inside() {
    let t = TestApp::new(rows([item("a"), component(asks, ()).key("asks")])).size(10, 3);
    assert_eq!(focused(&t), "root/Stack/asks#asks/Stack/Text#y");
    assert_eq!(t.screen(), "a\n*\ny");
}

/// Asks for focus once. It isn't focusable itself, the second line is.
fn asks(cx: &mut Cx, _: &()) -> Element {
    let focus = cx.use_focus();
    let holds = cx.use_focus_holds();
    let first = cx.use_state(|| true);
    if first.get() {
        first.set(false);
        focus.request();
    }
    rows([Text::new(if holds { "*" } else { "-" }).into(), item("y")])
}

#[test]
fn typed_text_and_scrolls_reach_the_callbacks() {
    let mut t = TestApp::new(
        Element::from(Text::new("here"))
            .on_key(|key| {
                if let KeyCode::Char(c) = key.code {
                    log(format!("{c} x{}", key.repeat));
                }
                Handled::Yes
            })
            .on_mouse(|mouse| {
                log(format!("{:?} at {},{}", mouse.kind, mouse.x, mouse.y));
                Handled::Yes
            }),
    )
    .size(6, 2);
    t.type_text("hii");
    t.scroll(1, 1, true);
    t.scroll(2, 0, false);
    assert_eq!(
        take_log(),
        [
            "h x1",
            "i x1",
            "i x1",
            "ScrollDown at 1,1",
            "ScrollUp at 2,0"
        ]
    );
}

/// `b` first, then `a` and `c`. At 1 `b` hides, at 2 it moves last and
/// hides, at 3 it shows last.
fn comes_and_goes(cx: &mut Cx, _: &()) -> Element {
    let mode = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(mode)));
    let b = item("b").hidden(matches!(mode.get(), 1 | 2));
    if mode.get() < 2 {
        rows([b, item("a"), item("c")])
    } else {
        rows([item("a"), item("c"), b])
    }
}

#[test]
fn focus_that_came_back_goes_back_where_it_was_when_it_hides_again() {
    let mut t = TestApp::new(component(comes_and_goes, ()));
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/comes_and_goes/Stack/Text#b")
    );
    // Handed on to `a`, the next one, and `b` waits to get it back.
    for mode in [1, 2, 3] {
        shown().set(mode);
        t.frame();
    }
    assert_eq!(
        t.focused().as_deref(),
        Some("root/comes_and_goes/Stack/Text#b")
    );
    // Hidden again it gives focus back to `a`, not to `c` before it.
    shown().set(2);
    t.frame();
    assert_eq!(
        t.focused().as_deref(),
        Some("root/comes_and_goes/Stack/Text#a")
    );
}

thread_local! {
    static MODE: Cell<Option<State<u8>>> = const { Cell::new(None) };
}

fn mode() -> State<u8> {
    MODE.with(Cell::get).unwrap_or_else(|| panic!("rendered"))
}

/// Two modals in a Stack, both over the whole area. `over` is the later
/// child, so it's drawn on top. It opens first (mode 1), `under` opens
/// second (mode 2). At mode 3 `over` closes.
fn two_modals(cx: &mut Cx, _: &()) -> Element {
    let m = cx.use_state(|| 0u8);
    MODE.with(|s| s.set(Some(m)));
    let mut stack = Stack::new().child(item("base"));
    if m.get() >= 2 {
        stack = stack.child(logs_keys("under", '\0', item("u").modal(true)));
    }
    if m.get() == 1 || m.get() == 2 {
        stack = stack.child(logs_keys("over", '\0', item("o").modal(true)));
    }
    stack.into()
}

#[test]
fn keys_go_to_the_modal_drawn_on_top() {
    take_log();
    let mut t = TestApp::new(component(two_modals, ())).size(1, 1);
    mode().set(1);
    t.frame();
    assert_eq!(focused(&t), "root/two_modals/Stack/Text#o");
    mode().set(2);
    t.frame();
    // `over` is still drawn over `under`.
    assert_eq!(t.screen(), "o");
    assert_eq!(focused(&t), "root/two_modals/Stack/Text#o");
    t.press(KeyCode::Char('x'));
    assert_eq!(take_log(), ["over:x"]);
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), "root/two_modals/Stack/Text#o");
}

#[test]
fn a_click_on_the_modal_drawn_on_top_is_heard() {
    let mut t = TestApp::new(component(two_modals, ())).size(1, 1);
    mode().set(1);
    t.frame();
    mode().set(2);
    t.frame();
    assert_eq!(t.screen(), "o");
    t.click(0, 0);
    assert_eq!(focused(&t), "root/two_modals/Stack/Text#o");
}

#[test]
fn closing_the_modal_on_top_gives_focus_to_the_one_below() {
    let mut t = TestApp::new(component(two_modals, ())).size(1, 1);
    mode().set(1);
    t.frame();
    mode().set(2);
    t.frame();
    // `over` closes, `under` stays open, so focus can't go back to
    // `base` behind it.
    mode().set(3);
    t.frame();
    assert_eq!(focused(&t), "root/two_modals/Stack/Text#u");
}

/// `outer` holds `a1` and the modal `inner`. `inner` opens at mode 1,
/// `outer` turns modal too at mode 2.
fn inner_first(cx: &mut Cx, _: &()) -> Element {
    let m = cx.use_state(|| 0u8);
    MODE.with(|s| s.set(Some(m)));
    let inner = rows([item("b1")])
        .key("inner")
        .modal(true)
        .hidden(m.get() == 0);
    rows([item("a1"), inner]).key("outer").modal(m.get() >= 2)
}

#[test]
fn an_open_modal_keeps_focus_when_a_modal_round_it_opens() {
    let mut t = TestApp::new(component(inner_first, ())).size(4, 2);
    mode().set(1);
    t.frame();
    let b1 = "root/inner_first/Stack#outer/Stack#inner/Text#b1";
    assert_eq!(focused(&t), b1);
    mode().set(2);
    t.frame();
    // `inner` is still open and shown, so focus stays in it.
    assert_eq!(focused(&t), b1);
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), b1);
}

#[test]
fn tab_in_a_modal_with_nothing_to_focus_shows_it() {
    let mut page = Stack::new();
    for i in 0..5 {
        page = page.child(Text::new(format!("line {i}")));
    }
    let page = page.child(Element::from(Stack::new().child(Text::new("modal"))).modal(true));
    let t = TestApp::new(Element::from(page).scroll(i3tui_kernel::Scroll::Vertical)).size(10, 8);
    assert!(t.screen().contains("modal"));
    // A short screen keeps the scroll where it was, the modal out of view.
    let mut t = t.size(10, 2);
    assert!(!t.screen().contains("modal"));
    t.press(KeyCode::Tab);
    assert!(t.screen().contains("modal"), "{}", t.screen());
}

thread_local! {
    static X_HIDDEN: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

/// The first child on the top line, the second under it.
struct TopLine;

impl Layout for TopLine {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(area.x, area.y, area.width, 1));
        out.push(Rect::new(
            area.x,
            area.y + 1,
            area.width,
            area.height.saturating_sub(1),
        ));
    }
}

/// `other` on top, under it a scroll of twenty lines with `x` on the
/// third, hidden while the state says.
fn x_in_a_scroll(cx: &mut Cx, _: &()) -> Element {
    let hidden = cx.use_state(|| false);
    X_HIDDEN.with(|h| h.set(Some(hidden)));
    let mut lines = Stack::new();
    for i in 0..20u64 {
        lines = lines.child(if i == 2 {
            item("x").hidden(hidden.get())
        } else {
            Element::from(Text::new(format!("line {i}"))).key(i)
        });
    }
    let scroll = Element::from(lines).scroll(i3tui_kernel::Scroll::Vertical);
    Element::from(Stack::new().child(item("other")).child(scroll)).layout(TopLine)
}

fn hide_x(hidden: bool) {
    X_HIDDEN
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the component rendered"))
        .set(hidden);
}

const X: &str = "root/x_in_a_scroll/Stack/Stack/Text#x";

#[test]
fn focus_given_back_to_what_was_in_view_when_it_hid_is_scrolled_to() {
    let mut t = TestApp::new(component(x_in_a_scroll, ())).size(10, 4);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), X);
    hide_x(true);
    t.frame();
    assert_ne!(focused(&t), X);
    // Scrolled away while it's hidden.
    for _ in 0..10 {
        t.scroll(1, 2, true);
    }
    hide_x(false);
    t.frame();
    assert_eq!(focused(&t), X);
    assert!(t.screen().lines().any(|line| line == "x"), "{}", t.screen());
}

#[test]
fn focus_given_back_to_what_was_out_of_view_when_it_hid_isnt_scrolled_to() {
    let mut t = TestApp::new(component(x_in_a_scroll, ())).size(10, 4);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), X);
    // Scrolled away from it on purpose, then it hides and shows.
    for _ in 0..10 {
        t.scroll(1, 2, true);
    }
    let away = t.screen();
    hide_x(true);
    t.frame();
    hide_x(false);
    t.frame();
    assert_eq!(focused(&t), X);
    assert_eq!(t.screen(), away);
}

#[test]
fn a_scroll_to_focus_given_back_goes_back_when_it_hides_again() {
    let mut t = TestApp::new(component(x_in_a_scroll, ())).size(10, 4);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), X);
    hide_x(true);
    t.frame();
    for _ in 0..10 {
        t.scroll(1, 2, true);
    }
    let away = t.screen();
    // Given back, x is scrolled to. Hidden again, focus goes back where
    // it was and so does that scroll, as a width crossed and crossed back
    // would do.
    hide_x(false);
    t.frame();
    assert_eq!(focused(&t), X);
    assert_ne!(t.screen(), away);
    hide_x(true);
    t.frame();
    assert_ne!(focused(&t), X);
    assert_eq!(t.screen(), away);
}

/// A scroll of lines with `x` on the second. While `x` is hidden a
/// focusable `new` shows on the ninth, below the view.
fn x_and_new_in_a_scroll(cx: &mut Cx, _: &()) -> Element {
    let hidden = cx.use_state(|| false);
    X_HIDDEN.with(|h| h.set(Some(hidden)));
    let mut lines = Stack::new();
    for i in 0..12u64 {
        lines = lines.child(match i {
            1 => item("x").hidden(hidden.get()),
            8 if hidden.get() => item("new"),
            _ => Element::from(Text::new(format!("line {i}"))).key(i),
        });
    }
    Element::from(lines).scroll(i3tui_kernel::Scroll::Vertical)
}

#[test]
fn a_scroll_to_focus_handed_to_a_new_row_goes_back_when_focus_does() {
    let mut t = TestApp::new(component(x_and_new_in_a_scroll, ())).size(10, 4);
    t.press(KeyCode::Tab);
    let x = "root/x_and_new_in_a_scroll/Stack/Text#x";
    assert_eq!(focused(&t), x);
    let before = t.screen();
    // Focus goes to the new row, mounted as x hid, and it's scrolled to.
    hide_x(true);
    t.frame();
    assert_eq!(focused(&t), "root/x_and_new_in_a_scroll/Stack/Text#new");
    assert!(
        t.screen().lines().any(|line| line == "new"),
        "{}",
        t.screen()
    );
    // Focus goes back to x, and the scroll goes back where it was.
    hide_x(false);
    t.frame();
    assert_eq!(focused(&t), x);
    assert_eq!(t.screen(), before);
}

/// `a`, where `o` opens a modal holding `m1`.
fn opener(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| 0u8);
    SHOWN.with(|s| s.set(Some(open)));
    let a = item("a").on_key(move |key| {
        if let KeyCode::Char(c) = key.code {
            log(format!("a:{c}"));
        }
        if key.code == KeyCode::Char('o') {
            open.set(1);
            return Handled::Yes;
        }
        Handled::No
    });
    let mut children = vec![a];
    if open.get() == 1 {
        children.push(
            rows([logs_keys("m1", '?', item("m1"))])
                .key("modal")
                .modal(true),
        );
    }
    logs_keys("root", '?', rows(children))
}

/// Keys read in one batch, before a frame: the one after the key that
/// opened a modal goes into the modal, as it would a frame later.
#[test]
fn a_key_right_after_one_that_opens_a_modal_goes_into_it() {
    let mut t = TestApp::new(component(opener, ())).size(10, 3);
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), "root/opener/Stack/Text#a");
    take_log();
    t.type_text("ox");
    assert_eq!(focused(&t), "root/opener/Stack/Stack#modal/Text#m1");
    assert_eq!(take_log(), ["a:o", "m1:x"]);
}

thread_local! {
    static PANES: RefCell<Vec<(&'static str, Focus)>> = const { RefCell::new(Vec::new()) };
    static HIDE_RIGHT: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

/// The focus of pane `name`, as its last render had it.
fn pane_focus(name: &str) -> Focus {
    PANES
        .with(|panes| {
            panes
                .borrow()
                .iter()
                .find(|(at, _)| *at == name)
                .map(|(_, focus)| *focus)
        })
        .unwrap_or_else(|| panic!("pane {name} rendered"))
}

/// A pane of two focusable lines, `{name}1` and `{name}2`. It keeps its
/// focus where the test can ask for it.
fn pane(cx: &mut Cx, name: &&'static str) -> Element {
    let focus = cx.use_focus();
    PANES.with(|panes| {
        let mut panes = panes.borrow_mut();
        panes.retain(|(at, _)| at != name);
        panes.push((name, focus));
    });
    rows([item(&format!("{name}1")), item(&format!("{name}2"))])
}

/// Panes `left` and `right`, each a focus scope. `right` hides while
/// the state is true.
fn two_panes(cx: &mut Cx, _: &()) -> Element {
    let hide = cx.use_state(|| false);
    HIDE_RIGHT.with(|slot| slot.set(Some(hide)));
    rows([
        item("top"),
        component(pane, "left").key("left").focus_scope(),
        component(pane, "right")
            .key("right")
            .focus_scope()
            .hidden(hide.get()),
    ])
}

fn hide_right(hide: bool) {
    HIDE_RIGHT
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the panes rendered"))
        .set(hide);
}

#[test]
fn a_request_on_a_scope_goes_back_to_where_focus_last_was_in_it() {
    let mut t = TestApp::new(component(two_panes, ())).size(10, 5);
    // Never focused: a request goes to its first focusable.
    pane_focus("right").request();
    t.frame();
    assert_eq!(
        focused(&t),
        "root/two_panes/Stack/pane#right/Stack/Text#right1"
    );
    t.press(KeyCode::Tab);
    assert_eq!(
        focused(&t),
        "root/two_panes/Stack/pane#right/Stack/Text#right2"
    );

    pane_focus("left").request();
    t.frame();
    assert_eq!(
        focused(&t),
        "root/two_panes/Stack/pane#left/Stack/Text#left1"
    );
    pane_focus("right").request();
    t.frame();
    assert_eq!(
        focused(&t),
        "root/two_panes/Stack/pane#right/Stack/Text#right2",
        "back where it was"
    );
}

#[test]
fn a_scope_hidden_and_shown_again_still_remembers() {
    let mut t = TestApp::new(component(two_panes, ())).size(10, 5);
    pane_focus("right").request();
    t.frame();
    t.press(KeyCode::Tab);
    assert_eq!(
        focused(&t),
        "root/two_panes/Stack/pane#right/Stack/Text#right2"
    );

    // Hidden, it hands focus on as anything does.
    hide_right(true);
    t.frame();
    assert_eq!(
        focused(&t),
        "root/two_panes/Stack/pane#left/Stack/Text#left2"
    );
    // Moved by you, focus doesn't come back by itself when it shows.
    let (x, y) = center(&t, "root/two_panes/Stack/Text#top");
    t.click(x, y);
    hide_right(false);
    t.frame();
    assert_eq!(focused(&t), "root/two_panes/Stack/Text#top");
    // A request goes back where it was.
    pane_focus("right").request();
    t.frame();
    assert_eq!(
        focused(&t),
        "root/two_panes/Stack/pane#right/Stack/Text#right2"
    );
}

#[test]
fn a_scope_whose_remembered_container_went_falls_back_to_its_first() {
    let mut t = TestApp::new(component(two_panes, ())).size(10, 5);
    pane_focus("right").request();
    t.frame();
    t.press(KeyCode::Tab);
    // Focused itself, a scope remembers nothing under it.
    let (x, y) = center(&t, "root/two_panes/Stack/Text#top");
    t.click(x, y);
    hide_right(true);
    t.frame();
    hide_right(false);
    t.frame();
    pane_focus("right").request();
    t.frame();
    assert_eq!(
        focused(&t),
        "root/two_panes/Stack/pane#right/Stack/Text#right2"
    );
}

/// Logs the keys its capture hears and takes `takes`.
fn captures(name: &'static str, takes: char, element: Element) -> Element {
    element.on_key_capture(move |key| {
        let code = match key.code {
            KeyCode::Char(c) => c.to_string(),
            KeyCode::Tab => "Tab".to_owned(),
            _ => return Handled::No,
        };
        log(format!("{name} captured {code}"));
        if key.code == KeyCode::Char(takes) || (takes == '\t' && key.code == KeyCode::Tab) {
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[test]
fn a_capture_hears_keys_from_the_root_down_before_the_focused_container() {
    // The focused line takes every key, as a terminal or an input would.
    let greedy = item("input").on_key(|key| {
        if let KeyCode::Char(c) = key.code {
            log(format!("input:{c}"));
        }
        Handled::Yes
    });
    let root = captures(
        "outer",
        'w',
        Stack::new()
            .child(captures("inner", 'v', rows([greedy, item("next")])))
            .into(),
    );
    let mut t = TestApp::new(root).size(10, 2);
    t.press(KeyCode::Tab);
    take_log();

    t.press(KeyCode::Char('a'));
    assert_eq!(
        take_log(),
        ["outer captured a", "inner captured a", "input:a"]
    );
    t.press(KeyCode::Char('v'));
    assert_eq!(take_log(), ["outer captured v", "inner captured v"]);
    t.press(KeyCode::Char('w'));
    assert_eq!(take_log(), ["outer captured w"], "never reaches the input");
}

#[test]
fn a_captured_tab_moves_no_focus() {
    let root = captures("outer", '\t', rows([item("a"), item("b")]));
    let mut t = TestApp::new(root).size(10, 2);
    t.press(KeyCode::Tab);
    assert_eq!(focused(&t), "nothing");
    assert_eq!(take_log(), ["outer captured Tab"]);
}

/// A capture on the root, over a line and a modal that's open while the
/// state is 1.
fn capture_behind(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| 1u8);
    SHOWN.with(|slot| slot.set(Some(open)));
    captures(
        "behind",
        'w',
        rows([
            item("a"),
            captures("modal", 'm', rows([item("m1")]))
                .key("dialog")
                .modal(true)
                .hidden(open.get() != 1),
        ]),
    )
}

#[test]
fn nothing_behind_an_open_modal_captures_keys() {
    let mut t = TestApp::new(component(capture_behind, ())).size(10, 3);
    take_log();
    t.press(KeyCode::Char('w'));
    assert_eq!(take_log(), ["modal captured w"]);
    shown().set(0);
    t.frame();
    t.press(KeyCode::Char('w'));
    assert_eq!(take_log(), ["behind captured w"]);
}

/// What a closed modal or panel renders: a component with nothing in it.
fn closed(_: &mut Cx, _: &()) -> Element {
    Element::from(Stack::new()).hidden(true)
}

#[test]
fn a_click_goes_through_a_later_sibling_that_draws_nothing() {
    let under = || {
        Element::from(Text::new("under")).on_click(|_| {
            log("under");
            Handled::Yes
        })
    };
    // Closed things on top, an empty stack among them: the click is the
    // page's.
    let mut t = TestApp::new(
        Stack::new()
            .child(under())
            .child(component(closed, ()))
            .child(Stack::new())
            .into(),
    )
    .size(10, 2);
    t.click(1, 0);
    assert_eq!(take_log(), ["under"]);

    // A sibling on top that draws takes it.
    let mut t =
        TestApp::new(Stack::new().child(under()).child(Text::new("over")).into()).size(10, 2);
    t.click(1, 0);
    assert_eq!(take_log(), Vec::<String>::new());

    // So does one that only listens.
    let mut t = TestApp::new(
        Stack::new()
            .child(under())
            .child(Element::from(Stack::new()).on_click(|_| {
                log("over");
                Handled::Yes
            }))
            .into(),
    )
    .size(10, 2);
    t.click(1, 0);
    assert_eq!(take_log(), ["over"]);
}

/// Logs the keys nothing else took and takes `takes`.
fn unhandled(name: &'static str, takes: char, element: Element) -> Element {
    element.on_key_unhandled(move |key| {
        let KeyCode::Char(c) = key.code else {
            return Handled::No;
        };
        log(format!("{name} unhandled {c}"));
        if c == takes {
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[test]
fn a_key_nothing_took_goes_to_the_unhandled_listeners_in_tree_order() {
    // The bar is beside what has focus, not above it, so only an
    // unhandled listener hears it.
    let page = logs_keys("page", 'p', item("page"));
    let root = rows([
        page,
        unhandled("first", ':', item("first").focusable(false)),
        unhandled("second", '/', item("second").focusable(false)),
    ]);
    let mut t = TestApp::new(root).size(10, 3);
    t.press(KeyCode::Tab);
    take_log();

    t.press(KeyCode::Char('p'));
    assert_eq!(take_log(), ["page:p"], "the focused one took it");
    t.press(KeyCode::Char(':'));
    assert_eq!(take_log(), ["page::", "first unhandled :"]);
    t.press(KeyCode::Char('/'));
    assert_eq!(
        take_log(),
        ["page:/", "first unhandled /", "second unhandled /"]
    );
}

#[test]
fn a_focused_input_keeps_the_characters_it_types() {
    let greedy = item("input").on_key(|key| {
        if let KeyCode::Char(c) = key.code {
            log(format!("input:{c}"));
        }
        Handled::Yes
    });
    let root = rows([greedy, unhandled("bar", ':', item("bar").focusable(false))]);
    let mut t = TestApp::new(root).size(10, 2);
    t.press(KeyCode::Tab);
    take_log();
    t.press(KeyCode::Char(':'));
    assert_eq!(take_log(), ["input::"]);
}

#[test]
fn a_hidden_listener_hears_nothing() {
    let root = rows([
        item("page"),
        unhandled("bar", ':', item("bar").focusable(false)).hidden(true),
    ]);
    let mut t = TestApp::new(root).size(10, 2);
    t.press(KeyCode::Tab);
    take_log();
    t.press(KeyCode::Char(':'));
    assert_eq!(take_log(), Vec::<String>::new());
}

/// An unhandled listener beside a modal that's open while the state is 1.
fn unhandled_behind(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| 1u8);
    SHOWN.with(|slot| slot.set(Some(open)));
    rows([
        unhandled("bar", ':', item("bar").focusable(false)),
        rows([item("m1")])
            .key("dialog")
            .modal(true)
            .hidden(open.get() != 1),
    ])
}

#[test]
fn nothing_behind_an_open_modal_hears_unhandled_keys() {
    let mut t = TestApp::new(component(unhandled_behind, ())).size(10, 3);
    take_log();
    t.press(KeyCode::Char(':'));
    assert_eq!(take_log(), Vec::<String>::new());
    shown().set(0);
    t.frame();
    t.press(KeyCode::Char(':'));
    assert_eq!(take_log(), ["bar unhandled :"]);
}

/// A modal whose content renders only once an effect has run.
fn late(cx: &mut Cx, _: &()) -> Element {
    let ready = cx.use_state(|| false);
    cx.use_effect((), move |()| ready.set(true));
    if ready.get() {
        rows(vec![item("m1"), item("m2")])
    } else {
        Text::new("wait").into()
    }
}

#[test]
fn a_modal_whose_content_comes_late_hands_it_the_focus() {
    fn root(_: &mut Cx, _: &()) -> Element {
        rows(vec![
            item("a"),
            Element::from(Stack::new().child(component(late, ())))
                .key("modal")
                .modal(true),
        ])
    }
    let mut t = TestApp::new(component(root, ())).size(10, 4);
    t.frame();
    t.frame();
    assert!(focused(&t).ends_with("Text#m1"), "{}", focused(&t));
    // Only the first time: moved on, it stays there.
    t.press(KeyCode::Tab);
    t.frame();
    assert!(focused(&t).ends_with("Text#m2"), "{}", focused(&t));
}
