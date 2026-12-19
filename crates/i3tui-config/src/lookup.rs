//! Where an app's config file is: `--config`, your config folder, then
//! beside the app.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use crate::issue::Issue;

/// The most of a config file read. One bigger is an issue, not read.
pub const LARGEST: u64 = 1024 * 1024;

/// How to find an app's config file. The first that's there is read:
///
/// 1. the path given with `--config path` ([`Lookup::flag`] or
///    [`Lookup::args`]). When you give one, it's the only place looked.
/// 2. `<app>.toml` in your config folder, `~/.config/i3tui/`
///    (`$XDG_CONFIG_HOME/i3tui/` when that's set)
/// 3. `<app>.toml` in each folder given with [`Lookup::beside`], the
///    running program's own folder when you give none
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup {
    app: String,
    flag: Option<String>,
    home: Option<PathBuf>,
    beside: Vec<PathBuf>,
}

impl Lookup {
    /// The config of the app named `app`, read from `<app>.toml`.
    #[must_use]
    pub fn new(app: impl Into<String>) -> Self {
        Self {
            app: app.into(),
            flag: None,
            home: config_home(),
            beside: Vec::new(),
        }
    }

    /// The app's name.
    #[must_use]
    pub fn app(&self) -> &str {
        &self.app
    }

    /// Reads this path and no other, as `--config path` does. `~` and
    /// `$VARS` expand, and a relative path is taken from where you ran
    /// the app.
    #[must_use]
    pub fn flag(mut self, path: impl Into<String>) -> Self {
        self.flag = Some(path.into());
        self
    }

    /// Takes `--config path` or `--config=path` from the program's
    /// arguments, the program's name left out. Without one it changes
    /// nothing.
    #[must_use]
    pub fn args<I>(mut self, args: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<OsString>,
    {
        let mut args = args.into_iter().map(Into::into);
        while let Some(arg) = args.next() {
            let arg = arg.to_string_lossy().into_owned();
            if arg == "--" {
                break;
            }
            if arg == "--config" {
                if let Some(path) = args.next() {
                    self.flag = Some(path.to_string_lossy().into_owned());
                }
            } else if let Some(path) = arg.strip_prefix("--config=") {
                self.flag = Some(path.to_owned());
            }
        }
        self
    }

    /// Looks for `<app>.toml` in `folder` after your config folder.
    /// Given more than once, they're looked in in order.
    #[must_use]
    pub fn beside(mut self, folder: impl Into<PathBuf>) -> Self {
        self.beside.push(folder.into());
        self
    }

    /// Looks in `folder` in place of `~/.config/i3tui`, `None` for no
    /// config folder at all.
    #[must_use]
    pub fn config_folder(mut self, folder: Option<PathBuf>) -> Self {
        self.home = folder;
        self
    }

    /// Every file looked for, in order.
    #[must_use]
    pub fn candidates(&self) -> Vec<PathBuf> {
        if let Some(flag) = &self.flag {
            let here = std::env::current_dir().unwrap_or_default();
            return vec![crate::path::expand(flag, &here).unwrap_or_else(|_| PathBuf::from(flag))];
        }
        let name = format!("{}.toml", self.app);
        let beside = if self.beside.is_empty() {
            program_folder().into_iter().collect()
        } else {
            self.beside.clone()
        };
        self.home
            .iter()
            .chain(beside.iter())
            .map(|folder| folder.join(&name))
            .collect()
    }

    /// The first file there, read, and what went wrong on the way.
    pub(crate) fn find(&self) -> (Option<(PathBuf, String)>, Vec<Issue>) {
        let mut issues = Vec::new();
        if let Some(flag) = &self.flag {
            let here = std::env::current_dir().unwrap_or_default();
            let path = match crate::path::expand(flag, &here) {
                Ok(path) => path,
                Err(why) => {
                    issues.push(Issue::new(
                        Some(Path::new(flag)),
                        "",
                        format!("--config: {why}"),
                    ));
                    return (None, issues);
                }
            };
            return match read(&path) {
                Ok(text) => (Some((path, text)), issues),
                Err(err) => {
                    issues.push(Issue::new(Some(&path), "", why(&err)));
                    (None, issues)
                }
            };
        }
        let candidates = self.candidates();
        for path in &candidates {
            match read(path) {
                Ok(text) => return (Some((path.clone(), text)), issues),
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Err(err) => issues.push(Issue::new(Some(path), "", why(&err))),
            }
        }
        let looked: Vec<String> = candidates
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        issues.push(Issue::new(
            None,
            "",
            format!(
                "no config file, the defaults are used. Looked for {}",
                looked.join(", ")
            ),
        ));
        (None, issues)
    }
}

impl From<&str> for Lookup {
    fn from(app: &str) -> Self {
        Self::new(app)
    }
}

impl From<String> for Lookup {
    fn from(app: String) -> Self {
        Self::new(app)
    }
}

/// The file at `path` as text, through the one bounded reader.
pub(crate) fn read(path: &Path) -> io::Result<String> {
    i3tui_text::file::read_text(path, LARGEST)
}

/// An error reading a file, in a few words.
pub(crate) fn why(err: &io::Error) -> String {
    match err.kind() {
        io::ErrorKind::NotFound => "the file isn't there".to_owned(),
        io::ErrorKind::IsADirectory => "a folder, not a file".to_owned(),
        io::ErrorKind::FileTooLarge => format!("over {LARGEST} bytes, not read"),
        io::ErrorKind::InvalidData => "not UTF-8 text".to_owned(),
        _ => format!("can't read it: {err}"),
    }
}

/// `~/.config/i3tui`, or `$XDG_CONFIG_HOME/i3tui` when that's set to a
/// full path.
fn config_home() -> Option<PathBuf> {
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let base =
        xdg.or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("i3tui"))
}

/// The folder the running program is in.
fn program_folder() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::Lookup;

    #[test]
    fn config_comes_from_either_spelling_and_stops_at_a_double_dash() {
        let flag = |args: &[&str]| Lookup::new("a").args(args.iter().copied()).flag;
        assert_eq!(flag(&["--config", "x.toml"]), Some("x.toml".to_owned()));
        assert_eq!(flag(&["-v", "--config=y.toml"]), Some("y.toml".to_owned()));
        assert_eq!(flag(&["--", "--config", "z"]), None);
        assert_eq!(flag(&["--config"]), None);
    }
}
