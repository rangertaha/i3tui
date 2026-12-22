//! The config file: the theme, and the blocks in the order they show,
//! each a `[[block]]` table.
//!
//! ```toml
//! theme = "amber"
//!
//! [[block]]
//! kind = "cpu"
//! interval = 2
//! format = "CPU {usage}%"
//! warning = 70
//! danger = 90
//!
//! [[block]]
//! kind = "time"
//! format = "%a %d %b %H:%M"
//! ```

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use i3tui_num::Finite;
use serde::{Deserialize, Serialize};

/// The whole file.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// One of i3tui's built-in themes, its roles the blocks' colours.
    pub theme: Option<String>,
    /// The blocks, in order.
    #[serde(default, rename = "block")]
    pub blocks: Vec<BlockConfig>,
}

/// What a block is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The date and time, in the local zone.
    Time,
    /// CPU use, from /proc/stat.
    Cpu,
    /// Memory use, from /proc/meminfo.
    Memory,
    /// A filesystem's room, by statvfs.
    Disk,
    /// The load averages, from /proc/loadavg.
    Load,
    /// An interface's state and rates, from /sys/class/net.
    Network,
    /// A battery's charge, from `/sys/class/power_supply`.
    Battery,
    /// A temperature, from /sys/class/thermal or hwmon.
    Temperature,
    /// A program's output.
    Script,
    /// i3's workspaces.
    Workspaces,
    /// The focused window's title.
    Window,
    /// i3's binding mode.
    Mode,
}

impl Kind {
    /// How the config names it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Time => "time",
            Self::Cpu => "cpu",
            Self::Memory => "memory",
            Self::Disk => "disk",
            Self::Load => "load",
            Self::Network => "network",
            Self::Battery => "battery",
            Self::Temperature => "temperature",
            Self::Script => "script",
            Self::Workspaces => "workspaces",
            Self::Window => "window",
            Self::Mode => "mode",
        }
    }

    /// How long between its reads when the config doesn't say.
    #[must_use]
    pub const fn interval(self) -> Duration {
        match self {
            Self::Time => Duration::from_secs(1),
            Self::Cpu | Self::Network => Duration::from_secs(2),
            _ => Duration::from_secs(5),
        }
    }
}

/// i3bar's `min_width`: pixels, or text as wide as it should be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MinWidth {
    /// Pixels.
    Pixels(u32),
    /// As wide as this text.
    Text(String),
}

/// One `[[block]]`. Which keys mean something depends on its kind.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockConfig {
    /// What it is.
    pub kind: Kind,
    /// Its name in the bar's JSON and in clicks; its kind's when unset.
    pub name: Option<String>,
    /// Seconds between reads.
    pub interval: Option<Finite>,
    /// What it shows, its `{names}` filled in; a strftime format for the
    /// time.
    pub format: Option<String>,
    /// What it shows when the bar is short of room.
    pub short_format: Option<String>,
    /// The value it turns `warning` at.
    pub warning: Option<Finite>,
    /// The value it turns `danger` at.
    pub danger: Option<Finite>,
    /// A separator after it, as i3bar draws one: on unless false.
    pub separator: Option<bool>,
    /// The least room it takes in i3bar.
    pub min_width: Option<MinWidth>,
    /// The disk's mount point, or a temperature's file.
    pub path: Option<String>,
    /// The network's interface.
    pub interface: Option<String>,
    /// What the network shows while it's down.
    pub format_down: Option<String>,
    /// The battery, `BAT0` say.
    pub device: Option<String>,
    /// The thermal zone, `thermal_zone0` say.
    pub zone: Option<String>,
    /// A script's program and its arguments, never a shell line.
    pub command: Option<Vec<String>>,
    /// A script kept running, each line it writes shown.
    pub persistent: Option<bool>,
    /// Seconds a script run on an interval may take.
    pub timeout: Option<Finite>,
    /// i3's socket, where `$I3SOCK`, `$SWAYSOCK` and `i3 --get-socketpath`
    /// shouldn't be asked.
    pub socket: Option<PathBuf>,
}

impl BlockConfig {
    /// A block of `kind` with nothing else set.
    #[must_use]
    pub fn of(kind: Kind) -> Self {
        Self {
            kind,
            name: None,
            interval: None,
            format: None,
            short_format: None,
            warning: None,
            danger: None,
            separator: None,
            min_width: None,
            path: None,
            interface: None,
            format_down: None,
            device: None,
            zone: None,
            command: None,
            persistent: None,
            timeout: None,
            socket: None,
        }
    }

    /// Its interval, its kind's when unset.
    #[must_use]
    pub fn every(&self) -> Duration {
        self.interval
            .and_then(|seconds| Duration::try_from_secs_f64(seconds.get()).ok())
            .filter(|every| !every.is_zero())
            .unwrap_or_else(|| self.kind.interval())
    }

    /// Its name, its kind's when unset.
    #[must_use]
    pub fn name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| self.kind.as_str().to_owned())
    }

    /// What's wrong with it, if anything.
    fn problem(&self) -> Option<String> {
        let positive = |value: Option<Finite>| value.is_none_or(|v| v > Finite::ZERO);
        if !positive(self.interval) {
            return Some("interval must be above 0".to_owned());
        }
        if !positive(self.timeout) {
            return Some("timeout must be above 0".to_owned());
        }
        if self.kind == Kind::Script {
            let program = self.command.as_ref().and_then(|argv| argv.first());
            if program.is_none_or(|p| p.trim().is_empty()) {
                return Some("a script needs command = [\"program\", \"arg\", …]".to_owned());
            }
        }
        None
    }
}

/// The blocks shown when there's no config file, in i3status's order.
#[must_use]
pub fn defaults() -> Vec<BlockConfig> {
    [
        Kind::Network,
        Kind::Disk,
        Kind::Load,
        Kind::Cpu,
        Kind::Memory,
        Kind::Temperature,
        Kind::Battery,
        Kind::Time,
    ]
    .into_iter()
    .map(BlockConfig::of)
    .collect()
}

impl Config {
    /// Reads the file's text.
    ///
    /// # Errors
    ///
    /// It isn't TOML, a key isn't known, a value doesn't fit, or a block
    /// is missing what it needs. The error says which block.
    pub fn read(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|why| why.to_string())?;
        for (at, block) in config.blocks.iter().enumerate() {
            if let Some(why) = block.problem() {
                return Err(format!("block {} ({}): {why}", at + 1, block.kind.as_str()));
            }
        }
        Ok(config)
    }

    /// The config at `path`, or at the default place when `None`; the
    /// default blocks when there's no file at the default place.
    ///
    /// # Errors
    ///
    /// A file asked for isn't there, or a file doesn't read.
    pub fn load(path: Option<&Path>) -> Result<Self, String> {
        let (path, asked) = match path {
            Some(path) => (Some(path.to_owned()), true),
            None => (default_path(&|name| std::env::var_os(name)), false),
        };
        let Some(path) = path else {
            return Ok(Self::defaulted(Self::default()));
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::read(&text)
                .map(Self::defaulted)
                .map_err(|why| format!("{}: {why}", path.display())),
            Err(why) if asked || why.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("{}: {why}", path.display()))
            }
            Err(_) => Ok(Self::defaulted(Self::default())),
        }
    }

    /// The same, with the default blocks when it has none.
    #[must_use]
    pub fn defaulted(mut self) -> Self {
        if self.blocks.is_empty() {
            self.blocks = defaults();
        }
        self
    }
}

/// Where the config is: `$XDG_CONFIG_HOME/i3tui-status/config.toml`,
/// else `~/.config/i3tui-status/config.toml`, the variables read by
/// `var`.
#[must_use]
pub fn default_path(var: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    set("XDG_CONFIG_HOME")
        .or_else(|| set("HOME").map(|home| home.join(".config")))
        .map(|dir| dir.join("i3tui-status").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_reads_in_order() {
        let config = Config::read(
            r#"
            theme = "amber"
            [[block]]
            kind = "cpu"
            interval = 2
            format = "CPU {usage}%"
            warning = 70
            danger = 90.5
            [[block]]
            kind = "script"
            command = ["date", "+%s"]
            persistent = true
            separator = false
            min_width = "100%"
            [[block]]
            kind = "disk"
            path = "/home"
            min_width = 80
            "#,
        );
        let config = config.unwrap_or_default();
        assert_eq!(config.theme.as_deref(), Some("amber"));
        let kinds: Vec<Kind> = config.blocks.iter().map(|b| b.kind).collect();
        assert_eq!(kinds, [Kind::Cpu, Kind::Script, Kind::Disk]);
        let cpu = &config.blocks[0];
        assert_eq!(cpu.every(), Duration::from_secs(2));
        assert_eq!(cpu.format.as_deref(), Some("CPU {usage}%"));
        assert_eq!(cpu.danger, Finite::new(90.5));
        assert_eq!(cpu.name(), "cpu");
        let script = &config.blocks[1];
        assert_eq!(
            script.command,
            Some(vec!["date".to_owned(), "+%s".to_owned()])
        );
        assert_eq!(script.persistent, Some(true));
        assert_eq!(script.min_width, Some(MinWidth::Text("100%".to_owned())));
        assert_eq!(config.blocks[2].min_width, Some(MinWidth::Pixels(80)));
    }

    #[test]
    fn a_bad_config_says_where() {
        let err = |text: &str| Config::read(text).err().unwrap_or_default();
        assert!(err("[[block]]\nkind = \"cpu\"\ncolour = 1").contains("colour"));
        assert!(err("[[block]]\nkind = \"weather\"").contains("weather"));
        assert!(err("[[block]]\nkind = \"script\"").contains("block 1 (script)"));
        assert!(err("[[block]]\nkind = \"script\"\ncommand = []").contains("command"));
        assert!(err("[[block]]\nkind = \"time\"\ninterval = 0").contains("interval"));
        assert!(err("[[block]]\nkind = \"time\"\ninterval = nan").contains("finite"));
    }

    #[test]
    fn no_blocks_is_the_defaults() {
        let config = Config::read("theme = \"mono\"").map(Config::defaulted);
        let kinds: Vec<Kind> = config
            .unwrap_or_default()
            .blocks
            .iter()
            .map(|b| b.kind)
            .collect();
        assert_eq!(kinds.first(), Some(&Kind::Network));
        assert_eq!(kinds.last(), Some(&Kind::Time));
        assert_eq!(kinds.len(), 8);
        assert_eq!(BlockConfig::of(Kind::Time).every(), Duration::from_secs(1));
        assert_eq!(BlockConfig::of(Kind::Load).every(), Duration::from_secs(5));
    }

    #[test]
    fn the_file_is_looked_for_in_xdg_then_home() {
        let vars = |pairs: &'static [(&str, &str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| OsString::from(v))
            }
        };
        assert_eq!(
            default_path(&vars(&[("XDG_CONFIG_HOME", "/x"), ("HOME", "/h")])),
            Some(PathBuf::from("/x/i3tui-status/config.toml"))
        );
        assert_eq!(
            default_path(&vars(&[("XDG_CONFIG_HOME", ""), ("HOME", "/h")])),
            Some(PathBuf::from("/h/.config/i3tui-status/config.toml"))
        );
        assert_eq!(default_path(&vars(&[])), None);
    }

    #[test]
    fn a_missing_file_asked_for_is_an_error() {
        let gone = Path::new("/nonexistent/i3tui-status.toml");
        assert!(Config::load(Some(gone)).is_err());
    }
}
