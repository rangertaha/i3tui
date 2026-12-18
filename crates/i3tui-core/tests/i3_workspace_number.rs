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

#[test]
fn workspace_number_takes_the_digits_a_name_starts_with() {
    let read = |text: &str| text.parse::<Command>().ok();
    assert_eq!(read("workspace number 1:mail"), read("workspace 1"));
    assert_eq!(read("workspace number \"2: www\""), read("workspace 2"));
    assert!(read("workspace 2").is_some());
    assert_eq!(
        read("move container to workspace number \"3: chat\""),
        read("move container to workspace 3")
    );
    assert!(read("move container to workspace 3").is_some());
    assert_eq!(read("workspace number mail"), None);
    // Without `number` a name is still no number.
    assert_eq!(read("workspace 1:mail"), None);
}

#[test]
fn move_window_to_and_move_to_send_the_node_as_move_container_to() {
    let read = |text: &str| text.parse::<Command>().ok();
    let sent = Some(Command::MoveToWorkspace(4));
    assert_eq!(read("move container to workspace 4"), sent);
    assert_eq!(read("move window to workspace 4"), sent);
    assert_eq!(read("move to workspace 4"), sent);
    assert_eq!(read("move window to workspace number \"4: irc\""), sent);
}
