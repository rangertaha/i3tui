//! A name written back reads as itself, wherever it is written: a
//! command's text, a chain, a key bound in a config file or at run time,
//! a config line naming a mode, a workspace or a kind of pane, and a
//! setting kept with `:set`. Names are made of what reads otherwise:
//! quotes, `\`, spaces, `;`, `,`, `$`, `#`, `'`, unicode, nothing.

use i3tui_core::command::{Command, Level, TimerArg, TimerSpan, arg, word_arg};
use i3tui_core::config::{Config, DEFAULT_MODE};
use i3tui_core::keys::Chord;
use proptest::prelude::*;

/// A name of the characters that read otherwise, or any printable text.
fn name() -> impl Strategy<Value = String> {
    let tricky = proptest::collection::vec(
        prop_oneof![
            Just('a'),
            Just('b'),
            Just(' '),
            Just('"'),
            Just('\\'),
            Just(';'),
            Just(','),
            Just('$'),
            Just('#'),
            Just('\''),
            Just('='),
            Just('{'),
            Just('}'),
            Just('+'),
            Just('-'),
            Just('/'),
            Just('!'),
            Just('é'),
            Just('字'),
        ],
        0..10,
    )
    .prop_map(String::from_iter);
    prop_oneof![tricky, "\\PC{0,8}"]
}

/// Each command that holds a name, given `name`; none where the name is
/// no such command's (empty, `command` for a mode).
fn with_name(name: &str) -> Vec<Command> {
    let some = || (!name.is_empty()).then(|| name.to_owned());
    let mut all = Vec::new();
    if let Some(name) = some() {
        all.extend([
            Command::RenameWorkspace(name.clone()),
            Command::Open(Some(name.clone())),
            Command::Label(Some(name.clone())),
            Command::Describe(Some(name.clone())),
            Command::Startup(Some(name.clone())),
            Command::Notify {
                level: Level::Warn,
                text: name.clone(),
            },
            Command::Timer(TimerArg::Start {
                span: None,
                exec: Some(name.clone()),
            }),
            Command::Timer(TimerArg::Start {
                span: Some(TimerSpan { up: true, secs: 90 }),
                exec: Some(name.clone()),
            }),
        ]);
        if name != "command" {
            all.extend([Command::Mode(name.clone()), Command::ModeOnce(name)]);
        }
    }
    all
}

fn reads_back(command: &Command) -> Result<(), TestCaseError> {
    let text = command.to_string();
    let again = text.parse::<Command>();
    prop_assert_eq!(again.as_ref(), Ok(command), "written {}", text);
    Ok(())
}

fn bound(config: &Config, mode: &str, key: &str) -> Option<Command> {
    let chord: Chord = key.parse().ok()?;
    config.binding(mode, &chord).cloned()
}

proptest! {
    #[test]
    fn a_command_s_name_reads_back(name in name()) {
        for command in with_name(&name) {
            reads_back(&command)?;
            // In a chain, first and after another.
            reads_back(&Command::Chain(vec![command.clone(), Command::Kill]))?;
            reads_back(&Command::Chain(vec![Command::Kill, command.clone()]))?;
        }
    }

    #[test]
    fn a_command_s_name_reads_back_after_a_comma(name in name()) {
        for command in with_name(&name) {
            // i3's `,` chains as `;` does: a `,` in the name is quoted.
            let text = format!("kill, {command:#}");
            let again = text.parse::<Command>();
            let chain = Command::Chain(vec![Command::Kill, command.clone()]);
            prop_assert_eq!(again.as_ref(), Ok(&chain), "written {}", text);
        }
    }

    #[test]
    fn a_command_s_name_reads_back_bound_to_a_key(name in name()) {
        // Names one line can hold: a config file is cut into lines.
        prop_assume!(!name.contains(char::is_control));
        for command in with_name(&name) {
            // At run time, the line read as it is.
            let mut config = Config::empty();
            let line = format!("bindsym $mod+t {command}");
            prop_assert_eq!(config.extend_lines(&line), Ok(()), "{}", line);
            prop_assert_eq!(bound(&config, DEFAULT_MODE, "$mod+t"), Some(command.clone()), "{}", line);
            // In a config file, its comments and its `\` at an end read.
            let text = format!("mode \"m\" {{\n    bindsym t {command}\n}}\n");
            let config = Config::parse(&text);
            prop_assert!(config.is_ok(), "{}: {:?}", text, config);
            let config = config.unwrap_or_else(|_| Config::empty());
            prop_assert_eq!(bound(&config, "m", "t"), Some(command), "{}", text);
        }
    }

    #[test]
    fn a_name_on_a_config_line_reads_back(name in name()) {
        prop_assume!(!name.is_empty() && !name.contains(char::is_control));
        // A name the rest of its line gives, and one that is a word of it.
        let written = arg(&name);
        let word = word_arg(&name);
        let read = |text: &str| {
            let config = Config::parse(text);
            prop_assert!(config.is_ok(), "{}: {:?}", text, config);
            Ok(config.unwrap_or_else(|_| Config::empty()))
        };
        if !matches!(name.as_str(), "command" | "home") {
            let config = read(&format!("mode {word} {{\n    bindsym t kill\n}}\n"))?;
            prop_assert!(config.modes.contains_key(&name), "mode {}", word);
        }
        let config = read(&format!("workspace 2 {written}\n"))?;
        prop_assert_eq!(config.workspaces.get(&2), Some(&name), "workspace 2 {}", written);
        let config = read(&format!("pane {word} {{\n    min_width 7\n}}\n"))?;
        prop_assert_eq!(config.pane_min_size(&name).0, 7, "pane {}", word);
        let config = read(&format!("timer {{\n    text {written}\n}}\n"))?;
        prop_assert_eq!(&config.timer.text, &name, "text {}", written);
        let config = read(&format!("passthrough {word}\n"))?;
        prop_assert!(config.passthrough.iter().any(|(program, _)| *program == name));
        if name.chars().count() <= 64 {
            let text = format!(
                "channel {word} {{\n    name {written}\n    description {written}\n}}\n"
            );
            let config = read(&text)?;
            let channel = config.channels.iter().find(|channel| channel.id == name);
            prop_assert!(channel.is_some(), "{}", text);
            prop_assert_eq!(channel.map(|it| it.name.clone()), Some(name.clone()));
            prop_assert_eq!(channel.map(|it| it.description.clone()), Some(name.clone()));
        }
        let text = format!("intent {word} {{\n    run {written}\n}}\n");
        let config = read(&text)?;
        prop_assert!(
            config.intents.iter().any(|it| it.intent == name && it.run == name),
            "{}",
            text
        );
        let text = format!("pane \"p\" {{\n    command {word} kill\n}}\n");
        let config = read(&text)?;
        prop_assert!(
            config
                .pane_commands
                .get("p")
                .is_some_and(|commands| commands.iter().any(|(known, _)| *known == name)),
            "{}",
            text
        );
    }

    #[test]
    fn a_setting_kept_reads_back_as_it_was_set(value in name(), which in 0usize..64) {
        let base = Config::default();
        let settings = base.settings();
        let setting = &settings[which % settings.len()];
        let value = value.trim();
        prop_assume!(!value.is_empty());
        let Ok(set) = base.with_setting(setting.name, value) else {
            return Ok(());
        };
        let now = |config: &Config| {
            config
                .settings()
                .into_iter()
                .find(|it| it.name == setting.name)
                .map(|it| it.value)
        };
        // As the host keeps it in the config file, and reads it next time.
        let kept = format!("setting {} {value}\n", setting.name);
        let again = Config::parse(&kept);
        prop_assert!(again.is_ok(), "{}: {:?}", kept, again);
        prop_assert_eq!(now(&again.unwrap_or_else(|_| Config::empty())), now(&set), "{}", kept);
        // The value shown, set again, is the same.
        let shown = now(&set).unwrap_or_default();
        let twice = set.with_setting(setting.name, &shown);
        prop_assert!(twice.is_ok(), "{} {}: {:?}", setting.name, shown, twice);
        prop_assert_eq!(now(&twice.unwrap_or_else(|_| Config::empty())), now(&set));
    }
}
