//! `[services]`, `[scripts]`, `[plugins]` and `[sources]` read into
//! units. What doesn't read is a problem, by dotted key, and the rest
//! still loads.

use std::collections::BTreeMap;

use i3tui_config::Config;
use toml::{Table, Value};

use crate::process::Program;
use crate::source::Address;
use crate::unit::{Kind, Lang, Restart, Spec};

/// A problem: the dotted key it's about, and why.
pub type Problem = (String, String);

/// The keys a service may have.
const SERVICE: [&str; 9] = [
    "run",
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
const SCRIPT: [&str; 6] = ["run", "args", "cwd", "env", "log_lines", "description"];

/// The keys a plug-in may have.
const PLUGIN: [&str; 6] = [
    "lang",
    "module",
    "path",
    "start",
    "log_lines",
    "description",
];

/// The keys a source may have, in its table form.
const SOURCE: [&str; 7] = [
    "address",
    "cwd",
    "env",
    "start",
    "restart",
    "log_lines",
    "description",
];

/// The units the config's `[services]`, `[scripts]`, `[plugins]` and
/// `[sources]` set up, and what in them didn't read. Paths expand as the
/// config's own do, `${data}` and all, and a relative one is taken from
/// the folder of the file that wrote it. A unit whose entry has a problem
/// that stops it running is left out.
#[must_use]
pub fn read(config: &Config) -> (BTreeMap<String, Spec>, Vec<Problem>) {
    let mut specs = BTreeMap::new();
    let mut problems = Vec::new();
    for top in ["services", "scripts", "plugins", "sources"] {
        let table = config.table(top);
        for (name, value) in table.into_iter().flatten() {
            let at = format!("{top}.{name}");
            if specs.contains_key(name) {
                problems.push((at, "a unit of that name is set up already".to_owned()));
                continue;
            }
            if top == "sources" {
                if let Some(spec) = source(config, &at, value, &mut problems) {
                    specs.insert(name.clone(), spec);
                }
                continue;
            }
            // `broker = "rust:broker"`, a plug-in's short form.
            let short;
            let entry = match value {
                Value::Table(entry) => entry,
                Value::String(text) if top == "plugins" => {
                    let Some(table) = short_plugin(text) else {
                        let why = "should be rust:NAME, rune:PATH or a table";
                        problems.push((at, why.to_owned()));
                        continue;
                    };
                    short = table;
                    &short
                }
                other => {
                    problems.push((at, format!("should be a table, not a {}", other.type_str())));
                    continue;
                }
            };
            let (at, entry) = match choose(entry) {
                Choice::One => (at, entry),
                Choice::Picked(variant, table) => (format!("{at}.{variant}"), table),
                Choice::None => continue,
            };
            let mut entry = Entry {
                at: &at,
                table: entry,
                problems: &mut problems,
                config,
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

/// `rust:NAME` or `rune:PATH` as the table it's short for.
fn short_plugin(text: &str) -> Option<Table> {
    let (lang, rest) = text.split_once(':')?;
    let mut table = Table::new();
    match lang {
        "rust" => table.insert("module".to_owned(), Value::String(rest.to_owned())),
        "rune" => table.insert("path".to_owned(), Value::String(rest.to_owned())),
        _ => return None,
    };
    table.insert("lang".to_owned(), Value::String(lang.to_owned()));
    Some(table)
}

/// Which of an entry's tables is the unit.
enum Choice<'a> {
    /// The entry is the unit.
    One,
    /// A choice of programs, and the first whose `when` file is in the
    /// folder the app started in.
    Picked(&'a str, &'a Table),
    /// A choice where none applies here: no unit, and no issue.
    None,
}

/// An entry with no `run` whose every value is a table with one is a
/// choice of programs, like a build that's `cargo` with a `Cargo.toml`
/// and `make` with a `Makefile`.
fn choose(entry: &Table) -> Choice<'_> {
    let choices = !entry.is_empty()
        && !entry.contains_key("run")
        && entry
            .values()
            .all(|value| value.as_table().is_some_and(|t| t.contains_key("run")));
    if !choices {
        return Choice::One;
    }
    let here = std::env::current_dir().unwrap_or_default();
    for (variant, value) in entry {
        let Some(table) = value.as_table() else {
            continue;
        };
        let applies = match table.get("when") {
            Some(Value::String(file)) => here.join(file).exists(),
            _ => true,
        };
        if applies {
            return Choice::Picked(variant, table);
        }
    }
    Choice::None
}

/// A `[sources]` entry: an address, or a table with one.
fn source(config: &Config, at: &str, value: &Value, problems: &mut Vec<Problem>) -> Option<Spec> {
    let short;
    let (table, key) = match value {
        Value::String(address) => {
            short = Table::from_iter([("address".to_owned(), Value::String(address.clone()))]);
            (&short, at.to_owned())
        }
        Value::Table(table) => (table, format!("{at}.address")),
        other => {
            let why = format!(
                "should be an address in quotes or a table, not a {}",
                other.type_str()
            );
            problems.push((at.to_owned(), why));
            return None;
        }
    };
    let mut entry = Entry {
        at,
        table,
        problems,
        config,
    };
    entry.unknown(&SOURCE);
    let Some(text) = entry.string("address") else {
        if !table.contains_key("address") {
            entry.problem("", "has no address, like exec:./feed.py or tcp://host:port");
        }
        return None;
    };
    let expand = |raw: &str| config.expand_at(&key, raw);
    let address = match Address::parse_with(&text, &expand) {
        Ok(address) => address,
        Err(why) => {
            entry.problems.push((key, why));
            return None;
        }
    };
    let mut spec = match address.spec() {
        Ok(spec) => spec,
        Err(why) => {
            entry.problems.push((key, why));
            return None;
        }
    };
    spec.log_lines = entry.log_lines();
    spec.start = entry.boolean("start").unwrap_or(true);
    spec.description = entry.string("description").unwrap_or_default();
    if let Some(restart) = entry.restart() {
        spec.restart = restart;
    }
    if matches!(address, Address::Exec(_)) {
        // A program starts in the config's folder, so the relative paths
        // in its arguments mean what they say.
        let cwd = entry.string("cwd").unwrap_or_else(|| ".".to_owned());
        spec.program.cwd = Some(entry.folder("cwd", &cwd)?);
        entry.env(&mut spec.program);
        if let Some(Address::Exec(program)) = spec.address.as_mut() {
            program.clone_from(&spec.program);
        }
    } else {
        for key in ["cwd", "env"] {
            if table.contains_key(key) {
                entry.problem(key, "is only for an exec: source");
            }
        }
    }
    spec.section = toml::to_string(table).unwrap_or_default();
    Some(spec)
}

struct Entry<'a> {
    at: &'a str,
    table: &'a Table,
    /// At most one per line of the config.
    problems: &'a mut Vec<Problem>,
    config: &'a Config,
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
            .filter(|key| !keys.contains(&key.as_str()) && *key != "when")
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

    /// `key`'s path, expanded as the config's own paths are.
    fn expand(&self, key: &str, raw: &str) -> Result<std::path::PathBuf, String> {
        self.config.expand_at(&format!("{}.{key}", self.at), raw)
    }

    /// `raw` expanded as the folder of `key`, `None` with a problem
    /// when it doesn't expand or isn't a folder.
    fn folder(&mut self, key: &str, raw: &str) -> Option<std::path::PathBuf> {
        match self.expand(key, raw) {
            Ok(path) if path.is_dir() => Some(path),
            Ok(path) => {
                self.problem(key, format!("{} isn't a folder", path.display()));
                None
            }
            Err(why) => {
                self.problem(key, why);
                None
            }
        }
    }

    /// `restart`, when it's set.
    fn restart(&mut self) -> Option<Restart> {
        let restart = self.string("restart")?;
        Some(match restart.as_str() {
            "on-failure" => Restart::OnFailure,
            "always" => Restart::Always,
            "never" => Restart::Never,
            _ => {
                self.problem("restart", "should be on-failure, always or never");
                Restart::OnFailure
            }
        })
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
        let command = match self.table.get("run") {
            None => {
                self.problem("", "has no run: the program to run, a path or a name");
                return None;
            }
            Some(_) => self.string("run")?,
        };
        if command.trim().is_empty() {
            self.problem("run", "is empty");
            return None;
        }
        // A line for a shell: the program would be looked for by that
        // whole name and never found.
        if command.contains(char::is_whitespace)
            && !self.expand("run", &command).is_ok_and(|path| path.exists())
        {
            self.problem(
                "run",
                "is one program, with no spaces: put its arguments in args",
            );
            return None;
        }
        // A name is looked up on $PATH. A path is taken from the config's
        // folder, whatever folder the program starts in.
        let command = if command.contains('/') || command.starts_with(['~', '$']) {
            match self.expand("run", &command) {
                Ok(path) => path.display().to_string(),
                Err(why) => {
                    self.problem("run", why);
                    return None;
                }
            }
        } else {
            command
        };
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
            program.cwd = Some(self.folder("cwd", &cwd)?);
        }
        self.env(&mut program);
        let mut spec = Spec::new(kind, program).log_lines(self.log_lines());
        if kind == Kind::Service {
            spec.start = self.boolean("start").unwrap_or(false);
            spec.idle_safe = self.boolean("idle_safe").unwrap_or(true);
            if let Some(restart) = self.restart() {
                spec.restart = restart;
            }
        }
        spec.description = self.string("description").unwrap_or_default();
        Some(spec)
    }

    /// `env`, a table of text, set on `program`. A value that isn't
    /// text is left out.
    fn env(&mut self, program: &mut Program) {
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
            // A plug-in that's listed is meant to be loaded.
            .start(self.boolean("start").unwrap_or(true));
        spec.description = self.string("description").unwrap_or_default();
        match lang {
            Lang::Rust => {
                spec.module = self.string("module");
            }
            Lang::Rune => {
                self.problem("lang", "Rune plug-ins aren't supported yet");
                if let Some(path) = self.string("path") {
                    spec.path = self.expand("path", &path).ok();
                }
            }
        }
        Some(spec)
    }
}
