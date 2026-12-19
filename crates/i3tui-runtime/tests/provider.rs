//! The provider: the config read into units, bad entries kept as config
//! issues, and the hook rendering again as a unit changes.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

use i3tui_config::{Config, ConfigProvider, UseConfig};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_runtime::{Kind, Runtime, RuntimeProvider, State, UseRuntime};

// A component gets its props by reference whatever their size.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn issues(cx: &mut Cx, _: &()) -> Element {
    let issues = cx.use_config_issues();
    let keys: Vec<String> = issues.iter().map(|issue| issue.key.clone()).collect();
    Text::new(keys.join(" ")).into()
}

const BAD: &str = r#"
[services.ok]
command = "true"

[services.shell]
command = "python3 sim.py --fast"

[services.noargs]
command = "true"
args = "one two"

[services.typo]
command = "true"
restrat = "always"

[services.nocmd]
args = ["x"]

[scripts.where]
command = "true"
cwd = "/no/such/folder/here"

[plugins.ghost]
lang = "rust"

[plugins.later]
lang = "rune"
path = "later.rn"

[services]
plain = 3
"#;

#[test]
fn bad_entries_become_config_issues_and_the_rest_loads() {
    let rt = Runtime::new();
    let root: Element = ConfigProvider::new(Config::from_toml(BAD))
        .child(RuntimeProvider::new(rt.clone()).child(component(issues, ())))
        .into();
    let mut t = TestApp::new(root).size(400, 1);
    t.frame();
    t.frame();
    let screen = t.screen();
    for key in [
        "services.shell.command",
        "services.noargs.args",
        "services.typo.restrat",
        "services.nocmd",
        "scripts.where.cwd",
        "plugins.ghost",
        "plugins.later.lang",
        "services.plain",
    ] {
        assert!(screen.contains(key), "{key} in {screen}");
    }
    let names: Vec<String> = rt.units().into_iter().map(|u| u.name).collect();
    // The typo is only an issue, so that service still loads. The rest
    // can't run and are left out, all but the plug-ins, which show failed.
    assert_eq!(names, ["ghost", "later", "ok", "typo"]);
    assert_eq!(
        rt.unit("later").info().unwrap().kind,
        Kind::Plugin {
            lang: i3tui_runtime::Lang::Rune
        }
    );
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn state(cx: &mut Cx, _: &()) -> Element {
    let rt = cx.use_runtime();
    Text::new(rt.unit("job").state().name()).into()
}

#[cfg(unix)]
#[test]
fn the_hook_renders_again_as_a_unit_changes() {
    let rt = Runtime::new();
    let config = Config::from_toml("[scripts.job]\ncommand = \"sleep\"\nargs = [\"0.2\"]\n");
    let root: Element = ConfigProvider::new(config)
        .child(RuntimeProvider::new(rt.clone()).child(component(state, ())))
        .into();
    let mut t = TestApp::new(root).size(20, 1);
    t.frame();
    assert_eq!(t.screen().trim(), "stopped");
    let _ = rt.unit("job").run(&[]);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut seen = Vec::new();
    while std::time::Instant::now() < end {
        t.frame();
        let now = t.screen().trim().to_owned();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        if rt.unit("job").state() == State::Stopped && seen.len() > 1 {
            t.frame();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(seen.contains(&"running".to_owned()), "{seen:?}");
    assert_eq!(t.screen().trim(), "stopped");
}
