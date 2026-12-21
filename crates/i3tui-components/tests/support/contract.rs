//! The component contract (docs/extend/contract.md) as tests: what a
//! component's source must keep, read from its own files, and the
//! `contract!` each component's tests call to check it, with what it
//! draws shown and hidden.

use std::path::{Path, PathBuf};

/// The events of the contract: an `on_` method is one of these.
pub(crate) const EVENTS: &[&str] = &[
    "on_press",
    "on_change",
    "on_select",
    "on_submit",
    "on_choose",
    "on_open",
    "on_close",
    "on_cancel",
    "on_error",
    "on_copy",
    "on_key",
    "on_event",
];

/// `on_` methods from before the contract, each with what it becomes.
/// The list only shrinks: one brought to the contract comes off it, and
/// `source_rules` fails while it's still listed.
pub(crate) const EVENTS_NOT_YET: &[(&str, &str, &str)] = &[
    ("candles.rs", "on_cursor", "on_select"),
    ("chart.rs", "on_cursor", "on_select"),
    ("date_picker.rs", "on_time", "on_change"),
    ("file_browser.rs", "on_open", "on_submit"),
    ("form.rs", "on_invalid", "on_error"),
    ("list.rs", "on_pick", "on_submit"),
    ("modal.rs", "on_answer", "on_submit"),
    ("select.rs", "on_search", "on_event"),
    ("stepper.rs", "on_done", "on_submit"),
    ("table.rs", "on_overflow", "overflow"),
    ("table.rs", "on_pick", "on_submit"),
    ("toast.rs", "on_dismiss", "on_close"),
    ("tooltip.rs", "on_focus", "open_on_focus"),
    ("tree.rs", "on_activate", "on_submit"),
];

/// What each shared option takes, wherever it's offered.
const OPTIONS: &[(&str, &str)] = &[
    (
        "variant",
        "pub fn variant(mut self, variant: Variant) -> Self {",
    ),
    (
        "border",
        "pub fn border(mut self, border: Border) -> Self {",
    ),
    (
        "title",
        "pub fn title(mut self, title: impl Into<String>) -> Self {",
    ),
    ("id", "pub fn id(mut self, id: impl Into<String>) -> Self {"),
    (
        "disabled",
        "pub fn disabled(mut self, disabled: bool) -> Self {",
    ),
    (
        "autofocus",
        "pub fn autofocus(mut self, autofocus: bool) -> Self {",
    ),
];

/// Containers that place other components rather than being one: they
/// need no `key` or `hidden` of their own.
const NOT_COMPONENTS: &[&str] = &["Layers", "Toasts"];

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Files as (name under src/, code before its unit tests).
fn read(paths: Vec<PathBuf>) -> Vec<(String, String)> {
    let src = src();
    let mut paths = paths;
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let text = match text.find("#[cfg(test)]\nmod tests") {
                Some(at) => text[..at].to_owned(),
                None => text,
            };
            let name = path
                .strip_prefix(&src)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            (name, text)
        })
        .collect()
}

/// Every source file of the crate.
pub(crate) fn every_file() -> Vec<(String, String)> {
    let mut paths = Vec::new();
    rust_files(&src(), &mut paths);
    read(paths)
}

/// The source files of component `name`: `src/NAME.rs`, or all under
/// `src/NAME/`.
pub(crate) fn files_of(name: &str) -> Vec<(String, String)> {
    let file = src().join(format!("{name}.rs"));
    let mut paths = Vec::new();
    if file.exists() {
        paths.push(file);
    }
    rust_files(&src().join(name), &mut paths);
    read(paths)
}

/// Each `pub fn on_…(` in `files`, as (file, name).
pub(crate) fn events_in(files: &[(String, String)]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (file, text) in files {
        for line in text.lines() {
            let Some(rest) = line.trim_start().strip_prefix("pub fn on_") else {
                continue;
            };
            let name: String = rest
                .chars()
                .take_while(|c| *c == '_' || c.is_ascii_alphanumeric())
                .collect();
            out.push((file.clone(), format!("on_{name}")));
        }
    }
    out
}

/// What in `files` breaks the contract, each with where and why.
pub(crate) fn broken_in(files: &[(String, String)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (file, name) in events_in(files) {
        let old = EVENTS_NOT_YET
            .iter()
            .any(|(f, n, _)| *f == file && *n == name);
        if !EVENTS.contains(&name.as_str()) && !old {
            wrong.push(format!(
                "{file}: {name} is no event of the contract: {}",
                EVENTS.join(", ")
            ));
        }
    }
    for (file, text) in files {
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            for (name, shape) in OPTIONS {
                if line.starts_with(&format!("pub fn {name}(")) && line != *shape {
                    wrong.push(format!(
                        "{file}:{}: {line}: the contract's is {shape}",
                        n + 1
                    ));
                }
            }
            let Some(rest) = line.strip_prefix("impl From<") else {
                continue;
            };
            let Some(name) = rest.strip_suffix("> for Element {") else {
                continue;
            };
            let public = text.contains(&format!("pub struct {name} {{"))
                || text.contains(&format!("pub struct {name};"));
            if public && !NOT_COMPONENTS.contains(&name) && !text.contains("common_options!(") {
                wrong.push(format!(
                    "{file}: {name} has no common_options!() (key, hidden)"
                ));
            }
        }
    }
    wrong
}

/// Whether `text` is a component's source: it has the shared options.
fn is_component(text: &str) -> bool {
    text.contains("common_options!(")
}

/// The rules each component's source keeps beyond names and shapes, as
/// (rule, files not keeping it yet), from before the rule. Each list only
/// shrinks: a component keeping the rule comes off, and `source_rules`
/// fails while it's still listed.
pub(crate) const NOT_YET: &[(&str, &[&str])] = &[
    (
        "keys",
        &[
            "calendar.rs",
            "candles.rs",
            "card.rs",
            "chart.rs",
            "check.rs",
            "data_table/mod.rs",
            "date_picker.rs",
            "diff.rs",
            "editor.rs",
            "file_browser.rs",
            "file_viewer.rs",
            "form.rs",
            "graph.rs",
            "heatmap.rs",
            "history.rs",
            "input.rs",
            "inspector.rs",
            "kanban.rs",
            "ladder.rs",
            "list.rs",
            "log_view.rs",
            "markdown.rs",
            "navbar.rs",
            "order_ticket.rs",
            "pagination.rs",
            "qr/mod.rs",
            "range.rs",
            "runtime_ui.rs",
            "select.rs",
            "stepper.rs",
            "table.rs",
            "tabs.rs",
            "tag_input.rs",
            "terminal.rs",
            "textarea.rs",
            "ticker_tape.rs",
            "timeline.rs",
            "timer.rs",
            "tooltip.rs",
            "tree.rs",
            "treemap.rs",
            "units.rs",
        ],
    ),
    (
        "events",
        &[
            "candles.rs",
            "card.rs",
            "chart.rs",
            "check.rs",
            "data_table/mod.rs",
            "date_picker.rs",
            "diff.rs",
            "file_browser.rs",
            "file_viewer.rs",
            "form.rs",
            "history.rs",
            "input.rs",
            "inspector.rs",
            "list.rs",
            "log_view.rs",
            "modal.rs",
            "offcanvas.rs",
            "pagination.rs",
            "range.rs",
            "select.rs",
            "stepper.rs",
            "table.rs",
            "tabs.rs",
            "tag_input.rs",
            "textarea.rs",
            "timeline.rs",
            "tooltip.rs",
            "tree.rs",
        ],
    ),
    (
        "value",
        &[
            "accordion.rs",
            "date_picker.rs",
            "input.rs",
            "pagination.rs",
            "tag_input.rs",
            "textarea.rs",
        ],
    ),
];

/// What in `files` breaks the rules a component's source keeps: it lists
/// the keys it takes, sends what it fires to `on_event`, and takes the
/// value it changes from outside.
pub(crate) fn rules_broken_in(files: &[(String, String)]) -> Vec<String> {
    let keys_listed = std::fs::read_to_string(src().join("keys.rs")).unwrap_or_default();
    let mut wrong = Vec::new();
    for (file, text) in files {
        if !is_component(text) {
            continue;
        }
        let excused = |rule: &str| {
            NOT_YET
                .iter()
                .any(|(r, files)| *r == rule && files.contains(&file.as_str()))
        };
        if text.contains(".on_key(") && !excused("keys") {
            if text.contains("pub const KEYS: &'static [KeyHelp]") {
                for name in public_components(text) {
                    let lists =
                        text.contains(&format!("impl {name} {{\n    /// The keys it takes"));
                    if lists && !keys_listed.contains(&format!("\"{name}\" => {name}::KEYS")) {
                        wrong.push(format!("{file}: {name}::KEYS isn't in keys_of (keys.rs)"));
                    }
                }
            } else {
                wrong.push(format!("{file}: takes keys but has no `pub const KEYS`"));
            }
        }
        let fires_events = events_in(&[(file.clone(), text.clone())])
            .iter()
            .any(|(_, name)| name != "on_event" && name != "on_key");
        if fires_events && !text.contains(".send(\"") && !excused("events") {
            wrong.push(format!(
                "{file}: fires events but sends none to on_event (Reporter, Sender::send)"
            ));
        }
        let changes = text.contains("pub fn on_change(");
        let set = text.contains("pub fn value(") || text.contains("pub fn selected(");
        if changes && !set && !excused("value") {
            wrong.push(format!(
                "{file}: has on_change but no .value(..) or .selected(..) to set it"
            ));
        }
    }
    wrong
}

/// The rules' lists of files from before them that keep them now.
pub(crate) fn rules_kept_but_listed() -> Vec<String> {
    let files = every_file();
    let mut out = Vec::new();
    for (rule, listed) in NOT_YET {
        for name in *listed {
            let Some((file, text)) = files.iter().find(|(f, _)| f == name) else {
                out.push(format!("{name}: gone, take it off NOT_YET {rule}"));
                continue;
            };
            let alone = [(file.clone(), text.clone())];
            let keeps = {
                // Checked as if not excused.
                let breaks = match *rule {
                    "keys" => text.contains(".on_key(") && !text.contains("pub const KEYS"),
                    "events" => {
                        events_in(&alone)
                            .iter()
                            .any(|(_, n)| n != "on_event" && n != "on_key")
                            && !text.contains(".send(\"")
                    }
                    _ => {
                        text.contains("pub fn on_change(")
                            && !text.contains("pub fn value(")
                            && !text.contains("pub fn selected(")
                    }
                };
                !breaks
            };
            if keeps {
                out.push(format!("{name} keeps \"{rule}\" now: take it off NOT_YET"));
            }
        }
    }
    out
}

/// The public components `text` makes into elements.
fn public_components(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            line.strip_prefix("impl From<")?
                .strip_suffix("> for Element {")
        })
        .filter(|name| {
            text.contains(&format!("pub struct {name} {{"))
                || text.contains(&format!("pub struct {name};"))
        })
        .map(str::to_owned)
        .collect()
}

/// What component `name`'s own files break of the contract.
pub(crate) fn broken(name: &str) -> Vec<String> {
    let files = files_of(name);
    assert!(!files.is_empty(), "no src/{name}.rs nor src/{name}/");
    let mut wrong = broken_in(&files);
    wrong.extend(rules_broken_in(&files));
    wrong
}

/// The contract's tests for one component, in its `tests/NAME.rs`:
/// `contract!("badge", Badge::new("new"));` with its file's name and one
/// way to make it that draws something. Needs `support::app` and this
/// module as `contract` in the file.
macro_rules! contract {
    ($name:literal, $make:expr) => {
        /// Its source keeps the contract: event names, option shapes,
        /// `key` and `hidden`.
        #[test]
        fn it_keeps_the_component_contract() {
            let wrong = contract::broken($name);
            assert!(
                wrong.is_empty(),
                "docs/extend/contract.md:\n{}",
                wrong.join("\n")
            );
        }

        /// Disabled, nothing it's given reaches its events: no key, no
        /// click anywhere on it.
        #[test]
        fn disabled_it_takes_no_keys_or_clicks() {
            let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let log = std::rc::Rc::clone(&heard);
            let made =
                $make
                    .disabled(true)
                    .on_event(move |e: &i3tui_components::ComponentEvent| {
                        log.borrow_mut().push(format!("{} {}", e.event, e.value));
                    });
            let mut t = support::app(made, 40, 8);
            t.frame();
            for code in [
                i3tui_kernel::KeyCode::Tab,
                i3tui_kernel::KeyCode::Enter,
                i3tui_kernel::KeyCode::Char(' '),
                i3tui_kernel::KeyCode::Down,
                i3tui_kernel::KeyCode::Right,
                i3tui_kernel::KeyCode::Esc,
            ] {
                t.press(code);
                t.frame();
            }
            t.type_text("jklhx");
            t.frame();
            for y in 0..8 {
                for x in 0..40 {
                    t.click(x, y);
                }
            }
            t.frame();
            assert!(
                heard.borrow().is_empty(),
                "disabled, it said: {:?}",
                heard.borrow()
            );
        }

        /// With autofocus it has the focus Tab would give it, without Tab.
        #[test]
        fn autofocus_gives_it_the_focus_tab_would() {
            let mut tabbed = support::app($make, 40, 8);
            tabbed.frame();
            tabbed.press(i3tui_kernel::KeyCode::Tab);
            tabbed.frame();
            let mut asked = support::app($make.autofocus(true), 40, 8);
            asked.frame();
            asked.frame();
            assert_eq!(
                asked.focused().is_some(),
                tabbed.focused().is_some(),
                "autofocus: {:?}, Tab: {:?}",
                asked.focused(),
                tabbed.focused()
            );
        }

        /// It draws something, and hidden it draws nothing and takes no
        /// room.
        #[test]
        fn hidden_it_draws_nothing() {
            let shown = support::app($make, 40, 8).screen();
            assert!(!shown.trim().is_empty(), "it drew nothing to hide");
            let hidden = support::app($make.hidden(true), 40, 8).screen();
            assert!(hidden.trim().is_empty(), "hidden, it drew:\n{hidden}");
        }
    };
}
pub(crate) use contract;
