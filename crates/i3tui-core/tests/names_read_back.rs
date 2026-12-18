//! A name is read the one way, as a command and as a config line, and a
//! command's name written back reads as itself in a chain and in a
//! config file.

use i3tui_core::command::{Command, Level, TimerArg};
use i3tui_core::config::Config;
use i3tui_core::keys::Chord;

fn read(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|err| panic!("{text}: {err}"))
}

fn again(command: &Command) -> Result<Command, String> {
    command
        .to_string()
        .parse()
        .map_err(|err| format!("{command}: {err}"))
}

#[test]
fn a_timer_s_line_in_quotes_keeps_its_spaces() {
    let timer = |exec: &str| {
        Command::Timer(TimerArg::Start {
            span: None,
            exec: Some(exec.to_owned()),
        })
    };
    assert_eq!("timer \" x \"".parse::<Command>(), Ok(timer(" x ")));
    assert_eq!(again(&timer(" ")), Ok(timer(" ")));
}

#[test]
fn a_quoted_word_s_escaped_quote_ends_no_word() {
    let config = read("mode \"say \\\" hi\" {\n    bindsym q kill\n}\n");
    assert!(
        config.modes.contains_key("say \" hi"),
        "{:?}",
        config.modes.keys()
    );
}

#[test]
fn a_notice_with_a_semicolon_reads_back_in_a_chain() {
    let chain = Command::Chain(vec![
        Command::Notify {
            level: Level::Info,
            text: "a; b".to_owned(),
        },
        Command::Kill,
    ]);
    assert_eq!(again(&chain), Ok(chain.clone()));
}

#[test]
fn a_name_with_a_quote_leaves_the_rest_of_a_chain_as_it_was() {
    let chain = Command::Chain(vec![Command::Mode("a\"b".to_owned()), Command::Kill]);
    assert_eq!(again(&chain), Ok(chain.clone()));
}

#[test]
fn a_name_bound_in_a_config_file_keeps_its_hash_and_last_backslash() {
    for name in ["a # b", "#", "a\\"] {
        let command = Command::Label(Some(name.to_owned()));
        let config = read(&format!("bindsym $mod+t {command}\nbindsym $mod+u kill\n"));
        let chord: Chord = "$mod+t".parse().unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(
            config.binding(i3tui_core::config::DEFAULT_MODE, &chord),
            Some(&command),
            "{command}"
        );
    }
}

#[test]
fn a_channel_s_name_and_description_read_as_any_name() {
    let config = read("channel \"red\" {\n    name a  b\n    description \"say \\\"hi\\\"\"\n}\n");
    let channel = config.channels.iter().find(|it| it.id == "red");
    assert_eq!(channel.map(|it| it.name.as_str()), Some("a  b"));
    assert_eq!(
        channel.map(|it| it.description.as_str()),
        Some("say \"hi\"")
    );
}

#[test]
fn an_intent_s_run_line_keeps_its_last_quote() {
    let config = read("intent View {\n    run chart-cli \"a b\"\n}\n");
    assert_eq!(
        config.intents.first().map(|it| it.run.as_str()),
        Some("chart-cli \"a b\"")
    );
}

#[test]
fn a_pane_s_own_command_is_named_without_its_quotes() {
    let config = read("pane \"terminal\" {\n    command \"gs\" kill\n}\n");
    let names: Vec<&str> = config
        .pane_commands
        .get("terminal")
        .into_iter()
        .flatten()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["gs"]);
}

#[test]
fn a_quoted_default_pane_is_its_name_and_reads_back() {
    let config = read("default_pane \"my pane\"\n");
    assert_eq!(config.default_pane.as_deref(), Some("my pane"));
    let shown = config
        .settings()
        .into_iter()
        .find(|it| it.name == "default_pane")
        .map(|it| it.value)
        .unwrap_or_default();
    let again = config
        .with_setting("default_pane", &shown)
        .unwrap_or_else(|err| panic!("{shown}: {err}"));
    assert_eq!(again.default_pane.as_deref(), Some("my pane"));
}

#[test]
fn a_workspace_s_name_i3_would_read_as_its_own_line_reads_back() {
    // `workspace 2 output HDMI` and `workspace 2 gaps inner 4` are i3's
    // lines, so a name starting so is written in quotes.
    for name in ["output", "output HDMI", "gaps", "gaps inner 4"] {
        let line = format!("workspace 2 {}\n", i3tui_core::command::arg(name));
        let config = read(&line);
        assert_eq!(
            config.workspaces.get(&2).map(String::as_str),
            Some(name),
            "{line}"
        );
    }
}
