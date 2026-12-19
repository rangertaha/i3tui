//! One key, however a config writes it and however a terminal reports
//! it, is one binding on every path the config binds keys on: `bindsym`,
//! a sequence's first key, the leader, `map`, `passthrough` and the
//! timer's `unlock`. Both sides go through `Chord::normal`, so each
//! lookup is an exact match.
//!
//! The tiles crate's `key_spellings` presses the same table through the
//! terminal's events; this one stays in the config.

use i3tui_core::command::Command;
use i3tui_core::config::{Config, DEFAULT_MODE, Leader};
use i3tui_core::keymap::{Bind, ModeMap, Reader, Step};
use i3tui_core::keys::{Chord, Key};

/// A key as a terminal reports it, before it is made normal.
fn reported(key: char, shift: bool) -> Chord {
    Chord {
        shift,
        ..Chord::plain(Key::Char(key))
    }
}

/// Each key: how a config writes it, and how terminals report it.
fn spellings() -> Vec<(&'static [&'static str], Vec<Chord>)> {
    vec![
        (
            &["Shift+1", "!", "exclam"],
            vec![
                reported('1', true),
                reported('!', false),
                reported('!', true),
            ],
        ),
        (
            &["Shift+semicolon", ":", "colon"],
            vec![
                reported(';', true),
                reported(':', false),
                reported(':', true),
            ],
        ),
        (
            &["KP_Add", "plus", "+", "Shift+equal"],
            vec![reported('+', false), reported('=', true)],
        ),
        (
            &["Return", "KP_Enter"],
            vec![
                Chord::plain(Key::Enter),
                Chord {
                    ctrl: true,
                    ..Chord::plain(Key::Char('m'))
                },
            ],
        ),
        (
            &["W", "Shift+w", "Shift+W"],
            vec![
                reported('W', false),
                reported('W', true),
                reported('w', true),
            ],
        ),
    ]
}

fn config(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|err| panic!("{text:?}: {err}"))
}

#[test]
fn every_spelling_of_a_key_is_one_binding_on_every_path() {
    let run = Command::Kill;
    for (written, presses) in spellings() {
        for word in written {
            let bound = config(&format!(
                "mode \"x\" {{\n    bindsym {word} kill\n    bindsym {word} q workspace 3\n}}\nleader {word} kill\nmap probe.normal {word} act\ntimer {{\n    unlock {word}\n}}\n"
            ));
            let mut mode = ModeMap::new("normal", "NORMAL");
            for map in &bound.maps {
                mode.remap(&map.keys, &map.action);
            }
            for press in &presses {
                let q = Chord::plain(Key::Char('q'));
                assert_eq!(bound.binding("x", press), Some(&run), "{word}, {press}");
                assert!(
                    bound.sequence("x", &[*press]).0
                        && bound.sequence("x", &[*press, q]).1.is_some(),
                    "{word} q, {press} q"
                );
                let key = press.leader_key();
                assert!(
                    matches!(
                        key.and_then(|key| bound.leader.get(&key)),
                        Some(Leader::Run(Command::Kill))
                    ),
                    "leader {word}, {press}: {key:?}"
                );
                let step = Reader::default().feed(&mode, *press);
                assert!(
                    matches!(&step, Step::Act(act) if act.action == "act"),
                    "map {word}, {press}: {step:?}"
                );
                assert_eq!(bound.timer.unlock, Some(press.normal()), "unlock {word}");
            }
        }
    }
}

#[test]
fn every_spelling_of_a_shifted_digit_under_mod_is_one_binding() {
    // With `$mod` as Alt, as the manager reads an Alt key: Alt taken off
    // and `$mod` put on.
    let under_alt = |raw: Chord| Chord { alt: false, ..raw }.under_mod();
    let alt = |key, shift| Chord {
        alt: true,
        ..reported(key, shift)
    };
    let presses = [alt('1', true), alt('!', false), alt('!', true)];
    for word in [
        "$mod+Shift+1",
        "Mod1+Shift+1",
        "Alt+Shift+1",
        "Mod1+exclam",
        "Alt+!",
    ] {
        let bound = config(&format!(
            "bindsym {word} kill\nbindsym {word} q workspace 3\npassthrough vim {word}\n"
        ));
        for press in presses.map(under_alt) {
            assert_eq!(
                bound.binding(DEFAULT_MODE, &press),
                Some(&Command::Kill),
                "{word}, {press}"
            );
            assert!(
                bound.sequence(DEFAULT_MODE, &[press]).0,
                "{word} q, {press}"
            );
            assert!(bound.passes("vim", &press), "passthrough {word}, {press}");
        }
    }
    // With a prefix `$mod`, Alt is a key of its own and `$mod` the key
    // pressed after the prefix.
    for word in ["Alt+Shift+1", "Alt+exclam", "Mod1+!"] {
        let bound = config(&format!("set $mod Ctrl+a\nbindsym {word} kill\n"));
        for press in presses {
            assert_eq!(
                bound.binding(DEFAULT_MODE, &press),
                Some(&Command::Kill),
                "{word}, {press}"
            );
        }
    }
    let bound = config("set $mod Ctrl+a\nbindsym $mod+Shift+1 kill\n");
    for press in [
        reported('1', true),
        reported('!', false),
        reported('!', true),
    ] {
        assert_eq!(
            bound.binding(DEFAULT_MODE, &press.under_mod()),
            Some(&Command::Kill),
            "{press}"
        );
    }
}

#[test]
fn a_component_s_own_keys_are_read_by_the_same_form() {
    let mode = ModeMap::new("normal", "NORMAL").binds([Bind::act("Shift+1", "bang", "")]);
    for press in [
        reported('1', true),
        reported('!', false),
        reported('!', true),
    ] {
        let step = Reader::default().feed(&mode, press);
        assert!(
            matches!(&step, Step::Act(act) if act.action == "bang"),
            "{press}: {step:?}"
        );
    }
}
