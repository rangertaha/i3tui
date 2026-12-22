//! The i3bar protocol: the header, then an endless JSON array of status
//! lines on stdout, each an array of blocks; and the clicks on stdin,
//! one JSON object a line after an opening `[`. See
//! <https://i3wm.org/docs/i3bar-protocol.html>.

use std::io::{self, BufRead, Write};

use i3tui_theme::{Role, Theme};
use ratatui_core::style::Color;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::block::{Click, Tone};
use crate::engine::{Handle, Row};

/// The signal i3bar sends to pause the output, in place of SIGSTOP:
/// SIGUSR1. Pausing is all it asks.
pub const STOP_SIGNAL: i32 = signal_hook::consts::SIGUSR1;

/// The signal i3bar sends to go on, in place of SIGCONT: SIGUSR2.
pub const CONT_SIGNAL: i32 = signal_hook::consts::SIGUSR2;

/// The header written first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Header {
    /// The protocol's version, 1.
    pub version: u32,
    /// Whether clicks come back on stdin.
    #[serde(default)]
    pub click_events: bool,
    /// What i3bar sends to pause the output.
    pub stop_signal: Option<i32>,
    /// What i3bar sends to go on.
    pub cont_signal: Option<i32>,
}

impl Header {
    /// This program's: version 1, clicks on, [`STOP_SIGNAL`] and
    /// [`CONT_SIGNAL`].
    pub const OURS: Self = Self {
        version: 1,
        click_events: true,
        stop_signal: Some(STOP_SIGNAL),
        cont_signal: Some(CONT_SIGNAL),
    };

    /// The header as one line of JSON.
    #[must_use]
    pub fn line(&self) -> String {
        let mut map = Map::new();
        map.insert("version".to_owned(), json!(self.version));
        map.insert("click_events".to_owned(), json!(self.click_events));
        if let Some(stop) = self.stop_signal {
            map.insert("stop_signal".to_owned(), json!(stop));
        }
        if let Some(cont) = self.cont_signal {
            map.insert("cont_signal".to_owned(), json!(cont));
        }
        Value::Object(map).to_string()
    }

    /// Reads a header line.
    ///
    /// # Errors
    ///
    /// It isn't JSON, or has no version.
    pub fn read(line: &str) -> Result<Self, String> {
        serde_json::from_str(line.trim()).map_err(|why| format!("not a header: {why}"))
    }
}

/// A click read from one line of i3bar's stdin: the opening `[` and a
/// line that isn't a click are none, a leading `,` is passed over.
#[must_use]
pub fn read_click(line: &str) -> Option<Click> {
    let line = line.trim().trim_start_matches(',').trim_start();
    if line.is_empty() || line == "[" {
        return None;
    }
    let value: Value = serde_json::from_str(line).ok()?;
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let number = |key: &str| {
        value
            .get(key)
            .and_then(|n| n.as_i64().or_else(|| n.as_f64().map(f64_to_i64)))
            .unwrap_or(0)
    };
    Some(Click {
        name: text("name")?,
        instance: text("instance").filter(|i| !i.is_empty()),
        button: u32::try_from(number("button")).unwrap_or(0),
        x: number("x"),
        y: number("y"),
    })
}

/// A coordinate sent as a float (sway's can be), to the whole pixel.
fn f64_to_i64(value: f64) -> i64 {
    i3tui_num::Finite::new(value.round())
        .map(i3tui_num::Finite::get)
        .filter(|v| v.abs() < 9.0e15)
        .map_or(0, |v| {
            #[allow(clippy::cast_possible_truncation, reason = "whole, and well in range")]
            let whole = v as i64;
            whole
        })
}

/// Hands each click on `input` to the block it names, until `input`
/// ends.
pub fn read_clicks(input: impl BufRead, handle: &Handle) {
    for line in input.lines() {
        let Ok(line) = line else { return };
        if let Some(click) = read_click(&line) {
            handle.click(click);
        }
    }
}

/// The colour a tone is drawn in, as `#rrggbb`: none for the bar's own.
#[must_use]
pub fn colour(theme: &Theme, tone: Tone) -> Option<String> {
    let role = match tone {
        Tone::Plain => return None,
        Tone::Good => Role::Ok,
        Tone::Warning => Role::Warning,
        Tone::Danger => Role::Danger,
        Tone::Focused => Role::Focused,
        Tone::Muted => Role::Muted,
    };
    match theme.colour(role) {
        Color::Rgb(r, g, b) => Some(format!("#{r:02x}{g:02x}{b:02x}")),
        _ => None,
    }
}

/// One status line, as i3bar reads it: each row's pieces a block.
#[must_use]
pub fn status_line(rows: &[Row], theme: &Theme) -> Value {
    let mut blocks = Vec::new();
    for row in rows {
        let last = row.shown.len().saturating_sub(1);
        for (at, shown) in row.shown.iter().enumerate() {
            let mut block = Map::new();
            block.insert("full_text".to_owned(), json!(shown.text));
            if let Some(short) = &shown.short {
                block.insert("short_text".to_owned(), json!(short));
            }
            if let Some(colour) = colour(theme, shown.tone) {
                block.insert("color".to_owned(), json!(colour));
            }
            block.insert("name".to_owned(), json!(row.name));
            if let Some(instance) = &shown.instance {
                block.insert("instance".to_owned(), json!(instance));
            }
            if shown.urgent {
                block.insert("urgent".to_owned(), json!(true));
            }
            // The pieces of one block sit together, the separator after
            // the last.
            block.insert("separator".to_owned(), json!(row.separator && at == last));
            if let Some(width) = &row.min_width {
                block.insert("min_width".to_owned(), json!(width));
            }
            blocks.push(Value::Object(block));
        }
    }
    Value::Array(blocks)
}

/// Writes i3bar's stream to `out`: the header and the array's `[`, then
/// each line as the engine has one.
pub(crate) struct Writer<W> {
    out: W,
    theme: Theme,
    first: bool,
}

impl<W: Write> Writer<W> {
    /// Writes the header.
    pub(crate) fn start(mut out: W, theme: Theme) -> io::Result<Self> {
        writeln!(out, "{}", Header::OURS.line())?;
        writeln!(out, "[")?;
        out.flush()?;
        Ok(Self {
            out,
            theme,
            first: true,
        })
    }

    /// Writes one line.
    pub(crate) fn line(&mut self, rows: &[Row]) -> io::Result<()> {
        let comma = if std::mem::replace(&mut self.first, false) {
            ""
        } else {
            ","
        };
        writeln!(self.out, "{comma}{}", status_line(rows, &self.theme))?;
        self.out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Shown;
    use crate::config::MinWidth;

    #[test]
    fn the_header_asks_for_clicks_and_the_signals() {
        let line = Header::OURS.line();
        assert!(line.starts_with("{\"version\":1,\"click_events\":true"));
        assert_eq!(Header::read(&line), Ok(Header::OURS));
        assert_eq!(Header::OURS.stop_signal, Some(10));
        assert_eq!(Header::OURS.cont_signal, Some(12));
        let bare = Header::read("{\"version\":1}");
        assert_eq!(
            bare,
            Ok(Header {
                version: 1,
                click_events: false,
                stop_signal: None,
                cont_signal: None,
            })
        );
        assert!(Header::read("[").is_err());
    }

    #[test]
    fn clicks_read_as_i3bar_sends_them() {
        assert_eq!(read_click("["), None);
        assert_eq!(read_click(""), None);
        let first = r#"{"name":"cpu","button":1,"x":1520,"y":8,"relative_x":4,"modifiers":[]}"#;
        assert_eq!(
            read_click(first),
            Some(Click {
                name: "cpu".to_owned(),
                instance: None,
                button: 1,
                x: 1520,
                y: 8,
            })
        );
        let next = r#",{"name":"workspaces","instance":"2: web","button":3,"x":10.6,"y":2}"#;
        let click = read_click(next);
        assert_eq!(
            click.as_ref().and_then(|c| c.instance.as_deref()),
            Some("2: web")
        );
        assert_eq!(click.map(|c| (c.button, c.x)), Some((3, 11)));
        assert_eq!(read_click("{\"button\":1}"), None);
        assert_eq!(read_click("not json"), None);
    }

    #[test]
    fn a_line_has_each_piece_as_a_block() {
        let theme = Theme::named("i3tui").unwrap();
        let rows = vec![
            Row {
                name: "workspaces".to_owned(),
                separator: true,
                min_width: None,
                shown: vec![
                    Shown {
                        instance: Some("1".to_owned()),
                        ..Shown::new("1").tone(Tone::Focused)
                    },
                    Shown {
                        instance: Some("2".to_owned()),
                        urgent: true,
                        ..Shown::new("2")
                    },
                ],
            },
            Row {
                name: "cpu".to_owned(),
                separator: false,
                min_width: Some(MinWidth::Text("CPU 100%".to_owned())),
                shown: vec![Shown::new("CPU 3%").short(Some("3%".to_owned()))],
            },
        ];
        let line = status_line(&rows, &theme);
        let blocks = line.as_array().cloned().unwrap_or_default();
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0]["name"], "workspaces");
        assert_eq!(blocks[0]["instance"], "1");
        assert_eq!(blocks[0]["separator"], false);
        assert_eq!(blocks[1]["separator"], true);
        assert_eq!(blocks[1]["urgent"], true);
        assert!(
            blocks[0]["color"]
                .as_str()
                .is_some_and(|c| c.starts_with('#'))
        );
        assert!(blocks[1].get("color").is_none());
        assert_eq!(blocks[2]["full_text"], "CPU 3%");
        assert_eq!(blocks[2]["short_text"], "3%");
        assert_eq!(blocks[2]["min_width"], "CPU 100%");
        assert_eq!(blocks[2]["separator"], false);
    }

    #[test]
    fn tones_take_the_theme_s_roles() {
        let theme = Theme::named("amber").unwrap();
        let hex = |role| match theme.colour(role) {
            Color::Rgb(r, g, b) => Some(format!("#{r:02x}{g:02x}{b:02x}")),
            _ => None,
        };
        assert_eq!(colour(&theme, Tone::Plain), None);
        assert_eq!(colour(&theme, Tone::Warning), hex(Role::Warning));
        assert_eq!(colour(&theme, Tone::Danger), hex(Role::Danger));
        assert_eq!(colour(&theme, Tone::Good), hex(Role::Ok));
        assert_ne!(colour(&theme, Tone::Warning), colour(&theme, Tone::Danger));
    }
}
