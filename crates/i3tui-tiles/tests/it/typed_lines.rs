//! Every typed line with a history or completions (the `:` line, a
//! pane's box, a finder's query) reads one model of both. For random
//! runs of keys (typing, Up and Down, Tab and Shift+Tab, edits, row
//! moves, Esc, Enter, opening again) the step through the history stays
//! within it, stepping forth past its newest gives the draft back, a
//! completion is always one of the line's completions as they are now,
//! Enter keeps exactly the line it shows in the history, and a line
//! opened again starts at its draft.

use std::borrow::Cow;

use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{
    Act, Component, Components, Keymaps, LineState, Manager, ModeMap, Outcome, PaneCtx, PaneView,
};
use proptest::prelude::*;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::hit_map::cases;
use crate::support::{Registry, close_overlays, i3_config, press, type_in};

/// A pane with a few commands of its own, completed by their names.
struct Boxed;

impl Component for Boxed {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("Boxed")
    }

    fn render(&mut self, _area: Rect, _buf: &mut Buffer, _pane: &PaneView<'_>) {}

    fn keymaps(&self) -> Keymaps {
        Keymaps {
            component: "boxed".to_owned(),
            modes: vec![ModeMap::new("normal", "NORMAL")],
        }
    }

    fn act(&mut self, _act: &Act, _pane: &mut PaneCtx<'_>) -> Outcome {
        Outcome::Handled
    }

    fn commands(&self) -> Vec<(String, String)> {
        ["go", "goal", "gone", "zap <n>", "zip"]
            .iter()
            .map(|usage| ((*usage).to_owned(), "does".to_owned()))
            .collect()
    }

    fn run(&mut self, _line: &str, _pane: &mut PaneCtx<'_>) -> Outcome {
        Outcome::Handled
    }
}

struct Host;

impl Components for Host {
    fn names(&self) -> Vec<String> {
        Registry.names()
    }

    fn default_name(&self) -> String {
        Registry.default_name()
    }

    fn title(&self, name: &str) -> Option<String> {
        Registry.title(name)
    }

    fn complete(&self, line: &str) -> Vec<(String, String)> {
        if line == "workspace 3" {
            return vec![("workspace 7".to_owned(), "completed".to_owned())];
        }
        Vec::new()
    }

    fn create(
        &mut self,
        name: &str,
        saved: Option<&serde_json::Value>,
    ) -> Option<Box<dyn Component>> {
        if name == "boxed" {
            return Some(Box::new(Boxed));
        }
        Registry.create(name, saved)
    }
}

/// Which line a run types in.
#[derive(Debug, Clone, Copy)]
enum Line {
    /// The `:` line.
    Colon,
    /// The focused pane's box.
    PaneBox,
    /// The picker's query.
    Finder,
}

impl Line {
    fn open(self, m: &mut Manager) {
        let command = match self {
            Self::Colon => "cmdline",
            Self::PaneBox => "pane-cmdline",
            Self::Finder => "picker",
        };
        assert!(m.run(command).is_ok(), "{command}");
    }

    /// The keys that step back and forth through its history.
    const fn steps(self) -> (&'static str, &'static str) {
        match self {
            Self::Finder => ("Ctrl+Up", "Ctrl+Down"),
            _ => ("Up", "Down"),
        }
    }
}

/// One thing done to the line.
#[derive(Debug, Clone)]
enum Do {
    Type(String),
    Back,
    Forth,
    Tab,
    ShiftTab,
    Key(&'static str),
    Esc,
    Enter,
    Reopen,
}

fn action() -> impl Strategy<Value = Do> {
    prop_oneof![
        3 => prop::sample::select(vec!["l", "la", "lay", "go", "z", "o", " ", "  ", "a"])
            .prop_map(|text| Do::Type(text.to_owned())),
        3 => Just(Do::Back),
        2 => Just(Do::Forth),
        2 => Just(Do::Tab),
        1 => Just(Do::ShiftTab),
        2 => prop::sample::select(vec![
            "BackSpace", "Left", "Right", "Home", "End", "Ctrl+w", "Ctrl+u", "Delete",
            "Ctrl+n", "Ctrl+p", "PageDown",
        ])
        .prop_map(Do::Key),
        1 => Just(Do::Esc),
        1 => Just(Do::Enter),
        1 => Just(Do::Reopen),
    ]
}

/// A manager with the boxed pane focused, its history holding `seeded`
/// lines typed into `line` before.
fn build(line: Line, seeded: &[&str]) -> Manager {
    let mut m = Manager::new(i3_config(), Box::new(Host));
    assert!(m.open(Some("boxed")).is_some(), "the pane opens");
    for text in seeded {
        line.open(&mut m);
        type_in(&mut m, text);
        press(&mut m, "Return");
        close_overlays(&mut m);
    }
    m
}

/// What the test knows of the step it started: the draft as it was.
#[derive(Debug, Default)]
struct Seen {
    draft: Option<(String, usize)>,
}

fn check_state(state: &LineState, seen: &mut Seen) -> Result<(), TestCaseError> {
    prop_assert!(
        state.depth <= state.matching,
        "stepped past the history: {state:?}"
    );
    if state.depth == 0 {
        prop_assert_eq!(&state.draft, &state.text, "at the draft: {:?}", state);
        if let Some((draft, cursor)) = seen.draft.take() {
            prop_assert_eq!(
                (state.text.as_str(), state.cursor),
                (draft.as_str(), cursor),
                "the draft given back: {:?}",
                state
            );
        }
    } else if let Some((draft, cursor)) = &seen.draft {
        prop_assert_eq!(
            (&state.draft, state.draft_cursor),
            (draft, *cursor),
            "the draft kept: {:?}",
            state
        );
    }
    // A completion put in the line: one of the line's completions as
    // they are now.
    if let Some((base, row)) = &state.completing
        && *base != state.text
    {
        prop_assert_eq!(state.depth, 0, "a completion is no step: {:?}", state);
        prop_assert_eq!(
            state.rows.get(*row),
            Some(&state.text),
            "a completion as it is now: {:?}",
            state
        );
    }
    if let Some(keeps) = &state.keeps {
        prop_assert!(!keeps.trim().is_empty(), "{state:?}");
        let lit = state.completing.as_ref().map_or(0, |(_, row)| *row);
        let row = state.rows.get(lit).map(|row| row.trim());
        prop_assert!(
            keeps == state.text.trim() || Some(keeps.as_str()) == row,
            "Enter keeps the line shown or the row lit: {state:?}"
        );
    }
    Ok(())
}

fn run(line: Line, seeded: &[&str], actions: &[Do]) -> Result<(), TestCaseError> {
    let mut m = build(line, seeded);
    line.open(&mut m);
    let (back, forth) = line.steps();
    let mut seen = Seen::default();
    for action in actions {
        let before = m.line_state();
        // An overlay other than the line (a command Enter ran opened it):
        // closed, and the line opened again.
        let Some(before) = before else {
            close_overlays(&mut m);
            line.open(&mut m);
            seen = Seen::default();
            continue;
        };
        match action {
            Do::Type(text) => type_in(&mut m, text),
            Do::Back => {
                press(&mut m, back);
                // A first step back (not a completion, as Up is on a `:`
                // line with something typed): the draft it left.
                let stepped = m.line_state().is_some_and(|state| state.depth > 0);
                if before.depth == 0 && stepped {
                    seen.draft = Some((before.text.clone(), before.cursor));
                }
            }
            Do::Forth => {
                press(&mut m, forth);
            }
            Do::Tab => {
                press(&mut m, "Tab");
            }
            Do::ShiftTab => {
                press(&mut m, "Shift+Tab");
            }
            Do::Key(key) => {
                press(&mut m, key);
            }
            Do::Esc => {
                press(&mut m, "Escape");
            }
            Do::Enter => {
                let history = m.typed_history(&before.what);
                press(&mut m, "Return");
                let after = m.typed_history(&before.what);
                if let Some(line) = &before.keeps {
                    prop_assert_eq!(
                        after.last(),
                        Some(line),
                        "Enter keeps the line shown: {:?}",
                        before
                    );
                } else {
                    prop_assert_eq!(after, history, "nothing kept: {:?}", before);
                }
            }
            Do::Reopen => {
                close_overlays(&mut m);
                line.open(&mut m);
                let Some(state) = m.line_state() else {
                    return Err(TestCaseError::fail("the line opens"));
                };
                prop_assert_eq!(
                    (state.depth, state.completing.is_some(), state.text.as_str()),
                    (0, false, ""),
                    "opened again at its draft: {:?}",
                    state
                );
            }
        }
        // A key that left the step (an edit, Tab) forgets the draft.
        let Some(state) = m.line_state() else {
            seen = Seen::default();
            continue;
        };
        if matches!(action, Do::Back | Do::Forth) {
            check_state(&state, &mut seen)?;
        } else {
            seen = Seen::default();
            check_state(&state, &mut seen)?;
        }
    }
    Ok(())
}

const SEEDS: &[&str] = &[
    "layout tabbed",
    "layout stacking",
    "go",
    "goal",
    "zap 3",
    "lay",
    "layout tabbed",
];

fn line() -> impl Strategy<Value = Line> {
    prop::sample::select(vec![Line::Colon, Line::PaneBox, Line::Finder])
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(48),
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_typed_line_s_history_and_completions_hold_to_what_it_shows(
        line in line(),
        seeded in proptest::sample::subsequence(SEEDS.to_vec(), 0..SEEDS.len()),
        actions in proptest::collection::vec(action(), 1..40),
    ) {
        run(line, &seeded, &actions)?;
    }
}

/// A history read from a session holds to the rules a typed line is
/// kept by: each line once, none blank, at most fifty.
#[test]
fn a_restored_history_is_held_to_the_rules_of_a_typed_one() {
    let m = build(Line::Colon, &[]);
    let mut state = m.state();
    let mut lines: Vec<String> = (0..80).map(|n| format!("line {}", n % 60)).collect();
    lines.push("   ".to_owned());
    state.histories.insert(":".to_owned(), lines);
    let mut again = build(Line::Colon, &[]);
    assert!(again.restore(state).is_ok(), "the session reads");
    let kept = again.typed_history(":");
    assert_eq!(kept.len(), 50, "{kept:?}");
    let once: std::collections::HashSet<&String> = kept.iter().collect();
    assert_eq!(once.len(), kept.len(), "each once: {kept:?}");
    assert!(kept.iter().all(|line| !line.trim().is_empty()));
}

/// Up past the oldest line and back: the line typed comes back, cursor
/// and all, not the empty line.
#[test]
fn stepping_back_down_gives_the_pane_box_its_draft() {
    let mut m = build(Line::PaneBox, &["goal", "gone"]);
    Line::PaneBox.open(&mut m);
    type_in(&mut m, "go");
    press(&mut m, "Left Up Up Up Down Down");
    let Some(state) = m.line_state() else {
        panic!("the box is open");
    };
    assert_eq!((state.text.as_str(), state.cursor), ("go", 1));
}

/// Tab in the `:` line, then an edit: the completion is let go, and the
/// menu is the edited line's.
#[test]
fn an_edit_after_tab_completes_from_the_edited_line() {
    let mut m = build(Line::Colon, &[]);
    Line::Colon.open(&mut m);
    type_in(&mut m, "layout");
    press(&mut m, "Tab");
    let Some(tabbed) = m.line_state() else {
        panic!("the line is open");
    };
    assert!(tabbed.completing.is_some(), "{tabbed:?}");
    press(&mut m, "BackSpace");
    let Some(edited) = m.line_state() else {
        panic!("the line is open");
    };
    assert_eq!(edited.completing, None, "{edited:?}");
    let shown = tabbed.text.trim_end().to_owned();
    let mut cut = shown.clone();
    cut.pop();
    assert_eq!(edited.text.trim_end(), cut.trim_end(), "{edited:?}");
}

fn click_at(m: &mut Manager, at: ratatui::layout::Position) {
    use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    let _ = m.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: at.x,
        row: at.y,
        modifiers: KeyModifiers::NONE,
    });
}

/// The area the last draw recorded for `target`, as debug text.
fn drawn_at(m: &Manager, target: &str) -> Option<Rect> {
    m.hit_areas()
        .into_iter()
        .find(|hit| hit.target == target)
        .map(|hit| hit.area)
}

/// A click on a row of the `:` line's menu runs that row, as a click on
/// a finder's row does; a click on the line typed in keeps it open.
#[test]
fn a_click_on_the_command_line_s_menu_runs_the_row_clicked() {
    let mut m = crate::support::manager();
    press(&mut m, "$mod+Return $mod+Return colon");
    type_in(&mut m, "layout tabbed");
    let _ = crate::support::screen(&mut m, 80, 24);
    let Some(line) = m.drawn_typing() else {
        panic!("the line drawn");
    };
    click_at(&mut m, line.as_position());
    assert!(m.overlay_open(), "a click on the line keeps it open");
    let shown = crate::support::screen(&mut m, 80, 24);
    // The menu's first row: the one above the line that lists the
    // command typed.
    let Some(y) = shown
        .lines()
        .position(|row| row.contains("layout tabbed") && !row.contains(':'))
    else {
        panic!("the menu's first row shown: {shown}");
    };
    let Some(x) = shown
        .lines()
        .nth(y)
        .and_then(|row| row.find("layout tabbed"))
    else {
        panic!("{shown}");
    };
    click_at(
        &mut m,
        ratatui::layout::Position::new(
            u16::try_from(x).unwrap_or_default(),
            u16::try_from(y).unwrap_or_default(),
        ),
    );
    assert!(!m.overlay_open(), "the row ran");
    let shown = crate::support::screen(&mut m, 80, 24);
    assert_eq!(
        m.typed_history(":").last().map(String::as_str),
        Some("layout tabbed"),
        "{shown}"
    );
}

/// A click on a completion of a pane's box puts it in the line, as Tab
/// would, and keeps the box open.
#[test]
fn a_click_on_a_pane_box_s_completion_puts_it_in_the_line() {
    let mut m = build(Line::PaneBox, &[]);
    Line::PaneBox.open(&mut m);
    type_in(&mut m, "g");
    let _ = crate::support::screen(&mut m, 60, 20);
    let Some(row) = drawn_at(&m, "Overlay(Row(1))") else {
        panic!("the second completion recorded: {:?}", m.hit_areas());
    };
    click_at(&mut m, row.as_position());
    let Some(state) = m.line_state() else {
        panic!("the box stays open");
    };
    assert_eq!(state.text, "goal", "{state:?}");
}

/// A pane's box on a floating pane: on its last row inside its lines,
/// as drawn, never over its lines.
#[test]
fn a_pane_box_on_a_floating_pane_is_inside_its_lines() {
    let mut m = build(Line::PaneBox, &[]);
    assert!(m.run("floating toggle").is_ok());
    let _ = crate::support::screen(&mut m, 60, 20);
    let Some(pane) = m.tree().focused() else {
        panic!("a pane focused");
    };
    let Some(inside) = m.drawn_inside(pane) else {
        panic!("the pane drawn");
    };
    Line::PaneBox.open(&mut m);
    type_in(&mut m, "g");
    let _ = crate::support::screen(&mut m, 60, 20);
    let Some(line) = m.drawn_typing() else {
        panic!("the box drawn");
    };
    assert_eq!(line.intersection(inside), line, "{line:?} in {inside:?}");
    assert_eq!(line.bottom(), inside.bottom(), "on its last row");
}

#[test]
fn a_line_longer_than_its_room_shows_where_it_is_typed() {
    for finder in [false, true] {
        let mut m = crate::support::manager();
        press(&mut m, "$mod+Return");
        if finder {
            assert!(m.run("picker open").is_ok());
        } else {
            press(&mut m, "colon");
        }
        type_in(&mut m, &format!("start{}the-end", "x".repeat(120)));
        let shown = crate::support::screen(&mut m, 80, 24);
        assert!(shown.contains("xthe-end"), "{finder}: {shown}");
        press(&mut m, "Home");
        let shown = crate::support::screen(&mut m, 80, 24);
        assert!(shown.contains("startxx"), "{finder}: {shown}");
    }
}

#[test]
fn a_click_on_what_the_host_completes_puts_it_in_the_line_and_runs_nothing() {
    let mut m = build(Line::Colon, &[]);
    Line::Colon.open(&mut m);
    type_in(&mut m, "workspace 3");
    let shown = crate::support::screen(&mut m, 80, 24);
    let Some((y, x)) = shown
        .lines()
        .enumerate()
        .find_map(|(y, row)| Some((y, row.find("workspace 7")?)))
    else {
        panic!("the completion shown: {shown}");
    };
    let cell = |n: usize| u16::try_from(n).unwrap_or_default();
    click_at(&mut m, ratatui::layout::Position::new(cell(x), cell(y)));
    assert_eq!(m.tree().current(), 1, "{shown}");
    let shown = crate::support::screen(&mut m, 80, 24);
    assert!(shown.contains(":workspace 7"), "{shown}");
}
