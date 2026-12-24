//! The menu of a List or a `StreamTable`: its columns, its sort, how it looks,
//! and what feeds it and where it exports to. Each takes the tabs it
//! wants. See the Menu part of docs/components/table.md.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use i3tui_kernel::{
    Callback, Component, Cx, Element, Handled, KeyCode, KeyEvent, Text, element, leaf,
};
use i3tui_rows::Model;
use i3tui_theme::Role;
use ratatui_core::layout::Rect;

use super::actions::Lines;
use super::feed::Feed;
use super::marks::styling;
use super::out::{Format, export};
use crate::base::{Column, Skin};
use crate::input::Input;
use crate::layer::{Anchor, Floating, Place, Placement, Want, Z, panel, use_layer};
use crate::list::{Dir, Numbers};
use crate::tabs::Tabs;
use i3tui_text::cells::{CellStr, width};

/// The menu's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    /// Each column, shown or hidden, in order.
    Columns,
    Sort,
    /// How a List's rows look.
    View,
    /// The source's alerts, newest first.
    Alerts,
    Sources,
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::Columns,
        Self::Sort,
        Self::View,
        Self::Alerts,
        Self::Sources,
    ];

    fn place(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Columns => "Columns",
            Self::Sort => "Sort",
            Self::View => "View",
            Self::Alerts => "Alerts",
            Self::Sources => "Sources",
        }
    }
}

/// Times the `new` tag cycles through.
const NEW_FOR: [u64; 4] = [2, 4, 10, 30];

/// The rows of the Sources tab before its exports.
const INFO: usize = 6;

/// The formats the Sources tab exports, in its order.
const FORMATS: [(Format, &str); 3] = [
    (Format::Csv, "csv"),
    (Format::Json, "json"),
    (Format::JsonLines, "jsonl"),
];

/// The most rows a tab shows at once.
const MOST: usize = 12;

/// What a key or a click on the menu did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// Nothing: the List may use the key.
    No,
    /// The menu used it and stays.
    Held,
    /// The menu closed.
    Close,
    /// The menu stays and the List takes the keys back.
    Back,
    /// Row `.1` of tab `.0` was picked.
    Pick(Tab, usize),
    /// Row `.1` of tab `.0` moves a place earlier (`.2`) or later.
    Shift(Tab, usize, bool),
    /// An export row was picked.
    Export(Format),
    /// Input `.0` on the Sources tab was picked, or asked to be edited
    /// (`.1`, with `e`).
    Input(usize, bool),
}

/// An open menu, kept between frames.
pub(crate) struct Menu {
    /// The tabs it has, in order.
    tabs: &'static [Tab],
    tab: Tab,
    /// Each tab's cursor, by its place in [`Tab::ALL`].
    on: [usize; 5],
    /// What it opens beside, on screen.
    at: Rect,
    path: String,
    format: Format,
    /// What the last export did, and whether it worked.
    said: Option<(String, bool)>,
    /// The path's Input has the keys.
    typing: bool,
    /// Counts the asks for the Input's focus.
    ask: u64,
    /// The notes and the inputs the Sources tab lists, as many as the
    /// host gave.
    pub(crate) extra: (usize, usize),
}

/// The fields a List can sort and show by: each column's key and name.
/// A row's styling isn't one.
pub(crate) fn fields(model: &Model) -> Vec<(String, String)> {
    model
        .columns()
        .iter()
        .filter(|c| c.key != "key" && !styling(&c.key))
        .map(|c| (c.key.clone(), c.name.clone()))
        .collect()
}

impl Menu {
    /// On tab `tab`, if it has it.
    pub(crate) fn show_tab(&mut self, tab: Tab) {
        if self.tabs.contains(&tab) {
            self.tab = tab;
            self.typing = false;
        }
    }

    /// A menu of `tabs`, open on the first, beside `at`.
    pub(crate) fn open(at: Rect, tabs: &'static [Tab]) -> Self {
        Self {
            tabs,
            tab: tabs.first().copied().unwrap_or(Tab::Sort),
            on: [0; 5],
            at,
            path: String::new(),
            format: Format::Csv,
            said: None,
            typing: false,
            ask: 0,
            extra: (0, 0),
        }
    }

    /// Shows tab `at`, by its place in the menu.
    pub(crate) fn show(&mut self, at: usize) {
        if let Some(tab) = self.tabs.get(at) {
            self.tab = *tab;
            self.typing = false;
        }
    }

    /// How many rows the tab shown has.
    fn len(&self, model: &Model) -> usize {
        match self.tab {
            Tab::Columns => model.order().len(),
            Tab::Sort => fields(model).len() + 1,
            Tab::View => 3,
            Tab::Alerts => model.alerts.len().max(1),
            Tab::Sources => self.exports() + FORMATS.len(),
        }
    }

    /// Where the Sources tab's inputs start: after the notes and facts.
    fn inputs(&self) -> usize {
        self.extra.0 + INFO
    }

    /// Where the Sources tab's exports start.
    fn exports(&self) -> usize {
        self.inputs() + self.extra.1
    }

    /// The input row `at` is, on the Sources tab.
    fn input_at(&self, at: usize) -> Option<usize> {
        let n = at.checked_sub(self.inputs())?;
        (self.tab == Tab::Sources && n < self.extra.1).then_some(n)
    }

    /// Moves to the next tab, or the one before, round the ends.
    fn step(&mut self, forward: bool) {
        let n = self.tabs.len().max(1);
        let at = self.tabs.iter().position(|t| *t == self.tab).unwrap_or(0);
        self.show(if forward {
            (at + 1) % n
        } else {
            (at + n - 1) % n
        });
    }

    /// The format of the export row the cursor is on, if it's on one.
    fn sync(&mut self) {
        let on = self.on[self.tab.place()];
        if self.tab == Tab::Sources
            && let Some((format, _)) = on.checked_sub(self.exports()).and_then(|n| FORMATS.get(n))
        {
            self.format = *format;
        }
    }

    /// A key while the menu is open. `j`, `k` and the arrows move, `h`
    /// and `l` change tabs, Enter picks, `p` types the export's path, Esc
    /// closes. On the Columns tab `h` and `l` move the column and `Space`
    /// picks it too. Tab and Shift+Tab go between the rows and the
    /// export's path on the Sources tab, and stay put on the others, so
    /// Tab reaches each field and never changes what's shown.
    /// `in_path` says the key came from the path's field, which has the
    /// focus then.
    pub(crate) fn key(&mut self, key: &KeyEvent, model: &Model, in_path: bool) -> Act {
        self.typing = in_path;
        let none = key.mods.is_empty();
        if key.code == KeyCode::Esc {
            if self.typing {
                self.typing = false;
                return Act::Back;
            }
            return Act::Close;
        }
        if key.code == KeyCode::BackTab || key.code == KeyCode::Tab && none {
            if self.typing {
                self.typing = false;
                return Act::Back;
            }
            if self.tab == Tab::Sources {
                self.typing = true;
                self.ask += 1;
            }
            return Act::Held;
        }
        let back = std::mem::take(&mut self.typing);
        let columns = self.tab == Tab::Columns;
        let last = self.len(model).saturating_sub(1);
        let act = match key.code {
            KeyCode::Char(c @ ('h' | 'l')) if none && columns => {
                let on = &mut self.on[self.tab.place()];
                let at = *on;
                let earlier = c == 'h';
                *on = if earlier {
                    at.saturating_sub(1)
                } else {
                    (at + 1).min(last)
                };
                Act::Shift(Tab::Columns, at, earlier)
            }
            KeyCode::Char(' ') if none && columns => self.pick(self.on[self.tab.place()]),
            KeyCode::Right | KeyCode::Char('l') if none => {
                self.step(true);
                Act::Held
            }
            KeyCode::Left | KeyCode::Char('h') if none => {
                self.step(false);
                Act::Held
            }
            KeyCode::Char('j') | KeyCode::Down if none => {
                let on = &mut self.on[self.tab.place()];
                *on = (*on + 1).min(last);
                self.sync();
                Act::Held
            }
            KeyCode::Char('k') | KeyCode::Up if none => {
                let on = &mut self.on[self.tab.place()];
                *on = on.saturating_sub(1);
                self.sync();
                Act::Held
            }
            KeyCode::Enter if none => self.pick(self.on[self.tab.place()]),
            KeyCode::Char('e') if none && self.input_at(self.on[self.tab.place()]).is_some() => {
                let at = self.on[self.tab.place()];
                self.input_at(at).map_or(Act::Held, |n| Act::Input(n, true))
            }
            KeyCode::Char('p') if none && self.tab == Tab::Sources => {
                self.typing = true;
                self.ask += 1;
                Act::Held
            }
            _ => Act::No,
        };
        // A key the Input let go by gives the List the keys back.
        if back && !self.typing && matches!(act, Act::Held | Act::No) {
            Act::Back
        } else {
            act
        }
    }

    /// Picks row `at` of the tab shown.
    pub(crate) fn pick(&mut self, at: usize) -> Act {
        self.on[self.tab.place()] = at;
        self.sync();
        if self.tab != Tab::Sources {
            return Act::Pick(self.tab, at);
        }
        if let Some(n) = self.input_at(at) {
            return Act::Input(n, false);
        }
        match at.checked_sub(self.exports()).and_then(|n| FORMATS.get(n)) {
            Some((format, _)) => Act::Export(*format),
            None => Act::Held,
        }
    }

    /// What was typed in the path.
    pub(crate) fn typed(&mut self, path: String) {
        self.path = path;
    }

    /// The format an Enter in the path saves as.
    pub(crate) fn format(&self) -> Format {
        self.format
    }

    /// Writes `model`'s rows to the path as `format`, and keeps what
    /// came of it to show.
    pub(crate) fn save(&mut self, model: &mut Model, format: Format) {
        self.format = format;
        if self.path.trim().is_empty() {
            self.said = Some(("Type a path first".to_owned(), false));
            self.typing = true;
            self.ask += 1;
            return;
        }
        self.said = Some(match write(model, format, &self.path) {
            Ok(said) => (said, true),
            Err(said) => (said, false),
        });
    }

    /// What the menu draws this frame.
    /// What it shows, beside the component now in `area`.
    pub(crate) fn shown(&self, facts: &Facts<'_>, area: Rect) -> Shown {
        let fields = fields(facts.model);
        let model = facts.model;
        let columns: Vec<(String, String)> = model
            .order()
            .iter()
            .filter_map(|key| model.column(key))
            .map(|c| {
                let word = if model.is_hidden(&c.key) { "off" } else { "on" };
                (c.name.clone(), word.to_owned())
            })
            .collect();
        let lit: Vec<Option<bool>> = columns.iter().map(|(_, word)| Some(word == "on")).collect();
        let on = |tab: Tab| self.on[tab.place()];

        let current = facts.sort.filter(|(path, _)| !path.is_empty());
        let mut sort: Vec<(String, String)> = fields
            .iter()
            .map(|(key, name)| {
                let way = match current {
                    Some((path, dir)) if path.len() == 1 && path[0] == *key => way(*dir),
                    _ => "",
                };
                (name.clone(), way.to_owned())
            })
            .collect();
        sort.push((
            "Default order".to_owned(),
            if current.is_none() { "on" } else { "" }.to_owned(),
        ));
        let sorted = match current {
            Some((path, dir)) => format!("Sorted by {} {}", name_of(facts.model, path), way(*dir)),
            None => match facts.model.time_field().filter(|_| facts.time_first) {
                Some(time) => format!("Sorted by {time}, newest first"),
                None => "Not sorted".to_owned(),
            },
        };

        let reason = |why: &Option<String>| match why {
            Some(why) if width(why).get() > 28 => {
                format!("{}…", CellStr::new(why).cut(27).as_str())
            }
            Some(why) => why.clone(),
            None => "none".to_owned(),
        };
        let (skipped, clashes) = (facts.skipped, facts.clashes);
        let mut sources = facts.notes.to_vec();
        sources.extend([
            ("Status".to_owned(), status(facts.feed).to_owned()),
            ("Lines read".to_owned(), facts.read.to_string()),
            ("Lines skipped".to_owned(), skipped.0.to_string()),
            ("Last skipped".to_owned(), reason(&skipped.1)),
            ("Actions left out".to_owned(), clashes.0.to_string()),
            ("Last left out".to_owned(), reason(&clashes.1)),
        ]);
        sources.extend(facts.inputs.iter().map(|input| {
            let mark = if input.live { "● " } else { "" };
            (format!("{mark}{}", input.name), input.detail.clone())
        }));
        sources.extend(
            FORMATS
                .iter()
                .map(|(_, name)| (format!("Export as {name}"), String::new())),
        );

        let alerts = alert_rows(model);
        let name = FORMATS
            .iter()
            .find(|(f, _)| *f == self.format)
            .map_or("csv", |(_, name)| name);
        let panes = self
            .tabs
            .iter()
            .map(|tab| {
                let pane = match tab {
                    Tab::Columns => {
                        Pane::new("Shown and hidden".to_owned(), columns.clone(), on(*tab))
                            .lit(&lit)
                    }
                    Tab::Sort => Pane::new(sorted.clone(), sort.clone(), on(*tab)),
                    Tab::View => {
                        Pane::new("How the rows look".to_owned(), facts.view.clone(), on(*tab))
                    }
                    Tab::Alerts => Pane::new("Newest first".to_owned(), alerts.clone(), on(*tab)),
                    Tab::Sources => Pane::new("The source".to_owned(), sources.clone(), on(*tab)),
                };
                (*tab, pane)
            })
            .collect();
        Shown {
            tab: self.tabs.iter().position(|t| *t == self.tab).unwrap_or(0),
            panes,
            path: self.path.clone(),
            help: format!("Enter saves as {name}, p types the path"),
            said: self.said.clone(),
            ask: self.ask,
            at: crate::layer::on_screen(self.at, area),
        }
    }
}

/// What the menu shows, from the List or the `StreamTable`.
pub(crate) struct Facts<'a> {
    pub(crate) model: &'a Model,
    pub(crate) sort: Option<&'a (Vec<String>, Dir)>,
    /// Whether the rows go newest first with no sort.
    pub(crate) time_first: bool,
    /// The View tab's rows, for a menu that has it.
    pub(crate) view: Vec<(String, String)>,
    pub(crate) feed: &'a Feed,
    pub(crate) read: u64,
    pub(crate) skipped: &'a (u64, Option<String>),
    /// Schema actions left out for a key the List keeps, and the last
    /// one's reason.
    pub(crate) clashes: &'a (u64, Option<String>),
    /// Lines the host adds to the Sources tab, above the facts.
    pub(crate) notes: &'a [(String, String)],
    /// The programs feeding it, as the host lists them.
    pub(crate) inputs: &'a [super::control::Input],
}

/// The Alerts tab's rows: newest first, or one saying there are none.
fn alert_rows(model: &Model) -> Vec<(String, String)> {
    let mut alerts: Vec<(String, String)> = model
        .alerts
        .iter()
        .rev()
        .map(|alert| (format!("{}  {}", alert.at, alert.text), alert.level.clone()))
        .collect();
    if alerts.is_empty() {
        alerts.push(("No alerts".to_owned(), String::new()));
    }
    alerts
}

/// The word for a sort's way.
fn way(dir: Dir) -> &'static str {
    match dir {
        Dir::Asc => "up",
        Dir::Desc => "down",
    }
}

/// A numbers setting in words.
pub(crate) fn numbers_word(numbers: Numbers) -> &'static str {
    match numbers {
        Numbers::Off => "off",
        Numbers::On => "on",
        Numbers::Relative => "relative",
    }
}

/// The setting after `numbers`.
pub(crate) fn next_numbers(numbers: Numbers) -> Numbers {
    match numbers {
        Numbers::Off => Numbers::On,
        Numbers::On => Numbers::Relative,
        Numbers::Relative => Numbers::Off,
    }
}

/// The `new` tag's time after `time`: the next one up, then off.
pub(crate) fn next_new_for(time: Duration) -> Duration {
    NEW_FOR
        .iter()
        .map(|s| Duration::from_secs(*s))
        .find(|s| *s > time)
        .unwrap_or(Duration::ZERO)
}

/// A field by its column's name, or its path in dots.
pub(crate) fn name_of(model: &Model, path: &[String]) -> String {
    match path {
        [] => "none".to_owned(),
        [one] => model
            .column(one)
            .map_or_else(|| one.clone(), |c| c.name.clone()),
        _ => path.join("."),
    }
}

/// What feeds the rows, in a word.
fn status(feed: &Feed) -> &'static str {
    match feed {
        Feed::Rows(_) => "rows from code",
        Feed::JsonLines(_) | Feed::Stream(_) | Feed::Pushed(_) | Feed::Source(_) => "live",
    }
}

/// `path` with a leading `~` made `$HOME`.
fn expand(path: &str) -> Result<PathBuf, String> {
    let Some(rest) = path.strip_prefix('~') else {
        return Ok(PathBuf::from(path));
    };
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .ok_or("There's no HOME to put ~ for")?;
    match rest.strip_prefix('/') {
        Some(rest) => Ok(PathBuf::from(home).join(rest)),
        None if rest.is_empty() => Ok(PathBuf::from(home)),
        // `~name` is another user's, which isn't looked up.
        None => Ok(PathBuf::from(path)),
    }
}

/// Writes the rows to `path`, and says what it did.
fn write(model: &mut Model, format: Format, path: &str) -> Result<String, String> {
    let target = expand(path.trim())?;
    let shown = target.display();
    let file = File::create(&target).map_err(|e| format!("Couldn't write {shown}: {e}"))?;
    let mut out = BufWriter::new(file);
    export(model, format, &mut out)
        .and_then(|()| out.flush())
        .map_err(|e| format!("Couldn't write {shown}: {e}"))?;
    Ok(format!("Wrote {} rows to {shown}", model.len()))
}

/// One tab's lines: a title, and a window of rows round the cursor.
#[derive(Clone, Debug, PartialEq)]
struct Pane {
    title: String,
    rows: Vec<(String, String)>,
    /// Rows lit green for on and red for off.
    lit: Vec<Option<bool>>,
    on: usize,
    /// The place in the tab of the first row shown.
    start: usize,
}

impl Pane {
    fn new(title: String, rows: Vec<(String, String)>, on: usize) -> Self {
        let start = (on + 1).saturating_sub(MOST);
        Self {
            title,
            rows: rows.into_iter().skip(start).take(MOST).collect(),
            lit: Vec::new(),
            on: on - start,
            start,
        }
    }

    fn lit(mut self, lit: &[Option<bool>]) -> Self {
        self.lit = lit.iter().skip(self.start).take(MOST).copied().collect();
        self
    }
}

/// The menu as drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shown {
    tab: usize,
    panes: Vec<(Tab, Pane)>,
    path: String,
    help: String,
    said: Option<(String, bool)>,
    ask: u64,
    at: Rect,
}

#[derive(Clone, PartialEq)]
struct Props {
    shown: Option<Shown>,
    on_tab: Callback<usize>,
    on_pick: Callback<usize>,
    on_close: Callback<()>,
    on_key: Callback<KeyEvent>,
    on_type: Callback<String>,
    on_save: Callback<String>,
}

/// The menu for `shown`, or nothing. A tab chosen calls `on_tab`, a click
/// on a row `on_pick` with its place, a click away `on_close`, a key the
/// panel doesn't use `on_key`, the path's text `on_type`, and Enter in it
/// `on_save`.
pub(crate) fn menu_panel(
    shown: Option<Shown>,
    on_tab: Callback<usize>,
    on_pick: Callback<usize>,
    on_close: Callback<()>,
    on_key: Callback<KeyEvent>,
    (on_type, on_save): (Callback<String>, Callback<String>),
) -> Element {
    // Closed, it's hidden, so it doesn't sit over the List's rows and
    // take their clicks.
    let closed = shown.is_none();
    element(
        Panel,
        Props {
            shown,
            on_tab,
            on_pick,
            on_close,
            on_key,
            on_type,
            on_save,
        },
    )
    .hidden(closed)
}

/// The widest the panel grows.
const WIDEST: u16 = 52;

struct Panel;

impl Component for Panel {
    type Props = Props;

    fn render(&self, cx: &mut Cx, p: &Props) -> Element {
        let skin = Skin::of(cx);
        let layer = use_layer(cx);
        let Some(shown) = &p.shown else {
            return layer.hide();
        };
        let lines = |pane: &Pane| {
            let lines = Lines::of(&skin, pane.title.clone(), pane.rows.clone(), pane.on)
                .lit(pane.lit.clone());
            lines.leaf(pane.start, p.on_pick.clone())
        };
        let on_tab = p.on_tab.clone();
        let mut tabs = Tabs::new()
            .steered()
            .selected(shown.tab)
            .on_change(move |at| on_tab.call(at));
        for (tab, pane) in &shown.panes {
            if *tab != Tab::Sources {
                tabs = tabs.tab(tab.label(), lines(pane));
                continue;
            }
            let mut sources = vec![lines(pane)];
            sources.push(element(
                Path,
                PathProps {
                    value: shown.path.clone(),
                    help: shown.help.clone(),
                    ask: shown.ask,
                    on_type: p.on_type.clone(),
                    on_save: p.on_save.clone(),
                },
            ));
            if let Some((said, ok)) = &shown.said {
                let role = if *ok { Role::Ok } else { Role::Danger };
                sources.push(leaf(
                    Text::new(said.clone()).style(skin.ink(skin.role(role))),
                ));
            }
            tabs = tabs.tab(tab.label(), Column::of(sources));
        }
        let place = Place {
            anchor: Anchor::Beside(shown.at, Placement::Below),
            width: Want::Measure(WIDEST),
            height: Want::Measure(u16::MAX),
        };
        let mut floating = Floating::new(panel(&skin, skin.glow(), tabs.into()), place);
        floating.backdrop = true;
        floating.dim = false;
        floating.on_backdrop = Some(p.on_close.clone());
        // Keys the Input or the tabs let go by come here.
        let on_key = p.on_key.clone();
        floating.on_key = Some(Rc::new(move |key: &KeyEvent| {
            on_key.call(*key);
            Handled::Yes
        }));
        layer.show(Z::Panel, floating)
    }
}

#[derive(Clone, PartialEq)]
struct PathProps {
    value: String,
    help: String,
    ask: u64,
    on_type: Callback<String>,
    on_save: Callback<String>,
}

/// The export path's Input, taking focus each time `ask` goes up.
struct Path;

impl Component for Path {
    type Props = PathProps;

    fn render(&self, cx: &mut Cx, p: &PathProps) -> Element {
        let focus = cx.use_focus();
        let asked = cx.use_ref(|| p.ask);
        if *asked.borrow() != p.ask {
            *asked.borrow_mut() = p.ask;
            focus.request();
        }
        let (typed, saved) = (p.on_type.clone(), p.on_save.clone());
        Input::new(p.value.clone())
            .label("Save to")
            .help(p.help.clone())
            .placeholder("~/rows.csv")
            .floating(true)
            .on_change(move |text| typed.call(text))
            .on_submit(move |text| saved.call(text))
            .into()
    }
}
