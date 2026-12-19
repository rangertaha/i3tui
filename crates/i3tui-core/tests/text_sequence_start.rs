//! In a mode taking text, the start of a two-key sequence such as `jk`
//! is typed when what follows goes no further, as vim types a mapping's
//! start: a key that types nothing then does what it does.
use i3tui_core::keymap::{Bind, ModeMap, Reader, Step};
use i3tui_core::keys::Chord;

fn chord(text: &str) -> Chord {
    text.parse().unwrap_or_else(|err| panic!("{text}: {err}"))
}

fn input() -> ModeMap {
    ModeMap::new("input", "INPUT").text().binds([
        Bind::act("jk", "normal", "back to NORMAL"),
        Bind::act("Enter", "submit", "send the line"),
        Bind::act("Esc", "leave", "back to NORMAL"),
    ])
}

#[test]
fn a_started_sequence_then_enter_types_the_start_then_submits() {
    let mode = input();
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("j")), Step::Pending);
    let Step::TypedThen(text, then) = reader.feed(&mode, chord("Enter")) else {
        panic!("j typed, then Enter");
    };
    assert_eq!(text, "j");
    let Step::Act(act) = *then else {
        panic!("Enter acts: {then:?}");
    };
    assert_eq!(act.action, "submit");
    assert!(reader.is_idle());
}

#[test]
fn a_started_sequence_then_esc_types_the_start_then_leaves() {
    let mode = input();
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("j")), Step::Pending);
    let Step::TypedThen(text, then) = reader.feed(&mode, chord("Esc")) else {
        panic!("j typed, then Esc");
    };
    assert_eq!(text, "j");
    assert!(matches!(*then, Step::Act(ref act) if act.action == "leave"));
}

#[test]
fn a_started_sequence_then_an_unbound_key_still_types_the_start() {
    let mode = input();
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("j")), Step::Pending);
    let Step::TypedThen(text, then) = reader.feed(&mode, chord("Tab")) else {
        panic!("j typed, then Tab");
    };
    assert_eq!(text, "j");
    assert!(matches!(*then, Step::Unbound(ref keys) if keys == "Tab"));
}

#[test]
fn a_started_sequence_past_its_wait_is_typed() {
    let mode = input();
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("j")), Step::Pending);
    assert_eq!(reader.time_out(&mode), Some(Step::Typed("j".to_owned())));
    assert!(reader.is_idle());
}

#[test]
fn a_mode_taking_no_text_keeps_waiting_past_the_wait() {
    let mode = ModeMap::new("normal", "NORMAL").binds([Bind::act("gg", "top", "the top")]);
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("g")), Step::Pending);
    assert_eq!(reader.time_out(&mode), None);
    assert_eq!(reader.pending(), [chord("g")]);
}

#[test]
fn a_broken_start_then_a_bound_key_types_the_start_then_runs_it() {
    let mode = ModeMap::new("input", "INPUT").text().binds([
        Bind::act("gt", "tab-next", "the next tab"),
        Bind::act("q", "quit", "quit"),
    ]);
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("g")), Step::Pending);
    let Step::TypedThen(text, then) = reader.feed(&mode, chord("q")) else {
        panic!("g typed, then q");
    };
    assert_eq!(text, "g");
    assert!(matches!(*then, Step::Act(ref act) if act.action == "quit"));
    assert!(reader.is_idle());
}

#[test]
fn a_broken_start_whose_rest_is_a_sequence_runs_the_rest() {
    let mode = ModeMap::new("input", "INPUT").text().binds([
        Bind::act("abc", "one", "one"),
        Bind::act("bd", "two", "two"),
    ]);
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("a")), Step::Pending);
    assert_eq!(reader.feed(&mode, chord("b")), Step::Pending);
    let Step::TypedThen(text, then) = reader.feed(&mode, chord("d")) else {
        panic!("a typed, then bd");
    };
    assert_eq!(text, "a");
    assert!(matches!(*then, Step::Act(ref act) if act.action == "two"));
}

#[test]
fn a_start_past_its_wait_runs_a_bound_rest() {
    let mode = ModeMap::new("input", "INPUT")
        .text()
        .binds([Bind::act("abc", "one", "one"), Bind::act("b", "two", "two")]);
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("a")), Step::Pending);
    assert_eq!(reader.feed(&mode, chord("b")), Step::Pending);
    let Some(Step::TypedThen(text, then)) = reader.time_out(&mode) else {
        panic!("a typed, then b");
    };
    assert_eq!(text, "a");
    assert!(matches!(*then, Step::Act(ref act) if act.action == "two"));
}

#[test]
fn a_start_past_its_wait_keeps_a_rest_that_begins_a_sequence() {
    let mode = ModeMap::new("input", "INPUT").text().binds([
        Bind::act("abc", "one", "one"),
        Bind::act("bd", "two", "two"),
    ]);
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("a")), Step::Pending);
    assert_eq!(reader.feed(&mode, chord("b")), Step::Pending);
    assert_eq!(reader.time_out(&mode), Some(Step::Typed("a".to_owned())));
    assert_eq!(reader.pending(), [chord("b")]);
}
