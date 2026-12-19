//! `${name}` in a config: a `[paths]` key, a built-in name, then an
//! environment variable.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::path::{Lookup, expand_with};

/// The names every config has: the main file's folder and the app's name.
pub(crate) const BUILT_IN: [&str; 2] = ["config", "app"];

/// What a cycle's error starts with, so it isn't wrapped again as it
/// comes back out through each key in it.
const CYCLE: &str = "a cycle: ";

/// A raw `[paths]` value and the folder of the file that wrote it.
pub(crate) type Raw = BTreeMap<String, (String, PathBuf)>;

/// Expands `[paths]` values that can name each other, each once.
pub(crate) struct Refs<'a> {
    raw: &'a Raw,
    built_in: &'a BTreeMap<String, String>,
    home: Option<&'a Path>,
    env: &'a Lookup<'a>,
    done: RefCell<BTreeMap<String, Result<PathBuf, String>>>,
    stack: RefCell<Vec<String>>,
}

impl<'a> Refs<'a> {
    pub(crate) fn new(
        raw: &'a Raw,
        built_in: &'a BTreeMap<String, String>,
        home: Option<&'a Path>,
        env: &'a Lookup<'a>,
    ) -> Self {
        Self {
            raw,
            built_in,
            home,
            env,
            done: RefCell::default(),
            stack: RefCell::default(),
        }
    }

    /// The `[paths]` key `key`, expanded.
    pub(crate) fn resolve(&self, key: &str) -> Result<PathBuf, String> {
        if let Some(done) = self.done.borrow().get(key) {
            return done.clone();
        }
        let Some((raw, folder)) = self.raw.get(key) else {
            return Err(format!("${key} isn't set"));
        };
        {
            let stack = self.stack.borrow();
            if let Some(from) = stack.iter().position(|at| at == key) {
                let mut chain: Vec<String> = stack[from..]
                    .iter()
                    .map(|at| format!("${{{at}}}"))
                    .collect();
                chain.push(format!("${{{key}}}"));
                return Err(format!("{CYCLE}{}", chain.join(" uses ")));
            }
        }
        self.stack.borrow_mut().push(key.to_owned());
        let out = expand_with(raw, folder, self.home, &|name| self.lookup(name));
        self.stack.borrow_mut().pop();
        self.done.borrow_mut().insert(key.to_owned(), out.clone());
        out
    }

    /// `name` as a `${name}` reads: built in, then `[paths]`, then the
    /// environment.
    pub(crate) fn lookup(&self, name: &str) -> Result<Option<String>, String> {
        if let Some(value) = self.built_in.get(name) {
            return Ok(Some(value.clone()));
        }
        if self.raw.contains_key(name) {
            return match self.resolve(name) {
                Ok(path) => Ok(Some(path.to_string_lossy().into_owned())),
                Err(why) if why.starts_with(CYCLE) => Err(why),
                Err(why) => Err(format!("${{{name}}} doesn't expand: {why}")),
            };
        }
        (self.env)(name)
    }
}

/// A lookup over names already expanded, then the environment.
pub(crate) fn known<'a>(
    vars: &'a BTreeMap<String, String>,
    env: &'a Lookup<'a>,
) -> impl Fn(&str) -> Result<Option<String>, String> + 'a {
    move |name| match vars.get(name) {
        Some(value) => Ok(Some(value.clone())),
        None => env(name),
    }
}
