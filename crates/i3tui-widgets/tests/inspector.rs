//! Opening and closing the inspector's containers.
use i3tui_widgets::inspector::Inspector;
use serde_json::json;

#[test]
fn opening_every_container_keeps_the_cursor_on_its_member() {
    let mut inspector = Inspector::new(json!({"a": {"x": 1}, "b": 2}));
    inspector.step(2);
    assert_eq!(inspector.path_text(), "b");
    inspector.open_all();
    assert_eq!(inspector.path_text(), "b");
}
