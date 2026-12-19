//! The book's pictures of i3tui, as SVG: every widget of the gallery and
//! the parts of the screen around the panes (the bar, the status line,
//! the leader, help, the picker, the map, the menu, the command line,
//! the settings), each drawn by i3tui itself at a fixed size and written
//! to `docs/img/shots/NAME.svg`. Then the kernel components, the themes
//! and the grid, from `docshots/components.rs`.
//!
//! `make shots`, or `cargo run -q -p i3tui-app --example docshots
//! [NAME...]`. Drawn from the code, with no terminal and no clock of
//! their own, so they come out the same each time and change only when
//! the drawing does.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(dead_code, unreachable_pub)]

#[path = "docshots/coding.rs"]
mod coding;
#[path = "docshots/components.rs"]
mod components;
#[path = "docshots/desktop.rs"]
mod desktop;
#[path = "list-news/news.rs"]
mod news;
#[path = "gallery/parts.rs"]
mod parts;
#[path = "docshots/trading.rs"]
mod trading;

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;

use i3tui_tiles::{Component, Components, Config, Event, Manager};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::{Color, Modifier};

/// A cell's size and the font, as the docs' screenshots have them.
const CELL_W: f64 = 8.6;
const CELL_H: f64 = 18.0;
const FONT: f64 = 14.2;
const PAD: f64 = 18.0;
const BAR: f64 = 34.0;
const GROUND: &str = "#0b0f14";
const TEXT: &str = "#c9d1d9";
const FRAME: &str = "#161b22";

/// xterm's sixteen colours, as a dark theme draws them.
const BASIC: [&str; 16] = [
    "#1b1f24", "#ff7b72", "#3fb950", "#d29922", "#58a6ff", "#bc8cff", "#39c5cf", "#b1bac4",
    "#6e7681", "#ffa198", "#56d364", "#e3b341", "#79c0ff", "#d2a8ff", "#56d4dd", "#ffffff",
];

/// The gallery's parts, by name, as the gallery opens them.
struct Gallery;

impl Components for Gallery {
    fn names(&self) -> Vec<String> {
        parts::TABS
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect()
    }

    fn default_name(&self) -> String {
        "list".to_owned()
    }

    fn title(&self, name: &str) -> Option<String> {
        parts::TABS
            .iter()
            .find(|(tab, _)| *tab == name)
            .map(|(tab, _)| (*tab).to_owned())
    }

    fn create(
        &mut self,
        name: &str,
        _saved: Option<&serde_json::Value>,
    ) -> Option<Box<dyn Component>> {
        parts::part(name)
    }
}

/// A picture: its name, what it shows, its size, and how it is set up
/// (commands run, then keys typed).
struct Shot {
    name: String,
    title: String,
    width: u16,
    height: u16,
    commands: Vec<String>,
    keys: Vec<KeyEvent>,
    /// The component alone: drawn in a pane, then cut out of the
    /// screen (no bar, no line under it, no blank edges) and shown with
    /// no window around it.
    alone: bool,
}

impl Shot {
    fn new(name: &str, title: &str, width: u16, height: u16, commands: &[&str]) -> Self {
        Self {
            name: name.to_owned(),
            title: title.to_owned(),
            width,
            height,
            commands: commands.iter().map(|line| (*line).to_owned()).collect(),
            keys: Vec::new(),
            alone: false,
        }
    }

    fn typed(mut self, text: &str) -> Self {
        self.keys.extend(
            text.chars()
                .map(|c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)),
        );
        self
    }

    fn key(mut self, code: KeyCode) -> Self {
        self.keys.push(KeyEvent::new(code, KeyModifiers::NONE));
        self
    }
}

/// The screen's parts, over three panes (a list, a chart and a log):
/// each its name, what it shows, its size, the commands after those
/// that open the three, and what is typed after.
/// A scene: name, title, width, height, commands, what is typed.
type Scene = (
    &'static str,
    &'static str,
    u16,
    u16,
    &'static [&'static str],
    &'static str,
);

const SCREENS: [Scene; 16] = [
    (
        "desktop",
        "a workspace at work: a list, a chart, sparklines, a log and tasks",
        120,
        28,
        &[
            "split h",
            "open tasks",
            "focus left",
            "focus left",
            "split v",
            "open sparks",
            "focus up",
            "nop",
        ],
        "",
    ),
    (
        "screen",
        "the bar, three panes, each with its frame and status line",
        100,
        26,
        &[],
        "",
    ),
    (
        "tabbed",
        "a tabbed container",
        100,
        20,
        &["layout tabbed"],
        "",
    ),
    (
        "stacked",
        "a stacking container",
        100,
        20,
        &["layout stacking"],
        "",
    ),
    (
        "floating",
        "a floating pane over the tiling",
        100,
        26,
        &["floating toggle"],
        "",
    ),
    (
        "explode",
        "explode: every pane, the tree's shape shown",
        100,
        26,
        &["explode toggle"],
        "",
    ),
    (
        "leader",
        "the leader's which-key panel",
        100,
        26,
        &["leader"],
        "",
    ),
    (
        "leader-layout",
        "the leader's layout group",
        100,
        26,
        &["leader"],
        "l",
    ),
    (
        "help",
        "help: every key and command",
        110,
        30,
        &["help"],
        "",
    ),
    ("picker", "the picker", 110, 30, &["picker launch"], ""),
    (
        "commands",
        "the picker's commands",
        110,
        30,
        &["picker commands"],
        "",
    ),
    (
        "map",
        "the map of every workspace's tree",
        110,
        30,
        &["map"],
        "",
    ),
    ("menu", "the menu", 100, 26, &["menu"], ""),
    (
        "cmdline",
        "the command line and its completions",
        100,
        26,
        &["cmdline"],
        "lay",
    ),
    (
        "settings",
        "the settings of the focused pane",
        110,
        30,
        &["settings"],
        "",
    ),
    // Tab: the settings' second tab.
    (
        "colours",
        "the settings' colours",
        110,
        30,
        &["settings"],
        "\t",
    ),
];

/// A widget's picture, in cells: every one the same size, so they line
/// up in a grid.
const WIDGET: (u16, u16) = (60, 16);

/// Every picture: a widget each, alone, then the screen's parts.
fn shots() -> Vec<Shot> {
    let widgets = parts::TABS
        .iter()
        .filter(|(name, _)| *name != "spinner")
        .map(|(name, what)| {
            // A row more for the bar. `nop` clears "New pane", which would
            // sit over the pane's last row.
            let open = format!("open {name}");
            let mut shot = Shot::new(
                &format!("widget-{name}"),
                what,
                WIDGET.0,
                WIDGET.1 + 1,
                &[&open, "nop"],
            );
            shot.alone = true;
            shot
        });
    let three = ["open list", "open chart", "split v", "open log"];
    let screens = SCREENS
        .iter()
        .map(|(name, title, width, height, more, typed)| {
            let commands: Vec<&str> = three.iter().chain(more.iter()).copied().collect();
            let shot = Shot::new(name, title, *width, *height, &commands);
            if *typed == "\t" {
                shot.key(KeyCode::Tab)
            } else {
                shot.typed(typed)
            }
        });
    widgets.chain(screens).collect()
}

/// `shot` drawn: its buffer.
fn draw(shot: &Shot) -> Buffer {
    let config = if shot.alone {
        // No status line, so the crop below can trim to the component.
        // Said as lines, so a `set` among the shot's commands keeps them.
        Config::parse("mode_chip off\nstatusbars off\n").unwrap_or_default()
    } else {
        Config::default()
    };
    let mut manager = Manager::new(config, Box::new(Gallery));
    for line in &shot.commands {
        if let Err(why) = manager.command(line) {
            eprintln!("{}: `{line}`: {why}", shot.name);
        }
    }
    let Ok(mut terminal) = ratatui::Terminal::new(TestBackend::new(shot.width, shot.height));
    // Drawn once before the keys, as a person sees the screen first.
    let _ = terminal.draw(|frame| manager.view(frame));
    for key in &shot.keys {
        let _ = manager.update(Event::Key(*key));
    }
    let _ = terminal.draw(|frame| manager.view(frame));
    let screen = terminal.backend().buffer().clone();
    if shot.alone {
        component_only(&screen)
    } else {
        screen
    }
}

/// The component in `screen`, a pane filling it under the bar, less the
/// blank rows and columns at its edges (blank: no glyph, on the pane's
/// own ground), then centred on the pane's ground at the pane's size.
fn component_only(screen: &Buffer) -> Buffer {
    let (cols, rows) = (screen.area.width, screen.area.height);
    if rows < 2 {
        return screen.clone();
    }
    let (top, bottom) = (1, rows);
    // The pane's ground: its most common background.
    let mut grounds: Vec<(Option<String>, usize)> = Vec::new();
    for y in top..bottom {
        for x in 0..cols {
            let bg = look(&screen[(x, y)]).bg;
            match grounds.iter_mut().find(|(seen, _)| *seen == bg) {
                Some((_, count)) => *count += 1,
                None => grounds.push((bg, 1)),
            }
        }
    }
    let ground = grounds
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .and_then(|(bg, _)| bg);
    let blank = |x: u16, y: u16| {
        let cell = &screen[(x, y)];
        matches!(cell.symbol(), " " | "") && look(cell).bg == ground
    };
    let row_blank = |y: u16| (0..cols).all(|x| blank(x, y));
    let col_blank = |x: u16, from: u16, to: u16| (from..to).all(|y| blank(x, y));
    let mut first = top;
    let mut last = bottom;
    while first < last && row_blank(first) {
        first += 1;
    }
    while last > first && row_blank(last - 1) {
        last -= 1;
    }
    let mut left = 0;
    let mut right = cols;
    while left < right && col_blank(left, first, last) {
        left += 1;
    }
    while right > left && col_blank(right - 1, first, last) {
        right -= 1;
    }
    let Some(fill) = (top..bottom)
        .flat_map(|y| (0..cols).map(move |x| (x, y)))
        .find(|(x, y)| blank(*x, *y))
        .map(|at| screen[at].clone())
    else {
        return screen.clone();
    };
    let mut out = Buffer::filled(ratatui::layout::Rect::new(0, 0, cols, bottom - top), fill);
    let (width, height) = (right - left, last - first);
    let (dx, dy) = ((cols - width) / 2, (bottom - top - height) / 2);
    for y in 0..height {
        for x in 0..width {
            out[(dx + x, dy + y)] = screen[(left + x, first + y)].clone();
        }
    }
    out
}

fn xterm256(n: u8) -> String {
    if n < 16 {
        return BASIC[usize::from(n)].to_owned();
    }
    if n < 232 {
        let n = n - 16;
        let steps = [0, 95, 135, 175, 215, 255];
        return format!(
            "#{:02x}{:02x}{:02x}",
            steps[usize::from(n / 36)],
            steps[usize::from((n / 6) % 6)],
            steps[usize::from(n % 6)]
        );
    }
    let grey = 8 + (n - 232) * 10;
    format!("#{grey:02x}{grey:02x}{grey:02x}")
}

/// A colour as SVG has it, `None` for the terminal's own.
fn hex(color: Color) -> Option<String> {
    let basic = |n: u8| Some(BASIC[usize::from(n)].to_owned());
    match color {
        Color::Reset => None,
        Color::Black => basic(0),
        Color::Red => basic(1),
        Color::Green => basic(2),
        Color::Yellow => basic(3),
        Color::Blue => basic(4),
        Color::Magenta => basic(5),
        Color::Cyan => basic(6),
        Color::Gray => basic(7),
        Color::DarkGray => basic(8),
        Color::LightRed => basic(9),
        Color::LightGreen => basic(10),
        Color::LightYellow => basic(11),
        Color::LightBlue => basic(12),
        Color::LightMagenta => basic(13),
        Color::LightCyan => basic(14),
        Color::White => basic(15),
        Color::Rgb(r, g, b) => Some(format!("#{r:02x}{g:02x}{b:02x}")),
        Color::Indexed(n) => Some(xterm256(n)),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A cell's look: its text's colour and background, bold, italic,
/// underlined, dim.
#[derive(Clone, PartialEq, Eq)]
struct Look {
    fg: String,
    bg: Option<String>,
    /// Bold, italic, underlined and dim: those an SVG draws.
    style: Modifier,
}

fn look(cell: &ratatui::buffer::Cell) -> Look {
    let mut fg = hex(cell.fg);
    let mut bg = hex(cell.bg);
    if cell.modifier.contains(Modifier::REVERSED) {
        std::mem::swap(&mut fg, &mut bg);
        fg = fg.or_else(|| Some(GROUND.to_owned()));
        bg = bg.or_else(|| Some(TEXT.to_owned()));
    }
    Look {
        fg: fg.unwrap_or_else(|| TEXT.to_owned()),
        bg,
        style: cell.modifier
            & (Modifier::BOLD | Modifier::ITALIC | Modifier::UNDERLINED | Modifier::DIM),
    }
}

/// `buffer` as an SVG: a terminal window's frame, its title `title`, the
/// cells on a grid (each run of one look a `<text>` whose glyphs sit at
/// their cells' columns).
fn svg(buffer: &Buffer, title: &str, alone: bool) -> String {
    if alone {
        return bare_svg(buffer, title, false);
    }
    let (cols, rows) = (buffer.area.width, buffer.area.height);
    let width = f64::from(cols).mul_add(CELL_W, PAD * 2.0);
    let height = f64::from(rows).mul_add(CELL_H, PAD.mul_add(2.0, BAR));
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0} {height:.0}" width="{width:.0}" height="{height:.0}" role="img" aria-label="{title}"><defs><filter id="shadow" x="-5%" y="-5%" width="110%" height="115%"><feDropShadow dx="0" dy="8" stdDeviation="10" flood-opacity="0.45"/></filter></defs><rect x="4" y="4" width="{inner_w:.0}" height="{inner_h:.0}" rx="12" fill="{GROUND}" filter="url(#shadow)"/><path d="M4 16 a12 12 0 0 1 12 -12 h{top_w:.0} a12 12 0 0 1 12 12 v{bar_h} h-{inner_w:.0} z" fill="{FRAME}"/>"#,
        title = escape(title),
        inner_w = width - 8.0,
        inner_h = height - 12.0,
        top_w = width - 32.0,
        bar_h = BAR - 12.0,
    );
    for (i, light) in ["#ff5f57", "#febc2e", "#28c840"].iter().enumerate() {
        let x = 26.0 + 20.0 * f64::from(u8::try_from(i).unwrap_or(0));
        let _ = write!(
            out,
            r#"<circle cx="{x}" cy="{:.0}" r="6" fill="{light}"/>"#,
            4.0 + BAR / 2.0
        );
    }
    let _ = write!(
        out,
        r##"<text x="{:.0}" y="{:.0}" text-anchor="middle" font-family="ui-sans-serif, system-ui, sans-serif" font-size="13" fill="#8b949e">{}</text>"##,
        width / 2.0,
        4.0 + BAR / 2.0 + 5.0,
        escape(title),
    );
    // Crisp edges, or a scaled picture shows a seam between rows.
    let _ = write!(
        out,
        r#"<g font-family="'JetBrains Mono','SF Mono',ui-monospace,Menlo,Consolas,monospace" font-size="{FONT}" xml:space="preserve" shape-rendering="crispEdges">"#
    );
    cells(&mut out, buffer, PAD, BAR + PAD);
    out.push_str("</g></svg>\n");
    out
}

/// `buffer`, a component alone, as an SVG: its cells on the ground with
/// a small margin, nothing around them.
fn bare_svg(buffer: &Buffer, title: &str, corner: bool) -> String {
    const MARGIN: f64 = 10.0;
    let (cols, rows) = (buffer.area.width, buffer.area.height);
    let width = f64::from(cols).mul_add(CELL_W, MARGIN * 2.0);
    let height = f64::from(rows).mul_add(CELL_H, MARGIN * 2.0);
    // The margin on the component's own ground, so it shows no seam: for
    // a component's picture the corner's, which trimming pads with the
    // ground, as a treemap's tiles outnumber its ground; else the ground
    // most cells have.
    let corner = buffer
        .content()
        .first()
        .filter(|_| corner)
        .and_then(|cell| look(cell).bg);
    let mut grounds: Vec<(Option<String>, usize)> = Vec::new();
    for cell in buffer.content() {
        let bg = look(cell).bg;
        match grounds.iter_mut().find(|(seen, _)| *seen == bg) {
            Some((_, count)) => *count += 1,
            None => grounds.push((bg, 1)),
        }
    }
    let ground = grounds
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .and_then(|(bg, _)| bg);
    let ground = corner.or(ground).unwrap_or_else(|| GROUND.to_owned());
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0} {height:.0}" width="{width:.0}" height="{height:.0}" role="img" aria-label="{title}"><rect width="{width:.0}" height="{height:.0}" rx="8" fill="{ground}"/>"#,
        title = escape(title),
    );
    // Crisp edges, or a scaled picture shows a seam between rows.
    let _ = write!(
        out,
        r#"<g font-family="'JetBrains Mono','SF Mono',ui-monospace,Menlo,Consolas,monospace" font-size="{FONT}" xml:space="preserve" shape-rendering="crispEdges">"#
    );
    cells(&mut out, buffer, MARGIN, MARGIN);
    out.push_str("</g></svg>\n");
    out
}

/// `buffer`'s cells into `out`, its first column at `left` and its
/// first row at `top`: every row's ground, then the line and block
/// characters as shapes, then the text over them.
fn cells(out: &mut String, buffer: &Buffer, left: f64, top: f64) {
    let (cols, rows) = (buffer.area.width, buffer.area.height);
    for y in 0..rows {
        let base = f64::from(y).mul_add(CELL_H, top);
        // Backgrounds: runs of one colour.
        let mut x = 0;
        while x < cols {
            let bg = look(&buffer[(x, y)]).bg;
            let start = x;
            while x < cols && look(&buffer[(x, y)]).bg == bg {
                x += 1;
            }
            if let Some(bg) = bg {
                let _ = write!(
                    *out,
                    r#"<rect x="{:.1}" y="{base:.1}" width="{:.1}" height="{CELL_H}" fill="{bg}"/>"#,
                    f64::from(start).mul_add(CELL_W, left),
                    f64::from(x - start) * CELL_W,
                );
            }
        }
    }
    geometry(out, buffer, left, top);
    for y in 0..rows {
        let base = f64::from(y).mul_add(CELL_H, top);
        // Text: runs of one look, each word at its own cell and spread
        // over its cells, so a font a little off the grid never drifts.
        let mut x = 0;
        while x < cols {
            let first = look(&buffer[(x, y)]);
            let start = x;
            while x < cols && look(&buffer[(x, y)]) == first {
                x += 1;
            }
            let mut style = String::new();
            if first.style.contains(Modifier::BOLD) {
                style.push_str(r#" font-weight="bold""#);
            }
            if first.style.contains(Modifier::ITALIC) {
                style.push_str(r#" font-style="italic""#);
            }
            if first.style.contains(Modifier::UNDERLINED) {
                style.push_str(r#" text-decoration="underline""#);
            }
            if first.style.contains(Modifier::DIM) {
                style.push_str(r#" opacity="0.6""#);
            }
            // A word: cells up to a blank one (a wide glyph's second cell,
            // empty, is part of it) or one drawn as a shape.
            let text = |at: u16| {
                let symbol = buffer[(at, y)].symbol();
                symbol != " " && !shapes_table().contains_key(symbol)
            };
            let mut at = start;
            while at < x {
                if buffer[(at, y)].symbol().is_empty() || !text(at) {
                    at += 1;
                    continue;
                }
                let begin = at;
                let mut word = String::new();
                while at < x && text(at) {
                    word.push_str(buffer[(at, y)].symbol());
                    at += 1;
                }
                let _ = write!(
                    *out,
                    r#"<text x="{:.1}" y="{:.1}" fill="{}" textLength="{:.1}" lengthAdjust="spacing"{style}>{}</text>"#,
                    f64::from(begin).mul_add(CELL_W, left),
                    base + CELL_H - 5.0,
                    first.fg,
                    f64::from(at - begin) * CELL_W,
                    escape(&word),
                );
            }
        }
    }
}

/// How a box-drawing or block character is drawn, from
/// `docs/shots/cells.json`, the table `docs/shots/mockups.py` reads too.
/// Drawn as shapes, not glyphs, so neighbours join in any font.
#[derive(Default)]
struct Shape {
    /// The weight of the line to each edge, up right down left: `.`
    /// none, `l` light, `h` heavy, `d` double.
    arms: [u8; 4],
    /// A rounded corner.
    round: bool,
    /// Dashes across the cell, 0 for a solid line.
    dash: u8,
    /// A diagonal: `/`, `\` or `x`.
    diag: Option<char>,
    /// Filled parts as `[x, y, width, height]`, fractions of the cell.
    rects: Vec<[f64; 4]>,
    /// A shade's strength, 1 for a solid block.
    opacity: f64,
}

fn shapes_table() -> &'static HashMap<String, Shape> {
    static TABLE: OnceLock<HashMap<String, Shape>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/shots/cells.json");
        let json: serde_json::Value = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| {
                eprintln!("{}: can't read it", path.display());
                std::process::exit(1);
            });
        let mut table = HashMap::new();
        for (ch, spec) in json["cells"].as_object().into_iter().flatten() {
            let mut arms = [b'.'; 4];
            if let Some(text) = spec["arms"].as_str() {
                for (arm, weight) in arms.iter_mut().zip(text.bytes()) {
                    *arm = weight;
                }
            }
            let rects = spec["rects"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|rect| {
                    let at = |i: usize| rect[i].as_f64().unwrap_or(0.0);
                    [at(0), at(1), at(2), at(3)]
                })
                .collect();
            let shape = Shape {
                arms,
                round: spec["round"].as_bool().unwrap_or(false),
                dash: spec["dash"]
                    .as_u64()
                    .and_then(|n| u8::try_from(n).ok())
                    .unwrap_or(0),
                diag: spec["diag"].as_str().and_then(|d| d.chars().next()),
                rects,
                opacity: spec["opacity"].as_f64().unwrap_or(1.0),
            };
            table.insert(ch.clone(), shape);
        }
        table
    })
}

/// A line's width by its weight.
fn stroke_width(weight: u8) -> f64 {
    match weight {
        b'h' => 2.2,
        b'd' => 1.0,
        _ => 1.2,
    }
}

/// How far each line of a double one sits off the centre.
const GAP: f64 = 1.5;

/// A straight line along one axis, with its weight.
#[derive(Clone, Copy)]
struct Line {
    from: (f64, f64),
    to: (f64, f64),
    weight: u8,
}

/// One cell's shapes: straight lines, curves as path data and a
/// weight, and rects as `[x, y, width, height]` with an opacity.
#[derive(Default)]
struct Drawn {
    lines: Vec<Line>,
    curves: Vec<(String, u8)>,
    rects: Vec<([f64; 4], f64)>,
}

/// One cell drawn as `shape`, its top left at `(x0, y0)`.
fn cell_shapes(shape: &Shape, x0: f64, y0: f64) -> Drawn {
    let (cx, cy) = (x0 + CELL_W / 2.0, y0 + CELL_H / 2.0);
    let mut drawn = Drawn {
        rects: shape
            .rects
            .iter()
            .map(|[fx, fy, fw, fh]| {
                let at = [
                    fx.mul_add(CELL_W, x0),
                    fy.mul_add(CELL_H, y0),
                    fw * CELL_W,
                    fh * CELL_H,
                ];
                (at, shape.opacity)
            })
            .collect(),
        ..Drawn::default()
    };
    let (right, bottom) = (x0 + CELL_W, y0 + CELL_H);
    if matches!(shape.diag, Some('/' | 'x')) {
        let path = format!("M{} {}L{} {}", num(x0), num(bottom), num(right), num(y0));
        drawn.curves.push((path, b'l'));
    }
    if matches!(shape.diag, Some('\\' | 'x')) {
        let path = format!("M{} {}L{} {}", num(x0), num(y0), num(right), num(bottom));
        drawn.curves.push((path, b'l'));
    }
    let arm = |i: usize| Some(shape.arms[i]).filter(|w| *w != b'.');
    if shape.round {
        // A rounded corner: one curve from one arm's end to the other's.
        let hx = if arm(3).is_some() { x0 } else { right };
        let vy = if arm(0).is_some() { y0 } else { bottom };
        let path = format!(
            "M{} {}Q{} {} {} {}",
            num(hx),
            num(cy),
            num(cx),
            num(cy),
            num(cx),
            num(vy)
        );
        drawn.curves.push((path, arm(0).or(arm(2)).unwrap_or(b'l')));
        return drawn;
    }
    drawn.lines = arm_lines(shape, x0, y0);
    if shape.dash > 0 {
        drawn.lines = drawn
            .lines
            .into_iter()
            .flat_map(|line| dashed(line, shape.dash, x0, y0))
            .collect();
    }
    drawn
}

/// The straight lines of `shape`'s arms in the cell at `(x0, y0)`.
fn arm_lines(shape: &Shape, x0: f64, y0: f64) -> Vec<Line> {
    let (cx, cy) = (x0 + CELL_W / 2.0, y0 + CELL_H / 2.0);
    // Arms by index: up, right, down, left.
    let arm = |i: usize| Some(shape.arms[i]).filter(|w| *w != b'.');
    // From the centre to the edge of arm `i`, `offset` across it. It
    // starts `short` before the centre (past it when negative), and half
    // its width further in so corners have no notch.
    let arm_line = |i: usize, short: f64, offset: f64, weight: u8| {
        let half = stroke_width(weight) / 2.0;
        let sign: f64 = if i == 1 || i == 2 { 1.0 } else { -1.0 };
        let start = sign.mul_add(short - half, 0.0);
        if i % 2 == 1 {
            let edge = if i == 1 { x0 + CELL_W } else { x0 };
            Line {
                from: (cx + start, cy + offset),
                to: (edge, cy + offset),
                weight,
            }
        } else {
            let edge = if i == 2 { y0 + CELL_H } else { y0 };
            Line {
                from: (cx + offset, cy + start),
                to: (cx + offset, edge),
                weight,
            }
        }
    };
    let mut lines = Vec::new();
    for i in 0..4 {
        let Some(weight) = arm(i) else { continue };
        let opposite = (i + 2) % 4;
        // The arms across this one: left then right, or up then down.
        let sides = if i % 2 == 0 { [3, 1] } else { [0, 2] };
        if weight != b'd' {
            // A single line meeting a double one stops at its near line
            // when that runs through, and reaches its far line at a corner.
            let doubles = sides.iter().any(|s| arm(*s) == Some(b'd'));
            let short = if !doubles || arm(opposite).is_some() {
                0.0
            } else if sides.iter().all(|s| arm(*s).is_some()) {
                GAP
            } else {
                -GAP
            };
            lines.push(arm_line(i, short, 0.0, weight));
            continue;
        }
        for (k, side) in sides.iter().enumerate() {
            let offset = if k == 0 { -GAP } else { GAP };
            // Inside a double arm across it, round the outside of a
            // double corner, else to the centre.
            let short = match (arm(*side), arm(opposite), arm(sides[1 - k])) {
                (Some(b'd'), _, _) => GAP,
                (None, None, Some(b'd')) => -GAP,
                _ => 0.0,
            };
            lines.push(arm_line(i, short, offset, weight));
        }
    }
    lines
}

/// A dashed cell's line cut into `n` dashes with gaps between them.
fn dashed(line: Line, n: u8, x0: f64, y0: f64) -> Vec<Line> {
    let horizontal = (line.from.1 - line.to.1).abs() < 0.001;
    let (base, size, a, b) = if horizontal {
        (x0, CELL_W, line.from.0, line.to.0)
    } else {
        (y0, CELL_H, line.from.1, line.to.1)
    };
    let (lo, hi) = (a.min(b), a.max(b));
    let step = size / f64::from(n);
    let mut dashes = Vec::new();
    for i in 0..n {
        let i = f64::from(i);
        let start = lo.max(i.mul_add(step, base) + step * 0.2);
        let end = hi.min((i + 1.0).mul_add(step, base) - step * 0.2);
        if end <= start {
            continue;
        }
        dashes.push(if horizontal {
            Line {
                from: (start, line.from.1),
                to: (end, line.to.1),
                weight: line.weight,
            }
        } else {
            Line {
                from: (line.from.0, start),
                to: (line.to.0, end),
                weight: line.weight,
            }
        });
    }
    dashes
}

/// A number for a path, with no more digits than it needs.
fn num(v: f64) -> String {
    let text = format!("{v:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A number as a key to group by: hundredths.
fn key(v: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation, reason = "pixels on a picture")]
    let hundredths = (v * 100.0).round() as i64;
    hundredths
}

/// A shape's colour and whether it is dim.
type Ink = (String, bool);
/// Lines by ink, weight, axis and place across it: each span along it.
type Lines = BTreeMap<(Ink, u8, bool, i64), Vec<(f64, f64)>>;
/// Rects by ink, opacity, top and height: each `(x, width)`.
type Rects = BTreeMap<(Ink, i64, i64, i64), Vec<(f64, f64)>>;

/// Every line and block character of `buffer` as SVG paths into `out`:
/// one per colour and weight, touching lines on one axis joined, so a
/// long rule is one stroke and a bar has no seams.
fn geometry(out: &mut String, buffer: &Buffer, left: f64, top: f64) {
    let mut lines = Lines::new();
    let mut curves: BTreeMap<(Ink, u8), String> = BTreeMap::new();
    let mut rects = Rects::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, y)];
            let Some(shape) = shapes_table().get(cell.symbol()) else {
                continue;
            };
            let cell_look = look(cell);
            let ink: Ink = (cell_look.fg, cell_look.style.contains(Modifier::DIM));
            let drawn = cell_shapes(
                shape,
                f64::from(x).mul_add(CELL_W, left),
                f64::from(y).mul_add(CELL_H, top),
            );
            for line in drawn.lines {
                let horizontal = (line.from.1 - line.to.1).abs() < 0.001;
                let (at, a, b) = if horizontal {
                    (line.from.1, line.from.0, line.to.0)
                } else {
                    (line.from.0, line.from.1, line.to.1)
                };
                lines
                    .entry((ink.clone(), line.weight, horizontal, key(at)))
                    .or_default()
                    .push((a.min(b), a.max(b)));
            }
            for (path, weight) in drawn.curves {
                curves
                    .entry((ink.clone(), weight))
                    .or_default()
                    .push_str(&path);
            }
            for ([rx, ry, rw, rh], opacity) in drawn.rects {
                rects
                    .entry((ink.clone(), key(opacity), key(ry), key(rh)))
                    .or_default()
                    .push((rx, rw));
            }
        }
    }
    write_rects(out, rects);
    write_strokes(out, lines, curves);
}

/// ` opacity="0.6"` for a dim cell, as its text has.
fn dim(dimmed: bool) -> &'static str {
    if dimmed { r#" opacity="0.6""# } else { "" }
}

/// Block characters, rects side by side in one colour joined into one.
fn write_rects(out: &mut String, rects: Rects) {
    for ((ink, opacity, top, height), mut spans) in rects {
        let (top, height) = (unkey(top), unkey(height));
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut path = String::new();
        let mut i = 0;
        while i < spans.len() {
            let (x, mut width) = spans[i];
            i += 1;
            while i < spans.len() && (spans[i].0 - (x + width)).abs() < 0.01 {
                width = spans[i].0 + spans[i].1 - x;
                i += 1;
            }
            let _ = write!(
                path,
                "M{} {}h{}v{}h-{}z",
                num(x),
                num(top),
                num(width),
                num(height),
                num(width)
            );
        }
        let shade = if opacity == 100 {
            String::new()
        } else {
            format!(r#" fill-opacity="{}""#, num(unkey(opacity)))
        };
        let _ = write!(
            *out,
            r#"<path d="{path}" fill="{}"{shade}{}/>"#,
            ink.0,
            dim(ink.1)
        );
    }
}

/// A key back as the number it was.
fn unkey(k: i64) -> f64 {
    #[allow(clippy::cast_precision_loss, reason = "pixels on a picture")]
    let v = k as f64 / 100.0;
    v
}

/// Box-drawing characters: touching lines on one axis joined, one path
/// per colour and weight.
fn write_strokes(out: &mut String, lines: Lines, curves: BTreeMap<(Ink, u8), String>) {
    let mut strokes: BTreeMap<(Ink, u8), String> = BTreeMap::new();
    for ((ink, weight, horizontal, at), mut spans) in lines {
        let at = unkey(at);
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let path = strokes.entry((ink, weight)).or_default();
        let mut i = 0;
        while i < spans.len() {
            let (lo, mut hi) = spans[i];
            i += 1;
            while i < spans.len() && spans[i].0 <= hi + 0.01 {
                hi = hi.max(spans[i].1);
                i += 1;
            }
            let _ = if horizontal {
                write!(path, "M{} {}H{}", num(lo), num(at), num(hi))
            } else {
                write!(path, "M{} {}V{}", num(at), num(lo), num(hi))
            };
        }
    }
    for (ink, path) in curves {
        strokes.entry(ink).or_default().push_str(&path);
    }
    for ((ink, weight), path) in strokes {
        let _ = write!(
            *out,
            r#"<path d="{path}" fill="none" stroke="{}" stroke-width="{}"{}/>"#,
            ink.0,
            num(stroke_width(weight)),
            dim(ink.1)
        );
    }
}

/// Part `name`'s keys as a Markdown table, read from its keymaps: a
/// row a thing it does, its keys joined, under a heading per mode when
/// it has more than one.
fn keys_table(name: &str) -> Option<String> {
    let keymaps = parts::part(name)?.keymaps();
    let mut out = String::new();
    let many = keymaps.modes.len() > 1;
    for mode in &keymaps.modes {
        // A thing done once, every key that does it on its row.
        let mut rows: Vec<(String, Vec<String>)> = Vec::new();
        // Only what help lists: a key handed on to a field is not one.
        for bind in mode.binds.iter().filter(|bind| !bind.unlisted) {
            let keys = bind
                .keys
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" ");
            match rows.iter_mut().find(|(help, _)| *help == bind.help) {
                Some((_, all)) => all.push(keys),
                None => rows.push((bind.help.clone(), vec![keys])),
            }
        }
        if rows.is_empty() {
            continue;
        }
        if many {
            let _ = writeln!(out, "In {}:\n", mode.word);
        }
        out.push_str("| keys | does |\n|---|---|\n");
        for (help, keys) in rows {
            let keys = keys
                .iter()
                .map(|key| format!("`{}`", key.replace('|', "\\|").replace('`', "\\`")))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "| {keys} | {} |", help.replace('|', "\\|"));
        }
        out.push('\n');
    }
    if out.is_empty() {
        out.push_str("It takes no keys of its own.\n");
    }
    Some(out)
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/img/shots");
    if let Err(why) = std::fs::create_dir_all(&root) {
        eprintln!("{}: {why}", root.display());
        std::process::exit(1);
    }
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    // Each widget's keys, for the book to include.
    let keys = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/engine/keys");
    if let Err(why) = std::fs::create_dir_all(&keys) {
        eprintln!("{}: {why}", keys.display());
        std::process::exit(1);
    }
    for (name, _) in parts::TABS {
        let Some(table) = keys_table(name) else {
            continue;
        };
        let path = keys.join(format!("widget-{name}.md"));
        if let Err(why) = std::fs::write(&path, table) {
            eprintln!("{}: {why}", path.display());
        }
    }
    for shot in shots() {
        if !wanted.is_empty() && !wanted.contains(&shot.name) {
            continue;
        }
        let path = root.join(format!("{}.svg", shot.name));
        let drawn = svg(&draw(&shot), &shot.title, shot.alone);
        match std::fs::write(&path, drawn) {
            Ok(()) => println!("docs/img/shots/{}.svg", shot.name),
            Err(why) => eprintln!("{}: {why}", path.display()),
        }
    }
    for picture in components::pictures().into_iter().chain(coding::pictures()) {
        if !wanted.is_empty() && !wanted.iter().any(|name| name == picture.name) {
            continue;
        }
        let path = root.join(format!("{}.svg", picture.name));
        match std::fs::write(&path, bare_svg(&picture.buffer, picture.title, true)) {
            Ok(()) => println!("docs/img/shots/{}.svg", picture.name),
            Err(why) => eprintln!("{}: {why}", path.display()),
        }
    }
    if wanted.is_empty() || wanted.iter().any(|name| name == "app-desktop") {
        desktop::write(&root);
    }
    trading::write(&root, &wanted);
}

#[cfg(test)]
mod tests {
    use super::{bare_svg, coding, components, draw, shots, svg};

    /// Every picture drawn, as the bytes it's saved as.
    fn drawn() -> Vec<(String, String)> {
        let shots = shots().into_iter().map(|shot| {
            let bytes = svg(&draw(&shot), &shot.title, shot.alone);
            (shot.name, bytes)
        });
        let pictures = components::pictures()
            .into_iter()
            .chain(coding::pictures())
            .map(|picture| {
                let bytes = bare_svg(&picture.buffer, picture.title, true);
                (picture.name.to_owned(), bytes)
            });
        shots.chain(pictures).collect()
    }

    /// A picture waits on its work, never on the clock, so it's the same
    /// bytes every run, however loaded the machine is.
    #[test]
    fn every_picture_comes_out_the_same_twice() {
        let (one, two) = (drawn(), drawn());
        assert_eq!(one.len(), two.len());
        for ((name, a), (_, b)) in one.iter().zip(&two) {
            assert!(a == b, "{name} came out different the second time");
        }
    }
}
