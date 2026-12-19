//! The app directory: which apps exist, the intents they handle, and how
//! to start one when nothing running handles a raise.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The apps a TOML file lists, each an `[[app]]` table.
///
/// ```toml
/// [[app]]
/// name = "charts"
/// title = "Charts"
/// start = { component = "chart" }
/// intents = [{ name = "ViewChart", contexts = ["fdc3.instrument"] }]
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Directory {
    /// The apps, in the file's order.
    #[serde(default, rename = "app")]
    pub apps: Vec<AppRecord>,
}

/// One app in the directory.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AppRecord {
    /// Its name, unique in the directory.
    pub name: String,
    /// Its title, as shown. Its name when it has none.
    #[serde(default)]
    pub title: Option<String>,
    /// How to start it. With none it's only found, never started.
    #[serde(default)]
    pub start: Option<Start>,
    /// The intents it handles.
    #[serde(default)]
    pub intents: Vec<IntentDecl>,
}

/// How an app is started.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Start {
    /// A registered component, by name, opened in a new pane.
    Component(String),
    /// A program, when the host runs programs.
    Command(String),
}

/// An intent an app handles, and for which context types.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct IntentDecl {
    /// The intent's name (`ViewChart`).
    pub name: String,
    /// The context types it takes. None is any.
    #[serde(default)]
    pub contexts: Vec<String>,
}

impl IntentDecl {
    /// Whether it's `intent` (any, when `None`) for a context of `kind`.
    #[must_use]
    pub fn takes(&self, intent: Option<&str>, kind: &str) -> bool {
        intent.is_none_or(|intent| intent == self.name) && takes_kind(&self.contexts, kind)
    }
}

/// Whether a handler of `contexts` takes a context of `kind`: none
/// listed, `*`, or `kind` itself.
pub(crate) fn takes_kind(contexts: &[String], kind: &str) -> bool {
    contexts.is_empty() || contexts.iter().any(|c| c == "*" || c == kind)
}

impl AppRecord {
    /// Its title, or its name when it has none.
    #[must_use]
    pub fn title(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.name)
    }
}

/// The most of an app directory file read: one bigger is refused.
pub const LARGEST: u64 = 8 * 1024 * 1024;

/// Why a directory didn't load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectoryError {
    /// The file couldn't be read.
    Read {
        /// The file.
        path: PathBuf,
        /// What the system said.
        error: String,
    },
    /// The TOML didn't read as a directory.
    Parse(String),
}

impl fmt::Display for DirectoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, error } => write!(f, "{}: {error}", path.display()),
            Self::Parse(error) => write!(f, "the app directory: {error}"),
        }
    }
}

impl std::error::Error for DirectoryError {}

impl Directory {
    /// The directory in `text`, TOML. Each app has a name no other has,
    /// and each intent a name.
    pub fn from_toml(text: &str) -> Result<Self, DirectoryError> {
        let directory: Self =
            toml::from_str(text).map_err(|error| DirectoryError::Parse(error.to_string()))?;
        let mut seen = std::collections::HashSet::new();
        for app in &directory.apps {
            if app.name.trim().is_empty() {
                return Err(DirectoryError::Parse("an app with no name".to_owned()));
            }
            if !seen.insert(app.name.as_str()) {
                return Err(DirectoryError::Parse(format!("app {} twice", app.name)));
            }
            if app
                .intents
                .iter()
                .any(|intent| intent.name.trim().is_empty())
            {
                return Err(DirectoryError::Parse(format!(
                    "app {} has an intent with no name",
                    app.name
                )));
            }
        }
        Ok(directory)
    }

    /// The directory in the TOML file at `path`. A file over [`LARGEST`]
    /// bytes, a pipe or a device is refused.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, DirectoryError> {
        let path = path.as_ref();
        let text =
            i3tui_text::file::read_text(path, LARGEST).map_err(|error| DirectoryError::Read {
                path: path.to_owned(),
                error: error.to_string(),
            })?;
        Self::from_toml(&text)
    }

    /// Adds the apps in `other`. One named as an app here already takes
    /// its place, so a later file overrides an earlier one, app by app.
    pub fn merge(&mut self, other: Self) {
        for app in other.apps {
            match self.apps.iter_mut().find(|had| had.name == app.name) {
                Some(had) => *had = app,
                None => self.apps.push(app),
            }
        }
    }

    /// The app named `name`.
    #[must_use]
    pub fn app(&self, name: &str) -> Option<&AppRecord> {
        self.apps.iter().find(|app| app.name == name)
    }

    /// Each app that handles `intent` (any, when `None`) for a context of
    /// `kind`, with the intent it handles it as.
    pub fn handlers<'a>(
        &'a self,
        intent: Option<&'a str>,
        kind: &'a str,
    ) -> impl Iterator<Item = (&'a AppRecord, &'a IntentDecl)> + 'a {
        self.apps.iter().flat_map(move |app| {
            app.intents
                .iter()
                .filter(move |decl| decl.takes(intent, kind))
                .map(move |decl| (app, decl))
        })
    }
}
