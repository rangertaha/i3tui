//! The command line: dmenu's flags, rofi's `-show` and `-modi`, read by
//! hand.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

/// The usage, for `-h`.
pub const USAGE: &str = "\
usage: i3tui-menu [-p PROMPT] [-l LINES] [-i] [-c] [-b]
                  [-show MODE] [-modi MODE,MODE] [-theme NAME] [-title TITLE]
                  [-config PATH] [-h] [-v]

Lines from stdin, one picked printed on stdout: 0 when something is
picked, 1 on Esc.

  -p PROMPT      the prompt before what's typed
  -l LINES       rows shown, at most (all that fit without it)
  -i             match case-insensitively (smart case without it)
  -c             centred, in a box
  -b             at the bottom of the terminal
  -show MODE     the mode to start in: dmenu, run or window
  -modi A,B      the modes Tab and Shift+Tab go through
  -dmenu         the same as -show dmenu
  -theme NAME    one of i3tui's built-in themes
  -title TITLE   the terminal's title while it runs (i3tui-menu)
  -config PATH   the config file, for the drawer's snippets and program
                 folders (~/.config/i3tui-menu/config.toml)
  -h, --help     this
  -v, --version  the version

Enter picks the row, Shift+Enter, Ctrl+Enter or Alt+Enter prints what's
typed as it is. Ctrl+O slides in the drawer: programs, i3tui's programs,
snippets and history, Tab between them, Esc back.

dmenu's -fn, -nb, -nf, -sb, -sf, -m and -w take a value and are ignored,
as are -f and -F.
";

/// The modes it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeName {
    /// Lines from stdin, the one picked printed.
    Dmenu,
    /// The programs on `$PATH`, the one picked run.
    Run,
    /// The i3 or sway windows, the one picked focused.
    Window,
}

impl ModeName {
    /// How the command line and the screen name it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dmenu => "dmenu",
            Self::Run => "run",
            Self::Window => "window",
        }
    }
}

impl fmt::Display for ModeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ModeName {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        match name {
            "dmenu" => Ok(Self::Dmenu),
            "run" => Ok(Self::Run),
            "window" => Ok(Self::Window),
            other => Err(format!("no mode {other:?}: dmenu, run or window")),
        }
    }
}

/// The flags of one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    /// `-p`.
    pub prompt: Option<String>,
    /// `-l`: the most rows shown.
    pub lines: Option<u16>,
    /// `-i`.
    pub insensitive: bool,
    /// `-c`.
    pub centred: bool,
    /// `-b`.
    pub bottom: bool,
    /// `-show`, or `-dmenu`.
    pub show: Option<ModeName>,
    /// `-modi`, in order.
    pub modi: Vec<ModeName>,
    /// `-theme`.
    pub theme: Option<String>,
    /// `-title`.
    pub title: String,
    /// `-config`.
    pub config: Option<PathBuf>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            prompt: None,
            lines: None,
            insensitive: false,
            centred: false,
            bottom: false,
            show: None,
            modi: Vec::new(),
            theme: None,
            title: "i3tui-menu".to_owned(),
            config: None,
        }
    }
}

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// The menu.
    Menu(Args),
    /// `-h`.
    Help,
    /// `-v`.
    Version,
}

/// dmenu's flags that take a value this has no use for: colours, the
/// font, the monitor, the window to embed in.
const IGNORED_WITH_VALUE: [&str; 11] = [
    "-fn", "-nb", "-nf", "-sb", "-sf", "-nhb", "-nhf", "-shb", "-shf", "-m", "-w",
];

/// dmenu's flags with no value this has no use for: grab the keyboard
/// first, fuzzy matching (always on here).
const IGNORED: [&str; 2] = ["-f", "-F"];

/// Reads the command line, the program's name left out.
///
/// # Errors
///
/// A flag it doesn't know, one missing its value, or a value that
/// doesn't read.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut out = Args::default();
    while let Some(arg) = args.next() {
        let arg = arg
            .into_string()
            .map_err(|arg| format!("not UTF-8: {}", arg.to_string_lossy()))?;
        let mut value = |flag: &str| -> Result<String, String> {
            args.next()
                .ok_or_else(|| format!("{flag} needs a value"))?
                .into_string()
                .map_err(|v| format!("{flag}: not UTF-8: {}", v.to_string_lossy()))
        };
        match arg.as_str() {
            "-h" | "-help" | "--help" => return Ok(Command::Help),
            "-v" | "-version" | "--version" => return Ok(Command::Version),
            "-p" => out.prompt = Some(value("-p")?),
            "-l" | "-lines" => {
                let lines = value(&arg)?;
                out.lines = Some(
                    lines
                        .parse()
                        .map_err(|_| format!("{arg}: not a number of rows: {lines:?}"))?,
                );
            }
            "-i" => out.insensitive = true,
            "-c" => out.centred = true,
            "-b" => out.bottom = true,
            "-dmenu" => out.show = Some(ModeName::Dmenu),
            "-show" => out.show = Some(value("-show")?.parse()?),
            "-modi" | "-modes" => {
                out.modi = value(&arg)?
                    .split(',')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::parse)
                    .collect::<Result<_, _>>()?;
            }
            "-theme" => out.theme = Some(value("-theme")?),
            "-title" => out.title = value("-title")?,
            "-config" => out.config = Some(PathBuf::from(value("-config")?)),
            flag if IGNORED_WITH_VALUE.contains(&flag) => {
                value(flag)?;
            }
            flag if IGNORED.contains(&flag) => {}
            other => return Err(format!("unknown flag {other:?} (-h lists them)")),
        }
    }
    Ok(Command::Menu(out))
}

/// The modes a run goes through, in order, and the one it starts in.
/// `-modi` gives them, else `-show` alone, else dmenu when stdin isn't a
/// terminal (something is piped in) and run when it is. A `-show` not
/// in `-modi` goes first; without `-show` it starts in dmenu when stdin
/// is piped and dmenu is among them, else in the first.
#[must_use]
pub fn modes(args: &Args, stdin_is_terminal: bool) -> (Vec<ModeName>, usize) {
    let mut modes: Vec<ModeName> = Vec::new();
    for mode in &args.modi {
        if !modes.contains(mode) {
            modes.push(*mode);
        }
    }
    let show = args.show.unwrap_or_else(|| {
        if !stdin_is_terminal && (modes.is_empty() || modes.contains(&ModeName::Dmenu)) {
            ModeName::Dmenu
        } else {
            modes.first().copied().unwrap_or(ModeName::Run)
        }
    });
    let start = if let Some(at) = modes.iter().position(|mode| *mode == show) {
        at
    } else {
        modes.insert(0, show);
        0
    };
    (modes, start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(args: &[&str]) -> Result<Args, String> {
        match parse(args.iter().map(OsString::from))? {
            Command::Menu(args) => Ok(args),
            other => Err(format!("{other:?}")),
        }
    }

    #[test]
    fn dmenu_s_flags_read() {
        let args = menu(&["-p", "run:", "-l", "10", "-i", "-c", "-b"]);
        assert_eq!(
            args,
            Ok(Args {
                prompt: Some("run:".to_owned()),
                lines: Some(10),
                insensitive: true,
                centred: true,
                bottom: true,
                ..Args::default()
            })
        );
        assert_eq!(menu(&[]), Ok(Args::default()));
    }

    #[test]
    fn rofi_s_flags_read() {
        let args = menu(&[
            "-show",
            "run",
            "-modi",
            "dmenu, run,window",
            "-theme",
            "amber",
            "-config",
            "/etc/menu.toml",
        ]);
        assert_eq!(
            args,
            Ok(Args {
                show: Some(ModeName::Run),
                modi: vec![ModeName::Dmenu, ModeName::Run, ModeName::Window],
                theme: Some("amber".to_owned()),
                config: Some(PathBuf::from("/etc/menu.toml")),
                ..Args::default()
            })
        );
        assert_eq!(
            menu(&["-dmenu", "-lines", "3"]).map(|a| (a.show, a.lines)),
            Ok((Some(ModeName::Dmenu), Some(3)))
        );
    }

    #[test]
    fn dmenu_s_looks_are_taken_and_let_go() {
        let args = menu(&[
            "-fn",
            "monospace:size=10",
            "-nb",
            "#222",
            "-nf",
            "#bbb",
            "-sb",
            "#057",
            "-sf",
            "#eee",
            "-m",
            "0",
            "-f",
            "-p",
            "go",
        ]);
        assert_eq!(args.map(|a| a.prompt), Ok(Some("go".to_owned())));
    }

    #[test]
    fn help_and_version_win() {
        let parsed = |args: &[&str]| parse(args.iter().map(OsString::from));
        assert_eq!(parsed(&["-p", "x", "-h"]), Ok(Command::Help));
        assert_eq!(parsed(&["--version"]), Ok(Command::Version));
    }

    #[test]
    fn a_bad_command_line_says_why() {
        let err = |args: &[&str]| menu(args).err().unwrap_or_default();
        assert!(err(&["-p"]).contains("-p needs a value"));
        assert!(err(&["-l", "ten"]).contains("not a number"));
        assert!(err(&["-l", "-1"]).contains("not a number"));
        assert!(err(&["-show", "drun"]).contains("no mode \"drun\""));
        assert!(err(&["-modi", "run,ssh"]).contains("no mode \"ssh\""));
        assert!(err(&["-x"]).contains("unknown flag \"-x\""));
        assert!(err(&["-fn"]).contains("-fn needs a value"));
    }

    #[test]
    fn piped_stdin_starts_in_dmenu() {
        use ModeName::{Dmenu, Run, Window};
        let args = |show, modi: &[ModeName]| Args {
            show,
            modi: modi.to_vec(),
            ..Args::default()
        };
        // Nothing asked: dmenu when piped, run at a terminal.
        assert_eq!(modes(&args(None, &[]), false), (vec![Dmenu], 0));
        assert_eq!(modes(&args(None, &[]), true), (vec![Run], 0));
        // -show alone.
        assert_eq!(modes(&args(Some(Run), &[]), false), (vec![Run], 0));
        // -modi: piped starts in dmenu if it's there, else the first.
        assert_eq!(
            modes(&args(None, &[Run, Dmenu]), false),
            (vec![Run, Dmenu], 1)
        );
        assert_eq!(
            modes(&args(None, &[Run, Dmenu]), true),
            (vec![Run, Dmenu], 0)
        );
        assert_eq!(
            modes(&args(None, &[Window, Run]), false),
            (vec![Window, Run], 0)
        );
        // -show among -modi, and not among them.
        assert_eq!(
            modes(&args(Some(Run), &[Dmenu, Run]), false),
            (vec![Dmenu, Run], 1)
        );
        assert_eq!(
            modes(&args(Some(Window), &[Dmenu, Run]), false),
            (vec![Window, Dmenu, Run], 0)
        );
        // A mode named twice is there once.
        assert_eq!(modes(&args(None, &[Run, Run]), true), (vec![Run], 0));
    }
}
