//! Starting an app from the directory: its `command` split into a path
//! and arguments as a shell would split them, then started through the
//! runtime, never by a shell.

use std::io;
use std::path::Path;
use std::sync::Arc;

use i3tui_fdc3::{SOCKET_VAR, Start};
use i3tui_runtime::Program;

/// Starts an app for the agent: given the app's `start`, done or why
/// not. Tests pass one that starts nothing.
pub type Launcher = Arc<dyn Fn(&Start) -> io::Result<()> + Send + Sync>;

/// The launcher that starts a `command` through
/// [`i3tui_runtime::launch`], told the agent's socket in
/// `I3TUI_FDC3_SOCKET`. A `component` can't start here: it needs an app
/// with panes.
#[must_use]
pub fn programs(socket: &Path) -> Launcher {
    let socket = socket.to_string_lossy().into_owned();
    Arc::new(move |start: &Start| match start {
        Start::Command(command) => {
            let mut program = program(command).map_err(io::Error::other)?;
            program.env.push((SOCKET_VAR.to_owned(), socket.clone()));
            i3tui_runtime::launch(&program)
        }
        Start::Component(name) => Err(io::Error::other(format!(
            "component {name} starts only in an app with panes"
        ))),
    })
}

/// `command` as a program and its arguments.
pub fn program(command: &str) -> Result<Program, String> {
    let mut words = split(command)?.into_iter();
    let first = words.next().ok_or("an empty command")?;
    Ok(Program::new(first).args(words))
}

/// `command` split into words: on blanks, with `'…'` taken as written,
/// `"…"` with `\"` and `\\` read, and `\` outside quotes keeping the
/// character after it. Nothing else is read: no `$`, globs or `;`.
pub fn split(command: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => word.push(c),
                        None => return Err("a ' left open".to_owned()),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c @ ('"' | '\\')) => word.push(c),
                            Some(c) => {
                                word.push('\\');
                                word.push(c);
                            }
                            None => return Err("a \" left open".to_owned()),
                        },
                        Some(c) => word.push(c),
                        None => return Err("a \" left open".to_owned()),
                    }
                }
            }
            '\\' => {
                in_word = true;
                word.push(chars.next().ok_or("a \\ at the end")?);
            }
            c if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_split_as_a_shell_splits_words_and_no_more() {
        let words = |s: &str| split(s).unwrap_or_default();
        assert_eq!(words("news-cli --fdc3"), ["news-cli", "--fdc3"]);
        assert_eq!(words("  a   b  "), ["a", "b"]);
        assert_eq!(
            words("chart 'two words' \"say \\\"hi\\\"\""),
            ["chart", "two words", "say \"hi\""]
        );
        assert_eq!(words(r"a\ b c"), ["a b", "c"]);
        assert_eq!(words("echo $HOME; rm"), ["echo", "$HOME;", "rm"]);
        assert_eq!(words("''"), [""]);
        assert!(split("'open").is_err());
        assert!(split("\"open").is_err());
        assert!(program("   ").is_err());
        let chart = program("/usr/bin/chart -t AAPL").unwrap_or_default();
        assert_eq!(chart.command, "/usr/bin/chart");
        assert_eq!(chart.args, ["-t", "AAPL"]);
    }
}
