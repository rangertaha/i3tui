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

#[test]
fn a_mod_key_bound_before_set_mod_in_an_os_block_stays_bound() {
    let top = runs("bindsym $mod+h kill\nset $mod Ctrl+a\n", "$mod+h");
    let block = runs(
        "bindsym $mod+h kill\nos nix {\n    set $mod Ctrl+a\n}\n",
        "$mod+h",
    );
    assert_eq!(top, Some(Command::Kill));
    assert_eq!(block, top);
}

#[test]
fn a_key_bound_twice_in_one_os_block_is_said_at_its_lines() {
    let config =
        Config::parse("hints on\nos nix {\n    bindsym $mod+t kill\n    bindsym $mod+t kill\n}\n")
            .unwrap_or_else(|err| panic!("reads: {err:?}"));
    assert_eq!(config.doubled.len(), 1, "{:?}", config.doubled);
    assert!(
        config.doubled[0].starts_with("line 4: ") && config.doubled[0].contains("bound on line 3 "),
        "{:?}",
        config.doubled
    );
    let over = Config::parse("bindsym $mod+t kill\nos nix {\n    bindsym $mod+t kill\n}\n")
        .unwrap_or_else(|err| panic!("reads: {err:?}"));
    assert!(over.doubled.is_empty(), "{:?}", over.doubled);
}

#[test]
fn an_os_block_in_lines_added_at_run_time_is_read() {
    let mut config = Config::default();
    let read = config.extend_lines("os nix {\n    bindsym $mod+t kill\n}");
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(
        config.binding(DEFAULT_MODE, &chord("$mod+t")),
        Some(&Command::Kill)
    );
    // Read again over another text read under it.
    let read = config.extend("hints on\n");
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(
        config.binding(DEFAULT_MODE, &chord("$mod+t")),
        Some(&Command::Kill)
    );
    let mut config = Config::default();
    let read = config.extend_lines("os mac {\n    bindsym $mod+t kill\n}");
    assert!(read.is_ok(), "{read:?}");
    assert_ne!(
        config.binding(DEFAULT_MODE, &chord("$mod+t")),
        Some(&Command::Kill)
    );
}

#[test]
fn an_os_block_s_keys_stay_as_they_were_after_more_lines() {
    use i3tui_core::keys::Chord;
    let key = |config: &i3tui_core::config::Config, keys: &str| {
        let chord: Chord = keys.parse().unwrap_or_else(|_| unreachable!());
        config
            .binding(i3tui_core::config::DEFAULT_MODE, &chord)
            .map(ToString::to_string)
    };
    let held = "bindsym $mod+h kill\nos nix {\n    set $mod Ctrl+a\n}\n";
    let keypad = "bindsym $mod+KP_Subtract kill\nos nix {\n    bindsym $mod+KP_Subtract fullscreen toggle\n}\n";
    for (text, keys) in [(held, "$mod+h"), (keypad, "$mod+minus")] {
        let Ok(config) = i3tui_core::config::Config::parse(text) else {
            panic!("{text} reads");
        };
        let mut more = config.clone();
        assert!(more.extend("hints on\n").is_ok());
        assert_eq!(key(&more, keys), key(&config, keys), "{text}");
        let Ok(again) = config.clone().with_setting("os", "nix") else {
            panic!("os nix reads");
        };
        assert_eq!(key(&again, keys), key(&config, keys), "{text}");
    }
}

#[test]
fn os_blocks_read_as_their_lines_written_plainly_in_their_place() {
    // Each case: texts read one after another, with os blocks, then the
    // same lines written plainly where the blocks are (this is nix).
    let block = |lines: &str| format!("os nix {{\n{lines}}}\n");
    let cases: Vec<(Vec<String>, Vec<String>, &str)> = vec![
        (
            vec![
                format!("bindsym $mod+x nop\n{}", block("    bindsym $mod+h kill\n")),
                block("    set $mod Ctrl+a\n"),
            ],
            vec![
                "bindsym $mod+x nop\nbindsym $mod+h kill\n".to_owned(),
                "set $mod Ctrl+a\n".to_owned(),
            ],
            "$mod+h",
        ),
        (
            vec![format!(
                "bindsym Ctrl+KP_Add kill\n{}{}",
                block("    bindsym Ctrl+plus fullscreen toggle\n"),
                block("    bindsym Ctrl+KP_Add split h\n"),
            )],
            vec![
                "bindsym Ctrl+KP_Add kill\nbindsym Ctrl+plus fullscreen toggle\nbindsym Ctrl+KP_Add split h\n"
                    .to_owned(),
            ],
            "Ctrl+plus",
        ),
        (
            vec![
                format!("{}bindsym Ctrl+KP_Add kill\n", block("    bindsym F12 nop\n")),
                format!(
                    "bindsym Ctrl+plus fullscreen toggle\n{}",
                    block("    bindsym Ctrl+KP_Add split h\n")
                ),
            ],
            vec![
                "bindsym F12 nop\nbindsym Ctrl+KP_Add kill\n".to_owned(),
                "bindsym Ctrl+plus fullscreen toggle\nbindsym Ctrl+KP_Add split h\n".to_owned(),
            ],
            "Ctrl+plus",
        ),
        (
            vec![
                format!("{}bindsym $mod+h kill\n", block("    bindsym F12 nop\n")),
                block("    set $mod Ctrl+a\n"),
            ],
            vec![
                "bindsym F12 nop\nbindsym $mod+h kill\n".to_owned(),
                "set $mod Ctrl+a\n".to_owned(),
            ],
            "$mod+h",
        ),
    ];
    // An Alt key bound before a block sets `$mod` to another key stays
    // Alt, read in one text or in two.
    let alt = "bindsym Mod1+F9 kill\n";
    let plain = vec![format!("{alt}set $mod Ctrl+a\n")];
    let mut cases = cases;
    for keys in ["Mod1+F9", "$mod+F9"] {
        cases.push((
            vec![format!("{alt}{}", block("    set $mod Ctrl+a\n"))],
            plain.clone(),
            keys,
        ));
        cases.push((
            vec![alt.to_owned(), block("    set $mod Ctrl+a\n")],
            plain.clone(),
            keys,
        ));
        cases.push((
            vec![alt.to_owned(), "set $mod Ctrl+a\n".to_owned()],
            plain.clone(),
            keys,
        ));
    }
    let read = |texts: &[String], keys: &str| {
        let Ok(mut config) = Config::parse(&texts[0]) else {
            panic!("{} reads", texts[0]);
        };
        for text in &texts[1..] {
            assert!(config.extend(text).is_ok(), "{text}");
        }
        config
            .binding(DEFAULT_MODE, &chord(keys))
            .map(ToString::to_string)
    };
    for (blocks, plain, keys) in &cases {
        assert_eq!(read(blocks, keys), read(plain, keys), "{blocks:?}");
    }
}

#[test]
fn an_alt_key_stays_alt_when_os_picks_a_block_that_sets_mod() {
    let text = "bindsym Mod1+F9 kill\nos mac {\n    set $mod Ctrl+a\n}\n";
    let plain = runs("bindsym Mod1+F9 kill\nset $mod Ctrl+a\n", "Mod1+F9");
    assert_eq!(plain, Some(Command::Kill));
    let Ok(config) = Config::parse(&format!("os nix\n{text}")) else {
        panic!("{text} reads");
    };
    let Ok(mac) = config.with_setting("os", "mac") else {
        panic!("os mac reads");
    };
    assert_eq!(mac.binding(DEFAULT_MODE, &chord("Mod1+F9")).cloned(), plain);
    assert_eq!(mac.binding(DEFAULT_MODE, &chord("$mod+F9")), None);
    // Back on a system with no such block, Alt is `$mod` again.
    let Ok(nix) = mac.with_setting("os", "nix") else {
        panic!("os nix reads");
    };
    assert_eq!(
        nix.binding(DEFAULT_MODE, &chord("$mod+F9")),
        Some(&Command::Kill)
    );
}

#[test]
fn a_line_after_an_os_block_wins_over_it_as_any_later_line_does() {
    let block = runs(
        "os nix {\n    bindsym $mod+t kill\n}\nbindsym $mod+t split h\n",
        "$mod+t",
    );
    let plain = runs("bindsym $mod+t kill\nbindsym $mod+t split h\n", "$mod+t");
    assert_eq!(block, plain);
    // Yours over the default config's block for Windows.
    assert_eq!(
        runs("os win\nbindsym $mod+t kill\n", "$mod+t"),
        Some(Command::Kill)
    );
    // A variable a block sets is read after it, as one set plainly.
    assert_eq!(
        runs(
            "os nix {\n    set $t chart\n}\nbindsym $mod+u open $t\n",
            "$mod+u"
        ),
        Some(Command::Open(Some("chart".to_owned())))
    );
    // The system says which blocks are read: it is set outside them.
    assert!(Config::parse("os nix {\n    os mac\n}\n").is_err());
    assert!(Config::parse("os mac {\n    setting os nix\n}\n").is_err());
}
