//! [`Config`]: an app's config file, read and checked, and the state kept
//! over it.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use i3tui_theme::Theme;
use toml::{Table, Value};

use serde::de::DeserializeOwned;

use crate::include::{self, Files};
use crate::issue::Issue;
use crate::locate::line_at;
use crate::lookup::{self, Lookup};
use crate::path;
use crate::refs::{self, BUILT_IN, Raw, Refs};
use crate::setting::{self, Scope};

/// The keys an app config has at its top, besides `include`, which
/// names the files read under it. Anything else is an issue.
pub const KEYS: [&str; 9] = [
    "theme",
    "keys",
    "paths",
    "sources",
    "services",
    "scripts",
    "plugins",
    "components",
    "layout",
];

/// The tables of [`KEYS`]: all but `theme`.
const TABLES: [&str; 8] = [
    "paths",
    "keys",
    "sources",
    "services",
    "scripts",
    "plugins",
    "components",
    "layout",
];

/// The `[paths]` key the state file is kept under.
pub const DATA: &str = "data";

/// Where a key of a section that didn't read is, and why: what reading a
/// section into its type finds.
pub(crate) type Problem = (String, String);

/// An app's config: the file read and checked, its issues, and the saved
/// state laid over it. A [`ConfigProvider`] keeps one in a store.
///
/// It's cheap to clone, and two are equal when they read the same.
///
/// [`ConfigProvider`]: crate::ConfigProvider
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Config {
    lookup: Option<Rc<Lookup>>,
    file: Option<PathBuf>,
    /// Every file read, and which set each key.
    files: Rc<Files>,
    doc: Rc<Table>,
    theme: Option<Theme>,
    paths: Rc<BTreeMap<String, PathBuf>>,
    /// The built-in names and each `[paths]` key that expanded, for
    /// `${name}` in a path.
    vars: Rc<BTreeMap<String, String>>,
    /// What reading the file found.
    loaded: Rc<Vec<Issue>>,
    /// Each file that didn't parse when it was read, the parser's
    /// message alone.
    unparsed: Rc<Vec<Issue>>,
    /// Why a reload kept this config: what didn't parse the last time.
    kept: Rc<Vec<Issue>>,
    /// What reading each section into its type found, by id.
    noted: Rc<BTreeMap<String, Vec<Issue>>>,
    /// The keys `[keys]` and each component's `keys` give components'
    /// actions.
    keymap: Rc<i3tui_kernel::Keymap>,
    /// The saved state, a table for each id.
    state: Rc<Table>,
    state_file: Option<PathBuf>,
    /// What this copy of the app saved and forgot since its last write
    /// that worked, laid over the state file as it is on disk at the
    /// next, so two copies of an app saving keep what each saved.
    mine: Rc<Mine>,
}

/// What one copy of an app saved and forgot and hasn't written yet.
#[derive(Debug, Clone, Default, PartialEq)]
struct Mine {
    saved: Table,
    forgot: Vec<String>,
}

impl Config {
    /// The first file `lookup` finds, read and checked. It never fails:
    /// what's wrong is in [`Config::issues`], and a file that's missing
    /// or doesn't parse gives the defaults.
    #[must_use]
    pub fn load(lookup: Lookup) -> Self {
        let (found, mut issues) = lookup.find();
        let mut config = match found {
            Some((path, text)) => Self::parse(&text, Some(&path), lookup.app()),
            None => Self::default(),
        };
        issues.extend(config.loaded.iter().cloned());
        config.loaded = Rc::new(issues);
        config.lookup = Some(Rc::new(lookup));
        config.open_state();
        config
    }

    /// A config from TOML text, with no file. Relative paths are taken
    /// from the current folder, `${app}` is `app`, and nothing is saved.
    #[must_use]
    pub fn from_toml(text: &str) -> Self {
        Self::parse(text, None, "app")
    }

    /// The file read again, as `:reload` does. The state kept stays, and
    /// so do the issues sections found until they're read again. A
    /// config with no file is the same again.
    ///
    /// When a file doesn't parse, as when an editor is caught halfway
    /// through writing it, the config read before is kept, with an
    /// issue saying so, if every file of it parsed.
    #[must_use]
    pub fn reloaded(&self) -> Self {
        let Some(lookup) = &self.lookup else {
            return self.clone();
        };
        let mut next = Self::load(Lookup::clone(lookup));
        // Kept only when what's kept read whole, else its issues would
        // be about text that's gone.
        if !next.unparsed.is_empty() && self.unparsed.is_empty() {
            let mut kept = self.clone();
            kept.kept = Rc::new(
                next.unparsed
                    .iter()
                    .map(|issue| {
                        let mut issue = issue.clone();
                        issue.why = format!(
                            "doesn't parse, the config read before is kept: {}",
                            issue.why
                        );
                        issue
                    })
                    .collect(),
            );
            return kept;
        }
        next.noted = Rc::clone(&self.noted);
        if next.state_file == self.state_file {
            next.state = Rc::clone(&self.state);
            next.mine = Rc::clone(&self.mine);
        }
        next
    }

    /// The file it was read from, `None` when there was none.
    #[must_use]
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// The theme `theme = "…"` names, a built-in name or a theme file.
    #[must_use]
    pub const fn theme(&self) -> Option<&Theme> {
        self.theme.as_ref()
    }

    /// Every file read, the main one first, then each it includes in the
    /// order they're read. Watch these to reload on a change.
    #[must_use]
    pub fn files(&self) -> Vec<&Path> {
        self.files
            .sources
            .iter()
            .filter_map(|source| source.path.as_deref())
            .collect()
    }

    /// `raw` expanded as a path in the main file: `~`, `${name}` for a
    /// `[paths]` key, `config`, `app` or an environment variable,
    /// `${name:-default}`, and relative to the main file's folder.
    ///
    /// # Errors
    ///
    /// It names something that isn't set and has no fallback, or doesn't
    /// expand for another reason. The error says why.
    pub fn expand(&self, raw: &str) -> Result<PathBuf, String> {
        self.scope_at(&[]).expand(raw)
    }

    /// `raw` expanded as [`Config::expand`] does, but relative to the
    /// folder of the file that set the dotted `key`, like
    /// `services.market.run`. Use it for a path read from a top table, so
    /// one written in an included file is taken from that file's folder.
    ///
    /// # Errors
    ///
    /// As [`Config::expand`].
    pub fn expand_at(&self, key: &str, raw: &str) -> Result<PathBuf, String> {
        let path: Vec<&str> = key.split('.').filter(|part| !part.is_empty()).collect();
        self.scope_at(&path).expand(raw)
    }

    /// The setting `key` of the component `id`, as the file writes it,
    /// read into `T`. A [`ConfigPath`] expands as `[paths]` does, from
    /// the folder of the file that set it. `None` when it isn't set.
    ///
    /// [`ConfigPath`]: crate::ConfigPath
    ///
    /// # Errors
    ///
    /// The value doesn't read as a `T`, or a path in it doesn't expand.
    #[must_use]
    pub fn setting<T: DeserializeOwned>(&self, id: &str, key: &str) -> Option<Result<T, String>> {
        let value = self.section(id)?.get(key)?.clone();
        let mut path = vec!["components"];
        path.extend(id.split('.'));
        path.push(key);
        let scope = self.scope_at(&path);
        Some(setting::within(Some(scope), || {
            T::deserialize(value).map_err(|err| err.message().to_owned())
        }))
    }

    /// What a path in the section of `id` expands with.
    pub(crate) fn scope(&self, id: &str) -> Scope {
        let mut path = vec!["components"];
        path.extend(id.split('.'));
        self.scope_at(&path)
    }

    fn scope_at(&self, path: &[&str]) -> Scope {
        Scope {
            vars: Rc::clone(&self.vars),
            folder: self.files.folder_of(path),
        }
    }

    /// The path `[paths]` gives `key`, expanded.
    #[must_use]
    pub fn path(&self, key: &str) -> Option<&Path> {
        self.paths.get(key).map(PathBuf::as_path)
    }

    /// Every path in `[paths]`, expanded, by key.
    #[must_use]
    pub fn paths(&self) -> &BTreeMap<String, PathBuf> {
        &self.paths
    }

    /// A top table as written, like `sources`, `services`, `scripts`,
    /// `plugins` or `layout`.
    #[must_use]
    pub fn table(&self, key: &str) -> Option<&Table> {
        self.doc.get(key)?.as_table()
    }

    /// The section of the component `id` as the file writes it, under
    /// `[components]`. A dotted id nests: `desk.left` is
    /// `[components.desk.left]`.
    #[must_use]
    pub fn section(&self, id: &str) -> Option<&Table> {
        let mut at = self.table("components")?;
        for part in id.split('.') {
            at = at.get(part)?.as_table()?;
        }
        Some(at)
    }

    /// The keys the file gives components' actions in place of their
    /// own: `[keys.list]` with `next = ["n", "Down"]` for every List,
    /// and `[components.hosts.keys]` for the one with id `hosts` alone,
    /// over its kind's. Set it on the kernel with
    /// [`Kernel::set_keymap`](i3tui_kernel::Kernel::set_keymap). A key
    /// that doesn't read is in [`Config::issues`] and remaps nothing.
    #[must_use]
    pub fn keymap(&self) -> &i3tui_kernel::Keymap {
        &self.keymap
    }

    /// What's saved for `id` over its section.
    #[must_use]
    pub fn saved(&self, id: &str) -> Option<&Table> {
        self.state.get(id)?.as_table()
    }

    /// Where the saved state is written, `<data>/<app>.state.toml`.
    /// `None` without a `[paths] data`, and then nothing is written.
    #[must_use]
    pub fn state_file(&self) -> Option<&Path> {
        self.state_file.as_deref()
    }

    /// Everything that didn't read: the file's issues first, then each
    /// section's as components read it.
    #[must_use]
    pub fn issues(&self) -> Vec<Issue> {
        self.kept
            .iter()
            .chain(self.loaded.iter())
            .chain(self.noted.values().flatten())
            .cloned()
            .collect()
    }

    /// What a component reads for `id`: its section and what's saved.
    pub(crate) fn layers(&self, id: &str) -> (Option<Table>, Option<Table>) {
        (self.section(id).cloned(), self.saved(id).cloned())
    }

    /// Keeps what reading `id`'s section found, in place of what it
    /// found before.
    pub(crate) fn note(&mut self, id: &str, problems: &[Problem]) {
        let issues: Vec<Issue> = problems
            .iter()
            .map(|(key, why)| {
                let mut path = vec!["components"];
                path.extend(id.split('.'));
                path.extend(key.split('.').filter(|part| !part.is_empty()));
                self.files.issue(&path, why.clone())
            })
            .collect();
        self.keep(id, issues);
    }

    /// Keeps what something reading a top table found, like the runtime
    /// reading `[services]`, in place of what `owner` found before. Each
    /// problem is a full dotted key, like `services.market.args`, and why.
    pub(crate) fn note_keys(&mut self, owner: &str, problems: &[Problem]) {
        let issues: Vec<Issue> = problems
            .iter()
            .map(|(key, why)| {
                let path: Vec<&str> = key.split('.').filter(|part| !part.is_empty()).collect();
                let mut issue = self.files.issue(&path, why.clone());
                issue.key.clone_from(key);
                issue
            })
            .collect();
        self.keep(&format!("\u{1}{owner}"), issues);
    }

    /// Takes what reading `id`'s section found away.
    pub(crate) fn unnote(&mut self, id: &str) {
        self.keep(id, Vec::new());
    }

    fn keep(&mut self, id: &str, issues: Vec<Issue>) {
        if self
            .noted
            .get(id)
            .map_or(issues.is_empty(), |old| *old == issues)
        {
            return;
        }
        let noted = Rc::make_mut(&mut self.noted);
        if issues.is_empty() {
            noted.remove(id);
        } else {
            noted.insert(id.to_owned(), issues);
        }
    }

    /// Saves `key = value` for `id` and writes the state file. A write
    /// that fails is an issue, and the value is still used until the app
    /// ends.
    pub(crate) fn save(&mut self, id: &str, key: &str, value: Value) {
        let mine = Rc::make_mut(&mut self.mine);
        set_in(&mut mine.saved, id, key, value.clone());
        set_in(Rc::make_mut(&mut self.state), id, key, value);
        self.write_state();
    }

    /// Drops what's saved for `id`, so its section reads as the file
    /// writes it again.
    pub(crate) fn forget(&mut self, id: &str) {
        if self.state.contains_key(id) {
            let mine = Rc::make_mut(&mut self.mine);
            mine.saved.remove(id);
            if !mine.forgot.iter().any(|gone| gone == id) {
                mine.forgot.push(id.to_owned());
            }
            Rc::make_mut(&mut self.state).remove(id);
            self.write_state();
        }
    }

    /// The state file as it is on disk now, what another copy of the app
    /// saved included, with what this one saved and forgot laid over it.
    /// The state as it's held when the file can't be read.
    fn merged_state(&self, file: &Path) -> Table {
        let Some(mut state) = lookup::read(file)
            .ok()
            .and_then(|text| text.parse::<Table>().ok())
        else {
            return Table::clone(&self.state);
        };
        for id in &self.mine.forgot {
            state.remove(id);
        }
        for (id, keys) in &self.mine.saved {
            for (key, value) in keys.as_table().into_iter().flatten() {
                set_in(&mut state, id, key, value.clone());
            }
        }
        state
    }

    fn write_state(&mut self) {
        let Some(file) = self.state_file.clone() else {
            return;
        };
        let written = if self.is_config_file(&file) {
            Err(io::Error::other("it's the config file"))
        } else {
            // Another copy of the app reading the file between this
            // one's read and write would drop what this one saved.
            let lock = lock_state(&file);
            self.state = Rc::new(self.merged_state(&file));
            let written = toml::to_string(&*self.state)
                .map_err(io::Error::other)
                .and_then(|text| i3tui_text::save::write(&file, text.as_bytes()));
            drop(lock);
            written
        };
        let issues = match written {
            Ok(()) => {
                // The file has them now. Laid over it again at the next
                // write, they'd undo a newer change by another copy.
                self.mine = Rc::default();
                Vec::new()
            }
            Err(err) => vec![Issue::new(
                Some(&file),
                "",
                format!("state not saved: {err}"),
            )],
        };
        self.keep(STATE, issues);
    }

    /// Reads the state file under `[paths] data`.
    fn open_state(&mut self) {
        let Some(data) = self.paths.get(DATA) else {
            return;
        };
        let app = self.lookup.as_ref().map_or("app", |lookup| lookup.app());
        let file = data.join(format!("{app}.state.toml"));
        if self.is_config_file(&file) {
            let issue = self.files.issue(
                &["paths", DATA],
                "the state file would be the config file, so nothing is saved",
            );
            Rc::make_mut(&mut self.loaded).push(issue);
            return;
        }
        match lookup::read(&file) {
            Ok(text) => match text.parse::<Table>() {
                Ok(state) => self.state = Rc::new(state),
                Err(err) => {
                    let line = line_at(&text, err.span().map(|span| span.start));
                    let why = format!("doesn't parse, nothing saved is used: {}", err.message());
                    Rc::make_mut(&mut self.loaded).push(Issue::new(Some(&file), "", why).at(line));
                }
            },
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                Rc::make_mut(&mut self.loaded).push(Issue::new(Some(&file), "", lookup::why(&err)));
            }
        }
        self.state_file = Some(file);
    }

    /// Whether `path` is the config file, by name or as the same file.
    fn is_config_file(&self, path: &Path) -> bool {
        self.file
            .as_deref()
            .is_some_and(|file| same_file(file, path))
    }

    fn parse(text: &str, file: Option<&Path>, app: &str) -> Self {
        let folder = file
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        let built_in: BTreeMap<String, String> = [
            ("config".to_owned(), folder.to_string_lossy().into_owned()),
            ("app".to_owned(), app.to_owned()),
        ]
        .into();
        let home = path::home();
        let gathered = include::gather(text, file, &folder, &built_in, home.as_deref(), &path::env);
        let files = gathered.files;
        let doc = gathered.doc;
        let mut issues = gathered.issues;
        let unparsed = gathered.unparsed;
        let issue = |key: &str, why: String| files.issue(&key.split('.').collect::<Vec<_>>(), why);
        for key in doc.keys() {
            if !KEYS.contains(&key.as_str()) {
                let why = format!(
                    "isn't a key of an app config: {}, {}",
                    include::INCLUDE,
                    KEYS.join(", ")
                );
                issues.push(issue(key, why));
            }
        }
        for key in TABLES {
            if let Some(value) = doc.get(key).filter(|value| !value.is_table()) {
                issues.push(issue(
                    key,
                    format!("should be a table, not a {}", value.type_str()),
                ));
            }
        }
        let paths = read_paths(&doc, &files, &built_in, home.as_deref(), &mut issues);
        let mut vars = built_in;
        for (key, path) in &paths {
            vars.insert(key.clone(), path.to_string_lossy().into_owned());
        }
        let theme = match doc.get("theme") {
            None => None,
            Some(Value::String(name)) => {
                let lookup = refs::known(&vars, &path::env);
                match resolve_theme(name, &files.folder_of(&["theme"]), &lookup) {
                    Ok(theme) => Some(theme),
                    Err(why) => {
                        issues.push(issue("theme", why));
                        None
                    }
                }
            }
            Some(other) => {
                let why = format!(
                    "should be a theme's name in quotes, not a {}",
                    other.type_str()
                );
                issues.push(issue("theme", why));
                None
            }
        };
        for (id, value) in doc
            .get("components")
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
        {
            if !value.is_table() {
                let why = format!("should be a table of settings, not a {}", value.type_str());
                issues.push(issue(&format!("components.{id}"), why));
            }
        }
        let keymap = read_keymap(&doc, &mut |key, why| issues.push(issue(key, why)));
        Self {
            lookup: None,
            keymap: Rc::new(keymap),
            file: file.map(Path::to_path_buf),
            files: Rc::new(files),
            doc: Rc::new(doc),
            theme,
            paths: Rc::new(paths),
            vars: Rc::new(vars),
            loaded: Rc::new(issues),
            unparsed: Rc::new(unparsed),
            kept: Rc::default(),
            noted: Rc::default(),
            state: Rc::default(),
            state_file: None,
            mine: Rc::default(),
        }
    }
}

/// `[paths]`, each from the folder of the file that wrote it, and able
/// to name each other. What doesn't expand is an issue and left out.
/// The keymap `[keys]` and each component's `keys` table write, telling
/// `issue` (the dotted key and why) of each action that didn't read.
fn read_keymap(doc: &Table, issue: &mut dyn FnMut(&str, String)) -> i3tui_kernel::Keymap {
    let mut keymap = i3tui_kernel::Keymap::new();
    for (kind, actions) in doc
        .get("keys")
        .and_then(Value::as_table)
        .into_iter()
        .flatten()
    {
        let at = format!("keys.{kind}");
        let Some(actions) = actions.as_table() else {
            issue(
                &at,
                "should be a table of actions and their keys".to_owned(),
            );
            continue;
        };
        for (action, keys) in actions {
            let at = format!("{at}.{action}");
            match key_names(keys) {
                Ok(keys) => {
                    if let Err(bad) = keymap.kind(kind, action, keys) {
                        issue(&at, bad.to_string());
                    }
                }
                Err(why) => issue(&at, why),
            }
        }
    }
    let mut stack: Vec<(String, &Table)> = doc
        .get("components")
        .and_then(Value::as_table)
        .into_iter()
        .flatten()
        .filter_map(|(id, value)| Some((id.clone(), value.as_table()?)))
        .collect();
    while let Some((id, section)) = stack.pop() {
        for (key, value) in section {
            let Some(table) = value.as_table() else {
                continue;
            };
            if key != "keys" {
                stack.push((format!("{id}.{key}"), table));
                continue;
            }
            for (action, keys) in table {
                let at = format!("components.{id}.keys.{action}");
                match key_names(keys) {
                    Ok(keys) => {
                        if let Err(bad) = keymap.id(&id, action, keys) {
                            issue(&at, bad.to_string());
                        }
                    }
                    Err(why) => issue(&at, why),
                }
            }
        }
    }
    keymap
}

/// The key names `value` writes: one in quotes, or a list of them.
fn key_names(value: &Value) -> Result<Vec<&str>, String> {
    let wrong = || {
        let kind = value.type_str();
        let a = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
            "an"
        } else {
            "a"
        };
        format!("should be a key in quotes or a list of them, not {a} {kind}")
    };
    match value {
        Value::String(key) => Ok(vec![key.as_str()]),
        Value::Array(keys) => keys.iter().map(|k| k.as_str().ok_or_else(wrong)).collect(),
        _ => Err(wrong()),
    }
}

fn read_paths(
    doc: &Table,
    files: &Files,
    built_in: &BTreeMap<String, String>,
    home: Option<&Path>,
    issues: &mut Vec<Issue>,
) -> BTreeMap<String, PathBuf> {
    let issue = |key: &str, why: String| files.issue(&["paths", key], why);
    let mut raw = Raw::new();
    for (key, value) in doc
        .get("paths")
        .and_then(Value::as_table)
        .into_iter()
        .flatten()
    {
        if BUILT_IN.contains(&key.as_str()) {
            let why = format!("is built in, `${{{key}}}` can't be set");
            issues.push(issue(key, why));
            continue;
        }
        let Some(written) = value.as_str() else {
            let why = format!("should be a path in quotes, not a {}", value.type_str());
            issues.push(issue(key, why));
            continue;
        };
        let folder = files.folder_of(&["paths", key]);
        raw.insert(key.clone(), (written.to_owned(), folder));
    }
    let mut paths = BTreeMap::new();
    {
        let refs = Refs::new(&raw, built_in, home, &path::env);
        for key in raw.keys() {
            match refs.resolve(key) {
                Ok(path) => {
                    paths.insert(key.clone(), path);
                }
                Err(why) => issues.push(issue(key, why)),
            }
        }
    }
    // The data folder, and what's in it, is made when something's
    // first saved.
    let data = paths.get(DATA).cloned();
    for (key, path) in &paths {
        let under_data = data.as_ref().is_some_and(|data| path.starts_with(data));
        if !under_data && !path.exists() {
            let why = format!("{} isn't there", path.display());
            issues.push(issue(key, why));
        }
    }
    paths
}

/// Sets `key = value` in the table `id` of `state`, making it a table if
/// it's anything else.
fn set_in(state: &mut Table, id: &str, key: &str, value: Value) {
    let entry = state
        .entry(id)
        .or_insert_with(|| Value::Table(Table::new()));
    if !entry.is_table() {
        *entry = Value::Table(Table::new());
    }
    if let Some(table) = entry.as_table_mut() {
        table.insert(key.to_owned(), value);
    }
}

/// The longest a save waits for another copy of the app to finish its
/// own. Past it, it saves anyway, as a copy that's stuck shouldn't stop
/// this one saving.
const LOCK_WAIT: Duration = Duration::from_secs(2);

/// An advisory lock on `<file>.lock`, held until it drops, so two copies
/// of an app take turns reading and writing the state file. `None` when
/// it can't be had in [`LOCK_WAIT`].
fn lock_state(file: &Path) -> Option<File> {
    let mut name = file.file_name()?.to_os_string();
    name.push(".lock");
    let path = file.with_file_name(name);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).ok()?;
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let lock = options.open(&path).ok()?;
    let start = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Some(lock),
            Err(TryLockError::WouldBlock) if start.elapsed() < LOCK_WAIT => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }
}

/// The id the state file's own issues are kept under.
const STATE: &str = "\u{0}state";

/// The theme `name` names: a built-in one, or a theme file when it ends
/// in `.toml` or has a `/`, taken from `folder` when relative.
fn resolve_theme(name: &str, folder: &Path, lookup: &path::Lookup<'_>) -> Result<Theme, String> {
    if let Some(theme) = Theme::named(name) {
        return Ok(theme);
    }
    let file = Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"));
    if !(file || name.contains('/')) {
        return Err(format!(
            "no built-in theme {name}: {}",
            i3tui_theme::THEMES.join(", ")
        ));
    }
    let home = path::home();
    let path = path::expand_with(name, folder, home.as_deref(), lookup)?;
    let text =
        lookup::read(&path).map_err(|err| format!("{}: {}", path.display(), lookup::why(&err)))?;
    let theme = Theme::from_toml(&text).map_err(|err| format!("{}: {err}", path.display()))?;
    let named = text
        .parse::<Table>()
        .is_ok_and(|table| table.contains_key("name"));
    Ok(match path.file_stem().and_then(|stem| stem.to_str()) {
        Some(stem) if !named => theme.with_name(stem),
        _ => theme,
    })
}

/// Whether `a` and `b` are one file: the same path, or the same file
/// once links are followed. `b` needn't be there yet.
fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    let Ok(a) = a.canonicalize() else {
        return false;
    };
    if let Ok(b) = b.canonicalize() {
        return a == b;
    }
    let (Some(folder), Some(name)) = (b.parent(), b.file_name()) else {
        return false;
    };
    folder
        .canonicalize()
        .is_ok_and(|folder| folder.join(name) == a)
}
