//! `StreamTable`: live rows in columns, on the same row engine as List. See
//! docs/components/table.md.

use std::io::{Read, Write};
use std::rc::Rc;
use std::time::Duration;

use futures_core::Stream;
use i3tui_fdc3::Channel;
use i3tui_kernel::{
    Callback, Canvas, Draw, DrawCx, Element, Limits, PartId, Policy, Size, element,
};
use i3tui_theme::Tone;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;
use serde_json::{Map, Value, json};

use crate::base::{Common, Outline, Shrink, common_options, write, write_fit};
use crate::card::Border;
use crate::list::{Dir, HEADER, ROW};
use crate::rows::{Changes, Feed, ListEvent, TableControl, Taps, Writer, on_channel};
use i3tui_kernel::KeyAction;
use i3tui_text::cells::width;

/// One column of a [`StreamTable`]: its heading, what it holds, its width and
/// its colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub(crate) key: String,
    pub(crate) name: String,
    pub(crate) kind: &'static str,
    pub(crate) width: Option<u16>,
    pub(crate) fill: bool,
    pub(crate) priority: u8,
    /// What a pick column's cells may hold, in order.
    pub(crate) options: Vec<String>,
    trend: bool,
    sign: bool,
    tone: Option<Tone>,
}

impl Column {
    /// A column of text headed `name`. Its key is `name` in lower case.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            key: name.to_lowercase(),
            name,
            kind: "string",
            width: None,
            fill: false,
            priority: 1,
            options: Vec::new(),
            trend: false,
            sign: false,
            tone: None,
        }
    }

    /// A column of numbers: right-aligned and sorted as numbers.
    #[must_use]
    pub fn number(name: impl Into<String>) -> Self {
        Self {
            kind: "number",
            ..Self::new(name)
        }
    }

    /// A column of times, sorted by when they are.
    #[must_use]
    pub fn time(name: impl Into<String>) -> Self {
        Self {
            kind: "time",
            ..Self::new(name)
        }
    }

    /// A column of yes or no, shown `[x]` and `[ ]`. In a
    /// [`DataTable`](crate::DataTable) that edits, Enter or Space on a
    /// cell turns it over.
    #[must_use]
    pub fn check(name: impl Into<String>) -> Self {
        Self {
            kind: "bool",
            ..Self::new(name)
        }
    }

    /// A column of dates, written `2026-12-22`. In a
    /// [`DataTable`](crate::DataTable) that edits, a cell takes only a
    /// date, or nothing.
    #[must_use]
    pub fn date(name: impl Into<String>) -> Self {
        Self {
            kind: "date",
            ..Self::new(name)
        }
    }

    /// A column whose cells hold one of `options`. In a
    /// [`DataTable`](crate::DataTable) that edits, a cell being edited
    /// goes through them: Space or Right the next, Left the one before,
    /// a letter the next starting with it.
    #[must_use]
    pub fn pick<I, S>(name: impl Into<String>, options: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            kind: "pick",
            options: options.into_iter().map(Into::into).collect(),
            ..Self::new(name)
        }
    }

    /// The field of each row it shows. `name` in lower case by default.
    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Always this many cells wide. As wide as its widest cell by default.
    #[must_use]
    pub fn width(mut self, cells: u16) -> Self {
        self.width = Some(cells);
        self
    }

    /// Takes the room the other columns leave.
    #[must_use]
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Which columns go first when it's narrow: the highest number goes
    /// first, and 1, the default, never does.
    #[must_use]
    pub fn priority(mut self, n: u8) -> Self {
        self.priority = n.max(1);
        self
    }

    /// Marks each change of a cell's number with `▲` or `▼`, and flashes
    /// the cell.
    #[must_use]
    pub fn trend(mut self, on: bool) -> Self {
        self.trend = on;
        self
    }

    /// Above nought in the up colour, below it in the down colour.
    #[must_use]
    pub fn sign(mut self, on: bool) -> Self {
        self.sign = on;
        self
    }

    /// Every cell in `tone`, like a book's bids and asks.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The column as a schema names it.
    fn schema(&self) -> Value {
        let mut column = json!({ "key": self.key, "name": self.name, "type": self.kind });
        if self.trend {
            column["trend"] = json!(true);
        }
        if self.sign {
            column["sign"] = json!(true);
        }
        if let Some(tone) = self.tone {
            column["tone"] = json!(tone.name());
        }
        column
    }
}

/// What an action does each time it runs.
#[derive(Clone, Debug, PartialEq)]
enum Does {
    Run,
    Toggle(String),
    Cycle(String, Vec<String>),
}

/// An action on a row of a [`StreamTable`], run from its actions panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    name: String,
    does: Does,
    form: Option<Value>,
    intent: Option<String>,
    when: Option<Value>,
}

impl Action {
    /// An action called `name` that runs at once, or after its form.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            does: Does::Run,
            form: None,
            intent: None,
            when: None,
        }
    }

    /// An action that's on or off for each row, read from the row's field
    /// of `name` in lower case, or the one [`Action::field`] names.
    #[must_use]
    pub fn toggle(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            does: Does::Toggle(name.to_lowercase()),
            ..Self::new(name)
        }
    }

    /// An action that steps each row through `states`, read from its
    /// field as [`Action::toggle`] does.
    #[must_use]
    pub fn cycle(name: impl Into<String>, states: impl IntoIterator<Item = &'static str>) -> Self {
        let name = name.into();
        let states = states.into_iter().map(ToOwned::to_owned).collect();
        Self {
            does: Does::Cycle(name.to_lowercase(), states),
            ..Self::new(name)
        }
    }

    /// The row's field a toggle or a cycle keeps its state in.
    #[must_use]
    pub fn field(mut self, field: impl Into<String>) -> Self {
        match &mut self.does {
            Does::Toggle(f) | Does::Cycle(f, _) => *f = field.into(),
            Does::Run => {}
        }
        self
    }

    /// Asks with a form first, its fields in the schema's format.
    #[must_use]
    pub fn form(mut self, fields: Value) -> Self {
        self.form = Some(fields);
        self
    }

    /// The FDC3 intent it names, like `ViewChart`, sent with its event.
    #[must_use]
    pub fn intent(mut self, intent: impl Into<String>) -> Self {
        self.intent = Some(intent.into());
        self
    }

    /// Offered only on rows whose `field` is `is`, a value or a list.
    #[must_use]
    pub fn when(mut self, field: &str, is: impl Into<Value>) -> Self {
        self.when = Some(json!({ "field": field, "is": is.into() }));
        self
    }

    /// The action as a schema names it, under `key`.
    fn schema(&self, key: char) -> Value {
        let mut action = Map::new();
        action.insert("key".to_owned(), json!(key.to_string()));
        action.insert("name".to_owned(), json!(self.name));
        match &self.does {
            Does::Run => {}
            Does::Toggle(field) => {
                action.insert("toggle".to_owned(), json!(field));
            }
            Does::Cycle(field, states) => {
                action.insert(
                    "cycle".to_owned(),
                    json!({ "field": field, "states": states }),
                );
            }
        }
        for (name, value) in [
            ("fields", self.form.clone()),
            ("intent", self.intent.clone().map(Value::String)),
            ("when", self.when.clone()),
        ] {
            if let Some(value) = value {
                action.insert(name.to_owned(), value);
            }
        }
        Value::Object(action)
    }
}

/// Which way up and down are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Colours {
    /// Up green, down red.
    #[default]
    GreenUp,
    /// Up red, down green, as markets in China, Japan and Korea draw them.
    RedUp,
    /// Up blue, down orange, for traders who can't tell green from red.
    BlueOrange,
}

/// When a live sort is made again. Until then rows hold their places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Resort {
    /// Every so often.
    Every(Duration),
    /// Only when you press `S`.
    OnKey,
    /// On every change, so rows move as they change.
    Live,
}

impl Default for Resort {
    fn default() -> Self {
        Self::Every(Duration::from_secs(3))
    }
}

/// When the headings show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Headings {
    /// Only while the table has the focus.
    #[default]
    WhenFocused,
    /// Always.
    Always,
    /// Never: the rows take their line.
    Never,
}

/// How the headings are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Case {
    /// In upper case.
    #[default]
    Upper,
    /// As the columns are named.
    AsGiven,
}

/// Rows and columns of live data streamed in from a script, a service
/// or a plug-in (`.source(name)`), stdin or a channel, that you sort,
/// search, act on and move through. Only the rows in view are drawn. For
/// rows that live in a service you query a page at a time, see
/// `DataTable`.
#[derive(Clone)]
pub struct StreamTable {
    props: Props,
    actions: Vec<(char, Action)>,
    channel: Option<Channel>,
    common: Common,
}

/// The parts a `StreamTable` can leave out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
// Each is a part shown or left out, on its own.
#[allow(clippy::struct_excessive_bools)]
struct Parts {
    bar: bool,
    menu: bool,
    actions: bool,
    /// The scroll track down the right edge.
    scrollbar: bool,
}

#[derive(Clone, PartialEq)]
struct Props {
    feed: Feed,
    columns: Rc<[Column]>,
    /// Applied before the feed: the code's columns and actions, or the
    /// one given.
    schema: Option<Value>,
    title: Option<String>,
    sort: Option<(String, Dir)>,
    multi: bool,
    border: Border,
    headings: Headings,
    case: Case,
    parts: Parts,
    colours: Colours,
    resort: Resort,
    group: Option<String>,
    nest: Option<String>,
    nest_count: Option<String>,
    pin: usize,
    /// The column the cursor starts in, by key.
    start_column: Option<String>,
    keep: Option<usize>,
    buffer: i3tui_kernel::Stream,
    taps: Taps,
    events_to: Option<Writer>,
    /// Its id, for its config section.
    id: Option<String>,
    on_event: Option<Callback<ListEvent>>,
    on_position: Option<Callback<(usize, usize)>>,
    on_select: Option<Callback<String>>,
    on_pick: Option<Callback<String>>,
    on_choose: Option<Callback<Vec<String>>>,
    control: Option<TableControl>,
}

impl StreamTable {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the row below"),
        KeyAction::new("prev", &["k", "Up"], "the row above"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new("page-up", &["PageUp", "Ctrl-b"], "a page up"),
        KeyAction::new(
            "first",
            &["Home", "g g"],
            "the first row, or row n after a count",
        ),
        KeyAction::new(
            "last",
            &["End", "G"],
            "the last row, or row n after a count",
        ),
        KeyAction::new("top", &["H"], "the top row in view"),
        KeyAction::new("middle", &["M"], "the middle row in view"),
        KeyAction::new("bottom", &["L"], "the bottom row in view"),
        KeyAction::new("centre", &["z z"], "scroll the row to the middle").moves(),
        KeyAction::new("to-top", &["z t"], "scroll the row to the top").moves(),
        KeyAction::new("to-bottom", &["z b"], "scroll the row to the bottom").moves(),
        KeyAction::new("count", &["1-9"], "a count before a move"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("next-match", &["n"], "the next match, searching"),
        KeyAction::new("prev-match", &["N"], "the match before, searching"),
        KeyAction::new(
            "like",
            &["*"],
            "only the rows like this cell, or all of them again",
        ),
        KeyAction::new("clear", &["Esc"], "clear the search or the filter"),
        KeyAction::new("sort", &["s"], "the next sort"),
        KeyAction::new("resort", &["S"], "sort again now"),
        KeyAction::new("left", &["h", "Left", "b"], "the column before"),
        KeyAction::new("right", &["l", "Right", "w"], "the column after"),
        KeyAction::new("first-col", &["0", "^"], "the first column"),
        KeyAction::new("last-col", &["$"], "the last column"),
        KeyAction::new("copy", &["Ctrl-c"], "copy the row, or the rows chosen"),
        KeyAction::new("copy-row", &["y y"], "the same, as nvim's"),
        KeyAction::new(
            "visual",
            &["v"],
            "visual mode: choose the rows from here as you move",
        ),
        KeyAction::new("yank", &["y"], "in visual mode, copy the rows chosen"),
        KeyAction::new(
            "pick",
            &["Enter"],
            "pick the row, fold a group, or sort by a heading",
        ),
        KeyAction::new("choose", &["Space"], "tick the row, when several can be"),
        KeyAction::new("actions", &["a"], "the row's actions"),
        KeyAction::new("menu", &["m"], "the menu"),
        KeyAction::new(
            "fold-toggle",
            &["z a"],
            "open or close the fold under the cursor",
        ),
        KeyAction::new("fold-open", &["z o"], "open the fold under the cursor"),
        KeyAction::new("fold-close", &["z c"], "close the fold the cursor's in"),
        KeyAction::new("fold-open-all", &["z R"], "open every fold"),
        KeyAction::new("fold-close-all", &["z M"], "close every fold"),
    ];

    /// A table of `columns`, its rows to come from `.rows`, `.feed`,
    /// `.json_lines` or `.stream`.
    #[must_use]
    pub fn new(columns: impl IntoIterator<Item = Column>) -> Self {
        Self {
            props: Props {
                feed: Feed::rows([]),
                columns: columns.into_iter().collect(),
                schema: None,
                title: None,
                sort: None,
                multi: false,
                border: Border::Auto,
                headings: Headings::WhenFocused,
                case: Case::Upper,
                parts: Parts {
                    bar: true,
                    menu: true,
                    actions: true,
                    scrollbar: true,
                },
                colours: Colours::GreenUp,
                resort: Resort::default(),
                group: None,
                nest: None,
                nest_count: None,
                pin: 0,
                start_column: None,
                keep: None,
                buffer: i3tui_kernel::Stream::default(),
                taps: Taps::default(),
                events_to: None,
                id: None,
                on_event: None,
                on_position: None,
                on_select: None,
                on_pick: None,
                on_choose: None,
                control: None,
            },
            actions: Vec::new(),
            channel: None,
            common: Common::default(),
        }
    }

    /// A table whose columns come from its feed's schema.
    #[must_use]
    pub fn feed(feed: Feed) -> Self {
        Self::new([]).with_feed(feed)
    }

    /// Rows from a feed, in the change format.
    #[must_use]
    pub fn with_feed(mut self, feed: Feed) -> Self {
        self.props.feed = feed;
        self
    }

    /// Rows from code, each an object with a `key` and its cells.
    #[must_use]
    pub fn rows(self, rows: impl IntoIterator<Item = Value>) -> Self {
        self.with_feed(Feed::rows(rows))
    }

    /// One change a line from `reader`: a process, a socket, stdin.
    #[must_use]
    pub fn json_lines(self, reader: impl Read + Send + 'static) -> Self {
        self.with_feed(Feed::json_lines(reader))
    }

    /// Changes from any stream.
    #[must_use]
    pub fn stream(self, stream: impl Stream<Item = Value> + Send + 'static) -> Self {
        self.with_feed(Feed::stream(stream))
    }

    /// Rows from the runtime's source `name`, as `[sources]` in the app
    /// config sets it up: `market`, or `market/quotes` for its lines on
    /// one topic. Each event goes back down to it, and a badge in the
    /// corner says how it's doing.
    #[must_use]
    pub fn source(self, name: impl Into<String>) -> Self {
        self.with_feed(Feed::source(name))
    }

    /// The schema, in the change format, in place of the columns' own.
    #[must_use]
    pub fn schema(mut self, schema: Value) -> Self {
        self.props.schema = Some(schema);
        self
    }

    /// The title on the bar.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Sorts by the column of `key` to begin with. As the rows came by
    /// default.
    #[must_use]
    pub fn sorted_by(mut self, key: &str, dir: Dir) -> Self {
        self.props.sort = Some((key.to_owned(), dir));
        self
    }

    /// An action on a row, run with `key` from its actions panel. Any key
    /// but `j` and `k`.
    #[must_use]
    pub fn action(mut self, key: char, action: Action) -> Self {
        self.actions.retain(|(k, _)| *k != key);
        self.actions.push((key, action));
        self
    }

    /// Keeps only the newest `most` rows (at most
    /// [`i3tui_rows::MOST_KEPT`]), for a feed that runs on: once a
    /// sixteenth more have come, the oldest go together, so the screen
    /// keeps up. The oldest are those first sent; a row sent again keeps
    /// its age. Without it every row is kept, and rows past
    /// [`i3tui_rows::MOST_ROWS`] are refused, as a table of live keys
    /// (orders, positions) wants.
    #[must_use]
    pub fn keep_last(mut self, most: usize) -> Self {
        self.props.keep = Some(most);
        self
    }

    /// Rows are chosen with `Space`.
    #[must_use]
    pub fn multi(mut self, multi: bool) -> Self {
        self.props.multi = multi;
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// When the headings show. Only while it has the focus by default.
    #[must_use]
    pub fn headings(mut self, headings: Headings) -> Self {
        self.props.headings = headings;
        self
    }

    /// How the headings are written. In upper case by default.
    #[must_use]
    pub fn heading_case(mut self, case: Case) -> Self {
        self.props.case = case;
        self
    }

    /// The bar along the bottom. On by default.
    #[must_use]
    pub fn bar(mut self, on: bool) -> Self {
        self.props.parts.bar = on;
        self
    }

    /// The scroll track down the right edge, where the rows in view sit
    /// among them all. On by default.
    #[must_use]
    pub fn scrollbar(mut self, on: bool) -> Self {
        self.props.parts.scrollbar = on;
        self
    }

    /// The menu on `m`. On by default.
    #[must_use]
    pub fn menu(mut self, on: bool) -> Self {
        self.props.parts.menu = on;
        self
    }

    /// The actions panel on `a`. On by default.
    #[must_use]
    pub fn actions(mut self, on: bool) -> Self {
        self.props.parts.actions = on;
        self
    }

    /// Which way up and down are drawn. Green up by default.
    #[must_use]
    pub fn colours(mut self, colours: Colours) -> Self {
        self.props.colours = colours;
        self
    }

    /// When a live sort is made again. Every 3 s by default.
    #[must_use]
    pub fn resort(mut self, resort: Resort) -> Self {
        self.props.resort = resort;
        self
    }

    /// Groups the rows by the field of `key`, each group opened and
    /// closed with `Space`.
    #[must_use]
    pub fn group_by(mut self, key: &str) -> Self {
        self.props.group = Some(key.to_owned());
        self
    }

    /// Puts each row under the row whose key its field `key` holds, as a
    /// tree: a row with rows under it shows `▸` in its first column,
    /// `Right` there opens it (`▾`), `Left` folds it, and `Left` on a row
    /// under another goes up to it. Starts folded. A row whose field holds
    /// no key that's here stands at the top. Not with [`Self::group_by`].
    #[must_use]
    pub fn nest_by(mut self, key: &str) -> Self {
        self.props.nest = Some(key.to_owned());
        self
    }

    /// Fills the column `key`, on each row with rows under it, with how
    /// many there are, all the way down, as a bar beside the number: the
    /// row with the most fills it. Only with [`Self::nest_by`].
    #[must_use]
    pub fn nest_count(mut self, key: &str) -> Self {
        self.props.nest_count = Some(key.to_owned());
        self
    }

    /// The column the cursor starts in, by key: the first unless set.
    #[must_use]
    pub fn start_column(mut self, key: &str) -> Self {
        self.props.start_column = Some(key.to_owned());
        self
    }

    /// The first `n` columns stay put when it scrolls sideways.
    #[must_use]
    pub fn pin_columns(mut self, n: usize) -> Self {
        self.props.pin = n;
        self
    }

    /// How many changes may wait for a frame. 65,536 by default.
    #[must_use]
    pub fn buffer(mut self, n: usize) -> Self {
        self.props.buffer = self.props.buffer.buffer(n);
        self
    }

    /// What happens to changes past the buffer. `Coalesce` by default.
    #[must_use]
    pub fn on_overflow(mut self, policy: Policy) -> Self {
        self.props.buffer = self.props.buffer.on_overflow(policy);
        self
    }

    /// Writes each event as a JSON line.
    #[must_use]
    pub fn events_to(mut self, w: impl Write + Send + 'static) -> Self {
        self.props.events_to = Some(Writer::new(w));
        self
    }

    /// Called with every event, the same ones [`StreamTable::events_to`] writes.
    #[must_use]
    pub fn on_event(mut self, f: impl Fn(&ListEvent) + 'static) -> Self {
        self.props.on_event = Some(Callback::new(move |e: ListEvent| f(&e)));
        self
    }

    /// Called with the cursor's row, from 1, and how many rows there are,
    /// each time either changes: what the bar says as `12/340`.
    #[must_use]
    pub fn on_position(mut self, f: impl Fn(usize, usize) + 'static) -> Self {
        self.props.on_position = Some(Callback::new(move |(at, of)| f(at, of)));
        self
    }

    /// Called with the key of the row the cursor moved to.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.props.on_select = Some(Callback::new(move |key: String| f(&key)));
        self
    }

    /// Called with the key of the row `Enter` or a double click picked.
    #[must_use]
    pub fn on_pick(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.props.on_pick = Some(Callback::new(move |key: String| f(&key)));
        self
    }

    /// Called with every chosen row's key, in order, when one's chosen.
    #[must_use]
    pub fn on_choose(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.props.on_choose = Some(Callback::new(f));
        self
    }

    /// The FDC3 channel a picked row's context goes out on, and a context
    /// on it moves the cursor to the row about the same thing.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    /// Commands from code, sent with `control.send(..)`: sort, hide a
    /// column, open the menu, go to a row, put a view back.
    #[must_use]
    pub fn control(mut self, control: TableControl) -> Self {
        self.props.control = Some(control);
        self
    }

    /// The rows as they change, after a snapshot of them, so one table
    /// can feed another, a file or a socket.
    #[must_use]
    pub fn changes(&self) -> Changes {
        self.props.taps.tap()
    }

    common_options!(own events);
}

impl From<StreamTable> for Element {
    fn from(mut table: StreamTable) -> Self {
        // Its id is the contract's, given with the other shared options.
        table.props.id.clone_from(&table.common.id);
        let StreamTable {
            mut props,
            actions,
            channel,
            common,
        } = table;
        if props.schema.is_none() && (!props.columns.is_empty() || !actions.is_empty()) {
            let columns: Vec<Value> = props.columns.iter().map(Column::schema).collect();
            let actions: Vec<Value> = actions.iter().map(|(k, a)| a.schema(*k)).collect();
            props.schema = Some(json!({ "columns": columns, "actions": actions }));
        }
        common.apply(on_channel(element(imp::StreamTable, props), channel))
    }
}

/// One cell as drawn, `x` from the start of the row's cells.
#[derive(Clone, Debug, PartialEq)]
struct Cell {
    x: u16,
    w: u16,
    text: String,
    right: bool,
    style: Style,
    ground: Option<Style>,
    /// A trend column keeps its last cell for the arrow.
    trend: bool,
    arrow: Option<(&'static str, Style)>,
}

impl Cell {
    fn draw(&self, c: &mut Canvas<'_>, x0: u16) {
        let row = c.area();
        let x = x0.saturating_add(self.x);
        if x >= row.right() {
            return;
        }
        let w = self.w.min(row.right() - x);
        if let Some(ground) = self.ground {
            c.style(Rect::new(x, row.y, w, 1), ground);
        }
        let mut room = w;
        if self.trend {
            room = room.saturating_sub(1);
            if let Some((glyph, style)) = self.arrow {
                write(c, (x + room, row.y), glyph, 1, style);
            }
        }
        let tw = width(&self.text).get();
        if self.right && tw <= room {
            write(c, (x + room - tw, row.y), &self.text, tw, self.style);
        } else {
            write_fit(c, (x, row.y), &self.text, room, Shrink::End, self.style);
        }
    }
}

/// One line of rows as drawn.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Row {
        cells: Vec<Cell>,
        ground: Option<Style>,
        check: Option<(bool, Style)>,
        cursor: bool,
    },
    Group {
        text: String,
        style: Style,
        ground: Option<Style>,
        cursor: bool,
    },
}

/// The bar: pieces from the left, and the keys at the right.
#[derive(Clone, Debug, PartialEq)]
struct Bar {
    left: Vec<(String, Style)>,
    right: (String, Style),
    ground: Style,
}

impl Bar {
    fn draw(&self, c: &mut Canvas<'_>) {
        let band = c.area();
        let y = band.y;
        c.style(band, self.ground);
        let (text, style) = &self.right;
        let rw = width(text).get();
        let rx = band.right().saturating_sub(rw + 1);
        let mut x = band.x + 1;
        for (piece, style) in &self.left {
            let room = rx.saturating_sub(x).saturating_sub(1);
            if room == 0 {
                break;
            }
            x += write_fit(c, (x, y), piece, room, Shrink::End, *style);
        }
        if rx > x {
            write(c, (rx, y), text, rw, *style);
        }
    }
}

/// What the top line shows of a feed's first load.
#[derive(Clone, Debug, PartialEq, Eq)]
enum LoadMark {
    /// Waiting: a short run of heavy line going along it, at this step.
    Sweep(u64),
    /// Done in this long, said for a few seconds.
    Took(String),
}

impl LoadMark {
    /// Drawn on the top line of `area`'s box, between its corners.
    fn draw(&self, c: &mut Canvas<'_>, area: Rect, lit: Style, said: Style) {
        // The cells between the corners.
        let inner = area.width.saturating_sub(2);
        if inner < 3 {
            return;
        }
        match self {
            Self::Sweep(step) => {
                let run = (inner / 6).max(3);
                // In from the left and out at the right, then again.
                let lap = u64::from(inner) + u64::from(run);
                // Step 0 has the whole run in, at the left.
                let head = u16::try_from((step + u64::from(run)) % lap).unwrap_or(0);
                for x in head.saturating_sub(run)..head.min(inner) {
                    c.cell((1 + x, 0), "━", lit);
                }
            }
            Self::Took(took) => {
                let text = format!(" loaded in {took} ");
                let short = format!(" {took} ");
                let text = if width(&text).get() + 2 <= inner {
                    text
                } else {
                    short
                };
                if width(&text).get() + 2 <= inner {
                    let _ = write(c, (2, 0), &text, inner - 1, said);
                }
            }
        }
    }
}

/// Everything a `StreamTable` draws, laid out in one leaf.
#[derive(Clone, Debug, PartialEq)]
struct Body {
    frame: Option<Outline>,
    /// A feed's first load, on the top line; only with a frame.
    load: Option<LoadMark>,
    heads: Option<(Vec<Cell>, Style)>,
    lines: Vec<Option<Line>>,
    /// The row each line is, counted through what's listed, for its part.
    rows: Vec<Option<usize>>,
    bar: Option<Bar>,
    /// Cells before the first column: the cursor's mark and a check.
    lead: u16,
    thumb: Option<(u16, u16)>,
    mark: Style,
    track: Style,
    knob: Style,
    size: Size,
}

impl Body {
    /// Names each row drawn a part, and the headings.
    fn name_parts(&self, c: &mut Canvas<'_>) {
        let mut inside = c.area();
        if self.frame.is_some() {
            inside = Rect::new(
                1,
                1,
                inside.width.saturating_sub(2),
                inside.height.saturating_sub(2),
            );
        }
        if self.bar.is_some() {
            inside.height = inside.height.saturating_sub(1);
        }
        if self.heads.is_some() && inside.height > 0 {
            let _ = c.part(HEADER, Rect::new(inside.x, inside.y, inside.width, 1));
            inside.y += 1;
            inside.height -= 1;
        }
        let across = inside.width - u16::from(self.thumb.is_some() && inside.width > 0);
        for ((line, row), y) in self
            .lines
            .iter()
            .zip(&self.rows)
            .zip(inside.y..inside.bottom())
        {
            if let (Some(_), Some(row)) = (line, row) {
                let index = u32::try_from(*row).unwrap_or(u32::MAX);
                let _ = c.part(PartId::new(ROW, index), Rect::new(inside.x, y, across, 1));
            }
        }
    }
}

impl Draw for Body {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        self.name_parts(c);
        let area = c.area();
        if area.is_empty() {
            return;
        }
        let mut inside = area;
        if let Some(frame) = &self.frame {
            frame.draw(c);
            if let Some(load) = &self.load {
                load.draw(c, area, self.knob, frame.corners);
            }
            inside = Rect::new(
                area.x + 1,
                area.y + 1,
                area.width.saturating_sub(2),
                area.height.saturating_sub(2),
            );
        }
        if inside.is_empty() {
            return;
        }
        if let Some(bar) = &self.bar {
            let band = Rect::new(inside.x, inside.bottom() - 1, inside.width, 1);
            bar.draw(&mut c.within(band));
            inside.height -= 1;
        }
        if let Some((cells, ground)) = &self.heads
            && inside.height > 0
        {
            let mut band = c.within(Rect::new(inside.x, inside.y, inside.width, 1));
            band.style(band.area(), *ground);
            for cell in cells {
                cell.draw(&mut band, self.lead);
            }
            inside.y += 1;
            inside.height -= 1;
        }
        let right = inside.right() - u16::from(self.thumb.is_some());
        let row_w = right.saturating_sub(inside.x);
        for (line, y) in self.lines.iter().zip(inside.y..inside.bottom()) {
            let mut row = c.within(Rect::new(inside.x, y, row_w, 1));
            let whole = row.area();
            match line {
                None => {}
                Some(Line::Row {
                    cells,
                    ground,
                    check,
                    cursor,
                }) => {
                    if let Some(ground) = ground {
                        row.style(whole, *ground);
                    }
                    if *cursor {
                        write(&mut row, (0, 0), "▌", 1, self.mark);
                    }
                    if let Some((on, style)) = check {
                        let mark = if *on { "[x]" } else { "[ ]" };
                        write(&mut row, (1, 0), mark, 3, *style);
                    }
                    for cell in cells {
                        cell.draw(&mut row, self.lead);
                    }
                }
                Some(Line::Group {
                    text,
                    style,
                    ground,
                    cursor,
                }) => {
                    if let Some(ground) = ground {
                        row.style(whole, *ground);
                    }
                    if *cursor {
                        write(&mut row, (0, 0), "▌", 1, self.mark);
                    }
                    let room = whole.width.saturating_sub(2);
                    write_fit(&mut row, (1, 0), text, room, Shrink::End, *style);
                }
            }
        }
        if let Some((at, len)) = self.thumb {
            let mut bar = c.within(Rect::new(inside.right() - 1, inside.y, 1, inside.height));
            for r in 0..inside.height {
                let (glyph, style) = if r >= at && r < at + len {
                    ("┃", self.knob)
                } else {
                    ("│", self.track)
                };
                write(&mut bar, (0, r), glyph, 1, style);
            }
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(self.size)
    }
}

/// Where each column goes in `room` cells: the columns' natural widths,
/// priorities and fills, the first `pin` kept in place, and `at` the
/// column that must show. Gives each shown column's place in `cols`, its
/// x and width, and the columns left after the narrow ones went, which
/// `h` and `l` move through.
fn lay(
    cols: &[(u16, u8, bool)],
    room: u16,
    pin: usize,
    at: usize,
    scroll: &mut usize,
) -> (Vec<(usize, u16, u16)>, Vec<usize>) {
    let need = |kept: &[usize]| -> u32 {
        let sum: u32 = kept.iter().map(|&i| u32::from(cols[i].0)).sum();
        sum + u32::try_from(kept.len().saturating_sub(1)).unwrap_or(0)
    };
    let mut kept: Vec<usize> = (0..cols.len()).collect();
    // The highest priority goes first, the rightmost of a tie.
    while need(&kept) > u32::from(room) {
        let most = kept
            .iter()
            .enumerate()
            .filter(|(_, i)| cols[**i].1 > 1)
            .max_by_key(|(n, i)| (cols[**i].1, *n));
        match most {
            Some((n, _)) => {
                kept.remove(n);
            }
            None => break,
        }
    }
    let mut out = Vec::with_capacity(kept.len());
    let total = need(&kept);
    if total <= u32::from(room) {
        let extra = u16::try_from(u32::from(room) - total).unwrap_or(0);
        let fills = kept.iter().filter(|&&i| cols[i].2).count();
        let fills = u16::try_from(fills).unwrap_or(u16::MAX);
        let mut x = 0u16;
        let mut first = true;
        for &i in &kept {
            let mut w = cols[i].0;
            if cols[i].2 && fills > 0 {
                w += extra / fills + u16::from(first && extra % fills > 0) * (extra % fills);
                first = false;
            }
            out.push((i, x, w));
            x = x.saturating_add(w + 1);
        }
        *scroll = 0;
        return (out, kept);
    }
    // Too wide still: the pinned columns stay and the rest scroll.
    let pin = pin.min(kept.len());
    let mut x = 0u16;
    for &i in &kept[..pin] {
        out.push((i, x, cols[i].0));
        x = x.saturating_add(cols[i].0 + 1);
    }
    let rest = &kept[pin..];
    let avail = room.saturating_sub(x);
    let want = kept
        .iter()
        .position(|&i| i == at)
        .and_then(|n| n.checked_sub(pin));
    let mut start = (*scroll).min(rest.len().saturating_sub(1));
    if let Some(want) = want {
        start = start.min(want);
        let fits = |from: usize| {
            let span: u32 = rest[from..=want]
                .iter()
                .map(|&i| u32::from(cols[i].0) + 1)
                .sum();
            span <= u32::from(avail) + 1
        };
        while start < want && !fits(start) {
            start += 1;
        }
    }
    *scroll = start;
    // At the last column the ones left of it may not fill the room. The
    // one before them shows cut in what's left, so no room sits empty.
    let tail: u32 = rest[start..]
        .iter()
        .map(|&i| u32::from(cols[i].0) + 1)
        .sum();
    let spare = (u32::from(avail) + 1).saturating_sub(tail);
    if start > 0 && spare >= 2 {
        let w = u16::try_from(spare - 1).unwrap_or(0);
        out.push((rest[start - 1], x, w));
        x = x.saturating_add(w + 1);
    }
    for &i in &rest[start..] {
        if x >= room {
            break;
        }
        let w = cols[i].0.min(room - x);
        out.push((i, x, w));
        x = x.saturating_add(w + 1);
    }
    (out, kept)
}

mod imp {
    use std::collections::{HashMap, HashSet};
    use std::time::{Duration, Instant};

    use i3tui_kernel::{
        Callback, Component, Cx, Element, Handled, KeyCode, KeyEvent, KeyMode, Mods, MouseButton,
        MouseEvent, MouseKind, Provider, Size, Stack, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_rows::{ColumnKind, Model, Row, Tone, Touched, value_at};
    use i3tui_theme::Role;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Modifier, Style};

    use super::{
        Bar, Body, Case, Cell, Colours, Headings, Line, LoadMark, Parts, Props, Resort, lay,
    };
    use crate::base::{Outline, Skin, bold, fire};
    use crate::card::Border;
    use crate::list::Dir;
    use crate::rows::{
        Ctl, FLASH, Fed, Filter, Found, Host, Kept, ListEvent, Order, Placed, Shown, Tab, Times,
        Widths, Wiring, cell_text, facts, field_text, find, flash, settle, shown_order, sign_tone,
        trend_tone, use_rows,
    };
    use crate::sourced::with_badge;
    use i3tui_text::cells::width;

    /// How soon a second press on the same cell makes a double click.
    const DOUBLE_CLICK: Duration = Duration::from_millis(500);

    /// What a group's key starts with. No row's key does, as sources send
    /// them.
    const GROUP: &str = "\u{1}group\u{1}";

    fn is_group(key: &str) -> bool {
        key.starts_with(GROUP)
    }

    /// One group of rows under its own line.
    struct Group {
        name: String,
        key: String,
        len: usize,
    }

    /// A place under the groups: a group's own line, or a row by its place
    /// in the order beneath.
    #[derive(Clone, Copy)]
    enum Slot {
        Group(usize),
        Row(usize),
    }

    /// The rows in groups, built again only when the order beneath moved,
    /// a group opened or closed, or a row changed its group.
    #[derive(Default)]
    struct Grouped {
        /// What it was built from: the model's move count, the search's
        /// version, the field, and the count of opens and closes.
        built: Option<(u64, Option<u64>, String, u64)>,
        groups: Vec<Group>,
        slots: Vec<Slot>,
        /// Each row's group and slot, by its place in the order beneath.
        /// No slot when its group is closed.
        row_group: Vec<usize>,
        row_slot: Vec<Option<usize>>,
        group_at: HashMap<String, usize>,
    }

    impl Grouped {
        /// Builds the groups again if they're out of date.
        fn refresh(
            &mut self,
            model: &mut Model,
            found: Option<&Found>,
            field: &str,
            closed: &HashSet<String>,
            opens: u64,
            touched: &Touched,
        ) {
            let built = (
                model.moves(),
                found.map(|f| f.version),
                field.to_owned(),
                opens,
            );
            model.resort();
            let model: &Model = model;
            let base = match found {
                Some(found) => Shown::Found(found),
                None => Shown::All(model),
            };
            let name_of = |row: &Row| field_text(value_at(row, &[field.to_owned()]), "—");
            let moved_group = match touched {
                Touched::All => true,
                Touched::Rows(keys) => keys.iter().any(|key| {
                    let Some(row) = model.get(key) else {
                        return false;
                    };
                    // A row a search left out is the search's to bring in.
                    let Some(p) = base.place(key) else {
                        return found.is_none();
                    };
                    let group = self.row_group.get(p).and_then(|g| self.groups.get(*g));
                    group.is_none_or(|g| g.name != name_of(row))
                }),
            };
            if self.built.as_ref() == Some(&built) && !moved_group {
                return;
            }
            let mut at: HashMap<String, usize> = HashMap::new();
            let mut members: Vec<(String, Vec<usize>)> = Vec::new();
            let mut row_group = vec![0; base.len()];
            for (p, slot) in row_group.iter_mut().enumerate() {
                let Some(row) = base.key(p).and_then(|key| model.get(key)) else {
                    continue;
                };
                let name = name_of(row);
                let g = *at.entry(name.clone()).or_insert_with(|| {
                    members.push((name, Vec::new()));
                    members.len() - 1
                });
                members[g].1.push(p);
                *slot = g;
            }
            // Groups by name, each keeping the order beneath.
            let mut by_name: Vec<usize> = (0..members.len()).collect();
            by_name.sort_by(|a, b| members[*a].0.cmp(&members[*b].0));
            let mut renumber = vec![0; members.len()];
            self.groups.clear();
            self.slots.clear();
            self.group_at.clear();
            self.row_slot = vec![None; base.len()];
            for (new, &old) in by_name.iter().enumerate() {
                renumber[old] = new;
                let (name, rows) = &members[old];
                let key = format!("{GROUP}{name}");
                self.group_at.insert(key.clone(), self.slots.len());
                self.slots.push(Slot::Group(new));
                if !closed.contains(name) {
                    for &p in rows {
                        self.row_slot[p] = Some(self.slots.len());
                        self.slots.push(Slot::Row(p));
                    }
                }
                self.groups.push(Group {
                    name: name.clone(),
                    key,
                    len: rows.len(),
                });
            }
            for g in &mut row_group {
                *g = renumber.get(*g).copied().unwrap_or(0);
            }
            self.row_group = row_group;
            self.built = Some(built);
        }
    }

    impl Grouped {
        /// Each row's place beneath, in the order shown: group by group,
        /// the rows of closed groups too.
        fn rows_in_order(&self) -> Vec<usize> {
            let mut places: Vec<usize> = (0..self.row_group.len()).collect();
            places.sort_by_key(|p| self.row_group[*p]);
            places
        }

        /// Where the row at slot `at` is among all the rows in the order
        /// shown, from 1, or for a group's line its first row's. The group
        /// lines aren't counted, nor is a closed group's rows passed over.
        fn rank(&self, at: usize) -> Option<usize> {
            let before = |g: usize| self.groups[..g].iter().map(|g| g.len).sum::<usize>();
            match *self.slots.get(at)? {
                Slot::Group(g) => Some(before(g.min(self.groups.len())) + 1),
                Slot::Row(p) => {
                    let g = *self.row_group.get(p)?;
                    let within = self.row_group[..p].iter().filter(|o| **o == g).count();
                    Some(before(g.min(self.groups.len())) + within + 1)
                }
            }
        }
    }

    /// The rows in groups, read by place and by key.
    struct InGroups<'a> {
        grouped: &'a Grouped,
        base: Shown<'a>,
    }

    impl Order for InGroups<'_> {
        fn len(&self) -> usize {
            self.grouped.slots.len()
        }

        fn key(&self, place: usize) -> Option<&str> {
            match *self.grouped.slots.get(place)? {
                Slot::Group(g) => self.grouped.groups.get(g).map(|g| g.key.as_str()),
                Slot::Row(p) => self.base.key(p),
            }
        }

        fn place(&self, key: &str) -> Option<usize> {
            if is_group(key) {
                return self.grouped.group_at.get(key).copied();
            }
            let p = self.base.place(key)?;
            self.grouped.row_slot.get(p).copied().flatten()
        }
    }

    /// The rows as a tree: each under the row its field names, those
    /// under a folded row left out. Built again when the order beneath
    /// moved, a row opened or folded, or a row changed.
    #[derive(Default)]
    struct Nested {
        /// What it was built from: the model's move count, the search's
        /// version, the field, and the count of opens and folds.
        built: Option<(u64, Option<u64>, String, u64)>,
        /// The places beneath, in the order shown.
        slots: Vec<usize>,
        /// Each row's slot, by its place beneath; none under a folded row.
        row_slot: Vec<Option<usize>>,
        /// By place beneath: how deep, the row above, how many under it
        /// all the way down, and whether it's open.
        depth: Vec<usize>,
        parent: Vec<Option<usize>>,
        under: Vec<usize>,
        open: Vec<bool>,
        /// The most rows under any one row.
        most: usize,
        place_of: HashMap<String, usize>,
    }

    /// How deep a tree goes before the rest stand where they are.
    const DEEPEST: usize = 16;

    impl Nested {
        /// Builds the tree again if it's out of date.
        fn refresh(
            &mut self,
            model: &mut Model,
            found: Option<&Found>,
            field: &str,
            unfolded: &HashSet<String>,
            folds: u64,
            touched: &Touched,
        ) {
            let built = (
                model.moves(),
                found.map(|f| f.version),
                field.to_owned(),
                folds,
            );
            let changed = match touched {
                Touched::All => true,
                Touched::Rows(keys) => !keys.is_empty(),
            };
            if self.built.as_ref() == Some(&built) && !changed {
                return;
            }
            model.resort();
            let model: &Model = model;
            let base = match found {
                Some(found) => Shown::Found(found),
                None => Shown::All(model),
            };
            let len = base.len();
            self.place_of.clear();
            for p in 0..len {
                if let Some(key) = base.key(p) {
                    self.place_of.insert(key.to_owned(), p);
                }
            }
            self.parent = (0..len)
                .map(|p| {
                    let row = base.key(p).and_then(|key| model.get(key))?;
                    let named = field_text(value_at(row, &[field.to_owned()]), "");
                    self.place_of.get(&named).copied().filter(|&q| q != p)
                })
                .collect();
            let mut children: Vec<Vec<usize>> = vec![Vec::new(); len];
            let mut roots = Vec::new();
            for p in 0..len {
                // A row that leads back to itself stands at the top.
                let mut up = self.parent[p];
                let mut steps = 0;
                while let Some(q) = up {
                    if q == p || steps > DEEPEST {
                        self.parent[p] = None;
                        break;
                    }
                    up = self.parent[q];
                    steps += 1;
                }
                match self.parent[p] {
                    Some(q) => children[q].push(p),
                    None => roots.push(p),
                }
            }
            self.depth = vec![0; len];
            self.under = vec![0; len];
            self.open = (0..len)
                .map(|p| base.key(p).is_some_and(|key| unfolded.contains(key)))
                .collect();
            self.slots.clear();
            self.row_slot = vec![None; len];
            // Depth first, keeping the order beneath among brothers.
            let mut stack: Vec<(usize, usize, bool)> =
                roots.iter().rev().map(|&p| (p, 0, true)).collect();
            while let Some((p, depth, shown)) = stack.pop() {
                self.depth[p] = depth;
                if shown {
                    self.row_slot[p] = Some(self.slots.len());
                    self.slots.push(p);
                }
                let opened = shown && self.open[p];
                for &c in children[p].iter().rev() {
                    stack.push((c, (depth + 1).min(DEEPEST), opened));
                }
            }
            // How many under each, deepest first.
            let mut by_depth: Vec<usize> = (0..len).collect();
            by_depth.sort_by_key(|&p| std::cmp::Reverse(self.depth[p]));
            for p in by_depth {
                if let Some(q) = self.parent[p] {
                    self.under[q] += self.under[p] + 1;
                }
            }
            self.most = self.under.iter().copied().max().unwrap_or(0);
            self.built = Some(built);
        }

        /// The row of `key`'s place beneath, if the tree has it.
        fn place(&self, key: &str) -> Option<usize> {
            self.place_of.get(key).copied()
        }

        /// The widest lead of the rows shown.
        fn lead_room(&self) -> u16 {
            let deepest = self.slots.iter().map(|&p| self.depth[p]).max().unwrap_or(0);
            u16::try_from(2 + 2 * deepest).unwrap_or(u16::MAX)
        }

        /// The first cell's lead: its depth, and `▸`, `▾` or room for one.
        fn lead(&self, key: &str) -> String {
            let Some(p) = self.place(key) else {
                return String::new();
            };
            let mark = match (self.under[p] > 0, self.open[p]) {
                (false, _) => "  ",
                (true, true) => "▾ ",
                (true, false) => "▸ ",
            };
            format!("{}{mark}", "  ".repeat(self.depth[p]))
        }

        /// How many rows are under `key`'s, as a bar `w` cells wide with
        /// the number after it; empty for a row with none.
        fn count(&self, key: &str, w: u16) -> String {
            let Some(p) = self.place(key) else {
                return String::new();
            };
            let n = self.under[p];
            if n == 0 {
                return String::new();
            }
            let number = n.to_string();
            let room = usize::from(w).saturating_sub(usize::from(width(&number).get()) + 1);
            let filled = (n * room).div_ceil(self.most.max(1)).min(room);
            format!(
                "{}{} {number}",
                "█".repeat(filled),
                "░".repeat(room - filled)
            )
        }
    }

    /// The rows as a tree, read by place and by key.
    struct InNest<'a> {
        nested: &'a Nested,
        base: Shown<'a>,
    }

    impl Order for InNest<'_> {
        fn len(&self) -> usize {
            self.nested.slots.len()
        }

        fn key(&self, place: usize) -> Option<&str> {
            self.base.key(*self.nested.slots.get(place)?)
        }

        fn place(&self, key: &str) -> Option<usize> {
            let p = self.base.place(key)?;
            self.nested.row_slot.get(p).copied().flatten()
        }
    }

    /// What only a `StreamTable` keeps between frames.
    #[derive(Default)]
    struct Own {
        /// The column the cursor's in, by key.
        col: Option<String>,
        /// The `z` or `y` typed before: the first of `z z` or `y y`.
        before: Option<char>,
        /// The cursor's on the headings.
        heads: bool,
        /// The first column shown of those that scroll sideways, as kept,
        /// and the cursor's column and the room when it was kept. A frame
        /// at another width with the cursor where it was shows what fits
        /// and keeps this, so a resize there and back shows the same
        /// columns.
        scroll: usize,
        scroll_for: Option<(Option<String>, u16)>,
        /// The columns left after the narrow ones went, in order.
        cols: Vec<String>,
        /// Each shown column's key, x and width, from the start of the
        /// cells, and where the cells start and the headings are.
        laid: Vec<(String, u16, u16)>,
        lead: u16,
        heads_y: Option<u16>,
        /// The field rows group by, and the groups closed.
        group: Option<String>,
        closed: HashSet<String>,
        opens: u64,
        grouped: Grouped,
        /// The field rows nest by, the rows opened, and the count of
        /// opens and folds.
        nest: Option<String>,
        unfolded: HashSet<String>,
        folds: u64,
        nested: Nested,
        widths: Widths,
        /// The sort last seen, and when the rows were last put in order.
        sort_seen: Option<(String, bool)>,
        sorted_at: Duration,
        /// `S` asked for a sort now.
        resort_now: bool,
        /// The last press, for a double click.
        pressed: Option<(u16, u16, Instant)>,
        /// A heading held down, by key, and whether it's been dragged.
        drag: Option<(String, bool)>,
        /// The first column's key, which a row's actions are titled by.
        first: Option<String>,
        parts: Parts,
        /// Its feed loading: since when, or how long it took.
        load: Load,
        /// The read the load is of, and what was heard before it began.
        load_read: u64,
        load_heard: u64,
    }

    /// A live feed's first load, for the bar on the top line.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    enum Load {
        #[default]
        Idle,
        /// Started at `since`, nothing heard yet.
        Waiting { since: Duration },
        /// Heard after `took`, said until `until`.
        Took { took: Duration, until: Duration },
    }

    /// How long a load's time stays on the top line once it's done.
    const LOAD_SAID: Duration = Duration::from_secs(3);

    impl Load {
        /// The load as of `now`: begun when the feed's read is new, done
        /// once something is heard, quiet once said long enough.
        fn step(own: &mut Own, fed: &Fed, live: bool, now: Duration) {
            let read = fed.read_id();
            if !live {
                own.load = Self::Idle;
                own.load_read = read;
                return;
            }
            if read != own.load_read {
                own.load_read = read;
                own.load_heard = fed.heard();
                own.load = Self::Waiting { since: now };
            }
            match own.load {
                Self::Waiting { since } if fed.heard() > own.load_heard => {
                    own.load = Self::Took {
                        took: now.saturating_sub(since),
                        until: now + LOAD_SAID,
                    };
                }
                Self::Took { until, .. } if now >= until => own.load = Self::Idle,
                _ => {}
            }
        }

        /// What the top line shows of it at `now`, `still` with nothing
        /// moving.
        fn mark(self, now: Duration, still: bool) -> Option<LoadMark> {
            match self {
                Self::Idle => None,
                Self::Waiting { since } => {
                    let phase = if still {
                        0
                    } else {
                        now.saturating_sub(since).as_millis() / LOAD_STEP.as_millis()
                    };
                    Some(LoadMark::Sweep(u64::try_from(phase).unwrap_or(0)))
                }
                Self::Took { took, .. } => Some(LoadMark::Took(took_text(took))),
            }
        }
    }

    /// How often the sweep moves a cell.
    const LOAD_STEP: Duration = Duration::from_millis(60);

    /// How long a load took, as the top line says it: `412 ms`, `1.2 s`,
    /// `1m 05s`.
    fn took_text(took: Duration) -> String {
        let ms = took.as_millis();
        if ms < 1_000 {
            format!("{ms} ms")
        } else if ms < 60_000 {
            format!("{}.{} s", ms / 1_000, ms / 100 % 10)
        } else {
            crate::units::uptime(took)
        }
    }

    impl Own {
        /// The cursor's column as shown: its own while it's shown, else
        /// the first. Its own is kept while a narrow pane leaves it out.
        fn col_shown(&self) -> Option<String> {
            self.col
                .clone()
                .filter(|c| self.cols.contains(c))
                .or_else(|| self.cols.first().cloned())
        }

        /// Whether the column cursor is on the first column shown.
        fn at_first_col(&self) -> bool {
            self.col_shown() == self.cols.first().cloned()
        }

        /// Moves the column cursor one column on, or back, among those
        /// left after the narrow ones went.
        fn step_col(&mut self, forward: bool) {
            let at = self
                .col_shown()
                .and_then(|c| self.cols.iter().position(|k| *k == c))
                .unwrap_or(0);
            let to = if forward {
                (at + 1).min(self.cols.len().saturating_sub(1))
            } else {
                at.saturating_sub(1)
            };
            crate::base::note_edge(at, to);
            self.col = self.cols.get(to).cloned();
        }
    }

    impl Host for Own {
        fn cursor_column(&self) -> Option<String> {
            self.col.clone()
        }

        const TABS: &'static [Tab] = &[Tab::Columns, Tab::Sort, Tab::Alerts, Tab::Sources];

        fn order<'a>(
            &'a self,
            found: Option<&'a Found>,
            model: &'a mut Model,
        ) -> Box<dyn Order + 'a> {
            let base = shown_order(model, found);
            if self.group.is_some() && self.grouped.built.is_some() {
                Box::new(InGroups {
                    grouped: &self.grouped,
                    base,
                })
            } else if self.nest.is_some() && self.nested.built.is_some() {
                Box::new(InNest {
                    nested: &self.nested,
                    base,
                })
            } else {
                Box::new(base)
            }
        }

        fn key(ctl: &Ctl<Self>, key: &KeyEvent) -> Option<Handled> {
            ctl.table_key(key)
        }

        fn sort(ctl: &Ctl<Self>) {
            ctl.sort_col();
        }

        fn picked(_ctl: &Ctl<Self>, _key: &str) {}

        fn title(kept: &Kept<Self>, row: &Row) -> String {
            let first = kept.own.first.as_ref();
            first
                .map(|key| field_text(row.cells.get(key), ""))
                .unwrap_or_default()
        }

        fn menu_row(ctl: &Ctl<Self>, tab: Tab, at: usize, shift: Option<bool>) {
            if tab != Tab::Columns {
                return;
            }
            let event = {
                let mut fed = ctl.fed.borrow_mut();
                let model = &mut fed.model;
                let Some(key) = model.order().get(at).cloned() else {
                    return;
                };
                match shift {
                    Some(earlier) => model.move_column(&key, earlier),
                    None => model.toggle_hidden(&key),
                }
                crate::rows::columns_event(model)
            };
            ctl.emit(event);
        }
    }

    impl Ctl<Own> {
        /// The keys only a `StreamTable` has, before the engine's.
        fn table_key(&self, key: &KeyEvent) -> Option<Handled> {
            let none = key.mods.is_empty();
            let plain = none || key.mods == Mods::SHIFT;
            let (heads, on_group, counting, menu, actions) = {
                let kept = self.kept.borrow();
                let on_group = kept.win.cursor().is_some_and(is_group);
                let own = &kept.own;
                (
                    // On the headings only while they show.
                    own.heads && own.heads_y.is_some(),
                    on_group,
                    kept.count.is_some(),
                    own.parts.menu,
                    own.parts.actions,
                )
            };
            let copied = || self.copy_key(key, none);
            if let Some(handled) = self.two_keys(key, none, plain).or_else(copied) {
                return Some(handled);
            }
            let nests = self.kept.borrow().own.nest.is_some();
            // Changes what only the StreamTable keeps, and draws again.
            let own = |f: &dyn Fn(&mut Own)| {
                f(&mut self.kept.borrow_mut().own);
                self.redraw();
                Some(Handled::Yes)
            };
            match key.code {
                KeyCode::Char('h') | KeyCode::Left if none && self.fold(false) => {
                    return Some(Handled::Yes);
                }
                KeyCode::Char('l') | KeyCode::Right if none && self.fold(true) => {
                    return Some(Handled::Yes);
                }
                KeyCode::Char('h') | KeyCode::Left if none => {
                    if self.kept.borrow().own.at_first_col() {
                        self.emit(ListEvent {
                            event: "edge".to_owned(),
                            state: Some("left".to_owned()),
                            ..ListEvent::default()
                        });
                    }
                    let done = own(&|own| own.step_col(false));
                    // Where `h` and `l` fold they never leave: one with
                    // nothing to fold would, halfway through the folds.
                    return if nests { Some(Handled::stay()) } else { done };
                }
                KeyCode::Char('l' | 'w') | KeyCode::Right if none => {
                    let done = own(&|own| own.step_col(true));
                    return if nests { Some(Handled::stay()) } else { done };
                }
                KeyCode::Char('b') if none => return own(&|own| own.step_col(false)),
                // A `0` after a count is part of it.
                KeyCode::Char('0') if none && !counting => {
                    return own(&|own| own.col = own.cols.first().cloned());
                }
                KeyCode::Char('^') if plain => {
                    return own(&|own| own.col = own.cols.first().cloned());
                }
                KeyCode::Char('$') if plain => {
                    return own(&|own| own.col = own.cols.last().cloned());
                }
                KeyCode::Char('S') if plain => return own(&|own| own.resort_now = true),
                KeyCode::Char('m') if none && !menu => return Some(Handled::No),
                KeyCode::Char('a') if none && !actions => return Some(Handled::No),
                _ => {}
            }
            if heads {
                match key.code {
                    KeyCode::Char('j') | KeyCode::Down if none => {
                        return own(&|own| own.heads = false);
                    }
                    KeyCode::Char('k') | KeyCode::Up if none => return Some(Handled::Yes),
                    KeyCode::Enter | KeyCode::Char('s') if none => {
                        self.sort_col();
                        return Some(Handled::Yes);
                    }
                    // Off the headings, and drawn so, whatever takes the key.
                    _ => {
                        self.kept.borrow_mut().own.heads = false;
                        self.redraw();
                    }
                }
            }
            match key.code {
                KeyCode::Char('k') | KeyCode::Up if none && !counting => {
                    let at_top = self.here().1 == 0;
                    let can = self.kept.borrow().own.heads_y.is_some();
                    (at_top && can)
                        .then(|| own(&|own| own.heads = true))
                        .flatten()
                }
                KeyCode::Char('*') if plain => {
                    self.kept.borrow_mut().count = None;
                    self.like();
                    Some(Handled::Yes)
                }
                KeyCode::Char(' ') | KeyCode::Enter if none && on_group => {
                    self.flip_group();
                    Some(Handled::Yes)
                }
                _ => None,
            }
        }

        /// `s`: sorts by the cursor's column, up, then down, then not.
        fn sort_col(&self) {
            let next = {
                let mut kept = self.kept.borrow_mut();
                let Some(col) = kept.own.col_shown() else {
                    return;
                };
                let path = vec![col];
                let next = match &kept.sort {
                    Some((on, Dir::Asc)) if *on == path => Some((path, Dir::Desc)),
                    Some((on, Dir::Desc)) if *on == path => None,
                    _ => Some((path, Dir::Asc)),
                };
                kept.sort.clone_from(&next);
                next
            };
            self.sorted(next);
        }

        /// Opens or closes the cursor's group.
        fn flip_group(&self) {
            let mut kept = self.kept.borrow_mut();
            let Some(name) = kept
                .win
                .cursor()
                .and_then(|key| key.strip_prefix(GROUP))
                .map(ToOwned::to_owned)
            else {
                return;
            };
            let own = &mut kept.own;
            if !own.closed.remove(&name) {
                own.closed.insert(name);
            }
            own.opens = own.opens.wrapping_add(1);
            drop(kept);
            self.redraw();
        }

        /// On the first column of a nested table, `Right` (`open`) opens
        /// the cursor's row and `Left` folds it, or on a row with none
        /// open under it goes up to the row it's under. False when it
        /// does neither, for the key to do what it does elsewhere.
        fn fold(&self, open: bool) -> bool {
            let up = {
                let mut kept = self.kept.borrow_mut();
                let own_ok = kept.own.nest.is_some()
                    && kept.own.nested.built.is_some()
                    && kept.own.at_first_col();
                let Some(key) = kept.win.cursor().map(ToOwned::to_owned).filter(|_| own_ok) else {
                    return false;
                };
                let own = &mut kept.own;
                let Some(p) = own.nested.place(&key) else {
                    return false;
                };
                let has = own.nested.under[p] > 0;
                let is_open = own.nested.open[p];
                if open && has && !is_open {
                    own.unfolded.insert(key);
                    own.folds = own.folds.wrapping_add(1);
                    None
                } else if !open && has && is_open {
                    own.unfolded.remove(&key);
                    own.folds = own.folds.wrapping_add(1);
                    None
                } else if !open {
                    match own.nested.parent[p].and_then(|q| own.nested.row_slot[q]) {
                        Some(slot) => Some(slot),
                        None => return false,
                    }
                } else {
                    return false;
                }
            };
            match up {
                Some(slot) => self.go(slot),
                None => self.redraw(),
            }
            true
        }

        /// `Ctrl-c` copies, and so does visual mode's yank: what it chose,
        /// then back to normal.
        fn copy_key(&self, key: &KeyEvent, none: bool) -> Option<Handled> {
            match key.code {
                KeyCode::Char('c') if key.mods == Mods::CTRL => self.copy(),
                KeyCode::Char('y') if none && self.in_visual() => {
                    self.copy();
                    self.visual(false);
                }
                _ => return None,
            }
            Some(Handled::Yes)
        }

        /// The keys of two, as nvim's: `z` and a letter scroll the cursor's
        /// row or fold, and `y y` copies it. The first waits for the
        /// second. After a `z` any other key does nothing, and after a `y`
        /// it does what it does alone.
        fn two_keys(&self, key: &KeyEvent, none: bool, plain: bool) -> Option<Handled> {
            let before = self.kept.borrow_mut().own.before.take();
            match (before, key.code) {
                (Some('z'), KeyCode::Char(c @ ('z' | 't' | 'b'))) if none => self.scroll_row(c),
                (Some('z'), KeyCode::Char(c @ ('a' | 'o' | 'c' | 'R' | 'M'))) if plain => {
                    self.z_fold(c);
                }
                (Some('z'), _) => {}
                (Some('y'), KeyCode::Char('y')) if none => self.copy(),
                (_, KeyCode::Char(c @ ('z' | 'y'))) if none && (c == 'z' || !self.in_visual()) => {
                    let mut kept = self.kept.borrow_mut();
                    kept.own.before = Some(c);
                    kept.count = None;
                    kept.g = false;
                }
                _ => return None,
            }
            // A `j` that only ended a `z` isn't at the table's edge.
            Some(Handled::stay())
        }

        /// `z z`, `z t` and `z b`: the cursor's row to the middle, the top
        /// or the bottom of the view.
        fn scroll_row(&self, c: char) {
            {
                let mut fed = self.fed.borrow_mut();
                let mut kept = self.kept.borrow_mut();
                let kept = &mut *kept;
                let order = kept.own.order(kept.found.as_ref(), &mut fed.model);
                let signed = |n: usize| isize::try_from(n).unwrap_or(isize::MAX);
                let (at, lines) = (signed(kept.win.at()), signed(kept.win.lines.max(1)));
                let above = match c {
                    't' => 0,
                    'b' => lines - 1,
                    _ => lines / 2,
                };
                kept.win.scroll_to(&*order, at - above);
            }
            self.redraw();
        }

        /// `*`: only the rows with the cell under the cursor, or all of
        /// them again when they're that already. An empty cell and a group
        /// have nothing to go by.
        fn like(&self) {
            let had = {
                let fed = self.fed.borrow();
                let mut kept = self.kept.borrow_mut();
                let Some(col) = kept.own.col_shown() else {
                    return;
                };
                let cell = kept.win.cursor().and_then(|key| fed.model.get(key));
                let cell = cell.and_then(|row| row.cells.get(&col));
                let Some(cell) = cell.filter(|v| !v.is_null()).cloned() else {
                    return;
                };
                let like = Filter {
                    path: vec![col],
                    value: Some(cell),
                    any_of: Vec::new(),
                    between: None,
                };
                let was = kept.filter.take();
                if !was.as_ref().is_some_and(|was| was.same(&like)) {
                    kept.filter = Some(like);
                }
                was.is_some()
            };
            if had {
                self.emit(ListEvent {
                    event: "unfiltered".to_owned(),
                    ..ListEvent::default()
                });
            }
            self.redraw();
        }

        /// `z` then `c`: what nvim's folds do, on rows nested under rows or
        /// on groups. `a` opens or closes the fold under the cursor, `o`
        /// opens it, `c` closes it or, on a row with none open, the one
        /// it's in, `R` opens them all and `M` closes them all.
        fn z_fold(&self, c: char) {
            let nested = {
                let own = &self.kept.borrow().own;
                own.nest.is_some() && own.nested.built.is_some()
            };
            if nested {
                self.z_nested(c);
            } else {
                self.z_grouped(c);
            }
            self.redraw();
        }

        fn z_nested(&self, c: char) {
            let mut kept = self.kept.borrow_mut();
            let cursor = kept.win.cursor().map(ToOwned::to_owned);
            let own = &mut kept.own;
            let n = &own.nested;
            let key_of = |p: usize| {
                n.place_of
                    .iter()
                    .find(|(_, q)| **q == p)
                    .map(|(k, _)| k.clone())
            };
            let at = cursor.as_ref().and_then(|k| n.place_of.get(k).copied());
            // The fold to change, whether it opens, and the row the
            // cursor goes to when it's hidden.
            let mut to = None;
            let mut change: Vec<(String, bool)> = Vec::new();
            match (c, at) {
                ('R', _) => {
                    change = n
                        .place_of
                        .iter()
                        .filter(|(_, p)| n.under[**p] > 0)
                        .map(|(k, _)| (k.clone(), true))
                        .collect();
                }
                ('M', at) => {
                    let mut root = at;
                    while let Some(q) = root.and_then(|p| n.parent[p]) {
                        root = Some(q);
                    }
                    to = root.and_then(key_of);
                    own.unfolded.clear();
                }
                ('o', Some(p)) if n.under[p] > 0 => {
                    change.push((key_of(p).unwrap_or_default(), true));
                }
                ('a', Some(p)) if n.under[p] > 0 => {
                    change.push((key_of(p).unwrap_or_default(), !n.open[p]));
                }
                ('c', Some(p)) if n.under[p] > 0 && n.open[p] => {
                    change.push((key_of(p).unwrap_or_default(), false));
                }
                ('c' | 'a', Some(p)) => {
                    if let Some(q) = n.parent[p] {
                        to = key_of(q);
                        change.push((to.clone().unwrap_or_default(), false));
                    }
                }
                _ => {}
            }
            for (key, open) in change {
                if open {
                    own.unfolded.insert(key);
                } else {
                    own.unfolded.remove(&key);
                }
            }
            own.folds = own.folds.wrapping_add(1);
            if let (Some(to), Some(from)) = (to, cursor) {
                kept.win.rekey(|k| (k == from).then(|| to.clone()));
            }
        }

        fn z_grouped(&self, c: char) {
            let mut kept = self.kept.borrow_mut();
            let name = kept
                .win
                .cursor()
                .and_then(|key| key.strip_prefix(GROUP))
                .map(ToOwned::to_owned);
            let own = &mut kept.own;
            match (c, name) {
                ('R', _) => own.closed.clear(),
                ('M', _) => own.closed = own.grouped.group_at.keys().cloned().collect(),
                ('o', Some(name)) => {
                    own.closed.remove(&name);
                }
                ('c', Some(name)) => {
                    own.closed.insert(name);
                }
                ('a', Some(name)) => {
                    if !own.closed.remove(&name) {
                        own.closed.insert(name);
                    }
                }
                _ => return,
            }
            own.opens = own.opens.wrapping_add(1);
        }

        /// `Ctrl+c`: the chosen rows, or the cursor's, as tab-separated
        /// text under the headings, sent for the host to copy.
        fn copy(&self) {
            let text = {
                let mut fed = self.fed.borrow_mut();
                let kept = self.kept.borrow();
                let model = &mut fed.model;
                model.resort();
                let keys: Vec<String> = if kept.checked.is_empty() {
                    kept.win
                        .cursor()
                        .filter(|key| !is_group(key))
                        .map(ToOwned::to_owned)
                        .into_iter()
                        .collect()
                } else {
                    // In the order shown, so it pastes as it reads: group
                    // by group when grouped, and then any a search left
                    // out, in the sort's order.
                    let mut keys: Vec<String> = Vec::new();
                    let own = &kept.own;
                    if own.group.is_some() && own.grouped.built.is_some() {
                        let base = shown_order(model, kept.found.as_ref());
                        keys.extend(
                            own.grouped
                                .rows_in_order()
                                .into_iter()
                                .filter_map(|p| base.key(p))
                                .filter(|key| kept.checked.contains(*key))
                                .map(ToOwned::to_owned),
                        );
                    }
                    let seen: HashSet<String> = keys.iter().cloned().collect();
                    keys.extend(
                        (0..model.len())
                            .filter_map(|n| model.sorted_key(n))
                            .filter(|key| kept.checked.contains(*key) && !seen.contains(*key))
                            .cloned(),
                    );
                    keys
                };
                if keys.is_empty() {
                    return;
                }
                let columns = model.shown();
                let clean = |text: String| text.replace(['\t', '\n', '\r'], " ");
                let mut lines = vec![
                    columns
                        .iter()
                        .map(|c| clean(c.name.clone()))
                        .collect::<Vec<_>>()
                        .join("\t"),
                ];
                for key in &keys {
                    let Some(row) = model.get(key) else {
                        continue;
                    };
                    let cells: Vec<String> = columns
                        .iter()
                        .map(|c| clean(field_text(row.cells.get(&c.key), "")))
                        .collect();
                    lines.push(cells.join("\t"));
                }
                lines.join("\n")
            };
            self.emit(ListEvent::copied(&text));
        }

        /// The column at `x` along a row, by key.
        fn column_at(&self, x: u16) -> Option<String> {
            let own = &self.kept.borrow().own;
            x.checked_sub(own.lead).and_then(|cx| {
                own.laid
                    .iter()
                    .find(|(_, at, w)| cx >= *at && cx < at + w)
                    .map(|(key, _, _)| key.clone())
            })
        }

        /// A heading held down dragged or let go: dragged onto another, its
        /// column moves there; let go where it was, it sorts. Else the
        /// wheel's.
        fn mouse(&self, mouse: &MouseEvent) -> Handled {
            let held = self.kept.borrow().own.drag.clone();
            let Some((key, moved)) = held else {
                return self.wheel(mouse);
            };
            match mouse.kind {
                MouseKind::Drag => {
                    let over = mouse.hit.and_then(|at| self.column_at(at.local.0));
                    if let Some(over) = over.filter(|over| *over != key) {
                        self.move_to(&key, &over);
                        self.kept.borrow_mut().own.drag = Some((key, true));
                        self.redraw();
                    }
                    Handled::Yes
                }
                MouseKind::Up => {
                    self.kept.borrow_mut().own.drag = None;
                    if moved {
                        let event = crate::rows::columns_event(&self.fed.borrow().model);
                        self.emit(event);
                    } else {
                        self.kept.borrow_mut().own.col = Some(key);
                        self.sort_col();
                    }
                    Handled::Yes
                }
                _ => self.wheel(mouse),
            }
        }

        /// Moves column `key` to where `to` is.
        fn move_to(&self, key: &str, to: &str) {
            let mut fed = self.fed.borrow_mut();
            let model = &mut fed.model;
            let place = |model: &Model, k: &str| model.order().iter().position(|o| o == k);
            let Some(target) = place(model, to) else {
                return;
            };
            // A step at a time, as the menu moves one, to where `to` was.
            for _ in 0..model.order().len() {
                match place(model, key) {
                    Some(from) if from > target => model.move_column(key, true),
                    Some(from) if from < target => model.move_column(key, false),
                    _ => break,
                }
            }
        }

        fn click(&self, mouse: &MouseEvent) -> Handled {
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let (Some(hit), Some(at)) = (crate::list::row_hit(mouse), mouse.hit) else {
                return Handled::Yes;
            };
            let col = self.column_at(at.local.0);
            let crate::list::RowHit::Row(row) = hit else {
                if mouse.button == MouseButton::Right {
                    self.open_menu();
                } else if let Some(col) = col {
                    // Sorts when let go here, moves the column if dragged.
                    self.kept.borrow_mut().own.drag = Some((col, false));
                }
                return Handled::Yes;
            };
            {
                let mut kept = self.kept.borrow_mut();
                kept.own.heads = false;
                if col.is_some() {
                    kept.own.col = col;
                }
            }
            self.go(row);
            if self.kept.borrow().win.cursor().is_some_and(is_group) {
                self.flip_group();
                return Handled::Yes;
            }
            if mouse.button == MouseButton::Right {
                self.row_actions();
                return Handled::Yes;
            }
            let pressed = self.kept.borrow_mut().own.pressed.take();
            let double = pressed.is_some_and(|(px, py, at)| {
                (px, py) == (mouse.x, mouse.y) && at.elapsed() <= DOUBLE_CLICK
            });
            if double {
                self.pick();
            } else {
                self.kept.borrow_mut().own.pressed = Some((mouse.x, mouse.y, Instant::now()));
            }
            Handled::Yes
        }
    }

    /// The tones a row's text and ground take, and its column's.
    fn text_tone(model: &Model, row: &Row, key: &str) -> (Option<Tone>, Option<bool>) {
        let Some(column) = model.column(key) else {
            return (None, None);
        };
        let tick = if column.trend {
            model.tick_of(&row.key, key)
        } else {
            None
        };
        let sign = || {
            column
                .sign
                .then(|| row.cells.get(key).and_then(sign_tone))
                .flatten()
        };
        // A column's own tone first, so a book's bids stay bids as they
        // tick, then its sign, then its last move.
        let tone = column.tone.or_else(sign).or(tick.map(trend_tone));
        (tone, tick)
    }

    /// The alerts as a badge: the worst level's letter and how many.
    fn badge(model: &Model) -> Option<(String, Tone)> {
        let n = model.alerts.len();
        if n == 0 {
            return None;
        }
        let has = |level: &str| model.alerts.iter().any(|a| a.level == level);
        let (letter, tone) = if has("error") {
            ('E', Tone::Alert)
        } else if has("warn") {
            ('W', Tone::Warn)
        } else {
            ('I', Tone::Info)
        };
        Some((format!("{letter}:{n}"), tone))
    }

    pub(super) struct StreamTable;

    impl Component for StreamTable {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::StreamTable::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let mut skin = Skin::of(cx);
            let zone = skin.zone;
            if p.colours == Colours::BlueOrange {
                skin = skin.blue_orange();
            }
            let wiring = Wiring {
                feed: &p.feed,
                id: p.id.as_deref(),
                schema: p.schema.as_ref(),
                keep: p.keep,
                buffer: p.buffer,
                taps: &p.taps,
                events_to: p.events_to.as_ref(),
                on_event: p.on_event.as_ref(),
                on_pick: p.on_pick.as_ref(),
            };
            // Commands are taken before the rows and done after them, so
            // one sent after some rows, from any thread, finds them there.
            let (to_me, commands) = cx.use_stream::<serde_json::Value>(i3tui_kernel::Stream::new());
            let waited = p.control.as_ref().map(|control| control.connect(to_me));
            let frame = use_rows(cx, &wiring, p.sort.as_ref(), Own::default);
            let position_told = cx.use_ref(|| None::<(usize, usize)>);
            if let Some(waited) = waited {
                // The code's sort first, so a view put back wins over it.
                frame.kept.borrow_mut().sort_given(p.sort.as_ref());
                let ctl = frame.ctl(None, None, p.multi);
                for command in waited.iter().chain(&commands) {
                    ctl.command(command);
                }
            }
            let fed_by = frame.feed.clone();
            let (area, focused, now) = (frame.area, frame.focus.shown(), frame.now);

            let mut guard = frame.fed.borrow_mut();
            let fed_now = &mut *guard;
            let mut guard_kept = frame.kept.borrow_mut();
            let st = &mut *guard_kept;
            // A live feed's first load, for the top line.
            let live = !matches!(frame.feed, super::Feed::Rows(_));
            Load::step(&mut st.own, fed_now, live, now);
            let load_mark = st.own.load.mark(now, skin.look.still);
            let model = &mut fed_now.model;
            let red_up = model.red_up || p.colours == Colours::RedUp;
            st.own.parts = Parts {
                bar: p.parts.bar && !model.left_out.status,
                menu: p.parts.menu && !model.left_out.menu,
                actions: p.parts.actions && !model.left_out.actions,
                scrollbar: p.parts.scrollbar,
            };

            // The sort, held between resorts unless it's live.
            st.sort_given(p.sort.as_ref());
            st.sort_model(model, true);
            // The default, newest first by its time, puts a new row at the
            // top as it comes: held, it would wait at the bottom for the
            // next sort. A sort chosen is held as `resort` says.
            let chosen = st.sort.as_ref().is_some_and(|(path, _)| !path.is_empty());
            model.hold(p.resort != Resort::Live && chosen);
            let own = &mut st.own;
            let sort_now = model.sort().map(|(key, up)| (key.to_owned(), up));
            if sort_now != own.sort_seen {
                own.sort_seen = sort_now;
                own.sorted_at = now;
            }
            let due = match p.resort {
                Resort::Every(every) => now.saturating_sub(own.sorted_at) >= every,
                Resort::OnKey | Resort::Live => false,
            };
            if due || std::mem::take(&mut own.resort_now) {
                model.release();
                own.sorted_at = now;
            }
            {
                let _sort = cx.span("sort");
                model.resort();
            }

            // New rows flash once, and ticked cells flash.
            st.mark(model, now, FLASH);
            let touched = model.take_touched();
            // Rows changed in place; a full reread counts as one refresh.
            match &touched {
                i3tui_rows::Touched::Rows(keys) => {
                    cx.counter("rows_changed")
                        .add(u64::try_from(keys.len()).unwrap_or(u64::MAX));
                }
                i3tui_rows::Touched::All => cx.counter("rereads").add(1),
            }
            cx.gauge("rows")
                .set(f64::from(u32::try_from(model.len()).unwrap_or(u32::MAX)));
            let times = Times::of(model, zone);
            find(model, st, &touched, &times);
            let own = &mut st.own;
            own.group.clone_from(&p.group);
            if let Some(field) = &p.group {
                let _group = cx.span("group");
                own.grouped.refresh(
                    model,
                    st.found.as_ref(),
                    field,
                    &own.closed,
                    own.opens,
                    &touched,
                );
            }
            own.nest = p.nest.clone().filter(|_| p.group.is_none());
            if let Some(field) = &own.nest {
                let _nest = cx.span("nest");
                own.nested.refresh(
                    model,
                    st.found.as_ref(),
                    field,
                    &own.unfolded,
                    own.folds,
                    &touched,
                );
            }

            // The columns shown, and how wide each wants to be.
            let shown: Vec<(String, String, bool, bool)> = model
                .shown()
                .iter()
                .map(|c| {
                    let name = match p.case {
                        Case::Upper => c.name.to_uppercase(),
                        Case::AsGiven => c.name.clone(),
                    };
                    let number = matches!(c.kind, ColumnKind::Number);
                    (c.key.clone(), name, number, c.trend)
                })
                .collect();
            let paths: Vec<Vec<String>> = shown.iter().map(|c| vec![c.0.clone()]).collect();
            let widest = st.own.widths.of(model, &paths, &touched, &times);
            let spec = |key: &str| p.columns.iter().find(|c| c.key == key);
            let mut wants: Vec<(u16, u8, bool)> = shown
                .iter()
                .zip(&widest)
                .map(|((key, name, _, trend), w)| {
                    let natural = (*w + u16::from(*trend)).max(width(name).get()).max(1);
                    match spec(key) {
                        Some(c) => (c.width.unwrap_or(natural), c.priority, c.fill),
                        None => (natural, 1, false),
                    }
                })
                .collect();
            // A nested table's first column has room for its arrows too.
            if st.own.nest.is_some()
                && st.own.nested.built.is_some()
                && let Some(first) = wants.first_mut()
            {
                first.0 = first.0.saturating_add(st.own.nested.lead_room());
            }

            // Geometry.
            let border = match p.border {
                Border::Auto if frame.framed => Border::None,
                b => b,
            };
            let glyphs = border.glyphs();
            let edge = u16::from(glyphs.is_some());
            let inner_h = area.height.saturating_sub(edge * 2);
            let bar_on = st.own.parts.bar && focused && inner_h >= 3;
            let heads_on = match p.headings {
                Headings::WhenFocused => focused,
                Headings::Always => true,
                Headings::Never => false,
            } && inner_h >= 2 + u16::from(bar_on);
            let height = usize::from(inner_h - u16::from(bar_on) - u16::from(heads_on));
            let lead = 1 + if p.multi { 4 } else { 0 };
            let (view, n, moved) = settle(st, model, None, height, 0);
            let scroll = u16::from(n > height && height > 0);
            let row_w = area.width.saturating_sub(edge * 2 + scroll);
            let room = row_w.saturating_sub(lead + 1);
            let own = &mut st.own;
            let col_at = own
                .col
                .as_ref()
                .and_then(|c| shown.iter().position(|s| s.0 == *c));
            let mut start = own.scroll;
            let (laid, kept_cols) = lay(&wants, room, p.pin, col_at.unwrap_or(0), &mut start);
            let kept_for = (own.col.clone(), room);
            if own
                .scroll_for
                .as_ref()
                .is_none_or(|(col, was)| *col != own.col || *was == room)
            {
                own.scroll = start;
                own.scroll_for = Some(kept_for);
            }
            own.cols = kept_cols.iter().map(|&i| shown[i].0.clone()).collect();
            if own.col.is_none() {
                let start = p.start_column.as_ref().filter(|k| own.cols.contains(k));
                own.col = start.or_else(|| own.cols.first()).cloned();
            }
            own.laid = laid
                .iter()
                .map(|&(i, x, w)| (shown[i].0.clone(), x, w))
                .collect();
            own.lead = lead;
            own.first = shown.first().map(|c| c.0.clone());
            let heads_y = heads_on.then_some(edge);
            own.heads_y = heads_y;
            // Kept while the headings are hidden, so a pane made too
            // small for them and big again is still on them.
            let (heads_cursor, col) = (own.heads && heads_on, own.col_shown());
            let rows_y = edge + u16::from(heads_on);
            st.placed = Placed {
                view,
                rows: Rect::new(
                    edge,
                    rows_y,
                    row_w,
                    u16::try_from(height).unwrap_or(u16::MAX),
                ),
                screen: area,
                inside: Rect::new(
                    area.x + edge,
                    area.y + edge,
                    area.width.saturating_sub(edge * 2),
                    inner_h,
                ),
            };

            // The headings.
            let band = if skin.look.plain {
                Style::new().add_modifier(Modifier::REVERSED)
            } else {
                skin.ground(skin.band())
            };
            let sorted = model.sort().map(|(key, up)| (key.to_owned(), up));
            let heads = heads_on.then(|| {
                let cells = laid
                    .iter()
                    .map(|&(i, x, w)| {
                        let (key, name, number, _) = &shown[i];
                        let on = col.as_deref() == Some(key.as_str());
                        let style = if on && heads_cursor && focused {
                            skin.cursor()
                        } else if on && focused {
                            skin.ink(skin.glow()).patch(bold())
                        } else {
                            skin.ink(skin.role(Role::Title)).patch(bold())
                        };
                        Cell {
                            x,
                            w,
                            text: name.clone(),
                            right: *number,
                            style,
                            ground: (on && heads_cursor && focused).then_some(skin.cursor()),
                            trend: false,
                            arrow: None,
                        }
                    })
                    .collect();
                (cells, band)
            });

            // The cursor's place among the rows for the bar, the group
            // lines not counted.
            let grouped = st.own.group.is_some() && st.own.grouped.built.is_some();
            let rank = if grouped {
                st.own.grouped.rank(view.cursor).unwrap_or(0)
            } else {
                view.cursor + 1
            };
            // The rows in view.
            let keys: Vec<Option<String>> = {
                let order = st.own.order(st.found.as_ref(), model);
                (0..height)
                    .map(|line| {
                        view.row(line, n)
                            .and_then(|r| order.key(r))
                            .map(ToOwned::to_owned)
                    })
                    .collect()
            };
            let chosen = skin.cursor();
            let nested =
                (st.own.nest.is_some() && st.own.nested.built.is_some()).then_some(&st.own.nested);
            let mut lines = Vec::with_capacity(height);
            for (line, key) in keys.iter().enumerate() {
                let Some(key) = key else {
                    lines.push(None);
                    continue;
                };
                let cursor = view.row(line, n) == Some(view.cursor) && !heads_cursor;
                if let Some(name) = key.strip_prefix(GROUP) {
                    let own = &st.own;
                    let open = !own.closed.contains(name);
                    let len = own
                        .grouped
                        .groups
                        .iter()
                        .find(|g| g.name == name)
                        .map_or(0, |g| g.len);
                    let arrow = if open { "▾" } else { "▸" };
                    lines.push(Some(Line::Group {
                        text: format!("{arrow} {name}  {len}"),
                        style: if cursor {
                            chosen
                        } else {
                            skin.ink(skin.role(Role::Title)).patch(bold())
                        },
                        ground: Some(if cursor { chosen } else { band }),
                        cursor,
                    }));
                    continue;
                }
                let Some(row) = model.get(key) else {
                    lines.push(None);
                    continue;
                };
                let hl = row.highlight;
                let alert_row = hl == Some(Tone::Alert);
                let (hl_text, hl_ground) = match hl {
                    Some(t) => {
                        let (text, ground) = skin.tone(t, red_up);
                        (Some(text), ground)
                    }
                    None => (None, None),
                };
                let mut ground = hl_ground;
                let age = st.news.get(&row.key).map(|at| now.saturating_sub(*at));
                if age.is_some_and(|a| a < FLASH) {
                    ground = flash(&skin, None, hl, red_up).or(ground);
                }
                if cursor {
                    ground = Some(chosen);
                }
                let cells = laid
                    .iter()
                    .map(|&(i, x, w)| {
                        let (ckey, _, number, trend) = &shown[i];
                        let (tone, tick) = text_tone(model, row, ckey);
                        let coloured = !alert_row && tone.is_some();
                        let mut style = match (alert_row, tone) {
                            (false, Some(t)) => skin.tone(t, red_up).0,
                            _ => hl_text.unwrap_or_else(|| skin.text()),
                        };
                        let mut cell_ground = None;
                        let ticked = st.flashes.cell(&row.key, ckey);
                        if ticked.is_some() && skin.look.plain {
                            // With no colour a flash is bold.
                            style = style.patch(bold());
                        }
                        if let Some(up) = ticked
                            && let Some(flashed) = flash(&skin, Some(up), None, red_up)
                        {
                            if cursor {
                                // The cursor's ground wins, and the flash
                                // keeps only its colour.
                                let moved = skin.tone(trend_tone(up), red_up).0;
                                style = moved.fg.map_or(chosen, |fg| chosen.fg(fg));
                            } else {
                                style = flashed;
                                cell_ground = Some(flashed);
                            }
                        } else if cursor {
                            style = match style.fg.filter(|_| coloured || hl.is_some()) {
                                Some(fg) => chosen.fg(fg),
                                None => chosen,
                            };
                        }
                        let arrow = tick.filter(|_| *trend).map(|up| {
                            let glyph = if up { "▲" } else { "▼" };
                            let style = skin.tone(trend_tone(up), red_up).0;
                            let style = match (cell_ground, cursor) {
                                (Some(g), _) => g,
                                (None, true) => style.fg.map_or(chosen, |fg| chosen.fg(fg)),
                                (None, false) => style,
                            };
                            (glyph, style)
                        });
                        let mut text = cell_text(ckey, row.cells.get(ckey), &times, "");
                        if let Some(nested) = nested {
                            if p.nest_count.as_deref() == Some(ckey.as_str()) {
                                text = nested.count(&row.key, w);
                            }
                            if i == 0 {
                                text.insert_str(0, &nested.lead(&row.key));
                            }
                        }
                        Cell {
                            x,
                            w,
                            text,
                            right: *number,
                            style,
                            ground: cell_ground,
                            trend: *trend,
                            arrow,
                        }
                    })
                    .collect();
                let check = p.multi.then(|| {
                    let style = if cursor { chosen } else { skin.text() };
                    (st.checked.contains(&row.key), style)
                });
                lines.push(Some(Line::Row {
                    cells,
                    ground,
                    check,
                    cursor,
                }));
            }

            // The bar: the title, the status, where the cursor is, the
            // sort, what's held, the alerts and the keys.
            let total = model.len();
            let position = (if total == 0 { 0 } else { rank }, total);
            if *position_told.borrow() != Some(position) {
                *position_told.borrow_mut() = Some(position);
                crate::base::fire(p.on_position.as_ref(), position);
            }
            let live = !matches!(frame.feed, crate::rows::Feed::Rows(_));
            let drifted = model.drifted();
            let held = drifted && sorted.is_some() && p.resort != Resort::Live;
            // Its search is typed into: letters go in as typed.
            let typing = st.typing;
            // A search typed meanwhile is typed: its keys aren't visual mode's.
            let choosing = st.visual.is_some() && !typing;
            let bar = bar_on.then(|| {
                let muted = skin.muted();
                let text = skin.text();
                let sm = skin.bp >= Breakpoint::Sm;
                let md = skin.bp >= Breakpoint::Md;
                let searching = st.typing || !st.query.is_empty();
                if searching {
                    let mut left = vec![("/ ".to_owned(), muted), (st.query.clone(), text)];
                    if st.typing {
                        left.push(("▏".to_owned(), skin.ink(skin.glow())));
                    }
                    let hits = st.found.as_ref().map_or(0, |f| f.keys.len());
                    let at = if hits == 0 { 0 } else { rank };
                    return Bar {
                        left,
                        right: (format!("{at} of {hits}  n N ⎋"), muted),
                        ground: band,
                    };
                }
                let mut left = Vec::new();
                let title = p.title.clone().or_else(|| model.title.clone());
                if let Some(title) = title {
                    let style = skin.ink(skin.role(Role::Title)).patch(bold());
                    left.push((format!("{title}  "), style));
                }
                let status = model
                    .status
                    .clone()
                    .or_else(|| live.then(|| "live".to_owned()));
                if let Some(status) = status {
                    left.push((format!("{status}  "), skin.ink(skin.role(Role::Ok))));
                }
                let at = if n == 0 { 0 } else { rank };
                let count = match &st.found {
                    Some(found) => format!("{at}/{} of {total}  ", found.keys.len()),
                    None => format!("{at}/{total}  "),
                };
                left.push((count, muted));
                if let Some(filter) = &st.filter {
                    left.push((format!("only {}  ", filter.text()), text));
                }
                if sm && let Some((key, up)) = &sorted {
                    let name = model.column(key).map_or(key.as_str(), |c| c.name.as_str());
                    let way = if *up { "▴" } else { "▾" };
                    left.push((format!("{name} {way}  "), text));
                }
                if held {
                    let secs = now.saturating_sub(st.own.sorted_at).as_secs();
                    left.push((format!("held {secs} s  "), muted));
                }
                if p.multi {
                    let count = st.checked.iter().filter(|k| model.has_row(k)).count();
                    left.push((format!("{count} chosen  "), text));
                }
                if sm && let Some((said, tone)) = badge(model) {
                    let (ink, ground) = skin.tone(tone, red_up);
                    let style = ground.map_or(ink, |g| g.patch(ink));
                    left.push((format!(" {said} "), style));
                }
                let mut keys = String::from("hjkl /");
                if st.own.parts.actions && !model.actions.is_empty() {
                    keys.push_str(" a");
                }
                if st.own.parts.menu {
                    keys.push_str(" m");
                }
                Bar {
                    left,
                    right: (if md { keys } else { String::new() }, muted),
                    ground: band,
                }
            });

            let top = usize::try_from(view.top.max(0)).unwrap_or(0);
            let thumb = crate::reading::thumb(n, top, height)
                .filter(|_| p.parts.scrollbar)
                .map(|(at, len)| {
                    (
                        u16::try_from(at).unwrap_or(0),
                        u16::try_from(len).unwrap_or(1),
                    )
                });
            let outline = glyphs.map(|glyphs| {
                if focused {
                    Outline::focused(&skin, glyphs)
                } else {
                    Outline::container(&skin, glyphs, skin.role(Role::Unfocused))
                }
            });
            let natural: u16 = wants
                .iter()
                .map(|w| w.0 + 1)
                .fold(0u16, u16::saturating_add);
            let size = Size {
                width: natural.saturating_add(lead + edge * 2 + 1),
                height: u16::try_from(total).unwrap_or(u16::MAX).saturating_add(
                    edge * 2 + u16::from(p.parts.bar) + u16::from(p.headings != Headings::Never),
                ),
            };

            let (mut every, mut moving) = st.pace(now, true);
            if held || matches!(p.resort, Resort::Every(_)) && drifted {
                every = every.min(Duration::from_secs(1));
                moving = true;
            }
            // The sweep moves while it waits; the time goes when it's said.
            match st.own.load {
                Load::Waiting { .. } if !skin.look.still => {
                    every = every.min(LOAD_STEP);
                    moving = true;
                }
                Load::Took { until, .. } => {
                    every = every.min(until.saturating_sub(now).max(Duration::from_millis(1)));
                    moving = true;
                }
                _ => {}
            }
            let actions = st.actions.as_ref().map(|a| a.shown(area));
            let menu = st
                .menu
                .as_ref()
                .map(|menu| menu.shown(&facts(st, fed_now, &frame.feed, false, Vec::new()), area));
            let focusable = total > 0;
            drop(guard_kept);
            drop(guard);
            let _ = cx.use_tick_when(every, moving);
            let on_select = p.on_select.clone().map(|f| {
                Callback::new(move |key: String| {
                    if !is_group(&key) {
                        f.call(key);
                    }
                })
            });
            if let Some(key) = moved {
                fire(on_select.as_ref(), key);
            }

            let rows = (0..lines.len()).map(|line| view.row(line, n)).collect();
            let body = Body {
                load: outline.and(load_mark),
                frame: outline,
                heads,
                lines,
                rows,
                bar,
                lead,
                thumb,
                mark: skin.ink(skin.glow()),
                track: skin.ink(skin.role(Role::Unfocused)),
                knob: skin.ink(skin.glow()),
                size,
            };
            let ctl = frame.ctl(on_select.as_ref(), p.on_choose.as_ref(), p.multi);
            let (panel, menu) = ctl.panels(actions, menu);
            let (keys, clicks, wheel) = (ctl.clone(), ctl.clone(), ctl);
            let rows = leaf(body)
                .focusable(focusable)
                .typing(typing)
                .key_mode(choosing.then_some(KeyMode::Visual))
                .on_key(move |key: &KeyEvent| keys.key(key))
                .on_click(move |mouse: &MouseEvent| clicks.click(mouse))
                .on_mouse(move |mouse: &MouseEvent| wheel.mouse(mouse));
            let stack = Element::from(Stack::new().child(rows).child(panel).child(menu));
            let stack = with_badge(cx, stack, &fed_by, Some(p.border));
            if p.colours == Colours::BlueOrange {
                // The panels draw with the same colours.
                Provider::new(skin.theme().clone()).child(stack).into()
            } else {
                stack
            }
        }
    }
}
