//! A JSON value as lines you open and close: each line a key (or an
//! index) and its value, held by its path from the root.
//!
//! ```
//! use std::collections::HashSet;
//! use i3tui_content::inspect::{Step, lines, path_text};
//! use serde_json::json;
//!
//! let value = json!({"story": {"sources": [6, 7]}});
//! let open = HashSet::from([Vec::new()]);
//! assert_eq!(lines(&value, &open).len(), 2);
//! assert_eq!(path_text(&[Step::Key("a b".into()), Step::Index(2)]), r#"["a b"][2]"#);
//! ```

use std::collections::HashSet;
use std::hash::BuildHasher;

use serde_json::Value;

/// A part of a path: an object's key or an array's index.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Step {
    /// An object's key.
    Key(String),
    /// An array's index.
    Index(usize),
}

/// One line showing: its path, its level, what it's called, and whether
/// it's a container, open or not.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    /// Its path from the root.
    pub path: Vec<Step>,
    /// Its level: 0 for the root.
    pub depth: usize,
    /// Its key, quoted as JSON when it holds a control character, or its
    /// index. The root's is empty.
    pub name: String,
    /// Whether it's an object or an array, open or not.
    pub container: Option<bool>,
}

/// `path` as text: `a.b[2].c`, a key that isn't a plain name quoted in
/// brackets (`a["x.y"][""]`).
#[must_use]
pub fn path_text(path: &[Step]) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    for step in path {
        match step {
            Step::Key(key) if plain_name(key) => {
                if !text.is_empty() {
                    text.push('.');
                }
                text.push_str(key);
            }
            Step::Key(key) => {
                let quoted = serde_json::to_string(key).unwrap_or_default();
                let _ = write!(text, "[{quoted}]");
            }
            Step::Index(at) => {
                let _ = write!(text, "[{at}]");
            }
        }
    }
    text
}

/// Whether `key` reads as itself after a dot: a letter or `_`, then
/// letters, digits and `_`.
fn plain_name(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// The value at `path` in `value`.
#[must_use]
pub fn value_at<'a>(value: &'a Value, path: &[Step]) -> Option<&'a Value> {
    path.iter().try_fold(value, |value, step| match step {
        Step::Key(key) => value.get(key),
        Step::Index(at) => value.get(at),
    })
}

/// Whether `value` is an object or an array.
#[must_use]
pub fn is_container(value: &Value) -> bool {
    matches!(value, Value::Object(_) | Value::Array(_))
}

/// The lines showing of `value`: the root, and each open container's
/// members under it.
#[must_use]
pub fn lines<S: BuildHasher>(value: &Value, open: &HashSet<Vec<Step>, S>) -> Vec<Shown> {
    let mut out = Vec::new();
    walk(value, open, &[], String::new(), 0, &mut out);
    out
}

fn walk<S: BuildHasher>(
    value: &Value,
    open: &HashSet<Vec<Step>, S>,
    path: &[Step],
    name: String,
    depth: usize,
    out: &mut Vec<Shown>,
) {
    let container = is_container(value);
    let opened = container && open.contains(path);
    out.push(Shown {
        path: path.to_vec(),
        depth,
        name,
        container: container.then_some(opened),
    });
    if !opened {
        return;
    }
    for (step, member) in members(value) {
        let mut at = path.to_vec();
        let name = match &step {
            // A key with a newline or an escape in it quoted, as JSON.
            Step::Key(key) if key.contains(char::is_control) => {
                Value::String(key.clone()).to_string()
            }
            Step::Key(key) => key.clone(),
            Step::Index(index) => index.to_string(),
        };
        at.push(step);
        walk(member, open, &at, name, depth + 1, out);
    }
}

/// An object's or an array's members, each its step and value.
fn members(value: &Value) -> Vec<(Step, &Value)> {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, member)| (Step::Key(key.clone()), member))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, member)| (Step::Index(index), member))
            .collect(),
        _ => Vec::new(),
    }
}

/// The path of every container in `value`, the root's included, down to
/// `depth` levels below the root (`usize::MAX` for all of them).
#[must_use]
pub fn containers(value: &Value, depth: usize) -> Vec<Vec<Step>> {
    let mut out = Vec::new();
    let mut stack = vec![(Vec::new(), value)];
    while let Some((path, value)) = stack.pop() {
        if !is_container(value) || path.len() > depth {
            continue;
        }
        for (step, member) in members(value) {
            let mut at = path.clone();
            at.push(step);
            stack.push((at, member));
        }
        out.push(path);
    }
    out
}

/// Every key and scalar of `value` with its path, in the order lines
/// show them, for a search.
#[must_use]
pub fn every(value: &Value) -> Vec<(Vec<Step>, String)> {
    let mut out = Vec::new();
    let mut stack = vec![(Vec::new(), value)];
    while let Some((path, value)) = stack.pop() {
        let key = match path.last() {
            Some(Step::Key(key)) => key.clone(),
            Some(Step::Index(at)) => at.to_string(),
            None => String::new(),
        };
        let said = if is_container(value) {
            key
        } else {
            format!("{key} {}", scalar_text(value))
        };
        let children = members(value);
        out.push((path.clone(), said));
        for (step, member) in children.into_iter().rev() {
            let mut at = path.clone();
            at.push(step);
            stack.push((at, member));
        }
    }
    out
}

/// A scalar as JSON writes it, a string with its quotes, so a newline or
/// an escape in it shows and is never drawn.
#[must_use]
pub fn scalar_text(value: &Value) -> String {
    // `-0.0` is the same number as `0.0`, and reads oddly.
    let text = value.to_string();
    if value.as_f64() == Some(0.0) {
        text.trim_start_matches('-').to_owned()
    } else {
        text
    }
}
