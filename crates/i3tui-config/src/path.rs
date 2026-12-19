//! Paths as a config file writes them: `~`, `$VARS`, and relative to the
//! file's folder.

use std::path::{Path, PathBuf};

/// `raw` as a path: a leading `~` is your home folder, `$NAME` and
/// `${NAME}` are environment variables, `${NAME:-default}` uses `default`
/// when `NAME` isn't set, and a path still relative after that is taken
/// from `base`, the config file's folder.
///
/// It knows nothing of a config's `[paths]`. Use [`Config::expand`] for
/// a path written in a config file.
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
/// assert_eq!(
///     i3tui_config::expand("${I3TUI_NO_SUCH_VAR:-/tmp}/x", base),
///     Ok(Path::new("/tmp/x").to_path_buf())
/// );
/// ```
///
/// # Errors
///
/// It's empty, names a variable that isn't set and has no fallback,
/// writes `~user`, or has a `${` with no `}`. The error says which.
///
/// [`Config::expand`]: crate::Config::expand
pub fn expand(raw: &str, base: &Path) -> Result<PathBuf, String> {
    let home = home();
    expand_with(raw, base, home.as_deref(), &env)
}

/// Looks a name up: `Ok(None)` when it isn't set, an error when it's
/// set but can't be used, like a `[paths]` key in a cycle.
pub(crate) type Lookup<'a> = dyn Fn(&str) -> Result<Option<String>, String> + 'a;

/// An environment variable, for a [`Lookup`].
#[allow(clippy::unnecessary_wraps)]
pub(crate) fn env(name: &str) -> Result<Option<String>, String> {
    Ok(std::env::var(name).ok())
}

/// `$HOME`, for a leading `~`.
pub(crate) fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// [`expand`] with the home folder and the names given.
pub(crate) fn expand_with(
    raw: &str,
    base: &Path,
    home: Option<&Path>,
    var: &Lookup<'_>,
) -> Result<PathBuf, String> {
    if raw.trim().is_empty() {
        return Err("an empty path".to_owned());
    }
    let path = PathBuf::from(expand_text(raw, home, var)?);
    Ok(if path.is_relative() {
        base.join(path)
    } else {
        path
    })
}

/// `raw` with `~` and every `$NAME` filled in, not yet a path.
fn expand_text(raw: &str, home: Option<&Path>, var: &Lookup<'_>) -> Result<String, String> {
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
        let (name, fallback, used) = if let Some(braced) = after.strip_prefix('{') {
            let len = closing(braced).ok_or("a `${` with no `}`")?;
            let inside = &braced[..len];
            let (name, fallback) = match inside.split_once(":-") {
                Some((name, fallback)) => (name, Some(fallback)),
                None => (inside, None),
            };
            if name.is_empty() {
                return Err(format!("an empty `${{{inside}}}`"));
            }
            if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(format!("`{name}` in `${{{inside}}}` isn't a name"));
            }
            // The `$`, both braces and what's between them.
            (name, fallback, len + 3)
        } else {
            let len = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            (&after[..len], None, len + 1)
        };
        at += used;
        if name.is_empty() {
            // A `$` on its own is just a `$`.
            out.push('$');
            continue;
        }
        match (var(name)?.filter(|value| !value.is_empty()), fallback) {
            (Some(value), _) => out.push_str(&value),
            (None, Some(fallback)) => out.push_str(&expand_text(fallback, home, var)?),
            (None, None) => return Err(format!("${name} isn't set")),
        }
    }
    Ok(out)
}

/// Where the `}` that closes a `${` is in `text`, the text after the
/// `{`. A fallback can hold `${...}` of its own.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut last = '\0';
    for (at, c) in text.char_indices() {
        match c {
            '{' if last == '$' => depth += 1,
            '}' if depth == 0 => return Some(at),
            '}' => depth -= 1,
            _ => {}
        }
        last = c;
    }
    None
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
            &|name| Ok(var(name)),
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
        let no_home = expand_with("~/x", Path::new("/"), None, &|_| Ok(None));
        assert!(no_home.is_err());
        assert!(expand("${A B}").is_err());
        assert!(expand("${X:-${DATA}").is_err());
    }

    #[test]
    fn a_fallback_is_used_only_when_the_name_isnt_set() {
        let ok = |raw: &str| expand(raw).unwrap_or_else(|why| panic!("{raw}: {why}"));
        assert_eq!(ok("${NOPE:-/opt}/x"), Path::new("/opt/x"));
        assert_eq!(ok("${EMPTY:-/opt}"), Path::new("/opt"));
        assert_eq!(ok("${DATA:-/opt}/x"), Path::new("/srv/data/x"));
        assert_eq!(
            ok("${NOPE:-~/.local/share}/i3tui"),
            Path::new("/home/you/.local/share/i3tui")
        );
        assert_eq!(
            ok("${NOPE:-${DATA}/$APP}/x"),
            Path::new("/srv/data/trading/x")
        );
        assert_eq!(ok("${NOPE:-${ALSO:-/z}}"), Path::new("/z"));
        assert_eq!(expand("${NOPE:-$GONE}"), Err("$GONE isn't set".to_owned()));
    }
}
