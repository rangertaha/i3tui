//! i3's `resize` with its amounts reads: the step is i3tui's own.

use i3tui_core::command::Command;
use i3tui_core::ops::Dimension;

#[test]
fn resize_takes_i3_s_amounts() {
    let read = |text: &str| text.parse::<Command>().ok();
    let width = Some(Command::Resize(Dimension::Width, false));
    assert_eq!(read("resize shrink width 10 px or 10 ppt"), width);
    assert_eq!(read("resize shrink width 10 px"), width);
    assert_eq!(read("resize shrink width 5 ppt"), width);
    assert_eq!(
        read("resize grow height 10 px or 10 ppt"),
        Some(Command::Resize(Dimension::Height, true))
    );
    assert_eq!(read("resize shrink width ten px"), None);
}
