//! The one look every picture in the docs has. docshots draws with it and
//! writes it to `docs/shots/style.json`, which `docs/shots/mockups.py`
//! draws with and `docs/shots/check_pictures.py` checks every SVG under
//! `docs/img` against, so the code's pictures and the mockups can't drift.

use i3tui_theme::{Role, Swatch, Theme, on};
use ratatui::style::Color;
use serde_json::{Map, Value, json};

/// The theme every picture is drawn in: i3tui's default, tron.
pub fn theme() -> Theme {
    Theme::default()
}

/// A cell's width and height in pixels. The height is the line height.
pub const CELL_W: f64 = 8.6;
pub const CELL_H: f64 = 18.0;
/// The text's size, and its baseline below the top of its cell.
pub const FONT_SIZE: f64 = 14.2;
pub const BASELINE: f64 = 13.0;
/// The ground around the cells, and the picture's corner radius.
pub const MARGIN: f64 = 10.0;
pub const RADIUS: f64 = 8.0;
pub const FONT: &str = "'JetBrains Mono','SF Mono',ui-monospace,Menlo,Consolas,monospace";

/// How much white, ground and black the theme's `lifted`, `blended` and
/// `dimmed` mix in, checked against the theme by the tests below.
const LIFTED: u16 = 50;
const BLENDED: u16 = 60;
const DIMMED: u16 = 50;

/// `colour` as `#rrggbb`, none for the terminal's own.
pub fn hex(colour: Color) -> Option<String> {
    match colour {
        Color::Rgb(r, g, b) => Some(format!("#{r:02x}{g:02x}{b:02x}")),
        _ => None,
    }
}

/// The picture's ground: the theme's.
pub fn ground() -> String {
    hex(theme().colour(Role::Ground)).unwrap_or_else(|| "#000000".to_owned())
}

/// Text with no colour of its own.
pub fn text() -> String {
    hex(theme().colour(Role::Text)).unwrap_or_else(|| "#ffffff".to_owned())
}

/// The style as `docs/shots/style.json` has it.
pub fn json() -> String {
    let theme = theme();
    let roles: Map<String, Value> = Role::all()
        .map(|role| (role.name().to_owned(), json!(hex(theme.colour(role)))))
        .collect();
    let palette: Map<String, Value> = Swatch::all()
        .map(|swatch| {
            let colour: Color = theme.palette().get(swatch).into();
            (swatch.name().to_owned(), json!(hex(colour)))
        })
        .collect();
    let white = Color::Rgb(0xff, 0xff, 0xff);
    let value = json!({
        "about": "The look of every picture in the docs, written by `make shots` from crates/i3tui-app/examples/docshots/style.rs. mockups.py draws with it and check_pictures.py checks every SVG under docs/img against it. Don't edit it by hand.",
        "theme": theme.name(),
        "ground": ground(),
        "frame": "none",
        "radius": RADIUS,
        "margin": MARGIN,
        "font_family": FONT,
        "font_size": FONT_SIZE,
        "cell_width": CELL_W,
        "cell_height": CELL_H,
        "line_height": CELL_H,
        "baseline": BASELINE,
        "roles": roles,
        "palette": palette,
        "on": { "dark": hex(on(white)), "light": hex(white) },
        "blends": {
            "lifted": { "with": "#ffffff", "part": LIFTED },
            "blended": { "with": ground(), "part": BLENDED },
            "dimmed": { "with": "#000000", "part": DIMMED },
        },
        "borders": {
            "weight": "light",
            "corners": "┌┐└┘",
            "line": "blended",
            "corner": "lifted",
            "name": "in the top line, a cell or two from the left",
            "focused_name": "a chip in focused",
            "other_names": "muted",
        },
    });
    let mut text = serde_json::to_string_pretty(&value).unwrap_or_default();
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::{BLENDED, DIMMED, LIFTED, theme};
    use i3tui_theme::{Role, mix};
    use ratatui::style::Color;

    /// The blends the guard allows are the ones the theme draws with.
    #[test]
    fn the_blends_are_the_themes() {
        let theme = theme();
        let ground = theme.colour(Role::Ground);
        for role in Role::all() {
            let colour = theme.colour(role);
            let white = Color::Rgb(0xff, 0xff, 0xff);
            assert_eq!(theme.lifted(colour), mix(colour, white, LIFTED));
            assert_eq!(theme.blended(colour), mix(colour, ground, BLENDED));
            assert_eq!(
                theme.dimmed(colour),
                mix(colour, Color::Rgb(0, 0, 0), DIMMED)
            );
        }
    }
}
