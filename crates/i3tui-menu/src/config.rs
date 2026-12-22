//! The menu's config file, TOML: the drawer's snippets, and more
//! program folders.
//!
//! ```toml
//! [menu]
//! programs = ["~/i3tui/bin"]
//!
//! [snippets]
//! email = "me@example.com"
//! ```

use std::path::{Path, PathBuf};

use crate::places::Places;

/// What the config file says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// `[snippets]`: a name, and the text a pick prints, sorted by name.
    pub snippets: Vec<(String, String)>,
    /// `[menu] programs`: folders of programs, after the `bin/` beside
    /// the app, `~/` the home.
    pub programs: Vec<PathBuf>,
}

impl Config {
    /// The config in `text`, `~/` made the home `places` has.
    ///
    /// # Errors
    ///
    /// It isn't TOML, or a value isn't the kind it should be.
    pub fn parse(text: &str, places: &Places) -> Result<Self, String> {
        let table: toml::Table = text.parse().map_err(|why| format!("{why}"))?;
        let mut config = Self::default();
        if let Some(snippets) = table.get("snippets") {
            let snippets = snippets
                .as_table()
                .ok_or("[snippets] isn't a table of names")?;
            for (name, text) in snippets {
                let text = text
                    .as_str()
                    .ok_or_else(|| format!("snippet {name:?} isn't a string"))?;
                config.snippets.push((name.clone(), text.to_owned()));
            }
        }
        if let Some(menu) = table.get("menu") {
            let menu = menu.as_table().ok_or("[menu] isn't a table")?;
            if let Some(programs) = menu.get("programs") {
                let folders = programs
                    .as_array()
                    .ok_or("[menu] programs isn't a list of folders")?;
                for folder in folders {
                    let folder = folder
                        .as_str()
                        .ok_or("[menu] programs: a folder isn't a string")?;
                    config.programs.push(places.expand(folder));
                }
            }
        }
        Ok(config)
    }

    /// The config at `given` (`-config`), else the default one `places`
    /// has. No default file is no config.
    ///
    /// # Errors
    ///
    /// `given` couldn't be read, or a file doesn't parse.
    pub fn load(given: Option<&Path>, places: &Places) -> Result<Self, String> {
        let (path, must) = match given {
            Some(path) => (path.to_path_buf(), true),
            None => match places.config() {
                Some(path) => (path, false),
                None => return Ok(Self::default()),
            },
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                Self::parse(&text, places).map_err(|why| format!("{}: {why}", path.display()))
            }
            Err(why) if must || why.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}: {why}", path.display()))
            }
            Err(_) => Ok(Self::default()),
        }
    }

    /// The text of the snippet `name`.
    #[must_use]
    pub fn snippet(&self, name: &str) -> Option<&str> {
        self.snippets
            .iter()
            .find(|(have, _)| have == name)
            .map(|(_, text)| text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places::of(Some("/home/me".into()), |_| None, None)
    }

    #[test]
    fn snippets_and_folders_read() {
        let text = r#"
[menu]
programs = ["~/i3tui/bin", "/opt/tools"]

[snippets]
sig = """Regards,
Me"""
email = "me@example.com"
"#;
        let config = Config::parse(text, &places());
        assert_eq!(
            config,
            Ok(Config {
                snippets: vec![
                    ("email".into(), "me@example.com".into()),
                    ("sig".into(), "Regards,\nMe".into()),
                ],
                programs: vec!["/home/me/i3tui/bin".into(), "/opt/tools".into()],
            })
        );
        let config = config.unwrap_or_default();
        assert_eq!(config.snippet("email"), Some("me@example.com"));
        assert_eq!(config.snippet("nope"), None);
        assert_eq!(Config::parse("", &places()), Ok(Config::default()));
    }

    #[test]
    fn a_bad_config_says_why() {
        let err = |text: &str| Config::parse(text, &places()).err().unwrap_or_default();
        assert_ne!(err("[snippets\n"), "");
        assert!(err("[snippets]\nn = 3\n").contains("snippet \"n\""));
        assert!(err("snippets = 1\n").contains("[snippets]"));
        assert!(err("[menu]\nprograms = \"x\"\n").contains("programs"));
    }

    #[test]
    fn a_missing_default_file_is_no_config_but_a_given_one_is_an_error() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("a temporary folder");
        };
        let places = Places::of(Some(dir.path().into()), |_| None, None);
        assert_eq!(Config::load(None, &places), Ok(Config::default()));
        let missing = dir.path().join("nope.toml");
        assert!(Config::load(Some(&missing), &places).is_err());
        let file = dir.path().join(".config/i3tui-menu/config.toml");
        assert!(std::fs::create_dir_all(file.parent().unwrap_or(dir.path())).is_ok());
        assert!(std::fs::write(&file, "[snippets]\nhi = \"there\"\n").is_ok());
        let config = Config::load(None, &places).unwrap_or_default();
        assert_eq!(config.snippet("hi"), Some("there"));
    }
}
