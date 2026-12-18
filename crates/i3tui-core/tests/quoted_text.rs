//! A quoted text argument reads its escapes as i3 does: `\"` is a quote
//! and `\\` a backslash; any other `\` is kept.

use i3tui_core::command::Command;

fn read(typed: &str) -> Command {
    typed.parse().unwrap_or_else(|err| panic!("{typed}: {err}"))
}

#[test]
fn a_quoted_name_reads_its_escapes() {
    assert_eq!(
        read(r#"rename workspace to "say \"hi\"""#),
        Command::RenameWorkspace(r#"say "hi""#.to_owned())
    );
    assert_eq!(
        read(r#"label "a\\b""#),
        Command::Label(Some(r"a\b".to_owned()))
    );
    assert_eq!(
        read(r#"label "a\wb""#),
        Command::Label(Some(r"a\wb".to_owned()))
    );
    // Bare, nothing is read as an escape.
    assert_eq!(
        read(r#"label say \"hi\""#),
        Command::Label(Some(r#"say \"hi\""#.to_owned()))
    );
}

#[test]
fn a_text_with_quotes_and_backslashes_reads_back_as_itself() {
    for text in [
        r#"say "hi""#,
        r#""a""#,
        r#"a";b"#,
        r"a\",
        r#"a\"b"#,
        r#" "x" "#,
        r"\\",
        "a;b",
    ] {
        for command in [
            Command::RenameWorkspace(text.to_owned()),
            Command::Label(Some(text.to_owned())),
        ] {
            let shown = command.to_string();
            assert_eq!(
                shown.parse::<Command>().ok(),
                Some(command.clone()),
                "{command:?} -> {shown:?}"
            );
        }
    }
}

#[test]
fn a_workspace_name_in_the_config_reads_its_escapes() {
    let config = i3tui_core::config::Config::parse("workspace 2 \"say \\\"hi\\\"\"\n")
        .unwrap_or_else(|err| panic!("{err:?}"));
    assert_eq!(
        config.workspaces.get(&2).map(String::as_str),
        Some(r#"say "hi""#)
    );
}

#[test]
fn a_quoted_notice_loses_its_quotes_as_a_label_does() {
    use i3tui_core::command::Level;
    assert_eq!(
        read(r#"notify "build done""#),
        Command::Notify {
            level: Level::Info,
            text: "build done".to_owned()
        }
    );
    assert_eq!(
        read(r#"notify warn "say \"hi\"""#),
        Command::Notify {
            level: Level::Warn,
            text: r#"say "hi""#.to_owned()
        }
    );
    // Words quoted each are kept as written, as a label's are.
    assert_eq!(
        read(r#"notify "a" "b""#),
        Command::Notify {
            level: Level::Info,
            text: r#""a" "b""#.to_owned()
        }
    );
}

#[test]
fn a_notice_with_quotes_and_backslashes_reads_back_as_itself() {
    use i3tui_core::command::Level;
    for text in [
        r#"say "hi""#,
        r#""a""#,
        r#"a";b"#,
        r"a\",
        r#"a\"b"#,
        r#" "x" "#,
        r"\\",
        "a;b",
        "warn",
    ] {
        let command = Command::Notify {
            level: Level::Error,
            text: text.to_owned(),
        };
        let shown = command.to_string();
        assert_eq!(
            shown.parse::<Command>().ok(),
            Some(command.clone()),
            "{command:?} -> {shown:?}"
        );
    }
}

#[test]
fn a_mode_named_with_escaped_quotes_is_the_one_its_key_enters() {
    let text = "mode \"a \\\"b\\\"\" {\n    bindsym Escape mode \"default\"\n}\n";
    let Ok(config) = i3tui_core::config::Config::parse(text) else {
        panic!("the lines read");
    };
    let Ok(i3tui_core::command::Command::Mode(name)) =
        "mode \"a \\\"b\\\"\"".parse::<i3tui_core::command::Command>()
    else {
        panic!("the command reads");
    };
    assert_eq!(name, "a \"b\"");
    assert!(
        config.modes.contains_key(&name),
        "{:?}",
        config.modes.keys()
    );
}
