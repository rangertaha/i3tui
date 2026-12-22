//! The modes: what each lists, and what a pick in it does.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};

/// What was picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// A row: its place among the mode's items, and its text.
    Row {
        /// Its place among what [`Mode::items`] gave.
        index: usize,
        /// Its text.
        text: String,
    },
    /// What was typed, as it is: Shift+Enter, or Enter with nothing
    /// matching.
    Typed(String),
}

impl Choice {
    /// The row's text, or what was typed.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Row { text, .. } | Self::Typed(text) => text,
        }
    }
}

/// What a pick came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    /// This goes on stdout, a newline after it.
    Print(String),
    /// The mode did it (a program started, a window focused): nothing
    /// to print.
    Done,
}

/// A mode of the menu, as rofi has them: a name, what it lists, and
/// what a pick does.
pub trait Mode {
    /// How `-show`, `-modi` and the screen name it.
    fn name(&self) -> &str;

    /// What it lists, in order, read once as the menu starts.
    ///
    /// # Errors
    ///
    /// What it lists couldn't be read.
    fn items(&mut self) -> Result<Vec<String>, String>;

    /// Does what picking `choice` does.
    ///
    /// # Errors
    ///
    /// It couldn't be done: why, for stderr.
    fn pick(&mut self, choice: &Choice) -> Result<Picked, String>;
}

/// dmenu's: the lines given, the one picked printed as it is.
#[derive(Debug, Clone, Default)]
pub struct Dmenu {
    lines: Vec<String>,
}

impl Dmenu {
    /// The lines of `input`, each without its line end (`\n` or
    /// `\r\n`). Bytes that aren't UTF-8 are read as U+FFFD.
    ///
    /// # Errors
    ///
    /// `input` couldn't be read.
    pub fn read(mut input: impl Read) -> io::Result<Self> {
        let mut bytes = Vec::new();
        input.read_to_end(&mut bytes)?;
        Ok(Self::new(
            String::from_utf8_lossy(&bytes).lines().map(str::to_owned),
        ))
    }

    /// These lines.
    #[must_use]
    pub fn new(lines: impl IntoIterator<Item = String>) -> Self {
        Self {
            lines: lines.into_iter().collect(),
        }
    }
}

impl Mode for Dmenu {
    fn name(&self) -> &str {
        "dmenu"
    }

    fn items(&mut self) -> Result<Vec<String>, String> {
        Ok(self.lines.clone())
    }

    fn pick(&mut self, choice: &Choice) -> Result<Picked, String> {
        Ok(Picked::Print(choice.text().to_owned()))
    }
}

/// `dmenu_run`'s and rofi's `run`: the programs on `$PATH`, the one picked
/// run apart from the menu, by `sh -c`, so what's typed with it (Shift+
/// Enter) is a command line.
#[derive(Debug, Clone)]
pub struct Run {
    path: OsString,
}

impl Run {
    /// The programs on `$PATH`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_path(std::env::var_os("PATH").unwrap_or_default())
    }

    /// The programs on `path`, folders split as `$PATH` is.
    #[must_use]
    pub const fn with_path(path: OsString) -> Self {
        Self { path }
    }

    /// The command a pick runs: `sh -c TEXT`, its input and output let
    /// go and in a process group of its own, so the terminal closing as
    /// the menu ends doesn't take it with it.
    #[must_use]
    pub fn command(choice: &Choice) -> Command {
        let mut command = Command::new("sh");
        command
            .arg("-c")
            .arg(choice.text())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command
    }
}

impl Default for Run {
    fn default() -> Self {
        Self::new()
    }
}

impl Mode for Run {
    fn name(&self) -> &str {
        "run"
    }

    /// Each program once, by name, sorted, as `dmenu_run` lists them; the
    /// first on the path is the one `sh` runs anyway.
    fn items(&mut self) -> Result<Vec<String>, String> {
        let mut seen = HashSet::new();
        let mut names: Vec<String> = std::env::split_paths(&self.path)
            .filter_map(|dir| std::fs::read_dir(dir).ok())
            .flatten()
            .filter_map(Result::ok)
            .filter(|entry| runnable(&entry.path()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| seen.insert(name.clone()))
            .collect();
        names.sort_unstable();
        Ok(names)
    }

    fn pick(&mut self, choice: &Choice) -> Result<Picked, String> {
        if choice.text().trim().is_empty() {
            return Ok(Picked::Done);
        }
        Self::command(choice)
            .spawn()
            .map_err(|why| format!("{}: {why}", choice.text()))?;
        Ok(Picked::Done)
    }
}

/// Whether `path` is a file someone may run, a link followed.
fn runnable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dmenu_lists_its_lines_and_prints_the_pick() {
        let mut mode = Dmenu::read("one\r\ntwo\n\nthree".as_bytes()).unwrap_or_default();
        assert_eq!(
            mode.items(),
            Ok(vec![
                "one".into(),
                "two".into(),
                String::new(),
                "three".into()
            ])
        );
        let row = Choice::Row {
            index: 1,
            text: "two".into(),
        };
        assert_eq!(mode.pick(&row), Ok(Picked::Print("two".into())));
        assert_eq!(
            mode.pick(&Choice::Typed("t w".into())),
            Ok(Picked::Print("t w".into()))
        );
    }

    #[test]
    fn dmenu_reads_bytes_that_are_not_utf8() {
        let mode = Dmenu::read(&b"caf\xe9\nok\n"[..]);
        assert_eq!(
            mode.map(|mut m| m.items()).ok(),
            Some(Ok(vec!["caf\u{fffd}".into(), "ok".into()]))
        );
    }

    #[cfg(unix)]
    fn program(dir: &Path, name: &str, mode: u32) {
        use std::os::unix::fs::PermissionsExt as _;
        let path = dir.join(name);
        assert!(std::fs::write(&path, "#!/bin/sh\n").is_ok());
        assert!(std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn run_lists_each_program_once_sorted() {
        let (Ok(a), Ok(b)) = (tempfile::tempdir(), tempfile::tempdir()) else {
            panic!("temporary folders");
        };
        program(a.path(), "zed", 0o755);
        program(a.path(), "awk", 0o755);
        program(a.path(), "notes.txt", 0o644);
        program(b.path(), "awk", 0o755);
        program(b.path(), "make", 0o700);
        assert!(std::fs::create_dir(b.path().join("folder")).is_ok());
        let path = std::env::join_paths([a.path(), b.path(), Path::new("/no/such/folder")]);
        let mut run = Run::with_path(path.unwrap_or_default());
        assert_eq!(
            run.items(),
            Ok(vec!["awk".into(), "make".into(), "zed".into()])
        );
    }

    #[test]
    fn run_runs_through_sh_apart() {
        let command = Run::command(&Choice::Typed("firefox --private-window".into()));
        assert_eq!(command.get_program(), "sh");
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["-c", "firefox --private-window"]);
        let mut run = Run::with_path(OsString::new());
        assert_eq!(run.pick(&Choice::Typed("  ".into())), Ok(Picked::Done));
    }
}
