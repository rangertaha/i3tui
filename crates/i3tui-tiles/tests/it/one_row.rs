//! `statusbars line`: the command line and the status line on one row.

use i3tui_tiles::testing::Driver as _;

use crate::support::{manager_with, ok, press, screen, type_in};

const LINE: &str = "statusbars line\nstatusline | program position mode\nhints off\n";

/// The screen's last row, its blanks at the end kept.
fn row(m: &mut i3tui_tiles::Manager, wide: u16) -> String {
    screen(m, wide, 24)
        .lines()
        .last()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn idle_a_prompt_is_at_the_left_and_the_status_at_the_right() {
    let mut m = manager_with(LINE);
    // Another key, and the new pane's message is gone.
    press(&mut m, "$mod+Return : Escape");
    let row = row(&mut m, 80);
    assert!(row.starts_with("> "), "{row:?}");
    assert!(row.trim_end().ends_with(" C"), "the mode last: {row:?}");
}

#[test]
fn typing_moves_no_row_and_leaves_the_status_in_sight() {
    let mut m = manager_with(LINE);
    press(&mut m, "$mod+Return $mod+Return : Escape");
    let sizes = |m: &i3tui_tiles::Manager| m.shown(ratatui::layout::Rect::new(0, 0, 80, 24));
    let before = sizes(&m);
    let idle = row(&mut m, 80);
    press(&mut m, ":");
    type_in(&mut m, "split v");
    let typed = row(&mut m, 80);
    assert!(typed.starts_with("> split v"), "{typed:?}");
    assert_eq!(sizes(&m), before, "no pane moved or resized");
    assert_eq!(
        typed.trim_end().chars().count(), // ascii: one-cell glyphs
        idle.trim_end().chars().count(),
        "the status where it was: {typed:?}"
    );
    // Its completions are right above it.
    let shown = screen(&mut m, 80, 24);
    let above = shown.lines().nth(22).unwrap_or_default();
    assert!(above.contains("split v"), "{shown}");
    press(&mut m, "Escape");
    assert_eq!(row(&mut m, 80), idle, "as before once closed");
}

#[test]
fn what_is_typed_is_never_cut_for_the_status_and_the_mode_goes_last() {
    let mut m = manager_with(LINE);
    press(&mut m, "$mod+Return :");
    let mut without_mode = false;
    for typed in 1..=36 {
        type_in(&mut m, "z");
        let row = row(&mut m, 40);
        assert!(
            row.starts_with(&format!("> {}", "z".repeat(typed))),
            "{typed}: {row:?}"
        );
        let rest = row.trim_start_matches(['>', ' ', 'z']).trim();
        assert!(
            rest.is_empty() || rest.ends_with('P') || rest.ends_with('C'),
            "the mode last to go, {typed}: {row:?}"
        );
        assert!(!without_mode || rest.is_empty(), "{typed}: {row:?}");
        without_mode = rest.is_empty();
    }
    assert!(without_mode, "a full row leaves no room for the mode");
}

#[test]
fn a_message_takes_the_prompt_s_place_and_is_cut_before_the_mode() {
    let mut m = manager_with(LINE);
    press(&mut m, "$mod+Return");
    m.say("word ".repeat(30));
    let said = row(&mut m, 60);
    assert!(said.starts_with("word word"), "{said:?}");
    assert!(said.trim_end().ends_with(" C"), "{said:?}");
}

#[test]
fn a_question_keeps_its_own_words() {
    let mut m = manager_with("statusbars line\nconfirm_kill on\n");
    press(&mut m, "$mod+Return $mod+Shift+q");
    let asked = row(&mut m, 80);
    assert!(asked.contains("y/n"), "{asked:?}");
    assert!(!asked.starts_with('>'), "{asked:?}");
}

#[test]
fn a_colon_typed_or_pasted_first_is_the_command_line_s_own() {
    let mut m = manager_with(LINE);
    press(&mut m, "$mod+Return :");
    type_in(&mut m, ":split v");
    press(&mut m, "Return $mod+Return");
    assert_eq!(m.tree().panes().len(), 2);
    let shown = row(&mut m, 80);
    assert!(!shown.contains("split"), "it ran: {shown:?}");
}

#[test]
fn a_click_at_the_left_opens_the_command_line_and_on_the_status_nothing() {
    let mut m = manager_with(LINE);
    press(&mut m, "$mod+Return");
    let _ = row(&mut m, 80);
    crate::mouse::click(&mut m, 78, 23);
    assert!(!m.overlay_open(), "the status does nothing");
    crate::mouse::click(&mut m, 5, 23);
    assert!(m.overlay_open(), "the command line");
    ok(m.run("exit"), "still runs");
}

#[test]
fn nothing_beneath_shows_through_the_completions() {
    let mut m = manager_with(&format!("{LINE}lines middle\nfocus_border box\n"));
    press(&mut m, "$mod+Return :");
    let shown = screen(&mut m, 80, 24);
    // The last completion lies on the pane's bottom line.
    let last = shown.lines().nth(22).unwrap_or_default();
    let menu: String = last.chars().skip(2).collect(); // ascii: one-cell glyphs
    let menu = menu.trim_end_matches(|c: char| !c.is_ascii());
    assert!(menu.chars().any(char::is_alphabetic), "{shown}");
    assert!(menu.is_ascii(), "the line shows through: {last:?}\n{shown}");
}
