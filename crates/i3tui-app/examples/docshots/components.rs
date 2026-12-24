//! The pictures of the kernel components: one per component as its docs
//! page shows it, the eight built-in themes side by side, and the grid
//! at two breakpoints. Each is a tree run in a kernel of its own and
//! drawn into a buffer, with no terminal and the clock stood still.

use std::io::{Cursor, Read};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use i3tui_components::{
    Accordion, Alert, Answer, Autocomplete, Badge, Border, Breadcrumb, Button, ButtonGroup,
    Calendar, Candles, Card, Chart, Check, Collapse, Column, DataTable, Date, DatePicker, Dialog,
    DialogSize, Diff, Dir, Divider, Drawer, Edge, Editor, Entry, Feed, FileBrowser, FileViewer,
    Footer, Form, Graph, Heatmap, History, Input, InputKind, Inspector, Kanban, Kbd, Kind, Ladder,
    Layers, Link, List, LogView, Look, Markdown, Menu, MenuBar, MenuItem, Modal, Nav, Navbar,
    Offcanvas, Ohlc, OrderTicket, Pagination, Placeholder, Progress, Qr, Radio, Range, Segment,
    Select, Series, Span, Sparks, Spinner, SpinnerStyle, StatusLine, Step, Stepper, StreamTable,
    Switch, TabStyle, Tabs, TagInput, Terminal, Textarea, TickerTape, Timeline, Timer, Tint, Toast,
    Toasts, Tooltip, Tree, Treemap, UseForm, WithTooltip, use_toasts, validate,
};
use i3tui_kernel::{
    Cx, Element, Event, Kernel, KeyCode, KeyEvent, Mods, Provider, Text, ViewId, Viewport,
    component,
};
use i3tui_layout::{Breakpoint, Col, Container, Row};
use i3tui_num::Finite;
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
    all.extend(charts());
    all.extend(navigation().into_iter().chain(menus()));
    all.extend(lines_and_links().into_iter().chain(window_manager()));
    all.extend(forms().into_iter().chain(more_forms()));
    all.extend(files_and_text());
    all.extend(work_and_tools());
    all.extend(units());
    all.extend(gaps());
    all
}

/// What the old widgets had that the components now do: a gauge and an
/// image.
fn gaps() -> Vec<Picture> {
    let theme = Theme::default();
    let one = |name, title, root: Element, width, height| Picture {
        name,
        title,
        buffer: trim(&run(root, &theme, width, height, 0), &theme),
    };
    vec![
        one(
            "component-progress-gauge",
            "Progress as gauges: a disk, memory past its warning, a low battery, and one on two lines",
            gauges(),
            56,
            10,
        ),
        one(
            "component-image",
            "Image: a sunset drawn in half blocks, its sides in proportion",
            image(),
            44,
            12,
        ),
    ]
}

/// The charts and data components, each focused where it takes keys.
fn charts() -> Vec<Picture> {
    vec![
        shot(
            "component-chart",
            "Chart: requests a second for two services over twenty minutes",
            chart(),
            64,
            13,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-sparks",
            "Sparks: a host's cpu, memory and network, and the six variants",
            sparks(),
            60,
            14,
            Script::default(),
        ),
        shot(
            "component-candles",
            "Candles: a minute's open, high, low and close, with volume",
            candles(),
            64,
            12,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-timeline",
            "Timeline: a pipeline's steps, a span each, and the line for now",
            timeline(),
            72,
            9,
            Script::keys(&[KeyCode::Tab, KeyCode::Char('j')]),
        ),
        shot(
            "component-heatmap",
            "Heatmap: a year of commits, a week to a column",
            heatmap(),
            76,
            12,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-treemap",
            "Treemap: a market by sector, sized by cap, coloured by the day's change",
            treemap(),
            72,
            22,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-ticker-tape",
            "Ticker tape: quotes, and headlines under them",
            ticker_tape(),
            72,
            3,
            Script::default(),
        ),
    ]
}

/// A day's minute candles from noon: a walk that rises, falls and comes
/// back, with volume heavier on the moves.
fn candles() -> Element {
    let mut price = 104.0_f64;
    let bars: Vec<Ohlc> = (0..60)
        .map(|i| {
            let x = f64::from(u32::try_from(i).unwrap_or(0));
            let step = (x / 3.0).sin() * 1.6 + (x / 7.0).cos() * 0.9;
            let open = price;
            let close = (open + step).clamp(96.5, 111.5);
            let high = open.max(close) + 0.4 + (x / 2.0).sin().abs() * 0.8;
            let low = open.min(close) - 0.3 - (x / 5.0).cos().abs() * 0.7;
            price = close;
            Ohlc::new(at_minute(i64::from(i)), open, high, low, close)
                .volume(1000.0 + step.abs() * 900.0)
        })
        .collect();
    Candles::new(bars).volume(true).title("ETH 1m").into()
}

fn timeline() -> Element {
    let step = |name: &str, from: i64, to: i64, note: &str, variant: Variant| {
        Span::new(name, at_minute(from), at_minute(to))
            .note(note)
            .variant(variant)
    };
    Timeline::new([
        step("build", 0, 5, "passed", Variant::Success),
        step("scan", 1, 3, "info", Variant::Info),
        step("lint", 2, 4, "slow", Variant::Warning),
        step("docs", 3, 7, "queued", Variant::Secondary),
        step("test", 5, 11, "failed", Variant::Danger),
        Span::at("deploy", at_minute(11))
            .note("skipped")
            .variant(Variant::Primary),
    ])
    .title("Pipeline #418")
    .window(at_minute(0), at_minute(15))
    .now_at(at_minute(13))
    .into()
}

fn heatmap() -> Element {
    let end = Date::from_ymd_opt(2026, 11, 27).unwrap_or_default();
    let days = (0..365u32).map(|back| {
        let day = end - chrono::Days::new(u64::from(back));
        let weekday = u64::from(chrono::Datelike::weekday(&day).num_days_from_monday());
        let wave = u64::from(back * 7 % 23) + u64::from(back % 5) * 3;
        let count = if weekday >= 5 { wave / 6 } else { wave };
        (day, count)
    });
    Heatmap::days(days)
        .title("activity")
        .unit("commits")
        .to(end)
        .into()
}

/// A stock as the treemap reads it.
struct Stock {
    ticker: &'static str,
    name: &'static str,
    sector: &'static str,
    cap: f64,
    change: f64,
}

fn treemap() -> Element {
    let stock = |ticker, name, sector, cap: f64, change| Stock {
        ticker,
        name,
        sector,
        cap: cap * 1e9,
        change,
    };
    Treemap::new([
        stock("MSFT", "Microsoft", "Technology", 3100.0, 0.29),
        stock("AAPL", "Apple", "Technology", 3000.0, -0.91),
        stock("NVDA", "Nvidia", "Technology", 2900.0, 0.27),
        stock("AVGO", "Broadcom", "Technology", 800.0, 1.4),
        stock("ORCL", "Oracle", "Technology", 400.0, 2.2),
        stock("CRM", "Salesforce", "Technology", 260.0, -0.4),
        stock("GOOGL", "Alphabet", "Communication", 2100.0, 0.85),
        stock("META", "Meta", "Communication", 1500.0, 1.9),
        stock("NFLX", "Netflix", "Communication", 260.0, 1.67),
        stock("AMZN", "Amazon", "Consumer", 1900.0, -0.48),
        stock("TSLA", "Tesla", "Consumer", 800.0, -3.2),
        stock("HD", "Home Depot", "Consumer", 350.0, 0.6),
        stock("JPM", "JPMorgan", "Financials", 600.0, -0.74),
        stock("V", "Visa", "Financials", 550.0, 0.42),
        stock("MA", "Mastercard", "Financials", 450.0, 0.1),
        stock("LLY", "Eli Lilly", "Health", 700.0, 2.6),
        stock("UNH", "UnitedHealth", "Health", 480.0, -2.9),
        stock("JNJ", "Johnson & Johnson", "Health", 380.0, -0.2),
    ])
    .label(|s| s.ticker.to_owned())
    .name(|s| s.name.to_owned())
    .group(|s| s.sector.to_owned())
    .weight(|s| s.cap)
    .change(|s| s.change)
    .title("market")
    .into()
}

fn ticker_tape() -> Element {
    let quote = |key: &str, name: &str, last: f64, change: f64| json!({"key": key, "name": name, "last": last, "change": change});
    let quotes = Feed::rows([
        quote("NVDA", "Nvidia", 120.63, 0.27),
        quote("MSFT", "Microsoft", 411.18, 0.29),
        quote("AAPL", "Apple", 188.77, -0.91),
        quote("AMZN", "Amazon", 179.34, -0.48),
        quote("TSLA", "Tesla", 237.65, -3.23),
    ]);
    let headlines = Feed::rows([
        json!({"key": "h1", "time": "09:41", "tag": "NVDA", "change": 0.27,
               "text": "Nvidia lifts its outlook on data centre demand"}),
        json!({"key": "h2", "time": "09:37", "tag": "MACRO",
               "text": "Fed holds rates and signals one cut this year"}),
        json!({"key": "h3", "time": "09:30", "tag": "TSLA", "change": -3.23,
               "text": "Tesla deliveries miss as prices fall"}),
    ]);
    column([
        TickerTape::quotes(quotes).into(),
        TickerTape::headlines(headlines).into(),
    ])
}

/// A minute past noon on a day in December 2026.
fn at_minute(minute: i64) -> chrono::NaiveDateTime {
    let noon = chrono::NaiveDate::from_ymd_opt(2026, 12, 19)
        .and_then(|d| d.and_hms_opt(12, 0, 0))
        .unwrap_or_default();
    noon + chrono::TimeDelta::minutes(minute)
}

/// A wave of `n` values, `low` to `high`, `phase` along.
fn wave(n: usize, low: f64, high: f64, phase: f64) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let x = f64::from(u32::try_from(i).unwrap_or(0)) / 4.0 + phase;
            let shape = (x.sin() + (x * 0.37).cos() * 0.6 + 1.6) / 3.2;
            low + (high - low) * shape
        })
        .collect()
}

fn chart() -> Element {
    let points = |values: Vec<f64>| {
        values
            .into_iter()
            .enumerate()
            .map(|(i, v)| (at_minute(i64::try_from(i).unwrap_or(0)), v.round()))
            .collect::<Vec<_>>()
    };
    Chart::new()
        .series(Series::new("api", points(wave(24, 90.0, 400.0, 0.0))).variant(Variant::Primary))
        .series(Series::new("web", points(wave(24, 40.0, 220.0, 2.0))).variant(Variant::Info))
        .y_label("Requests / s")
        .into()
}

fn sparks() -> Element {
    let host = Card::new()
        .title("Host")
        .child(
            Sparks::new(wave(60, 2.0, 60.0, 0.0))
                .label("cpu")
                .last_value(true)
                .unit("%"),
        )
        .child(
            Sparks::new(wave(60, 20.0, 80.0, 1.5))
                .label("mem")
                .last_value(true)
                .unit("%"),
        )
        .child(
            Sparks::new(wave(60, 0.1, 2.0, 3.0))
                .label("net")
                .last_value(true)
                .unit("MB/s")
                .variant(Variant::Info),
        );
    let mut variants = Card::new().title("Variants");
    for (i, (variant, name)) in VARIANTS.iter().enumerate() {
        let phase = f64::from(u32::try_from(i).unwrap_or(0));
        variants = variants.child(
            Sparks::new(wave(40, 1.0, 99.0, phase))
                .label(format!("{:<9}", name.to_lowercase())) // ascii: a variant's name
                .last_value(true)
                .unit("%")
                .variant(*variant),
        );
    }
    column([host.into(), variants.into()])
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

/// What divides a page, ends it, and links out of it.
fn lines_and_links() -> Vec<Picture> {
    let theme = Theme::default();
    let one = |name, title, root: Element, width, height| Picture {
        name,
        title,
        buffer: trim(&run(root, &theme, width, height, 0), &theme),
    };
    vec![
        one(
            "component-transitions",
            "Transitions: a Collapse holding a settings card's advanced part, open",
            transitions(),
            44,
            8,
        ),
        one(
            "component-modal",
            "Modal: a card of your own floated over the files",
            modal(),
            72,
            16,
        ),
        one(
            "component-divider",
            "Divider: muted lines between sections, one with a title, a strong one",
            divider(),
            56,
            7,
        ),
        one(
            "component-footer",
            "Footer: a name and keys at the left, links in the middle, the version at the right",
            footer(),
            76,
            6,
        ),
        one(
            "component-link",
            "Link: underlined links in a line of text, the focused one lit",
            link(),
            56,
            4,
        ),
    ]
}

/// A made-up i3 for the window manager's pictures: two outputs'
/// workspaces as it loads, and answers to the tree and the mode.
struct FakeI3;

impl i3tui_runtime::Plugin for FakeI3 {
    fn load(&mut self, cx: &i3tui_runtime::PluginCx) -> Result<(), String> {
        let space = |name: &str, num: i64, output: &str, x: i64, on: [bool; 3]| {
            json!({"key": name, "name": name, "num": num, "output": output,
                   "focused": on[0], "visible": on[1], "urgent": on[2],
                   "rect": {"x": x, "y": 0}})
        };
        cx.emit(&json!({"topic": "workspaces", "rows": [
            space("1: term", 1, "eDP-1", 0, [true, true, false]),
            space("2: web", 2, "eDP-1", 0, [false, false, false]),
            space("3: chat", 3, "eDP-1", 0, [false, false, true]),
            space("4: mail", 4, "HDMI-1", 1920, [false, true, false]),
            space("5", 5, "HDMI-1", 1920, [false, false, false]),
        ]}));
        let window = |id: i64, name: &str, class: &str, focused: bool| {
            json!({"id": id, "type": "con", "name": name, "window": id,
                   "window_properties": {"class": class}, "focused": focused})
        };
        let tree = json!({"type": "root", "nodes": [
            {"type": "workspace", "name": "1: term", "nodes": [
                window(1, "~/src/i3tui: cargo test", "kitty", true),
                window(2, "htop", "kitty", false)]},
            {"type": "workspace", "name": "2: web", "nodes": [
                window(3, "i3: i3 User's Guide - Firefox", "firefox", false)]},
            {"type": "workspace", "name": "4: mail", "nodes": [
                window(4, "Inbox (3) - Thunderbird", "thunderbird", false)]},
        ]});
        let cx = cx.clone();
        std::thread::spawn(move || {
            let end = std::time::Instant::now() + Duration::from_secs(20);
            while std::time::Instant::now() < end {
                let Some(asked) = cx.next_event(Duration::from_millis(10)) else {
                    continue;
                };
                match asked["get"].as_str() {
                    Some("tree") => cx.emit(&json!({"topic": "tree", "reply": tree})),
                    Some("binding_state") => {
                        cx.emit(&json!({"topic": "binding_state", "reply": {"name": "resize"}}));
                    }
                    _ => {}
                }
            }
        });
        Ok(())
    }
}

/// What watches i3 or sway: its workspaces, its windows and its mode,
/// each fed by the made-up i3 above.
fn window_manager() -> Vec<Picture> {
    use i3tui_components::{Mode, Windows, Workspaces};
    let theme = Theme::default();
    let one = |name, title, root: Element, (width, height), words: &'static [&'static str]| {
        let rt = i3tui_runtime::Runtime::new();
        if rt.add_source("i3", "rust:i3").is_ok() {
            rt.plugin("i3", FakeI3);
            rt.launch();
        }
        let root = Provider::new(rt.clone()).child(root).into();
        let buffer = run_with(root, &theme, width, height, |kernel, view, buffer| {
            frame_until(kernel, view, buffer, words);
        });
        rt.stop_all();
        Picture {
            name,
            title,
            buffer: trim(&buffer, &theme),
        }
    };
    vec![
        one(
            "component-workspaces",
            "Workspaces: two outputs' workspaces, the focused one lit, an urgent one in red",
            Workspaces::new().into(),
            (64, 1),
            &["5", "live"],
        ),
        one(
            "component-windows",
            "Windows: i3's windows by workspace, the focused one marked",
            Windows::new().into(),
            (64, 6),
            &["Thunderbird", "live"],
        ),
        one(
            "component-mode",
            "Mode: i3's binding mode as a badge, beside its source's",
            Mode::new().into(),
            (24, 1),
            &["resize", "live"],
        ),
    ]
}

/// The second wave: navigation, and what floats over the page.
fn menus() -> Vec<Picture> {
    vec![
        shot(
            "component-menu",
            "Menu: a file menu, the cursor on Save, each item's key at the right",
            menu(),
            32,
            5,
            Script::default(),
        ),
        shot(
            "component-menu-bar",
            "Menu bar: the FILE menu open under its title, over the page",
            menu_bar(),
            48,
            6,
            Script::default(),
        ),
    ]
}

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
            "component-dialog",
            "Dialog: a confirm over the files behind it",
            dialog(),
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
            "component-data-table",
            "DataTable: hosts from a source, a page at a time, the cell you're on",
            data_table(),
            64,
            10,
            Script::keys(&[KeyCode::Down, KeyCode::Right]).wait(1),
        ),
        shot(
            "component-status-line",
            "Status line: the mode, the branch and its changes at the left, the program and the place at the right",
            status_line(),
            64,
            1,
            Script::default(),
        ),
        shot(
            "component-drawer",
            "Drawer: a host's details slid in over the list, half its width",
            drawer(),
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

/// More of the forms.
fn more_forms() -> Vec<Picture> {
    vec![shot(
        "component-autocomplete",
        "Autocomplete: options under their headings, narrowed by what's typed",
        autocomplete(),
        60,
        14,
        Script::keys(&[KeyCode::Tab, KeyCode::Char('p'), KeyCode::Char('e')]),
    )]
}

/// `root` in `theme` at `width`×`height`, `tabs` presses of Tab after
/// the first frame, drawn until it settles. Cells with no colour of
/// their own get the theme's ground and text.
fn run(root: Element, theme: &Theme, width: u16, height: u16, tabs: usize) -> Buffer {
    run_with(root, theme, width, height, |kernel, view, buffer| {
        settle(kernel, view, buffer);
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
    // Times in UTC, so a picture is the same wherever it's drawn.
    let root = Provider::new(i3tui_theme::Zone::Utc).child(root);
    let root = Provider::new(theme.clone()).child(Provider::new(look).child(root));
    let view = kernel.add_view(root.into(), Viewport { width, height });
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    kernel.frame(view, &mut buffer);
    script(&mut kernel, view, &mut buffer);
    settle(&mut kernel, view, &mut buffer);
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

fn gauges() -> Element {
    use i3tui_components::Gauge;
    let disk = Gauge::new("disk", 0.0, 100.0)
        .unit("%")
        .warn_at(80.0)
        .danger_at(95.0);
    let battery = Gauge::new("battery", 0.0, 100.0)
        .unit("%")
        .warn_at(20.0)
        .danger_at(5.0)
        .falling();
    let temp = Gauge::new("cpu temp", 20.0, 100.0)
        .unit(" °C")
        .warn_at(75.0)
        .danger_at(90.0);
    column([
        Progress::gauge(disk.clone().at(42.0)).into(),
        Progress::gauge(disk.at(88.5)).label("memory").into(),
        Progress::gauge(battery.at(12.0)).into(),
        Progress::gauge(temp.at(93.0)).tall(true).into(),
    ])
}

/// A colour part from 0.0 to 255.0, held to a byte.
fn byte(value: f64) -> u8 {
    // Held to 0..=255 first, so the cast loses nothing.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = value.clamp(0.0, 255.0).round() as u8;
    byte
}

/// A sunset made in code: a sky from orange to deep blue, a sun, and the
/// sea under it with the sun's light on it.
fn image() -> Element {
    let (wide, tall) = (64u32, 32u32);
    let mut rgba = Vec::new();
    for row in 0..tall {
        for col in 0..wide {
            let (across, down) = (f64::from(col), f64::from(row));
            let depth = down / f64::from(tall);
            let sun = (across - 32.0).powi(2) + (down - 18.0).powi(2) * 1.6 < 90.0;
            let shine =
                row >= 20 && row % 2 == 0 && (across - 32.0).abs() < 6.0 - (down - 20.0) * 0.4;
            let (red, green, blue) = if row >= 20 {
                let light = if shine { 80.0 } else { 0.0 };
                (20.0 + light, 40.0 + light * 0.7, 90.0 - depth * 30.0)
            } else if sun {
                (255.0, 214.0, 90.0)
            } else {
                (
                    255.0 - depth * 200.0,
                    120.0 - depth * 90.0,
                    60.0 + depth * 120.0,
                )
            };
            rgba.extend_from_slice(&[byte(red), byte(green), byte(blue), 255]);
        }
    }
    i3tui_components::Image::picture(i3tui_components::Picture::from_rgba(wide, tall, rgba))
        .alt("a sunset")
        .into()
}

fn kanban_tasks() -> Element {
    use i3tui_components::kanban::Tasks;
    use std::time::Instant;
    let tasks = Tasks::default();
    let now = Instant::now();
    let backup = tasks.start("Nightly backup", Some(12), now);
    backup.set(12, now);
    backup.done();
    let export = tasks.start("Export to CSV", Some(40), now);
    export.set(26, now);
    let index = tasks.start("Index the docs", None, now);
    index.set(318, now);
    let sync = tasks.start("Sync photos", Some(200), now);
    sync.set(61, now);
    sync.fail("the server went away");
    let upload = tasks.start("Upload logs", Some(8), now);
    upload.stopped();
    // Still at work: a handle let go unfinished fails its task.
    std::mem::forget((export, index));
    Kanban::tasks(tasks).title("tasks").into()
}

/// Draws frames until the kernel is idle: no task at work and nothing
/// left to draw. A picture waits on its work, never on the clock, so it
/// comes out the same however loaded the machine is.
///
/// A feed held back on purpose blocks its task, which counts as at work:
/// press keys with [`press_now`] until it's let go.
pub fn settle(kernel: &mut Kernel, view: ViewId, buffer: &mut Buffer) {
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while !kernel.is_idle() {
        if std::time::Instant::now() >= end {
            eprintln!("a picture's work didn't finish in 10 s, it may come out different");
            return;
        }
        kernel.frame(view, buffer);
        if !kernel.needs_frame() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Presses `key` and draws frames until it's done.
fn press(kernel: &mut Kernel, view: ViewId, buffer: &mut Buffer, key: KeyCode) {
    press_now(kernel, view, buffer, key);
    settle(kernel, view, buffer);
}

/// Presses `key` and draws a frame, with no wait for work it starts.
fn press_now(kernel: &mut Kernel, view: ViewId, buffer: &mut Buffer, key: KeyCode) {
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
            press_now(k, v, b, KeyCode::Tab);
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
    let table = StreamTable::new([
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
        press_now(k, v, b, KeyCode::Tab);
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
            settle(kernel, view, buffer);
            for key in script.keys {
                press(kernel, view, buffer, key);
            }
            if script.wait > 0 {
                kernel.advance(Duration::from_secs(script.wait));
                kernel.frame(view, buffer);
                settle(kernel, view, buffer);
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

fn divider() -> Element {
    stack([
        Text::new("CPU   42 %").into(),
        Divider::new().into(),
        Text::new("Mem   6.1 / 16 GB").into(),
        Divider::new().text("Disks").into(),
        Text::new("/     71 %").into(),
        Divider::new().strong(true).into(),
        Text::new("3 alerts").into(),
    ])
}

fn footer() -> Element {
    let body = Card::new()
        .title("Overview")
        .child(Text::new("CPU   42 %   load 1.20 0.98 0.80"));
    let bar = Footer::new()
        .left(Text::new("sysmon"))
        .hint("q", "quit")
        .hint("?", "help")
        .center(Link::new("Status"))
        .center(Link::to("Docs", "https://example.com/docs"))
        .right(Text::new("v0.2.0"))
        .small("© 2026 sysmon authors");
    stack([body.into(), bar.into()])
}

fn link() -> Element {
    stack([
        Text::new("Read the guide, then the changelog:").into(),
        Link::to("Getting started", "https://example.com/start").into(),
        Link::to("Changelog", "https://example.com/changes").into(),
        Text::new("").into(),
    ])
}

fn accordion() -> Element {
    let pairs = |rows: &[(&str, &str)]| {
        stack(
            rows.iter()
                .map(|(k, v)| Text::new(format!("{k:<11}{v}")).into()), // ascii: sample names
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

fn dialog() -> Element {
    stack([
        files("files"),
        Dialog::new("They'll go to the trash. You can get them back from there.")
            .title("Delete 3 files?")
            .variant(Variant::Danger)
            .button("Cancel", Answer::No)
            .button_primary("Delete", Answer::Yes)
            .size(DialogSize::Narrow)
            .open(true)
            .into(),
    ])
}

fn transitions() -> Element {
    Card::new()
        .title("Settings")
        .child(Text::new("Name    web-01"))
        .child(Text::new("Region  eu-west"))
        .child(Text::new("▾ Advanced"))
        .child(Collapse::new(
            Row::new()
                .child(Col::new(12).child(Text::new("  Timeout  30 s")))
                .child(Col::new(12).child(Text::new("  Retries  3"))),
        ))
        .into()
}

fn modal() -> Element {
    stack([
        files("files"),
        Modal::new()
            .child(
                Card::new()
                    .title("Rename")
                    .child(Text::new("notes.md  →  notes-2026.md"))
                    .child(muted("Esc or a click away: never mind")),
            )
            .width(40)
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

fn data_table() -> Element {
    const REGIONS: [&str; 3] = ["eu-west", "us-east", "ap-south"];
    let rows = (0..200u32).map(|i| {
        let ms = i.wrapping_mul(2_654_435_761) % 977;
        serde_json::json!({
            "key": format!("web-{i:03}"),
            "region": REGIONS[usize::try_from(i).unwrap_or(0) % REGIONS.len()],
            "ms": ms,
        })
    });
    let table = DataTable::new(
        [
            Column::new("Host").key("key").width(9),
            Column::new("Region").width(9),
            Column::number("ms").width(6),
        ],
        i3tui_components::MemorySource::new(rows),
    )
    .autofocus(true);
    Card::new().title("hosts").child(table).into()
}

fn status_line() -> Element {
    StatusLine::new()
        .left(Segment::text("Command", Tint::Block(Variant::Primary)))
        .left(
            Segment::new()
                .add("  main ", Tint::Text)
                .add("+3 ", Tint::Ink(Variant::Success))
                .add("~1 ", Tint::Ink(Variant::Warning)),
        )
        .right(Segment::text("table", Tint::Plain))
        .right(Segment::text("12:40 50%", Tint::Block(Variant::Primary)))
        .into()
}

fn menu() -> Element {
    Menu::new([
        MenuItem::new("Open").hint("Ctrl+o"),
        MenuItem::new("Save").hint("Ctrl+s"),
        MenuItem::new("Recent").more(true),
        MenuItem::new("Print").hint("Ctrl+p"),
        MenuItem::new("Quit").hint("q"),
    ])
    .selected(1)
    .into()
}

fn menu_bar() -> Element {
    MenuBar::new(["FILE", "EDIT", "VIEW"])
        .open(Some(0))
        .current(Some(0))
        .end("notes.md")
        .items(|_: &[usize]| {
            vec![
                MenuItem::new("Open").hint("o"),
                MenuItem::new("Save").hint("s"),
                MenuItem::new("Recent").more(true),
                MenuItem::new("Quit").hint("q"),
            ]
        })
        .body(Text::new("the page"))
        .into()
}

fn drawer() -> Element {
    let hosts = Card::new()
        .title("hosts")
        .child(Text::new("web-1    10.0.0.11   up"))
        .child(Text::new("web-2    10.0.0.12   up"))
        .child(Text::new("db-1     10.0.0.21   up"))
        .child(Text::new("cache    10.0.0.31   restarting"));
    let details = stack([
        Text::new("address  10.0.0.21").into(),
        Text::new("state    up 9 days").into(),
        muted("load     1.20"),
    ]);
    Drawer::new(details)
        .title("db-1")
        .over(hosts)
        .share(50)
        .open(true)
        .into()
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

fn autocomplete() -> Element {
    let food = [
        ("apple", "Fruit"),
        ("pear", "Fruit"),
        ("plum", "Fruit"),
        ("leek", "Vegetables"),
        ("parsnip", "Vegetables"),
        ("pepper", "Vegetables"),
    ];
    Autocomplete::new(
        food.map(|(name, group)| i3tui_components::Suggestion::new(name).group(group)),
    )
    .label("Food")
    .into()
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

/// The files and text components, each focused, as most take keys.
#[allow(
    clippy::too_many_lines,
    reason = "a list of pictures, one after another"
)]
fn files_and_text() -> Vec<Picture> {
    vec![
        shot(
            "component-tree",
            "Tree: a project's folders, two open, the cursor on a file",
            tree(),
            44,
            10,
            Script::keys(&[
                KeyCode::Tab,
                KeyCode::Char('l'),
                KeyCode::Char('j'),
                KeyCode::Char('l'),
                KeyCode::Char('j'),
                KeyCode::Char('j'),
            ]),
        ),
        shot(
            "component-inspector",
            "Inspector: a response's items open, the cursor on a long string",
            inspector(),
            72,
            14,
            Script::keys(&[
                KeyCode::Tab,
                KeyCode::Char('j'),
                KeyCode::Char('j'),
                KeyCode::Char('l'),
                KeyCode::Char('j'),
                KeyCode::Char('l'),
                KeyCode::Char('j'),
                KeyCode::Char('j'),
                KeyCode::Char('j'),
                KeyCode::Char('j'),
            ]),
        ),
        shot(
            "component-markdown",
            "Markdown reader: a readme laid out, with a search for cargo",
            markdown(),
            64,
            16,
            Script::keys(&[
                KeyCode::Tab,
                KeyCode::Char('/'),
                KeyCode::Char('c'),
                KeyCode::Char('a'),
                KeyCode::Char('r'),
                KeyCode::Char('g'),
                KeyCode::Char('o'),
                KeyCode::Enter,
            ]),
        ),
        shot(
            "component-log-view",
            "Log view: a server's log by level, following the end",
            log_view(),
            70,
            11,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-history",
            "History: commands found with a search, the one you're on previewed",
            history_finder(),
            100,
            14,
            Script::keys(&[
                KeyCode::Tab,
                KeyCode::Char('c'),
                KeyCode::Char('a'),
                KeyCode::Char('r'),
                KeyCode::Char('g'),
                KeyCode::Char('o'),
                KeyCode::Up,
                KeyCode::Up,
                KeyCode::Up,
                KeyCode::Up,
            ]),
        ),
        shot(
            "component-diff",
            "Diff: a change to a function, unified, the cursor on a changed line",
            diff(),
            72,
            16,
            Script::keys(&[KeyCode::Tab, KeyCode::Char(']'), KeyCode::Char('c')]),
        ),
        shot(
            "component-file-browser",
            "File browser: the navigator, the folder above, this one and a preview",
            file_browser(),
            100,
            10,
            Script::keys(&[
                KeyCode::Tab,
                KeyCode::Char('j'),
                KeyCode::Char('j'),
                KeyCode::Char('j'),
                KeyCode::Char('j'),
                KeyCode::Char('j'),
            ])
            .wait(1),
        ),
        shot(
            "component-file-viewer",
            "File viewer: a readme, shown as Markdown",
            file_viewer(),
            72,
            12,
            Script::keys(&[KeyCode::Tab]).wait(1),
        ),
    ]
}

/// A folder in the tree's picture.
#[derive(Clone)]
struct Folder {
    name: &'static str,
    kids: Vec<Folder>,
}

fn dir(name: &'static str, kids: Vec<Folder>) -> Folder {
    Folder { name, kids }
}

fn file(name: &'static str) -> Folder {
    dir(name, Vec::new())
}

fn tree() -> Element {
    let root = dir(
        "i3tui",
        vec![
            dir(
                "src",
                vec![
                    dir(
                        "kernel",
                        vec![file("tree.rs"), file("hooks.rs"), file("focus.rs")],
                    ),
                    dir("layout", vec![file("grid.rs")]),
                ],
            ),
            dir("tests", vec![file("docs.rs")]),
            file("Cargo.toml"),
        ],
    );
    Tree::new(root)
        .children(|d| d.kids.clone())
        .label(|d| d.name.to_owned())
        .title("i3tui")
        .into()
}

fn inspector() -> Element {
    let response = json!({
        "status": 200,
        "items": [
            {"id": 17, "name": "Ada Lovelace", "email": "ada@analytical.example",
             "bio": "Notes on the Analytical Engine, translated from the French of L. F. Menabrea, with the translator's own notes.",
             "tags": ["engine", "notes"]},
            {"id": 18, "name": "Charles Babbage", "email": null, "bio": "Passages from the Life of a Philosopher.", "tags": ["engine"]},
            {"id": 19, "name": "Mary Somerville", "email": "mary@royal.example", "bio": "On the Connexion of the Physical Sciences.", "tags": []},
        ],
        "took_ms": 41,
    });
    Inspector::new(response).title("response").into()
}

const README: &str = "# Install

Add it to your project:

```
cargo add i3tui
```

- Rust 1.95 or later
- A terminal with 256 colours

## Use

Every screen is a tree of containers. Run `cargo new` to start a project, then `cargo run`.

### Keys

Move with `j` and `k`, search with `/`.
";

fn markdown() -> Element {
    Markdown::new(README).title("README.md").into()
}

fn log_view() -> Element {
    LogView::new([
        "12:01:04 INFO  server listening on :8080",
        "12:01:09 WARN  slow query 812 ms",
        "12:01:11 ERROR connect db.local:5432 refused",
        "12:01:12 INFO  retrying in 2 s",
        "12:01:14 DEBUG pool size 4",
        "12:01:15 INFO  connected to db.local:5432",
        "12:01:37 INFO  GET /health 200 3 ms",
        "12:01:44 WARN  cache miss ratio 0.41",
        "12:01:48 INFO  GET /orders 200 41 ms",
        "12:01:54 ERROR timeout reading /orders after 5000 ms",
        "12:01:57 INFO  GET /orders 504 5001 ms",
    ])
    .title("api")
    .into()
}

/// A history of a shell's input, a day of it.
fn history_finder() -> Element {
    component(history_root, ())
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]
fn history_root(cx: &mut Cx, _: &()) -> Element {
    // A fixed now, so the ages read the same every time.
    let now = 1_797_000_000;
    let store = cx.use_state(|| {
        vec![
            Entry::new(Kind::Command, "cargo test -p i3tui-kernel --test perf_gate")
                .at(now - 8)
                .place("pane 1")
                .exit(0),
            Entry::new(Kind::Command, "cargo fmt && cargo test")
                .at(now - 120)
                .place("pane 1")
                .exit(0),
            Entry::new(Kind::Command, "cargo build --release")
                .at(now - 180)
                .place("pane 2")
                .exit(1),
            Entry::new(Kind::Line, "git status")
                .at(now - 600)
                .place("pane 1"),
            Entry::new(Kind::Command, "cargo test --release perf_gate -- --ignored")
                .at(now - 3600)
                .place("pane 1")
                .exit(0),
            Entry::new(Kind::Line, "cargo clippy --workspace -- -D warnings")
                .at(now - 90_000)
                .place("pane 1")
                .ran(false),
            Entry::new(Kind::Paste, "export RUST_LOG=debug").at(now - 100_000),
            Entry::new(Kind::Snippet, "for f in *.svg; do rsvg-convert $f; done").at(now - 200_000),
        ]
    });
    History::of(&store)
        .kinds([Kind::Command, Kind::Line, Kind::Paste, Kind::Snippet])
        .now_at(now)
        .into()
}

const OLD_RENDER: &str = "impl Pane {
fn draw(&self, frame: &mut Frame) {
    let area = frame.area();
    let width = area.width - 2;
    let rows = self.rows(width);
    for row in rows {
        frame.render(row, area);
    }
}
}
";

const NEW_RENDER: &str = "impl Pane {
fn draw(&self, frame: &mut Frame) {
    let area = frame.area();
    let width = area.width.saturating_sub(2);
    let rows = self.rows(width);
    for row in rows {
        frame.render_ref(&row, area);
    }
    frame.flush();
}
}
";

fn diff() -> Element {
    Diff::strings(OLD_RENDER, NEW_RENDER)
        .title("src/render.rs")
        .into()
}

/// A small project on disk, made once, for the file pictures: the same
/// names and sizes every time.
fn project() -> std::path::PathBuf {
    let home = std::env::temp_dir().join("i3tui-docshots");
    let root = home.join("projects/i3tui");
    let _ = std::fs::remove_dir_all(&home);
    for dir in [
        "crates/i3tui-kernel",
        "crates/i3tui-tiles",
        "crates/i3tui-widgets",
        "crates/i3tui-data",
        "crates/i3tui-app",
        "docs/components",
        "docs/kernel",
        "examples",
    ] {
        let _ = std::fs::create_dir_all(root.join(dir));
    }
    for other in ["imux", "exfil"] {
        let _ = std::fs::create_dir_all(home.join("projects").join(other));
    }
    let readme = "# i3tui\n\nA microkernel for terminal UIs. Everything on screen is a container.\n\n- A kernel that holds a tree of containers\n- A 12-column grid and six breakpoints\n- A theme every component draws from\n";
    let files: [(&str, &str); 5] = [
        ("README.md", readme),
        ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
        ("build.sh", "#!/bin/sh\ncargo build --release\n"),
        ("CHANGELOG.md", "# Changes\n"),
        ("docs/index.md", "# Docs\n"),
    ];
    for (name, text) in files {
        let _ = std::fs::write(root.join(name), text);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(
            root.join("build.sh"),
            std::fs::Permissions::from_mode(0o755),
        );
    }
    root
}

fn file_browser() -> Element {
    let root = project();
    let home = root
        .parent()
        .and_then(|p| p.parent())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    FileBrowser::new(root).home(home).into()
}

fn file_viewer() -> Element {
    let root = project();
    FileViewer::new().path(root.join("README.md")).into()
}

/// The last components: key caps, a QR code, a calendar, a graph, a
/// board, the notification centre, an order ticket, a terminal and an
/// editor. Nothing here runs a program: the terminal and the editor draw
/// a fixed screen.
#[allow(
    clippy::too_many_lines,
    reason = "a list of pictures, one after another"
)]
fn work_and_tools() -> Vec<Picture> {
    vec![
        shot(
            "component-kbd",
            "Key cap: shortcuts as chips, chords joined by a plus",
            kbd(),
            72,
            8,
            Script::default(),
        ),
        shot(
            "component-qr-code",
            "QR code: a pairing link, light on dark, with its caption",
            qr_code(),
            72,
            19,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-calendar",
            "Calendar: a month with its events, a day picked",
            calendar(),
            72,
            20,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-graph",
            "Graph: a pipeline in layers, each node's state a word",
            graph(),
            72,
            13,
            Script::keys(&[
                KeyCode::Tab,
                KeyCode::Char('l'),
                KeyCode::Char('l'),
                KeyCode::Char('j'),
            ]),
        ),
        shot(
            "component-kanban",
            "Kanban: a sprint's board, a column at its limit",
            kanban(),
            72,
            16,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-kanban-tasks",
            "Kanban's tasks mode: background work by how it stands",
            kanban_tasks(),
            100,
            16,
            Script::keys(&[KeyCode::Tab]),
        ),
        Picture {
            name: "component-notifications",
            title: "Notifications: the centre open over the page, grouped by source",
            buffer: notifications(),
        },
        shot(
            "component-order-ticket",
            "Order ticket: a limit buy, the live quote over it",
            order_ticket(),
            60,
            15,
            Script::keys(&[KeyCode::Tab]).wait(1),
        ),
        shot(
            "component-ladder",
            "Ladder: a book around the last trade, your orders at the sides",
            ladder(),
            72,
            16,
            Script::keys(&[KeyCode::Tab, KeyCode::Char('j')]),
        ),
        shot(
            "component-timer",
            "Timer: a ten-minute countdown with two marks, 18 seconds in",
            timer(),
            72,
            9,
            Script::default().wait(18),
        ),
        shot(
            "component-terminal",
            "Terminal: a shell's tests, drawn from a fixed screen",
            terminal(),
            72,
            10,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-editor",
            "Editor: the built-in editor on a Rust file, in normal mode",
            editor(),
            72,
            14,
            Script::keys(&[
                KeyCode::Tab,
                KeyCode::Char('j'),
                KeyCode::Char('j'),
                KeyCode::Char('w'),
            ])
            .wait(1),
        ),
    ]
}

fn kbd() -> Element {
    let rows = [
        ("Save the file", "Ctrl+s"),
        ("Split right", "$mod+b"),
        ("Go to the top", "g g"),
        ("Open the picker", "$mod+Space Space"),
        ("Quit", ": q Enter"),
    ];
    let mut card = Card::new().title("shortcuts");
    for (does, keys) in rows {
        // Spans, so the caps and the spelling line up in columns. The
        // widest caps, `Alt + Space  Space`, take 24 of the 5 spans' 28.
        card = card.child(
            Row::new()
                .gutter(1, 0)
                .child(Col::new(4).child(Text::new(does)))
                .child(Col::new(5).child(Kbd::new(keys)))
                .child(Col::new(3).child(muted(keys))),
        );
    }
    card.into()
}

fn qr_code() -> Element {
    Qr::new("https://i3.dev/p/7Q2K9M")
        .title("pair phone")
        .caption("Pair your phone\nOpen the camera app and point it at the code.")
        .expires(Duration::from_mins(5))
        .into()
}

fn on(d: u32, h: u32, m: u32) -> chrono::NaiveDateTime {
    day(d).and_hms_opt(h, m, 0).unwrap_or_default()
}

fn calendar() -> Element {
    use i3tui_components::calendar::Event;
    let meet = |id: &str, title: &str, d: u32, h: u32, m: u32, mins: i64| {
        let start = on(d, h, m);
        Event::new(id, title, "meeting").at(start, start + chrono::Duration::minutes(mins))
    };
    let events = vec![
        meet("s3", "Standup", 3, 9, 30, 30),
        Event::new("r09", "v0.9.0", "release").at(on(4, 14, 0), on(4, 15, 0)),
        meet("rv5", "Review", 5, 11, 0, 60),
        Event::new("f5", "Focus", "focus").at(on(5, 13, 0), on(5, 16, 0)),
        meet("s9", "Standup", 9, 9, 30, 30),
        Event::new("rep", "Report due", "deadline").all_day(day(11)),
        meet("pl12", "Planning", 12, 10, 0, 90),
        meet("oo12", "1:1", 12, 15, 0, 30),
        meet("s17", "Standup", 17, 9, 30, 30),
        Event::new("f18", "Focus", "focus").at(on(18, 9, 0), on(18, 12, 0)),
        meet("rv19", "Review", 19, 11, 0, 60),
        meet("s20", "Standup", 20, 9, 30, 30),
        Event::new("ship", "Ship v1.0.0", "release").at(on(20, 14, 0), on(20, 16, 0)),
        meet("retro", "Retro", 20, 16, 0, 60),
        meet("s23", "Standup", 23, 9, 30, 30),
        Event::new("inv", "Invoices", "deadline").all_day(day(24)),
        meet("s24", "Standup", 24, 9, 30, 30),
        Event::new("hol", "Holiday", "other").all_day(day(26)),
    ];
    Calendar::month()
        .title("calendar")
        .date(day(24))
        .today(day(20))
        .events(events)
        .into()
}

fn graph() -> Element {
    use i3tui_components::graph::{State, Zoom};
    Graph::new()
        .title("pipeline")
        .node_with("fetch", "fetch", State::Done, "12s")
        .node_with("build", "build", State::Done, "41s")
        .node_with("test", "test", State::Run, "62%")
        .node("lint", "lint", State::Error)
        .node("deploy", "deploy", State::Wait)
        .edge("fetch", "build")
        .edge("build", "test")
        .edge("build", "lint")
        .edge("test", "deploy")
        .edge("lint", "deploy")
        .zoom(Zoom::Boxes)
        .into()
}

fn kanban() -> Element {
    use i3tui_components::kanban::{Card as Ticket, Column as Lane, Label};
    let bug = || Label::new("bug").variant(Variant::Danger);
    let feature = || Label::new("feature").variant(Variant::Info);
    let cards = vec![
        Ticket::new("T-14", "Fix login loop")
            .column("todo")
            .label(bug())
            .label("auth")
            .who("ana")
            .done(1, 3),
        Ticket::new("T-15", "Export to CSV")
            .column("todo")
            .label(feature())
            .who("raj")
            .done(0, 5),
        Ticket::new("T-18", "Dark mode toggle")
            .column("todo")
            .label(feature())
            .who("mei")
            .done(0, 2),
        Ticket::new("T-11", "Search history")
            .column("doing")
            .label(feature())
            .who("mei")
            .done(2, 4),
        Ticket::new("T-12", "Retry on timeout")
            .column("doing")
            .label(bug())
            .label("api")
            .who("raj")
            .done(3, 3),
        Ticket::new("T-7", "Update readme")
            .column("done")
            .label(Label::new("docs").variant(Variant::Success))
            .who("mei")
            .done(2, 2),
        Ticket::new("T-8", "Bump deps")
            .column("done")
            .label("chore")
            .who("ana")
            .done(1, 1),
        Ticket::new("T-5", "Fix typo")
            .column("done")
            .label("docs")
            .who("raj")
            .done(1, 1),
        Ticket::new("T-3", "CI cache")
            .column("done")
            .label("chore")
            .who("ana")
            .done(1, 1),
    ];
    Kanban::new()
        .title("sprint 14")
        .column(Lane::new("todo", "TODO"))
        .column(Lane::new("doing", "DOING").limit(2))
        .column(Lane::new("done", "DONE"))
        .cards(cards)
        .into()
}

/// The notification centre opened with `$mod+n` over a page, fed from
/// lines with fixed times, so the picture is the same every run.
fn notifications() -> Buffer {
    use i3tui_components::Notifications;
    let theme = Theme::default();
    // 20 Nov 2026, a day that's gone, so each row says its day.
    let day = 1_795_651_200_i64;
    let note = |level: &str, source: &str, text: &str, mins: i64| json!({"notify": {"level": level, "source": source, "text": text, "at": day + mins * 60}});
    let feed = lines(&[
        note("done", "build", "Pushed main to origin", 600),
        note("warn", "build", "Tests took 4m, the usual is 2m", 692),
        note("error", "build", "Build failed on main", 724),
        note("done", "deploy", "Deployed 1.4.2 to staging", 641),
        note("info", "deploy", "Rollout waits for approval", 718),
        note("warn", "prices", "TSLA down 3%", 707),
        note("error", "disk", "/var is 94% full", 555),
    ]);
    let mut page = Card::new().title("sysmon");
    for row in [
        "PID   NAME      CPU    MEM",
        "412   i3tui     2.1%   41M",
        "518   sshd      0.0%   6M",
        "733   postgres  1.4%   210M",
        "901   nginx     0.3%   18M",
        "1022  cron      0.0%   2M",
        "1187  rsyslogd  0.1%   4M",
    ] {
        page = page.child(Text::new(row));
    }
    let page = page.footer(Button::new("Refresh"));
    let root = Notifications::new()
        .json_lines(Cursor::new(feed))
        .around(Layers::new(Toasts::new(page)));
    let buffer = run_with(root, &theme, 72, 16, |k, v, b| {
        frame_until(k, v, b, &["sysmon"]);
        press(k, v, b, KeyCode::Tab);
        k.event(v, Event::Key(KeyEvent::new(KeyCode::Char('n'), Mods::ALT)));
        k.frame(v, b);
        frame_until(k, v, b, &["NOTIFICATIONS", "Build failed"]);
    });
    trim(&buffer, &theme)
}

fn order_ticket() -> Element {
    let quote = lines(&[
        json!({"quote": {"symbol": "AAPL", "bid": 188.76, "ask": 188.78, "last": 188.77}}),
    ]);
    OrderTicket::new("AAPL")
        .quote_lines(Cursor::new(quote))
        .into()
}

fn ladder() -> Element {
    let depth = lines(&[
        json!({"tick": 0.01}),
        json!({"book": {
            "bids": [[189.22, 3400], [189.21, 1800], [189.20, 1600], [189.19, 2700], [189.18, 1200], [189.17, 900]],
            "asks": [[189.23, 1400], [189.24, 1500], [189.25, 3100], [189.26, 400], [189.27, 1200], [189.28, 900], [189.29, 2200]],
        }}),
        json!({"trade": {"price": 189.23, "size": 200}}),
        json!({"orders": [
            {"id": "o1", "side": "buy", "price": 189.20, "qty": 300},
            {"id": "o2", "side": "buy", "price": 189.18, "qty": 500},
            {"id": "o3", "side": "sell", "price": 189.26, "qty": 200},
        ]}),
    ]);
    Ladder::new("AAPL").json_lines(Cursor::new(depth)).into()
}

fn timer() -> Element {
    Timer::down(Duration::from_mins(10))
        .caption("tea")
        .marks([Duration::from_mins(1), Duration::from_secs(10)])
        .into()
}

/// A shell's screen as bytes, nothing run: the prompt, a test run with
/// its colours, and the prompt again.
const SHELL: &str = "\x1b[36m~/projects/i3tui\x1b[0m $ cargo test -p i3tui-kernel\r\n\
\x1b[1;32m    Finished\x1b[0m test profile [unoptimized] target(s) in 0.42s\r\n\
\x1b[1;32m     Running\x1b[0m tests/compose.rs\r\n\
test any_tree_keeps_focus ... \x1b[32mok\x1b[0m\r\n\
test wheel_scrolls_the_list_under_it ... \x1b[32mok\x1b[0m\r\n\
test tab_reaches_a_shared_container ... \x1b[32mok\x1b[0m\r\n\
test result: \x1b[32mok\x1b[0m. 48 passed; 0 failed\r\n\
\x1b[36m~/projects/i3tui\x1b[0m $ ";

fn terminal() -> Element {
    Terminal::output(SHELL)
        .title("zsh  ~/projects/i3tui")
        .into()
}

const MAIN_RS: &str = "use i3tui::components::{Badge, Card};
use i3tui::kernel::Element;

/// The inbox, with its count.
fn inbox(unread: u64) -> Element {
    // A badge only when there's something to read.
    let card = Card::new().title(\"Inbox\");
    if unread == 0 {
        return card.into();
    }
    card.child(Badge::count(unread)).into()
}
";

/// A small Rust file on disk, made once, for the editor's picture.
fn editor() -> Element {
    let dir = std::env::temp_dir().join("i3tui-docshots-editor");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("main.rs");
    let _ = std::fs::write(&path, MAIN_RS);
    Editor::builtin(path).into()
}

/// The runtime's components over a runtime of made-up units. Nothing
/// runs: every unit is staged as it's shown.
fn units() -> Vec<Picture> {
    let rt = staged_runtime();
    let with = |root: Element| -> Element { Provider::new(rt.clone()).child(root).into() };
    let asking = {
        let rt = staged_runtime();
        rt.stage_asking();
        Provider::new(rt.clone())
            .child(i3tui_components::QuitAsk::new(muted("the app behind it")))
            .into()
    };
    let backtest = rt
        .stage_run("backtest", Some(0.4), Some("2023-06 of 2024-01"))
        .unwrap_or(i3tui_runtime::RunId(0));
    vec![
        shot(
            "component-units-panel",
            "Units panel: every service, script and plug-in by kind, a broker retrying",
            with(i3tui_components::UnitsPanel::new().into()),
            96,
            14,
            Script::keys(&[KeyCode::Tab]),
        ),
        shot(
            "component-unit-detail",
            "Unit detail: the broker's health, rate, config, history and log",
            with(i3tui_components::UnitDetail::new("broker").into()),
            80,
            26,
            Script::default(),
        ),
        shot(
            "component-source-badge",
            "Source badge: live, restarting and disconnected",
            with(column([
                line([
                    Text::new("Quotes").into(),
                    i3tui_components::SourceBadge::new("market").into(),
                ]),
                line([
                    Text::new("Orders").into(),
                    i3tui_components::SourceBadge::new("broker").into(),
                ]),
                line([
                    Text::new("News  ").into(),
                    i3tui_components::SourceBadge::new("news").into(),
                ]),
            ])),
            40,
            7,
            Script::default(),
        ),
        shot(
            "component-failed-units",
            "Failed units: the bar's chip, one unit failed",
            with(line([
                Text::new("Trading").into(),
                muted("  12:04"),
                i3tui_components::FailedUnits::new().into(),
            ])),
            40,
            1,
            Script::default(),
        ),
        shot(
            "component-script-run",
            "Script run: a button to run an export, and a backtest 40% done",
            with(column([
                i3tui_components::ScriptRun::new("export")
                    .label("Export fills")
                    .into(),
                i3tui_components::ScriptRun::new("backtest")
                    .label("Backtest")
                    .follow(backtest)
                    .into(),
            ])),
            60,
            5,
            Script::default(),
        ),
        shot(
            "component-quit-ask",
            "Quit ask: a backtest and an upload in flight, asked about before quitting",
            asking,
            72,
            16,
            Script::default(),
        ),
    ]
}

/// The made-up units the runtime's pictures show.
fn staged_runtime() -> i3tui_runtime::Runtime {
    use i3tui_runtime::{Event, Program, Spec, State, UnitInfo};
    let rt = i3tui_runtime::Runtime::new();
    let secs = Duration::from_secs;
    let service = |name: &str, args: &[&str]| {
        let mut spec =
            Spec::service(Program::new("python3").args(args.iter().copied())).start(true);
        spec.section = format!(
            "run = \"python3\"\nargs = [{}]\nstart = true\n",
            args.iter()
                .map(|a| format!("\"{a}\""))
                .collect::<Vec<_>>()
                .join(", ")
        );
        UnitInfo::new(name, spec)
    };
    let mut market = service("market", &["sims/market.py", "--seed", "7"]);
    market.state = State::Running;
    market.uptime = Some(secs(192));
    market.rate = Finite::from(42);
    market.rate_history = (0..30)
        .map(|i| Finite::lossy(38.0 + f64::from(i % 7)))
        .collect();
    market.users = vec!["quotes".into(), "ladder".into()];
    rt.stage(&market, &["quotes up, 12 symbols"]);
    let mut broker = service("broker", &["sims/broker.py", "--port", "7001"]);
    broker.state = State::Failed;
    broker.retrying = true;
    broker.restarts = 3;
    broker.last_exit = Some("exit 1".into());
    broker.exit_code = Some(1);
    broker.users = vec!["orders".into()];
    broker.spec.description = "Takes orders and sends fills".into();
    broker.rate_history = (0..30)
        .map(|i| {
            if i < 18 {
                Finite::from(3 + i % 5)
            } else {
                Finite::ZERO
            }
        })
        .collect();
    broker.history = vec![
        Event {
            ago: secs(260),
            what: "started, pid 4211".into(),
        },
        Event {
            ago: secs(41),
            what: "ended: exit 1".into(),
        },
        Event {
            ago: secs(40),
            what: "restarted after exit 1".into(),
        },
        Event {
            ago: secs(12),
            what: "ended: exit 1".into(),
        },
        Event {
            ago: secs(11),
            what: "restarted after exit 1".into(),
        },
    ];
    rt.stage(
        &broker,
        &[
            "12:00:01 INFO  listening on :7001",
            "12:03:40 WARN  order 1182 rejected: price off the book",
            "12:03:59 ERROR connect ledger.local:5432 refused",
            "-- ended: exit 1",
            "-- restarting after exit 1",
            "12:04:11 INFO  listening on :7001",
            "12:04:30 ERROR connect ledger.local:5432 refused",
        ],
    );
    let news = service("news", &["sims/news.py"]);
    rt.stage(&news, &[]);
    let mut backtest = UnitInfo::new("backtest", Spec::script(Program::new("python3")));
    backtest.state = State::Running;
    backtest.uptime = Some(secs(75));
    backtest.busy = true;
    backtest.progress = Finite::new(0.4);
    rt.stage(&backtest, &[]);
    let mut export = UnitInfo::new("export", Spec::script(Program::new("python3")));
    export.last_exit = Some("exit 0".into());
    export.exit_code = Some(0);
    rt.stage(&export, &[]);
    let mut alerts = UnitInfo::new("alerts", Spec::plugin("alerts"));
    alerts.state = State::Running;
    alerts.uptime = Some(secs(3725));
    rt.stage(&alerts, &[]);
    let _upload = std::mem::ManuallyDrop::new(rt.begin("fills.csv", "upload"));
    rt
}
