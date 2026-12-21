//! A table's model: the columns, rows, actions and alerts its source
//! sent, and how this table shows them (column order, hidden columns,
//! sort). Pure: read and tested without a terminal or a clock.
//!
//! The source sends JSON objects ([`Model::apply`]). Its first is its
//! **schema**: `{"schema": {"title", "columns": [{"key", "name", "type"}],
//! "actions": [...], "menu"}}`, the columns' types `string`, `number`,
//! `bool` or `time`. A column may also say `display`, `editable` and its
//! own `actions`. A column of objects or arrays sorts by their count.
//! `"menu": false`, `"actions": false` and `"status": false`
//! leave the table's menu, actions and status bar out;
//! no row is taken before it, and a later one replaces the columns and
//! actions (the rows kept). Then each says one or more of `title`,
//! `status`, `rows` (all of them, in place of those there), `upsert` (by
//! key: changed or added), `remove` (keys), `alert` / `alerts`, and
//! `clear` (`"rows"`, `"alerts"`).
//!
//! An action is `{"key", "name", "fields", "intent"}`, its name as
//! `label` too, and may say:
//! - `"toggle": "watched"`: on or off for each row, its state the row's
//!   `watched` field (true, `"on"` or a number not 0 is on).
//! - `"cycle": {"field": "alert", "states": ["off", "price", "volume"]}`:
//!   one of these for each row, from its `alert` field, the first if
//!   it's none of them.
//! - `"when": {"field": "state", "is": "ERROR"}`: offered only on rows
//!   whose `state` is `ERROR`. `is` and `not` take a value or a list of
//!   them, and `field` may name a field inside one, `"author.desk"`.
//!   A number and text that reads as one are compared by value, so
//!   `"1"` is `1`. Two texts are compared as written, so `"1.10"` is not
//!   `"1.1"`. Whole numbers are compared whole, so two ids past 2^53
//!   stay two. That's [`i3tui_num::Value::same`].
//!
//! Every cell is read as a number, text, a flag or nothing by one
//! function, [`value_of`], and sorts by [`i3tui_num::Value`]'s order:
//! numbers by value (text that reads as one among them), then flags,
//! then text, case aside, with empty cells last either way.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use serde_json::Value;

use crate::num::{self, Finite, Number};

/// The colour code's tones, owned by the theme.
pub use i3tui_theme::Tone;

/// The most rows a table keeps: past it, rows added are refused, unless
/// it keeps only its newest ([`Model::keep_last`]).
pub const MOST_ROWS: usize = 100_000;

/// The most [`Model::keep_last`] keeps: a sixteenth under [`MOST_ROWS`],
/// so the rows over it before a batch goes stay under the cap.
pub const MOST_KEPT: usize = MOST_ROWS - MOST_ROWS / 16;

/// The most columns a table keeps.
pub const MOST_COLUMNS: usize = 256;

/// The most actions a table offers.
pub const MOST_ACTIONS: usize = 36;

/// The most alerts kept: the oldest go.
pub const MOST_ALERTS: usize = 200;

/// The longest text of a cell kept, in characters: past it, cut.
pub const LONGEST_CELL: usize = 1024;

/// The tones a source may name.
const TONES: &str = "up, down, buy, sell, warn, alert, info or muted";

/// The most trend cells' moves kept for the holder to take: past it, the
/// oldest go (a holder that never draws).
const MOST_NEW_TICKS: usize = 4096;

/// The most new keys kept for the holder to take: past it, the oldest go.
const MOST_NEW_KEYS: usize = 4096;

/// What a column holds, as its schema says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColumnKind {
    /// Text: drawn from the left, sorted by its letters.
    #[default]
    Text,
    /// Numbers: drawn from the right, sorted by value.
    Number,
    /// True or false.
    Bool,
    /// An instant: an RFC 3339 string or epoch milliseconds, sorted by
    /// when it is. A time with no zone (`2026-12-19T10:30:00`) does not
    /// read as a time.
    Time,
}

/// A column, as its source's schema names it.
// One flag for each thing a schema's column can say.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// Its key: the field of a row's cells it shows.
    pub key: String,
    /// Its heading.
    pub name: String,
    /// What it holds.
    pub kind: ColumnKind,
    /// A price that ticks (`"trend": true`): each change of a cell's
    /// number marked up or down, and flashed.
    pub trend: bool,
    /// A change or a profit (`"sign": true`): above nought in the up
    /// colour, below in the down colour.
    pub sign: bool,
    /// Every cell in one tone (`"tone": "bid"`: a book's bid side).
    pub tone: Option<Tone>,
    /// The field a list shows for a row (`"display": true`).
    pub display: bool,
    /// A field the holder may edit (`"editable": true`).
    pub editable: bool,
    /// The actions on this field (`"actions": [...]`).
    pub actions: Vec<Action>,
}

/// A row: its key, its cells by column key, and the FDC3 context it is,
/// if its source says.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Its key: the source names a row by it to change or remove it.
    pub key: String,
    /// Its cells, by column key.
    pub cells: HashMap<String, Value>,
    /// The FDC3 context it is (`{"type": "fdc3.instrument", ...}`).
    pub context: Option<Value>,
    /// The tone the whole row is drawn in (`"highlight": "buy"`).
    pub highlight: Option<Tone>,
}

/// What a field of an action's form holds.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    /// One line of text.
    String,
    /// Lines of text.
    Text,
    /// A number from `min` to `max`, each if given.
    Number {
        /// The least it may be.
        min: Option<Finite>,
        /// The most it may be.
        max: Option<Finite>,
    },
    /// One of these.
    Choice(Vec<String>),
    /// On or off.
    Bool,
    /// A passphrase, typed hidden, of at least `least` characters.
    Password {
        /// The fewest characters it may have.
        least: usize,
    },
    /// A number from `min` to `max` by `step`, on a slider.
    Slider {
        /// Its least.
        min: Finite,
        /// Its most.
        max: Finite,
        /// Its step (0: a hundredth of the range).
        step: Finite,
    },
    /// One of these, all shown in a row.
    Radio(Vec<String>),
    /// Any of these, checkboxes in a row.
    Checks(Vec<String>),
    /// A day, `2026-12-13`, from `first` to `last` if given (days since
    /// 1970-01-01).
    Date {
        /// The first day it may be.
        first: Option<i64>,
        /// The last day it may be.
        last: Option<i64>,
    },
}

/// A field of an action's form.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldSpec {
    /// Its name, in the values sent.
    pub name: String,
    /// Its label, on the form.
    pub label: String,
    /// What it holds.
    pub kind: FieldKind,
    /// Whether it may not be left empty.
    pub required: bool,
    /// What to say when the value is wrong: the source's words.
    pub message: Option<String>,
    /// Its value to begin with.
    pub default: Option<String>,
    /// The column whose cell in the row acted on it begins with, over
    /// `default` (an edit form showing what is there).
    pub from: Option<String>,
}

/// An action on a row: its key, its name, its form (none: it runs at
/// once), and the FDC3 intent it raises with the row's context.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    /// The key that runs it, in the actions popup.
    pub key: char,
    /// Its name.
    pub name: String,
    /// Its form's fields: none, it runs at once.
    pub fields: Vec<FieldSpec>,
    /// The FDC3 intent it raises.
    pub intent: Option<String>,
    /// Whether it runs, or flips or steps a state the row holds.
    pub state: ActionState,
    /// The rows it's offered on: all of them with none.
    pub when: Option<When>,
}

/// What state an action keeps on each row.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum ActionState {
    /// None: it runs.
    #[default]
    Run,
    /// On or off, read from the row's `field`.
    Toggle {
        /// The field holding it.
        field: String,
    },
    /// One of `states`, read from the row's `field`.
    Cycle {
        /// The field holding it.
        field: String,
        /// Its states, in the order it steps through them.
        states: Vec<String>,
    },
}

/// Which rows an action is offered on: those whose field is one of `is`
/// (any, with none) and none of `not`.
#[derive(Debug, Clone, PartialEq)]
pub struct When {
    /// The field, outermost first: `["author", "desk"]`.
    pub field: Vec<String>,
    /// What it may be, read once by [`value_of`].
    pub is: Vec<num::Value>,
    /// What it may not be.
    pub not: Vec<num::Value>,
}

impl When {
    /// Whether it holds for `row`.
    #[must_use]
    pub fn holds(&self, row: &Row) -> bool {
        let value = value_of(value_at(row, &self.field).unwrap_or(&Value::Null));
        let one_of = |all: &[num::Value]| all.iter().any(|v| v.same(&value));
        (self.is.is_empty() || one_of(&self.is)) && !one_of(&self.not)
    }
}

/// A JSON value as a cell holds it, the one place a cell is read: a
/// JSON integer a whole number, exact past 2^53, another number a
/// [`Finite`], a string text (read for a number once), a bool a flag,
/// null nothing, and an object or an array its JSON as text.
#[must_use]
pub fn value_of(value: &Value) -> num::Value {
    match value {
        Value::Null => num::Value::Empty,
        Value::Bool(on) => num::Value::Flag(*on),
        Value::Number(number) => {
            if let Some(whole) = number.as_i64() {
                num::Value::from(whole)
            } else if let Some(whole) = number.as_u64() {
                num::Value::from(whole)
            } else {
                // serde_json holds no NaN or infinity.
                num::Value::from(number.as_f64().unwrap_or_default())
            }
        }
        Value::String(text) => num::Value::text(text),
        other => num::Value::text(&other.to_string()),
    }
}

impl Action {
    /// Whether it's offered on `row`.
    #[must_use]
    pub fn offered(&self, row: &Row) -> bool {
        self.when.as_ref().is_none_or(|when| when.holds(row))
    }

    /// Its state on `row`: `on` or `off` for a toggle, a cycle's state,
    /// none for an action that runs.
    #[must_use]
    pub fn state_of(&self, row: &Row) -> Option<String> {
        match &self.state {
            ActionState::Run => None,
            ActionState::Toggle { field } => {
                let on = match row.cells.get(field) {
                    Some(Value::Bool(on)) => *on,
                    Some(Value::String(text)) => text.eq_ignore_ascii_case("on"),
                    Some(other) => number_of(other).is_some_and(|n| !n.is_zero()),
                    None => false,
                };
                Some(if on { "on" } else { "off" }.to_owned())
            }
            ActionState::Cycle { field, states } => {
                let now = row.cells.get(field).map(|v| shown(Some(v)));
                now.filter(|now| states.contains(now))
                    .or_else(|| states.first().cloned())
            }
        }
    }

    /// The state running it on `row` sets: a toggle flipped, a cycle's
    /// next state. None for an action that runs.
    #[must_use]
    pub fn next_state(&self, row: &Row) -> Option<String> {
        let now = self.state_of(row)?;
        match &self.state {
            ActionState::Run => None,
            ActionState::Toggle { .. } => Some(if now == "on" { "off" } else { "on" }.to_owned()),
            ActionState::Cycle { states, .. } => {
                let at = states.iter().position(|s| *s == now).unwrap_or(0);
                states.get((at + 1) % states.len().max(1)).cloned()
            }
        }
    }
}

/// The field at `path` in `row`, outermost first: `["author", "desk"]`
/// is the `desk` of its `author` object. An array's items go by index.
#[must_use]
pub fn value_at<'a>(row: &'a Row, path: &[String]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    inside(row.cells.get(first)?, rest)
}

/// The field at `path` inside `value`, outermost first.
#[must_use]
pub fn inside<'a>(value: &'a Value, path: &[String]) -> Option<&'a Value> {
    path.iter().try_fold(value, |value, key| match value {
        Value::Object(o) => o.get(key),
        Value::Array(a) => a.get(key.parse::<usize>().ok()?),
        _ => None,
    })
}

/// An alert the source sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    /// Its number among every alert the table took, from 1: what keeps
    /// the Alerts tab's highlight on it as others come and go.
    pub id: u64,
    /// `info`, `warn` or `error`.
    pub level: String,
    /// What it says.
    pub text: String,
    /// The row it is about, by key.
    pub row: Option<String>,
    /// When it came, as `HH:MM:SS` local time.
    pub at: String,
}

/// A column's numbers: least, most and mean, over the rows that hold a
/// number there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    /// The least.
    pub min: Finite,
    /// The most.
    pub max: Finite,
    /// The mean.
    pub mean: Finite,
}

/// What a column's schema entry says besides its key, name and type.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)]
struct Look {
    trend: bool,
    sign: bool,
    tone: Option<Tone>,
    display: bool,
    editable: bool,
    actions: Vec<Action>,
}

/// What a table's source left out of it, in its schema.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LeftOut {
    /// Its menu (`"menu": false`).
    pub menu: bool,
    /// Its actions (`"actions": false` in place of a list): no `A`, none
    /// run.
    pub actions: bool,
    /// Its status bar (`"status": false`): the row it would take is the
    /// rows'.
    pub status: bool,
}

/// The rows that changed since a holder last asked
/// ([`Model::take_touched`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Touched {
    /// Any row may have changed, come or gone: read them all again.
    All,
    /// Only these rows changed, by key. They're all still there.
    Rows(Vec<String>),
}

impl Default for Touched {
    fn default() -> Self {
        Self::Rows(Vec::new())
    }
}

/// Whether rows keep their places as they change.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Hold {
    /// They move as they change.
    #[default]
    Off,
    /// They stay, in their sort's order.
    Held,
    /// They stay, and a row's sort field changed, so they're out of order.
    Drifted,
}

/// What a row sorts by, read once a change so a compare parses nothing.
/// Instants first, then cells in [`num::Value`]'s order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum SortKey {
    /// A time column's instant, in epoch milliseconds.
    Instant(i64),
    /// The cell, its text in lower case.
    Cell(num::Value),
}

/// More rows moved by one change than this, and the whole order is made
/// again in place of moving each.
const MOST_MOVED: usize = 256;

/// A table's model.
#[derive(Debug, Default)]
pub struct Model {
    /// Its title, as its source said.
    pub title: Option<String>,
    /// What its source says it is doing.
    pub status: Option<String>,
    columns: Vec<Column>,
    rows: Vec<Row>,
    /// Each row's id by key: its place in `rows` and `row_base`, so the
    /// oldest rows dropped from the front ([`Model::keep_last`]) leave
    /// every other id as it was. Read with [`Model::at`].
    index: HashMap<String, usize>,
    /// What the first row's id is less its place: how many rows have gone
    /// from the front since the rows were last numbered.
    row_base: usize,
    /// How many of the newest rows it keeps, the oldest going in batches
    /// past it; none to keep every row up to [`MOST_ROWS`].
    keep: Option<usize>,
    /// The actions on its rows.
    pub actions: Vec<Action>,
    /// Newest last.
    pub alerts: VecDeque<Alert>,
    /// How many alerts it has taken, the ones gone included: the last
    /// one's id.
    alerts_taken: u64,
    /// The columns' keys in the order shown: this pane's, kept as the
    /// source's columns change.
    order: Vec<String>,
    /// The columns hidden here.
    hidden: BTreeSet<String>,
    /// The column sorted by and whether up (least first).
    sort: Option<(String, bool)>,
    /// The field inside the sorted column's cells sorted by, outermost
    /// first. Empty for the cell itself.
    sort_inside: Vec<String>,
    /// The rows' places in `rows`, in the order shown. A row whose sort
    /// field changed moves on its own; the whole order is made again
    /// only when it's stale.
    sorted: VecDeque<usize>,
    /// Each row's place in `sorted` and `place_base`, by its place in
    /// `rows`. Read with [`Model::place_at`].
    places: Vec<usize>,
    /// What a place is counted from: lowered as a row goes in near the
    /// top, so the rows below keep their numbers and only those above
    /// it are numbered again (a feed newest first adds at no cost).
    place_base: usize,
    /// Each row's sort key, by its place in `rows`, read once a change.
    /// Empty with no sort.
    keys: Vec<SortKey>,
    stale_sort: bool,
    /// Whether rows keep their places as they change ([`Model::hold`]).
    hold: Hold,
    /// The rows changed since [`Model::take_touched`].
    touched: Touched,
    /// Counts changes, for what is worked out from the rows (stats).
    pub generation: u64,
    /// Counts what can move rows ([`Model::moves`]).
    moves: u64,
    /// The way each trend cell last moved (up: true), by row and column.
    ticks: HashMap<String, HashMap<String, bool>>,
    /// The trend cells moved since the holder last took them
    /// ([`Model::take_ticks`]): row, column, up.
    new_ticks: Vec<(String, String, bool)>,
    /// Red for up and green for down (`"colours": "red-up"`), as markets
    /// in China, Japan and Korea draw them.
    pub red_up: bool,
    /// What its source left out of the table: its menu, its actions.
    pub left_out: LeftOut,
    /// Whether the source sent its schema.
    schema: bool,
    /// The number the next row sent without a key is keyed by, if no
    /// row has that key: counted up, never reused, so a new row never
    /// takes the key of one there (a place would, after a removal).
    next_key: u64,
    /// Keys first seen in an upsert, until [`Model::new_keys`] takes them.
    new_keys: Vec<String>,
    /// The last schema taken, as its source sent it.
    schema_sent: Option<Value>,
}

impl Model {
    /// Counts the changes that can move a row to another place: rows
    /// sent or gone, a new sort. A cursor held by key is found again
    /// only when it moves on.
    #[must_use]
    pub const fn moves(&self) -> u64 {
        self.moves
    }

    /// Keeps only the newest `most` rows (at most [`MOST_KEPT`]): once a
    /// sixteenth more have come, the oldest go together, so a row dropped
    /// costs about as much as one added. Rows come in the order first
    /// sent, so the oldest are those first sent. `None` keeps every row,
    /// refusing those past [`MOST_ROWS`].
    ///
    /// With a most kept, one message may bring rows past [`MOST_ROWS`]
    /// (up to twice it) before the oldest go at its end.
    pub fn keep_last(&mut self, most: Option<usize>) {
        self.keep = most.map(|most| most.clamp(1, MOST_KEPT));
        self.roll();
    }

    /// The oldest rows dropped, when there are more than kept and the
    /// slack over it.
    fn roll(&mut self) {
        let Some(keep) = self.keep else {
            return;
        };
        let slack = (keep / 16).max(1);
        if self.rows.len() <= keep + slack {
            return;
        }
        self.drop_oldest(self.rows.len() - keep);
    }

    /// The place in `rows` of the row of key `key`.
    fn at(&self, key: &str) -> Option<usize> {
        self.index.get(key).map(|id| id - self.row_base)
    }

    /// The first `over` rows dropped: [`Model::remove`] for rows that are
    /// all at the front, the keys of those alone looked at, every other
    /// row's id left as it was.
    fn drop_oldest(&mut self, over: usize) {
        let over = over.min(self.rows.len());
        if over == 0 {
            return;
        }
        let in_order = self.in_order();
        for row in self.rows.drain(..over) {
            self.index.remove(&row.key);
            self.ticks.remove(&row.key);
        }
        self.row_base += over;
        if in_order {
            // The order kept, without the gone rows: nothing compared.
            if !self.keys.is_empty() {
                self.keys.drain(..over);
            }
            self.sorted = self
                .sorted
                .iter()
                .filter_map(|&at| at.checked_sub(over))
                .collect();
            self.places = vec![0; self.sorted.len()];
            self.renumber(0, usize::MAX);
            self.moves = self.moves.wrapping_add(1);
        } else {
            self.stale();
        }
        self.changed();
        self.touch_all();
    }

    /// Takes one message its source sent, at `now` (`HH:MM:SS`, an
    /// alert's time).
    ///
    /// # Errors
    ///
    /// Why the message does not read; what read of it before is kept.
    pub fn apply(&mut self, message: &Value, now: &str) -> Result<(), String> {
        let Some(object) = message.as_object() else {
            return Err("a line is a JSON object".to_owned());
        };
        let mut said = false;
        if let Some(schema) = object.get("schema") {
            self.set_schema(schema)?;
            said = true;
        }
        for alone in ["columns", "actions"] {
            if object.contains_key(alone) {
                return Err(format!(
                    "{alone} come in the schema: {{\"schema\": {{\"{alone}\": [...]}}}}"
                ));
            }
        }
        let rows_said = ["rows", "upsert", "remove"]
            .iter()
            .any(|key| object.contains_key(*key))
            || object.get("clear").and_then(Value::as_str) == Some("rows");
        if rows_said && !self.schema {
            return Err("send the schema first: {\"schema\": {\"columns\": [...]}}".to_owned());
        }
        if let Some(title) = object.get("title") {
            self.title = text_of(title);
            said = true;
        }
        if let Some(status) = object.get("status") {
            self.status = text_of(status);
            said = true;
        }
        if let Some(clear) = object.get("clear").and_then(Value::as_str) {
            match clear {
                "rows" => self.set_rows(&[])?,
                "alerts" => self.alerts.clear(),
                other => return Err(format!("no {other} to clear: rows or alerts")),
            }
            said = true;
        }
        if let Some(rows) = object.get("rows") {
            let rows = rows.as_array().ok_or("rows is a list")?;
            self.set_rows(rows)?;
            said = true;
        }
        if let Some(rows) = object.get("upsert") {
            let rows = rows.as_array().ok_or("upsert is a list")?;
            self.upsert(rows)?;
            said = true;
        }
        if let Some(keys) = object.get("remove") {
            let keys = keys.as_array().ok_or("remove is a list of keys")?;
            self.remove(keys);
            said = true;
        }
        if let Some(alert) = object.get("alert") {
            self.alert(alert, now)?;
            said = true;
        }
        if let Some(alerts) = object.get("alerts") {
            for alert in alerts.as_array().ok_or("alerts is a list")? {
                self.alert(alert, now)?;
            }
            said = true;
        }
        if said {
            Ok(())
        } else {
            Err(format!(
                "nothing a table takes in {}: schema, title, status, rows, upsert, remove, alert, clear",
                cut(&message.to_string(), 60)
            ))
        }
    }

    /// Takes the source's schema: its title, columns and actions.
    fn set_schema(&mut self, schema: &Value) -> Result<(), String> {
        let object = schema.as_object().ok_or("the schema is an object")?;
        let columns = object.get("columns").ok_or("the schema has columns")?;
        self.set_columns(columns)?;
        self.left_out.actions = object.get("actions") == Some(&Value::Bool(false));
        match object.get("actions") {
            None | Some(Value::Null | Value::Bool(false)) => self.actions.clear(),
            Some(actions) => self.set_actions(actions)?,
        }
        let left_out = |key: &str| match object.get(key) {
            None | Some(Value::Null | Value::Bool(true)) => Ok(false),
            Some(Value::Bool(false)) => Ok(true),
            Some(other) => Err(format!("the schema's {key} {other}: true or false")),
        };
        self.left_out.menu = left_out("menu")?;
        self.left_out.status = left_out("status")?;
        if let Some(title) = object.get("title") {
            self.title = text_of(title);
        }
        self.red_up = match object.get("colours").and_then(Value::as_str) {
            None | Some("green-up") => false,
            Some("red-up") => true,
            Some(other) => {
                return Err(format!("the schema's colours {other}: green-up or red-up"));
            }
        };
        self.schema = true;
        self.schema_sent = Some(schema.clone());
        Ok(())
    }

    /// The last schema taken, as sent, so another model can take it.
    #[must_use]
    pub fn schema_value(&self) -> Option<&Value> {
        self.schema_sent.as_ref()
    }

    /// The keys first seen in an `upsert` since the last call. A `rows`
    /// snapshot adds none.
    pub fn new_keys(&mut self) -> Vec<String> {
        std::mem::take(&mut self.new_keys)
    }

    /// The rows that changed since the last call, so a holder can work
    /// out again only what they touch.
    pub fn take_touched(&mut self) -> Touched {
        std::mem::take(&mut self.touched)
    }

    /// Row `key` changed.
    fn touch(&mut self, key: &str) {
        match &mut self.touched {
            Touched::All => {}
            // A holder that never asks keeps nothing growing.
            Touched::Rows(keys) if keys.len() >= MOST_NEW_KEYS => self.touch_all(),
            Touched::Rows(keys) => keys.push(key.to_owned()),
        }
    }

    /// Any row may have changed.
    fn touch_all(&mut self) {
        self.touched = Touched::All;
    }

    /// The field a list shows: the one marked `display`, else the first
    /// that is not the key.
    #[must_use]
    pub fn display_field(&self) -> Option<&str> {
        self.columns
            .iter()
            .find(|column| column.display)
            .or_else(|| self.columns.iter().find(|column| column.key != "key"))
            .map(|column| column.key.as_str())
    }

    /// The field that says when a row happened: the `Time` column, else
    /// one named `time`, `timestamp` or `ts`.
    #[must_use]
    pub fn time_field(&self) -> Option<&str> {
        self.columns
            .iter()
            .find(|column| column.kind == ColumnKind::Time)
            .or_else(|| {
                self.columns
                    .iter()
                    .find(|column| matches!(column.key.as_str(), "time" | "timestamp" | "ts"))
            })
            .map(|column| column.key.as_str())
    }

    /// Whether the source sent its schema.
    #[must_use]
    pub const fn has_schema(&self) -> bool {
        self.schema
    }

    fn set_columns(&mut self, columns: &Value) -> Result<(), String> {
        let columns = columns.as_array().ok_or("columns is a list")?;
        if columns.len() > MOST_COLUMNS {
            return Err(format!("more than {MOST_COLUMNS} columns"));
        }
        let mut made = Vec::with_capacity(columns.len());
        for column in columns {
            let mut look = Look::default();
            let (key, name, kind) = match column {
                Value::String(key) => (key.clone(), key.clone(), ColumnKind::Text),
                Value::Object(object) => {
                    let key = object
                        .get("key")
                        .and_then(Value::as_str)
                        .ok_or("a column has a key")?
                        .to_owned();
                    let name = object
                        .get("name")
                        .and_then(Value::as_str)
                        .map_or_else(|| key.clone(), ToOwned::to_owned);
                    let kind = match object.get("type").and_then(Value::as_str) {
                        None | Some("string" | "text") => ColumnKind::Text,
                        Some("number") => ColumnKind::Number,
                        Some("bool") => ColumnKind::Bool,
                        Some("time") => ColumnKind::Time,
                        Some(other) => {
                            return Err(format!(
                                "column {key}'s type {other}: string, number, bool or time"
                            ));
                        }
                    };
                    let on = |flag: &str| object.get(flag).and_then(Value::as_bool) == Some(true);
                    let tone = match object.get("tone").and_then(Value::as_str) {
                        None => None,
                        Some(name) => Some(
                            Tone::named(name)
                                .ok_or_else(|| format!("column {key}'s tone {name}: {TONES}"))?,
                        ),
                    };
                    let actions = match object.get("actions") {
                        None | Some(Value::Null) => Vec::new(),
                        Some(actions) => actions_of(actions)?,
                    };
                    look = Look {
                        trend: on("trend"),
                        sign: on("sign"),
                        tone,
                        display: on("display"),
                        editable: on("editable"),
                        actions,
                    };
                    (key, name, kind)
                }
                _ => return Err("a column is a key or {key, name, type}".to_owned()),
            };
            if made.iter().any(|seen: &Column| seen.key == key) {
                return Err(format!("column {key} twice"));
            }
            made.push(Column {
                key,
                name,
                kind,
                trend: look.trend,
                sign: look.sign,
                tone: look.tone,
                display: look.display,
                editable: look.editable,
                actions: look.actions,
            });
        }
        // This pane's order kept: the columns it had where they were, the
        // new after them.
        let mut order: Vec<String> = self
            .order
            .iter()
            .filter(|key| made.iter().any(|column| &column.key == *key))
            .cloned()
            .collect();
        for column in &made {
            if !order.contains(&column.key) {
                order.push(column.key.clone());
            }
        }
        self.order = order;
        self.columns = made;
        // A column's type can change how its rows sort.
        self.changed();
        self.stale();
        self.touch_all();
        Ok(())
    }

    fn set_rows(&mut self, rows: &[Value]) -> Result<(), String> {
        if rows.len() > self.most_held() {
            return Err(format!("more than {} rows", self.most_held()));
        }
        let mut made = Vec::with_capacity(rows.len());
        let mut index = HashMap::with_capacity(rows.len());
        let trend = self.trend_keys();
        // Every row replaced: rows without a key numbered from 0 again
        // (the same list sent again pairs up, its trend cells ticking),
        // past the keys the list names, so none merges into another.
        let named = named_keys(rows);
        let mut next = 0;
        for row in rows {
            let row = row_of(row, || unused_key(&mut next, |key| named.contains(key)))?;
            if !trend.is_empty()
                && let Some(before) = self.at(&row.key)
            {
                let before = self.rows[before].cells.clone();
                self.tick(&trend, &row.key, &before, &row.cells);
            }
            if let Some(&was) = index.get(&row.key) {
                made[was] = row;
            } else {
                index.insert(row.key.clone(), made.len());
                made.push(row);
            }
        }
        self.rows = made;
        self.index = index;
        self.row_base = 0;
        self.next_key = next;
        if !self.ticks.is_empty() {
            let index = &self.index;
            self.ticks.retain(|key, _| index.contains_key(key));
        }
        self.changed();
        self.stale();
        self.touch_all();
        self.roll();
        Ok(())
    }

    /// The keys of the columns whose cells tick: none, no work.
    fn trend_keys(&self) -> Vec<String> {
        self.columns
            .iter()
            .filter(|column| column.trend)
            .map(|column| column.key.clone())
            .collect()
    }

    /// Row `key`'s trend cells that moved from `before` to `after`, kept.
    fn tick(
        &mut self,
        trend: &[String],
        key: &str,
        before: &HashMap<String, Value>,
        after: &HashMap<String, Value>,
    ) {
        for column in trend {
            let (Some(was), Some(now)) = (
                before.get(column).and_then(number_of),
                after.get(column).and_then(number_of),
            ) else {
                continue;
            };
            let up = match now.cmp(&was) {
                Ordering::Greater => true,
                Ordering::Less => false,
                Ordering::Equal => continue,
            };
            self.ticks
                .entry(key.to_owned())
                .or_default()
                .insert(column.clone(), up);
            if self.new_ticks.len() >= MOST_NEW_TICKS {
                self.new_ticks.remove(0);
            }
            self.new_ticks.push((key.to_owned(), column.clone(), up));
        }
    }

    /// The way row `key`'s cell in `column` last moved (up: true), if it
    /// is a trend cell that has.
    #[must_use]
    pub fn tick_of(&self, key: &str, column: &str) -> Option<bool> {
        self.ticks.get(key)?.get(column).copied()
    }

    /// The trend cells moved since last asked: row, column, up.
    pub fn take_ticks(&mut self) -> Vec<(String, String, bool)> {
        std::mem::take(&mut self.new_ticks)
    }

    fn upsert(&mut self, rows: &[Value]) -> Result<(), String> {
        let trend = self.trend_keys();
        // Whether `sorted` and `keys` hold every row, so the rows that
        // move can be put in place one by one.
        let in_order = self.in_order();
        let by = self.sort_spec();
        // A row without a key is a new row: its key one no row has, nor
        // any row of this list names.
        let named = named_keys(rows);
        let mut refused = Ok(());
        let mut moved = Vec::new();
        for row in rows {
            // A highlight said (a tone, or null: none) replaces the row's.
            let highlight_said = row.get("highlight").is_some();
            let (index, next) = (&self.index, &mut self.next_key);
            let row = match row_of(row, || {
                unused_key(next, |key| index.contains_key(key) || named.contains(key))
            }) {
                Ok(row) => row,
                Err(why) => {
                    refused = Err(why);
                    break;
                }
            };
            self.touch(&row.key);
            if let Some(at) = self.at(&row.key) {
                if !trend.is_empty() {
                    let before = std::mem::take(&mut self.rows[at].cells);
                    self.tick(&trend, &row.key, &before, &row.cells);
                    self.rows[at].cells = before;
                }
                // Cells not said keep what they were.
                let kept = &mut self.rows[at];
                kept.cells.extend(row.cells);
                if row.context.is_some() {
                    kept.context = row.context;
                }
                if highlight_said {
                    kept.highlight = row.highlight;
                }
                // Only a row whose sort field changed can move. A held
                // one stays put until the order is let go.
                if in_order && let Some((field, time)) = &by {
                    let key = sort_key(&self.rows[at], field, &self.sort_inside, *time);
                    // Changed as the sort sees it, so a row moves exactly
                    // when a sort made whole would put it elsewhere.
                    if compare(&key, &self.keys[at], true) != Ordering::Equal {
                        self.keys[at] = key;
                        if self.hold == Hold::Off {
                            moved.push(at);
                        } else {
                            self.hold = Hold::Drifted;
                        }
                    }
                }
            } else {
                if self.rows.len() >= self.most_held() {
                    refused = Err(format!("more than {} rows", self.most_held()));
                    break;
                }
                let at = self.rows.len();
                self.index.insert(row.key.clone(), self.row_base + at);
                if self.new_keys.len() >= MOST_NEW_KEYS {
                    self.new_keys.remove(0);
                }
                self.new_keys.push(row.key.clone());
                if in_order && let Some((field, time)) = &by {
                    self.keys
                        .push(sort_key(&row, field, &self.sort_inside, *time));
                }
                self.rows.push(row);
                moved.push(at);
            }
        }
        // The rows taken before one refused are kept: sorted and counted
        // as any change is.
        self.changed();
        let held = self.hold != Hold::Off;
        if !in_order || (!held && moved.len() > MOST_MOVED) {
            self.stale();
        } else if !moved.is_empty() {
            if held {
                // New rows go last while the order is held.
                self.append(&moved);
                if self.sort.is_some() {
                    self.hold = Hold::Drifted;
                }
            } else {
                self.place(&moved);
            }
            self.moves = self.moves.wrapping_add(1);
        }
        self.roll();
        refused
    }

    /// Puts the new rows `added` at the end of `sorted`.
    fn append(&mut self, added: &[usize]) {
        self.places.resize(self.rows.len(), 0);
        for &at in added {
            self.places[at] = self.sorted.len().wrapping_add(self.place_base);
            self.sorted.push_back(at);
        }
    }

    /// The place in `sorted` of the row at `at` in `rows`.
    fn place_at(&self, at: usize) -> Option<usize> {
        self.places
            .get(at)
            .map(|stamp| stamp.wrapping_sub(self.place_base))
    }

    /// Holds the order: rows that change keep their places and new rows
    /// go last, until [`Model::release`]. A new sort still sorts at once.
    pub fn hold(&mut self, held: bool) {
        match (self.hold, held) {
            (Hold::Off, true) => self.hold = Hold::Held,
            (Hold::Off, false) | (Hold::Held | Hold::Drifted, true) => {}
            (Hold::Held | Hold::Drifted, false) => {
                self.release();
                self.hold = Hold::Off;
            }
        }
    }

    /// Sorts the rows held out of order again, and goes on holding.
    pub fn release(&mut self) {
        if self.hold == Hold::Drifted {
            self.stale();
        }
    }

    /// Whether rows are held out of their sort's order.
    #[must_use]
    pub fn drifted(&self) -> bool {
        self.hold == Hold::Drifted
    }

    /// Whether `sorted`, `places` and `keys` hold every row as sorted
    /// now.
    fn in_order(&self) -> bool {
        let n = self.rows.len();
        !self.stale_sort
            && self.sorted.len() == n
            && self.places.len() == n
            && (self.sort.is_none() || self.keys.len() == n)
    }

    /// The field sorted by and whether it's sorted as a time, if the
    /// rows are sorted.
    fn sort_spec(&self) -> Option<(String, bool)> {
        let (field, _) = self.sort.as_ref()?;
        let time = self.sort_inside.is_empty()
            && self
                .column(field)
                .is_some_and(|c| c.kind == ColumnKind::Time);
        Some((field.clone(), time))
    }

    /// Whether row `a` goes before row `b`, both by their place in
    /// `rows`. Rows that sort the same keep the order they came in.
    fn before(&self, a: usize, b: usize) -> bool {
        let by_key = match &self.sort {
            Some((_, up)) => compare(&self.keys[a], &self.keys[b], *up),
            None => Ordering::Equal,
        };
        by_key.then(a.cmp(&b)) == Ordering::Less
    }

    /// Puts the rows `moved` in their places in `sorted`: new rows,
    /// which `places` hasn't got, and rows whose key changed. Every
    /// moved row is taken out first, so the rest are in order and each
    /// binary search is right.
    fn place(&mut self, moved: &[usize]) {
        let mut moved = moved.to_vec();
        moved.sort_unstable();
        moved.dedup();
        let old = self.places.len();
        // Out by place, the last first, with no compare, so keys already
        // changed don't matter.
        let mut out: Vec<usize> = moved
            .iter()
            .filter(|&&at| at < old)
            .filter_map(|&at| self.place_at(at))
            .collect();
        out.sort_unstable_by(|a, b| b.cmp(a));
        self.places.resize(self.rows.len(), 0);
        for place in out {
            self.sorted.remove(place);
            self.closed_at(place);
        }
        for at in moved {
            let to = self.sorted.partition_point(|&o| self.before(o, at));
            self.sorted.insert(to, at);
            self.opened_at(to);
        }
    }

    /// The places made right again after a row went in at `to`: those
    /// above it moved up by one with the base, or those from it on
    /// numbered again, whichever are fewer.
    fn opened_at(&mut self, to: usize) {
        let len = self.sorted.len();
        if to < len / 2 {
            self.place_base = self.place_base.wrapping_sub(1);
            self.renumber(0, to);
        } else {
            self.renumber(to, usize::MAX);
        }
    }

    /// The places made right again after the row at `place` went out:
    /// those above it moved down by one with the base, or those from it
    /// on numbered again, whichever are fewer.
    fn closed_at(&mut self, place: usize) {
        let len = self.sorted.len();
        if place < len / 2 {
            self.place_base = self.place_base.wrapping_add(1);
            if let Some(last) = place.checked_sub(1) {
                self.renumber(0, last);
            }
        } else {
            self.renumber(place, usize::MAX);
        }
    }

    /// `places` made right again for `sorted[from..=to]`, as much of it
    /// as there is.
    fn renumber(&mut self, from: usize, to: usize) {
        for place in from..to.saturating_add(1).min(self.sorted.len()) {
            self.places[self.sorted[place]] = place.wrapping_add(self.place_base);
        }
    }

    /// The most rows held at once: [`MOST_ROWS`], or twice it while one
    /// message brings rows before the oldest go ([`Model::keep_last`]).
    fn most_held(&self) -> usize {
        if self.keep.is_some() {
            MOST_ROWS * 2
        } else {
            MOST_ROWS
        }
    }

    fn remove(&mut self, keys: &[Value]) {
        let gone: HashSet<String> = keys.iter().filter_map(key_of).collect();
        self.remove_keys(&gone);
    }

    fn remove_keys(&mut self, gone: &HashSet<String>) {
        if gone.is_empty() {
            return;
        }
        let in_order = self.in_order();
        // Each row's place once the gone ones are out, none for those.
        let mut now_at = Vec::with_capacity(self.rows.len());
        let mut kept = 0;
        let mut first = None;
        for (at, row) in self.rows.iter().enumerate() {
            if gone.contains(&row.key) {
                now_at.push(None);
                first.get_or_insert(at);
            } else {
                now_at.push(Some(kept));
                kept += 1;
            }
        }
        let Some(first) = first else {
            return;
        };
        self.rows.retain(|row| !gone.contains(&row.key));
        self.ticks.retain(|key, _| !gone.contains(key));
        for key in gone {
            self.index.remove(key);
        }
        // Only the rows after the first gone one moved in `rows`.
        let base = self.row_base;
        for (at, row) in self.rows.iter().enumerate().skip(first) {
            if let Some(id) = self.index.get_mut(&row.key) {
                *id = base + at;
            }
        }
        if in_order {
            // The order kept, without the gone rows: nothing compared.
            if !self.keys.is_empty() {
                let mut at = 0;
                self.keys.retain(|_| {
                    let keep = now_at[at].is_some();
                    at += 1;
                    keep
                });
            }
            self.sorted = self.sorted.iter().filter_map(|&at| now_at[at]).collect();
            self.places = vec![0; self.sorted.len()];
            self.renumber(0, usize::MAX);
            self.moves = self.moves.wrapping_add(1);
        } else {
            self.stale();
        }
        self.changed();
        self.touch_all();
    }

    fn set_actions(&mut self, actions: &Value) -> Result<(), String> {
        self.actions = actions_of(actions)?;
        Ok(())
    }

    fn alert(&mut self, alert: &Value, now: &str) -> Result<(), String> {
        let (level, text, row) = match alert {
            Value::String(text) => ("info".to_owned(), text.clone(), None),
            Value::Object(object) => (
                object
                    .get("level")
                    .and_then(Value::as_str)
                    .unwrap_or("info")
                    .to_owned(),
                object
                    .get("text")
                    .and_then(text_of_ref)
                    .ok_or("an alert has text")?,
                object.get("row").and_then(key_of),
            ),
            _ => return Err("an alert is text or {level, text, row}".to_owned()),
        };
        if !matches!(level.as_str(), "info" | "warn" | "error") {
            return Err(format!("no alert level {level}: info, warn or error"));
        }
        if self.alerts.len() >= MOST_ALERTS {
            self.alerts.pop_front();
        }
        self.alerts_taken += 1;
        self.alerts.push_back(Alert {
            id: self.alerts_taken,
            level,
            text: cut(&text, LONGEST_CELL),
            row,
            at: now.to_owned(),
        });
        Ok(())
    }

    fn changed(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    /// The whole order is to be made again: the sort or the rows changed
    /// past moving a few.
    fn stale(&mut self) {
        self.stale_sort = true;
        if self.hold == Hold::Drifted {
            self.hold = Hold::Held;
        }
        self.moves = self.moves.wrapping_add(1);
    }

    /// The columns as the source sent them.
    #[must_use]
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    /// The column of key `key`.
    #[must_use]
    pub fn column(&self, key: &str) -> Option<&Column> {
        self.columns.iter().find(|column| column.key == key)
    }

    /// Every column's key in this pane's order, hidden ones too.
    #[must_use]
    pub fn order(&self) -> &[String] {
        &self.order
    }

    /// The columns shown, in this pane's order.
    #[must_use]
    pub fn shown(&self) -> Vec<&Column> {
        self.order
            .iter()
            .filter(|key| !self.hidden.contains(*key))
            .filter_map(|key| self.column(key))
            .collect()
    }

    /// Whether column `key` is hidden here.
    #[must_use]
    pub fn is_hidden(&self, key: &str) -> bool {
        self.hidden.contains(key)
    }

    /// Hides column `key`, or shows it again.
    pub fn toggle_hidden(&mut self, key: &str) {
        if !self.hidden.remove(key) {
            self.hidden.insert(key.to_owned());
        }
    }

    /// Moves column `key` one place earlier (`earlier`) or later in this
    /// pane's order.
    pub fn move_column(&mut self, key: &str, earlier: bool) {
        let Some(at) = self.order.iter().position(|seen| seen == key) else {
            return;
        };
        let to = if earlier {
            at.checked_sub(1)
        } else {
            Some(at + 1).filter(|to| *to < self.order.len())
        };
        if let Some(to) = to {
            self.order.swap(at, to);
        }
    }

    /// How the table is sorted: the column's key and whether up.
    #[must_use]
    pub fn sort(&self) -> Option<(&str, bool)> {
        self.sort.as_ref().map(|(key, up)| (key.as_str(), *up))
    }

    /// `s` on column `key`: up, then down, then as the source sent them.
    pub fn step_sort(&mut self, key: &str) {
        self.sort = match &self.sort {
            Some((on, true)) if on == key => Some((key.to_owned(), false)),
            Some((on, false)) if on == key => None,
            _ => Some((key.to_owned(), true)),
        };
        self.stale();
    }

    /// Sorts by column `key`, up (least first) or down, or as the source
    /// sent them with none.
    pub fn set_sort(&mut self, sort: Option<(&str, bool)>) {
        if self.sort() == sort {
            return;
        }
        self.sort = sort.map(|(key, up)| (key.to_owned(), up));
        self.stale();
    }

    /// Sorts by the field `inside` the sorted column's cells, outermost
    /// first: `["desk"]` with the column `author` sorts by `author.desk`.
    /// Empty sorts by the cell itself.
    pub fn set_sort_inside(&mut self, inside: &[String]) {
        if self.sort_inside == inside {
            return;
        }
        self.sort_inside = inside.to_vec();
        self.stale();
    }

    /// Whether a row of key `key` is there.
    #[must_use]
    pub fn has_row(&self, key: &str) -> bool {
        self.index.contains_key(key)
    }

    /// How many rows there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether it has no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The row shown `n`th, as sorted.
    pub fn row(&mut self, n: usize) -> Option<&Row> {
        self.resort();
        let at = *self.sorted.get(n)?;
        self.rows.get(at)
    }

    /// The place the row of key `key` is shown at, as sorted.
    pub fn place_of(&mut self, key: &str) -> Option<usize> {
        self.resort();
        self.sorted_place(key)
    }

    /// The place the row of key `key` is shown at, as last sorted
    /// ([`Model::resort`]).
    #[must_use]
    pub fn sorted_place(&self, key: &str) -> Option<usize> {
        let at = self.at(key)?;
        self.place_at(at)
    }

    /// The key of the row shown `n`th, as last sorted ([`Model::resort`]).
    #[must_use]
    pub fn sorted_key(&self, n: usize) -> Option<&String> {
        let at = *self.sorted.get(n)?;
        self.rows.get(at).map(|row| &row.key)
    }

    /// The row shown `n`th, as last sorted ([`Model::resort`]).
    #[must_use]
    pub fn sorted_row(&self, n: usize) -> Option<&Row> {
        self.rows.get(*self.sorted.get(n)?)
    }

    /// The row of key `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Row> {
        self.rows.get(self.at(key)?)
    }

    /// The rows shown `from` on, `count` of them, as sorted.
    pub fn rows(&mut self, from: usize, count: usize) -> Vec<&Row> {
        self.resort();
        let rows = &self.rows;
        let from = from.min(self.sorted.len());
        let to = from.saturating_add(count).min(self.sorted.len());
        self.sorted
            .range(from..to)
            .filter_map(|at| rows.get(*at))
            .collect()
    }

    /// The rows put in the sort's order, if it's stale. Each row's key
    /// is read once, so no compare parses a time or lowers a letter.
    pub fn resort(&mut self) {
        if self.in_order() {
            return;
        }
        self.stale_sort = false;
        self.sorted = (0..self.rows.len()).collect();
        self.keys.clear();
        if let Some((field, time)) = self.sort_spec() {
            let inside = &self.sort_inside;
            self.keys = self
                .rows
                .iter()
                .map(|row| sort_key(row, &field, inside, time))
                .collect();
            let up = self.sort.as_ref().is_none_or(|(_, up)| *up);
            let keys = &self.keys;
            self.sorted
                .make_contiguous()
                .sort_unstable_by(|&a, &b| compare(&keys[a], &keys[b], up).then(a.cmp(&b)));
        }
        self.places = vec![0; self.sorted.len()];
        self.renumber(0, usize::MAX);
    }

    /// Column `key`'s numbers, over the rows holding one there: none
    /// when none does.
    #[must_use]
    pub fn stats(&self, key: &str) -> Option<Stats> {
        let numbers: Vec<f64> = self
            .rows
            .iter()
            .filter_map(|row| number_of(row.cells.get(key)?))
            .map(Finite::get)
            .collect();
        let (min, max) = num::range(&numbers)?;
        let mean = num::mean(&numbers)?;
        Some(Stats {
            min: Finite::lossy(min),
            max: Finite::lossy(max),
            mean: Finite::lossy(mean),
        })
    }

    /// This pane's view, to keep with the session: the order, the hidden
    /// columns, the sort.
    #[must_use]
    pub fn view(&self) -> Value {
        serde_json::json!({
            "order": self.order,
            "hidden": self.hidden,
            "sort": self.sort.as_ref().map(|(key, up)| serde_json::json!({"column": key, "up": up})),
        })
    }

    /// Takes this pane's view as kept ([`Self::view`]).
    pub fn set_view(&mut self, view: &Value) {
        let keys = |value: &Value| -> Vec<String> {
            value
                .as_array()
                .map(|keys| {
                    keys.iter()
                        .filter_map(|key| key.as_str().map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        // Each key once; with a schema, only its columns, and those the
        // view was saved without after them.
        let mut order: Vec<String> = Vec::new();
        for key in keys(&view["order"]) {
            let known = self.columns.is_empty() || self.columns.iter().any(|c| c.key == key);
            if known && !order.contains(&key) {
                order.push(key);
            }
        }
        for column in &self.columns {
            if !order.contains(&column.key) {
                order.push(column.key.clone());
            }
        }
        self.order = order;
        self.hidden = keys(&view["hidden"]).into_iter().collect();
        self.sort = view["sort"]["column"]
            .as_str()
            .map(|key| (key.to_owned(), view["sort"]["up"].as_bool().unwrap_or(true)));
        self.stale();
    }
}

/// A cell's value as shown.
#[must_use]
pub fn shown(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        // Through the one reader, so a number never shows `-0`, a whole
        // one past 2^53 shows every digit, and text that says `NaN` is a
        // gap.
        Some(cell @ (Value::String(_) | Value::Number(_))) => value_of(cell).to_string(),
        Some(Value::Bool(on)) => on.to_string(),
        Some(other) => other.to_string(),
    }
}

/// A number shown short: whole numbers whole, else two places.
#[must_use]
pub fn short(number: f64) -> String {
    crate::num::number(number, 2)
}

/// What `row` sorts by: its cell in `field`, or the field `inside` it,
/// an object or an array as its count. In a time column, an instant.
fn sort_key(row: &Row, field: &str, path: &[String], time: bool) -> SortKey {
    let Some(value) = row.cells.get(field).and_then(|cell| inside(cell, path)) else {
        return SortKey::Cell(num::Value::Empty);
    };
    let count = |n: usize| SortKey::Cell(num::Value::from(n as u64));
    match value {
        Value::Object(o) => count(o.len()),
        Value::Array(a) => count(a.len()),
        other => {
            if time && let Some(at) = instant_of(other) {
                return SortKey::Instant(at);
            }
            // Text that reads as a number sorts as that number, tied
            // with it, so `"-0"`, `0` and `-0.0` keep their order.
            match value_of(other) {
                num::Value::Text(text) => SortKey::Cell(match text.number() {
                    Some(number) => num::Value::Number(number),
                    None => num::Value::text(&text.as_str().to_lowercase()),
                }),
                cell => SortKey::Cell(cell),
            }
        }
    }
}

/// Two sort keys in order: instants, then cells in [`num::Value`]'s
/// order, text case aside; reversed when not `up`, but empty cells last
/// either way.
fn compare(a: &SortKey, b: &SortKey, up: bool) -> Ordering {
    let empty = |key: &SortKey| matches!(key, SortKey::Cell(num::Value::Empty));
    match (empty(a), empty(b)) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        (false, false) => {}
    }
    let order = a.cmp(b);
    if up { order } else { order.reverse() }
}

/// A time cell's instant in epoch milliseconds: an RFC 3339 string or a
/// number of milliseconds.
#[must_use]
pub fn instant_of(value: &Value) -> Option<i64> {
    match value {
        // A float of milliseconds is cut to whole ones.
        #[allow(clippy::cast_possible_truncation)]
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().filter(|n| n.is_finite()).map(|n| n as i64)),
        Value::String(text) => crate::calendar::parse_instant(text),
        _ => None,
    }
}

/// A cell's number: a JSON number, or text that reads as one, as
/// [`value_of`] reads it. Never `-0`, `NaN` or an infinity.
#[must_use]
pub fn number_of(value: &Value) -> Option<Finite> {
    value_of(value).number().map(Number::finite)
}

fn text_of(value: &Value) -> Option<String> {
    text_of_ref(value).map(|text| cut(&text, LONGEST_CELL))
}

fn text_of_ref(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

/// The keys `rows` name, when one of them names none (its key is to be
/// none of these); else none, nothing looked at.
fn named_keys(rows: &[Value]) -> HashSet<String> {
    let keyed = |row: &Value| {
        row.get("key")
            .is_some_and(|key| matches!(key, Value::String(_) | Value::Number(_)))
    };
    if rows.iter().all(keyed) {
        return HashSet::new();
    }
    rows.iter()
        .filter_map(|row| row.get("key").and_then(key_of))
        .collect()
}

/// A key for a row sent without one: the next number counted from
/// `next` that `taken` says no row has.
fn unused_key(next: &mut u64, taken: impl Fn(&str) -> bool) -> String {
    loop {
        let key = next.to_string();
        *next += 1;
        if !taken(&key) {
            return key;
        }
    }
}

/// A row's key as the model reads it: text, or a number as its text.
#[must_use]
pub fn key_of(value: &Value) -> Option<String> {
    match value {
        Value::String(key) => Some(key.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// `text` cut to `most` characters.
#[must_use]
pub fn cut(text: &str, most: usize) -> String {
    // not drawn: a cap on what is kept
    match text.char_indices().nth(most) {
        Some((at, _)) => text[..at].to_owned(),
        None => text.to_owned(),
    }
}

/// A row as its source wrote it: `{key, cells, context}`, or an object
/// whose fields are its cells (`key` and `context` apart). Without a
/// key, the one `keyless` gives.
fn row_of(row: &Value, keyless: impl FnOnce() -> String) -> Result<Row, String> {
    let object = row.as_object().ok_or("a row is an object")?;
    let key = object.get("key").and_then(key_of).unwrap_or_else(keyless);
    let context = object
        .get("context")
        .filter(|context| !context.is_null())
        .cloned();
    // `"highlight": null` (or "none") takes a row's tone away.
    let highlight = match object.get("highlight") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) if name == "none" => None,
        Some(Value::String(name)) => Some(
            Tone::named(name).ok_or_else(|| format!("row {key}'s highlight {name}: {TONES}"))?,
        ),
        Some(_) => return Err(format!("row {key}'s highlight is a tone's name")),
    };
    let fields = match object.get("cells") {
        Some(Value::Object(cells)) => cells,
        Some(_) => return Err("a row's cells are an object".to_owned()),
        None => object,
    };
    let cells = fields
        .iter()
        .filter(|(name, _)| {
            object.contains_key("cells")
                || !matches!(name.as_str(), "key" | "context" | "highlight")
        })
        .map(|(name, value)| {
            let value = match value {
                // not drawn: a cap on what is kept
                Value::String(text) if text.chars().count() > LONGEST_CELL => {
                    Value::String(cut(text, LONGEST_CELL))
                }
                other => other.clone(),
            };
            (name.clone(), value)
        })
        .collect();
    Ok(Row {
        key,
        cells,
        context,
        highlight,
    })
}

/// A list of actions: at most `MOST_ACTIONS`, each key once.
fn actions_of(actions: &Value) -> Result<Vec<Action>, String> {
    let actions = actions.as_array().ok_or("actions is a list")?;
    if actions.len() > MOST_ACTIONS {
        return Err(format!("more than {MOST_ACTIONS} actions"));
    }
    let mut made: Vec<Action> = Vec::with_capacity(actions.len());
    for action in actions {
        let action = action_of(action)?;
        if made.iter().any(|seen| seen.key == action.key) {
            return Err(format!("action key {} twice", action.key));
        }
        made.push(action);
    }
    Ok(made)
}

fn action_of(action: &Value) -> Result<Action, String> {
    let object = action.as_object().ok_or("an action is an object")?;
    let name = object
        .get("name")
        .or_else(|| object.get("label"))
        .and_then(Value::as_str)
        .ok_or("an action has a name")?
        .to_owned();
    let key = object
        .get("key")
        .and_then(Value::as_str)
        .and_then(|key| {
            let mut chars = key.chars();
            chars.next().filter(|_| chars.next().is_none())
        })
        .filter(|key| key.is_alphanumeric())
        .ok_or_else(|| format!("action {name} has a key: one letter or digit"))?;
    let intent = object
        .get("intent")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let fields = match object.get("fields") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(fields)) => fields.iter().map(field_of).collect::<Result<_, _>>()?,
        Some(_) => return Err(format!("action {name}'s fields are a list")),
    };
    let state = state_of(object, &name)?;
    let when = match object.get("when") {
        None | Some(Value::Null) => None,
        Some(when) => Some(when_of(when, &name)?),
    };
    Ok(Action {
        key,
        name,
        fields,
        intent,
        state,
        when,
    })
}

/// An action's `toggle` or `cycle`, if it says one.
fn state_of(object: &serde_json::Map<String, Value>, name: &str) -> Result<ActionState, String> {
    match (object.get("toggle"), object.get("cycle")) {
        (None | Some(Value::Null), None | Some(Value::Null)) => Ok(ActionState::Run),
        (Some(Value::String(field)), None | Some(Value::Null)) => Ok(ActionState::Toggle {
            field: field.clone(),
        }),
        (None | Some(Value::Null), Some(cycle)) => {
            let field = cycle.get("field").and_then(Value::as_str);
            let states: Option<Vec<String>> = cycle
                .get("states")
                .and_then(Value::as_array)
                .and_then(|all| all.iter().map(text_of_ref).collect());
            match (field, states) {
                (Some(field), Some(states)) if !states.is_empty() => Ok(ActionState::Cycle {
                    field: field.to_owned(),
                    states,
                }),
                _ => Err(format!(
                    "action {name}'s cycle is {{\"field\": ..., \"states\": [...]}}"
                )),
            }
        }
        (Some(Value::String(_)), Some(_)) => {
            Err(format!("action {name} is a toggle or a cycle, not both"))
        }
        _ => Err(format!("action {name}'s toggle names a field")),
    }
}

/// An action's `when`: `{"field", "is", "not"}`.
fn when_of(when: &Value, name: &str) -> Result<When, String> {
    let wrong = || format!("action {name}'s when is {{\"field\": ..., \"is\": ...}}");
    let object = when.as_object().ok_or_else(wrong)?;
    let field: Vec<String> = object
        .get("field")
        .and_then(Value::as_str)
        .filter(|f| !f.is_empty())
        .ok_or_else(wrong)?
        .split('.')
        .map(ToOwned::to_owned)
        .collect();
    let list = |key: &str| match object.get(key) {
        None => Vec::new(),
        Some(Value::Array(all)) => all.iter().map(value_of).collect(),
        Some(one) => vec![value_of(one)],
    };
    Ok(When {
        field,
        is: list("is"),
        not: list("not"),
    })
}

fn field_of(field: &Value) -> Result<FieldSpec, String> {
    let object = field.as_object().ok_or("a field is an object")?;
    let name = object
        .get("name")
        .and_then(Value::as_str)
        .ok_or("a field has a name")?
        .to_owned();
    let number = |key: &str| object.get(key).and_then(number_of);
    let kind = match object
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("string")
    {
        "string" => FieldKind::String,
        "text" => FieldKind::Text,
        "number" => FieldKind::Number {
            min: number("min"),
            max: number("max"),
        },
        kind @ ("choice" | "radio" | "checks") => {
            let options: Vec<String> = object
                .get("options")
                .and_then(Value::as_array)
                .map(|options| options.iter().filter_map(text_of_ref).collect())
                .unwrap_or_default();
            if options.is_empty() {
                return Err(format!("field {name} is a {kind} of no options"));
            }
            match kind {
                "radio" => FieldKind::Radio(options),
                "checks" => FieldKind::Checks(options),
                _ => FieldKind::Choice(options),
            }
        }
        "bool" => FieldKind::Bool,
        "password" => FieldKind::Password {
            least: object
                .get("least")
                .and_then(Value::as_u64)
                .and_then(|least| usize::try_from(least).ok())
                .unwrap_or(0),
        },
        "slider" => {
            let (Some(min), Some(max)) = (number("min"), number("max")) else {
                return Err(format!("field {name} is a slider: it has a min and a max"));
            };
            FieldKind::Slider {
                min,
                max,
                step: number("step").unwrap_or_default(),
            }
        }
        "date" => {
            let day = |key: &str| match object.get(key).and_then(Value::as_str) {
                None => Ok(None),
                Some(text) => crate::calendar::parse_day(text)
                    .map(Some)
                    .map_err(|why| format!("field {name}'s {key}: {why}")),
            };
            FieldKind::Date {
                first: day("min")?,
                last: day("max")?,
            }
        }
        other => {
            return Err(format!(
                "field {name}'s type {other}: string, text, number, choice, bool, password, \
                 slider, radio, checks or date"
            ));
        }
    };
    Ok(FieldSpec {
        label: object
            .get("label")
            .and_then(Value::as_str)
            .map_or_else(|| name.clone(), ToOwned::to_owned),
        name,
        kind,
        required: object
            .get("required")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        message: object
            .get("message")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        default: object.get("default").and_then(text_of_ref),
        from: object
            .get("from")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(lines: &[Value]) -> Model {
        let mut model = Model::default();
        for line in lines {
            assert_eq!(model.apply(line, "12:00:00"), Ok(()), "{line}");
        }
        model
    }

    #[test]
    fn a_when_matches_a_number_whether_it_comes_as_text_or_not() {
        let row = |value: Value| Row {
            key: "a".into(),
            cells: [("level".to_owned(), value)].into_iter().collect(),
            context: None,
            highlight: None,
        };
        let when = |is: Value| When {
            field: vec!["level".into()],
            is: vec![value_of(&is)],
            not: Vec::new(),
        };
        for (is, cell) in [
            (json!("1"), json!(1)),
            (json!(1), json!("1")),
            (json!(1), json!(1.0)),
            (json!(1), json!(" 1.0 ")),
            (json!("-0"), json!(0)),
        ] {
            assert!(
                when(is.clone()).holds(&row(cell.clone())),
                "{is} and {cell}"
            );
        }
        for (is, cell) in [
            (json!("1"), json!(2)),
            (json!("1.10"), json!("1.1")),
            (json!("007"), json!("7")),
            (json!("one"), json!(1)),
            (json!("ERROR"), json!("error")),
            (json!(true), json!(1)),
        ] {
            assert!(
                !when(is.clone()).holds(&row(cell.clone())),
                "{is} and {cell}"
            );
        }
    }

    #[test]
    fn a_when_tells_two_large_ids_apart() {
        // Past 2^53 two whole numbers can be one f64.
        let row = |value: Value| Row {
            key: "a".into(),
            cells: [("id".to_owned(), value)].into_iter().collect(),
            context: None,
            highlight: None,
        };
        let when = |is: Value| When {
            field: vec!["id".into()],
            is: vec![value_of(&is)],
            not: Vec::new(),
        };
        for (is, cell) in [
            (
                json!(9_007_199_254_740_993_u64),
                json!(9_007_199_254_740_992_u64),
            ),
            (json!("9007199254740993"), json!(9_007_199_254_740_992_u64)),
            (json!(u64::MAX), json!(u64::MAX - 1)),
            (json!(i64::MIN), json!(i64::MIN + 1)),
        ] {
            assert!(
                !when(is.clone()).holds(&row(cell.clone())),
                "{is} and {cell}"
            );
        }
        for (is, cell) in [
            (
                json!(9_007_199_254_740_993_u64),
                json!(9_007_199_254_740_993_u64),
            ),
            (json!("9007199254740993"), json!(9_007_199_254_740_993_u64)),
            (json!(" 18446744073709551615 "), json!(u64::MAX)),
        ] {
            assert!(
                when(is.clone()).holds(&row(cell.clone())),
                "{is} and {cell}"
            );
        }
    }

    fn keys(model: &mut Model) -> Vec<String> {
        let len = model.len();
        model
            .rows(0, len)
            .into_iter()
            .map(|row| row.key.clone())
            .collect()
    }

    /// A table of a key and a number column, the rows `from..to` with
    /// numbers going down, so a sort by the number turns them round.
    fn upsert_range(m: &mut Model, from: usize, to: usize) {
        let rows: Vec<Value> = (from..to)
            .map(|n| json!({"key": format!("r{n}"), "n": 1_000_000 - n}))
            .collect();
        assert_eq!(m.apply(&json!({"upsert": rows}), "12:00:00"), Ok(()));
    }

    fn numbered() -> Model {
        model(&[json!({"schema": {"columns": ["key", {"key": "n", "type": "number"}]}})])
    }

    /// Kept to its newest: never more than the most and a sixteenth, the
    /// oldest gone first, the newest always there.
    #[test]
    fn a_table_keeping_its_newest_drops_the_oldest_in_batches() {
        let mut m = numbered();
        m.keep_last(Some(32));
        for n in 0..500 {
            upsert_range(&mut m, n, n + 1);
            assert!(m.len() <= 32 + 2, "{} rows after r{n}", m.len());
            assert!(m.place_of(&format!("r{n}")).is_some(), "r{n} kept");
        }
        let kept = keys(&mut m);
        assert!(kept.len() >= 32, "{kept:?}");
        let first: usize = kept[0][1..].parse().unwrap_or(0);
        assert!(first >= 500 - 34, "only the newest kept: {kept:?}");
        assert_eq!(m.place_of("r0"), None);
    }

    /// Sorted by a column, the rows kept are still in its order, and each
    /// row's place is where it's shown.
    #[test]
    fn a_sorted_table_keeping_its_newest_stays_sorted() {
        let mut m = numbered();
        m.step_sort("n");
        m.keep_last(Some(40));
        for n in (0..400).step_by(7) {
            upsert_range(&mut m, n, n + 7);
        }
        let shown = keys(&mut m);
        assert!((40..=42).contains(&shown.len()), "{} kept", shown.len());
        assert_eq!(
            shown.first().map(String::as_str),
            Some("r405"),
            "the newest first"
        );
        let nums: Vec<usize> = shown.iter().map(|k| k[1..].parse().unwrap_or(0)).collect();
        let mut down = nums.clone();
        down.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(nums, down, "least n first is newest first");
        for (at, key) in shown.iter().enumerate() {
            assert_eq!(m.place_of(key), Some(at), "{key}");
        }
    }

    /// Keeping its newest, a table takes a message of more rows than the
    /// cap at once, and keeps the newest of them.
    #[test]
    fn a_table_keeping_its_newest_takes_a_message_past_the_cap() {
        let mut m = numbered();
        m.keep_last(Some(1_000));
        upsert_range(&mut m, 0, MOST_ROWS + 10);
        assert_eq!(m.len(), 1_000);
        assert!(m.place_of(&format!("r{}", MOST_ROWS + 9)).is_some());
        // Keeping every row, the cap refuses what's past it.
        let mut all = numbered();
        let rows: Vec<Value> = (0..=MOST_ROWS)
            .map(|n| json!({"key": format!("r{n}")}))
            .collect();
        assert!(all.apply(&json!({"upsert": rows}), "12:00:00").is_err());
        assert_eq!(all.len(), MOST_ROWS);
    }

    /// Once the oldest have gone from the front, every row is still found
    /// by its key, through removals, changes and new rows after.
    #[test]
    fn rows_are_found_by_key_after_the_oldest_go() {
        for sorted in [false, true] {
            let mut m = numbered();
            if sorted {
                m.step_sort("n");
            }
            m.keep_last(Some(8));
            upsert_range(&mut m, 0, 40);
            assert_eq!(m.apply(&json!({"remove": ["r35"]}), "12:00:00"), Ok(()));
            let changed = json!({"upsert": [{"key": "r37", "n": 5}, {"key": "r40", "n": 1}]});
            assert_eq!(m.apply(&changed, "12:00:00"), Ok(()));
            upsert_range(&mut m, 41, 60);
            let shown = keys(&mut m);
            assert!(shown.len() >= 8, "{shown:?}");
            for (at, key) in shown.iter().enumerate() {
                assert_eq!(m.get(key).map(|row| row.key.as_str()), Some(key.as_str()));
                assert_eq!(m.place_of(key), Some(at), "{key} sorted {sorted}");
                assert_eq!(m.sorted_place(key), Some(at), "{key} sorted {sorted}");
            }
            assert_eq!(m.get("r0"), None);
            assert_eq!(m.get("r35"), None);
        }
    }

    /// Asked to keep fewer than it has, it drops the oldest at once.
    #[test]
    fn keeping_fewer_drops_the_oldest_at_once() {
        let mut m = numbered();
        upsert_range(&mut m, 0, 100);
        m.keep_last(Some(10));
        assert_eq!(m.len(), 10);
        assert_eq!(keys(&mut m).first().map(String::as_str), Some("r90"));
        m.keep_last(None);
        upsert_range(&mut m, 100, 200);
        assert_eq!(m.len(), 110, "none kept to a most: every row");
    }

    #[test]
    fn rows_come_whole_or_by_key_and_sort_by_a_column_up_down_and_off() {
        let mut m = model(&[
            json!({"schema": {"columns": ["ticker", {"key": "price", "name": "Price", "type": "number"}]}}),
            json!({"rows": [
                {"key": "AAPL", "ticker": "AAPL", "price": 190.5},
                {"key": "MSFT", "cells": {"ticker": "MSFT", "price": 410}},
                {"key": "IBM", "ticker": "IBM", "price": "150"},
            ]}),
        ]);
        assert_eq!(m.len(), 3);
        assert_eq!(m.column("price").map(|c| c.name.as_str()), Some("Price"));
        m.step_sort("price");
        assert_eq!(
            keys(&mut m),
            ["IBM", "AAPL", "MSFT"],
            "numbers, text that reads as one too"
        );
        m.step_sort("price");
        assert_eq!(keys(&mut m), ["MSFT", "AAPL", "IBM"]);
        m.step_sort("price");
        assert_eq!(keys(&mut m), ["AAPL", "MSFT", "IBM"], "as sent");
        // An upsert changes the cells it says and keeps the rest.
        m.step_sort("price");
        assert_eq!(
            m.apply(
                &json!({"upsert": [{"key": "AAPL", "price": 500}, {"key": "TSLA", "price": 1}]}),
                "12:00:00"
            ),
            Ok(())
        );
        assert_eq!(keys(&mut m), ["TSLA", "IBM", "MSFT", "AAPL"]);
        assert_eq!(
            m.row(3).map(|row| shown(row.cells.get("ticker"))),
            Some("AAPL".to_owned())
        );
        assert_eq!(m.apply(&json!({"remove": ["IBM"]}), "12:00:00"), Ok(()));
        assert_eq!(keys(&mut m), ["TSLA", "MSFT", "AAPL"]);
        assert_eq!(m.place_of("AAPL"), Some(2));
    }

    #[test]
    fn rows_without_a_key_never_take_the_key_of_a_row_there() {
        let mut m = model(&[json!({"schema": {"columns": [{"key": "x", "type": "number"}]}})]);
        let apply = |m: &mut Model, line: Value| assert_eq!(m.apply(&line, "12:00:00"), Ok(()));
        let xs = |m: &mut Model| {
            let len = m.len();
            m.rows(0, len)
                .iter()
                .map(|row| shown(row.cells.get("x")))
                .collect::<Vec<_>>()
        };
        apply(&mut m, json!({"upsert": [{"x": 1}, {"x": 2}]}));
        apply(&mut m, json!({"remove": ["0"]}));
        // One fewer row: a place's number is the key of the row there.
        apply(&mut m, json!({"upsert": [{"x": 3}]}));
        assert_eq!(xs(&mut m), ["2", "3"], "a row of its own");
        // A list naming the key a row without one would be numbered by.
        apply(&mut m, json!({"rows": [{"x": 1}, {"key": "0", "x": 2}]}));
        assert_eq!(xs(&mut m), ["1", "2"]);
        apply(&mut m, json!({"upsert": [{"x": 5}, {"key": "2", "x": 6}]}));
        assert_eq!(xs(&mut m), ["1", "2", "5", "6"]);
    }

    #[test]
    fn an_upsert_refused_part_way_keeps_the_rows_it_took_sorted() {
        let mut m = model(&[
            json!({"schema": {"columns": [{"key": "x", "type": "number"}]}}),
            json!({"rows": [{"key": "a", "x": 1}, {"key": "b", "x": 2}]}),
        ]);
        m.step_sort("x");
        assert_eq!(keys(&mut m), ["a", "b"]);
        let generation = m.generation;
        let refused = m.apply(
            &json!({"upsert": [{"key": "a", "x": 3}, {"key": "c", "highlight": "plaid"}]}),
            "12:00:00",
        );
        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(keys(&mut m), ["b", "a"], "sorted again with a's new cell");
        assert_ne!(m.generation, generation, "its numbers worked out again");
    }

    #[test]
    fn this_pane_s_order_and_hidden_columns_survive_new_columns_and_are_kept() {
        let mut m = model(&[json!({"schema": {"columns": ["a", "b", "c"]}})]);
        m.move_column("c", true);
        m.move_column("c", true);
        m.toggle_hidden("b");
        let shown = |m: &Model| m.shown().iter().map(|c| c.key.clone()).collect::<Vec<_>>();
        assert_eq!(shown(&m), ["c", "a"]);
        assert_eq!(
            m.apply(
                &json!({"schema": {"columns": ["a", "b", "c", "d"]}}),
                "12:00:00"
            ),
            Ok(())
        );
        assert_eq!(shown(&m), ["c", "a", "d"], "the new one after");
        m.step_sort("a");
        let view = m.view();
        let mut back = model(&[json!({"schema": {"columns": ["a", "b", "c", "d"]}})]);
        back.set_view(&view);
        assert_eq!(shown(&back), ["c", "a", "d"]);
        assert_eq!(back.sort(), Some(("a", true)));
    }

    #[test]
    fn no_row_is_taken_before_the_schema() {
        let mut m = Model::default();
        assert_eq!(
            m.apply(&json!({"rows": [{"a": 1}]}), "12:00:00"),
            Err("send the schema first: {\"schema\": {\"columns\": [...]}}".to_owned())
        );
        assert!(!m.has_schema());
        assert_eq!(
            m.apply(&json!({"status": "starting"}), "12:00:00"),
            Ok(()),
            "a status may come before"
        );
        assert_eq!(m.apply(&json!({"schema": {"title": "Prices", "columns": [{"key": "a", "type": "number"}]}}), "12:00:00"), Ok(()));
        assert_eq!(m.title.as_deref(), Some("Prices"));
        assert_eq!(m.columns()[0].kind, ColumnKind::Number);
        assert_eq!(m.apply(&json!({"rows": [{"a": 1}]}), "12:00:00"), Ok(()));
        assert!(
            m.apply(
                &json!({"schema": {"columns": [{"key": "a", "type": "date"}]}}),
                "12:00:00"
            )
            .is_err()
        );
    }

    #[test]
    fn the_mean_of_huge_numbers_stays_finite() {
        let m = model(&[
            json!({"schema": {"columns": ["n"]}}),
            json!({"rows": [{"n": 1.5e308}, {"n": 1.5e308}]}),
        ]);
        let mean = m.stats("n").map(|stats| stats.mean);
        assert_eq!(mean, Finite::new(1.5e308));
    }

    #[test]
    fn the_mean_of_whole_numbers_is_whole() {
        let m = model(&[
            json!({"schema": {"columns": ["n"]}}),
            json!({"rows": [{"n": 0}, {"n": 1}, {"n": 6}, {"n": 1}]}),
        ]);
        assert_eq!(m.stats("n").map(|stats| stats.mean), Some(Finite::from(2)));
    }

    #[test]
    fn a_short_number_near_zero_has_no_sign() {
        assert_eq!(short(-0.004), "0.00");
        assert_eq!(short(-0.0), "0");
        assert_eq!(short(-0.5), "-0.50");
    }

    #[test]
    fn stats_are_over_the_numbers_alone() {
        let m = model(&[
            json!({"schema": {"columns": ["n"]}}),
            json!({"rows": [{"n": 1}, {"n": "3"}, {"n": "x"}, {}]}),
        ]);
        assert_eq!(
            m.stats("n"),
            Some(Stats {
                min: Finite::from(1),
                max: Finite::from(3),
                mean: Finite::from(2),
            })
        );
        assert_eq!(m.stats("missing"), None);
    }

    #[test]
    fn actions_and_alerts_read_and_wrong_lines_say_why() {
        let mut m = model(&[json!({"schema": {"columns": [], "actions": [
            {"key": "a", "name": "Buy"},
            {"key": "v", "name": "Order", "intent": "ViewOrder", "fields": [
                {"name": "qty", "type": "number", "min": 0, "max": 9, "message": "Invalid number must be between 0-9"},
                {"name": "side", "type": "choice", "options": ["First", "Second", "Third"]},
                {"name": "note", "type": "text"},
            ]},
        ]}})]);
        assert_eq!(m.actions.len(), 2);
        assert_eq!(m.actions[1].intent.as_deref(), Some("ViewOrder"));
        assert_eq!(
            m.actions[1].fields[0].kind,
            FieldKind::Number {
                min: Some(Finite::ZERO),
                max: Some(Finite::from(9))
            }
        );
        assert_eq!(
            m.apply(
                &json!({"alert": {"level": "warn", "text": "stale", "row": "AAPL"}}),
                "12:00:00"
            ),
            Ok(())
        );
        assert_eq!(
            m.alerts
                .back()
                .map(|a| (a.level.as_str(), a.row.as_deref())),
            Some(("warn", Some("AAPL")))
        );
        for _ in 0..MOST_ALERTS + 5 {
            let _ = m.apply(&json!({"alert": "x"}), "12:00:00");
        }
        assert_eq!(m.alerts.len(), MOST_ALERTS, "the oldest go");
        assert!(
            m.apply(
                &json!({"schema": {"columns": [], "actions": [{"key": "jj", "name": "x"}]}}),
                "12:00:00"
            )
            .is_err(),
            "one letter"
        );
        assert!(
            m.apply(
                &json!({"alert": {"level": "loud", "text": "x"}}),
                "12:00:00"
            )
            .is_err()
        );
        assert!(
            m.apply(&json!({"schema": {"columns": ["a", "a"]}}), "12:00:00")
                .is_err()
        );
        assert!(
            m.apply(&json!({"columns": ["a"]}), "12:00:00").is_err(),
            "only in the schema"
        );
        assert!(m.apply(&json!({"nothing": 1}), "12:00:00").is_err());
        assert!(m.apply(&json!([1]), "12:00:00").is_err());
    }
}

/// The incremental order checked against one made whole, after random
/// batches of what a source sends and what a pane does.
#[cfg(test)]
mod incremental {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    #[derive(Debug, Clone)]
    enum Op {
        Upsert(Vec<(Option<u8>, Value)>),
        Rows(Vec<(Option<u8>, Value)>),
        Remove(Vec<u8>),
        Clear,
        Sort(Option<(u8, bool)>),
        Inside(bool),
        Hold(bool),
        Release,
        Schema(bool),
        Keep(Option<u8>),
    }

    fn cell() -> impl Strategy<Value = Value> {
        prop_oneof![
            Just(json!(-0.0)),
            Just(json!(0)),
            Just(json!(0.0)),
            Just(json!(1)),
            Just(json!(1.0)),
            Just(json!(-2.5)),
            Just(json!("1")),
            Just(json!("-0")),
            Just(json!("a")),
            Just(json!("B")),
            Just(json!("b")),
            Just(json!("2026-12-01")),
            Just(json!("2026-12-01T00:00:00Z")),
            Just(json!(null)),
            Just(json!(true)),
            Just(json!({"x": 1})),
            Just(json!([1, 2])),
        ]
    }

    fn row() -> impl Strategy<Value = (Option<u8>, Value)> {
        (
            proptest::option::weighted(0.9, 0u8..12),
            proptest::option::of(cell()),
            proptest::option::of(cell()),
        )
            .prop_map(|(key, n, s)| {
                let mut cells = serde_json::Map::new();
                if let Some(n) = n {
                    cells.insert("n".into(), n);
                }
                if let Some(s) = s {
                    cells.insert("s".into(), s);
                }
                (key, Value::Object(cells))
            })
    }

    fn op() -> impl Strategy<Value = Op> {
        prop_oneof![
            4 => proptest::collection::vec(row(), 0..8).prop_map(Op::Upsert),
            1 => proptest::collection::vec(row(), 0..8).prop_map(Op::Rows),
            2 => proptest::collection::vec(0u8..12, 0..4).prop_map(Op::Remove),
            1 => Just(Op::Clear),
            2 => proptest::option::of((0u8..3, any::<bool>())).prop_map(Op::Sort),
            1 => any::<bool>().prop_map(Op::Inside),
            2 => any::<bool>().prop_map(Op::Hold),
            1 => Just(Op::Release),
            1 => any::<bool>().prop_map(Op::Schema),
            1 => proptest::option::of(1u8..6).prop_map(Op::Keep),
        ]
    }

    fn line(rows: &[(Option<u8>, Value)]) -> Vec<Value> {
        rows.iter()
            .map(|(key, cells)| {
                let mut row = serde_json::Map::new();
                if let Some(key) = key {
                    row.insert("key".into(), json!(key.to_string()));
                }
                row.insert("cells".into(), cells.clone());
                Value::Object(row)
            })
            .collect()
    }

    fn schema(time: bool) -> Value {
        let kind = if time { "time" } else { "number" };
        json!({"schema": {"columns": [{"key": "n", "type": kind}, "s", {"key": "t", "type": "time"}]}})
    }

    /// The order made whole from the rows as they are now.
    fn rebuilt(model: &Model) -> Vec<usize> {
        let mut order: Vec<usize> = (0..model.rows.len()).collect();
        if let Some((field, time)) = model.sort_spec() {
            let up = model.sort.as_ref().is_none_or(|(_, up)| *up);
            let keys: Vec<SortKey> = model
                .rows
                .iter()
                .map(|row| sort_key(row, &field, &model.sort_inside, time))
                .collect();
            order.sort_by(|&a, &b| compare(&keys[a], &keys[b], up).then(a.cmp(&b)));
        }
        order
    }

    fn check(model: &mut Model) -> Result<(), TestCaseError> {
        model.resort();
        let n = model.rows.len();
        prop_assert_eq!(model.index.len(), n);
        for (at, row) in model.rows.iter().enumerate() {
            prop_assert_eq!(model.at(&row.key), Some(at));
        }
        prop_assert_eq!(model.sorted.len(), n);
        prop_assert_eq!(model.places.len(), n);
        for (place, &at) in model.sorted.iter().enumerate() {
            prop_assert_eq!(model.place_at(at), Some(place));
        }
        if model.hold != Hold::Drifted {
            prop_assert_eq!(&model.sorted, &rebuilt(model));
        }
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(400))]

        #[test]
        fn the_order_kept_as_rows_change_is_the_order_made_whole(
            ops in proptest::collection::vec(op(), 1..40),
        ) {
            let mut model = Model::default();
            prop_assert_eq!(model.apply(&schema(false), "12:00:00"), Ok(()));
            for op in ops {
                let before: HashSet<String> = model.index.keys().cloned().collect();
                let upserted = matches!(op, Op::Upsert(_));
                match op {
                    Op::Upsert(rows) => {
                        let _ = model.apply(&json!({"upsert": line(&rows)}), "12:00:00");
                    }
                    Op::Rows(rows) => {
                        let _ = model.apply(&json!({"rows": line(&rows)}), "12:00:00");
                    }
                    Op::Remove(keys) => {
                        let keys: Vec<String> = keys.iter().map(u8::to_string).collect();
                        let _ = model.apply(&json!({"remove": keys}), "12:00:00");
                    }
                    Op::Clear => {
                        let _ = model.apply(&json!({"clear": "rows"}), "12:00:00");
                    }
                    Op::Sort(sort) => {
                        let names = ["n", "s", "t"];
                        model.set_sort(sort.map(|(at, up)| (names[usize::from(at)], up)));
                    }
                    Op::Inside(inside) => {
                        let inside = if inside { vec!["x".to_owned()] } else { Vec::new() };
                        model.set_sort_inside(&inside);
                    }
                    Op::Hold(held) => model.hold(held),
                    Op::Release => model.release(),
                    Op::Schema(time) => {
                        let _ = model.apply(&schema(time), "12:00:00");
                    }
                    Op::Keep(most) => model.keep_last(most.map(usize::from)),
                }
                if upserted {
                    let mut new: Vec<String> = model
                        .rows
                        .iter()
                        .map(|row| row.key.clone())
                        .filter(|key| !before.contains(key))
                        .collect();
                    let mut said = model.new_keys();
                    // A new row can go at once, the oldest when it keeps
                    // only its newest.
                    said.retain(|key| model.has_row(key));
                    new.sort();
                    said.sort();
                    prop_assert_eq!(said, new);
                } else {
                    // Only an upsert says a key is new; nothing else adds one.
                    let _ = model.new_keys();
                }
                check(&mut model)?;
            }
            model.hold(false);
            check(&mut model)?;
        }
    }

    #[test]
    fn numbers_that_broke_sorts_sort_in_one_total_order() {
        let cells = [
            json!(-0.0),
            json!(0),
            json!("-0"),
            json!(1.5e308),
            json!(-1.5e308),
            json!(9_007_199_254_740_993_u64),
            json!(9_007_199_254_740_992_u64),
            json!(9_007_199_254_740_992.0),
            json!(u64::MAX),
            json!(i64::MIN),
            json!("NaN"),
            json!("inf"),
            json!("1e400"),
            json!(" 12 "),
            json!("abc"),
            json!(true),
            json!(null),
        ];
        let rows: Vec<Value> = cells
            .iter()
            .enumerate()
            .map(|(at, n)| json!({"key": at.to_string(), "n": n}))
            .collect();
        let mut model = Model::default();
        assert_eq!(model.apply(&schema(false), "12:00:00"), Ok(()));
        assert_eq!(model.apply(&json!({"rows": rows}), "12:00:00"), Ok(()));
        for up in [true, false] {
            model.set_sort(Some(("n", up)));
            model.resort();
            let keys: Vec<SortKey> = (0..cells.len())
                .filter_map(|n| model.sorted_row(n))
                .map(|row| sort_key(row, "n", &[], false))
                .collect();
            assert_eq!(keys.len(), cells.len());
            for pair in keys.windows(2) {
                assert_ne!(
                    compare(&pair[0], &pair[1], up),
                    Ordering::Greater,
                    "{pair:?}"
                );
            }
            // Empty last either way.
            assert_eq!(keys.last(), Some(&SortKey::Cell(num::Value::Empty)));
        }
        // Up: the least number first, and a whole id past 2^53 after the
        // one below it.
        model.set_sort(Some(("n", true)));
        model.resort();
        let shown: Vec<String> = (0..cells.len())
            .filter_map(|n| model.sorted_row(n))
            .map(|row| shown(row.cells.get("n")))
            .collect();
        assert_eq!(shown.first().map(String::as_str), Some("-1.5e308"));
        let at = |text: &str| shown.iter().position(|s| s == text);
        assert!(at("9007199254740992") < at("9007199254740993"), "{shown:?}");
        assert!(
            !shown
                .iter()
                .any(|s| s == "NaN" || s == "inf" || s.starts_with("-0"))
        );
    }

    #[test]
    fn rows_that_sort_the_same_keep_their_order_either_way() {
        let mut model = Model::default();
        let lines = [
            schema(false),
            json!({"rows": [{"key": "a", "n": -0.0}, {"key": "b", "n": 0}, {"key": "c", "n": "-0"}]}),
        ];
        for line in &lines {
            assert_eq!(model.apply(line, "12:00:00"), Ok(()));
        }
        for up in [true, false] {
            model.set_sort(Some(("n", up)));
            model.resort();
            let order: Vec<&String> = (0..3).filter_map(|n| model.sorted_key(n)).collect();
            assert_eq!(order, ["a", "b", "c"], "up: {up}");
        }
    }
}
