//! i3's way of writing a workspace's number reads as i3tui's.

use i3tui_core::command::Command;

#[test]
fn workspace_number_takes_a_quoted_number() {
    let read = |text: &str| text.parse::<Command>().ok();
    assert_eq!(read("workspace number \"1\""), read("workspace number 1"));
    assert!(read("workspace number 1").is_some());
    assert_eq!(
        read("move container to workspace number \"10\""),
        read("move container to workspace number 10")
    );
    assert!(read("move container to workspace number 10").is_some());
}
