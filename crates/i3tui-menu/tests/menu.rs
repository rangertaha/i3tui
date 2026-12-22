//! The menu run end to end in the app's test terminal: lines in, keys
//! typed, the answer printed and the exit code.
#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "tests write as they like"
)]

use i3tui_app::testing::Terminal;
use i3tui_menu::args::{self, Args, ModeName};
use i3tui_menu::menu::Answer;
use i3tui_menu::mode::Mode;
use i3tui_menu::{CANCELLED, PICKED, builder, finish, modes, setup};
use ratatui::crossterm::event::{KeyCode, KeyModifiers};

const LINES: &str = "firefox\nfiles\nterminal\nfirefox-esr\nmail\n";

/// The menu with `args`, `LINES` piped in, at 60 by 12.
fn start(args: &Args) -> (Terminal, Answer, Vec<Box<dyn Mode>>) {
    let (names, start) = args::modes(args, false);
    let mut modes = modes(&names, LINES.as_bytes()).unwrap();
    let setup = setup(args, &mut modes, start).unwrap();
    let (builder, answer) = builder(setup, None, &mut std::io::sink());
    let terminal = Terminal::app(builder, 60, 12).unwrap();
    (terminal, answer, modes)
}

fn typed(terminal: &mut Terminal, text: &str) {
    for c in text.chars() {
        terminal.key(KeyCode::Char(c), KeyModifiers::NONE);
    }
}

/// What the menu printed, and its exit code.
fn ended(answer: &Answer, modes: &mut [Box<dyn Mode>]) -> (String, u8) {
    let mut out = Vec::new();
    let code = finish(answer.take(), modes, &mut out, &mut std::io::sink());
    (String::from_utf8(out).unwrap(), code)
}

#[test]
fn typed_and_picked_it_prints_the_row() {
    let (mut terminal, answer, mut modes) = start(&Args::default());
    let screen = terminal.until(|s| s.contains("terminal"));
    assert!(screen.contains("5/5"), "{screen}");
    typed(&mut terminal, "fire");
    let screen = terminal.until(|s| s.contains("2/5"));
    let rows: Vec<&str> = screen.lines().skip(1).map(str::trim).collect();
    assert_eq!(rows[..2], ["▌firefox", "firefox-esr"], "{screen}");
    assert!(!screen.contains("mail"), "{screen}");
    terminal.key(KeyCode::Down, KeyModifiers::NONE);
    terminal.key(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(
        ended(&answer, &mut modes),
        ("firefox-esr\n".to_owned(), PICKED)
    );
}

#[test]
fn shift_enter_prints_what_was_typed() {
    let (mut terminal, answer, mut modes) = start(&Args::default());
    typed(&mut terminal, "fire fox");
    terminal.key(KeyCode::Enter, KeyModifiers::SHIFT);
    assert_eq!(
        ended(&answer, &mut modes),
        ("fire fox\n".to_owned(), PICKED)
    );
}

#[test]
fn enter_with_nothing_matching_prints_what_was_typed() {
    let (mut terminal, answer, mut modes) = start(&Args::default());
    typed(&mut terminal, "zzz");
    terminal.until(|s| s.contains("0/5"));
    terminal.key(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(ended(&answer, &mut modes), ("zzz\n".to_owned(), PICKED));
}

#[test]
fn esc_prints_nothing_and_exits_1() {
    let (mut terminal, answer, mut modes) = start(&Args::default());
    typed(&mut terminal, "q");
    terminal.key(KeyCode::Esc, KeyModifiers::NONE);
    assert_eq!(ended(&answer, &mut modes), (String::new(), CANCELLED));
    // No answer at all (a signal): the same.
    assert_eq!(ended(&answer, &mut modes), (String::new(), CANCELLED));
}

#[test]
fn the_prompt_lines_and_centre_show() {
    let args = Args {
        prompt: Some("open:".to_owned()),
        lines: Some(2),
        centred: true,
        ..Args::default()
    };
    let (terminal, _, _) = start(&args);
    let screen = terminal.screen();
    assert!(screen.contains("open:"), "{screen}");
    assert!(
        screen.contains("files") && !screen.contains("terminal"),
        "{screen}"
    );
    assert!(screen.contains('┌') && screen.contains('┘'), "{screen}");
}

#[test]
fn case_insensitive_matches_a_capital() {
    let args = Args {
        insensitive: true,
        ..Args::default()
    };
    let (mut terminal, answer, mut modes) = start(&args);
    typed(&mut terminal, "MAIL");
    terminal.until(|s| s.contains("1/5"));
    terminal.key(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(ended(&answer, &mut modes), ("mail\n".to_owned(), PICKED));
}

#[test]
fn tab_goes_to_the_next_mode_and_back() {
    let args = Args {
        modi: vec![ModeName::Dmenu, ModeName::Run],
        ..Args::default()
    };
    let (mut terminal, answer, mut modes) = start(&args);
    let screen = terminal.until(|s| s.contains("5/5 dmenu  run"));
    assert!(screen.contains("5/5"), "{screen}");
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    let screen = terminal.until(|s| s.contains("run:"));
    assert!(!screen.contains("5/5"), "{screen}");
    terminal.key(KeyCode::BackTab, KeyModifiers::SHIFT);
    terminal.until(|s| s.contains("5/5") && !s.contains("run:"));
    terminal.key(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(ended(&answer, &mut modes), ("firefox\n".to_owned(), PICKED));
}

#[test]
fn tab_with_one_mode_completes_the_row() {
    let (mut terminal, answer, mut modes) = start(&Args::default());
    typed(&mut terminal, "term");
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    typed(&mut terminal, " -e");
    terminal.key(KeyCode::Enter, KeyModifiers::CONTROL);
    assert_eq!(
        ended(&answer, &mut modes),
        ("terminal -e\n".to_owned(), PICKED)
    );
}
