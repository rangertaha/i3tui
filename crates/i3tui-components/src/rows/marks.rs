//! What a List's rows, its levels and a `StreamTable`'s cells draw alike: how
//! long a flash and a slide take, a slide's cells, which cells flash, a
//! flash's colours, the tones an alert and a sign give, and a value's
//! text.

use std::collections::HashMap;
use std::time::Duration;

use i3tui_rows::num::Finite;
use i3tui_rows::{Model, Tone, instant_of, number_of, shown};
use i3tui_theme::{Role, Zone};
use ratatui_core::style::Style;
use serde_json::Value;

use crate::base::Skin;

pub(crate) use i3tui_theme::FLASH;

/// How long a new row or a level takes to slide in.
pub(crate) const SLIDE: Duration = Duration::from_millis(150);

/// The share of a slide done after `age`, from 0 to 1.
fn done(age: Duration) -> f64 {
    i3tui_rows::num::fraction(age.as_secs_f64(), 0.0, SLIDE.as_secs_f64())
}

/// `part` of `cells`, in whole cells.
fn of(cells: u16, part: f64) -> u16 {
    // Whole cells, at most `cells`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let shift = (part * f64::from(cells)).round() as u16;
    shift.min(cells)
}

/// The cells still to go, `age` into a slide in over `cells`. Fast at
/// first, it eases to a stop.
pub(crate) fn slide_in(age: Duration, cells: u16) -> u16 {
    let left = 1.0 - done(age);
    of(cells, left * left)
}

/// The cells gone, `age` into a slide out over `cells`. Slow at first, it
/// speeds up.
pub(crate) fn slide_out(age: Duration, cells: u16) -> u16 {
    let gone = done(age);
    of(cells, gone * gone)
}

/// Cells flashing after a tick: which way each moved and when, by row
/// then column. Only cells still flashing are kept.
#[derive(Default)]
pub(crate) struct Flashes(HashMap<String, HashMap<String, (bool, Duration)>>);

impl Flashes {
    /// Takes the ticks since the last frame, at `now`, and lets go of
    /// the flashes done and the rows gone.
    pub(crate) fn update(&mut self, model: &mut Model, now: Duration) {
        for (key, column, up) in model.take_ticks() {
            self.0.entry(key).or_default().insert(column, (up, now));
        }
        self.0.retain(|key, cells| {
            cells.retain(|_, (_, at)| now.saturating_sub(*at) < FLASH);
            !cells.is_empty() && model.has_row(key)
        });
    }

    /// Which way row `key`'s cell in `column` moved, while it flashes.
    pub(crate) fn cell(&self, key: &str, column: &str) -> Option<bool> {
        self.0.get(key)?.get(column).map(|(up, _)| *up)
    }

    /// Which way row `key`'s newest flashing cell moved.
    pub(crate) fn row(&self, key: &str) -> Option<bool> {
        let cells = self.0.get(key)?;
        cells.values().max_by_key(|(_, at)| *at).map(|(up, _)| *up)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A flash's text and ground: up or down for a number that moved, else
/// `tone`'s colour dimmed, `new` with no tone. None without colour.
pub(crate) fn flash(
    skin: &Skin,
    up: Option<bool>,
    tone: Option<Tone>,
    red_up: bool,
) -> Option<Style> {
    if skin.look.plain {
        return None;
    }
    let theme = skin.theme();
    if let Some(up) = up {
        let (fg, bg) = theme.flash(up, red_up);
        return Some(Style::from(fg).patch(Style::from(bg)));
    }
    let colour = tone.map_or_else(
        || skin.role(Role::New),
        |t| theme.tone(t, red_up).text.colour(),
    );
    Some(
        Style::new()
            .bg(theme.dimmed(colour))
            .fg(skin.role(Role::Text)),
    )
}

/// The tone of an alert's level: `error`, `warn`, else info.
pub(crate) fn alert_tone(level: &str) -> Tone {
    match level {
        "error" => Tone::Alert,
        "warn" => Tone::Warn,
        _ => Tone::Info,
    }
}

/// Whether field `key` styles a row, a `ListItem`'s badge and variant,
/// so it isn't a field to open, sort by or show.
pub(crate) fn styling(key: &str) -> bool {
    matches!(key, "badge" | "variant")
}

/// The tone a rise (`up`) or a fall gives.
pub(crate) fn trend_tone(up: bool) -> Tone {
    if up { Tone::Up } else { Tone::Down }
}

/// The tone a value's text takes, in the colour code's one order: its
/// trend's last move, then its sign, then its column's own tone.
pub(crate) fn text_tone(
    trend: Option<bool>,
    sign: impl FnOnce() -> Option<Tone>,
    column: impl FnOnce() -> Option<Tone>,
) -> Option<Tone> {
    trend.map(trend_tone).or_else(sign).or_else(column)
}

/// The tone a `sign` field's value gives: up above nought, down below.
pub(crate) fn sign_tone(value: &Value) -> Option<Tone> {
    let n = number_of(value)?;
    match n.cmp(&Finite::ZERO) {
        std::cmp::Ordering::Greater => Some(Tone::Up),
        std::cmp::Ordering::Less => Some(Tone::Down),
        std::cmp::Ordering::Equal => None,
    }
}

/// A value as a row or a level shows it: an object or an array as its
/// count, and no value or `null` as `nothing`.
pub(crate) fn field_text(value: Option<&Value>, nothing: &str) -> String {
    match value {
        None | Some(Value::Null) => nothing.to_owned(),
        Some(Value::Object(o)) => format!("{{{}}}", o.len()),
        Some(Value::Array(a)) => format!("[{}]", a.len()),
        other => shown(other),
    }
}

/// A time cell's text as the clock reads it in `zone`: epoch
/// milliseconds, or RFC 3339 with its offset (`…T14:03:00Z`), as
/// `2026-12-20 09:03:00`, with milliseconds when it has some. None for
/// a cell that's no such instant (a time with no offset, a date alone, a
/// word), which is shown as it came.
pub(crate) fn time_text(value: &Value, zone: Zone) -> Option<String> {
    let millis = match value {
        Value::Number(_) => instant_of(value)?,
        // A date alone has no clock and no offset to read it from.
        Value::String(text) if text.trim().contains(['T', 't', ' ']) => instant_of(value)?,
        _ => return None,
    };
    let at = zone.wall(millis)?;
    Some(if millis.rem_euclid(1000) == 0 {
        at.format("%Y-%m-%d %H:%M:%S").to_string()
    } else {
        at.format("%Y-%m-%d %H:%M:%S%.3f").to_string()
    })
}

/// A cell as shown: a time in `zone` when it's one of the time `keys`
/// ([`time_text`]), else as [`field_text`] shows it.
pub(crate) fn cell_text(key: &str, value: Option<&Value>, times: &Times, nothing: &str) -> String {
    match value {
        Some(value) if times.has(key) => {
            time_text(value, times.zone).unwrap_or_else(|| field_text(Some(value), nothing))
        }
        other => field_text(other, nothing),
    }
}

/// The fields shown as times, and the zone they're shown in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Times {
    pub(crate) keys: Vec<String>,
    pub(crate) zone: Zone,
}

impl Times {
    /// A model's time fields: its `Time` columns, and those named
    /// `time`, `timestamp` or `ts`, shown in `zone`.
    pub(crate) fn of(model: &Model, zone: Zone) -> Self {
        let keys = model
            .columns()
            .iter()
            .filter(|c| {
                c.kind == i3tui_rows::ColumnKind::Time
                    || matches!(c.key.as_str(), "time" | "timestamp" | "ts")
            })
            .map(|c| c.key.clone())
            .collect();
        Self { keys, zone }
    }

    /// Whether field `key` is shown as a time.
    pub(crate) fn has(&self, key: &str) -> bool {
        self.keys.iter().any(|k| k == key)
    }
}

/// Whether a value opens a level: an object or array with something in
/// it.
pub(crate) fn opens(value: &Value) -> bool {
    match value {
        Value::Object(o) => !o.is_empty(),
        Value::Array(a) => !a.is_empty(),
        _ => false,
    }
}
