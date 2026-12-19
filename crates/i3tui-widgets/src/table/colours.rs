//! The table's colour code: what each [`Tone`] looks like, one palette
//! for every table, so a price that rose, a bid or an alert reads the
//! same in any pane. It follows what trading screens use:
//!
//! * **up green, down red** (the Western convention; a schema's
//!   `"colours": "red-up"` swaps them, as China, Japan and Korea draw
//!   them);
//! * a price that **ticks** shows ▲ or ▼ after it, in its colour, and its
//!   cell **flashes** (a strong ground of that colour) for [`FLASH`];
//! * **buy and bid** in green tints, **sell and ask** (offer) in red
//!   tints, kept apart from up and down by being a row's or a column's
//!   tone rather than a move;
//! * **amber warns**, **white on red** is an alert that wants action,
//!   **blue** is yours or working, **grey** is done or stale.
//!
//! Text keeps the terminal's own ground (a table is drawn on whatever is
//! behind it): only a flash, a highlighted row and the cursor's row lay
//! a ground. The colours are given as RGB and the terminal maps them to
//! what it can show. `docs/table.md` shows the code with examples.

use std::sync::LazyLock;
use std::time::Duration;

use ratatui::style::{Color, Modifier, Style};

use i3tui_theme::{Bg, Theme, Tone};

/// How long a ticked cell flashes.
pub const FLASH: Duration = Duration::from_millis(800);

/// The headings' ground: a slate band across the table's top, as desks
/// draw a blotter's header strip, its names bold and light on it.
pub const HEADING_GROUND: Color = Color::Rgb(0x26, 0x32, 0x40);
/// The headings' text on [`HEADING_GROUND`].
pub const HEADING: Color = Color::Rgb(0xe6, 0xed, 0xf3);
/// A depth ladder's bid size bar (behind its number).
pub const BID_BAR: Color = Color::Rgb(0x14, 0x5a, 0x32);
/// A depth ladder's ask size bar.
pub const ASK_BAR: Color = Color::Rgb(0x6b, 0x1d, 0x1d);
/// Volume under candles, up and down: quieter than the candles.
pub const VOLUME_UP: Color = Color::Rgb(0x1f, 0x6f, 0x46);
/// Volume under a down candle.
pub const VOLUME_DOWN: Color = Color::Rgb(0x7f, 0x2a, 0x2a);

/// The theme the colour code is read from.
fn theme() -> &'static Theme {
    static THEME: LazyLock<Theme> = LazyLock::new(Theme::default);
    &THEME
}

/// The text colour of `tone` (up and down swapped when `red_up`).
#[must_use]
pub fn text(tone: Tone, red_up: bool) -> Color {
    theme().tone(tone, red_up).text.colour()
}

/// A cell in `tone`: its text coloured, the ground left as it is.
#[must_use]
pub fn cell(tone: Tone, red_up: bool) -> Style {
    Style::default().fg(text(tone, red_up))
}

/// A row highlighted in `tone`: a ground of its own, and its text.
#[must_use]
pub fn row(tone: Tone, red_up: bool) -> Style {
    let colours = theme().tone(tone, red_up);
    let style = Style::default()
        .fg(colours.text.colour())
        .bg(colours.ground.map_or(Color::Reset, Bg::colour));
    if colours.bold {
        style.add_modifier(Modifier::BOLD)
    } else {
        style
    }
}

/// A cell flashing after a tick up (`up`) or down.
#[must_use]
pub fn flash(up: bool, red_up: bool) -> Style {
    let (fg, bg) = theme().flash(up, red_up);
    Style::default()
        .fg(fg.colour())
        .bg(bg.colour())
        .add_modifier(Modifier::BOLD)
}

/// The mark after a ticked price.
#[must_use]
pub const fn arrow(up: bool) -> &'static str {
    if up { "▲" } else { "▼" }
}
