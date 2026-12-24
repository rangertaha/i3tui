//! `.` does the last action again, and marks: `m` and a letter, `'` and
//! the letter.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Component, Cx, Element, Handled, KeyAction, KeyCode, KeyMode, Keymap, Mods, Stack, Text,
    component, element,
};

type Log = Rc<RefCell<Vec<String>>>;

fn cell(name: &str) -> Element {
    Element::from(Text::new(name)).focusable(true).key(name)
}

/// A container that takes `keys` and logs each with its name.
fn takes(name: &'static str, keys: &'static str, log: &Log) -> Element {
    let log = Rc::clone(log);
    cell(name).on_key(move |key| {
        let KeyCode::Char(c) = key.code else {
            return Handled::No;
        };
        if !keys.chars().any(|k| k == c) {
            return Handled::No;
        }
        log.borrow_mut().push(format!("{name}:{c}{}", key.repeat));
        Handled::Yes
    })
}

fn app(root: impl Into<Element>) -> TestApp {
    let mut t = TestApp::new(root.into()).size(20, 6);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    t
}

fn at(t: &TestApp) -> String {
    let path = t.focused().unwrap_or_default();
    path.rsplit('#').next().unwrap_or_default().to_owned()
}

fn keys(t: &mut TestApp, keys: &str) {
    for c in keys.chars() {
        t.press(KeyCode::Char(c));
        t.frame();
    }
}

fn drain(log: &Log) -> Vec<String> {
    std::mem::take(&mut log.borrow_mut())
}

#[test]
fn dot_does_the_last_action_again_and_moves_are_none() {
    let log = Log::default();
    let mut t = app(Stack::new().child(takes("a", "djknyu", &log)));
    keys(&mut t, ".");
    assert_eq!(drain(&log), [""; 0], "nothing done yet");
    keys(&mut t, "djkn.");
    assert_eq!(drain(&log), ["a:d1", "a:j1", "a:k1", "a:n1", "a:d1"]);
    // A copy and an undo aren't done again, as in Neovim.
    keys(&mut t, "yu.");
    assert_eq!(drain(&log), ["a:y1", "a:u1", "a:d1"]);
}

#[test]
fn a_key_nothing_took_is_no_action() {
    let log = Log::default();
    let mut t = app(Stack::new().child(takes("a", "d", &log)));
    keys(&mut t, "dx.");
    assert_eq!(drain(&log), ["a:d1", "a:d1"]);
}

#[test]
fn dot_acts_where_the_focus_is_now() {
    let log = Log::default();
    let root = Stack::new()
        .child(takes("a", "d", &log))
        .child(takes("b", "d", &log));
    let mut t = app(root);
    keys(&mut t, "d");
    t.press(KeyCode::Tab);
    keys(&mut t, ".");
    assert_eq!(drain(&log), ["a:d1", "b:d1"]);
}

#[test]
fn a_count_before_dot_does_it_that_many_times() {
    let log = Log::default();
    let mut t = app(Stack::new().child(takes("a", "d", &log)));
    keys(&mut t, "d3.");
    assert_eq!(drain(&log), ["a:d1", "a:d1", "a:d1", "a:d1"]);
    // Without one it's done as it was, its count too.
    keys(&mut t, "4d.");
    assert_eq!(drain(&log), ["a:d4", "a:d4"]);
    keys(&mut t, "2.");
    assert_eq!(drain(&log), ["a:d1", "a:d1"], "in place of its own");
}

#[test]
fn a_key_held_down_is_one_action() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    let mut t = app(Stack::new().child(cell("a").on_key(move |key| {
        if key.code == KeyCode::Delete {
            log.borrow_mut().push(key.repeat);
            return Handled::Yes;
        }
        Handled::No
    })));
    let view = t.view();
    let held = || i3tui_kernel::Event::Key(KeyCode::Delete.into());
    t.with(|k| k.events(view, [held(), held(), held()]));
    keys(&mut t, ".");
    assert_eq!(*heard.borrow(), [3, 1]);
}

/// Names its keys, `d d` and `g x` two of them, `b` an action and `t` a
/// move against what they are elsewhere. Logs what it does.
struct Rows;

const ROWS: &[KeyAction] = &[
    KeyAction::new("delete", &["d d"], "delete the row"),
    KeyAction::new("outside", &["g x"], "open it outside"),
    KeyAction::new("first", &["g g"], "the first row"),
    KeyAction::new("buy", &["b"], "buy").acts(),
    KeyAction::new("today", &["t"], "today").moves(),
    KeyAction::new("share", &["s"], "share"),
    KeyAction::new("count", &["1-9"], "a count before a move"),
];

#[derive(Clone)]
struct RowsProps(Log);

impl PartialEq for RowsProps {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Component for Rows {
    type Props = RowsProps;
    const KEYS: &'static [KeyAction] = ROWS;

    fn render(&self, cx: &mut Cx, props: &RowsProps) -> Element {
        let lead = cx.use_ref(|| None::<char>);
        let log = Rc::clone(&props.0);
        cell("rows").on_key(move |key| {
            let KeyCode::Char(c) = key.code else {
                return Handled::No;
            };
            let begun = lead.borrow_mut().take();
            let did = match (begun, c) {
                (Some(lead), c) => format!("{lead}{c}"),
                (None, 'd' | 'g') => {
                    *lead.borrow_mut() = Some(c);
                    return Handled::Yes;
                }
                (None, 'b' | 't' | 's') => c.to_string(),
                (None, '0'..='9') => return Handled::Yes,
                _ => return Handled::No,
            };
            log.borrow_mut().push(did);
            Handled::Yes
        })
    }
}

fn rows(log: &Log) -> Element {
    element(Rows, RowsProps(Rc::clone(log)))
}

#[test]
fn a_sequence_is_done_again_whole() {
    let log = Log::default();
    let mut t = app(Stack::new().child(rows(&log)));
    keys(&mut t, "ddgg.");
    assert_eq!(drain(&log), ["dd", "gg", "dd"]);
    keys(&mut t, "gx.");
    assert_eq!(drain(&log), ["gx", "gx"]);
    // One broken off is no action, its second key neither.
    keys(&mut t, "dq.");
    assert_eq!(drain(&log), ["dq", "gx"]);
}

#[test]
fn a_component_says_what_acts_and_what_moves() {
    let log = Log::default();
    let mut t = app(Stack::new().child(rows(&log)));
    keys(&mut t, "bt.");
    assert_eq!(drain(&log), ["b", "t", "b"]);
}

#[test]
fn a_count_a_component_keeps_for_itself_counts_for_dot() {
    let log = Log::default();
    let mut t = app(Stack::new().child(rows(&log)));
    keys(&mut t, "s3.");
    assert_eq!(drain(&log), ["s"; 4]);
    keys(&mut t, "3t.");
    assert_eq!(drain(&log), ["t", "s"], "used up by the key after it");
}

#[test]
fn a_remapped_action_is_done_again() -> Result<(), i3tui_kernel::BadKey> {
    let log = Log::default();
    let mut t = app(Stack::new().child(rows(&log)));
    let mut map = Keymap::new();
    // On `j`, a move's key: what it does tells, not the key pressed.
    map.kind("Rows", "share", ["j"])?;
    t.with(|k| k.set_keymap(map));
    keys(&mut t, "j.");
    assert_eq!(drain(&log), ["s", "s"]);
    Ok(())
}

#[test]
fn dot_goes_only_to_the_kind_that_took_the_action() {
    let log = Log::default();
    let root = Stack::new()
        .child(rows(&log))
        .child(takes("other", "s", &log));
    let mut t = app(root);
    keys(&mut t, "s");
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(at(&t), "other");
    keys(&mut t, ".");
    assert_eq!(drain(&log), ["s"], "its `s` may do something else");
}

/// Deletes on `d`, after asking in a modal that `y` answers.
fn asks(cx: &mut Cx, log: &Log) -> Element {
    let open = cx.use_state(|| false);
    let (asked, yes) = (Rc::clone(log), Rc::clone(log));
    let list = cell("list").on_key(move |key| {
        if key.code != KeyCode::Char('d') {
            return Handled::No;
        }
        asked.borrow_mut().push("ask".to_owned());
        open.set(true);
        Handled::Yes
    });
    let dialog = cell("dialog").on_key(move |key| {
        if matches!(key.code, KeyCode::Char('x') | KeyCode::Enter) {
            yes.borrow_mut().push("deleted".to_owned());
            open.set(false);
            return Handled::Yes;
        }
        Handled::No
    });
    let mut root = Stack::new().child(list);
    if open.get() {
        root = root.child(Element::from(Stack::new().child(dialog)).modal(true));
    }
    root.into()
}

#[test]
fn an_action_that_asks_asks_again() {
    let log = Log::default();
    let mut t = app(Stack::new().child(component(asks, Rc::clone(&log))));
    keys(&mut t, "d");
    assert_eq!(at(&t), "dialog");
    keys(&mut t, "x");
    assert_eq!(drain(&log), ["ask", "deleted"]);
    keys(&mut t, ".");
    assert_eq!(drain(&log), ["ask"]);
    // It never answers.
    keys(&mut t, "..");
    assert_eq!(drain(&log), [""; 0]);
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(drain(&log), ["deleted"]);
    // A count stops at the first that asks.
    keys(&mut t, "3.");
    assert_eq!(drain(&log), ["ask"]);
}

#[test]
fn dot_and_marks_are_typed_in_a_text_field() {
    let log = Log::default();
    let typed = Log::default();
    let into = Rc::clone(&typed);
    let field = cell("field").typing(true).on_key(move |key| {
        // It leaves `m` alone, a field for numbers.
        match key.code {
            KeyCode::Char('m') | KeyCode::Tab => Handled::No,
            KeyCode::Char(c) => {
                into.borrow_mut().push(c.to_string());
                Handled::Yes
            }
            _ => Handled::No,
        }
    });
    let mut t = app(Stack::new().child(takes("a", "d", &log)).child(field));
    keys(&mut t, "d");
    t.press(KeyCode::Tab);
    t.frame();
    keys(&mut t, ".'ma");
    assert_eq!(drain(&typed), [".", "'", "a"]);
    assert_eq!(drain(&log), ["a:d1"]);
    // What was typed is no action.
    t.press(KeyCode::BackTab);
    t.frame();
    keys(&mut t, ".");
    assert_eq!(drain(&log), ["a:d1"]);
}

#[test]
fn a_disabled_component_does_nothing_again() {
    let log = Log::default();
    let shut = Element::from(Stack::new().child(takes("b", "d", &log))).on_key_capture(|key| {
        match key.code {
            KeyCode::Char('d') => Handled::Yes,
            _ => Handled::No,
        }
    });
    let mut t = app(Stack::new().child(takes("a", "d", &log)).child(shut));
    keys(&mut t, "d");
    t.press(KeyCode::Tab);
    t.frame();
    keys(&mut t, ".");
    assert_eq!(drain(&log), ["a:d1"]);
}

fn three(log: &Log) -> TestApp {
    app(Stack::new()
        .child(cell("a"))
        .child(cell("b"))
        .child(takes("c", "am", log)))
}

#[test]
fn a_mark_goes_back_and_is_a_jump() {
    let mut t = three(&Log::default());
    keys(&mut t, "ma");
    t.press(KeyCode::Tab);
    t.frame();
    keys(&mut t, "mB");
    assert_eq!(at(&t), "b");
    keys(&mut t, "'a");
    assert_eq!(at(&t), "a");
    keys(&mut t, "'B");
    assert_eq!(at(&t), "b");
    let press = |t: &mut TestApp, c| {
        t.press_with(KeyCode::Char(c), Mods::CTRL);
        t.frame();
        at(t)
    };
    assert_eq!(press(&mut t, 'o'), "a");
    assert_eq!(press(&mut t, 'i'), "b");
    // No such mark, then no letter: it stays.
    keys(&mut t, "'z");
    keys(&mut t, "'");
    t.press(KeyCode::Esc);
    keys(&mut t, "a");
    assert_eq!(at(&t), "b");
}

#[test]
fn tab_still_moves_after_a_mark_key() {
    let mut t = three(&Log::default());
    keys(&mut t, "m");
    t.press(KeyCode::Tab);
    keys(&mut t, "a'");
    assert_eq!(at(&t), "b");
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(at(&t), "c");
    let view = t.view();
    assert!(!t.with(|k| k.jump_to_mark(view, 'a')), "never set");
}

#[test]
fn a_component_keeps_its_own_m_but_not_a_marks_letter() {
    let log = Log::default();
    let mut t = three(&log);
    keys(&mut t, "ma");
    t.press(KeyCode::BackTab);
    t.frame();
    assert_eq!(at(&t), "c");
    keys(&mut t, "ma");
    assert_eq!(drain(&log), ["c:m1", "c:a1"], "its own");
    keys(&mut t, "'a");
    assert_eq!(at(&t), "a");
    assert_eq!(drain(&log), [""; 0], "the mark's letter");
}

/// `a`, until `x` in `b` takes it out.
fn leaves(cx: &mut Cx, (): &()) -> Element {
    let shown = cx.use_state(|| true);
    let root = Stack::new();
    let root = if shown.get() {
        root.child(cell("a"))
    } else {
        root
    };
    root.child(cell("b").on_key(move |key| {
        if key.code == KeyCode::Char('x') {
            shown.set(false);
            return Handled::Yes;
        }
        Handled::No
    }))
    .into()
}

#[test]
fn a_mark_whose_place_is_gone_does_nothing() {
    let mut t = app(component(leaves, ()));
    keys(&mut t, "ma");
    t.press(KeyCode::Tab);
    t.frame();
    keys(&mut t, "x'a");
    assert_eq!(at(&t), "b");
    let view = t.view();
    assert!(!t.with(|k| k.jump_to_mark(view, 'a')));
}

#[test]
fn a_mark_behind_an_open_modal_stays_there() {
    let log = Log::default();
    let mut t = app(Stack::new().child(component(asks, Rc::clone(&log))));
    keys(&mut t, "mad'a");
    assert_eq!(at(&t), "dialog");
    keys(&mut t, "x'a");
    assert_eq!(at(&t), "list");
}

#[test]
fn the_same_from_code() {
    let log = Log::default();
    let root = Stack::new().child(takes("a", "d", &log)).child(cell("b"));
    let mut t = app(root);
    let view = t.view();
    assert!(!t.with(|k| k.repeat_last(view, 0)), "nothing done yet");
    keys(&mut t, "d");
    assert!(t.with(|k| k.repeat_last(view, 2)));
    assert_eq!(drain(&log), ["a:d1"; 3]);
    assert!(t.with(|k| k.set_mark(view, 'q')));
    assert!(!t.with(|k| k.set_mark(view, '1')), "no letter");
    t.press(KeyCode::Tab);
    t.frame();
    assert!(!t.with(|k| k.repeat_last(view, 0)), "`b` takes nothing");
    assert!(t.with(|k| k.jump_to_mark(view, 'q')));
    assert!(!t.with(|k| k.jump_to_mark(view, 'r')));
    t.frame();
    assert_eq!(at(&t), "a");
    assert!(t.with(|k| k.jump_back(view)));
    t.frame();
    assert_eq!(at(&t), "b");
}

#[test]
fn tree_keys_off_turns_every_one_off() {
    let log = Log::default();
    let went = Rc::new(RefCell::new(Vec::new()));
    let on = Rc::clone(&went);
    // What nothing took, as a host that hands keys on hears it.
    let root = Element::from(
        Stack::new()
            .child(takes("a", "d", &log))
            .child(cell("b"))
            .child(cell("c")),
    )
    .on_key(move |key| {
        on.borrow_mut().push(key.repeat);
        Handled::No
    });
    let mut t = app(root);
    let view = t.view();
    keys(&mut t, "dma");
    t.press(KeyCode::Tab);
    t.frame();
    // Begun with them on, dropped as they go off.
    for (begun, held) in [('3', Mods::NONE), ('r', Mods::ALT), ('\'', Mods::NONE)] {
        t.with(|k| k.set_tree_keys(true));
        t.press_with(KeyCode::Char(begun), held);
        t.with(|k| k.set_tree_keys(false));
        assert_eq!(t.with(|k| k.pending_count(view)), 0);
        assert_eq!(t.with(|k| k.key_mode(view)), KeyMode::Normal);
        went.borrow_mut().clear();
        t.press(KeyCode::Char('a'));
        t.frame();
        assert_eq!(*went.borrow(), [1], "{begun}");
        assert_eq!(at(&t), "b");
    }
    went.borrow_mut().clear();
    drain(&log);

    let stays = |t: &mut TestApp, code, mods| {
        t.press_with(code, mods);
        t.frame();
        assert_eq!(at(t), "b", "{code:?} {mods:?}");
        assert_eq!(t.with(|k| k.key_mode(view)), KeyMode::Normal);
        assert_eq!(t.with(|k| k.pending_count(view)), 0);
    };
    let mut pressed = 0;
    let shifted = Mods::ALT | Mods::SHIFT;
    for (held, chars) in [
        (Mods::ALT, "hjklar"),
        (shifted, "Aa"),
        (Mods::CTRL, "oi"),
        (Mods::NONE, "5j30j.ma'a"),
    ] {
        for c in chars.chars() {
            stays(&mut t, KeyCode::Char(c), held);
            pressed += 1;
        }
    }
    for arrow in [KeyCode::Left, KeyCode::Down, KeyCode::Up, KeyCode::Right] {
        stays(&mut t, arrow, Mods::ALT);
        pressed += 1;
    }
    for after in "hjklwWp".chars() {
        stays(&mut t, KeyCode::Char('w'), Mods::CTRL);
        stays(&mut t, KeyCode::Char(after), Mods::NONE);
        pressed += 2;
    }
    assert_eq!(*went.borrow(), vec![1; pressed], "each went on, once");
    assert_eq!(drain(&log), [""; 0]);

    // On again, nothing begun is left, and what was done is.
    t.with(|k| k.set_tree_keys(true));
    keys(&mut t, "'a.");
    assert_eq!(at(&t), "a");
    assert_eq!(drain(&log), ["a:d1"]);
}
