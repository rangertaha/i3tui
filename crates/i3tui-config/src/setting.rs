//! [`ConfigPath`]: a path setting in a component's section, expanded as
//! the config expands its own paths.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde::{Deserialize, Deserializer};

use crate::path::{self, expand_with};
use crate::refs::known;

/// A path in a component's section, expanded when the section is read:
/// `~`, `${NAME}` for a `[paths]` key, a built-in name or an
/// environment variable, `${NAME:-default}`, and relative to the folder
/// of the file that set the section.
///
/// ```
/// use std::path::Path;
/// use i3tui_config::{Config, ConfigPath};
///
/// let config = Config::from_toml(
///     "[paths]\ndata = \"/srv/rss\"\n[components.rss]\ndb = \"${data}/rss.db\"\n",
/// );
/// let db: ConfigPath = config.setting("rss", "db").unwrap().unwrap();
/// assert_eq!(db.as_path(), Path::new("/srv/rss/rss.db"));
/// ```
///
/// Read with `cx.use_config`, a value that doesn't expand is an issue
/// on its line, like any value of the wrong type. Read with no config
/// around it, only `~` and environment variables expand, from the
/// current folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConfigPath(PathBuf);

impl ConfigPath {
    /// The path.
    #[must_use]
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    /// The path, owned.
    #[must_use]
    pub fn into_path_buf(self) -> PathBuf {
        self.0
    }
}

impl Deref for ConfigPath {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for ConfigPath {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl From<ConfigPath> for PathBuf {
    fn from(path: ConfigPath) -> Self {
        path.0
    }
}

impl<'de> Deserialize<'de> for ConfigPath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        let scope = SCOPE.with(|scope| scope.borrow().clone());
        let expanded = scope.map_or_else(
            || path::expand(&raw, &std::env::current_dir().unwrap_or_default()),
            |scope| scope.expand(&raw),
        );
        expanded.map(Self).map_err(serde::de::Error::custom)
    }
}

/// What a section's paths expand with: the names a config knows and the
/// folder relative paths are taken from.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Scope {
    pub(crate) vars: Rc<BTreeMap<String, String>>,
    pub(crate) folder: PathBuf,
}

impl Scope {
    pub(crate) fn expand(&self, raw: &str) -> Result<PathBuf, String> {
        let home = path::home();
        let lookup = known(&self.vars, &path::env);
        expand_with(raw, &self.folder, home.as_deref(), &lookup)
    }
}

thread_local! {
    static SCOPE: RefCell<Option<Scope>> = const { RefCell::new(None) };
}

/// Runs `read` with `scope` as what a [`ConfigPath`] expands with.
pub(crate) fn within<R>(scope: Option<Scope>, read: impl FnOnce() -> R) -> R {
    struct Restore(Option<Scope>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let old = self.0.take();
            SCOPE.with(|scope| *scope.borrow_mut() = old);
        }
    }
    let old = SCOPE.with(|cell| cell.replace(scope));
    let _restore = Restore(old);
    read()
}
