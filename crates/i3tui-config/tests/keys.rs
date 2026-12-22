//! `[keys]` and each component's `keys`: the keys a person gives
//! components' actions in place of their own.

use i3tui_config::Config;
use i3tui_kernel::{KeyAction, KeyEvent};

const LIST: &[KeyAction] = &[
    KeyAction::new("next", &["j", "Down"], "the row below"),
    KeyAction::new("prev", &["k", "Up"], "the row above"),
];

fn heard(config: &Config, id: Option<&str>, name: &str) -> Option<String> {
    let key = KeyEvent::parse(name).ok()?;
    let heard = config.keymap().translate("List", id, LIST, &key)?;
    Some(format!("{:?}", heard.code))
}

#[test]
fn keys_remap_a_kind_and_one_component_by_its_id() {
    let config = Config::from_toml(
        r#"
[keys.list]
next = ["n", "Ctrl-n"]
prev = "p"

[components.desk.hosts.keys]
next = "Ctrl-j"
"#,
    );
    assert!(config.issues().is_empty(), "{:?}", config.issues());
    assert_eq!(heard(&config, None, "n").as_deref(), Some("Char('j')"));
    assert_eq!(heard(&config, None, "Ctrl-n").as_deref(), Some("Char('j')"));
    assert_eq!(heard(&config, None, "p").as_deref(), Some("Char('k')"));
    assert_eq!(heard(&config, None, "j"), None, "taken away");
    let hosts = Some("desk.hosts");
    assert_eq!(
        heard(&config, hosts, "Ctrl-j").as_deref(),
        Some("Char('j')")
    );
    assert_eq!(
        heard(&config, hosts, "n").as_deref(),
        Some("Char('n')"),
        "its own, not its kind's"
    );
    assert_eq!(
        heard(&config, hosts, "p").as_deref(),
        Some("Char('k')"),
        "its kind's for the rest"
    );
}

#[test]
fn a_key_that_doesnt_read_is_an_issue_and_remaps_nothing() {
    let config = Config::from_toml(
        r#"
[keys.list]
next = ["n", "Hyper-q"]
prev = 3
"#,
    );
    let issues: Vec<(String, String)> = config
        .issues()
        .into_iter()
        .map(|issue| (issue.key, issue.why))
        .collect();
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert!(
        issues
            .iter()
            .any(|(k, why)| k == "keys.list.next" && why.contains("Hyper-q")),
        "{issues:?}"
    );
    assert!(
        issues
            .iter()
            .any(|(k, why)| k == "keys.list.prev" && why.contains("integer")),
        "{issues:?}"
    );
    assert!(config.keymap().is_empty());
}
