//! Paths as a config file writes them: `~`, `$VARS`, and relative to the
//! file's folder.

use std::path::{Path, PathBuf};

/// `raw` as a path: a leading `~` is your home folder, `$NAME` and
/// `${NAME}` are environment variables, and a path still relative after
/// that is taken from `base`, the config file's folder.
///
/// ```
/// use std::path::Path;
///
/// let base = Path::new("/etc/i3tui");
/// assert_eq!(
///     i3tui_config::expand("logs/app.log", base),
///     Ok(Path::new("/etc/i3tui/logs/app.log").to_path_buf())
/// );
/// assert!(i3tui_config::expand("$I3TUI_NO_SUCH_VAR/x", base).is_err());
/// ```
///
/// # Errors
///
/// It's empty, names a variable that isn't set, writes `~user`, or has
/// a `${` with no `}`. The error says which.
pub fn expand(raw: &str, base: &Path) -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    expand_with(raw, base, home.as_deref(), |name| std::env::var(name).ok())
}

/// [`expand`] with the home folder and the variables given, for tests.
pub(crate) fn expand_with(
    raw: &str,
    base: &Path,
    home: Option<&Path>,
    var: impl Fn(&str) -> Option<String>,
) -> Result<PathBuf, String> {
    if raw.trim().is_empty() {
        return Err("an empty path".to_owned());
    }
    let mut out = String::with_capacity(raw.len());
    let rest = if let Some(rest) = raw.strip_prefix('~') {
        if !(rest.is_empty() || rest.starts_with('/')) {
            return Err("only `~` or `~/` for your home folder, not `~user`".to_owned());
        }
        let home = home.ok_or("`~` but there's no home folder ($HOME isn't set)")?;
        out.push_str(&home.to_string_lossy());
        rest
    } else {
        raw
    };
    let mut at = 0;
    while let Some(c) = rest[at..].chars().next() {
        if c != '$' {
            out.push(c);
            at += c.len_utf8();
            continue;
        }
        let after = &rest[at + 1..];
        let (name, used) = if let Some(braced) = after.strip_prefix('{') {
            let Some(len) = braced.find('}') else {
                return Err("a `${` with no `}`".to_owned());
            };
            if len == 0 {
                return Err("an empty `${}`".to_owned());
            }
            // The `$`, both braces and the name.
            (&braced[..len], len + 3)
        } else {
            let len = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            (&after[..len], len + 1)
        };
        at += used;
        if name.is_empty() {
            // A `$` on its own is just a `$`.
            out.push('$');
            continue;
        }
        match var(name).filter(|value| !value.is_empty()) {
            Some(value) => out.push_str(&value),
            None => return Err(format!("${name} isn't set")),
        }
    }
    let path = PathBuf::from(out);
    Ok(if path.is_relative() {
        base.join(path)
    } else {
        path
    })
}

#[cfg(test)]
mod tests {
    use super::expand_with;
    use std::path::{Path, PathBuf};

    fn expand(raw: &str) -> Result<PathBuf, String> {
        let var = |name: &str| match name {
            "DATA" => Some("/srv/data".to_owned()),
            "APP" => Some("trading".to_owned()),
            "EMPTY" => Some(String::new()),
            _ => None,
        };
        expand_with(
            raw,
            Path::new("/etc/app"),
            Some(Path::new("/home/you")),
            var,
        )
    }

    #[test]
    fn home_vars_and_relative_paths_expand() {
        let ok = |raw: &str| expand(raw).unwrap_or_else(|why| panic!("{raw}: {why}"));
        assert_eq!(ok("~"), Path::new("/home/you"));
        assert_eq!(ok("~/.local/share"), Path::new("/home/you/.local/share"));
        assert_eq!(ok("$DATA/x"), Path::new("/srv/data/x"));
        assert_eq!(ok("${DATA}/$APP.log"), Path::new("/srv/data/trading.log"));
        assert_eq!(ok("logs/$APP"), Path::new("/etc/app/logs/trading"));
        assert_eq!(ok("./sims"), Path::new("/etc/app/./sims"));
        assert_eq!(ok("/abs/a$"), Path::new("/abs/a$"));
        assert_eq!(ok("~/$APP"), Path::new("/home/you/trading"));
    }

    #[test]
    fn what_doesnt_expand_says_why() {
        assert_eq!(expand("$NOPE/x"), Err("$NOPE isn't set".to_owned()));
        assert_eq!(expand("$EMPTY"), Err("$EMPTY isn't set".to_owned()));
        assert!(expand("~bob/x").is_err());
        assert!(expand("${DATA").is_err());
        assert!(expand("${}").is_err());
        assert!(expand("  ").is_err());
        let no_home = expand_with("~/x", Path::new("/"), None, |_| None);
        assert!(no_home.is_err());
    }
}
