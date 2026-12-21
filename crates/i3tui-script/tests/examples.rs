//! Every example script runs and draws what it says, and the ones that
//! take clicks and keys answer them.

use std::path::{Path, PathBuf};

use i3tui_kernel::KeyCode;
use i3tui_kernel::testing::TestApp;
use i3tui_script::{Script, ScriptPane};

fn examples(folder: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(folder);
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    found.retain(|path| path.extension().is_some_and(|e| e == "rn"));
    found.sort();
    found
}

fn app(path: &Path, width: u16, height: u16) -> TestApp {
    let source = std::fs::read_to_string(path).unwrap_or_default();
    let script = match Script::new(&path.display().to_string(), &source) {
        Ok(script) => script,
        Err(why) => panic!("{why}"),
    };
    let mut t = TestApp::new(ScriptPane::new(script).into()).size(width, height);
    t.frame();
    t.frame();
    t
}

fn example(name: &str) -> PathBuf {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    [base.join("ui"), base.join("scripts")]
        .into_iter()
        .map(|dir| dir.join(format!("{name}.rn")))
        .find(|path| path.exists())
        .unwrap_or_else(|| panic!("no example {name}"))
}

/// Clicks the first place `text` is shown.
fn click_on(t: &mut TestApp, text: &str) {
    let screen = t.screen();
    let Some((y, x)) = screen
        .lines()
        .enumerate()
        .find_map(|(y, line)| line.find(text).map(|x| (y, line[..x].chars().count())))
    else {
        panic!("no {text:?} in\n{screen}");
    };
    t.click(
        u16::try_from(x).unwrap_or(0) + 1,
        u16::try_from(y).unwrap_or(0),
    );
    t.frame();
}

#[test]
fn there_is_an_example_for_each_part_and_some_whole_scripts() {
    let parts: Vec<String> = examples("ui")
        .iter()
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    for part in [
        "text",
        "rows",
        "cols",
        "card",
        "gauge",
        "progress",
        "sparkline",
        "list",
        "table",
        "buttons",
    ] {
        assert!(parts.iter().any(|p| p == part), "no ui/{part}.rn");
    }
    assert!(examples("scripts").len() >= 3);
}

/// Each draws, and none draws a failure: they'd show why, in words a
/// failing script's pane has.
#[test]
fn every_example_draws_without_failing() {
    for path in examples("ui").into_iter().chain(examples("scripts")) {
        let t = app(&path, 80, 20);
        let screen = t.screen();
        assert!(!screen.trim().is_empty(), "{} drew nothing", path.display());
        for failed in ["render:", "main:", "no render", "gave no", "error"] {
            assert!(!screen.contains(failed), "{}:\n{screen}", path.display());
        }
    }
}

#[test]
fn the_text_example_shows_its_size() {
    let t = app(&example("text"), 60, 12);
    assert!(
        t.screen().contains("This pane is 60 by 12."),
        "{}",
        t.screen()
    );
}

#[test]
fn a_button_says_its_label_and_id() {
    let mut t = app(&example("buttons"), 60, 8);
    click_on(&mut t, "Save");
    assert!(
        t.screen().contains("Clicked: Save (form)"),
        "{}",
        t.screen()
    );
}

#[test]
fn a_list_line_says_its_number() {
    let mut t = app(&example("list"), 40, 10);
    click_on(&mut t, "db-01");
    t.press(KeyCode::Enter);
    t.frame();
    assert!(t.screen().contains("Picked: db-01"), "{}", t.screen());
}

#[test]
fn the_counter_counts_by_keys_and_buttons() {
    let mut t = app(&example("counter"), 50, 6);
    t.type_text("+++");
    t.frame();
    assert!(t.screen().contains("Count: 3"), "{}", t.screen());
    click_on(&mut t, "Reset");
    assert!(t.screen().contains("Count: 0"), "{}", t.screen());
}

#[test]
fn a_deploy_is_logged() {
    let mut t = app(&example("deploy"), 60, 12);
    click_on(&mut t, "[Deploy]");
    let screen = t.screen();
    assert!(screen.contains("Deploys: 1"), "{screen}");
    assert!(screen.contains("deploy 1: done"), "{screen}");
}

#[test]
fn a_table_shows_the_headings_it_was_given() {
    let t = app(&example("table"), 60, 8);
    assert!(t.screen().contains("HOST"), "{}", t.screen());
}

#[test]
fn todo_adds_by_key() {
    let mut t = app(&example("todo"), 60, 12);
    t.type_text("a");
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("0 of 4 done"), "{screen}");
    assert!(screen.contains("new task 1"), "{screen}");
}
