//! What a List's rows and its levels draw alike: how long a flash and a
//! slide take, a slide's cells, a flash's colours, the tones an alert and
//! a sign give, and a value's text.

use std::time::Duration;

use i3tui_rows::{Tone, number_of, shown};
use i3tui_theme::Role;
use ratatui_core::style::Style;
use serde_json::Value;

use crate::base::Skin;

pub(crate) use i3tui_theme::FLASH;

/// How long a new row or a level takes to slide in.
pub(crate) const SLIDE: Duration = Duration::from_millis(150);

/// The share of a slide done after `age`, from 0 to 1.
fn done(age: Duration) -> f64 {
    (age.as_secs_f64() / SLIDE.as_secs_f64()).clamp(0.0, 1.0)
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
    if n > 0.0 {
        Some(Tone::Up)
    } else if n < 0.0 {
        Some(Tone::Down)
    } else {
        None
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

/// Whether a value opens a level: an object or array with something in
/// it.
pub(crate) fn opens(value: &Value) -> bool {
    match value {
        Value::Object(o) => !o.is_empty(),
        Value::Array(a) => !a.is_empty(),
        _ => false,
    }
}
