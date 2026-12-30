//! A pane that says what it draws keeps its cells while that is the
//! same: drawn again for a new key, a new area, the focus, an overlay
//! closed over it leaving no trace.

use i3tui_tiles::testing::Driver as _;

use crate::support::{manager, ok, press, screen};

/// The still pane's count of draws, as the screen shows it.
fn draws(shown: &str) -> u64 {
    shown
        .split("still:")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

#[test]
fn a_pane_keeps_its_cells_until_what_it_draws_at_changes() {
    let mut m = manager();
    ok(m.run("open still"), "a still pane");
    let first = draws(&screen(&mut m, 80, 24));
    let again = screen(&mut m, 80, 24);
    assert_eq!(draws(&again), first, "kept: not drawn again");
    assert!(again.contains(" v0"), "its cells put back: {again}");
    assert!(m.kept_draws() > 0);
    // Its key moves: drawn again.
    press(&mut m, "i b $mod+Escape");
    let bumped = screen(&mut m, 80, 24);
    assert!(draws(&bumped) > first && bumped.contains(" v1"), "{bumped}");
    // Another area: drawn again.
    let wider = draws(&screen(&mut m, 100, 24));
    assert!(wider > draws(&bumped));
    // The focus elsewhere: drawn again (unfocused), then kept.
    press(&mut m, "$mod+Return");
    let unfocused = draws(&screen(&mut m, 100, 24));
    assert!(unfocused > wider);
    assert_eq!(draws(&screen(&mut m, 100, 24)), unfocused);
}

#[test]
fn an_overlay_over_a_kept_pane_leaves_no_trace_when_it_closes() {
    let mut m = manager();
    ok(m.run("open still"), "a still pane");
    let before = screen(&mut m, 80, 24);
    // The help over it, then gone: the pane's cells as they were.
    press(&mut m, "?");
    let over = screen(&mut m, 80, 24);
    assert_ne!(over, before, "the help shows");
    press(&mut m, "Escape");
    let after = screen(&mut m, 80, 24);
    assert_eq!(after.lines().nth(2), before.lines().nth(2), "{after}");
    assert!(after.contains("still:") && after.contains(" v0"), "{after}");
}

/// A pane changed where no one sees it (another workspace) asks for no
/// frame: the session would draw at its full rate for nothing. Shown
/// again, it is drawn as it is.
#[test]
fn a_change_in_a_hidden_pane_asks_for_no_frame() {
    let mut m = manager();
    ok(m.run("open still"), "a still pane");
    let _ = screen(&mut m, 80, 24);
    assert!(!m.stale(), "drawn as it is");
    // A new version, then off to another workspace before a frame.
    press(&mut m, "i b $mod+Escape");
    assert!(m.stale(), "its change is worth a frame while shown");
    ok(m.run("workspace 2"), "workspace 2");
    let _ = screen(&mut m, 80, 24);
    assert!(!m.stale(), "hidden: nothing to draw");
    ok(m.run("workspace 1"), "back");
    let back = screen(&mut m, 80, 24);
    assert!(back.contains(" v1"), "{back}");
    assert!(!m.stale());
}

/// What the bar says of a hidden pane is drawn as it changes, not only
/// the first time; a workspace emptied shows none of its panes.
#[test]
fn a_pane_sent_from_an_emptied_workspace_asks_for_no_frame() {
    let mut m = manager();
    ok(m.run("open still"), "a still pane");
    let _ = screen(&mut m, 80, 24);
    ok(m.run("move container to workspace 2"), "sent away");
    let _ = screen(&mut m, 80, 24);
    ok(m.run("workspace 2"), "after it");
    press(&mut m, "i b $mod+Escape");
    ok(m.run("workspace 1"), "back, on nothing");
    let _ = screen(&mut m, 80, 24);
    assert!(!m.stale(), "changed, and hidden");
    // Nor with a question or a line open over what is shown.
    ok(m.run("help"), "the help");
    let _ = screen(&mut m, 80, 24);
    assert!(!m.stale(), "hidden under the help too");
}

/// A frame a pane's bug cut short is drawn again as soon as a pane
/// changes, though it never said which panes it shows.
#[test]
fn a_change_after_a_frame_cut_short_asks_for_another() {
    let mut m = manager();
    ok(m.run("open still-faulty"), "a pane with a bug");
    let _ = screen(&mut m, 80, 24);
    press(&mut m, "i b");
    let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| screen(&mut m, 80, 24)));
    assert!(cut.is_err(), "its bug");
    press(&mut m, "b");
    assert!(m.stale(), "worth a frame");
    let after = screen(&mut m, 80, 24);
    assert!(after.contains(" v2"), "{after}");
}
