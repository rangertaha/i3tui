//! The drawer: its tabs read from made-up folders, and the menu run end
//! to end in the app's test terminal with Ctrl+O. Nothing reads the
//! real home, `$PATH` or the desktop's applications.
#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "tests write as they like"
)]

use std::path::{Path, PathBuf};

use i3tui_app::testing::Terminal;
use i3tui_menu::args::{self, Args};
use i3tui_menu::config::Config;
use i3tui_menu::desktop::{self, App};
use i3tui_menu::drawer::Act;
use i3tui_menu::history::{self, Origin, Record};
use i3tui_menu::menu::{Answer, Outcome};
use i3tui_menu::mode::Mode;
use i3tui_menu::places::Places;
use i3tui_menu::tabs::{self, Sources};
use i3tui_menu::{CANCELLED, PICKED, builder, finish, modes, remembered, setup};
use i3tui_runtime::Program;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use tempfile::TempDir;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn words(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|t| (*t).to_owned()).collect()
}

/// A program file in `dir`.
#[cfg(unix)]
fn program(dir: &Path, name: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn desktop_files_are_read_the_user_s_first() {
    let apps = desktop::apps(&[
        fixtures().join("user/applications"),
        fixtures().join("system/applications"),
    ]);
    let names: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
    // Sorted, case aside. The user's Firefox shadows the system's, the
    // user's hidden htop hides the system's, NoDisplay, Terminal=true
    // and a Link are left out.
    assert_eq!(names, ["calculator", "Editor", "Firefox", "My App"]);
    let firefox = &apps[2];
    assert_eq!(
        firefox,
        &App {
            name: "Firefox".into(),
            comment: "Browse the web".into(),
            argv: words(&["firefox"]),
        }
    );
    assert_eq!(apps[1].argv, words(&["editor", "--new"]));
    assert_eq!(
        apps[3].argv,
        words(&["/opt/My App/run", "--title", "a \"b\" $c", "--icon="])
    );
}

#[test]
fn a_localized_name_is_not_the_name() {
    let text = "[Desktop Entry]\nType=Application\nName[de]=Rechner\nExec=calc\n";
    assert_eq!(desktop::parse(text), None);
    let text = "[Desktop Entry]\nName[de]=Rechner\nName=Calc\nType=Application\nExec=calc\n";
    assert_eq!(desktop::parse(text).map(|a| a.name), Some("Calc".into()));
    // Keys outside [Desktop Entry] don't count.
    let text = "[Other]\nName=X\n[Desktop Entry]\nType=Application\nExec=x\n";
    assert_eq!(desktop::parse(text), None);
}

#[cfg(unix)]
#[test]
fn program_folders_are_read_beside_the_app_then_the_config_s() {
    let dir = TempDir::new().unwrap();
    let (beside, more) = (dir.path().join("bin"), dir.path().join("more"));
    program(&beside, "imux-top");
    program(&beside, "notes");
    program(&more, "notes");
    program(&more, "zz-tool");
    std::fs::write(more.join("readme.txt"), "not a program").unwrap();
    program(&more, ".hidden");
    let found = tabs::programs(
        Some(beside.clone()),
        &[more.clone(), dir.path().join("none")],
    );
    let names: Vec<(&str, &Path)> = found
        .iter()
        .map(|p| (p.name.as_str(), p.path.parent().unwrap()))
        .collect();
    assert_eq!(
        names,
        [
            ("imux-top", beside.as_path()),
            ("notes", beside.as_path()),
            ("zz-tool", more.as_path())
        ]
    );
}

/// A made-up home: applications from the fixtures, a program beside
/// the app, one on `$PATH`, a config with snippets, a history and the
/// shells' histories.
struct Home {
    dir: TempDir,
    places: Places,
}

impl Home {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let places = Places {
            home: Some(root.to_path_buf()),
            data_home: Some(fixtures().join("user")),
            data_dirs: vec![fixtures().join("system")],
            config_home: Some(root.join("config")),
            state_home: Some(root.join("state")),
            path: root.join("path").into_os_string(),
            beside: Some(root.join("bin")),
            fdc3: None,
        };
        #[cfg(unix)]
        {
            program(&root.join("bin"), "imux-top");
            program(&root.join("path"), "firefox");
            program(&root.join("path"), "zz-tool");
        }
        std::fs::write(
            root.join(".zsh_history"),
            ": 1700000000:0;git status\n: 1700000001:0;make test\n",
        )
        .unwrap();
        std::fs::write(
            root.join(".bash_history"),
            "#1700000000\nls -l\nmake test\n",
        )
        .unwrap();
        Self { dir, places }
    }

    fn config(&self) -> Config {
        let text = "[snippets]\nsig = \"Regards,\\nMe\"\nemail = \"me@example.com\"\n";
        Config::parse(text, &self.places).unwrap()
    }

    fn history(&self) -> PathBuf {
        self.places.history().unwrap()
    }

    fn sources(&self) -> Sources {
        let past = history::read(&self.history());
        Sources::read(&self.places, self.config(), past)
    }
}

#[test]
fn the_tabs_list_what_the_folders_hold() {
    let home = Home::new();
    let kept = home.history();
    history::add(
        &kept,
        &Record {
            origin: Origin::Snippet,
            text: "email".into(),
        },
        10,
    )
    .unwrap();
    history::add(
        &kept,
        &Record {
            origin: Origin::Run,
            text: "make test".into(),
        },
        20,
    )
    .unwrap();
    history::add(
        &kept,
        &Record {
            origin: Origin::Snippet,
            text: "gone".into(),
        },
        30,
    )
    .unwrap();
    let tabs = home.sources().tabs();
    let labels = |at: usize| -> Vec<(String, String)> {
        tabs[at]
            .entries
            .iter()
            .map(|e| (e.label.clone(), e.detail.clone()))
            .collect()
    };
    let names: Vec<&str> = tabs.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Programs", "i3tui", "Snippets", "History", "Apps", "Intents", "Channels"
        ]
    );
    // The applications, then what's on $PATH that none starts.
    let programs = labels(0);
    assert_eq!(programs[2], ("Firefox".into(), "Browse the web".into()));
    assert_eq!(programs.last(), Some(&("zz-tool".into(), String::new())));
    assert!(!programs.iter().any(|(label, _)| label == "firefox"));
    #[cfg(unix)]
    assert_eq!(labels(1)[0].0, "imux-top");
    assert_eq!(
        labels(2),
        [
            ("email".into(), "me@example.com".into()),
            ("sig".into(), "Regards,".into())
        ]
    );
    // The picks the latest first, the gone snippet left out, then the
    // shells' not already among them.
    assert_eq!(
        labels(3),
        [
            ("make test".into(), "run".into()),
            ("email".into(), "snippet".into()),
            ("git status".into(), "shell".into()),
            ("ls -l".into(), "shell".into()),
        ]
    );
    assert_eq!(tabs[3].entries[1].act, Act::Print("me@example.com".into()));
    assert_eq!(
        tabs[3].entries[0].act,
        Act::Launch(Program::new("make").args(["test"]))
    );
}

const LINES: &str = "firefox\nfiles\nmail\n";

/// The menu on `LINES`, with the made-up home's drawer, at 90 by 16.
fn start(home: &Home) -> (Terminal, Answer, Vec<Box<dyn Mode>>) {
    let args = Args::default();
    let (names, start) = args::modes(&args, false);
    let mut modes = modes(&names, LINES.as_bytes()).unwrap();
    let mut setup = setup(&args, &mut modes, start).unwrap();
    setup.drawer = home.sources().tabs();
    let (builder, answer) = builder(setup, None, &mut std::io::sink());
    let terminal = Terminal::app(builder, 90, 16).unwrap();
    (terminal, answer, modes)
}

fn typed(terminal: &mut Terminal, text: &str) {
    for c in text.chars() {
        terminal.key(KeyCode::Char(c), KeyModifiers::NONE);
    }
}

fn ctrl(terminal: &mut Terminal, c: char) {
    terminal.key(KeyCode::Char(c), KeyModifiers::CONTROL);
}

#[test]
fn a_snippet_picked_in_the_drawer_is_printed() {
    let home = Home::new();
    let (mut terminal, answer, mut modes) = start(&home);
    terminal.until(|s| s.contains("3/3"));
    ctrl(&mut terminal, 'o');
    let screen = terminal.until(|s| s.contains("search:") && s.contains(" Programs "));
    assert!(screen.contains("Firefox"), "{screen}");
    typed(&mut terminal, "fire");
    terminal.until(|s| s.contains("Browse the web") && !s.contains("calculator"));
    // Tab across: i3tui's, the snippets, the history, and round again.
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    ctrl(&mut terminal, 'u');
    typed(&mut terminal, "sig");
    let screen = terminal.until(|s| s.contains("Regards,") && s.contains("1/2"));
    assert!(!screen.contains("me@example.com"), "{screen}");
    terminal.key(KeyCode::Enter, KeyModifiers::NONE);
    let outcome = answer.take();
    let record = remembered(outcome.as_ref(), &modes);
    assert_eq!(
        record,
        Some(Record {
            origin: Origin::Snippet,
            text: "sig".into()
        })
    );
    let mut out = Vec::new();
    let code = finish(outcome, &mut modes, &mut out, &mut std::io::sink());
    assert_eq!(
        (String::from_utf8(out).unwrap(), code),
        ("Regards,\nMe\n".to_owned(), PICKED)
    );
    // Kept, and in the history tab the next time.
    history::add(&home.history(), &record.unwrap(), 100).unwrap();
    let tabs = home.sources().tabs();
    assert_eq!(tabs[3].entries[0].label, "sig");
    assert_eq!(tabs[3].entries[0].act, Act::Print("Regards,\nMe".into()));
}

#[test]
fn tab_goes_round_the_drawer_s_tabs() {
    let home = Home::new();
    let (mut terminal, _, _) = start(&home);
    ctrl(&mut terminal, 'o');
    terminal.until(|s| s.contains("Browse the web"));
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    #[cfg(unix)]
    terminal.until(|s| s.contains("imux-top"));
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    terminal.until(|s| s.contains("me@example.com"));
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    terminal.until(|s| s.contains("git status") && s.contains("shell"));
    // The FDC3 tabs, with no apps.toml and no agent here.
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    terminal.until(|s| s.contains("no apps:"));
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    terminal.until(|s| s.contains("no intents:"));
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    terminal.until(|s| s.contains("no FDC3 agent"));
    terminal.key(KeyCode::Tab, KeyModifiers::NONE);
    terminal.until(|s| s.contains("Browse the web"));
    terminal.key(KeyCode::BackTab, KeyModifiers::SHIFT);
    terminal.until(|s| s.contains("no FDC3 agent"));
}

#[test]
fn esc_closes_the_drawer_back_to_the_list() {
    let home = Home::new();
    let (mut terminal, answer, mut modes) = start(&home);
    ctrl(&mut terminal, 'o');
    terminal.until(|s| s.contains("search:"));
    typed(&mut terminal, "xyz");
    terminal.key(KeyCode::Esc, KeyModifiers::NONE);
    terminal.until(|s| !s.contains("search:"));
    assert_eq!(answer.take(), None);
    // The list has the keys again.
    typed(&mut terminal, "mai");
    terminal.until(|s| s.contains("1/3"));
    terminal.key(KeyCode::Enter, KeyModifiers::NONE);
    let mut out = Vec::new();
    let code = finish(answer.take(), &mut modes, &mut out, &mut std::io::sink());
    assert_eq!(
        (String::from_utf8(out).unwrap(), code),
        ("mail\n".to_owned(), PICKED)
    );
}

#[test]
fn ctrl_c_in_the_drawer_ends_the_menu() {
    let home = Home::new();
    let (mut terminal, answer, mut modes) = start(&home);
    ctrl(&mut terminal, 'o');
    terminal.until(|s| s.contains("search:"));
    ctrl(&mut terminal, 'c');
    let outcome = answer.take();
    assert_eq!(outcome, Some(Outcome::Cancelled));
    assert_eq!(remembered(outcome.as_ref(), &modes), None);
    let code = finish(outcome, &mut modes, &mut Vec::new(), &mut std::io::sink());
    assert_eq!(code, CANCELLED);
    drop(home.dir);
}

#[test]
fn the_run_mode_goes_by_frecency() {
    use i3tui_menu::menu::{Listed, Setup};
    let listed = |name: &str, items: &[&str]| Listed {
        name: name.into(),
        items: words(items),
    };
    let mut setup = Setup {
        modes: vec![
            listed("dmenu", &["awk", "zed"]),
            listed("run", &["awk", "make", "zed"]),
        ],
        ..Setup::default()
    };
    let past = history::parse("90\trun\tzed --wait\n95\tdmenu\tmake\n");
    i3tui_menu::rank(&mut setup, &past, 100);
    assert_eq!(setup.modes[0].items, words(&["awk", "zed"]));
    assert_eq!(setup.modes[1].items, words(&["zed", "awk", "make"]));
}
