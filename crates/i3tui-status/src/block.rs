//! What a block is: something that shows text now and then, and hears
//! the clicks on it. Both outputs, i3bar's JSON and the terminal's
//! status line, take what a block shows as [`Shown`] and format it their
//! own way.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use i3tui_num::Finite;

/// How a piece of a block is coloured, by what it means. Each output
/// turns it into the theme's colour for the role.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tone {
    /// The bar's own text colour.
    #[default]
    Plain,
    /// All's well: the theme's `ok`.
    Good,
    /// Past the warning threshold: the theme's `warning`.
    Warning,
    /// Past the danger threshold: the theme's `danger`.
    Danger,
    /// The one in front, a focused workspace: the theme's `focused`.
    Focused,
    /// In the back: the theme's `muted`.
    Muted,
}

/// One piece of a block as it shows now. Most blocks show one; the
/// workspaces block shows one a workspace, told apart by `instance`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shown {
    /// What it says.
    pub text: String,
    /// What it says when the bar is short of room.
    pub short: Option<String>,
    /// Its colour.
    pub tone: Tone,
    /// It wants a look now: i3bar draws it in its urgent colours.
    pub urgent: bool,
    /// Which piece of the block it is, sent back with a click on it.
    pub instance: Option<String>,
}

impl Shown {
    /// `text`, plain.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// The same, in `tone`.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// The same, with `short` for a short bar.
    #[must_use]
    pub fn short(mut self, short: Option<String>) -> Self {
        self.short = short;
        self
    }
}

/// A click on a block, as i3bar sends it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Click {
    /// The block's name.
    pub name: String,
    /// The piece's instance, when it has one.
    pub instance: Option<String>,
    /// The button: 1 left, 2 middle, 3 right, 4 and 5 the wheel.
    pub button: u32,
    /// Where, across the screen, in pixels (cells in the terminal).
    pub x: i64,
    /// Where, down the screen.
    pub y: i64,
}

/// What a block sends the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Update {
    /// The block's place in the config.
    pub(crate) index: usize,
    /// What it shows now: nothing hides it.
    pub(crate) shown: Vec<Shown>,
}

/// What a block runs with: where it sends what it shows, and the clicks
/// on it.
pub struct Cx {
    index: usize,
    updates: Sender<crate::engine::Message>,
    stop: Arc<AtomicBool>,
    /// The clicks on this block, in the order they came. It's closed when
    /// the engine ends.
    pub clicks: Receiver<Click>,
}

impl Cx {
    pub(crate) fn new(
        index: usize,
        updates: Sender<crate::engine::Message>,
        stop: Arc<AtomicBool>,
        clicks: Receiver<Click>,
    ) -> Self {
        Self {
            index,
            updates,
            stop,
            clicks,
        }
    }

    /// A handle another thread can show with.
    #[must_use]
    pub fn shower(&self) -> Shower {
        Shower {
            index: self.index,
            updates: self.updates.clone(),
            stop: Arc::clone(&self.stop),
        }
    }

    /// Shows `shown` in place of what the block showed. False once the
    /// engine ended, when the block should end too.
    #[must_use = "false says the block should end"]
    pub fn show(&self, shown: Vec<Shown>) -> bool {
        self.shower().show(shown)
    }

    /// Whether the engine ended.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// Shows for a block from any thread, from [`Cx::shower`].
#[derive(Clone)]
pub struct Shower {
    index: usize,
    updates: Sender<crate::engine::Message>,
    stop: Arc<AtomicBool>,
}

impl Shower {
    /// As [`Cx::show`].
    #[must_use = "false says the block should end"]
    pub fn show(&self, shown: Vec<Shown>) -> bool {
        !self.ended()
            && self
                .updates
                .send(crate::engine::Message::Update(Update {
                    index: self.index,
                    shown,
                }))
                .is_ok()
    }

    /// Whether the engine ended.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// A block, run on a thread of its own until the engine ends.
pub trait Block: Send {
    /// Runs it: shows, waits, hears clicks, shows again.
    fn run(self: Box<Self>, cx: Cx);
}

/// A block read now and then: the built-in ones and the scripts run on
/// an interval.
pub trait Polled: Send {
    /// What it shows now. Nothing when what it reads isn't there.
    fn read(&mut self) -> Vec<Shown>;

    /// Hears a click. It's read again after.
    fn click(&mut self, click: &Click) {
        let _ = click;
    }
}

/// A [`Polled`] block, read every `every` and after each click.
pub struct Every<P> {
    /// The block.
    pub polled: P,
    /// How long between reads.
    pub every: Duration,
}

impl<P: Polled> Block for Every<P> {
    fn run(mut self: Box<Self>, cx: Cx) {
        loop {
            if !cx.show(self.polled.read()) {
                return;
            }
            match cx.clicks.recv_timeout(self.every) {
                Ok(click) => self.polled.click(&click),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

/// Which way a value gets worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Worse {
    /// Higher is worse: a load, a temperature, a disk filling.
    Up,
    /// Lower is worse: a battery.
    Down,
}

/// The values that turn a block `warning` and `danger`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thresholds {
    /// At or past it, the block is a warning.
    pub warning: Option<Finite>,
    /// At or past it, the block is a danger.
    pub danger: Option<Finite>,
    /// Which way is past.
    pub worse: Worse,
}

impl Thresholds {
    /// None set: always plain.
    pub const NONE: Self = Self {
        warning: None,
        danger: None,
        worse: Worse::Up,
    };

    /// The tone `value` is in.
    #[must_use]
    pub fn tone(&self, value: Finite) -> Tone {
        let past = |limit: Option<Finite>| {
            limit.is_some_and(|limit| match self.worse {
                Worse::Up => value >= limit,
                Worse::Down => value <= limit,
            })
        };
        if past(self.danger) {
            Tone::Danger
        } else if past(self.warning) {
            Tone::Warning
        } else {
            Tone::Plain
        }
    }
}

/// `format` with each `{name}` put in from `values`. A name it doesn't
/// have stays as written; `{{` and `}}` are a brace.
#[must_use]
pub fn fill(format: &str, values: &[(&str, String)]) -> String {
    let mut out = String::new();
    let mut rest = format;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        if let Some(close) = tail.find('}').filter(|_| tail.starts_with('{')) {
            let name = &tail[1..close];
            match values.iter().find(|(key, _)| *key == name) {
                Some((_, value)) => out.push_str(value),
                None => out.push_str(&tail[..=close]),
            }
            rest = &tail[close + 1..];
        } else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// `bytes` for people: `512B`, `3.4K`, `12.0G`, by powers of 1024.
#[must_use]
pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["K", "M", "G", "T", "P", "E"];
    if bytes < 1024 {
        return format!("{bytes}B");
    }
    let mut value = Finite::of_count(bytes).get() / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1}{}", UNITS[unit])
}

/// `part` of `whole` as a whole percent, 0 when `whole` is 0.
#[must_use]
pub fn percent(part: u64, whole: u64) -> Finite {
    if whole == 0 {
        return Finite::ZERO;
    }
    let share = Finite::of_count(part).get() * 100.0 / Finite::of_count(whole).get();
    Finite::lossy(share).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_fills_its_names() {
        let values = [("usage", "42".to_owned()), ("n", "7".to_owned())];
        assert_eq!(fill("CPU {usage}%", &values), "CPU 42%");
        assert_eq!(fill("{n}{n} {other}", &values), "77 {other}");
        assert_eq!(fill("{{usage}} }} {", &values), "{usage} } {");
        assert_eq!(fill("", &values), "");
    }

    #[test]
    fn sizes_read_for_people() {
        assert_eq!(human(0), "0B");
        assert_eq!(human(1023), "1023B");
        assert_eq!(human(1536), "1.5K");
        assert_eq!(human(5 << 30), "5.0G");
    }

    #[test]
    fn a_percent_rounds_and_never_divides_by_nothing() {
        assert_eq!(percent(1, 3), Finite::from(33));
        assert_eq!(percent(2, 3), Finite::from(67));
        assert_eq!(percent(5, 0), Finite::ZERO);
    }

    #[test]
    fn thresholds_go_either_way() {
        let up = Thresholds {
            warning: Finite::new(70.0),
            danger: Finite::new(90.0),
            worse: Worse::Up,
        };
        assert_eq!(up.tone(Finite::from(10)), Tone::Plain);
        assert_eq!(up.tone(Finite::from(70)), Tone::Warning);
        assert_eq!(up.tone(Finite::from(95)), Tone::Danger);
        let down = Thresholds {
            warning: Finite::new(20.0),
            danger: Finite::new(10.0),
            worse: Worse::Down,
        };
        assert_eq!(down.tone(Finite::from(50)), Tone::Plain);
        assert_eq!(down.tone(Finite::from(15)), Tone::Warning);
        assert_eq!(down.tone(Finite::from(10)), Tone::Danger);
        assert_eq!(Thresholds::NONE.tone(Finite::MAX), Tone::Plain);
    }
}
