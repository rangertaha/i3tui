//! The pictures of the kernel components: one per component as its docs
//! page shows it, the eight built-in themes side by side, and the grid
//! at two breakpoints. Each is a tree run in a kernel of its own and
//! drawn into a buffer, with no terminal and the clock stood still.

use std::io::{Cursor, Read};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use i3tui_components::{
    Alert, Badge, Border, Breadcrumb, Button, ButtonGroup, Card, Feed, Layers, List, Look,
    Pagination, Placeholder, Progress, Spinner, SpinnerStyle,
};
use i3tui_kernel::{
    Element, Event, Kernel, KeyCode, KeyEvent, Mods, Provider, Text, ViewId, Viewport,
};
use i3tui_layout::{Col, Container, Row};
use i3tui_theme::{Role, THEMES, Theme, Variant};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use serde_json::json;

use crate::news;

/// A picture: its file name, what it shows, and its cells.
pub struct Picture {
    pub name: &'static str,
    pub title: &'static str,
    pub buffer: Buffer,
}

/// The six variants with a colour of their own, in the docs' order.
const VARIANTS: [(Variant, &str); 6] = [
    (Variant::Primary, "Primary"),
    (Variant::Secondary, "Secondary"),
    (Variant::Success, "Success"),
    (Variant::Danger, "Danger"),
    (Variant::Warning, "Warning"),
    (Variant::Info, "Info"),
];

/// Every picture, in the order they're written.
pub fn pictures() -> Vec<Picture> {
    let theme = Theme::default();
    let one = |name, title, root: Element, width, height, tabs| Picture {
        name,
        title,
        buffer: trim(&run(root, &theme, width, height, tabs), &theme),
    };
    vec![
        one(
            "component-alert",
            "Alert: saved, an error with an action, and every variant",
            alert(),
            76,
            14,
            0,
        ),
        one(
            "component-badge",
            "Badge: counts and words, in every variant",
            badge(),
            64,
            6,
            0,
        ),
        one(
            "component-buttons",
            "Buttons: every variant filled and outlined, the states, a group",
            buttons(),
            72,
            12,
            2,
        ),
        one(
            "component-card",
            "Card: a card with a footer, then borders and variants",
            card(),
            72,
            14,
            0,
        ),
        one(
            "component-breadcrumb",
            "Breadcrumb: a path, folded, and in two variants",
            breadcrumb(),
            60,
            10,
            0,
        ),
        one(
            "component-pagination",
            "Pagination: the middle, both ends, and two variants",
            pagination(),
            100,
            12,
            0,
        ),
        one(
            "component-placeholder",
            "Placeholder: rows of bars while the data loads",
            placeholder(),
            48,
            12,
            0,
        ),
        one(
            "component-spinner",
            "Spinner: every variant, and the three styles",
            spinner(),
            40,
            12,
            0,
        ),
        one(
            "component-progress",
            "Progress: done, no total yet, the variants and a stacked bar",
            progress(),
            72,
            14,
            0,
        ),
        Picture {
            name: "component-list",
            title: "List: a live news feed focused, then a row's fields open",
            buffer: list(),
        },
        Picture {
            name: "themes",
            title: "The eight built-in themes, a small card in each",
            buffer: themes(),
        },
        Picture {
            name: "grid",
            title: "The grid at xs and at md",
            buffer: grid(),
        },
    ]
}

/// `root` in `theme` at `width`×`height`, `tabs` presses of Tab after
/// the first frame, drawn until it settles. Cells with no colour of
/// their own get the theme's ground and text.
fn run(root: Element, theme: &Theme, width: u16, height: u16, tabs: usize) -> Buffer {
    run_with(root, theme, width, height, |kernel, view, buffer| {
        for _ in 0..tabs {
            press(kernel, view, buffer, KeyCode::Tab);
        }
    })
}

/// `root` as [`run`] draws it, `script` run on it after the first frame.
fn run_with(
    root: Element,
    theme: &Theme,
    width: u16,
    height: u16,
    script: impl FnOnce(&mut Kernel, ViewId, &mut Buffer),
) -> Buffer {
    let mut kernel = Kernel::new();
    kernel.set_clock(Arc::new(|| Duration::ZERO));
    // Still, so a spinner and a shimmer show the same frame each time.
    let look = Look {
        plain: false,
        still: true,
    };
    let root = Provider::new(theme.clone()).child(Provider::new(look).child(root));
    let view = kernel.add_view(root.into(), Viewport { width, height });
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    kernel.frame(view, &mut buffer);
    script(&mut kernel, view, &mut buffer);
    for _ in 0..20 {
        if !kernel.needs_frame() {
            break;
        }
        kernel.frame(view, &mut buffer);
    }
    let mut buffer = Buffer::empty(area);
    kernel.frame(view, &mut buffer);
    let (ground, text) = (ground(theme), theme.colour(Role::Text));
    for cell in &mut buffer.content {
        if cell.bg == Color::Reset {
            cell.bg = ground;
        }
        if cell.fg == Color::Reset {
            cell.fg = text;
        }
    }
    buffer
}

/// The theme's ground, or the docs' dark one when it leaves it to the
/// terminal.
fn ground(theme: &Theme) -> Color {
    match theme.colour(Role::Ground) {
        Color::Reset => Color::Rgb(0x0b, 0x0f, 0x14),
        colour => colour,
    }
}

/// `buffer` cut to what's drawn on it, with a cell of the ground left
/// on each side.
fn trim(buffer: &Buffer, theme: &Theme) -> Buffer {
    let ground = ground(theme);
    let area = buffer.area;
    let blank = |x: u16, y: u16| {
        let cell = &buffer[(x, y)];
        matches!(cell.symbol(), " " | "") && cell.bg == ground
    };
    let rows: Vec<u16> = (0..area.height)
        .filter(|y| (0..area.width).any(|x| !blank(x, *y)))
        .collect();
    let cols: Vec<u16> = (0..area.width)
        .filter(|x| (0..area.height).any(|y| !blank(*x, y)))
        .collect();
    let (Some(top), Some(bottom), Some(left), Some(right)) =
        (rows.first(), rows.last(), cols.first(), cols.last())
    else {
        return buffer.clone();
    };
    let (width, height) = (right - left + 1, bottom - top + 1);
    let mut out = filled(width + 2, height, ground);
    for y in 0..height {
        for x in 0..width {
            out[(x + 1, y)] = buffer[(left + x, top + y)].clone();
        }
    }
    out
}

/// A buffer of blank cells on `bg`.
fn filled(width: u16, height: u16, bg: Color) -> Buffer {
    let mut cell = Cell::default();
    cell.set_bg(bg);
    Buffer::filled(Rect::new(0, 0, width, height), cell)
}

/// `from` copied into `into` with its top left corner at `x`, `y`.
fn paste(into: &mut Buffer, from: &Buffer, x: u16, y: u16) {
    for row in 0..from.area.height {
        for col in 0..from.area.width {
            if x + col < into.area.width && y + row < into.area.height {
                into[(x + col, y + row)] = from[(col, row)].clone();
            }
        }
    }
}

/// Children one under another, a blank row between them.
fn column(children: impl IntoIterator<Item = Element>) -> Element {
    children
        .into_iter()
        .fold(Row::new().gutter(1, 1), |row, child| {
            row.child(Col::new(12).child(child))
        })
        .into()
}

/// Children one under another, touching.
fn stack(children: impl IntoIterator<Item = Element>) -> Element {
    children
        .into_iter()
        .fold(Row::new(), |row, child| {
            row.child(Col::new(12).child(child))
        })
        .into()
}

/// Children side by side, each at its own width.
fn line(children: impl IntoIterator<Item = Element>) -> Element {
    children
        .into_iter()
        .fold(Row::new().gutter(1, 0), |row, child| {
            row.child(Col::auto().child(child))
        })
        .into()
}

fn muted(text: &str) -> Element {
    let colour = Theme::default().colour(Role::Muted);
    Text::new(text).style(Style::new().fg(colour)).into()
}

fn alert() -> Element {
    let mut rows = vec![
        Alert::new("Settings written to ~/.config/app/app.toml.")
            .title("Saved")
            .variant(Variant::Success)
            .dismissible(true)
            .into(),
        Alert::new("db.local:5432 didn't answer in 5 s.")
            .title("Error")
            .variant(Variant::Danger)
            .dismissible(true)
            .action(Button::new("Retry").variant(Variant::Danger).outline(true))
            .into(),
    ];
    let said = [
        "the main thing on the screen.",
        "something that matters less.",
        "done, saved, healthy.",
        "failed, removed, can't undo.",
        "needs a look.",
        "for your information.",
    ];
    let variants = VARIANTS.iter().zip(said).map(|((variant, name), what)| {
        Alert::new(format!("{name}, {what}"))
            .variant(*variant)
            .dismissible(true)
            .into()
    });
    rows.push(stack(variants));
    column(rows)
}

fn badge() -> Element {
    let example = line([
        Text::new("Inbox").into(),
        Badge::count(12).variant(Variant::Info).into(),
        Text::new("  Errors").into(),
        Badge::count(3).variant(Variant::Danger).into(),
        Text::new("  build").into(),
        Badge::new("passing").variant(Variant::Success).into(),
        Text::new("  ").into(),
        Badge::new("v0.1.0").variant(Variant::Secondary).into(),
    ]);
    let variants = line([
        Badge::count(12).variant(Variant::Info).into(),
        Badge::count(3).variant(Variant::Danger).into(),
        Badge::count(7).variant(Variant::Warning).into(),
        Badge::count(40).variant(Variant::Success).into(),
        Badge::count(5).variant(Variant::Primary).into(),
        Badge::count(9).variant(Variant::Secondary).into(),
        Badge::count(4).letter('U').variant(Variant::Info).into(),
        Badge::count(120).max(99).variant(Variant::Danger).into(),
    ]);
    column([example, variants])
}

fn buttons() -> Element {
    let states = line([
        Button::new("Normal").variant(Variant::Primary).into(),
        Button::new("Focused").variant(Variant::Primary).into(),
        Button::new("Disabled")
            .variant(Variant::Primary)
            .disabled(true)
            .into(),
        Button::new("Loading")
            .variant(Variant::Primary)
            .loading(true)
            .into(),
    ]);
    let filled = line(
        VARIANTS
            .iter()
            .map(|(variant, name)| Button::new(*name).variant(*variant).into()),
    );
    let outlined = line(
        VARIANTS
            .iter()
            .map(|(variant, name)| Button::new(*name).variant(*variant).outline(true).into()),
    );
    let group = ButtonGroup::new(["Day", "Week", "Month"])
        .selected(1)
        .into();
    column([states, filled, outlined, group])
}

fn card() -> Element {
    let cpu = Card::new()
        .title("CPU")
        .subtitle("4 cores")
        .variant(Variant::Primary)
        .child(Text::new("▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁"))
        .child(Text::new("42 %   load 1.20 0.98 0.80"))
        .footer(Text::new("updated 2 s ago"));
    let small = |title: &str, variant, border| {
        Col::new(4).child(
            Card::new()
                .title(title)
                .variant(variant)
                .border(border)
                .child(Text::new("the card body"))
                .child(Text::new("two lines of it")),
        )
    };
    let row = Row::new()
        .gutter(1, 0)
        .child(small("Success", Variant::Success, Border::Plain))
        .child(small("Warning", Variant::Warning, Border::Heavy))
        .child(small("Info", Variant::Info, Border::Double));
    column([cpu.into(), row.into()])
}

fn breadcrumb() -> Element {
    let path = ["~", "projects", "i3tui", "docs", "components"];
    let crumbs = |b: Breadcrumb, said: &str| {
        Row::new()
            .child(Col::new(9).child(b))
            .child(Col::new(3).child(muted(said)))
            .into()
    };
    let rows: Vec<Element> = vec![
        crumbs(Breadcrumb::new(path).separator(" › "), "all of it"),
        crumbs(
            Breadcrumb::new(path).separator(" › ").max_items(4),
            ".max_items(4)",
        ),
        crumbs(
            Breadcrumb::new(path).separator(" › ").max_items(2),
            ".max_items(2)",
        ),
        crumbs(
            Breadcrumb::new(path)
                .separator(" › ")
                .variant(Variant::Success),
            "Success",
        ),
        crumbs(
            Breadcrumb::new(path)
                .separator(" › ")
                .variant(Variant::Danger),
            "Danger",
        ),
    ];
    stack(rows)
}

fn pagination() -> Element {
    let pages = |p: Pagination, said: &str| {
        Row::new()
            .child(Col::new(6).child(p))
            .child(Col::new(6).child(muted(said)))
            .into()
    };
    stack([
        pages(Pagination::new(20).current(3).window(2), "Primary"),
        pages(Pagination::new(20).current(1).window(2), "first page"),
        pages(Pagination::new(20).current(20).window(2), "last page"),
        pages(
            Pagination::new(20)
                .current(3)
                .window(2)
                .variant(Variant::Success),
            "Success",
        ),
        pages(
            Pagination::new(20)
                .current(3)
                .window(2)
                .variant(Variant::Danger),
            "Danger",
        ),
    ])
}

fn placeholder() -> Element {
    let card = |title: &str, widths: &[u16]| {
        Card::new()
            .title(title)
            .child(Placeholder::lines(3).widths(widths))
            .into()
    };
    column([
        card("Processes", &[6, 12, 6]),
        card("Disks", &[12, 6, 4, 7]),
    ])
}

fn spinner() -> Element {
    let variants = VARIANTS
        .iter()
        .map(|(variant, name)| Spinner::new().label(*name).variant(*variant).into());
    let styles = [
        (SpinnerStyle::Braille, "Braille"),
        (SpinnerStyle::Line, "Line"),
        (SpinnerStyle::Dots, "Dots"),
    ]
    .into_iter()
    .map(|(style, name)| {
        Spinner::new()
            .label(name)
            .style(style)
            .variant(Variant::Primary)
            .into()
    });
    Row::new()
        .gutter(4, 0)
        .child(Col::new(6).child(stack(variants)))
        .child(Col::new(6).child(stack(styles)))
        .into()
}

fn progress() -> Element {
    column([
        Progress::new(0.64)
            .label("Downloading")
            .detail("12.8 / 20.0 MB")
            .variant(Variant::Primary)
            .into(),
        Progress::indeterminate()
            .label("Indexing")
            .detail("no total yet")
            .variant(Variant::Primary)
            .into(),
        Progress::new(1.0)
            .label("Success")
            .detail("done")
            .variant(Variant::Success)
            .into(),
        Progress::new(0.85)
            .label("Warning")
            .detail("disk nearly full")
            .variant(Variant::Warning)
            .into(),
        Progress::new(0.3)
            .label("Danger")
            .detail("2 failed")
            .variant(Variant::Danger)
            .into(),
        Progress::new(0.0)
            .label("Disk")
            .detail("120 / 200 GB")
            .stacked(&[(0.42, Variant::Primary), (0.18, Variant::Info)])
            .into(),
    ])
}

/// Presses `key` and draws a frame.
fn press(kernel: &mut Kernel, view: ViewId, buffer: &mut Buffer, key: KeyCode) {
    kernel.event(view, Event::Key(KeyEvent::new(key, Mods::NONE)));
    kernel.frame(view, buffer);
}

/// Draws frames until `buffer` shows each of `words`, for a feed read on
/// another thread to land.
fn frame_until(kernel: &mut Kernel, view: ViewId, buffer: &mut Buffer, words: &[&str]) {
    for _ in 0..1_000_000 {
        kernel.frame(view, buffer);
        let text: String = buffer.content.iter().map(Cell::symbol).collect();
        if words.iter().all(|word| text.contains(word)) {
            return;
        }
        std::thread::yield_now();
    }
}

/// The news List from the `list-news` example, focused with its header,
/// and under it the same List with a row's fields open as a level.
///
/// The snapshot lands first and the List takes the focus, then a new
/// article and a sentiment tick come in. The clock then moves 2 s on:
/// past the flashes, so the cursor's ground shows, and inside the 4 s
/// the `new` tag shows for.
fn list() -> Buffer {
    let theme = Theme::default();
    let shot = |height, keys: &[KeyCode]| {
        let first = lines(&[news::schema(), news::snapshot(), news::alert()]);
        let then = lines(&[
            json!({"upsert": [news::article(
                "n7", "Port strike talks resume", "Reuters", "2026-12-19T09:30:00Z",
                0.31, &["ZIM"], ("Elif Demir", "Istanbul"), "Just in.",
                "https://reuters.com/p/8851",
            )]}),
            json!({"upsert": [{"key": "n3", "sentiment": 0.91}]}),
        ]);
        let (go, wait) = mpsc::channel();
        let list = List::feed(Feed::json_lines(Later {
            now: Cursor::new(first),
            then: Cursor::new(then),
            wait: Some(wait),
        }));
        let buffer = run_with(Layers::new(list).into(), &theme, 64, height, |k, v, b| {
            frame_until(k, v, b, &["Regulator"]);
            press(k, v, b, KeyCode::Tab);
            let _ = go.send(());
            frame_until(k, v, b, &["Port strike", "▲"]);
            for key in keys {
                press(k, v, b, *key);
            }
            k.advance(Duration::from_secs(2));
            k.frame(v, b);
        });
        trim(&buffer, &theme)
    };
    // The cursor moves off the alert, so both show.
    let focused = shot(10, &[KeyCode::Char('j')]);
    // Taller, so the level shows most of the row's fields.
    let open = shot(13, &[KeyCode::Enter]);
    let width = focused.area.width.max(open.area.width);
    let mut out = filled(
        width,
        focused.area.height + open.area.height + 1,
        ground(&theme),
    );
    paste(&mut out, &focused, 0, 0);
    paste(&mut out, &open, 0, focused.area.height + 1);
    out
}

/// `values` as JSON lines.
fn lines(values: &[serde_json::Value]) -> Vec<u8> {
    let mut text = String::new();
    for value in values {
        text.push_str(&value.to_string());
        text.push('\n');
    }
    text.into_bytes()
}

/// A feed that sends its first lines at once and the rest only once
/// told to, so the two land in frames of their own every time.
struct Later {
    now: Cursor<Vec<u8>>,
    then: Cursor<Vec<u8>>,
    wait: Option<mpsc::Receiver<()>>,
}

impl Read for Later {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.now.read(buf)?;
        if read > 0 {
            return Ok(read);
        }
        if let Some(wait) = self.wait.take() {
            let _ = wait.recv();
        }
        self.then.read(buf)
    }
}

/// Each built-in theme's card, four across and two down, on the docs'
/// dark ground.
fn themes() -> Buffer {
    const W: u16 = 36;
    const GAP: u16 = 2;
    let cards: Vec<Buffer> = THEMES
        .iter()
        .filter_map(|name| Theme::named(name))
        .map(|theme| {
            let card = Card::new()
                .title(theme.name())
                .variant(Variant::Primary)
                .padding(1, 0)
                .child(line([
                    Button::new("Save").variant(Variant::Primary).into(),
                    Button::new("Retry").variant(Variant::Warning).into(),
                    Button::new("Delete").variant(Variant::Danger).into(),
                ]))
                .child(line([
                    Text::new("Inbox").into(),
                    Badge::count(12).variant(Variant::Info).into(),
                    Badge::count(3).variant(Variant::Danger).into(),
                    Badge::new("ok").variant(Variant::Success).into(),
                ]))
                .child(Progress::new(0.64).label("Build").variant(Variant::Primary));
            let page = Container::new().padding(1).child(card);
            run(page.into(), &theme, W, 5, 0)
        })
        .collect();
    let rows = u16::try_from(cards.len().div_ceil(4)).unwrap_or(2);
    let height = cards.first().map_or(5, |c| c.area.height);
    let mut out = filled(
        4 * W + 3 * GAP,
        rows * height + rows - 1,
        Color::Rgb(0x0b, 0x0f, 0x14),
    );
    for (i, card) in cards.iter().enumerate() {
        let i = u16::try_from(i).unwrap_or(0);
        paste(&mut out, card, (i % 4) * (W + GAP), (i / 4) * (height + 1));
    }
    out
}

/// The same row of columns at xs and at md, one over the other.
fn grid() -> Buffer {
    let theme = Theme::default();
    let tree = |label: String| -> Element {
        let cell = |title: &str| Card::new().title(title).child(muted("a card"));
        let row = Row::new()
            .gutter(1, 0)
            .child(Col::new(6).md(3).child(cell("col 6, md 3")))
            .child(Col::new(6).md(3).child(cell("col 6, md 3")))
            .child(Col::new(6).md(3).child(cell("col 6, md 3")))
            .child(Col::new(6).md(3).child(cell("col 6, md 3")))
            .child(Col::new(12).md(8).child(cell("col 12, md 8")))
            .child(Col::new(12).md(4).child(cell("col 12, md 4")));
        Container::new()
            .padding(0)
            .child(Text::new(label))
            .child(row)
            .into()
    };
    let xs = run(tree("xs, 48 cells wide".to_owned()), &theme, 48, 30, 0);
    let md = run(tree("md, 104 cells wide".to_owned()), &theme, 104, 30, 0);
    let xs = trim(&xs, &theme);
    let md = trim(&md, &theme);
    let width = xs.area.width.max(md.area.width);
    let mut out = filled(width, xs.area.height + md.area.height + 1, ground(&theme));
    paste(&mut out, &md, 0, 0);
    paste(&mut out, &xs, 0, md.area.height + 1);
    out
}
