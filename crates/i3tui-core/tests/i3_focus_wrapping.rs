//! i3's `focus_wrapping` takes `workspace` and `force` too: with one
//! screen, both wrap.

use i3tui_core::config::Config;

#[test]
fn focus_wrapping_workspace_and_force_wrap() {
    for value in ["workspace", "force"] {
        let config = Config::parse(&format!("focus_wrapping {value}\n"));
        assert!(
            config.as_ref().is_ok_and(|config| config.focus_wrapping),
            "{value}: {config:?}"
        );
    }
    assert!(Config::parse("focus_wrapping sideways\n").is_err());
}
