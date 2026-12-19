//! The config provider: where the file is found, what wins, sections,
//! issues, reload and the saved state.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::Cell;
use std::path::Path;

use i3tui_config::{Config, ConfigProvider, ConfigSetter, Lookup, ReloadConfig, UseConfig};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Bus, Children, Cx, Element, Layout, Limits, Setter, Size, Stack, Text, component,
};
use i3tui_theme::{Theme, ThemeProvider, use_theme};
use ratatui_core::layout::Rect;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Pane {
    width: u32,
    title: String,
}

/// What the code sets on a pane: only what's `Some`.
#[derive(Serialize, Default)]
struct PaneProps {
    width: Option<u32>,
    title: Option<String>,
}

thread_local! {
    static SETTER: Cell<Option<Setter<Config>>> = const { Cell::new(None) };
    static BUS: Cell<Option<Bus>> = const { Cell::new(None) };
}

fn setter() -> Setter<Config> {
    SETTER
        .with(Cell::get)
        .unwrap_or_else(|| panic!("nothing took the setter"))
}

fn pane(cx: &mut Cx, id: &&'static str) -> Element {
    if let Some(set) = cx.use_config_setter() {
        SETTER.with(|s| s.set(Some(set)));
    }
    BUS.with(|b| b.set(Some(cx.use_bus())));
    let pane: Pane = cx.use_config(id);
    Text::new(format!("{id} {} {}", pane.width, pane.title)).into()
}

fn coded(cx: &mut Cx, _: &()) -> Element {
    let props = PaneProps {
        title: Some("code".into()),
        ..PaneProps::default()
    };
    let pane: Pane = cx.use_config_with("left", &props);
    Text::new(format!("coded {} {}", pane.width, pane.title)).into()
}

fn issues(cx: &mut Cx, _: &()) -> Element {
    let issues = cx.use_config_issues();
    Text::new(format!("{} issues", issues.len())).into()
}

/// Children one a line.
struct Lines;

impl Layout for Lines {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let height = u16::try_from(children.len()).unwrap_or(u16::MAX);
        limits.clamp(Size {
            width: limits.max.width,
            height,
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for (_, y) in (0..children.len()).zip(area.y..) {
            out.push(Rect::new(area.x, y, area.width, 1));
        }
    }
}

/// `children` one a line.
fn lines<const N: usize>(children: [Element; N]) -> Element {
    Element::from(children.into_iter().fold(Stack::new(), Stack::child)).layout(Lines)
}

fn panes(config: Config) -> Element {
    ConfigProvider::new(config)
        .child(lines([component(pane, "left"), component(pane, "right")]))
        .into()
}

fn write(path: &Path, text: &str) {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).unwrap_or_else(|err| panic!("{err}"));
    }
    std::fs::write(path, text).unwrap_or_else(|err| panic!("{err}"));
}

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"))
}

/// A lookup that looks only in `home` and `beside`, never your own
/// config folder.
fn lookup(home: &Path, beside: &Path) -> Lookup {
    Lookup::new("trading")
        .config_folder(Some(home.to_path_buf()))
        .beside(beside)
}

#[test]
fn the_flag_wins_then_the_config_folder_then_beside_the_app() {
    let dir = folder();
    let (home, beside) = (dir.path().join("home"), dir.path().join("app"));
    let flagged = dir.path().join("mine.toml");
    write(&beside.join("trading.toml"), "theme = \"tron\"\n");
    let found = |lookup: Lookup| Config::load(lookup).file().map(Path::to_path_buf);
    assert_eq!(
        found(lookup(&home, &beside)),
        Some(beside.join("trading.toml"))
    );
    write(&home.join("trading.toml"), "theme = \"amber\"\n");
    assert_eq!(
        found(lookup(&home, &beside)),
        Some(home.join("trading.toml"))
    );
    write(&flagged, "theme = \"mono\"\n");
    let args = ["--config".to_owned(), flagged.display().to_string()];
    let config = Config::load(lookup(&home, &beside).args(args));
    assert_eq!(config.file(), Some(flagged.as_path()));
    assert_eq!(config.theme().map(Theme::name), Some("mono"));
    // A flag names the one file: one that isn't there is an issue, and
    // nothing else is read in its place.
    let gone = Config::load(
        lookup(&home, &beside).flag(dir.path().join("gone.toml").display().to_string()),
    );
    assert_eq!(gone.file(), None);
    assert!(
        gone.issues()
            .iter()
            .any(|issue| issue.why.contains("isn't there")),
        "{:?}",
        gone.issues()
    );
}

#[test]
fn a_missing_file_is_an_issue_and_the_app_still_starts() {
    let dir = folder();
    let config = Config::load(lookup(&dir.path().join("a"), &dir.path().join("b")));
    assert_eq!(config.file(), None);
    let issues = config.issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].why.starts_with("no config file"), "{issues:?}");
    let mut t = TestApp::new(panes(config)).size(20, 2);
    assert_eq!(t.screen(), "left 0\nright 0");
    t.frame();
}

#[test]
fn code_wins_then_saved_state_then_sections_then_the_file_then_defaults() {
    let config = Config::from_toml("[components.left]\nwidth = 10\ntitle = \"file\"\n");
    let app = ConfigProvider::new(config).child(lines([
        component(coded, ()),
        ConfigProvider::section("left")
            .set("width", 20)
            .child(component(pane, "left"))
            .into(),
        component(pane, "right"),
    ]));
    let mut t = TestApp::new(app.into()).size(20, 3);
    assert_eq!(t.screen(), "coded 10 code\nleft 20 file\nright 0");
    // Saved state sits over the file and the sections, under the code.
    setter().save("left", "width", 30);
    t.frame();
    assert_eq!(t.screen(), "coded 30 code\nleft 30 file\nright 0");
    setter().forget("left");
    t.frame();
    assert_eq!(t.screen(), "coded 10 code\nleft 20 file\nright 0");
}

#[test]
fn a_nested_section_overrides_one_section_and_inherits_the_rest() {
    let config = Config::from_toml(
        "[components.desk.left]\nwidth = 1\ntitle = \"l\"\n[components.desk.right]\nwidth = 2\n",
    );
    let app = ConfigProvider::new(config).child(
        ConfigProvider::section("desk.left")
            .set("width", 5)
            .child(lines([
                component(pane, "desk.left"),
                component(pane, "desk.right"),
                ConfigProvider::section("desk.left")
                    .set("title", "inner")
                    .child(component(pane, "desk.left"))
                    .into(),
            ])),
    );
    let t = TestApp::new(app.into()).size(30, 3);
    assert_eq!(t.screen(), "desk.left 5 l\ndesk.right 2\ndesk.left 5 inner");
}

#[test]
fn a_reload_renders_only_the_sections_that_changed() {
    let dir = folder();
    let file = dir.path().join("trading.toml");
    write(
        &file,
        "[components.left]\nwidth = 1\n[components.right]\nwidth = 2\n",
    );
    let config = Config::load(lookup(&dir.path().join("none"), dir.path()));
    let mut t = TestApp::new(panes(config)).size(20, 2);
    t.frame();
    let (left, right) = (
        t.renders("root/Stack/pane[0]"),
        t.renders("root/Stack/pane[1]"),
    );
    write(
        &file,
        "[components.left]\nwidth = 7\n[components.right]\nwidth = 2\n",
    );
    setter().reload();
    t.frame();
    assert_eq!(t.screen(), "left 7\nright 2");
    assert_eq!(t.renders("root/Stack/pane[0]"), left + 1);
    assert_eq!(
        t.renders("root/Stack/pane[1]"),
        right,
        "its section didn't change"
    );
    // `:reload` comes by the bus.
    write(
        &file,
        "[components.left]\nwidth = 7\n[components.right]\nwidth = 9\n",
    );
    BUS.with(Cell::get)
        .unwrap_or_else(|| panic!("no bus"))
        .send(ReloadConfig);
    t.frame();
    assert_eq!(t.screen(), "left 7\nright 9");
    assert_eq!(
        t.renders("root/Stack/pane[0]"),
        left + 1,
        "its section didn't change"
    );
}

#[test]
fn bad_keys_and_types_are_issues_with_file_line_and_why() {
    let dir = folder();
    let file = dir.path().join("trading.toml");
    write(
        &file,
        "colours = 1\n\n[components.left]\nwidth = \"wide\"\ntitle = \"t\"\nhieght = 3\n",
    );
    let config = Config::load(lookup(&dir.path().join("none"), dir.path()));
    let app =
        ConfigProvider::new(config).child(lines([component(pane, "left"), component(issues, ())]));
    let mut t = TestApp::new(app.into()).size(20, 2);
    t.frame();
    // The bad width is left out, the good title kept.
    assert_eq!(t.screen(), "left 0 t\n3 issues");
    let issues = setter()
        .get()
        .map(|config| config.issues())
        .unwrap_or_default();
    let found: Vec<(Option<usize>, &str)> = issues
        .iter()
        .map(|issue| (issue.line, issue.key.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (Some(1), "colours"),
            (Some(4), "components.left.width"),
            (Some(6), "components.left.hieght"),
        ]
    );
    assert!(
        issues
            .iter()
            .all(|issue| issue.file.as_deref() == Some(file.as_path()))
    );
    assert!(issues[1].why.contains("invalid type"), "{}", issues[1]);
    assert_eq!(issues[2].why, "isn't a setting here");
}

#[test]
fn a_file_that_doesnt_parse_is_an_issue_on_its_line() {
    let config = Config::from_toml("theme = \"tron\"\n\n[components\n");
    let issues = config.issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].line, Some(3));
    assert_eq!(config.theme(), None);
    let config = Config::from_toml("theme = \"nope\"\npaths = 3\n");
    let keys: Vec<String> = config.issues().into_iter().map(|issue| issue.key).collect();
    assert_eq!(keys, ["paths", "theme"]);
}

#[test]
fn paths_expand_from_the_file_s_folder_and_bad_ones_are_issues() {
    let dir = folder();
    let file = dir.path().join("trading.toml");
    std::fs::create_dir_all(dir.path().join("sims")).unwrap_or_else(|err| panic!("{err}"));
    write(
        &file,
        "[paths]\nsims = \"sims\"\nhome = \"~\"\ndata = \"state/here\"\nbad = \"$I3TUI_NO_SUCH_VAR/x\"\ngone = \"nowhere\"\n",
    );
    let config = Config::load(lookup(&dir.path().join("none"), dir.path()));
    assert_eq!(config.path("sims"), Some(dir.path().join("sims").as_path()));
    assert_eq!(
        config.path("data"),
        Some(dir.path().join("state/here").as_path())
    );
    if let Some(home) = std::env::var_os("HOME") {
        assert_eq!(config.path("home"), Some(Path::new(&home)));
    }
    assert_eq!(config.path("bad"), None);
    let issues: Vec<(String, Option<usize>)> = config
        .issues()
        .into_iter()
        .map(|issue| (issue.key, issue.line))
        .collect();
    assert_eq!(
        issues,
        [
            ("paths.bad".to_owned(), Some(5)),
            ("paths.gone".to_owned(), Some(6)),
        ]
    );
}

#[test]
fn saved_state_goes_to_its_own_file_and_never_to_the_config() {
    let dir = folder();
    let file = dir.path().join("trading.toml");
    let text = "[paths]\ndata = \"data\"\n\n[components.left]\nwidth = 10\n";
    write(&file, text);
    let config = Config::load(lookup(&dir.path().join("none"), dir.path()));
    let state = dir.path().join("data").join("trading.state.toml");
    assert_eq!(config.state_file(), Some(state.as_path()));
    let mut t = TestApp::new(panes(config)).size(20, 2);
    setter().save("left", "width", 44);
    t.frame();
    assert_eq!(t.screen(), "left 44\nright 0");
    assert_eq!(std::fs::read_to_string(&file).ok().as_deref(), Some(text));
    let saved = std::fs::read_to_string(&state).unwrap_or_default();
    assert!(saved.contains("width = 44"), "{saved}");
    // The next start reads it back, over the file.
    let again = Config::load(lookup(&dir.path().join("none"), dir.path()));
    let t = TestApp::new(panes(again)).size(20, 2);
    assert_eq!(t.screen(), "left 44\nright 0");
    assert_eq!(std::fs::read_to_string(&file).ok().as_deref(), Some(text));
}

#[test]
fn a_state_file_that_would_be_the_config_is_refused() {
    let dir = folder();
    // `--config` names a file where the state file would go.
    let file = dir.path().join("trading.state.toml");
    let text = "[paths]\ndata = \".\"\n";
    write(&file, text);
    let config = Config::load(Lookup::new("trading").flag(file.display().to_string()));
    assert_eq!(config.state_file(), None);
    assert!(
        config
            .issues()
            .iter()
            .any(|issue| issue.key == "paths.data")
    );
    let mut t = TestApp::new(panes(config)).size(20, 2);
    setter().save("left", "width", 1);
    t.frame();
    assert_eq!(std::fs::read_to_string(&file).ok().as_deref(), Some(text));
}

#[cfg(unix)]
#[test]
fn a_pipe_at_the_config_path_is_refused_not_waited_on() {
    let dir = folder();
    let pipe = dir.path().join("trading.toml");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    if !made.is_ok_and(|done| done.success()) {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let at = pipe.clone();
    std::thread::spawn(move || {
        let config = Config::load(Lookup::new("trading").flag(at.display().to_string()));
        let _ = tx.send((config.file().map(Path::to_path_buf), config.issues()));
    });
    let got = rx.recv_timeout(std::time::Duration::from_secs(5));
    if got.is_err() {
        // Let the reader go before failing.
        let _ = std::fs::OpenOptions::new().write(true).open(&pipe);
    }
    let Ok((file, issues)) = got else {
        panic!("it waited on the pipe");
    };
    assert_eq!(file, None);
    assert!(
        issues
            .iter()
            .any(|issue| issue.file.as_deref() == Some(pipe.as_path())),
        "{issues:?}"
    );
}

fn theme_name(cx: &mut Cx, _: &()) -> Element {
    if let Some(set) = cx.use_config_setter() {
        SETTER.with(|s| s.set(Some(set)));
    }
    Text::new(use_theme(cx).name().to_owned()).into()
}

#[test]
fn the_theme_in_the_file_feeds_the_theme_provider_and_follows_a_reload() {
    let dir = folder();
    let file = dir.path().join("trading.toml");
    write(&file, "theme = \"amber\"\n");
    let config = Config::load(lookup(&dir.path().join("none"), dir.path()));
    let app = ThemeProvider::new(Theme::default())
        .child(ConfigProvider::new(config).child(component(theme_name, ())));
    let mut t = TestApp::new(app.into()).size(20, 1);
    t.frame();
    assert_eq!(t.screen(), "amber");
    write(&file, "theme = \"mono\"\n");
    setter().reload();
    t.frame();
    t.frame();
    assert_eq!(t.screen(), "mono");
}

#[test]
fn a_kept_theme_is_left_alone() {
    let config = Config::from_toml("theme = \"amber\"\n");
    let app = ThemeProvider::new(Theme::default()).child(
        ConfigProvider::new(config)
            .keep_theme()
            .child(component(theme_name, ())),
    );
    let mut t = TestApp::new(app.into()).size(20, 1);
    t.frame();
    assert_eq!(t.screen(), Theme::default().name());
}

#[test]
fn with_no_provider_a_section_is_its_defaults() {
    let t = TestApp::new(lines([component(pane, "left"), component(issues, ())])).size(20, 2);
    assert_eq!(t.screen(), "left 0\n0 issues");
}

#[test]
fn two_instances_saving_keep_what_each_saved() {
    let dir = folder();
    write(
        &dir.path().join("trading.toml"),
        "[paths]\ndata = \"data\"\n",
    );
    let load = || Config::load(lookup(&dir.path().join("none"), dir.path()));
    // Both start before either saves, as two copies of an app do.
    let (one, two) = (load(), load());
    let mut first = TestApp::new(panes(one)).size(20, 2);
    setter().save("left", "width", 44);
    first.frame();
    let mut second = TestApp::new(panes(two)).size(20, 2);
    setter().save("right", "width", 7);
    second.frame();
    let t = TestApp::new(panes(load())).size(20, 2);
    assert_eq!(t.screen(), "left 44\nright 7", "a save lost the other's");
}

#[test]
fn a_reload_of_a_half_written_file_keeps_the_config_read_before() {
    let dir = folder();
    let file = dir.path().join("trading.toml");
    write(&file, "[components.left]\nwidth = 3\n");
    let config = Config::load(lookup(&dir.path().join("none"), dir.path()));
    let width = |config: &Config| config.section("left").and_then(|s| s.get("width")).cloned();
    assert_eq!(width(&config), Some(toml::Value::Integer(3)));
    // An editor caught halfway through writing it.
    write(&file, "[components.left]\nwidth = ");
    let half = config.reloaded();
    assert_eq!(width(&half), Some(toml::Value::Integer(3)), "kept");
    let issues = half.issues();
    assert!(
        issues
            .iter()
            .any(|issue| issue.why.contains("doesn't parse")
                && issue.why.contains("read before is kept")),
        "{issues:?}"
    );
    // Once it's written, it reads as usual and the issue goes.
    write(&file, "[components.left]\nwidth = 8\n");
    let whole = half.reloaded();
    assert_eq!(width(&whole), Some(toml::Value::Integer(8)));
    assert_eq!(whole.issues(), Vec::new());
}

#[test]
fn a_save_waits_for_another_copy_of_the_app_saving_at_the_same_time() {
    let dir = folder();
    let file = dir.path().join("trading.toml");
    write(&file, "[paths]\ndata = \"data\"\n");
    let config = Config::load(lookup(&dir.path().join("none"), dir.path()));
    let state = dir.path().join("data").join("trading.state.toml");
    let lock = dir.path().join("data").join("trading.state.toml.lock");
    write(&lock, "");
    // Another copy holds the lock, and writes its save before letting go.
    let held = std::fs::File::open(&lock).unwrap_or_else(|err| panic!("{err}"));
    held.lock().unwrap_or_else(|err| panic!("{err}"));
    let other = {
        let state = state.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            std::fs::write(&state, "[right]\nwidth = 5\n").unwrap_or_else(|err| panic!("{err}"));
            drop(held);
        })
    };
    let mut t = TestApp::new(panes(config)).size(20, 2);
    setter().save("left", "width", 44);
    t.frame();
    other
        .join()
        .unwrap_or_else(|_| panic!("the other copy panicked"));
    let saved = std::fs::read_to_string(&state).unwrap_or_default();
    assert!(saved.contains("width = 44"), "{saved}");
    assert!(
        saved.contains("[right]"),
        "the other copy's save is kept: {saved}"
    );
}

#[test]
fn a_later_save_by_another_copy_isnt_undone_by_this_one_saving_something_else() {
    let dir = folder();
    write(
        &dir.path().join("trading.toml"),
        "[paths]\ndata = \"data\"\n",
    );
    let load = || Config::load(lookup(&dir.path().join("none"), dir.path()));
    let (one, two) = (load(), load());
    let mut first = TestApp::new(panes(one)).size(20, 2);
    let first_set = setter();
    let mut second = TestApp::new(panes(two)).size(20, 2);
    let second_set = setter();
    first_set.save("left", "width", 10);
    first.frame();
    // The other copy changes it after.
    second_set.save("left", "width", 20);
    second.frame();
    // This copy saves something else, and the other's change stays.
    first_set.save("right", "width", 3);
    first.frame();
    let t = TestApp::new(panes(load())).size(20, 2);
    assert_eq!(t.screen(), "left 20\nright 3");
}

#[test]
fn something_forgotten_and_then_saved_by_another_copy_stays_saved() {
    let dir = folder();
    write(
        &dir.path().join("trading.toml"),
        "[paths]\ndata = \"data\"\n",
    );
    let load = || Config::load(lookup(&dir.path().join("none"), dir.path()));
    let (one, two) = (load(), load());
    let mut first = TestApp::new(panes(one)).size(20, 2);
    let first_set = setter();
    let mut second = TestApp::new(panes(two)).size(20, 2);
    let second_set = setter();
    first_set.save("left", "width", 10);
    first.frame();
    first_set.forget("left");
    first.frame();
    second_set.save("left", "width", 20);
    second.frame();
    first_set.save("right", "width", 3);
    first.frame();
    let t = TestApp::new(panes(load())).size(20, 2);
    assert_eq!(t.screen(), "left 20\nright 3");
}

#[test]
fn a_reload_of_a_file_that_never_parsed_says_why_once() {
    let dir = folder();
    let file = dir.path().join("trading.toml");
    write(&file, "width = ");
    let config = Config::load(lookup(&dir.path().join("none"), dir.path()));
    write(&file, "[components.left]\nwidth = ");
    let again = config.reloaded();
    let issues = again.issues();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].line, Some(2), "about the text there now");
}
