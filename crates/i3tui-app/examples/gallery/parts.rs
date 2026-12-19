//! The gallery's parts: every widget of i3tui-widgets as a pane, on fixed
//! sample data (so a snapshot of each stays the same), and the order of
//! its tabs.

use std::time::{Duration, Instant};

use i3tui_tiles::widget::{Axis, Stack, Widget, WidgetPane};
use i3tui_tiles::{Component, Keymaps, PaneView, Theme};
use i3tui_widgets::auth::{Login, LoginWidget, Logout, LogoutWidget, Passphrase};
use i3tui_widgets::chart::{Plot, PlotWidget, Series};
use i3tui_widgets::choice::{Choices, ChoicesWidget, Look, Pick};
use i3tui_widgets::datepick::{DatePicker, DatePickerWidget, RangePicker, RangePickerWidget};
use i3tui_widgets::dialog::{Dialog, DialogView};
use i3tui_widgets::fields::{FieldList, Layout};
use i3tui_widgets::form::{Field, Form, FormWidget};
use i3tui_widgets::gauge::{Gauge, GaugeView};
use i3tui_widgets::inspector::{Inspector, InspectorWidget};
use i3tui_widgets::list::{List, ListModel};
use i3tui_widgets::logview::{Level, Log, LogWidget};
use i3tui_widgets::miller::{MillerWidget, Previewer};
use i3tui_widgets::progress::{Bars, Progress};
use i3tui_widgets::sparks::{Sparks, SparksView};
use i3tui_widgets::spinner::{Spinner, SpinnerView, Style};
use i3tui_widgets::tasks::{Tasks, TasksWidget};
use i3tui_widgets::textarea::{TextArea, TextAreaWidget};
use i3tui_widgets::textview::{Document, ReaderWidget};
use i3tui_widgets::timeline::{Entry, Source, Timeline, TimelineView};
use i3tui_widgets::timer::{Clock, Timer};
use i3tui_widgets::toast::{Level as ToastLevel, Toasts, ToastsView};
use i3tui_widgets::tree::{Node, TreeSource, TreeWidget};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget as _;

/// The gallery's tabs, in order: each its name (a component) and what it
/// shows.
pub(crate) const TABS: [(&str, &str); 25] = [
    ("list", "a list: rows under headings, sorted"),
    ("fields", "a record's fields, in four layouts"),
    ("choices", "checkboxes, a radio group, a toggle"),
    ("textarea", "text edited with vim's keys"),
    ("date", "a day picked on a month"),
    ("range", "a range of days on two months"),
    ("form", "labelled fields, checked on submit"),
    ("tree", "nodes opened and closed"),
    ("log", "a log by level, filtered"),
    ("reader", "Markdown read and searched"),
    ("inspector", "a JSON value as a tree"),
    ("chart", "series as lines or bars"),
    ("browser", "a tree in Miller columns"),
    ("tasks", "work in the background"),
    ("progress", "progress bars"),
    ("clock", "a countdown in seven segments"),
    ("gauge", "readings against their range"),
    ("spinner", "work of no known length"),
    ("toasts", "notices in a corner"),
    ("dialog", "a confirm, over what is behind"),
    ("timeline", "entries on a time axis"),
    ("sparks", "sparklines, a series a line"),
    (
        "login",
        "a username and a hidden password (ada, open sesame); Enter logs in",
    ),
    ("lockout", "locked out after wrong tries, counting down"),
    ("logout", "a logout confirm, counting down"),
];

/// 2026-12-01, noon, UTC: the gallery's fixed now.
const NOON: i64 = 1_796_126_400;

/// A day, in seconds.
const DAY: i64 = 86_400;

/// A sample tree: folders of a project.
struct Project;

impl TreeSource for Project {
    fn children(&self, path: &[String]) -> Vec<Node> {
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        let (folders, files): (&[&str], &[&str]) = match path.as_slice() {
            [] => (&["crates", "docs"], &["Cargo.toml", "README.md"]),
            ["crates"] => (&["i3tui", "i3tui-kernel", "i3tui-widgets"], &[]),
            ["crates", _] => (&["src", "tests"], &["Cargo.toml", "README.md"]),
            ["crates", _, "src"] => (&[], &["chart.rs", "lib.rs", "list.rs", "tree.rs"]),
            ["crates", _, "tests"] => (&[], &["widgets.rs"]),
            ["docs"] => (&["kernel", "widgets"], &["index.md"]),
            ["docs", _] => (&[], &["index.md", "keys.md"]),
            _ => (&[], &[]),
        };
        let node = |branch: bool| move |name: &&str| Node::new(name, name, branch);
        folders
            .iter()
            .map(node(true))
            .chain(files.iter().map(node(false)))
            .collect()
    }
}

/// The browser's previews: a file's first lines.
struct Peek;

impl Previewer for Peek {
    fn preview(&self, path: &[String], node: &Node) -> Document {
        match node.key.as_str() {
            "README.md" => Document::markdown(&format!(
                "# {}\n\nLists, tables, forms, trees, logs and charts, a pane each.\n\n- `l` opens\n- `h` goes up\n",
                path.get(1).map_or("i3tui", String::as_str),
            )),
            "Cargo.toml" => Document::plain(
                "[package]\nname = \"i3tui-widgets\"\nedition = \"2024\"\n\n[dependencies]\nratatui = \"0.30\"\nserde_json = \"1\"\n",
            ),
            _ => Document::plain(&node.label),
        }
    }
}

/// The views that draw over a buffer alone, as gallery parts.
enum Show {
    Gauge,
    Spinner(Instant),
    Toasts(Toasts),
    Dialog(Dialog),
    Timeline(Timeline),
    Sparks(Sparks),
}

/// A [`Show`] drawn in the theme its pane is drawn in.
struct Shown {
    show: Show,
    theme: Theme,
}

impl From<Show> for Shown {
    fn from(show: Show) -> Self {
        Self {
            show,
            theme: Theme::default(),
        }
    }
}

impl<A: i3tui_tiles::App> Widget<A> for Shown {
    fn set_theme(&mut self, theme: &Theme) {
        self.theme = *theme;
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, _view: &PaneView<'_>) {
        let theme = self.theme;
        match &mut self.show {
            Show::Gauge => {
                let readings = [
                    Gauge::new("disk", 0.0, 100.0)
                        .unit("%")
                        .warn_at(80.0)
                        .danger_at(95.0)
                        .at(42.0),
                    Gauge::new("memory", 0.0, 100.0)
                        .unit("%")
                        .warn_at(80.0)
                        .danger_at(95.0)
                        .at(86.0),
                    Gauge::new("battery", 0.0, 100.0)
                        .unit("%")
                        .warn_at(20.0)
                        .danger_at(8.0)
                        .falling()
                        .at(6.0),
                ];
                for (y, gauge) in (area.y..area.bottom()).step_by(2).zip(&readings) {
                    GaugeView::new(gauge, &theme)
                        .render(Rect::new(area.x, y, area.width.min(50), 1), buf);
                }
            }
            Show::Spinner(start) => {
                let styles = [
                    (Style::Dots, "reading the feed"),
                    (Style::Circle, "indexing"),
                    (Style::Line, "exporting"),
                ];
                for (y, (style, label)) in (area.y..area.bottom()).zip(styles) {
                    let spinner = Spinner::new(style, *start);
                    SpinnerView::new(&spinner, &theme, *start)
                        .label(label)
                        .render(Rect::new(area.x, y, area.width, 1), buf);
                }
            }
            Show::Toasts(toasts) => ToastsView::new(toasts, &theme).render(area, buf),
            Show::Dialog(dialog) => DialogView::new(dialog, &theme).render(area, buf),
            Show::Timeline(timeline) => TimelineView::new(timeline, &theme).render(area, buf),
            Show::Sparks(sparks) => SparksView::new(sparks, &theme).render(area, buf),
        }
    }

    fn keymaps(&self) -> Keymaps {
        Keymaps::default()
    }
}

fn people() -> ListModel {
    let mut model = ListModel::new(
        ["name", "nationality", "born", "title"]
            .map(str::to_owned)
            .to_vec(),
    );
    let rows = [
        (
            "ada",
            ["Ada Okafor", "Nigeria", "1952", "Minister of Energy"],
        ),
        ("bo", ["Bo Lindqvist", "Sweden", "1968", "Port director"]),
        ("chen", ["Chen Wei", "China", "1975", "Shipping analyst"]),
        ("dara", ["Dara Byrne", "Ireland", "1981", "Union leader"]),
        ("elif", ["Elif Demir", "Turkey", "1979", "Trade envoy"]),
        ("joao", ["João Silva", "Brazil", "1966", "Mayor of Santos"]),
        ("kofi", ["Kofi Mensah", "Ghana", "1988", "Cocoa trader"]),
        (
            "lena",
            ["Lena Vogel", "Germany", "1972", "Freight economist"],
        ),
    ];
    model.set_rows(
        rows.iter()
            .map(|(key, cells)| ((*key).to_owned(), cells.map(str::to_owned).to_vec()))
            .collect(),
    );
    model
}

fn log() -> Log {
    let mut log = Log::new(1_000);
    for (level, text) in [
        (Level::Info, "feed connected: 4 sources"),
        (Level::Debug, "cache hit: quotes/PBR"),
        (Level::Info, "order placed: buy 200 PBR at 13.42"),
        (Level::Trace, "tick VALE 61.08 -> 61.12"),
        (Level::Warn, "slow query: 2.4 s on stories"),
        (Level::Info, "order filled: 200 PBR"),
        (Level::Error, "payment refused by the gateway"),
        (Level::Debug, "retrying in 5 s"),
        (Level::Warn, "Reuters feed late by 40 s"),
        (Level::Info, "invoice sent to Port of Santos"),
    ] {
        log.push(level, text);
    }
    log
}

/// Stories an hour on five topics, over a day.
fn sparks() -> Sparks {
    let day = |scale: f64, phase: f64| {
        (0..24)
            .map(|hour| {
                let wave = (f64::from(hour) / 4.0 + phase).sin().mul_add(scale, scale);
                (wave + f64::from(hour % 5)).round()
            })
            .collect()
    };
    Sparks::new(vec![
        ("energy".to_owned(), day(8.0, 0.0)),
        ("shipping".to_owned(), day(6.0, 2.0)),
        ("ports".to_owned(), day(4.0, 4.0)),
        ("coffee".to_owned(), day(2.0, 1.0)),
        ("cocoa".to_owned(), day(1.0, 3.0)),
    ])
}

/// Stories and their mentions an hour, over the day to noon, on a time
/// axis.
fn plot() -> Plot {
    let start = f64::from(u32::try_from(NOON - DAY).unwrap_or(0));
    let points = |scale: f64| {
        (0..=24)
            .map(|hour| {
                (
                    f64::from(3_600 * hour) + start,
                    (f64::from(hour) / 3.0).sin().mul_add(scale, scale * 2.0),
                )
            })
            .collect()
    };
    Plot::new(vec![
        Series::new("stories", points(5.0)),
        Series::new("mentions", points(12.0)),
    ])
    .time(0)
}

fn timeline() -> Timeline {
    let mut timeline = Timeline::new();
    let hours = |hours: i64| NOON + 3_600 * hours;
    let cells = |cells: &[&str]| cells.iter().map(|cell| (*cell).to_owned()).collect();
    timeline.set_sources(vec![
        Source {
            name: "stories".to_owned(),
            columns: vec!["title".to_owned()],
            entries: vec![
                Entry::at("s1", hours(-4), cells(&["Dockers walk out"])),
                Entry::at("s2", hours(-1), cells(&["Ships queue off Santos"])),
                Entry::at("s3", hours(22), cells(&["Strike talks resume"])),
                Entry::at("s4", hours(46), cells(&["Minister backs port deal"])),
                Entry::at("s5", hours(48), cells(&["Union calls off strike"])),
            ],
        },
        Source {
            name: "trades".to_owned(),
            columns: ["symbol", "side", "qty"].map(str::to_owned).to_vec(),
            entries: vec![
                Entry::at("t1", hours(-2), cells(&["PBR", "buy", "200"])),
                Entry::at("t2", hours(1), cells(&["VALE", "sell", "150"])),
                Entry::at("t3", hours(47), cells(&["PBR", "sell", "200"])),
            ],
        },
    ]);
    timeline.go_to(NOON - 3_600 * 12);
    timeline
}

/// The gallery's part `name`, as a pane: the input and listing parts
/// here, the others in [`views`].
pub(crate) fn part(name: &str) -> Option<Box<dyn Component>> {
    let theme = Theme::default();
    let today = NOON.div_euclid(i3tui_tiles::time::DAY);
    let pane = |title: &str, widget: Box<dyn Widget>| -> Box<dyn Component> {
        Box::new(WidgetPane::new(title, widget))
    };
    Some(match name {
        "list" => pane(name, Box::new(List::new(people(), theme))),
        "fields" => pane(
            name,
            Box::new(FieldList::new(
                [
                    ("name", "Ada Okafor"),
                    ("title", "Minister of Energy"),
                    ("nationality", "Nigeria"),
                    ("born", "1952-03-01"),
                    ("party", "Labour"),
                    ("office", "Abuja"),
                    ("languages", "English, Yoruba"),
                    ("in office", "since 2023"),
                ]
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .to_vec(),
                Layout::Grid,
                theme,
            )),
        ),
        "choices" => {
            let mut sources = Choices::new(["Reuters", "AP", "Bloomberg"], Pick::Many);
            sources.set_chosen(&["Reuters"]);
            let mut level = Choices::new(["error", "warn", "info"], Pick::One);
            level.set_chosen(&["warn"]);
            pane(
                name,
                Box::new(
                    Stack::new(Axis::Down)
                        .part(ChoicesWidget::new(sources, Look::Check, theme))
                        .part(ChoicesWidget::new(level, Look::Radio, theme))
                        .part(ChoicesWidget::new(
                            Choices::single("Live updates", true),
                            Look::Toggle,
                            theme,
                        )),
                ),
            )
        }
        "textarea" => pane(
            name,
            Box::new(TextAreaWidget::new(
                TextArea::new(
                    "Port strike, Santos\n\nThe dockers' union called it on November 20.\nShips wait off the coast, and coffee and soy\nexports are a week behind. Talks resume on\nMonday, the port says.",
                ),
                theme,
            )),
        ),
        "date" => pane(
            name,
            Box::new(DatePickerWidget::new(DatePicker::new(today), theme)),
        ),
        "range" => {
            let mut range = RangePicker::new(today);
            range.preset(7);
            pane(name, Box::new(RangePickerWidget::new(range, theme)))
        }
        "form" => pane(
            name,
            Box::new(FormWidget::new(
                Form::new(vec![
                    Field::text("name", "Name").required(),
                    Field::number("age", "Age", 0.0, 150.0),
                    Field::toggle("follow", "Follow", true),
                    Field::select("level", "Alerts", ["all", "important", "none"]),
                ]),
                theme,
            )),
        ),
        _ => return views(name),
    })
}

/// `widget` in a pane titled `title`.
fn as_pane(title: &str, widget: Box<dyn Widget>) -> Box<dyn Component> {
    Box::new(WidgetPane::new(title, widget))
}

/// The tree part: a few folders opened.
fn tree_part(name: &str, theme: Theme) -> Box<dyn Component> {
    let mut widget = TreeWidget::new(Project, theme);
    let tree = widget.tree();
    // crates, crates/i3tui-widgets and its src opened, the
    // cursor on lib.rs.
    for step in [0, 3, 1, 2] {
        tree.step(step);
        tree.open();
    }
    as_pane(name, Box::new(widget))
}

/// The browser part: in a crate, a file's preview showing.
fn browser_part(name: &str, theme: Theme) -> Box<dyn Component> {
    let mut widget = MillerWidget::new(Project, Peek, theme);
    let miller = widget.miller();
    // Into crates/i3tui-widgets, the cursor on its README.
    miller.enter();
    miller.step(2);
    miller.enter();
    miller.step(3);
    as_pane(name, Box::new(widget))
}

/// The tasks part: work done, running and failed.
fn tasks_part(name: &str, theme: Theme, start: Instant) -> Box<dyn Component> {
    let tasks = Tasks::default();
    let exported = tasks.start("Exporting trades.csv", Some(120), start);
    exported.set(120, start);
    exported.done();
    tasks
        .start("Indexing stories", Some(400), start)
        .set(100, start);
    let failed = tasks.start("Reading the Reuters feed", None, start);
    failed.fail("the service went away");
    tasks
        .start("Fetching quotes", Some(60), start)
        .set(42, start);
    as_pane(name, Box::new(TasksWidget::new(tasks, theme)))
}

/// The progress part: four bars part done.
fn progress_part(name: &str, theme: Theme, start: Instant) -> Box<dyn Component> {
    let bars = [
        ("Exporting", 40, 10),
        ("Indexing", 600, 450),
        ("Downloading quotes", 250, 60),
        ("Backing up", 100, 92),
    ]
    .map(|(label, total, done)| {
        let mut bar = Progress::new(label, Some(total), start);
        bar.set(done, start);
        bar
    });
    as_pane(name, Box::new(Bars::new(bars.to_vec(), theme)))
}

/// The gallery's views and the rest: part `name`, as a pane.
fn views(name: &str) -> Option<Box<dyn Component>> {
    let theme = Theme::default();
    let start = Instant::now();
    let pane = |title: &str, widget: Box<dyn Widget>| -> Box<dyn Component> {
        Box::new(WidgetPane::new(title, widget))
    };
    Some(match name {
        "tree" => tree_part(name, theme),
        "log" => pane(name, Box::new(LogWidget::new(log(), theme))),
        "reader" => pane(
            name,
            Box::new(ReaderWidget::new(
                Document::markdown(
                    "# The gallery\n\nEvery widget of *i3tui-widgets*, a tab each.\n\n- `Tab` the next part\n- `/` searches\n",
                ),
                theme,
            )),
        ),
        "inspector" => {
            let mut inspector = Inspector::new(serde_json::json!({
                "title": "Minister backs port deal",
                "sources": 6,
                "topics": ["energy", "shipping"],
                "author": { "name": "Bo Lindqvist", "desk": "Stockholm" },
                "market": { "symbol": "PBR", "change": -1.8 },
            }));
            inspector.open_all();
            pane(name, Box::new(InspectorWidget::new(inspector, theme)))
        }
        "chart" => pane(name, Box::new(PlotWidget::new(plot(), theme))),
        "browser" => browser_part(name, theme),
        "tasks" => tasks_part(name, theme, start),
        "progress" => progress_part(name, theme, start),
        "clock" => {
            let mut timer = Timer::countdown(Duration::from_secs(90), start);
            timer.pause(start);
            pane(name, Box::new(Clock::new(timer, theme)))
        }
        "gauge" => pane(name, Box::new(Shown::from(Show::Gauge))),
        "spinner" => pane(name, Box::new(Shown::from(Show::Spinner(start)))),
        "toasts" => {
            let mut toasts = Toasts::default();
            toasts.push(ToastLevel::Ok, "saved", start);
            toasts.push(ToastLevel::Warning, "the server is slow to answer", start);
            toasts.push(ToastLevel::Error, "the Reuters feed went away", start);
            pane(name, Box::new(Shown::from(Show::Toasts(toasts))))
        }
        "dialog" => pane(
            name,
            Box::new(Shown::from(Show::Dialog(
                Dialog::confirm("Delete", "Delete Ada Okafor? It cannot be undone.").dangerous(),
            ))),
        ),
        "timeline" => pane(name, Box::new(Shown::from(Show::Timeline(timeline())))),
        "sparks" => pane(name, Box::new(Shown::from(Show::Sparks(sparks())))),
        "login" | "lockout" => {
            // The passphrase kept as a hash, as an application would.
            let kept = Passphrase::new("open sesame").ok()?;
            let check = move |user: &str, secret: &str| user == "ada" && kept.verify(secret);
            let mut login = Login::new("Login");
            if name == "lockout" {
                login = login.with_user("ada");
                for _ in 0..3 {
                    login.type_str("guess");
                    let _ = login.submit(start, |_, _| false);
                }
            }
            pane(name, Box::new(LoginWidget::new(login, check, theme)))
        }
        "logout" => pane(
            name,
            Box::new(LogoutWidget::new(
                Logout::new("ada")
                    .with_message("Your panes keep running; log in again to see them.")
                    .after(Duration::from_secs(60), start),
                theme,
            )),
        ),
        _ => return None,
    })
}
