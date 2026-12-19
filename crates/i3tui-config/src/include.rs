//! `include = [...]`: other config files read under this one, and which
//! file set each key, for issues and relative paths.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use toml::{Table, Value};

use crate::issue::Issue;
use crate::locate::{line_at, line_of};
use crate::lookup;
use crate::path::{Lookup, expand_with};
use crate::refs::{Raw, Refs};

/// The top key that lists the files to include.
pub(crate) const INCLUDE: &str = "include";

/// How deep includes can nest before it's an issue.
const DEEPEST: usize = 16;

/// One file that was read.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Source {
    /// `None` for a config from text.
    pub(crate) path: Option<PathBuf>,
    pub(crate) text: Rc<str>,
}

/// Every file read for a config, the main one first, and the file that
/// last set each key.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Files {
    pub(crate) sources: Vec<Source>,
    /// By the key's path, an index into `sources`.
    pub(crate) origins: BTreeMap<Vec<String>, usize>,
    /// The main file's folder, `${config}`.
    pub(crate) folder: PathBuf,
}

impl Files {
    /// The file that set the key at `path`, or the nearest table above
    /// it that's set, the main file when none is.
    fn origin(&self, path: &[&str]) -> usize {
        (0..=path.len())
            .rev()
            .find_map(|len| {
                let key: Vec<String> = path[..len].iter().map(|&part| part.to_owned()).collect();
                self.origins.get(&key).copied()
            })
            .unwrap_or(0)
    }

    /// An issue about the key at `path`, on its file and line.
    pub(crate) fn issue(&self, path: &[&str], why: impl Into<String>) -> Issue {
        let key = path.join(".");
        match self.sources.get(self.origin(path)) {
            Some(source) => {
                Issue::new(source.path.as_deref(), key, why).at(line_of(&source.text, path))
            }
            None => Issue::new(None, key, why),
        }
    }

    /// The folder of the file that set the key at `path`, where a
    /// relative path written there is taken from.
    pub(crate) fn folder_of(&self, path: &[&str]) -> PathBuf {
        self.sources
            .get(self.origin(path))
            .and_then(|source| source.path.as_deref()?.parent())
            .map_or_else(|| self.folder.clone(), Path::to_path_buf)
    }
}

/// The main file and everything it includes, read and merged.
pub(crate) struct Gathered {
    pub(crate) files: Files,
    pub(crate) doc: Table,
    pub(crate) issues: Vec<Issue>,
    /// Each file that didn't parse, its `why` the parser's message alone.
    pub(crate) unparsed: Vec<Issue>,
}

/// Reads `text`, the main file at `file`, and the files it includes.
/// Each file's includes come before it, in order, and later wins.
pub(crate) fn gather(
    text: &str,
    file: Option<&Path>,
    folder: &Path,
    built_in: &BTreeMap<String, String>,
    home: Option<&Path>,
    env: &Lookup<'_>,
) -> Gathered {
    let mut reader = Reader {
        files: Files {
            sources: vec![Source {
                path: file.map(Path::to_path_buf),
                text: Rc::from(text),
            }],
            origins: BTreeMap::new(),
            folder: folder.to_path_buf(),
        },
        layers: Vec::new(),
        issues: Vec::new(),
        unparsed: Vec::new(),
        seen: Vec::new(),
        built_in,
        home,
        env,
    };
    let mut stack: Vec<PathBuf> = file
        .and_then(|file| file.canonicalize().ok())
        .into_iter()
        .collect();
    reader.seen.clone_from(&stack);
    match text.parse::<Table>() {
        Ok(table) => reader.visit(0, table, &mut stack),
        Err(err) => {
            let line = line_at(text, err.span().map(|span| span.start));
            let why = format!("doesn't parse, the defaults are used: {}", err.message());
            reader.issues.push(Issue::new(file, "", why).at(line));
            reader
                .unparsed
                .push(Issue::new(file, "", err.message()).at(line));
        }
    }
    let mut doc = Table::new();
    let mut at = Vec::new();
    for (index, layer) in std::mem::take(&mut reader.layers) {
        lay(&mut doc, layer, index, &mut at, &mut reader.files.origins);
    }
    Gathered {
        files: reader.files,
        doc,
        issues: reader.issues,
        unparsed: reader.unparsed,
    }
}

struct Reader<'a> {
    files: Files,
    /// Each file's table without its `include`, in merge order.
    layers: Vec<(usize, Table)>,
    issues: Vec<Issue>,
    unparsed: Vec<Issue>,
    /// Every file read so far, by its real path.
    seen: Vec<PathBuf>,
    built_in: &'a BTreeMap<String, String>,
    home: Option<&'a Path>,
    env: &'a Lookup<'a>,
}

impl Reader<'_> {
    /// An issue on `include` in the file at `index`.
    fn issue(&mut self, index: usize, why: String) {
        let source = &self.files.sources[index];
        let line = line_of(&source.text, &[INCLUDE]);
        self.issues
            .push(Issue::new(source.path.as_deref(), INCLUDE, why).at(line));
    }

    fn folder(&self, index: usize) -> PathBuf {
        self.files.sources[index]
            .path
            .as_deref()
            .and_then(Path::parent)
            .map_or_else(|| self.files.folder.clone(), Path::to_path_buf)
    }

    /// The file at `index`, its includes read first.
    fn visit(&mut self, index: usize, mut table: Table, stack: &mut Vec<PathBuf>) {
        if let Some(value) = table.remove(INCLUDE) {
            let entries = match value {
                Value::Array(entries) => entries,
                Value::String(_) => vec![value],
                other => {
                    let why = format!(
                        "should be a list of paths in quotes, not a {}",
                        other.type_str()
                    );
                    self.issue(index, why);
                    Vec::new()
                }
            };
            let folder = self.folder(index);
            // An include can use the `[paths]` of its own file.
            let raw: Raw = table
                .get("paths")
                .and_then(Value::as_table)
                .into_iter()
                .flatten()
                .filter_map(|(key, value)| {
                    Some((key.clone(), (value.as_str()?.to_owned(), folder.clone())))
                })
                .collect();
            let (built_in, home, env) = (self.built_in, self.home, self.env);
            let refs = Refs::new(&raw, built_in, home, env);
            for entry in entries {
                let Some(written) = entry.as_str() else {
                    let why = format!("should be a path in quotes, not a {}", entry.type_str());
                    self.issue(index, why);
                    continue;
                };
                let path = match expand_with(written, &folder, home, &|name| refs.lookup(name)) {
                    Ok(path) => path,
                    Err(why) => {
                        self.issue(index, format!("{written}: {why}"));
                        continue;
                    }
                };
                let wild = path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().contains(['*', '?']));
                let found = if wild {
                    match glob(&path) {
                        Ok(found) => found,
                        Err(why) => {
                            self.issue(index, format!("{written}: {why}"));
                            continue;
                        }
                    }
                } else {
                    vec![path]
                };
                for path in found {
                    self.include(index, &path, stack);
                }
            }
        }
        self.layers.push((index, table));
    }

    /// The file at `path`, included from the file at `from`.
    fn include(&mut self, from: usize, path: &Path, stack: &mut Vec<PathBuf>) {
        let shown = path.display().to_string();
        if stack.len() > DEEPEST {
            self.issue(
                from,
                format!("{shown}: includes nest more than {DEEPEST} deep"),
            );
            return;
        }
        let real = match path.canonicalize() {
            Ok(real) => real,
            Err(err) => {
                self.issue(from, format!("{shown}: {}", lookup::why(&err)));
                return;
            }
        };
        if let Some(first) = stack.iter().position(|at| *at == real) {
            let chain: Vec<String> = stack[first..]
                .iter()
                .chain([&real])
                .map(|at| at.display().to_string())
                .collect();
            self.issue(
                from,
                format!("{shown}: includes itself, {}", chain.join(" includes ")),
            );
            return;
        }
        if self.seen.contains(&real) {
            self.issue(
                from,
                format!("{shown}: already read, each file is read once"),
            );
            return;
        }
        self.seen.push(real.clone());
        let text = match lookup::read(path) {
            Ok(text) => text,
            Err(err) => {
                self.issue(from, format!("{shown}: {}", lookup::why(&err)));
                return;
            }
        };
        let index = self.files.sources.len();
        let parsed = text.parse::<Table>();
        self.files.sources.push(Source {
            path: Some(path.to_path_buf()),
            text: Rc::from(text.as_str()),
        });
        match parsed {
            Ok(table) => {
                stack.push(real);
                self.visit(index, table, stack);
                stack.pop();
            }
            Err(err) => {
                let line = line_at(&text, err.span().map(|span| span.start));
                let why = format!("doesn't parse, it's left out: {}", err.message());
                self.issues.push(Issue::new(Some(path), "", why).at(line));
                self.unparsed
                    .push(Issue::new(Some(path), "", err.message()).at(line));
            }
        }
    }
}

/// The files `pattern` matches, by name. Only its last part can have
/// `*` or `?`, and a folder that isn't there matches nothing. Files
/// whose names start with a dot match only a pattern that does.
fn glob(pattern: &Path) -> Result<Vec<PathBuf>, String> {
    let (Some(folder), Some(name)) = (pattern.parent(), pattern.file_name()) else {
        return Err("a pattern with no file name".to_owned());
    };
    if folder.to_string_lossy().contains(['*', '?']) {
        return Err("only the file name can have `*` or `?`, not a folder".to_owned());
    }
    let name: Vec<char> = name.to_string_lossy().chars().collect();
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(format!("{}: {}", folder.display(), lookup::why(&err))),
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| !entry.path().is_dir())
        .filter(|entry| {
            let file: Vec<char> = entry.file_name().to_string_lossy().chars().collect();
            (name.first() == Some(&'.') || file.first() != Some(&'.')) && matches(&name, &file)
        })
        .map(|entry| entry.path())
        .collect();
    found.sort();
    Ok(found)
}

/// Whether `name` matches `pattern`, where `*` is any run of letters and
/// `?` is one.
fn matches(pattern: &[char], name: &[char]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some(('*', rest)) => (0..=name.len()).any(|skip| matches(rest, &name[skip..])),
        Some(('?', rest)) => !name.is_empty() && matches(rest, &name[1..]),
        Some((c, rest)) => name.first() == Some(c) && matches(rest, &name[1..]),
    }
}

/// `over`, from the file at `index`, laid on `base`: tables merge key by
/// key, and arrays and values replace. Each key it sets is marked as
/// set by that file.
fn lay(
    base: &mut Table,
    over: Table,
    index: usize,
    at: &mut Vec<String>,
    origins: &mut BTreeMap<Vec<String>, usize>,
) {
    for (key, value) in over {
        at.push(key.clone());
        origins.insert(at.clone(), index);
        match (base.get_mut(&key), value) {
            (Some(Value::Table(base)), Value::Table(over)) => lay(base, over, index, at, origins),
            (_, value) => {
                // What the replaced value set is gone with it.
                origins.retain(|path, _| path.len() <= at.len() || !path.starts_with(at));
                mark(&value, index, at, origins);
                base.insert(key, value);
            }
        }
        at.pop();
    }
}

/// Marks every key in `value` as set by the file at `index`.
fn mark(
    value: &Value,
    index: usize,
    at: &mut Vec<String>,
    origins: &mut BTreeMap<Vec<String>, usize>,
) {
    if let Value::Table(table) = value {
        for (key, value) in table {
            at.push(key.clone());
            origins.insert(at.clone(), index);
            mark(value, index, at, origins);
            at.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn stars_and_marks_match_as_a_shell_does() {
        let ok = |pattern: &str, name: &str| {
            let pattern: Vec<char> = pattern.chars().collect();
            let name: Vec<char> = name.chars().collect();
            matches(&pattern, &name)
        };
        assert!(ok("*.toml", "a.toml"));
        assert!(ok("*.toml", ".toml"));
        assert!(!ok("*.toml", "a.toml.bak"));
        assert!(ok("1?-*.toml", "10-net.toml"));
        assert!(!ok("1?-*.toml", "1-net.toml"));
        assert!(ok("*", ""));
    }
}
