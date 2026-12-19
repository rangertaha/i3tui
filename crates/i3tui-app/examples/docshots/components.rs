//! The pictures of the kernel components: one per component as its docs
//! page shows it, the eight built-in themes side by side, and the grid
//! at two breakpoints. Each is a tree run in a kernel of its own and
//! drawn into a buffer, with no terminal and the clock stood still.

use std::io::{Cursor, Read};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use i3tui_components::{
    Accordion, Alert, Answer, Badge, Border, Breadcrumb, Button, ButtonGroup, Card, Check, Column,
    Date, DatePicker, Dir, Edge, Feed, Form, Input, InputKind, Layers, List, Look, Modal,
    ModalSize, Nav, Navbar, Offcanvas, Pagination, Placeholder, Progress, Radio, Range, Select,
    Spinner, SpinnerStyle, Step, Stepper, Switch, TabStyle, Table, Tabs, TagInput, Textarea, Toast,
    Toasts, Tooltip, UseForm, WithTooltip, use_toasts, validate,
};
use i3tui_kernel::{
    Cx, Element, Event, Kernel, KeyCode, KeyEvent, Mods, Provider, Text, ViewId, Viewport,
    component,
};
use i3tui_layout::{Breakpoint, Col, Container, Row};
use i3tui_theme::{Role, THEMES, Theme, Tone, Variant};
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
    let mut all = vec![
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
            name: "themes",
            title: "The eight built-in themes, a small card in each",
            buffer: themes(),
        },
        Picture {
            name: "grid",
            title: "The grid at xs and at md",
            buffer: grid(),
        },
    ];
    all.extend(live());
    all.extend(navigation());
    all.extend(forms());
    all
}

/// The live rows: the List and the Table.
fn live() -> Vec<Picture> {
    vec![
        Picture {
            name: "component-list",
            title: "List: a live news feed focused, then a row's fields open",
            buffer: list(),
        },
        Picture {
            name: "component-table",
            title: "Table: live quotes, prices ticking, a highlighted row and the cursor",
            buffer: table(),
        },
    ]
}

/// The second wave: navigation, and what floats over the page.
fn navigation() -> Vec<Picture> {
    let theme = Theme::default();
    let one = |name, title, root: Element, width, height| Picture {
        name,
        title,
        buffer: trim(&run(root, &theme, width, height, 0), &theme),
    };
    vec![
        one(
            "component-nav-tabs",
            "Nav and tabs: tabs with the first selected, then pills",
            nav_tabs(),
            64,
            14,
        ),
        one(
            "component-navbar",
            "Navbar: a brand, links with one active, and text at the end",
            navbar(),
            76,
            8,
        ),
        one(
            "component-accordion",
            "Accordion: settings with one section open",
            accordion(),
            48,
            9,
        ),
        shot(
            "component-modal",
            "Modal: a confirm over the files behind it",
            modal(),
            72,
            16,
            Script::default(),
        ),
        shot(
            "component-offcanvas",
            "Offcanvas: conversations slid in from the left",
            offcanvas(),
            64,
            9,
            Script::default(),
        ),
        shot(
            "component-toast",
            "Toast: two notices stacked in the bottom right corner",
            toasts(),
            72,
            12,
            Script::default(),
        ),
        shot(
            "component-tooltip",
            "Tooltip: a hint under the focused Delete button",
            tooltip(),
            72,
            8,
            Script::keys(&[KeyCode::Tab, KeyCode::Tab, KeyCode::Tab]).wait(1),
        ),
    ]
}

/// The third wave, the forms.
fn forms() -> Vec<Picture> {
    vec![
        shot(
            "component-input",
            "Input: an email being typed, and a port with an error",
            input(),
            60,
            14,
            Script::keys(&[KeyCode::Tab, KeyCode::Tab, KeyCode::Tab]),
        ),
        shot(
            "component-textarea",
            "Textarea: a message being written",
            textarea(),
            60,
            10,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-select",
            "Select: a theme picker open, its list filtered",
            select(),
            60,
            14,
            Script::keys(&[KeyCode::Tab, KeyCode::Char('b'), KeyCode::Char('o')]),
        ),
        shot(
            "component-check",
            "Check, radio and switch: settings, one of three, and on or off",
            check(),
            48,
            10,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-range",
            "Range: a value on a track, focused, and two variants",
            range(),
            60,
            10,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-date-picker",
            "Date picker: a day on a month, and a range of days",
            date_picker(),
            64,
            14,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-tag-input",
            "Tag input: tags as chips, and suggestions for what's typed",
            tag_input(),
            60,
            12,
            Script::keys(&[KeyCode::Tab, KeyCode::Char('n'), KeyCode::Char('e')]),
        ),
        shot(
            "component-form",
            "Form: labels beside the fields, and a needed one left empty",
            component(form, ()),
            100,
            15,
            Script::keys(&[KeyCode::Tab, KeyCode::Tab]),
        ),
        shot(
            "component-stepper",
            "Stepper: the second of three steps",
            component(stepper, ()),
            100,
            10,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-validation",
            "Validation: an email that fails its check, and a port that passes",
            component(validation, ()),
            60,
            14,
            Script::keys(&[KeyCode::Tab, KeyCode::Tab, KeyCode::Tab]),
        ),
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

/// A live quotes Table, focused, sorted by the day's change. Five prices
/// just ticked and flash, TSLA is highlighted for its fall with an alert
/// on it, and the cursor's on the second row. The clock stands still, so
/// the flashes are caught at their start.
fn table() -> Buffer {
    let theme = Theme::default();
    let quote = |key: &str, name: &str, bid: f64, chg: f64, volume: u64| {
        json!({
            "key": key, "symbol": key, "name": name, "bid": bid,
            "ask": ((bid + 0.02) * 100.0).round() / 100.0,
            "last": ((bid + 0.01) * 100.0).round() / 100.0,
            "chg": chg, "volume": volume,
        })
    };
    let mut tsla = quote("TSLA", "Tesla", 237.64, -3.23, 15680);
    tsla["highlight"] = json!("warn");
    let first = lines(&[
        json!({"title": "Quotes", "rows": [
            quote("AAPL", "Apple", 188.80, -0.91, 37217),
            quote("MSFT", "Microsoft", 411.12, 0.29, 16304),
            quote("NVDA", "Nvidia", 120.58, 0.27, 13824),
            quote("AMZN", "Amazon", 179.37, -0.48, 7067),
            tsla,
            quote("NFLX", "Netflix", 599.70, 1.67, 21288),
            quote("IBM", "IBM", 186.63, 0.67, 8432),
        ]}),
        json!({"alert": {"level": "warn", "text": "TSLA down 3%", "row": "TSLA"}}),
    ]);
    let then = lines(&[json!({"upsert": [
        quote("AAPL", "Apple", 188.76, -0.91, 37217),
        quote("MSFT", "Microsoft", 411.16, 0.29, 16304),
        quote("NVDA", "Nvidia", 120.62, 0.27, 13824),
        quote("AMZN", "Amazon", 179.33, -0.48, 7067),
        quote("NFLX", "Netflix", 599.81, 1.67, 21288),
    ]})]);
    let (go, wait) = mpsc::channel();
    let table = Table::new([
        Column::new("Symbol").width(6),
        Column::new("Name").fill().priority(2),
        Column::number("Bid").trend(true).tone(Tone::Buy),
        Column::number("Ask").trend(true).tone(Tone::Sell),
        Column::number("Last").trend(true),
        Column::number("Chg %").key("chg").sign(true),
        Column::number("Volume").priority(3),
    ])
    .with_feed(Feed::json_lines(Later {
        now: Cursor::new(first),
        then: Cursor::new(then),
        wait: Some(wait),
    }))
    .sorted_by("chg", Dir::Desc);
    let buffer = run_with(Layers::new(table).into(), &theme, 72, 11, |k, v, b| {
        frame_until(k, v, b, &["NFLX"]);
        press(k, v, b, KeyCode::Tab);
        let _ = go.send(());
        frame_until(k, v, b, &["▲", "▼"]);
        press(k, v, b, KeyCode::Char('j'));
    });
    trim(&buffer, &theme)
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

/// What's done to a picture after its first frame: keys pressed in
/// order, then the clock moved on by whole seconds.
#[derive(Default)]
struct Script {
    keys: Vec<KeyCode>,
    wait: u64,
}

impl Script {
    fn keys(keys: &[KeyCode]) -> Self {
        Self {
            keys: keys.to_vec(),
            wait: 0,
        }
    }

    fn wait(mut self, seconds: u64) -> Self {
        self.wait = seconds;
        self
    }
}

/// `root` in the default theme with `script` run on it, trimmed.
fn shot(
    name: &'static str,
    title: &'static str,
    root: Element,
    width: u16,
    height: u16,
    script: Script,
) -> Picture {
    let theme = Theme::default();
    let root = Layers::new(Toasts::new(root));
    let buffer = run_with(
        root.into(),
        &theme,
        width,
        height,
        |kernel, view, buffer| {
            for key in script.keys {
                press(kernel, view, buffer, key);
            }
            if script.wait > 0 {
                kernel.advance(Duration::from_secs(script.wait));
                kernel.frame(view, buffer);
            }
        },
    );
    Picture {
        name,
        title,
        buffer: trim(&buffer, &theme),
    }
}

/// A day in November 2026. The picker marks today by the local clock,
/// so the pictures show a month that's gone and come out the same.
fn day(d: u32) -> Date {
    Date::from_ymd_opt(2026, 11, d).unwrap_or_default()
}

fn nav_tabs() -> Element {
    let tabs = Tabs::new()
        .tab(
            "Status",
            stack([
                Text::new("M  src/main.rs").into(),
                Text::new("M  src/lib.rs").into(),
                Text::new("?? docs/new.md").into(),
            ]),
        )
        .tab("Branches", Text::new("* main"))
        .tab("Log", Text::new("a1b2c3 Fix the scroll"))
        .tab("Stash", Text::new("stash@{0}"))
        .selected(0);
    let pills = Nav::new(["Status", "Branches", "Log", "Stash"])
        .style(TabStyle::Pills)
        .selected(1);
    column([Card::new().title("repo").child(tabs).into(), pills.into()])
}

fn navbar() -> Element {
    let bar = Navbar::new()
        .brand("sysmon")
        .link("Overview", true, || {})
        .link("Processes", false, || {})
        .link("Disks", false, || {})
        .link("Network", false, || {})
        .end(muted("⟳ 2s  ? help"))
        .collapse_below(Breakpoint::Sm);
    let body = Card::new()
        .title("Overview")
        .child(Text::new("CPU   42 %   load 1.20 0.98 0.80"))
        .child(Text::new("Mem   6.1 / 16 GB"));
    stack([bar.into(), body.into()])
}

fn accordion() -> Element {
    let pairs = |rows: &[(&str, &str)]| {
        stack(
            rows.iter()
                .map(|(k, v)| Text::new(format!("{k:<11}{v}")).into()),
        )
    };
    Accordion::new()
        .item("General", pairs(&[("Language", "en")]))
        .item(
            "Appearance",
            pairs(&[("Theme", "tron"), ("Borders", "plain"), ("Mouse", "on")]),
        )
        .item("Keys", pairs(&[("Leader", "Space")]))
        .item("About", pairs(&[("i3tui", "0.1")]))
        .open(1)
        .into()
}

/// A card of files, for an overlay to sit over.
fn files(title: &str) -> Element {
    Card::new()
        .title(title)
        .child(Text::new("src/main.rs        4.2 KB   today"))
        .child(Text::new("src/lib.rs         1.1 KB   today"))
        .child(Text::new("notes.txt          640 B    yesterday"))
        .child(Text::new("build.log          88 KB    yesterday"))
        .child(Text::new("old/               3 files  last week"))
        .child(Text::new("README.md          2.0 KB   last week"))
        .child(Text::new("Cargo.toml         512 B    last week"))
        .child(Text::new("Cargo.lock         61 KB    last week"))
        .child(Text::new("LICENSE            35 KB    last month"))
        .child(Text::new(".gitignore         24 B     last month"))
        .into()
}

fn modal() -> Element {
    stack([
        files("files"),
        Modal::new("They'll go to the trash. You can get them back from there.")
            .title("Delete 3 files?")
            .variant(Variant::Danger)
            .button("Cancel", Answer::No)
            .button_primary("Delete", Answer::Yes)
            .size(ModalSize::Narrow)
            .open(true)
            .into(),
    ])
}

fn offcanvas() -> Element {
    let chat = Card::new()
        .title("general")
        .child(Text::new("09:01  alice   hi all, the build is green again"))
        .child(Text::new(
            "09:02  bob     morning, nice work on the scroll fix",
        ))
        .child(Text::new("09:04  carol   shipping it after lunch then"))
        .child(Text::new("09:05  bob     I'll write the release notes"))
        .child(Text::new("09:07  dave    thanks all, I'll tag it"))
        .child(Text::new("09:12  alice   see you at the standup"))
        .child(Text::new("09:13  carol   bring coffee"));
    let rooms = stack([
        Text::new("general").into(),
        Text::new("random").into(),
        Text::new("releases").into(),
        muted("3 more"),
    ]);
    stack([
        chat.into(),
        Offcanvas::new(rooms)
            .title("Conversations")
            .edge(Edge::Left)
            .width(24)
            .open(true)
            .into(),
    ])
}

/// A page that pushes two toasts once.
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]
fn pushed(cx: &mut Cx, _: &()) -> Element {
    let toasts = use_toasts(cx);
    cx.use_effect((), move |()| {
        toasts.push(Toast::new("Pushed main to origin").variant(Variant::Success));
        toasts.push(
            Toast::new("2 files had conflicts")
                .variant(Variant::Warning)
                .sticky(true),
        );
    });
    files("files")
}

fn toasts() -> Element {
    component(pushed, ())
}

fn tooltip() -> Element {
    let buttons = line([
        Button::new("Save").variant(Variant::Primary).into(),
        Button::new("Cancel").into(),
        Button::new("Delete").variant(Variant::Danger).tooltip(
            Tooltip::new("Move 3 files to the trash")
                .hint("Press u to undo it")
                .shortcut("Del"),
        ),
    ]);
    Card::new()
        .title("toolbar")
        .child(Text::new("3 files selected"))
        .child(buttons)
        .child(Text::new(""))
        .child(Text::new(""))
        .child(Text::new(""))
        .child(Text::new("src/main.rs   src/lib.rs   notes.txt"))
        .into()
}

fn input() -> Element {
    column([
        Input::new("ada@example.com")
            .label("Email")
            .placeholder("you@example.com")
            .help("We'll never show it to anyone.")
            .into(),
        Input::new("54x2")
            .label("Port")
            .kind(InputKind::Number)
            .validate(validate::range(1..=65535))
            .into(),
    ])
}

fn textarea() -> Element {
    Textarea::new("Hi all,\nthe build is green again.")
        .label("Message")
        .rows(4)
        .vim(false)
        .into()
}

fn select() -> Element {
    column([
        Select::new(["tron", "bootstrap-dark", "bootstrap-light", "amber", "mono"])
            .label("Theme")
            .selected(0)
            .into(),
        Select::new(["plain", "rounded", "heavy", "double"])
            .label("Borders")
            .selected(0)
            .into(),
        Select::new(["en", "de", "fr", "tr"])
            .label("Language")
            .selected(0)
            .into(),
    ])
}

fn check() -> Element {
    stack([
        Check::new("Mouse on", true).into(),
        Check::new("Vim keys in lists", false).into(),
        Radio::new(["Tabs", "Stacked", "Split"])
            .selected(1)
            .inline(true)
            .into(),
        Switch::new("Reduced motion", false).into(),
        Switch::new("Sounds", true).into(),
    ])
}

fn range() -> Element {
    column([
        Range::new(0.5..=10.0)
            .value(2.0)
            .step(0.5)
            .label("Refresh every")
            .unit("s")
            .into(),
        Range::new(0.0..=100.0)
            .value(70.0)
            .label("Volume")
            .unit("%")
            .variant(Variant::Success)
            .into(),
        Range::new(0.0..=100.0)
            .value(90.0)
            .label("Disk alert")
            .unit("%")
            .variant(Variant::Warning)
            .into(),
    ])
}

fn date_picker() -> Element {
    Row::new()
        .gutter(2, 0)
        .child(Col::auto().child(DatePicker::new(day(19)).label("Due")))
        .child(Col::auto().child(DatePicker::range(day(9), day(13)).label("Away")))
        .into()
}

fn tag_input() -> Element {
    TagInput::new(["bug", "ui", "docs"].map(String::from))
        .label("Labels")
        .complete(|typed: &str| {
            [
                ("new", 41),
                ("needs-review", 12),
                ("network", 3),
                ("docs", 9),
            ]
            .into_iter()
            .filter(|(name, _)| name.starts_with(typed))
            .map(|(name, n)| i3tui_components::Suggestion::new(name).count(n))
            .collect::<Vec<_>>()
        })
        .max(5)
        .into()
}

#[derive(Clone, Default, PartialEq)]
struct Server {
    name: String,
    port: u16,
    region: String,
    backups: bool,
    host: String,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]
fn form(cx: &mut Cx, _: &()) -> Element {
    let form = cx.use_form(Server {
        port: 5432,
        region: "eu-west-1".into(),
        backups: true,
        ..Server::default()
    });
    Form::new(&form)
        .title("New server")
        .field(
            "Name",
            Input::bind(form.field(|s| &mut s.name)).required(true),
        )
        .field(
            "Port",
            Input::bind(form.field(|s| &mut s.port))
                .kind(InputKind::Number)
                .width(10),
        )
        .field(
            "Region",
            Select::bind(
                form.field(|s| &mut s.region),
                ["eu-west-1", "us-east-2", "ap-south-1"],
            ),
        )
        .field_bare(Check::bind(
            form.field(|s| &mut s.backups),
            "Back up every night",
        ))
        .submit("Create")
        .cancel("Cancel")
        .into()
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]
fn stepper(cx: &mut Cx, _: &()) -> Element {
    let form = cx.use_form(Server {
        name: "ada".into(),
        host: "build-01.example.com".into(),
        port: 5432,
        ..Server::default()
    });
    let network = Row::new()
        .gutter(1, 0)
        .child(
            Col::new(7).child(
                Input::bind(form.field(|s| &mut s.host))
                    .label("Host")
                    .help("The name the server answers to."),
            ),
        )
        .child(
            Col::new(5).child(
                Input::bind(form.field(|s| &mut s.port))
                    .label("Port")
                    .kind(InputKind::Number),
            ),
        );
    Stepper::new()
        .title("new server")
        .step(
            Step::new("Account").content(Input::bind(form.field(|s| &mut s.name)).label("Account")),
        )
        .step(Step::new("Network").content(network))
        .step(Step::new("Review").content(Text::new("Check it and create it.")))
        .current(1)
        .finish("Create")
        .into()
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]
fn validation(cx: &mut Cx, _: &()) -> Element {
    let form = cx.use_form(Server {
        host: "ada@example".into(),
        port: 5432,
        ..Server::default()
    });
    column([
        Input::bind(form.field(|s| &mut s.host))
            .label("Email")
            .required(true)
            .validate(|s: &str| {
                if s.contains('@') && s.contains('.') {
                    Ok(())
                } else {
                    Err("That doesn't look like an email address.".into())
                }
            })
            .into(),
        Input::bind(form.field(|s| &mut s.port))
            .label("Port")
            .kind(InputKind::Number)
            .width(12)
            .validate(validate::range(1..=65535))
            .into(),
    ])
}
