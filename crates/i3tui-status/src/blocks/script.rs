//! `script`: a program's output, started through the runtime as a path
//! and its arguments, never a shell line.
//!
//! With `interval` it runs every so often, its first line shown; a click
//! runs it again at once with `BUTTON`, `X`, `Y`, `BLOCK_NAME` and
//! `BLOCK_INSTANCE` set, as i3blocks does. With `persistent = true` it's
//! kept running as one of the runtime's sources, each line it writes
//! shown, and a click goes to it as a JSON line on its stdin.

use std::time::Duration;

use i3tui_runtime::{Address, Incoming, Program, Runtime, output};
use serde_json::json;

use crate::block::{Block, Click, Cx, Polled, Shown};
use crate::config::BlockConfig;

/// The most bytes read of a run's output.
const MOST: usize = 64 << 10;

/// How long a run may take when the config doesn't say.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// How often a persistent script's block looks whether the engine ended.
const LOOK: Duration = Duration::from_millis(500);

/// The program `config` names, with its arguments.
fn program(config: &BlockConfig) -> Program {
    let argv = config.command.clone().unwrap_or_default();
    let mut words = argv.into_iter();
    let command = words.next().unwrap_or_default();
    Program::new(command).args(words)
}

/// What a line of a script's output shows: none for a blank one.
fn shown(line: &str) -> Vec<Shown> {
    let line = line.trim_end();
    if line.trim().is_empty() {
        Vec::new()
    } else {
        vec![Shown::new(line)]
    }
}

/// i3blocks' variables for a click.
#[must_use]
pub fn click_env(click: &Click) -> Vec<(String, String)> {
    vec![
        ("BUTTON".to_owned(), click.button.to_string()),
        ("X".to_owned(), click.x.to_string()),
        ("Y".to_owned(), click.y.to_string()),
        ("BLOCK_NAME".to_owned(), click.name.clone()),
        (
            "BLOCK_INSTANCE".to_owned(),
            click.instance.clone().unwrap_or_default(),
        ),
    ]
}

/// A script run on an interval.
#[derive(Debug, Clone)]
pub struct Interval {
    program: Program,
    timeout: Duration,
    clicked: Option<Click>,
}

impl Interval {
    /// From its `[[block]]`.
    #[must_use]
    pub fn new(config: &BlockConfig) -> Self {
        Self {
            program: program(config),
            timeout: config
                .timeout
                .and_then(|seconds| Duration::try_from_secs_f64(seconds.get()).ok())
                .unwrap_or(TIMEOUT),
            clicked: None,
        }
    }
}

impl Polled for Interval {
    fn read(&mut self) -> Vec<Shown> {
        let mut program = self.program.clone();
        if let Some(click) = self.clicked.take() {
            program.env.extend(click_env(&click));
        }
        let Ok((bytes, _)) = output(&program, MOST, self.timeout) else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&bytes);
        shown(text.lines().next().unwrap_or_default())
    }

    fn click(&mut self, click: &Click) {
        self.clicked = Some(click.clone());
    }
}

/// A script kept running, its lines shown.
#[derive(Debug, Clone)]
pub struct Persistent {
    runtime: Runtime,
    unit: String,
}

impl Persistent {
    /// From its `[[block]]`: a unit in `runtime` that starts with it.
    #[must_use]
    pub fn new(config: &BlockConfig, runtime: &Runtime) -> Self {
        let unit = format!("script-{}", runtime.units().len() + 1);
        // An exec source is a service with its lines fed to subscribers
        // and their events written to its stdin.
        let spec = Address::Exec(program(config)).spec();
        if let Ok(spec) = spec {
            runtime.add(unit.clone(), spec);
        }
        Self {
            runtime: runtime.clone(),
            unit,
        }
    }
}

impl Block for Persistent {
    fn run(self: Box<Self>, cx: Cx) {
        let source = self.runtime.source(&self.unit);
        let lines = source.subscribe();
        let shower = cx.shower();
        let clicks = cx.clicks;
        std::thread::spawn(move || {
            for click in clicks {
                let _ = source.send(&json!({
                    "name": click.name,
                    "instance": click.instance,
                    "button": click.button,
                    "x": click.x,
                    "y": click.y,
                }));
            }
        });
        while !shower.ended() {
            if let Some(Incoming::Line(line)) = lines.recv_timeout(LOOK)
                && !shower.show(shown(&line))
            {
                return;
            }
        }
    }
}
