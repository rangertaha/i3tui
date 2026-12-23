//! What the focused component is known by: its type, id and key, and
//! where it was laid out.

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, KeyCode, Stack, Text};

#[test]
fn names_the_focused_component_by_type_id_and_key() {
    let list = Element::from(Text::new("rows"))
        .focusable(true)
        .key("list")
        .keys_id("articles");
    let root = Stack::new().child(Text::new("title")).child(list);
    let mut t = TestApp::new(root.into()).size(20, 3);
    t.frame();
    let view = t.view();
    assert_eq!(
        t.with(|k| k.focused_component(view)),
        None,
        "nothing focused"
    );
    t.press(KeyCode::Tab);
    t.frame();
    let c = t
        .with(|k| k.focused_component(view))
        .unwrap_or_else(|| panic!("focused:\n{}", t.screen()));
    assert_eq!(c.kind, "Text");
    assert_eq!(c.key.as_deref(), Some("list"));
    assert_eq!(c.id.as_deref(), Some("articles"));
    assert!(c.path.ends_with("Text#list"), "{}", c.path);
    let rect = t
        .with(|k| k.rect_of(&c.path))
        .unwrap_or_else(|| panic!("laid out"));
    assert_eq!(
        (rect.width, rect.height),
        (20, 3),
        "a stack gives each child the whole area"
    );
    assert_eq!(t.with(|k| k.rect_of("root/nothing")), None);
}

#[test]
fn focuses_a_container_by_its_path() {
    let a = Element::from(Text::new("a")).focusable(true).key("a");
    let b = Element::from(Text::new("b")).focusable(true).key("b");
    let root = i3tui_kernel::Stack::new().child(a).child(b);
    let mut t = TestApp::new(root.into()).size(10, 2);
    t.frame();
    let view = t.view();
    let target = t
        .with(|k| k.focused(view).map(str::to_owned))
        .map_or_else(|| "root/Stack/Text#b".to_owned(), |p| p.replace("#a", "#b"));
    assert!(t.with(|k| k.focus_path(view, &target)), "{target}");
    t.frame();
    assert_eq!(t.focused().as_deref(), Some(target.as_str()));
    assert!(!t.with(|k| k.focus_path(view, "root/nothing")));
    assert_eq!(t.with(|k| k.keys_at("root/nothing")).len(), 0);
}
