//! Up through a line's history: the lines beginning with what was typed,
//! as vim's command line steps.

use i3tui_core::line::{LineEdit, Recall};

fn history(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_owned()).collect()
}

#[test]
fn a_trailing_space_is_part_of_what_was_typed() {
    let past = history(&["git status", "gitk"]);
    let mut line = LineEdit::of("git ");
    let mut recall = Recall::default();
    recall.step(&mut line, true, &past);
    assert_eq!(line.text(), "git status");
    recall.step(&mut line, true, &past);
    assert_eq!(line.text(), "git status", "gitk never begins with `git `");
}

#[test]
fn a_line_typed_with_a_space_after_it_recalls_itself() {
    // The history keeps lines trimmed, and a completion leaves a space.
    let past = history(&["splitter", "split"]);
    let mut line = LineEdit::of("split ");
    let mut recall = Recall::default();
    recall.step(&mut line, true, &past);
    assert_eq!(line.text(), "split");
}

#[test]
fn a_line_of_spaces_recalls_every_line() {
    let past = history(&["ls -la"]);
    let mut line = LineEdit::of(" ");
    let mut recall = Recall::default();
    recall.step(&mut line, true, &past);
    assert_eq!(line.text(), "ls -la");
}
