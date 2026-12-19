//! `[services]`, `[scripts]` and `[plugins]` read into units. What
//! doesn't read is a problem, by dotted key, and the rest still loads.

use std::collections::BTreeMap;
use std::path::Path;

use toml::{Table, Value};

use crate::process::Program;
use crate::unit::{Kind, Lang, Restart, Spec};

/// A problem: the dotted key it's about, and why.
pub type Problem = (String, String);

/// The keys a service may have.
const SERVICE: [&str; 9] = [
    "command",
    "args",
    "cwd",
    "env",
    "start",
    "restart",
    "log_lines",
    "idle_safe",
    "description",
];

/// The keys a script may have.
const SCRIPT: [&str; 6] = ["command", "args", "cwd", "env", "log_lines", "description"];

/// The keys a plug-in may have.
const PLUGIN: [&str; 6] = [
    "lang",
    "module",
    "path",
    "start",
    "log_lines",
    "description",
];

/// The units `services`, `scripts` and `plugins` set up, and what in them
/// didn't read. Relative paths are taken from `folder`. A unit whose
/// entry has a problem that stops it running is left out.
#[must_use]
pub fn read(
    services: Option<&Table>,
    scripts: Option<&Table>,
    plugins: Option<&Table>,
    folder: &Path,
) -> (BTreeMap<String, Spec>, Vec<Problem>) {
    let mut specs = BTreeMap::new();
    let mut problems = Vec::new();
    for (top, table) in [
        ("services", services),
        ("scripts", scripts),
        ("plugins", plugins),
    ] {
        for (name, value) in table.into_iter().flatten() {
            let at = format!("{top}.{name}");
            let Some(entry) = value.as_table() else {
                problems.push((at, format!("should be a table, not a {}", value.type_str())));
                continue;
            };
            if specs.contains_key(name) {
                problems.push((at, "a unit of that name is set up already".to_owned()));
                continue;
            }
            let mut entry = Entry {
                at: &at,
                table: entry,
                problems: &mut problems,
                folder,
            };
            let spec = match top {
                "services" => entry.program(Kind::Service, &SERVICE),
                "scripts" => entry.program(Kind::Script, &SCRIPT),
                _ => entry.plugin(),
            };
            if let Some(mut spec) = spec {
                spec.section = toml::to_string(entry.table).unwrap_or_default();
                specs.insert(name.clone(), spec);
            }
        }
    }
    (specs, problems)
}

struct Entry<'a> {
    at: &'a str,
    table: &'a Table,
    problems: &'a mut Vec<Problem>,
    folder: &'a Path,
}

impl Entry<'_> {
    fn problem(&mut self, key: &str, why: impl Into<String>) {
        let at = if key.is_empty() {
            self.at.to_owned()
        } else {
            format!("{}.{key}", self.at)
        };
        self.problems.push((at, why.into()));
    }

    fn unknown(&mut self, keys: &[&str]) {
        let extra: Vec<String> = self
            .table
            .keys()
            .filter(|key| !keys.contains(&key.as_str()))
            .cloned()
            .collect();
        for key in extra {
            let why = format!("isn't a setting here: {}", keys.join(", "));
            self.problem(&key, why);
        }
    }

    fn string(&mut self, key: &str) -> Option<String> {
        match self.table.get(key)? {
            Value::String(text) => Some(text.clone()),
            other => {
                let why = format!("should be text in quotes, not a {}", other.type_str());
                self.problem(key, why);
                None
            }
        }
    }

    fn boolean(&mut self, key: &str) -> Option<bool> {
        match self.table.get(key)? {
            Value::Boolean(on) => Some(*on),
            other => {
                let why = format!("should be true or false, not a {}", other.type_str());
                self.problem(key, why);
                None
            }
        }
    }

    fn log_lines(&mut self) -> usize {
        match self.table.get("log_lines") {
            None => Spec::LOG_LINES,
            Some(Value::Integer(n)) if (1..=1_000_000).contains(n) => {
                usize::try_from(*n).unwrap_or(Spec::LOG_LINES)
            }
            Some(_) => {
                self.problem("log_lines", "should be a whole number from 1 to 1000000");
                Spec::LOG_LINES
            }
        }
    }

    fn program(&mut self, kind: Kind, keys: &[&str]) -> Option<Spec> {
        self.unknown(keys);
        let command = match self.table.get("command") {
            None => {
                self.problem("", "has no command: the program to run, a path or a name");
                return None;
            }
            Some(_) => self.string("command")?,
        };
        if command.trim().is_empty() {
            self.problem("command", "is empty");
            return None;
        }
        // A line for a shell: the program would be looked for by that
        // whole name and never found.
        if command.contains(char::is_whitespace) && !self.folder.join(&command).exists() {
            self.problem(
                "command",
                "is one program, with no spaces: put its arguments in args",
            );
            return None;
        }
        let mut program = Program::new(command);
        match self.table.get("args") {
            None => {}
            Some(Value::Array(items)) => {
                for item in items {
                    match item {
                        Value::String(arg) => program.args.push(arg.clone()),
                        other => {
                            let why = format!(
                                "should be a list of text in quotes, and has a {}",
                                other.type_str()
                            );
                            self.problem("args", why);
                            return None;
                        }
                    }
                }
            }
            Some(other) => {
                let why = format!(
                    "should be a list of text in quotes, not a {}",
                    other.type_str()
                );
                self.problem("args", why);
                return None;
            }
        }
        if let Some(cwd) = self.string("cwd") {
            match i3tui_config::expand(&cwd, self.folder) {
                Ok(path) if path.is_dir() => program.cwd = Some(path),
                Ok(path) => {
                    self.problem("cwd", format!("{} isn't a folder", path.display()));
                    return None;
                }
                Err(why) => {
                    self.problem("cwd", why);
                    return None;
                }
            }
        }
        match self.table.get("env") {
            None => {}
            Some(Value::Table(env)) => {
                for (key, value) in env {
                    match value {
                        Value::String(text) => program.env.push((key.clone(), text.clone())),
                        other => {
                            let why =
                                format!("should be text in quotes, not a {}", other.type_str());
                            self.problem(&format!("env.{key}"), why);
                        }
                    }
                }
            }
            Some(other) => {
                let why = format!("should be a table of text, not a {}", other.type_str());
                self.problem("env", why);
            }
        }
        let mut spec = Spec::new(kind, program).log_lines(self.log_lines());
        if kind == Kind::Service {
            spec.start = self.boolean("start").unwrap_or(false);
            spec.idle_safe = self.boolean("idle_safe").unwrap_or(true);
            if let Some(restart) = self.string("restart") {
                spec.restart = match restart.as_str() {
                    "on-failure" => Restart::OnFailure,
                    "always" => Restart::Always,
                    "never" => Restart::Never,
                    _ => {
                        self.problem("restart", "should be on-failure, always or never");
                        Restart::OnFailure
                    }
                };
            }
        }
        spec.description = self.string("description").unwrap_or_default();
        Some(spec)
    }

    fn plugin(&mut self) -> Option<Spec> {
        self.unknown(&PLUGIN);
        let lang = match self.string("lang").as_deref() {
            None | Some("rust") => Lang::Rust,
            Some("rune") => Lang::Rune,
            Some(_) => {
                self.problem("lang", "should be rust or rune");
                return None;
            }
        };
        let mut spec = Spec::new(Kind::Plugin { lang }, Program::default())
            .log_lines(self.log_lines())
            .start(self.boolean("start").unwrap_or(false));
        spec.description = self.string("description").unwrap_or_default();
        match lang {
            Lang::Rust => {
                spec.module = self.string("module");
            }
            Lang::Rune => {
                self.problem("lang", "Rune plug-ins aren't supported yet");
                if let Some(path) = self.string("path") {
                    spec.path = i3tui_config::expand(&path, self.folder).ok();
                }
            }
        }
        Some(spec)
    }
}
