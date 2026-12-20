//! A Ctrl chord that shares its control byte with another key arrives as
//! that key (Ctrl+i is Tab, Ctrl+5 is Ctrl+]), so a binding to the other
//! spelling is listed as a key no terminal sends.

use i3tui_core::config::Config;

#[test]
fn a_key_that_arrives_as_another_is_listed() {
    for (key, arrives) in [
        ("Ctrl+m", "Return"),
        ("Ctrl+i", "Tab"),
        ("Ctrl+bracketleft", "Escape"),
        ("Ctrl+Alt+i", "Alt+Tab"),
        ("Ctrl+5", "Ctrl+]"),
        ("Ctrl+4", "Ctrl+\\"),
        ("Ctrl+6", "Ctrl+^"),
        ("Ctrl+7", "Ctrl+_"),
        ("Ctrl+slash", "Ctrl+_"),
        ("Ctrl+at", "Ctrl+Space"),
    ] {
        let config = Config::load(&format!("bindsym {key} workspace 3\n"));
        assert_eq!(config.skipped.len(), 1, "{key}: {:?}", config.skipped);
        let why = &config.skipped[0].1;
        assert!(
            why.contains("no terminal sends") && why.contains(arrives),
            "{key}: {why}"
        );
    }
    // With Shift it is a key of its own, and the spellings in the table bind.
    let config = Config::load(
        "bindsym Ctrl+Shift+m workspace 3\nbindsym Ctrl+bracketright kill\n\
         bindsym Ctrl+backslash kill\nbindsym Ctrl+underscore kill\nbindsym Ctrl+space kill\n",
    );
    assert!(config.skipped.is_empty(), "{:?}", config.skipped);
}
