//! `${name}` in a config: `[paths]` keys, built-in names, environment
//! variables, fallbacks and path settings in a component's section.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::path::{Path, PathBuf};

use i3tui_config::{Config, ConfigPath, ConfigProvider, Issue, Lookup, UseConfig};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Text, component};
use serde::Deserialize;

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"))
}

fn write(path: &Path, text: &str) {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).unwrap_or_else(|err| panic!("{err}"));
    }
    std::fs::write(path, text).unwrap_or_else(|err| panic!("{err}"));
}

/// `text` as `trading.toml` in `dir`, loaded.
fn load(dir: &Path, text: &str) -> Config {
    let file = dir.join("trading.toml");
    write(&file, text);
    Config::load(Lookup::new("trading").flag(file.display().to_string()))
}

fn path(config: &Config, key: &str) -> PathBuf {
    config
        .path(key)
        .unwrap_or_else(|| panic!("no {key}: {:?}", config.issues()))
        .to_path_buf()
}

fn issue_on(config: &Config, key: &str) -> Issue {
    let issues = config.issues();
    issues
        .iter()
        .find(|issue| issue.key == key)
        .cloned()
        .unwrap_or_else(|| panic!("no issue on {key}: {issues:?}"))
}

#[test]
fn a_path_can_name_a_paths_key() {
    let dir = folder();
    let root = dir.path().display();
    let config = load(
        dir.path(),
        &format!(
            "[paths]\ndata = \"{root}/data\"\ndb = \"${{data}}/rss.db\"\nlogs = \"$data/logs\"\n"
        ),
    );
    assert_eq!(config.issues(), Vec::new());
    assert_eq!(path(&config, "db"), dir.path().join("data/rss.db"));
    assert_eq!(path(&config, "logs"), dir.path().join("data/logs"));
}

#[test]
fn paths_keys_can_name_each_other_in_any_order() {
    let dir = folder();
    std::fs::create_dir_all(dir.path().join("a/b/c")).unwrap_or_else(|err| panic!("{err}"));
    let root = dir.path().display();
    let config = load(
        dir.path(),
        &format!("[paths]\nc = \"${{b}}/c\"\nb = \"${{a}}/b\"\na = \"{root}/a\"\n"),
    );
    assert_eq!(config.issues(), Vec::new());
    assert_eq!(path(&config, "c"), dir.path().join("a/b/c"));
}

#[test]
fn a_cycle_is_an_issue_on_each_key_in_it_with_its_line() {
    let dir = folder();
    let config = load(
        dir.path(),
        "[paths]\na = \"${b}/x\"\nb = \"${a}/y\"\nself = \"${self}\"\n",
    );
    for (key, line) in [("paths.a", 2), ("paths.b", 3), ("paths.self", 4)] {
        let issue = issue_on(&config, key);
        assert!(issue.why.contains("a cycle"), "{issue}");
        assert_eq!(issue.line, Some(line), "{issue}");
        assert_eq!(
            issue.file.as_deref(),
            Some(dir.path().join("trading.toml").as_path())
        );
    }
    assert_eq!(config.path("a"), None);
}

#[test]
fn an_unknown_name_is_an_issue_on_its_line() {
    let dir = folder();
    let config = load(
        dir.path(),
        "theme = \"tron\"\n[paths]\nx = \"${i3tui_nope}/y\"\n",
    );
    let issue = issue_on(&config, "paths.x");
    assert_eq!(issue.why, "$i3tui_nope isn't set");
    assert_eq!(issue.line, Some(3));
}

#[test]
fn a_paths_key_wins_over_an_environment_variable() {
    let dir = folder();
    let root = dir.path().display();
    let config = load(
        dir.path(),
        &format!("[paths]\nHOME = \"{root}\"\nhere = \"${{HOME}}\"\nbare = \"$HOME\"\n"),
    );
    assert_eq!(config.issues(), Vec::new());
    assert_eq!(path(&config, "here"), dir.path());
    assert_eq!(path(&config, "bare"), dir.path());
    // `~` is still your home folder.
    let tilde = config.expand("~").unwrap_or_else(|why| panic!("{why}"));
    assert_eq!(Some(tilde.as_os_str()), std::env::var_os("HOME").as_deref());
}

#[test]
fn config_and_app_are_built_in() {
    let dir = folder();
    let config = load(dir.path(), "[paths]\ndata = \"${config}/${app}-data\"\n");
    assert_eq!(config.issues(), Vec::new());
    assert_eq!(path(&config, "data"), dir.path().join("trading-data"));
    assert_eq!(
        config.expand("${app}.log"),
        Ok(dir.path().join("trading.log"))
    );
    // They can't be set.
    let config = load(dir.path(), "[paths]\nconfig = \"/x\"\n");
    assert!(issue_on(&config, "paths.config").why.contains("built in"));
}

#[test]
fn a_fallback_is_used_skipped_and_can_hold_refs() {
    let dir = folder();
    let root = dir.path().display();
    let config = load(
        dir.path(),
        &format!(
            "[paths]\ndata = \"{root}/data\"\n\
             used = \"${{I3TUI_NO_SUCH_VAR:-/tmp}}\"\n\
             skipped = \"${{data:-/nowhere}}/x\"\n\
             nested = \"${{I3TUI_NO_SUCH_VAR:-${{data}}/n}}\"\n\
             home = \"${{I3TUI_NO_SUCH_VAR:-~}}\"\n\
             key = \"${{gone:-${{data}}}}/k\"\n"
        ),
    );
    assert_eq!(config.issues(), Vec::new());
    assert_eq!(path(&config, "used"), Path::new("/tmp"));
    assert_eq!(path(&config, "skipped"), dir.path().join("data/x"));
    assert_eq!(path(&config, "nested"), dir.path().join("data/n"));
    assert_eq!(path(&config, "key"), dir.path().join("data/k"));
    assert_eq!(
        Some(path(&config, "home").into_os_string()),
        std::env::var_os("HOME")
    );
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Rss {
    db: Option<ConfigPath>,
    title: String,
}

fn rss(cx: &mut Cx, _: &()) -> Element {
    let rss: Rss = cx.use_config("rss");
    let db = rss
        .db
        .map(|db| db.display().to_string())
        .unwrap_or_default();
    Text::new(format!("{db} {}", rss.title)).into()
}

#[test]
fn a_component_path_setting_expands_with_the_same_rules() {
    let dir = folder();
    let config = load(
        dir.path(),
        "[paths]\ndata = \"${config}/data\"\n[components.rss]\ndb = \"${data}/rss.db\"\ntitle = \"t\"\nlog = \"logs/${app}.log\"\n",
    );
    let want = dir.path().join("data/rss.db");
    let db = config.setting::<ConfigPath>("rss", "db");
    assert_eq!(
        db.map(|db| db.map(ConfigPath::into_path_buf)),
        Some(Ok(want.clone()))
    );
    let log = config.setting::<ConfigPath>("rss", "log");
    assert_eq!(
        log.map(|log| log.map(ConfigPath::into_path_buf)),
        Some(Ok(dir.path().join("logs/trading.log")))
    );
    assert!(config.setting::<ConfigPath>("rss", "gone").is_none());
    let app = ConfigProvider::new(config).child(component(rss, ()));
    let t = TestApp::new(app.into()).size(120, 1);
    assert_eq!(t.screen().trim_end(), format!("{} t", want.display()));
}

/// The rss section read, and every issue.
fn rss_issues(cx: &mut Cx, _: &()) -> Element {
    let _: Rss = cx.use_config("rss");
    let issues: Vec<String> = cx
        .use_config_issues()
        .iter()
        .map(ToString::to_string)
        .collect();
    Text::new(issues.join("|")).into()
}

#[test]
fn a_component_path_that_doesnt_expand_is_an_issue_on_its_line() {
    let dir = folder();
    let config = load(
        dir.path(),
        "[components.rss]\ntitle = \"t\"\ndb = \"${i3tui_nope}/rss.db\"\n",
    );
    let app = ConfigProvider::new(config).child(component(rss_issues, ()));
    let mut t = TestApp::new(app.into()).size(200, 1);
    t.frame();
    let screen = t.screen();
    assert!(
        screen.contains("trading.toml:3: components.rss.db:"),
        "{screen}"
    );
    assert!(screen.contains("$i3tui_nope isn't set"), "{screen}");
}

#[test]
fn the_example_configs_read_with_no_issues() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../i3tui-app/examples");
    for app in ["trading", "coding", "desktop"] {
        let file = examples.join(app).join(format!("{app}.toml"));
        let config = Config::load(Lookup::new(app).flag(file.display().to_string()));
        assert_eq!(config.issues(), Vec::new(), "{app}");
        let data = path(&config, "data");
        assert!(data.ends_with(format!("i3tui/{app}")), "{}", data.display());
    }
}
