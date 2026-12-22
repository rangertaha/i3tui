//! The blocks, each made from its `[[block]]`: the built-in ones read
//! /proc and /sys by hand, scripts run through the runtime, and i3's
//! come from its IPC socket.

pub mod battery;
pub mod cpu;
pub mod disk;
#[cfg(unix)]
pub mod i3;
pub mod load;
pub mod memory;
pub mod network;
pub mod script;
pub mod temperature;
pub mod time;

use std::path::PathBuf;
use std::time::Duration;

use i3tui_num::Finite;
use i3tui_runtime::Runtime;

use crate::block::{Block, Every, Polled, Shown, Thresholds, Worse, fill};
use crate::config::{BlockConfig, Kind};
use crate::engine::Configured;

/// Where /proc and /sys are: `/`, or a folder of fixtures in the tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sys {
    root: PathBuf,
}

impl Sys {
    /// The system's own.
    #[must_use]
    pub fn system() -> Self {
        Self::at("/")
    }

    /// /proc and /sys under `root`.
    #[must_use]
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `path` (absolute, as on the system) under the root.
    #[must_use]
    pub fn path(&self, path: &str) -> PathBuf {
        self.root.join(path.trim_start_matches('/'))
    }

    /// The text of the file at `path`, trimmed; none when it isn't there.
    #[must_use]
    pub fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.path(path))
            .ok()
            .map(|text| text.trim().to_owned())
    }

    /// The whole number in the file at `path`.
    #[must_use]
    pub fn number(&self, path: &str) -> Option<u64> {
        self.read(path)?.parse().ok()
    }

    /// The names in the folder at `path`, sorted.
    #[must_use]
    pub fn names(&self, path: &str) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.path(path))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        names.sort();
        names
    }
}

/// What the blocks are made with.
#[derive(Debug, Clone)]
pub struct Env {
    /// Where /proc and /sys are.
    pub sys: Sys,
    /// What a script is started through.
    pub runtime: Runtime,
}

impl Env {
    /// The system's /proc and /sys, and a runtime of its own.
    #[must_use]
    pub fn system() -> Self {
        Self {
            sys: Sys::system(),
            runtime: Runtime::new(),
        }
    }
}

/// How a block reads: its format, its short format and its thresholds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// What it shows, its `{names}` filled in.
    pub format: String,
    /// What it shows when the bar is short of room.
    pub short: Option<String>,
    /// The values that colour it.
    pub thresholds: Thresholds,
}

impl Look {
    /// `config`'s look, with `format` and the thresholds given when it
    /// sets none.
    #[must_use]
    pub fn of(
        config: &BlockConfig,
        format: &str,
        warning: Option<f64>,
        danger: Option<f64>,
        worse: Worse,
    ) -> Self {
        Self {
            format: config.format.clone().unwrap_or_else(|| format.to_owned()),
            short: config.short_format.clone(),
            thresholds: Thresholds {
                warning: config.warning.or_else(|| warning.and_then(Finite::new)),
                danger: config.danger.or_else(|| danger.and_then(Finite::new)),
                worse,
            },
        }
    }

    /// The formats filled with `values`, coloured by `value`.
    #[must_use]
    pub fn show(&self, values: &[(&str, String)], value: Option<Finite>) -> Shown {
        let tone = value.map_or_else(Default::default, |v| self.thresholds.tone(v));
        Shown::new(fill(&self.format, values).trim())
            .short(
                self.short
                    .as_deref()
                    .map(|short| fill(short, values).trim().to_owned()),
            )
            .tone(tone)
    }
}

/// A [`Polled`] block, read every `config`'s interval.
fn every(polled: impl Polled + 'static, config: &BlockConfig) -> Box<dyn Block> {
    Box::new(Every {
        polled,
        every: config.every(),
    })
}

/// The block `config` sets up.
///
/// # Errors
///
/// It needs what this system hasn't got: i3's blocks a unix socket.
pub fn block(config: &BlockConfig, env: &Env) -> Result<Box<dyn Block>, String> {
    let sys = env.sys.clone();
    Ok(match config.kind {
        Kind::Time => every(time::Time::new(config), config),
        Kind::Cpu => every(cpu::Cpu::new(config, sys), config),
        Kind::Memory => every(memory::Memory::new(config, sys), config),
        Kind::Disk => every(disk::Disk::new(config), config),
        Kind::Load => every(load::Load::new(config, sys), config),
        Kind::Network => every(network::Network::new(config, sys), config),
        Kind::Battery => every(battery::Battery::new(config, sys), config),
        Kind::Temperature => every(temperature::Temperature::new(config, sys), config),
        Kind::Script if config.persistent == Some(true) => {
            Box::new(script::Persistent::new(config, &env.runtime))
        }
        // With no interval it runs once, and again on each click.
        Kind::Script => Box::new(Every {
            polled: script::Interval::new(config),
            every: if config.interval.is_some() {
                config.every()
            } else {
                Duration::MAX
            },
        }),
        #[cfg(unix)]
        Kind::Workspaces | Kind::Window | Kind::Mode => Box::new(i3::I3::new(config)),
        #[cfg(not(unix))]
        other => return Err(format!("{} needs a unix system", other.as_str())),
    })
}

/// Every block in `configs`, in order, ready for the engine.
///
/// # Errors
///
/// A block couldn't be set up; the error says which.
pub fn build(configs: &[BlockConfig], env: &Env) -> Result<Vec<Configured>, String> {
    configs
        .iter()
        .enumerate()
        .map(|(at, config)| {
            Ok(Configured {
                name: config.name(),
                separator: config.separator.unwrap_or(true),
                min_width: config.min_width.clone(),
                block: block(config, env)
                    .map_err(|why| format!("block {} ({}): {why}", at + 1, config.kind.as_str()))?,
            })
        })
        .collect()
}
