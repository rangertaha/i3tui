//! Random edits keep the cursor on a grapheme boundary, and undo takes
//! the text back step by step to where it started.

use i3tui_text::{Editor, KeyName, Motion, Press, TextArea};
use proptest::prelude::*;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone)]
enum Op {
    Type(char),
    Insert(String),
    Press(Press),
    Motion(Motion),
    Place(usize, usize),
    Begin,
    Commit,
    PastEnd(bool),
    Undo,
    Redo,
}

/// Text that joins and splits graphemes: marks, ZWJ, flags, CRLF.
fn piece() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            Just("a"),
            Just("é"),
            Just("\u{301}"),
            Just("\u{200d}"),
            Just("👍"),
            Just("🏽"),
            Just("🇦"),
            Just("🇧"),
            Just(" "),
            Just("\n"),
            Just("\r"),
            Just("\t"),
            Just("字"),
            Just("_"),
            Just("."),
        ],
        0..6,
    )
    .prop_map(|parts| parts.concat())
}

fn key() -> impl Strategy<Value = KeyName> {
    prop_oneof![
        prop_oneof![
            Just('a'),
            Just('b'),
            Just('d'),
            Just('e'),
            Just('f'),
            Just('k'),
            Just('u'),
            Just('w'),
            Just('y'),
            Just('z'),
            Just('_'),
            Just('h'),
            Just('\u{301}')
        ]
        .prop_map(KeyName::Char),
        Just(KeyName::Backspace),
        Just(KeyName::Delete),
        Just(KeyName::Left),
        Just(KeyName::Right),
        Just(KeyName::Up),
        Just(KeyName::Down),
        Just(KeyName::Home),
        Just(KeyName::End),
    ]
}

fn motion() -> impl Strategy<Value = Motion> {
    prop_oneof![
        Just(Motion::Left),
        Just(Motion::Right),
        Just(Motion::Down),
        Just(Motion::Up),
        Just(Motion::WordNext),
        Just(Motion::WordBack),
        Just(Motion::WordEnd),
        Just(Motion::LineStart),
        Just(Motion::FirstChar),
        Just(Motion::LineEnd),
        Just(Motion::Top),
        Just(Motion::Bottom),
    ]
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => prop_oneof![Just('x'), Just('\u{301}'), Just('\n'), Just('🇦'), Just(' ')].prop_map(Op::Type),
        2 => piece().prop_map(Op::Insert),
        4 => (key(), any::<bool>(), any::<bool>()).prop_map(|(key, ctrl, alt)| {
            Op::Press(Press { key, ctrl, alt, shift: false })
        }),
        2 => motion().prop_map(Op::Motion),
        1 => (0usize..4, 0usize..40).prop_map(|(row, at)| Op::Place(row, at)),
        1 => Just(Op::Begin),
        1 => Just(Op::Commit),
        1 => any::<bool>().prop_map(Op::PastEnd),
        1 => Just(Op::Undo),
        1 => Just(Op::Redo),
    ]
}

fn on_a_boundary(editor: &Editor) -> Result<(), TestCaseError> {
    let (row, at) = editor.cursor();
    prop_assert!(row < editor.line_count());
    let line = editor.row(row);
    let boundary = at == line.len() || line.grapheme_indices(true).any(|(start, _)| start == at);
    prop_assert!(boundary, "{:?} at {}", line, at);
    if editor.single_line() {
        prop_assert_eq!(editor.line_count(), 1);
        prop_assert!(!editor.row(0).contains('\n'));
    }
    Ok(())
}

fn run(editor: &mut Editor, op: &Op) {
    match op {
        Op::Type(c) => editor.type_char(*c),
        Op::Insert(text) => editor.insert(text),
        Op::Press(press) => {
            editor.press(*press);
        }
        Op::Motion(motion) => editor.motion(*motion),
        Op::Place(row, at) => editor.place(*row, *at),
        Op::Begin => editor.begin(),
        Op::Commit => editor.commit(),
        Op::PastEnd(past) => editor.set_past_end(*past),
        Op::Undo => {
            editor.undo();
        }
        Op::Redo => {
            editor.redo();
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn the_cursor_stays_on_a_grapheme_boundary(
        start in piece(),
        single in any::<bool>(),
        ops in proptest::collection::vec(op(), 0..60),
    ) {
        let mut editor = if single { Editor::line(&start) } else { Editor::lines(&start) };
        on_a_boundary(&editor)?;
        for op in &ops {
            run(&mut editor, op);
            on_a_boundary(&editor)?;
        }
    }

    #[test]
    fn undo_takes_it_back_to_the_start_and_redo_forward_again(
        start in piece(),
        single in any::<bool>(),
        ops in proptest::collection::vec(op(), 0..60),
    ) {
        let mut editor = if single { Editor::line(&start) } else { Editor::lines(&start) };
        let first = editor.text();
        // Undo and redo are left out here: they'd only move along the
        // steps this undoes.
        for op in ops.iter().filter(|op| !matches!(op, Op::Undo | Op::Redo)) {
            // Ctrl+z and Alt+z are undo and redo too.
            if let Op::Press(press) = op
                && matches!(press.key, KeyName::Char('z' | '_'))
                && (press.ctrl || press.alt)
            {
                continue;
            }
            run(&mut editor, op);
        }
        let last = editor.text();
        let mut steps = 0;
        while editor.undo() {
            steps += 1;
            on_a_boundary(&editor)?;
            prop_assert!(steps <= 200);
        }
        prop_assert_eq!(editor.text(), first);
        while editor.redo() {
            on_a_boundary(&editor)?;
        }
        prop_assert_eq!(editor.text(), last);
    }
}

#[test]
fn a_count_of_any_size_is_taken_at_once() {
    let started = std::time::Instant::now();
    let mut area = TextArea::new("one\ntwo\nthree");
    area.motion(Motion::Down, usize::MAX);
    area.motion(Motion::Right, usize::MAX);
    area.yank_line(usize::MAX);
    area.put(true, usize::MAX);
    area.delete_char(usize::MAX);
    area.put(false, usize::MAX);
    area.delete_line(usize::MAX);
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}
