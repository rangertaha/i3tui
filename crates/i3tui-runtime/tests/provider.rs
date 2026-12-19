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
run = "true"

[services.shell]
run = "python3 sim.py --fast"

[services.noargs]
run = "true"
args = "one two"

[services.typo]
run = "true"
restrat = "always"

[services.nocmd]
args = ["x"]

[scripts.where]
run = "true"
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
        "services.shell.run",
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
    let config = Config::from_toml("[scripts.job]\nrun = \"sleep\"\nargs = [\"0.2\"]\n");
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

#[test]
fn a_choice_of_programs_and_a_plugin_short_form_read() {
    let doc: toml::Table = r#"
[scripts.build]
nothing = { when = "no-such-file-here", run = "make" }
always = { run = "cargo", args = ["build"] }

[plugins]
broker = "rust:broker"
later = "rune:later.rn"
odd = "python:x"
"#
    .parse()
    .unwrap();
    let table = |key: &str| doc.get(key).and_then(toml::Value::as_table);
    let (specs, problems) = i3tui_runtime::read_config(
        None,
        table("scripts"),
        table("plugins"),
        std::path::Path::new("/"),
    );
    let build = &specs["build"];
    assert_eq!(build.program.command, "cargo");
    assert_eq!(build.program.args, ["build"]);
    assert_eq!(specs["broker"].module.as_deref(), Some("broker"));
    let keys: Vec<&str> = problems.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, ["plugins.later.lang", "plugins.odd"]);
}

#[test]
fn every_example_config_reads_into_units_with_no_issues() {
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../i3tui-app/examples");
    for app in ["trading", "coding", "desktop"] {
        let file = examples.join(app).join(format!("{app}.toml"));
        let config = Config::load(i3tui_config::Lookup::new(app).flag(file.display().to_string()));
        let (_, problems) = i3tui_runtime::read_config(
            config.table("services"),
            config.table("scripts"),
            config.table("plugins"),
            file.parent().unwrap(),
        );
        assert_eq!(problems, Vec::<(String, String)>::new(), "{app}");
    }
}
