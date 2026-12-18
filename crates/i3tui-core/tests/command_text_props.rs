//! Any text that reads as a command is written back as text that reads
//! as the same command, a chain's parts and a key's line too; and no
//! text, read as a command, a duration or a config, panics.

use i3tui_core::command::Command;
use i3tui_core::config::{Config, DEFAULT_MODE};
use i3tui_core::keys::Chord;
use proptest::prelude::*;

/// Words commands are made of, and the characters that read otherwise.
fn token() -> impl Strategy<Value = String> {
    prop_oneof![
        prop::sample::select(vec![
            "focus",
            "left",
            "child",
            "2",
            "move",
            "container",
            "to",
            "workspace",
            "number",
            "3",
            "\"4\"",
            "rename",
            "mode",
            "--once",
            "resize",
            "grow",
            "width",
            "10",
            "px",
            "or",
            "ppt",
            "layout",
            "toggle",
            "split",
            "tabbed",
            "label",
            "describe",
            "startup",
            "open",
            "notify",
            "warn",
            "timer",
            "+5m",
            "-1h30m",
            "cancel",
            "watch",
            "off",
            "/",
            "!",
            "exec",
            "host",
            "pane",
            "cmdline",
            "pane-cmdline",
            "set",
            "hints",
            "on",
            "bind",
            "unbind",
            "define",
            "$mod+x",
            "kill",
            "nop",
            "scroll",
            "up",
            "half",
            "picker",
            "floating",
            "enable",
            "fullscreen",
            "global",
            "kill",
            "window",
            ";",
            "\"",
            "\\",
            "#",
            "'",
            "=",
            "$x",
            "a;b",
            "a,b",
            ",",
            "\"a,b\"",
            "[class=x]",
            "\"a b\"",
            "\\\"",
            "é",
        ])
        .prop_map(str::to_owned),
        "[a-z\"\\\\;, #']{1,4}",
    ]
}

/// How a command starts, so most lines read as one.
fn start() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "",
        "mode",
        "mode --once",
        "label",
        "describe",
        "startup",
        "rename workspace to",
        "open",
        "notify",
        "notify error",
        "timer",
        "timer +5m",
        "timer -1h30m",
        "watch",
        "/",
        "!",
        "exec",
        "host",
        "pane",
        "cmdline",
        "pane-cmdline",
        "set",
        "bind $mod+x",
        "define x",
        "unbind",
        "picker",
        "kill;",
        "kill; mode",
        "; notify",
        "kill; label",
        "kill, label",
        "exec a,",
        "nop",
    ])
    .prop_map(str::to_owned)
}

fn line() -> impl Strategy<Value = String> {
    (start(), rest()).prop_map(|(start, rest)| format!("{start} {rest}"))
}

fn rest() -> impl Strategy<Value = String> {
    (
        proptest::collection::vec(token(), 1..8),
        proptest::collection::vec(
            prop::sample::select(vec![" ", "  ", ";", "; ", ",", ", "]),
            8,
        ),
    )
        .prop_map(|(tokens, gaps)| {
            let mut out = String::new();
            for (at, token) in tokens.iter().enumerate() {
                if at > 0 {
                    out.push_str(gaps[at % gaps.len()]);
                }
                out.push_str(token);
            }
            out
        })
}

proptest! {
    #[test]
    fn text_that_reads_as_a_command_is_written_back_as_the_same(text in line()) {
        if let Ok(command) = text.parse::<Command>() {
            let written = command.to_string();
            let again = written.parse::<Command>();
            prop_assert_eq!(again.as_ref(), Ok(&command), "{} written {}", text, written);
            // Bound to a key at run time, it is the same command.
            let mut config = Config::empty();
            if config.extend_lines(&format!("bindsym $mod+t {written}")).is_ok() {
                let chord: Chord = "$mod+t".parse().unwrap_or_else(|err| panic!("{err}"));
                let bound = config.binding(DEFAULT_MODE, &chord);
                prop_assert!(
                    bound.is_none() || bound == Some(&command),
                    "{} bound as {:?}",
                    written,
                    bound
                );
            }
        }
    }

    #[test]
    fn no_text_panics_as_a_command(text in "\\PC{0,40}") {
        if let Ok(command) = text.parse::<Command>() {
            let _ = command.to_string().parse::<Command>();
        }
    }

    #[test]
    fn no_text_panics_as_a_config(lines in proptest::collection::vec(line(), 0..6)) {
        let text = lines.join("\n");
        let _ = Config::load(&text);
        let _ = Config::parse(&format!("mode \"m\" {{\n{text}\n}}\n"));
    }
}
