//! The first frame: elements, components, text and stacking.

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Fragment, Stack, Text, component};

fn hello(_cx: &mut Cx, name: &String) -> Element {
    Text::new(format!("Hello, {name}")).into()
}

#[test]
fn a_function_component_draws_its_text() {
    let t = TestApp::new(component(hello, "you".to_owned())).size(20, 2);
    assert_eq!(t.screen(), "Hello, you\n");
}

#[test]
fn text_too_long_is_cut_with_an_ellipsis() {
    let t = TestApp::new(Text::new("abcdefghij").into()).size(5, 1);
    assert_eq!(t.screen(), "abcd…");
}

#[test]
fn a_fragment_s_children_are_placed_as_the_parent_s() {
    let t = TestApp::new(
        Stack::new()
            .child(Fragment::new().child(Text::new("a")).child(Text::new("b")))
            .into(),
    )
    .size(3, 1);
    assert_eq!(
        t.screen(),
        "b",
        "stack draws later children over earlier ones"
    );
}
