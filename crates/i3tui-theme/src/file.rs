//! Themes from TOML.
//!
//! ```toml
//! name = "ocean"
//! base = "i3tui"
//!
//! [palette]
//! primary = "#3d8bfd"
//!
//! [roles]
//! focused = "primary"
//! selected = "#1c3a5e"
//! ```
//!
//! `base` fills in what the file leaves out. A role names a palette colour,
//! gives its own, or says `transparent`. Other tables, like
//! `[breakpoints]`, are left to the crates that read them.

use std::fmt::{self, Write as _};
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::colour::Rgb;
use crate::palette::Swatch;
use crate::role::Role;
use crate::theme::{Source, Theme};

/// The most of a theme file read: one bigger is refused.
pub const LARGEST: u64 = 1024 * 1024;

/// Why a theme file didn't load.
#[derive(Debug)]
pub enum ThemeError {
    /// The file couldn't be read.
    Read(PathBuf, std::io::Error),
    /// It isn't TOML.
    Toml(String),
    /// `base` names no built-in theme.
    NoBase(String),
    /// A key the theme has no place for, like a palette colour or a role
    /// that doesn't exist.
    Unknown(String),
    /// A value that isn't what its key takes.
    Bad {
        /// The key, like `palette.primary`.
        key: String,
        /// What it takes.
        want: &'static str,
    },
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(path, e) => write!(f, "can't read {}: {e}", path.display()),
            Self::Toml(e) => write!(f, "not a theme file: {e}"),
            Self::NoBase(name) => {
                write!(f, "no built-in theme {name}: {}", crate::THEMES.join(", "))
            }
            Self::Unknown(key) => write!(f, "a theme has no {key}"),
            Self::Bad { key, want } => write!(f, "{key} takes {want}"),
        }
    }
}

impl std::error::Error for ThemeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(_, e) => Some(e),
            _ => None,
        }
    }
}

/// The string at `key`, or why not.
fn string<'a>(value: &'a Value, key: &str, want: &'static str) -> Result<&'a str, ThemeError> {
    value.as_str().ok_or_else(|| ThemeError::Bad {
        key: key.to_owned(),
        want,
    })
}

/// `table`'s keys with a nested table's joined by dots, so `series.1 = …`
/// and `"series.1" = …` read the same.
fn flat<'a>(prefix: &str, table: &'a Table, out: &mut Vec<(String, &'a Value)>) {
    for (key, value) in table {
        let key = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            Value::Table(inner) => flat(&key, inner, out),
            _ => out.push((key, value)),
        }
    }
}

const SOURCE: &str = "a palette colour's name, #rrggbb or transparent";

impl Theme {
    /// The theme a TOML text describes, named `custom` if it doesn't say.
    pub fn from_toml(text: &str) -> Result<Self, ThemeError> {
        let table: Table = text
            .parse()
            .map_err(|e: toml::de::Error| ThemeError::Toml(e.message().to_owned()))?;
        let base = match table.get("base") {
            Some(base) => {
                let name = string(base, "base", "a theme's name")?;
                Self::named(name).ok_or_else(|| ThemeError::NoBase(name.to_owned()))?
            }
            None => Self::default(),
        };
        let name = match table.get("name") {
            Some(name) => string(name, "name", "a string")?,
            None => "custom",
        };
        let mut theme = base.with_name(name);
        if let Some(palette) = table.get("palette") {
            let palette = palette.as_table().ok_or_else(|| ThemeError::Bad {
                key: "palette".to_owned(),
                want: "a table",
            })?;
            for (key, value) in palette {
                let what = format!("palette.{key}");
                let swatch = Swatch::named(key).ok_or_else(|| ThemeError::Unknown(what.clone()))?;
                let colour: Rgb =
                    string(value, &what, "#rrggbb")?
                        .parse()
                        .map_err(|_| ThemeError::Bad {
                            key: what,
                            want: "#rrggbb",
                        })?;
                theme = theme.with_swatch(swatch, colour);
            }
        }
        if let Some(roles) = table.get("roles") {
            let roles = roles.as_table().ok_or_else(|| ThemeError::Bad {
                key: "roles".to_owned(),
                want: "a table",
            })?;
            let mut pairs = Vec::new();
            flat("", roles, &mut pairs);
            for (key, value) in pairs {
                let what = format!("roles.{key}");
                let role = Role::named(&key).ok_or_else(|| ThemeError::Unknown(what.clone()))?;
                let source =
                    Source::read(string(value, &what, SOURCE)?).ok_or(ThemeError::Bad {
                        key: what,
                        want: SOURCE,
                    })?;
                theme = theme.with_role(role, source);
            }
        }
        Ok(theme)
    }

    /// The theme in the TOML file at `path`, named after the file if it
    /// doesn't say. A leading `~/` is your home folder. A file over
    /// [`LARGEST`] bytes, a pipe or a device is refused.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, ThemeError> {
        let path = home(path.as_ref());
        let text = i3tui_text::file::read_text(&path, LARGEST)
            .map_err(|e| ThemeError::Read(path.clone(), e))?;
        let theme = Self::from_toml(&text)?;
        let named = text
            .parse::<Table>()
            .is_ok_and(|table| table.contains_key("name"));
        Ok(match path.file_stem().and_then(|stem| stem.to_str()) {
            Some(stem) if !named => theme.with_name(stem),
            _ => theme,
        })
    }

    /// This theme as a TOML file, every colour and role written out, so it
    /// reads back as the same theme.
    #[must_use]
    pub fn to_toml(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "name = {}", quoted(self.name()));
        out.push_str("\n[palette]\n");
        for swatch in Swatch::all() {
            let _ = writeln!(
                out,
                "{} = \"{}\"",
                swatch.name(),
                self.palette().get(swatch)
            );
        }
        out.push_str("\n[roles]\n");
        for role in Role::all() {
            let _ = writeln!(out, "{} = \"{}\"", quoted(role.name()), self.source(role));
        }
        out
    }
}

/// `text` as a TOML basic string.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `path` with a leading `~/` put in your home folder.
fn home(path: &Path) -> PathBuf {
    match (path.strip_prefix("~"), std::env::var_os("HOME")) {
        (Ok(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => path.to_path_buf(),
    }
}
