//! Installed applications, from their .desktop files, as the desktop
//! entry spec has them: the `[Desktop Entry]` group's `Name`, `Comment`
//! and `Exec`, entries with `NoDisplay` or `Hidden` left out.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// How deep under an `applications` folder files are looked for.
const DEPTH: usize = 4;

/// An application to list and start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// `Name`, the one with no locale.
    pub name: String,
    /// `Comment`, empty when there's none.
    pub comment: String,
    /// `Exec` split into the program and its arguments, the field codes
    /// gone.
    pub argv: Vec<String>,
}

/// What a .desktop file's text says: an [`App`] to list, or nothing
/// when it isn't one (no `[Desktop Entry]`, not `Type=Application`, no
/// `Name` or `Exec`, `NoDisplay`, `Hidden`, or `Terminal=true`, which
/// needs a terminal the menu doesn't open).
#[must_use]
pub fn parse(text: &str) -> Option<App> {
    let mut group = false;
    let (mut name, mut comment, mut exec) = (None, String::new(), None);
    let mut kind = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            group = line == "[Desktop Entry]";
            continue;
        }
        if !group {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = unescape(value.trim());
        match key.trim() {
            "Name" => name = Some(value),
            "Comment" => comment = value,
            "Exec" => exec = Some(value),
            "Type" => kind = Some(value),
            "NoDisplay" | "Hidden" | "Terminal" if value == "true" => return None,
            _ => {}
        }
    }
    if kind.as_deref() != Some("Application") {
        return None;
    }
    let argv = exec_argv(&exec?)?;
    Some(App {
        name: name.filter(|name| !name.is_empty())?,
        comment,
        argv,
    })
}

/// A string value's escapes (`\s`, `\n`, `\t`, `\r`, `\\`) undone.
fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            // `\\`, or one at the end.
            Some('\\') | None => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
        }
    }
    out
}

/// An `Exec` value (its string escapes undone) as the program and its
/// arguments: split at blanks, a double-quoted argument kept whole with
/// `\"`, `` \` ``, `\$` and `\\` in it as the character, and the field
/// codes (`%f`, `%U`, `%i`, `%c`, `%k` and the rest) taken out, an
/// argument that was only codes with them. `%%` is a `%`. None when
/// there's no program, or a quote isn't closed.
#[must_use]
pub fn exec_argv(exec: &str) -> Option<Vec<String>> {
    let mut argv = Vec::new();
    let mut arg = String::new();
    // Something was in this argument: a character, or quotes.
    let mut began = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\n' => {
                if began {
                    argv.push(std::mem::take(&mut arg));
                }
                began = false;
            }
            '"' => {
                began = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            q @ ('"' | '`' | '$' | '\\') => arg.push(q),
                            other => {
                                arg.push('\\');
                                arg.push(other);
                            }
                        },
                        other => arg.push(other),
                    }
                }
            }
            '%' => match chars.next() {
                // A field code: gone, and the argument with it if it
                // was nothing else.
                Some(code) if code != '%' => {}
                // `%%`, or a `%` at the end.
                _ => {
                    arg.push('%');
                    began = true;
                }
            },
            other => {
                arg.push(other);
                began = true;
            }
        }
    }
    if began {
        argv.push(arg);
    }
    argv.first().filter(|program| !program.is_empty())?;
    Some(argv)
}

/// The applications in `folders` (the user's first), sorted by name,
/// case aside. A file's id is its path under its folder, `/` as `-`,
/// and the first folder with an id has it: one there that's hidden
/// hides the same id further on.
#[must_use]
pub fn apps(folders: &[PathBuf]) -> Vec<App> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for folder in folders {
        let mut files = Vec::new();
        desktop_files(folder, folder, DEPTH, &mut files);
        files.sort();
        for (id, path) in files {
            if !seen.insert(id) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if let Some(app) = parse(&String::from_utf8_lossy(&bytes)) {
                out.push(app);
            }
        }
    }
    out.sort_by_cached_key(|app| app.name.to_lowercase());
    out
}

/// The .desktop files under `dir`, `depth` folders down at most, each
/// with its id against `root`.
fn desktop_files(root: &Path, dir: &Path, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                desktop_files(root, &path, depth - 1, out);
            }
            continue;
        }
        if path.extension().is_none_or(|ext| ext != "desktop") {
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let id = rel.to_string_lossy().replace('/', "-");
        out.push((id, path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(exec: &str) -> Option<Vec<String>> {
        exec_argv(exec)
    }

    #[allow(clippy::unnecessary_wraps, reason = "compared with exec_argv's")]
    fn words(texts: &[&str]) -> Option<Vec<String>> {
        Some(texts.iter().map(|t| (*t).to_owned()).collect())
    }

    #[test]
    fn exec_splits_at_blanks() {
        assert_eq!(
            argv("firefox  --new-window"),
            words(&["firefox", "--new-window"])
        );
        assert_eq!(argv("  "), None);
        assert_eq!(argv(""), None);
    }

    #[test]
    fn exec_field_codes_are_taken_out() {
        assert_eq!(argv("gimp %U"), words(&["gimp"]));
        assert_eq!(argv("app %f %F %u %i %c %k --x"), words(&["app", "--x"]));
        assert_eq!(argv("app --file=%f"), words(&["app", "--file="]));
        assert_eq!(argv("app 100%%"), words(&["app", "100%"]));
        assert_eq!(argv("%U"), None);
    }

    #[test]
    fn exec_quotes_keep_an_argument_whole() {
        assert_eq!(
            argv(r#"sh-free "my program" "a \"b\" \$c \\d" """#),
            words(&["sh-free", "my program", r#"a "b" $c \d"#, ""])
        );
        assert_eq!(argv(r#""/opt/My App/run" %u"#), words(&["/opt/My App/run"]));
        // A % in quotes is the character.
        assert_eq!(argv(r#"echo "50%""#), words(&["echo", "50%"]));
        // A quote left open: not a command.
        assert_eq!(argv(r#"echo "open"#), None);
    }

    #[test]
    fn string_escapes_come_before_the_quoting() {
        // As written in the file: four backslashes are one in the argument.
        let app = parse("[Desktop Entry]\nType=Application\nName=X\nExec=x \"a\\\\\\\\b\"\n");
        assert_eq!(app.map(|a| a.argv), words(&["x", "a\\b"]));
        let app = parse("[Desktop Entry]\nType=Application\nName=X\nExec=x a\\sb\n");
        assert_eq!(app.map(|a| a.argv), words(&["x", "a", "b"]));
    }
}
