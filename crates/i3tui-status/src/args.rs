//! The command line, read by hand.

use std::ffi::OsString;
use std::path::PathBuf;

/// The usage, for `-h`.
pub const USAGE: &str = "\
usage: i3tui-status [-c PATH] [--tui] [--theme NAME] [-h] [-v]

Blocks of status for i3bar: the i3bar protocol's JSON on stdout, clicks
read from stdin. In i3's config: bar { status_command i3tui-status }

  -c, --config PATH  the config file (else
                     $XDG_CONFIG_HOME/i3tui-status/config.toml, else
                     ~/.config/i3tui-status/config.toml, else the
                     default blocks)
  --tui              the blocks as a status line in this terminal
  --theme NAME       one of i3tui's built-in themes, over the config's
  -h, --help         this
  -v, --version      the version
";

/// The flags of one run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args {
    /// `-c`: the config file.
    pub config: Option<PathBuf>,
    /// `--tui`: a status line in the terminal, not JSON for i3bar.
    pub tui: bool,
    /// `--theme`.
    pub theme: Option<String>,
}

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// The blocks, for i3bar or the terminal.
    Status(Args),
    /// `-h`.
    Help,
    /// `-v`.
    Version,
}

/// Reads the command line, the program's name left out.
///
/// # Errors
///
/// A flag it doesn't know, or one missing its value.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut out = Args::default();
    while let Some(arg) = args.next() {
        let arg = arg
            .into_string()
            .map_err(|arg| format!("not UTF-8: {}", arg.to_string_lossy()))?;
        let mut value = |flag: &str| -> Result<OsString, String> {
            args.next().ok_or_else(|| format!("{flag} needs a value"))
        };
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-v" | "--version" => return Ok(Command::Version),
            "-c" | "--config" => out.config = Some(PathBuf::from(value(&arg)?)),
            "--tui" => out.tui = true,
            "--theme" => {
                out.theme = Some(
                    value("--theme")?
                        .into_string()
                        .map_err(|v| format!("--theme: not UTF-8: {}", v.to_string_lossy()))?,
                );
            }
            other => return Err(format!("unknown flag {other:?} (-h lists them)")),
        }
    }
    Ok(Command::Status(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn the_flags_read() {
        assert_eq!(parsed(&[]), Ok(Command::Status(Args::default())));
        assert_eq!(
            parsed(&["-c", "/tmp/s.toml", "--tui", "--theme", "amber"]),
            Ok(Command::Status(Args {
                config: Some(PathBuf::from("/tmp/s.toml")),
                tui: true,
                theme: Some("amber".to_owned()),
            }))
        );
        assert_eq!(
            parsed(&["--config", "x.toml"]),
            Ok(Command::Status(Args {
                config: Some(PathBuf::from("x.toml")),
                ..Args::default()
            }))
        );
        assert_eq!(parsed(&["--tui", "-h"]), Ok(Command::Help));
        assert_eq!(parsed(&["-v"]), Ok(Command::Version));
    }

    #[test]
    fn a_bad_command_line_says_why() {
        let err = |args: &[&str]| parsed(args).err().unwrap_or_default();
        assert!(err(&["-c"]).contains("-c needs a value"));
        assert!(err(&["--bogus"]).contains("unknown flag \"--bogus\""));
    }
}
