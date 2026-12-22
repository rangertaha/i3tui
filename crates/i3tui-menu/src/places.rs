//! Where the drawer's things are: the XDG folders, the home, `$PATH`
//! and the `bin/` beside the app. Read from the environment once, in
//! [`Places::from_env`]; the tests make their own.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The folders the drawer reads and writes, each as the environment
/// gave it or the XDG default.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    /// `$HOME`, for the shells' histories and `~` in the config.
    pub home: Option<PathBuf>,
    /// `$XDG_DATA_HOME`, else `~/.local/share`.
    pub data_home: Option<PathBuf>,
    /// `$XDG_DATA_DIRS`, else `/usr/local/share` and `/usr/share`.
    pub data_dirs: Vec<PathBuf>,
    /// `$XDG_CONFIG_HOME`, else `~/.config`.
    pub config_home: Option<PathBuf>,
    /// `$XDG_STATE_HOME`, else `~/.local/state`.
    pub state_home: Option<PathBuf>,
    /// `$PATH`, for the programs not in a .desktop file.
    pub path: OsString,
    /// The `bin/` folder beside the running app.
    pub beside: Option<PathBuf>,
    /// The FDC3 desktop agent's socket: `$I3TUI_FDC3_SOCKET`, else
    /// `$XDG_RUNTIME_DIR/i3tui/fdc3.sock`.
    pub fdc3: Option<PathBuf>,
}

impl Places {
    /// The places this process's environment names.
    #[must_use]
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var_os(name);
        Self::of(
            var("HOME").map(PathBuf::from),
            |name| var(name),
            i3tui_tiles::programs::beside_app(),
        )
    }

    /// The places from `home` and the variables `var` gives, the XDG
    /// defaults where one is unset, empty or not absolute.
    #[must_use]
    pub fn of(
        home: Option<PathBuf>,
        var: impl Fn(&str) -> Option<OsString>,
        beside: Option<PathBuf>,
    ) -> Self {
        let home = home.filter(|home| home.is_absolute());
        let xdg = |name: &str, default: &str| {
            var(name)
                .map(PathBuf::from)
                .filter(|dir| dir.is_absolute())
                .or_else(|| home.as_ref().map(|home| home.join(default)))
        };
        let data_dirs: Vec<PathBuf> = var("XDG_DATA_DIRS")
            .map(|dirs| {
                std::env::split_paths(&dirs)
                    .filter(|dir| dir.is_absolute())
                    .collect()
            })
            .unwrap_or_default();
        let data_dirs = if data_dirs.is_empty() {
            vec![
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ]
        } else {
            data_dirs
        };
        let fdc3 = var("I3TUI_FDC3_SOCKET")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| {
                var("XDG_RUNTIME_DIR")
                    .map(PathBuf::from)
                    .filter(|dir| dir.is_absolute())
                    .map(|dir| dir.join("i3tui/fdc3.sock"))
            });
        Self {
            fdc3,
            data_home: xdg("XDG_DATA_HOME", ".local/share"),
            config_home: xdg("XDG_CONFIG_HOME", ".config"),
            state_home: xdg("XDG_STATE_HOME", ".local/state"),
            data_dirs,
            path: var("PATH").unwrap_or_default(),
            beside,
            home,
        }
    }

    /// The `applications` folders, the user's first.
    #[must_use]
    pub fn applications(&self) -> Vec<PathBuf> {
        self.data_home
            .iter()
            .chain(&self.data_dirs)
            .map(|dir| dir.join("applications"))
            .collect()
    }

    /// The FDC3 app directory the desktop agent reads.
    #[must_use]
    pub fn apps(&self) -> Option<PathBuf> {
        Some(self.config_home.as_ref()?.join("i3tui/apps.toml"))
    }

    /// The menu's config file when `-config` doesn't name one.
    #[must_use]
    pub fn config(&self) -> Option<PathBuf> {
        Some(self.config_home.as_ref()?.join("i3tui-menu/config.toml"))
    }

    /// The file past picks are kept in.
    #[must_use]
    pub fn history(&self) -> Option<PathBuf> {
        Some(self.state_home.as_ref()?.join("i3tui-menu/history"))
    }

    /// `~/.zsh_history`.
    #[must_use]
    pub fn zsh_history(&self) -> Option<PathBuf> {
        Some(self.home.as_ref()?.join(".zsh_history"))
    }

    /// `~/.bash_history`.
    #[must_use]
    pub fn bash_history(&self) -> Option<PathBuf> {
        Some(self.home.as_ref()?.join(".bash_history"))
    }

    /// `path` with a leading `~/` made the home's.
    #[must_use]
    pub fn expand(&self, path: &str) -> PathBuf {
        match (path.strip_prefix("~/"), &self.home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ if path == "~" => self.home.clone().unwrap_or_else(|| PathBuf::from(path)),
            _ => Path::new(path).to_path_buf(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_variables_take_the_xdg_defaults() {
        let places = Places::of(Some("/home/me".into()), |_| None, None);
        assert_eq!(
            places.applications(),
            [
                PathBuf::from("/home/me/.local/share/applications"),
                PathBuf::from("/usr/local/share/applications"),
                PathBuf::from("/usr/share/applications"),
            ]
        );
        assert_eq!(
            places.config(),
            Some("/home/me/.config/i3tui-menu/config.toml".into())
        );
        assert_eq!(
            places.history(),
            Some("/home/me/.local/state/i3tui-menu/history".into())
        );
        assert_eq!(places.expand("~/bin"), PathBuf::from("/home/me/bin"));
        assert_eq!(places.expand("/opt/x"), PathBuf::from("/opt/x"));
    }

    #[test]
    fn set_variables_win_and_relative_ones_are_ignored() {
        let var = |name: &str| match name {
            "XDG_DATA_HOME" => Some("/d".into()),
            "XDG_DATA_DIRS" => Some("/a:relative:/b".into()),
            "XDG_STATE_HOME" => Some("/s".into()),
            "XDG_CONFIG_HOME" => Some("not/absolute".into()),
            _ => None,
        };
        let places = Places::of(Some("/h".into()), var, None);
        assert_eq!(
            places.applications(),
            [
                PathBuf::from("/d/applications"),
                PathBuf::from("/a/applications"),
                PathBuf::from("/b/applications"),
            ]
        );
        assert_eq!(places.history(), Some("/s/i3tui-menu/history".into()));
        assert_eq!(
            places.config(),
            Some("/h/.config/i3tui-menu/config.toml".into())
        );
        let homeless = Places::of(None, |_| None, None);
        assert_eq!(homeless.history(), None);
        assert_eq!(homeless.zsh_history(), None);
    }
}
