//! Any command read back from how it is written is itself.

use i3tui_core::command::Command;

const TOKENS: &[&str] = &[
    "focus",
    "move",
    "left",
    "kill",
    "open",
    "program",
    "picker",
    "programs",
    "label",
    "notify",
    "info",
    "warn",
    "timer",
    "+5m",
    "-1h",
    "cancel",
    "mode",
    "--once",
    "\"",
    "\"a b\"",
    ";",
    "\\",
    "\\;",
    ",",
    "\\,",
    "x",
    "é",
    "日本",
    " ",
    "  ",
    "\t",
    "exec",
    "!",
    "/",
    "watch",
    "off",
    "bind",
    "unbind",
    "define",
    "$mod+h",
    "host",
    "cmdline",
    "pane",
    "set",
    "rename",
    "workspace",
    "to",
    "1",
    "scroll",
    "down",
    "half",
    "vs",
    "picker",
    "describe",
    "startup",
    "'",
    "\"x;y\"",
    "#",
    "q",
    "ls",
    "3",
    "\u{3000}",
    "\\\"",
    "a\\",
    "\"\"",
    "-",
    "+",
    "stop",
    "rank",
    "more",
    "session",
    "notices",
    "go",
    "0",
    "99999999999",
    "+0",
    "+1.5",
    "-90s",
    "+1h30",
    "child",
    "container",
    "number",
    "resize",
    "grow",
    "width",
    "tabbed",
    "layout",
    "v",
    "split",
    "sibling",
    "next",
    "--once\"",
    "\"mode\"",
];

#[test]
fn command_round_trip() {
    let mut seed: u64 = std::env::var("SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0x1234_5678);
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize
    };
    let mut bad = Vec::new();
    for _ in 0..1_000_000 {
        let n = 1 + next() % 6;
        let mut text = String::new();
        for i in 0..n {
            if i > 0 && next() % 3 != 0 {
                text.push(' ');
            }
            text.push_str(TOKENS[next() % TOKENS.len()]);
        }
        let Ok(command) = text.parse::<Command>() else {
            continue;
        };
        let shown = command.to_string();
        match shown.parse::<Command>() {
            Ok(again) if again == command => {}
            other => bad.push(format!("{text:?} -> {command:?} -> {shown:?} -> {other:?}")),
        }
    }
    bad.sort();
    bad.dedup();
    for b in bad.iter().take(40) {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} failures", bad.len());
}

/// `mode "x;y"z` reads as the mode `x;y"z` (the quote taken off its
/// start only), which is written back bare and cut at its `;`.
#[test]
fn a_mode_with_a_quote_inside_reads_back_as_itself() {
    for typed in [r#"mode "x;y"z"#, r#"mode "a b"c"#] {
        let command: Command = typed.parse().unwrap_or_else(|err| panic!("{typed}: {err}"));
        let shown = command.to_string();
        assert_eq!(
            shown.parse::<Command>().ok(),
            Some(command.clone()),
            "{typed} -> {command:?} -> {shown:?}"
        );
    }
}

fn reads_back(typed: &str) {
    let command: Command = typed.parse().unwrap_or_else(|err| panic!("{typed}: {err}"));
    let shown = command.to_string();
    assert_eq!(
        shown.parse::<Command>().ok(),
        Some(command.clone()),
        "{typed} -> {command:?} -> {shown:?}"
    );
}

/// A define or bind holding a chain, in a chain, keeps its chain whole.
#[test]
fn a_define_holding_a_chain_reads_back_as_itself() {
    for typed in [
        "notices ; define x vs",
        "notices ; bind q vs",
        "; define x vs; kill",
        "; bind q vs; kill",
        "notices; define x define y vs",
        "notices; define x bind q vs",
        r#"kill; define x "; notify info a; vs""#,
        r#"kill; define x "mode \"a b\"; vs"; kill"#,
        r#"kill; define x mode "a b"; vs"#,
        "define x vs",
        "bind q vs",
    ] {
        reads_back(typed);
    }
}

/// A text ending in a lone `\` is written so its `\` escapes no quote
/// that would read the rest of the chain into it.
#[test]
fn a_text_ending_in_a_backslash_reads_back_as_itself() {
    for typed in [
        r"open \;\ ;exec bind",
        r"open \;\ ; kill",
        r"rename workspace to \;\ ; kill",
        r"timer \;\ ; kill",
        r"mode \;\ ; kill",
        r#"label " \""#,
        r#"open " \"; kill"#,
        r#"open "a;b\""#,
        r"open a\ ; kill",
        r"open a\; ; kill",
        r"kill; define x open \;\ ; vs",
    ] {
        reads_back(typed);
    }
}

#[test]
fn a_timer_too_long_to_write_back_is_refused() {
    let typed = "timer +100000000000000000.5s";
    if let Ok(command) = typed.parse::<Command>() {
        let shown = command.to_string();
        assert_eq!(shown.parse::<Command>().ok(), Some(command), "{shown}");
    }
}
