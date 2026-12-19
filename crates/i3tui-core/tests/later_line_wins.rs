//! A later line wins over an earlier one for the same key.

use i3tui_core::command::Command;
use i3tui_core::config::{Config, DEFAULT_MODE};
use i3tui_core::keys::Chord;

fn chord(text: &str) -> Chord {
    match text.parse() {
        Ok(chord) => chord,
        Err(err) => panic!("{text}: {err}"),
    }
}

fn runs(config: &str, key: &str) -> Option<Command> {
    let config = match Config::parse(config) {
        Ok(config) => config,
        Err(err) => panic!("reads: {err:?}"),
    };
    config.binding(DEFAULT_MODE, &chord(key)).cloned()
}

#[test]
fn a_later_mod_line_wins_over_an_alt_line_between() {
    // Three lines for one key ($mod is Alt): the last says kill.
    let got = runs(
        "bindsym $mod+F9 focus left\nbindsym Mod1+F9 focus right\nbindsym $mod+F9 kill",
        "$mod+F9",
    );
    assert_eq!(got, Some(Command::Kill));
}

#[test]
fn a_key_bound_after_an_alt_nop_stays_bound() {
    let got = runs(
        "bindsym $mod+F9 focus left\nbindsym Mod1+F9 nop\nbindsym $mod+F9 kill",
        "$mod+F9",
    );
    assert_eq!(got, Some(Command::Kill));
}

#[test]
fn a_later_mod_sequence_wins_over_an_alt_one_between() {
    let config = match Config::parse(
        "bindsym $mod+F9 g focus left\nbindsym Mod1+F9 g focus right\nbindsym $mod+F9 g kill",
    ) {
        Ok(config) => config,
        Err(err) => panic!("reads: {err:?}"),
    };
    let (_, exact) = config.sequence(DEFAULT_MODE, &[chord("$mod+F9"), chord("g")]);
    assert_eq!(exact, Some(&Command::Kill));
}

#[test]
fn a_mod_key_bound_before_set_mod_alt_stays_bound() {
    // `set $mod Alt` again (the default already is Alt) takes the
    // person's own $mod+h away.
    let got = runs("bindsym $mod+h kill\nset $mod Alt", "$mod+h");
    assert_eq!(got, Some(Command::Kill));
}

#[test]
fn a_mod_key_bound_before_set_mod_prefix_stays_bound() {
    let got = runs("bindsym $mod+h kill\nset $mod Ctrl+a", "$mod+h");
    assert_eq!(got, Some(Command::Kill));
}

#[test]
fn a_leader_key_that_ran_a_command_becomes_a_group_for_a_later_line() {
    use i3tui_core::config::Leader;
    use i3tui_core::keys::Key;
    let config = match Config::parse("leader a kill\nleader a b fullscreen toggle") {
        Ok(config) => config,
        Err(err) => panic!("reads: {err:?}"),
    };
    let a: Key = match "a".parse() {
        Ok(key) => key,
        Err(err) => panic!("a: {err}"),
    };
    let b: Key = match "b".parse() {
        Ok(key) => key,
        Err(err) => panic!("b: {err}"),
    };
    let Some(Leader::Group(_, keys)) = config.leader.get(&a) else {
        panic!("a is a group: {:?}", config.leader.get(&a));
    };
    assert!(matches!(keys.get(&b), Some(Leader::Run(_))));
}
