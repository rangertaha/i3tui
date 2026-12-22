//! Keys a person remaps: a component hears a remapped key as its own,
//! loses the keys a remap took from it, and help lists the new ones.

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    BadKey, Component, Cx, Element, Handled, KeyAction, KeyCode, KeyEvent, Keymap, Mods, Stack,
    Text, element,
};

type Log = Rc<RefCell<Vec<String>>>;

/// Moves on `j` and back on `k`, writing down what it heard.
struct Rows;

#[derive(Clone)]
struct RowsProps(Log);

impl PartialEq for RowsProps {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Component for Rows {
    type Props = RowsProps;

    const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the row below"),
        KeyAction::new("prev", &["k", "Up"], "the row above"),
    ];

    fn render(&self, _cx: &mut Cx, p: &RowsProps) -> Element {
        let log = Rc::clone(&p.0);
        Element::from(Text::new("rows"))
            .focusable(true)
            .on_key(move |key: &KeyEvent| {
                let word = match key.code {
                    KeyCode::Char('j') | KeyCode::Down => "next",
                    KeyCode::Char('k') | KeyCode::Up => "prev",
                    _ => return Handled::No,
                };
                log.borrow_mut().push(word.to_owned());
                Handled::Yes
            })
    }
}

/// A `Rows` inside a stack that writes down every key that gets past it.
fn app(keymap: Keymap, id: Option<&str>) -> (TestApp, Log, Log) {
    let rows: Log = Rc::default();
    let outside: Log = Rc::default();
    let mut inner = element(Rows, RowsProps(Rc::clone(&rows)));
    if let Some(id) = id {
        inner = inner.keys_id(id);
    }
    let seen = Rc::clone(&outside);
    let root = Element::from(Stack::new().child(inner)).on_key(move |key: &KeyEvent| {
        if key.code == KeyCode::Tab {
            return Handled::No;
        }
        seen.borrow_mut().push(format!("{:?}", key.code));
        Handled::Yes
    });
    let mut kernel = i3tui_kernel::Kernel::new();
    kernel.set_keymap(keymap);
    let mut t = TestApp::from_kernel(kernel, root).size(20, 3);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    (t, rows, outside)
}

#[test]
fn a_remapped_key_does_the_action_and_the_old_keys_go_on_past() -> Result<(), BadKey> {
    let mut map = Keymap::new();
    map.kind("Rows", "next", ["n"])?;
    let (mut t, rows, outside) = app(map, None);
    t.press(KeyCode::Char('n'));
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Down);
    t.press(KeyCode::Char('k'));
    assert_eq!(*rows.borrow(), ["next", "prev"]);
    assert_eq!(
        *outside.borrow(),
        ["Char('j')", "Down"],
        "freed keys reach what's around"
    );
    Ok(())
}

#[test]
fn with_nothing_remapped_every_key_is_the_components_own() {
    let (mut t, rows, outside) = app(Keymap::new(), None);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('n'));
    assert_eq!(*rows.borrow(), ["next"]);
    assert_eq!(*outside.borrow(), ["Char('n')"]);
}

#[test]
fn a_remap_by_id_is_for_that_component_alone() -> Result<(), BadKey> {
    let mut map = Keymap::new();
    map.kind("Rows", "next", ["n"])?;
    map.id("hosts", "next", ["Ctrl-j"])?;
    let (mut t, rows, _) = app(map.clone(), Some("hosts"));
    t.press_with(KeyCode::Char('j'), Mods::CTRL);
    t.press(KeyCode::Char('n'));
    assert_eq!(*rows.borrow(), ["next"], "its own remap, not its kind's");
    let (mut t, rows, _) = app(map, Some("other"));
    t.press(KeyCode::Char('n'));
    assert_eq!(*rows.borrow(), ["next"], "another has its kind's");
    Ok(())
}

#[test]
fn help_lists_the_focused_components_keys_after_the_remap() -> Result<(), BadKey> {
    let mut map = Keymap::new();
    map.kind("rows", "prev", ["p", "Ctrl-p"])?;
    let (t, _, _) = app(map, None);
    let hints = t.kernel().focused_keys(t.view());
    let keys: Vec<(&str, Vec<String>)> = hints.iter().map(|h| (h.action, h.keys.clone())).collect();
    assert_eq!(
        keys,
        [
            ("next", vec!["j".to_owned(), "Down".to_owned()]),
            ("prev", vec!["p".to_owned(), "Ctrl-p".to_owned()]),
        ]
    );
    Ok(())
}

/// A search box that moves on `j` unless it's being typed into.
struct Search;

#[derive(Clone)]
struct SearchProps(Log, bool);

impl PartialEq for SearchProps {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0) && self.1 == other.1
    }
}

impl Component for Search {
    type Props = SearchProps;

    const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j"], "the next match"),
        KeyAction::new("done", &["Enter"], "done"),
    ];

    fn render(&self, _cx: &mut Cx, p: &SearchProps) -> Element {
        let seen = Rc::clone(&p.0);
        Element::from(Text::new("search"))
            .focusable(true)
            .typing(p.1)
            .on_key(move |key: &KeyEvent| {
                seen.borrow_mut().push(format!("{:?}", key.code));
                Handled::Yes
            })
    }
}

fn heard_typing(typing: bool) -> Result<Vec<String>, BadKey> {
    let mut map = Keymap::new();
    map.kind("Search", "next", ["n"])?;
    map.kind("Search", "done", ["Ctrl-s"])?;
    let log: Log = Rc::default();
    let root = element(Search, SearchProps(Rc::clone(&log), typing));
    let mut kernel = i3tui_kernel::Kernel::new();
    kernel.set_keymap(map);
    let mut t = TestApp::from_kernel(kernel, root).size(20, 3);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    t.press(KeyCode::Char('n'));
    t.press_with(KeyCode::Char('s'), Mods::CTRL);
    let heard = log.borrow().clone();
    Ok(heard)
}

/// Typing into it, a component hears the letters as typed: a letter a
/// remap took is still the letter in a search. Its other keys are
/// remapped as ever.
#[test]
fn typing_hears_keys_as_pressed() -> Result<(), BadKey> {
    assert_eq!(
        heard_typing(false)?,
        ["Char('j')", "Enter"],
        "remapped, not typing"
    );
    assert_eq!(
        heard_typing(true)?,
        ["Char('n')", "Enter"],
        "the letter as typed, Ctrl-s still remapped"
    );
    Ok(())
}

/// A panel kept apart from the component around it hears its keys as
/// pressed, a key the component's remap took too.
#[test]
fn a_panel_kept_apart_hears_keys_as_pressed() -> Result<(), BadKey> {
    struct Opens;
    #[derive(Clone)]
    struct OpensProps(Log);
    impl PartialEq for OpensProps {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }
    impl Component for Opens {
        type Props = OpensProps;
        const KEYS: &'static [KeyAction] = &[KeyAction::new("pick", &["Enter"], "pick it")];
        fn render(&self, _cx: &mut Cx, p: &OpensProps) -> Element {
            let seen = Rc::clone(&p.0);
            let panel = Element::from(Text::new("panel"))
                .focusable(true)
                .keys_apart()
                .on_key(move |key: &KeyEvent| {
                    seen.borrow_mut().push(format!("{:?}", key.code));
                    Handled::Yes
                });
            Element::from(Stack::new().child(panel))
        }
    }
    let mut map = Keymap::new();
    map.kind("Opens", "pick", ["o"])?;
    let log: Log = Rc::default();
    let mut kernel = i3tui_kernel::Kernel::new();
    kernel.set_keymap(map);
    let root = element(Opens, OpensProps(Rc::clone(&log)));
    let mut t = TestApp::from_kernel(kernel, root).size(20, 3);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    t.press(KeyCode::Enter);
    t.press(KeyCode::Char('o'));
    assert_eq!(*log.borrow(), ["Enter", "Char('o')"]);
    Ok(())
}

/// After the first key of one of its sequences, a component hears the
/// next character as pressed, not as a remap makes it.
#[test]
fn the_second_key_of_a_sequence_is_the_key_pressed() -> Result<(), BadKey> {
    struct Seq;
    #[derive(Clone)]
    struct SeqProps(Log);
    impl PartialEq for SeqProps {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }
    impl Component for Seq {
        type Props = SeqProps;
        const KEYS: &'static [KeyAction] = &[
            KeyAction::new("first", &["Home", "g g"], "the first"),
            KeyAction::new("copy", &["y"], "copy it"),
        ];
        fn render(&self, _cx: &mut Cx, p: &SeqProps) -> Element {
            let seen = Rc::clone(&p.0);
            Element::from(Text::new("seq"))
                .focusable(true)
                .on_key(move |key: &KeyEvent| {
                    seen.borrow_mut().push(format!("{:?}", key.code));
                    Handled::Yes
                })
        }
    }
    let mut map = Keymap::new();
    map.kind("Seq", "copy", ["c"])?;
    let log: Log = Rc::default();
    let mut kernel = i3tui_kernel::Kernel::new();
    kernel.set_keymap(map);
    let root = element(Seq, SeqProps(Rc::clone(&log)));
    let mut t = TestApp::from_kernel(kernel, root).size(20, 3);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    for c in ['c', 'g', 'c', 'c'] {
        t.press(KeyCode::Char(c));
    }
    assert_eq!(
        *log.borrow(),
        ["Char('y')", "Char('g')", "Char('c')", "Char('y')"]
    );
    Ok(())
}
