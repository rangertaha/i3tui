//! Random edits thrown at the one editor every typed field uses, a line
//! and lines alike, and at the text area's vim edits on top of it. After
//! every edit the cursor is on a grapheme boundary inside the text, a
//! one-line field holds no line break, undoing everything gives back the
//! text it started with, and redo after undo gives back what was undone.

use i3tui_tiles::{Chord, Key};
use i3tui_widgets::editor::{ChordKeys, Editor};
use i3tui_widgets::input::{FieldInput, TextInput};
use i3tui_widgets::textarea::{Motion, TextArea};
use proptest::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

/// Pieces of text that have broken cursors before: emoji with modifiers
/// and joiners, flags, combining marks, CJK, line breaks and controls.
const PIECES: &[&str] = &[
    "a",
    "word",
    " ",
    "\u{301}",
    "e\u{301}",
    "👍🏽",
    "👨‍👩‍👧",
    "🇫🇷",
    "日本",
    "\n",
    "\r\n",
    "\t",
    "_",
    ".,;",
    "한",
    "\u{1100}",
    "\u{1161}",
];

#[derive(Debug, Clone)]
enum Op {
    Type(char),
    Paste(String),
    Key(Chord),
    Undo,
    Redo,
    UndoRedo,
}

fn chord(key: Key, ctrl: bool, alt: bool) -> Chord {
    Chord {
        ctrl,
        alt,
        ..Chord::plain(key)
    }
}

fn piece() -> impl Strategy<Value = String> {
    proptest::collection::vec(proptest::sample::select(PIECES), 1..4)
        .prop_map(|parts| parts.concat())
}

fn op() -> impl Strategy<Value = Op> {
    let keys = proptest::sample::select(vec![
        Chord::plain(Key::Backspace),
        Chord::plain(Key::Delete),
        Chord::plain(Key::Left),
        Chord::plain(Key::Right),
        Chord::plain(Key::Up),
        Chord::plain(Key::Down),
        Chord::plain(Key::Home),
        Chord::plain(Key::End),
        chord(Key::Left, true, false),
        chord(Key::Right, true, false),
        chord(Key::Char('b'), false, true),
        chord(Key::Char('f'), false, true),
        chord(Key::Char('w'), true, false),
        chord(Key::Char('u'), true, false),
        chord(Key::Char('k'), true, false),
        chord(Key::Char('y'), true, false),
        chord(Key::Char('h'), true, false),
        chord(Key::Backspace, false, true),
        chord(Key::Char('d'), false, true),
        chord(Key::Char('z'), true, false),
        chord(Key::Char('z'), false, true),
    ]);
    prop_oneof![
        3 => proptest::sample::select(vec!['a', 'é', '日', '\u{301}', '\u{200d}', ' ', '\n', '1'])
            .prop_map(Op::Type),
        2 => piece().prop_map(Op::Paste),
        5 => keys.prop_map(Op::Key),
        1 => Just(Op::Undo),
        1 => Just(Op::Redo),
        1 => Just(Op::UndoRedo),
    ]
}

/// The editor's invariants, or what broke.
fn check(ed: &Editor) -> Result<(), TestCaseError> {
    let (row, at) = ed.cursor();
    prop_assert!(row < ed.line_count(), "row {row} of {}", ed.line_count());
    let line = ed.row(row);
    prop_assert!(at <= line.len(), "byte {at} past {line:?}");
    let boundary = at == line.len() || line.grapheme_indices(true).any(|(start, _)| start == at);
    prop_assert!(boundary, "byte {at} inside a grapheme of {line:?}");
    for line in ed.rows() {
        prop_assert!(!line.contains('\n'), "a line holding a break: {line:?}");
    }
    if ed.single_line() {
        prop_assert_eq!(ed.line_count(), 1);
    }
    Ok(())
}

fn apply(ed: &mut Editor, op: &Op) -> Result<(), TestCaseError> {
    match op {
        Op::Type(c) => ed.type_char(*c),
        Op::Paste(text) => ed.insert(text),
        Op::Key(chord) => {
            ed.key(*chord);
        }
        Op::Undo => {
            ed.undo();
        }
        Op::Redo => {
            ed.redo();
        }
        Op::UndoRedo => {
            let before = ed.text();
            if ed.undo() {
                prop_assert!(ed.redo(), "an undone step to redo");
                prop_assert_eq!(ed.text(), before, "redo gives back what was undone");
            }
        }
    }
    check(ed)
}

/// Every step undone: the text it started with.
fn undo_all(ed: &mut Editor, start: &str) -> Result<(), TestCaseError> {
    let mut steps = 0;
    while ed.undo() {
        steps += 1;
        prop_assert!(steps < 1000, "undo never ends");
        check(ed)?;
    }
    prop_assert_eq!(ed.text(), start);
    Ok(())
}

proptest! {
    #[test]
    fn a_line_keeps_its_invariants(start in piece(), ops in proptest::collection::vec(op(), 0..60)) {
        let mut ed = Editor::line(&start);
        let start = ed.text();
        prop_assert!(!start.contains('\n'));
        check(&ed)?;
        for op in &ops {
            apply(&mut ed, op)?;
        }
        undo_all(&mut ed, &start)?;
    }

    #[test]
    fn lines_keep_their_invariants(start in piece(), ops in proptest::collection::vec(op(), 0..60)) {
        let mut ed = Editor::lines(&start);
        check(&ed)?;
        for op in &ops {
            apply(&mut ed, op)?;
        }
        undo_all(&mut ed, &start)?;
    }

    #[test]
    fn a_text_field_never_holds_a_line_break(ops in proptest::collection::vec(op(), 0..60)) {
        let mut field = TextInput::new();
        for op in &ops {
            match op {
                Op::Type(c) => {
                    field.key(Chord::plain(Key::Char(*c)));
                }
                Op::Paste(text) => field.line().insert(text),
                Op::Key(chord) => {
                    field.key(*chord);
                }
                _ => {
                    field.key(chord(Key::Char('z'), true, false));
                }
            }
            prop_assert!(!field.text().contains(['\n', '\r']), "{:?}", field.text());
        }
    }

    #[test]
    fn the_text_area_s_vim_edits_keep_the_invariants(
        start in piece(),
        edits in proptest::collection::vec(0_u8..20, 0..60),
        typed in piece(),
    ) {
        let mut text = TextArea::new(&start);
        for edit in &edits {
            let before = text.text();
            match edit {
                0 => text.motion(Motion::Left, 1),
                1 => text.motion(Motion::Right, 2),
                2 => text.motion(Motion::Down, 1),
                3 => text.motion(Motion::Up, 1),
                4 => text.motion(Motion::WordNext, 1),
                5 => text.motion(Motion::WordBack, 1),
                6 => text.motion(Motion::WordEnd, 1),
                7 => text.motion(Motion::LineEnd, 1),
                8 => text.motion(Motion::FirstChar, 1),
                9 => text.delete_char(2),
                10 => text.delete_to_end(),
                11 => text.delete_line(1),
                12 => text.yank_line(2),
                13 => text.put(true, 2),
                14 => text.put(false, 1),
                15 => {
                    text.insert_after();
                    text.type_str(&typed);
                    text.normal();
                }
                16 => {
                    text.open_line(true);
                    text.type_str(&typed);
                    text.backspace();
                    text.normal();
                }
                17 => {
                    text.undo();
                }
                18 => {
                    text.redo();
                }
                _ => {
                    if text.undo() {
                        prop_assert!(text.redo());
                        prop_assert_eq!(text.text(), before);
                    }
                }
            }
            check(text.editor())?;
            // NORMAL: on a grapheme, never past the line's last.
            let (row, at) = text.editor().cursor();
            let line = text.editor().row(row);
            prop_assert!(line.is_empty() || at < line.len(), "past the end in NORMAL: {at} in {line:?}");
        }
        let mut steps = 0;
        while text.undo() {
            steps += 1;
            prop_assert!(steps < 1000);
        }
        prop_assert_eq!(text.text(), start);
    }
}

#[test]
fn a_paste_with_line_breaks_into_a_line_is_spaces() {
    let mut ed = Editor::line("a");
    ed.insert("b\r\nc\nd");
    assert_eq!(ed.text(), "ab c d");
    assert_eq!(ed.cursor(), (0, ed.text().len()));
}

#[test]
fn undo_takes_back_a_run_of_typing_at_once_and_redo_puts_it_back() {
    let mut ed = Editor::line("");
    ed.type_str("hello");
    ed.key(Chord::plain(Key::Left));
    ed.type_str("X");
    assert_eq!(ed.text(), "hellXo");
    assert!(ed.undo());
    assert_eq!(ed.text(), "hello");
    assert!(ed.undo());
    assert_eq!(ed.text(), "");
    assert!(ed.redo());
    assert_eq!(ed.text(), "hello");
}

#[test]
fn ctrl_k_cuts_to_the_end_and_ctrl_y_puts_it_back() {
    let mut ed = Editor::line("one two");
    ed.key(chord(Key::Char('a'), true, false));
    ed.key(chord(Key::Right, true, false));
    ed.key(chord(Key::Char('k'), true, false));
    assert_eq!(ed.text(), "one");
    ed.key(chord(Key::Char('a'), true, false));
    ed.key(chord(Key::Char('y'), true, false));
    assert_eq!(ed.text(), " twoone");
}
