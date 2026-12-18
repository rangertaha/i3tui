//! Ctrl+i, Ctrl+m and Ctrl+[ are the bytes of Tab, Enter and Esc: a
//! terminal sends them as those keys, so a binding to one is listed as a
//! key no terminal sends.

use i3tui_core::config::Config;

#[test]
fn a_key_that_arrives_as_tab_enter_or_esc_is_listed() {
    for (key, arrives) in [
        ("Ctrl+m", "Return"),
        ("Ctrl+i", "Tab"),
        ("Ctrl+bracketleft", "Escape"),
    ] {
        let config = Config::load(&format!("bindsym {key} workspace 3\n"));
        assert_eq!(config.skipped.len(), 1, "{key}: {:?}", config.skipped);
        let why = &config.skipped[0].1;
        assert!(
            why.contains("no terminal sends") && why.contains(arrives),
            "{key}: {why}"
        );
    }
    // With Shift or Alt it is a key of its own.
    let config = Config::load("bindsym Ctrl+Shift+m workspace 3\nbindsym Ctrl+Alt+i kill\n");
    assert!(config.skipped.is_empty(), "{:?}", config.skipped);
}
