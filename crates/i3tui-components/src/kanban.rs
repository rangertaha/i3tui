//! Kanban: a board of columns with cards in them that move from column
//! to column. See docs/components/kanban.md.
//!
//! Cards are rows in `StreamTable`'s change format, keyed by the card's key and
//! fed the way a `StreamTable` is, and the board's columns are the schema's
//! columns. A card moved on the board is written to the rows as a change,
//! the way a source would write it, so a move and a source take the one
//! path, and a source that sends the card back where it was moves it
//! back.

use std::io::Read;
use std::rc::Rc;

use futures_core::Stream;
use i3tui_fdc3::Channel;
use i3tui_kernel::{Coalesce, Element, KeyAction, element};
pub use i3tui_rows::tasks::{State as TaskState, Task, TaskHandle, Tasks};
use i3tui_theme::Variant;
use serde_json::{Value, json};

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::plot::Broadcast;
use crate::rows::{Feed, on_channel};

/// A word on a block of colour on a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    text: String,
    variant: Variant,
}

impl Label {
    /// A label saying `text`, `Secondary` until you give it a variant.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            variant: Variant::Secondary,
        }
    }

    /// Its colour.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }
}

impl From<&str> for Label {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Label {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

/// A column of the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    key: String,
    name: String,
    limit: Option<usize>,
    collapsed: bool,
}

impl Column {
    /// A column named by `key`, its header saying `name`.
    #[must_use]
    pub fn new(key: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            limit: None,
            collapsed: false,
        }
    }

    /// The most cards it should hold.
    #[must_use]
    pub fn limit(mut self, n: usize) -> Self {
        self.limit = Some(n);
        self
    }

    /// Starts as a narrow strip.
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

/// One card: a piece of work.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    key: String,
    title: String,
    column: String,
    labels: Vec<Label>,
    who: Option<String>,
    done: Option<(usize, usize)>,
    count: Option<String>,
    due: Option<String>,
    description: Option<String>,
    subtasks: Vec<(String, bool)>,
    context: Option<Value>,
}

impl Card {
    /// A card named by `key`, titled `title`.
    #[must_use]
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            column: String::new(),
            labels: Vec::new(),
            who: None,
            done: None,
            count: None,
            due: None,
            description: None,
            subtasks: Vec::new(),
            context: None,
        }
    }

    /// The column it's in, by the column's key.
    #[must_use]
    pub fn column(mut self, key: impl Into<String>) -> Self {
        self.column = key.into();
        self
    }

    /// A label block.
    #[must_use]
    pub fn label(mut self, label: impl Into<Label>) -> Self {
        self.labels.push(label.into());
        self
    }

    /// The person. `nobody` when there isn't one.
    #[must_use]
    pub fn who(mut self, who: impl Into<String>) -> Self {
        self.who = Some(who.into());
        self
    }

    /// The subtasks done of the subtasks there are, `1/3`.
    #[must_use]
    pub fn done(mut self, done: usize, of: usize) -> Self {
        self.done = Some((done, of));
        self
    }

    /// A count of its own at the right, in place of the subtasks'.
    #[must_use]
    pub fn count(mut self, count: impl Into<String>) -> Self {
        self.count = Some(count.into());
        self
    }

    /// When it's due, as you'd say it: `20 Dec`.
    #[must_use]
    pub fn due(mut self, due: impl Into<String>) -> Self {
        self.due = Some(due.into());
        self
    }

    /// What it's about, in the card's panel.
    #[must_use]
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// A subtask, done or open, in the card's panel.
    #[must_use]
    pub fn subtask(mut self, text: impl Into<String>, done: bool) -> Self {
        self.subtasks.push((text.into(), done));
        self
    }

    /// What goes out on the channel when it's picked.
    #[must_use]
    pub fn context(mut self, context: Value) -> Self {
        self.context = Some(context);
        self
    }

    fn row(&self) -> Value {
        json!({
            "key": self.key,
            "title": self.title,
            "column": self.column,
            "labels": self.labels.iter().map(|l| json!({"text": l.text, "variant": l.variant.name()})).collect::<Vec<_>>(),
            "who": self.who,
            "done": self.done.map(|d| d.0),
            "total": self.done.map(|d| d.1),
            "count": self.count,
            "due": self.due,
            "description": self.description,
            "subtasks": self.subtasks.iter().map(|(t, d)| json!({"text": t, "done": d})).collect::<Vec<_>>(),
            "context": self.context,
        })
    }
}

/// What a column at its limit does with one more card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LimitMode {
    /// Lets it in and says so.
    #[default]
    Warn,
    /// Refuses it, and the card stays where it was.
    Block,
}

/// The cursor moved to a card. One a frame, the latest.
#[derive(Clone, Debug, PartialEq)]
pub struct CardSelected {
    /// The card's key.
    pub card: String,
    /// Its column.
    pub column: String,
    /// Its context, if it has one.
    pub context: Option<Value>,
}

impl Coalesce for CardSelected {}

/// A card was opened, with `Enter` or a second click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardOpened {
    /// The card's key.
    pub card: String,
}

/// A card was moved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardMoved {
    /// The card's key.
    pub card: String,
    /// The column it left.
    pub from: String,
    /// The column it's in now.
    pub to: String,
    /// Its place there, from 0.
    pub index: usize,
}

/// A column collapsed or expanded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnCollapsed {
    /// The column's key.
    pub column: String,
    /// Whether it's collapsed now.
    pub state: bool,
}

/// A column went over its limit, once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitExceeded {
    /// The column's key.
    pub column: String,
    /// How many cards it holds.
    pub count: usize,
    /// Its limit.
    pub limit: usize,
}

/// A move was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDenied {
    /// The card's key.
    pub card: String,
    /// Why, in words.
    pub reason: String,
}

/// A board of columns with cards in them.
pub struct Kanban {
    cards: Vec<Card>,
    props: Props,
    channel: Option<Channel>,
    /// Background work shown as cards, for [`Kanban::tasks`].
    tasks: Option<Tasks>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    feed: Feed,
    columns: Rc<Vec<Column>>,
    title: Option<String>,
    draggable: bool,
    limits: LimitMode,
    broadcast: Broadcast,
    border: Border,
    /// The tasks a tasks board acts on with `x` and `Shift+x`.
    tasks: Option<Tasks>,
}

impl Default for Kanban {
    fn default() -> Self {
        Self::new()
    }
}

impl Kanban {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("left", &["h", "Left"], "the column to the left"),
        KeyAction::new("right", &["l", "Right"], "the column to the right"),
        KeyAction::new("down", &["j", "Down"], "the card below"),
        KeyAction::new("up", &["k", "Up"], "the card above"),
        KeyAction::new("first", &["g g"], "the first card"),
        KeyAction::new("last", &["G"], "the last card"),
        KeyAction::new("column", &["1-9"], "the column at that place"),
        KeyAction::new("open", &["Enter"], "open the card"),
        KeyAction::new("prev-card", &["["], "the card before, while one is open"),
        KeyAction::new("next-card", &["]"], "the card after, while one is open"),
        KeyAction::new("close", &["Esc"], "close the card, or clear the search"),
        KeyAction::new("collapse", &["c"], "fold or unfold the column"),
        KeyAction::new("cancel", &["x"], "stop the task").once(),
        KeyAction::new("clear-done", &["X"], "take the finished tasks off"),
        KeyAction::new("search", &["/"], "search the cards"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
    ];

    /// An empty board.
    #[must_use]
    pub fn new() -> Self {
        Self {
            cards: Vec::new(),
            props: Props {
                feed: Feed::rows([]),
                columns: Rc::new(Vec::new()),
                title: None,
                draggable: true,
                limits: LimitMode::Warn,
                broadcast: Broadcast::OnPick,
                border: Border::Auto,
                tasks: None,
            },
            channel: None,
            tasks: None,
            common: Common::default(),
        }
    }

    /// `tasks` as a board: a card a task in Running, Done, Failed or
    /// Cancelled, with its progress, and why it failed. It follows the
    /// list as work reports in. `x` asks the task under the cursor to
    /// stop, and `Shift+x` takes the finished ones off. Cards don't move
    /// by hand.
    #[must_use]
    pub fn tasks(tasks: Tasks) -> Self {
        let mut board = Self::new()
            .column(Column::new("running", "Running"))
            .column(Column::new("done", "Done"))
            .column(Column::new("failed", "Failed"))
            .column(Column::new("cancelled", "Cancelled"))
            .draggable(false)
            .stream(TaskCards::new(tasks.clone()));
        board.tasks = Some(tasks);
        board
    }

    /// The name on the border.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Adds a column, left to right.
    #[must_use]
    pub fn column(mut self, column: Column) -> Self {
        Rc::make_mut(&mut self.props.columns).push(column);
        self
    }

    /// The cards, each in its `.column(key)`.
    #[must_use]
    pub fn cards(mut self, cards: impl IntoIterator<Item = Card>) -> Self {
        self.cards.extend(cards);
        self
    }

    /// Cards from a feed in `StreamTable`'s change format: rows with a `column`,
    /// a `title`, `labels`, `who`, `done` and `total`. A schema it sends
    /// names the columns.
    #[must_use]
    pub fn feed(mut self, feed: Feed) -> Self {
        self.props.feed = feed;
        self
    }

    /// Cards as JSON lines, one change a line.
    #[must_use]
    pub fn json_lines(self, reader: impl Read + Send + 'static) -> Self {
        self.feed(Feed::json_lines(reader))
    }

    /// Cards from a stream of changes.
    #[must_use]
    pub fn stream(self, stream: impl Stream<Item = Value> + Send + 'static) -> Self {
        self.feed(Feed::stream(stream))
    }

    /// Cards move by `$mod+Shift+hjkl`. On by default; off for a board
    /// that's only read.
    #[must_use]
    pub fn draggable(mut self, draggable: bool) -> Self {
        self.props.draggable = draggable;
        self
    }

    /// What a full column does with one more card. `Warn` by default.
    #[must_use]
    pub fn limits(mut self, mode: LimitMode) -> Self {
        self.props.limits = mode;
        self
    }

    /// The FDC3 channel cards go out and come in on.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    /// When a card's context goes out. On pick by default.
    #[must_use]
    pub fn broadcast(mut self, broadcast: Broadcast) -> Self {
        self.props.broadcast = broadcast;
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    common_options!();
}

impl From<Kanban> for Element {
    fn from(board: Kanban) -> Self {
        let Kanban {
            cards,
            mut props,
            channel,
            tasks,
            common,
        } = board;
        if !cards.is_empty() {
            props.feed = Feed::rows(cards.iter().map(Card::row));
        }
        props.tasks = tasks;
        common.apply(on_channel(element(imp::Kanban, props), channel))
    }
}

/// A task as a card: its column by how it stands, its progress, and how
/// it stands in words, why when it failed.
fn task_card(task: &Task) -> Value {
    // Where a person would go on a card, a task says how it stands.
    let (column, said) = match &task.state {
        TaskState::Running => ("running", "working"),
        TaskState::Done => ("done", "finished"),
        TaskState::Failed(why) => ("failed", why.as_str()),
        TaskState::Cancelled => ("cancelled", "stopped"),
    };
    let progress = &task.progress;
    let count = match progress.total() {
        Some(_) => String::new(),
        None => format!("{} done", progress.done()),
    };
    json!({
        "key": task.id.to_string(),
        "title": progress.label(),
        "column": column,
        "done": progress.total().map(|_| progress.done()),
        "total": progress.total(),
        "count": count,
        "who": said,
        "context": {"type": "i3tui.task", "id": task.id},
    })
}

/// The tasks as a stream of the board's rows: the whole list each time
/// it changes. It waits on the list, never polls it.
struct TaskCards {
    tasks: Tasks,
    seen: Option<u64>,
}

impl TaskCards {
    const fn new(tasks: Tasks) -> Self {
        Self { tasks, seen: None }
    }
}

impl Stream for TaskCards {
    type Item = Value;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Value>> {
        let version = self.tasks.version();
        if self.seen == Some(version) {
            // Woken at once if it changed since it was read.
            self.tasks.wake_on_change(version, cx.waker());
            return std::task::Poll::Pending;
        }
        self.seen = Some(version);
        let rows: Vec<Value> = self.tasks.list().iter().map(task_card).collect();
        std::task::Poll::Ready(Some(json!({ "rows": rows })))
    }
}

mod imp {
    use std::cell::RefCell;
    use std::collections::{HashMap, HashSet};
    use std::rc::Rc;

    use i3tui_fdc3::{Context, same_context};
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, Stream,
        leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_rows::{Model, Row, Touched};
    use i3tui_theme::{Role, Variant};
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::{Position, Rect};
    use ratatui_core::style::{Modifier, Style};
    use serde_json::{Value, json};

    use super::{
        ActionDenied, CardMoved, CardOpened, CardSelected, ColumnCollapsed, LimitExceeded,
        LimitMode, Props,
    };
    use crate::base::{Outline, Shrink, Skin, bold, put, put_fit};
    use crate::kbd::use_mod_key;
    use crate::plot::{Boxed, Broadcast, Painted, use_channel};
    use crate::rows::{Taps, use_feed};
    use i3tui_text::cells::{CellStr, width};

    use std::fmt::Write as _;

    pub(super) struct Kanban;

    const THIN: [&str; 6] = ["┌", "┐", "└", "┘", "─", "│"];

    /// The narrowest a column is drawn.
    const NARROWEST: u16 = 22;

    #[derive(Clone, Debug, PartialEq)]
    struct CardData {
        key: String,
        title: String,
        column: String,
        labels: Vec<(String, Variant)>,
        who: String,
        count: String,
        due: String,
        description: String,
        subtasks: Vec<(String, bool)>,
        context: Option<Value>,
    }

    impl CardData {
        fn of(row: &Row) -> Self {
            let text = |k: &str| match row.cells.get(k) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Null) | None => String::new(),
                Some(v) => v.to_string(),
            };
            let labels = match row.cells.get("labels") {
                Some(Value::Array(list)) => list
                    .iter()
                    .filter_map(|l| match l {
                        Value::String(s) => Some((s.clone(), Variant::Secondary)),
                        Value::Object(o) => Some((
                            o.get("text")?.as_str()?.to_owned(),
                            o.get("variant")
                                .and_then(Value::as_str)
                                .and_then(Variant::named)
                                .unwrap_or(Variant::Secondary),
                        )),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let subtasks = match row.cells.get("subtasks") {
                Some(Value::Array(list)) => list
                    .iter()
                    .filter_map(|t| {
                        Some((
                            t.get("text")?.as_str()?.to_owned(),
                            t.get("done").and_then(Value::as_bool).unwrap_or(false),
                        ))
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let count = match (text("count"), row.cells.get("done"), row.cells.get("total")) {
                (c, _, _) if !c.is_empty() => c,
                (_, Some(d), Some(t)) if !d.is_null() && !t.is_null() => format!("{d}/{t}"),
                _ => String::new(),
            };
            let who = text("who");
            Self {
                key: row.key.clone(),
                title: text("title"),
                column: text("column"),
                labels,
                who: if who.is_empty() { "nobody".into() } else { who },
                count,
                due: text("due"),
                description: text("description"),
                subtasks,
                context: row.context.clone(),
            }
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    struct Col {
        key: String,
        name: String,
        limit: Option<usize>,
        collapsed: bool,
    }

    /// The cards, and each column's in order.
    #[derive(Default)]
    struct Kept {
        cards: HashMap<String, CardData>,
        order: HashMap<String, Vec<String>>,
        over: HashSet<String>,
    }

    impl Kept {
        fn take(&mut self, model: &mut Model) {
            match model.take_touched() {
                Touched::All => {
                    model.resort();
                    let fresh: HashMap<String, CardData> = (0..model.len())
                        .filter_map(|n| model.sorted_row(n))
                        .map(|r| (r.key.clone(), CardData::of(r)))
                        .collect();
                    let incoming: Vec<String> = (0..model.len())
                        .filter_map(|n| model.sorted_key(n).cloned())
                        .collect();
                    // Each column keeps the order it had; new cards come last.
                    let mut order: HashMap<String, Vec<String>> = HashMap::new();
                    for (col, keys) in &self.order {
                        for k in keys {
                            if fresh.get(k).is_some_and(|c| c.column == *col) {
                                order.entry(col.clone()).or_default().push(k.clone());
                            }
                        }
                    }
                    for k in incoming {
                        let Some(c) = fresh.get(&k) else { continue };
                        let list = order.entry(c.column.clone()).or_default();
                        if !list.contains(&k) {
                            list.push(k);
                        }
                    }
                    self.cards = fresh;
                    self.order = order;
                }
                Touched::Rows(keys) => {
                    for key in keys {
                        let was = self.cards.get(&key).map(|c| c.column.clone());
                        if let Some(card) = model.get(&key).map(CardData::of) {
                            if was.as_ref() != Some(&card.column) {
                                if let Some(old) = &was
                                    && let Some(list) = self.order.get_mut(old)
                                {
                                    list.retain(|k| *k != key);
                                }
                                self.order
                                    .entry(card.column.clone())
                                    .or_default()
                                    .push(key.clone());
                            }
                            self.cards.insert(key, card);
                        } else {
                            if let Some(old) = was
                                && let Some(list) = self.order.get_mut(&old)
                            {
                                list.retain(|k| *k != key);
                            }
                            self.cards.remove(&key);
                        }
                    }
                }
            }
        }

        fn in_col(&self, col: &str) -> &[String] {
            self.order.get(col).map_or(&[], Vec::as_slice)
        }
    }

    /// The board's columns: the schema's, which name them.
    fn columns(model: &Model) -> Vec<Col> {
        let Some(Value::Array(list)) = model.schema_value().and_then(|s| s.get("columns")) else {
            return Vec::new();
        };
        list.iter()
            .filter_map(|c| {
                let key = c.get("key")?.as_str()?.to_owned();
                Some(Col {
                    name: c
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(&key)
                        .to_owned(),
                    limit: c
                        .get("limit")
                        .and_then(Value::as_u64)
                        .and_then(|n| usize::try_from(n).ok()),
                    collapsed: c.get("collapsed").and_then(Value::as_bool).unwrap_or(false),
                    key,
                })
            })
            .collect()
    }

    fn schema(p: &Props) -> Option<Value> {
        if p.columns.is_empty() {
            return None;
        }
        Some(json!({"columns": p.columns.iter().map(|c| json!({
            "key": c.key, "name": c.name, "limit": c.limit, "collapsed": c.collapsed,
        })).collect::<Vec<_>>()}))
    }

    /// What the person is doing to it.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Looking {
        col: usize,
        card: Option<String>,
        /// Its place in the column, kept for when it's gone.
        place: usize,
        collapsed: Option<Vec<String>>,
        open: bool,
        first_col: crate::reading::Scroll,
        typing: Option<String>,
        query: Option<String>,
        /// The first card shown in the focused column.
        top: crate::reading::Scroll,
        g: bool,
        /// Moves made. The order is kept outside this state, so a move
        /// within a column changes nothing here but this, which draws it.
        moves: u64,
    }

    #[derive(Clone, Debug, PartialEq)]
    enum Hit {
        Card(usize, String),
        Header(usize),
    }

    fn band(skin: &Skin) -> Style {
        if skin.look.plain {
            Style::new()
        } else {
            skin.ground(skin.band())
        }
    }

    fn limit_words(count: usize, limit: Option<usize>) -> Option<(&'static str, Role)> {
        let limit = limit?;
        match count.cmp(&limit) {
            std::cmp::Ordering::Less => None,
            std::cmp::Ordering::Equal => Some(("AT LIMIT", Role::Warning)),
            std::cmp::Ordering::Greater => Some(("OVER LIMIT", Role::Danger)),
        }
    }

    /// Draws one card's box at `r`.
    #[allow(clippy::too_many_arguments)]
    fn draw_card(
        buf: &mut Buffer,
        r: Rect,
        card: &CardData,
        on: bool,
        focused: bool,
        skin: &Skin,
        due_row: bool,
    ) {
        let lines = if on && focused {
            Outline::new(skin, THIN, skin.ink(skin.glow()))
        } else {
            Outline::container(skin, THIN, skin.role(Role::Unfocused))
        };
        lines.draw(&mut i3tui_kernel::Canvas::over(buf, r));
        let inside = r.width.saturating_sub(3);
        let x = r.x + 1;
        let title = if on {
            skin.ink(skin.glow()).patch(bold())
        } else {
            skin.text().patch(bold())
        };
        if on {
            put(buf, r, x, r.y + 1, "▌", 1, skin.ink(skin.glow()));
        }
        put_fit(
            buf,
            r,
            (x + 1, r.y + 1),
            &card.title,
            inside,
            Shrink::End,
            title,
        );
        let mut lx = x + 1;
        for (text, variant) in &card.labels {
            let chip = format!(" {text} ");
            let w = width(&chip).get();
            if lx + w > r.right().saturating_sub(1) {
                break;
            }
            let style = if skin.look.plain {
                crate::base::focus_style()
            } else {
                skin.block(skin.variant(*variant))
            };
            put(buf, r, lx, r.y + 2, &chip, w, style);
            lx += w + 1;
        }
        let row = r.y + 3;
        // The count keeps its cells, and a long name ends a cell before it.
        let count_room = if card.count.is_empty() {
            0
        } else {
            width(&card.count).get() + 1
        };
        put_fit(
            buf,
            r,
            (x, row),
            &card.who,
            inside.saturating_sub(count_room),
            Shrink::End,
            skin.muted(),
        );
        if !card.count.is_empty() {
            let w = width(&card.count).get();
            put(
                buf,
                r,
                r.right().saturating_sub(w + 2),
                row,
                &card.count,
                w,
                skin.text(),
            );
        }
        if due_row && !card.due.is_empty() {
            put_fit(
                buf,
                r,
                (x, r.y + 4),
                &format!("due {}", card.due),
                inside,
                Shrink::End,
                skin.muted(),
            );
        }
    }

    impl Component for Kanban {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Kanban::KEYS;

        #[allow(
            clippy::too_many_lines,
            clippy::many_single_char_names,
            clippy::similar_names
        )]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let given = schema(p);
            let fed = use_feed(
                cx,
                &p.feed,
                given.as_ref(),
                Stream::default(),
                &Taps::default(),
            );
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::default())))
                .borrow()
                .clone();
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let (desktop, heard) = use_channel(cx);
            let emit = cx.emitter();
            let m = use_mod_key(cx);
            let looking = cx.use_state(Looking::default);
            let mut look = looking.get();
            let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
            let cols = {
                let mut fed = fed.borrow_mut();
                kept.borrow_mut().take(&mut fed.model);
                columns(&fed.model)
            };
            let collapsed: Vec<String> = look.collapsed.clone().unwrap_or_else(|| {
                cols.iter()
                    .filter(|c| c.collapsed)
                    .map(|c| c.key.clone())
                    .collect()
            });
            let mut st = kept.borrow_mut();
            // Limits crossed go out once, until the column's back under.
            for c in &cols {
                let n = st.in_col(&c.key).len();
                match c.limit {
                    Some(limit) if n > limit => {
                        if st.over.insert(c.key.clone()) {
                            emit.emit(LimitExceeded {
                                column: c.key.clone(),
                                count: n,
                                limit,
                            });
                        }
                    }
                    _ => {
                        st.over.remove(&c.key);
                    }
                }
            }
            let query = look
                .typing
                .clone()
                .or_else(|| look.query.clone())
                .filter(|q| !q.is_empty())
                .map(|q| q.to_lowercase());
            let shown = |st: &Kept, col: &str| -> Vec<String> {
                st.in_col(col)
                    .iter()
                    .filter(|k| {
                        query.as_ref().is_none_or(|q| {
                            st.cards
                                .get(*k)
                                .is_some_and(|c| c.title.to_lowercase().contains(q))
                        })
                    })
                    .cloned()
                    .collect()
            };
            if let Some(heard) = heard.as_ref() {
                let found = st
                    .cards
                    .values()
                    .find(|c| {
                        c.context
                            .as_ref()
                            .is_some_and(|ctx| same_context(ctx, heard.as_json()))
                    })
                    .map(|c| (c.key.clone(), c.column.clone()));
                if let Some((key, col)) = found
                    && let Some(i) = cols.iter().position(|c| c.key == col)
                {
                    look.col = i;
                    look.card = Some(key);
                    if let Some(list) = look.collapsed.as_mut() {
                        list.retain(|k| *k != col);
                    } else {
                        look.collapsed =
                            Some(collapsed.iter().filter(|k| **k != col).cloned().collect());
                    }
                }
            }
            look.col = look.col.min(cols.len().saturating_sub(1));
            let cards_of = |st: &Kept, at: usize| {
                let col = cols.get(at).map(|c| c.key.clone()).unwrap_or_default();
                shown(st, &col)
            };
            let mut here_cards = cards_of(&st, look.col);
            if let Some(k) = look.card.clone().filter(|k| !here_cards.contains(k)) {
                // Moved, the cursor goes with it; gone, to the card in its
                // place, and what was open on it closes.
                let to = (0..cols.len())
                    .find(|i| !collapsed.contains(&cols[*i].key) && cards_of(&st, *i).contains(&k));
                if let Some(to) = to {
                    look.col = to;
                    look.top.set(0);
                    here_cards = cards_of(&st, to);
                } else {
                    let last = here_cards.len().saturating_sub(1);
                    look.card = here_cards.get(look.place.min(last)).cloned();
                    look.open = false;
                }
            }
            if look.card.is_none() {
                look.card = here_cards.first().cloned();
            }
            look.place = look
                .card
                .as_ref()
                .and_then(|k| here_cards.iter().position(|c| c == k))
                .unwrap_or(0);

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let inner = boxed.draw(buf, buf.area, focused);
            let mut hits: Vec<(Rect, Hit)> = Vec::new();
            // The open card's panel: what's under it isn't clicked.
            let mut over: Option<Rect> = None;
            let wide = skin.bp >= Breakpoint::Lg;
            let card_h: u16 = if wide { 6 } else { 5 };
            let tabs = skin.bp < Breakpoint::Sm;
            let strip_w = 6u16;
            if inner.height > 4 && !cols.is_empty() {
                let body = Rect::new(inner.x, inner.y, inner.width, inner.height - 1);
                // As tabs one column shows at a time, collapsed or not.
                let collapsed: &[String] = if tabs { &[] } else { &collapsed };
                // Which columns fit: collapsed ones are narrow strips.
                let n_strips =
                    u16::try_from(cols.iter().filter(|c| collapsed.contains(&c.key)).count())
                        .unwrap_or(0);
                let open_n = cols.len() - usize::from(n_strips);
                let room = body.width.saturating_sub(n_strips * strip_w);
                let fit = if tabs {
                    1
                } else {
                    usize::from((room / (NARROWEST + 1)).max(1))
                }
                .min(open_n.max(1));
                let open_cols: Vec<usize> = (0..cols.len())
                    .filter(|i| !collapsed.contains(&cols[*i].key))
                    .collect();
                // The window of open columns, holding the cursor's.
                let cur_open = open_cols.iter().position(|i| *i == look.col).unwrap_or(0);
                let first_col = look.first_col.view(cur_open, fit, open_cols.len());
                let window: Vec<usize> = open_cols
                    .iter()
                    .skip(first_col)
                    .take(fit)
                    .copied()
                    .collect();
                let col_w = if tabs {
                    body.width
                } else {
                    (room.saturating_sub(1) / u16::try_from(fit).unwrap_or(1)).max(NARROWEST)
                };
                let mut x = body.x + u16::from(!tabs);
                let header_y = body.y;
                let cards_y = body.y + 1 + u16::from(tabs);
                let rows_room = body.bottom().saturating_sub(cards_y + 1);
                if tabs {
                    // At `Xs` the columns are tabs along the top.
                    let mut tx = body.x + 1;
                    for (i, c) in cols.iter().enumerate() {
                        let n = st.in_col(&c.key).len();
                        let over = c.limit.is_some_and(|l| n > l);
                        let label = format!(" {} {n}{} ", c.name, if over { " OVER" } else { "" });
                        let w = width(&label).get();
                        let style = if i == look.col {
                            if skin.look.plain {
                                crate::base::focus_style()
                            } else {
                                skin.block(skin.glow()).patch(bold())
                            }
                        } else if over {
                            skin.ink(skin.role(Role::Danger))
                        } else {
                            skin.muted()
                        };
                        if tx + w > body.right() {
                            break;
                        }
                        put(buf, body, tx, header_y, &label, w, style);
                        hits.push((Rect::new(tx, header_y, w, 1), Hit::Header(i)));
                        tx += w + 1;
                    }
                }
                for (i, c) in cols.iter().enumerate() {
                    let n = st.in_col(&c.key).len();
                    if collapsed.contains(&c.key) {
                        // A strip: the count, then the name down the side.
                        let r = Rect::new(x, body.y, strip_w, body.height);
                        let mut name_style = skin.muted();
                        if i == look.col {
                            name_style = skin.ink(skin.glow()).patch(bold());
                        }
                        put(
                            buf,
                            r,
                            x + 1,
                            header_y,
                            &format!("▸{n}"),
                            strip_w,
                            name_style,
                        );
                        for (k, ch) in c
                            .name
                            .chars()
                            .take(usize::from(body.height.saturating_sub(3)))
                            .enumerate()
                        {
                            let y = cards_y + 1 + u16::try_from(k).unwrap_or(0);
                            put(buf, r, x + 2, y, &ch.to_string(), 1, name_style);
                        }
                        if let Some((_, role)) = limit_words(n, c.limit) {
                            // After the count, or in the arrow's place when
                            // that takes the whole strip.
                            let after = x + 1 + width(&format!("▸{n}")).get();
                            let after = after.max(x + 4);
                            put(
                                buf,
                                r,
                                if after < x + strip_w { after } else { x + 1 },
                                header_y,
                                "!",
                                1,
                                skin.ink(skin.role(role)).patch(bold()),
                            );
                        }
                        hits.push((Rect::new(x, header_y, strip_w, 1), Hit::Header(i)));
                        x += strip_w;
                        continue;
                    }
                    if !window.contains(&i) {
                        continue;
                    }
                    let r = Rect::new(x, body.y, col_w, body.height);
                    // The header: the name, a chip when it's the cursor's,
                    // the count, and the limit in words.
                    if !tabs {
                        let name_style = if i == look.col && focused {
                            if skin.look.plain {
                                crate::base::focus_style()
                            } else {
                                skin.block(skin.glow()).patch(bold())
                            }
                        } else {
                            skin.ink(skin.role(Role::Title)).patch(bold())
                        };
                        let mut hx = x + put(
                            buf,
                            r,
                            x,
                            header_y,
                            &format!(" {} ", c.name),
                            col_w,
                            name_style,
                        );
                        let shown_n = shown(&st, &c.key).len();
                        let count = match (c.limit, query.is_some()) {
                            (_, true) => format!(" {shown_n} of {n}"),
                            (Some(l), false) => format!(" {n}/{l}"),
                            (None, false) => format!(" {n}"),
                        };
                        hx += put(buf, r, hx, header_y, &count, col_w, skin.muted());
                        if let Some((words, role)) = limit_words(n, c.limit) {
                            put(
                                buf,
                                r,
                                hx + 2,
                                header_y,
                                words,
                                r.right().saturating_sub(hx + 2),
                                skin.ink(skin.role(role)).patch(bold()),
                            );
                        }
                        hits.push((Rect::new(x, header_y, col_w, 1), Hit::Header(i)));
                    }
                    let list = shown(&st, &c.key);
                    let fits = usize::from(rows_room / card_h).max(1);
                    let top = if i == look.col {
                        let at = look
                            .card
                            .as_ref()
                            .and_then(|k| list.iter().position(|x| x == k))
                            .unwrap_or(0);
                        look.top.view_of((i, at), at, fits, list.len())
                    } else {
                        0
                    };
                    let mut y = cards_y;
                    for k in list.iter().skip(top).take(fits) {
                        let Some(card) = st.cards.get(k) else {
                            continue;
                        };
                        let cr = Rect::new(x, y, col_w.saturating_sub(1), card_h);
                        let on = i == look.col && look.card.as_ref() == Some(k);
                        draw_card(buf, cr.intersection(body), card, on, focused, &skin, wide);
                        hits.push((cr, Hit::Card(i, k.clone())));
                        y += card_h;
                    }
                    let more = list.len().saturating_sub(top + fits);
                    if more > 0 && y < body.bottom() {
                        put(
                            buf,
                            r,
                            x + 1,
                            y,
                            &format!("+{more} more"),
                            col_w,
                            skin.muted(),
                        );
                    }
                    x += col_w + 1;
                }
                // The bar: the card in words, or the column over its limit.
                let bar_y = inner.bottom() - 1;
                let bar = Rect::new(inner.x, bar_y, inner.width, 1);
                buf.set_style(bar, band(&skin));
                let here = cols.get(look.col);
                let count_here = here.map_or(0, |c| st.in_col(&c.key).len());
                let said = match &look.typing {
                    Some(t) => format!("/ {t}▏"),
                    None => match (here, look.card.as_ref().and_then(|k| st.cards.get(k))) {
                        (Some(c), _) if c.limit.is_some_and(|l| count_here > l) => {
                            format!(
                                "{}  {}/{}  OVER LIMIT",
                                c.name,
                                count_here,
                                c.limit.unwrap_or(0)
                            )
                        }
                        (Some(c), Some(card)) => {
                            let place = st
                                .in_col(&c.key)
                                .iter()
                                .position(|k| *k == card.key)
                                .map_or(0, |n| n + 1);
                            format!(
                                "{}  {}  {}  {place} of {count_here}",
                                card.key, card.title, c.name
                            )
                        }
                        (Some(c), None) => format!("{}  empty", c.name),
                        _ => String::new(),
                    },
                };
                let keys = "hjkl ⏎ c /";
                let kw = width(keys).get();
                let with_keys =
                    skin.bp >= Breakpoint::Md && inner.width > kw + width(&said).get() + 4;
                let room = if with_keys {
                    inner.width.saturating_sub(kw + 4)
                } else {
                    inner.width.saturating_sub(2)
                };
                put_fit(
                    buf,
                    bar,
                    (inner.x + 1, bar_y),
                    &said,
                    room,
                    Shrink::End,
                    band(&skin).patch(skin.text()),
                );
                if with_keys {
                    put(
                        buf,
                        bar,
                        inner.right() - kw - 1,
                        bar_y,
                        keys,
                        kw,
                        band(&skin).patch(skin.muted()),
                    );
                }
                // The card opened, in a panel over the board's right side.
                if look.open
                    && let (Some(card), Some(c)) =
                        (look.card.as_ref().and_then(|k| st.cards.get(k)), here)
                {
                    let below_sm = skin.bp < Breakpoint::Sm;
                    let pw = if below_sm {
                        inner.width
                    } else {
                        (inner.width * 2 / 3).max(40).min(inner.width)
                    };
                    let panel = Rect::new(inner.right() - pw, inner.y, pw, inner.height - 1);
                    over = Some(panel);
                    // What's behind is dimmed.
                    let behind = Rect::new(inner.x, inner.y, inner.width - pw, inner.height - 1);
                    buf.set_style(behind, Style::new().add_modifier(Modifier::DIM));
                    let ground = if skin.look.plain {
                        Style::new()
                    } else {
                        skin.ground(skin.shade())
                    };
                    for yy in panel.top()..panel.bottom() {
                        for xx in panel.left()..panel.right() {
                            if let Some(cell) = buf.cell_mut((xx, yy)) {
                                cell.reset();
                                cell.set_style(ground);
                            }
                        }
                    }
                    let edge = skin.ink(skin.glow()).patch(ground);
                    for yy in panel.top()..panel.bottom() {
                        put(buf, panel, panel.x, yy, "▏", 1, edge);
                    }
                    let tx = panel.x + 2;
                    let tw = panel.width.saturating_sub(4);
                    let mut y = panel.y;
                    put_fit(
                        buf,
                        panel,
                        (tx, y),
                        &card.title.to_uppercase(),
                        tw.saturating_sub(width(&card.key).get() + 2),
                        Shrink::End,
                        ground.patch(skin.ink(skin.glow())).patch(bold()),
                    );
                    put(
                        buf,
                        panel,
                        panel.right().saturating_sub(width(&card.key).get() + 2),
                        y,
                        &card.key,
                        width(&card.key).get(),
                        ground.patch(skin.muted()),
                    );
                    y += 1;
                    let place = st
                        .in_col(&c.key)
                        .iter()
                        .position(|k| *k == card.key)
                        .map_or(0, |n| n + 1);
                    let mut facts =
                        format!("{}  place {place} of {count_here}    {}", c.name, card.who);
                    if !card.due.is_empty() {
                        let _ = write!(facts, "  due {}", card.due);
                    }
                    put_fit(
                        buf,
                        panel,
                        (tx, y),
                        &facts,
                        tw,
                        Shrink::End,
                        ground.patch(skin.text()),
                    );
                    y += 1;
                    let mut lx = tx;
                    for (text, variant) in &card.labels {
                        let chip = format!(" {text} ");
                        let w = width(&chip).get();
                        let style = if skin.look.plain {
                            crate::base::focus_style()
                        } else {
                            skin.block(skin.variant(*variant))
                        };
                        lx += put(buf, panel, lx, y, &chip, w, style) + 1;
                    }
                    y += 2;
                    for line in CellStr::new(&card.description).wrap(tw) {
                        if y + 1 >= panel.bottom() || card.description.is_empty() {
                            break;
                        }
                        put(buf, panel, tx, y, &line, tw, ground.patch(skin.text()));
                        y += 1;
                    }
                    if !card.subtasks.is_empty() && y + 2 < panel.bottom() {
                        y += 1;
                        let done = card.subtasks.iter().filter(|t| t.1).count();
                        put(
                            buf,
                            panel,
                            tx,
                            y,
                            &format!("SUBTASKS  {done}/{}", card.subtasks.len()),
                            tw,
                            ground.patch(skin.ink(skin.role(Role::Title))).patch(bold()),
                        );
                        y += 1;
                        for (text, done) in &card.subtasks {
                            if y + 1 >= panel.bottom() {
                                break;
                            }
                            let (word, role) = if *done {
                                ("done", Role::Ok)
                            } else {
                                ("open", Role::Muted)
                            };
                            put(
                                buf,
                                panel,
                                tx + 2,
                                y,
                                word,
                                4,
                                ground.patch(skin.ink(skin.role(role))),
                            );
                            put_fit(
                                buf,
                                panel,
                                (tx + 9, y),
                                text,
                                tw.saturating_sub(9),
                                Shrink::End,
                                ground.patch(skin.text()),
                            );
                            y += 1;
                        }
                    }
                    put(
                        buf,
                        panel,
                        tx,
                        panel.bottom() - 1,
                        "Esc close   [ ] card",
                        tw,
                        ground.patch(skin.muted()),
                    );
                }
            }
            // What the handlers need.
            let col_keys: Vec<String> = cols.iter().map(|c| c.key.clone()).collect();
            let limits: Vec<Option<usize>> = cols.iter().map(|c| c.limit).collect();
            let names: Vec<String> = cols.iter().map(|c| c.name.clone()).collect();
            let lists: Vec<Vec<String>> = cols.iter().map(|c| shown(&st, &c.key)).collect();
            let contexts: HashMap<String, (String, Option<Value>)> = st
                .cards
                .values()
                .map(|c| (c.key.clone(), (c.column.clone(), c.context.clone())))
                .collect();
            drop(st);
            if look.collapsed.is_none() {
                look.collapsed = Some(collapsed.clone());
            }
            if look != looking.get() {
                looking.set(look.clone());
            }
            let contexts = Rc::new(contexts);
            let broadcast = p.broadcast;
            let send = {
                let contexts = Rc::clone(&contexts);
                move |key: &str| {
                    if let Some(c) = contexts
                        .get(key)
                        .and_then(|(_, c)| c.clone())
                        .and_then(|c| Context::try_from(c).ok())
                    {
                        desktop.broadcast(c);
                    }
                }
            };
            let select = {
                let (contexts, send) = (Rc::clone(&contexts), send.clone());
                move |key: &str| {
                    if let Some((column, context)) = contexts.get(key) {
                        emit.emit_latest(CardSelected {
                            card: key.to_owned(),
                            column: column.clone(),
                            context: context.clone(),
                        });
                    }
                    if broadcast == Broadcast::OnSelect {
                        send(key);
                    }
                }
            };
            let open = move |key: &str| {
                emit.emit(CardOpened {
                    card: key.to_owned(),
                });
                if broadcast != Broadcast::Never {
                    send(key);
                }
            };
            // A move, written to the rows as a source would write it.
            let (fed_m, kept_m) = (Rc::clone(&fed), Rc::clone(&kept));
            let limit_mode = p.limits;
            // `index` is the place among the cards shown in the column, as
            // a search may hide some, and it's made a place among them all.
            let mover = {
                let col_keys = col_keys.clone();
                let names = names.clone();
                let lists = lists.clone();
                move |key: &str, to_col: usize, index: usize| -> bool {
                    let Some(to) = col_keys.get(to_col) else {
                        return false;
                    };
                    let from = contexts.get(key).map(|c| c.0.clone()).unwrap_or_default();
                    let mut st = kept_m.borrow_mut();
                    let moving_in = from != *to;
                    let n = st.in_col(to).len();
                    if moving_in
                        && limit_mode == LimitMode::Block
                        && limits[to_col].is_some_and(|l| n >= l)
                    {
                        emit.emit(ActionDenied {
                            card: key.to_owned(),
                            reason: format!("{} is at its limit", names[to_col]),
                        });
                        return false;
                    }
                    if let Some(list) = st.order.get_mut(&from) {
                        list.retain(|k| k != key);
                    }
                    let list = st.order.entry(to.clone()).or_default();
                    let shown: Vec<&String> = lists
                        .get(to_col)
                        .into_iter()
                        .flatten()
                        .filter(|k| *k != key)
                        .collect();
                    let place = |k: &String| list.iter().position(|o| o == k);
                    let index = match shown.get(index) {
                        Some(before) => place(before),
                        None => shown.last().and_then(|k| place(k)).map(|p| p + 1),
                    }
                    .unwrap_or(list.len())
                    .min(list.len());
                    list.insert(index, key.to_owned());
                    if let Some(card) = st.cards.get_mut(key) {
                        card.column.clone_from(to);
                    }
                    drop(st);
                    if moving_in {
                        let mut fed = fed_m.borrow_mut();
                        let now = fed.stamp();
                        fed.apply(&json!({"upsert": [{"key": key, "column": to}]}), &now);
                        // Read already: the board moved it in place.
                        let _ = fed.model.take_touched();
                    }
                    emit.emit(CardMoved {
                        card: key.to_owned(),
                        from,
                        to: to.clone(),
                        index,
                    });
                    true
                }
            };
            let draggable = p.draggable;
            let tasks = p.tasks.clone();
            let (lists_k, col_keys_k) = (lists.clone(), col_keys.clone());
            let (select_k, open_k) = (select.clone(), open.clone());
            let typing = look.typing.is_some();
            let on_key = move |key: &KeyEvent| {
                let mut look = looking.get();
                if let Some(typed) = look.typing.as_mut() {
                    match key.code {
                        KeyCode::Esc => look.typing = None,
                        KeyCode::Enter => look.query = look.typing.take().filter(|t| !t.is_empty()),
                        KeyCode::Backspace => {
                            typed.pop();
                        }
                        KeyCode::Char(c) if key.mods.is_empty() || key.mods == Mods::SHIFT => {
                            typed.push(c);
                        }
                        _ => return Handled::No,
                    }
                    looking.set(look);
                    return Handled::Yes;
                }
                let list = lists_k.get(look.col).cloned().unwrap_or_default();
                let at = look
                    .card
                    .as_ref()
                    .and_then(|k| list.iter().position(|x| x == k));
                // `$mod+Shift+hjkl` moves the card.
                if m.held(key) && draggable {
                    let dir = match key.code {
                        KeyCode::Char(c) => c.to_ascii_lowercase(),
                        _ => return Handled::No,
                    };
                    let Some(card) = look.card.clone() else {
                        return Handled::No;
                    };
                    let i = at.unwrap_or(0);
                    let moved = match dir {
                        'h' if look.col > 0 => mover(&card, look.col - 1, i).then(|| look.col -= 1),
                        'l' if look.col + 1 < col_keys_k.len() => {
                            mover(&card, look.col + 1, i).then(|| look.col += 1)
                        }
                        'j' if i + 1 < list.len() => mover(&card, look.col, i + 1).then_some(()),
                        'k' if i > 0 => mover(&card, look.col, i - 1).then_some(()),
                        'h' | 'j' | 'k' | 'l' => None,
                        _ => return Handled::No,
                    };
                    if moved.is_some() {
                        look.card = Some(card);
                        look.moves = look.moves.wrapping_add(1);
                    }
                    looking.set(look);
                    return Handled::Yes;
                }
                if !key.mods.is_empty() && key.mods != Mods::SHIFT {
                    return Handled::No;
                }
                let g = key.code == KeyCode::Char('g');
                let mut to_card: Option<String> = None;
                let mut to_col: Option<usize> = None;
                match key.code {
                    KeyCode::Esc if look.open => look.open = false,
                    KeyCode::Esc if look.query.is_some() => look.query = None,
                    KeyCode::Char('[') if look.open => {
                        to_card = at
                            .and_then(|i| i.checked_sub(1))
                            .and_then(|i| list.get(i).cloned());
                    }
                    KeyCode::Char(']') if look.open => {
                        to_card = at.and_then(|i| list.get(i + 1).cloned());
                    }
                    KeyCode::Char('h') | KeyCode::Left => to_col = look.col.checked_sub(1),
                    KeyCode::Char('l') | KeyCode::Right => {
                        to_col = Some(look.col + 1).filter(|c| *c < col_keys_k.len());
                    }
                    KeyCode::Char('j') | KeyCode::Down => {
                        to_card = at.map_or(list.first().cloned(), |i| list.get(i + 1).cloned());
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        to_card = at
                            .and_then(|i| i.checked_sub(1))
                            .and_then(|i| list.get(i).cloned());
                    }
                    KeyCode::Char('g') if look.g => to_card = list.first().cloned(),
                    KeyCode::Char('g') => {}
                    KeyCode::Char('G') => to_card = list.last().cloned(),
                    KeyCode::Char(c @ '1'..='9') => {
                        let n = c as usize - '1' as usize;
                        to_col = Some(n).filter(|n| *n < col_keys_k.len());
                    }
                    KeyCode::Enter => {
                        if let Some(card) = look.card.clone() {
                            look.open = true;
                            open_k(&card);
                        }
                    }
                    KeyCode::Char('c') => {
                        if let Some(col) = col_keys_k.get(look.col) {
                            let list = look.collapsed.get_or_insert_with(Vec::new);
                            let state = !list.contains(col);
                            if state {
                                list.push(col.clone());
                            } else {
                                list.retain(|k| k != col);
                            }
                            emit.emit(ColumnCollapsed {
                                column: col.clone(),
                                state,
                            });
                        }
                    }
                    // A tasks board: stop the task under the cursor, or
                    // take the finished ones off.
                    KeyCode::Char('x') if key.mods.is_empty() && tasks.is_some() => {
                        if let (Some(tasks), Some(id)) =
                            (&tasks, look.card.as_deref().and_then(|k| k.parse().ok()))
                        {
                            tasks.cancel(id);
                        }
                    }
                    KeyCode::Char('X') if tasks.is_some() => {
                        if let Some(tasks) = &tasks {
                            tasks.clear_finished();
                        }
                    }
                    KeyCode::Char('/') => look.typing = Some(String::new()),
                    KeyCode::Char('n' | 'N') if look.query.is_some() => {
                        let fwd = key.code == KeyCode::Char('n');
                        to_card = match (at, fwd) {
                            (Some(i), true) => list.get(i + 1).or(list.first()).cloned(),
                            (Some(i), false) => i
                                .checked_sub(1)
                                .and_then(|i| list.get(i))
                                .or(list.last())
                                .cloned(),
                            (None, _) => list.first().cloned(),
                        };
                    }
                    _ => return Handled::No,
                }
                look.g = g && !look.g;
                if let Some(c) = to_col {
                    look.col = c;
                    look.top.set(0);
                    let list = lists_k.get(c).cloned().unwrap_or_default();
                    let i = at.unwrap_or(0).min(list.len().saturating_sub(1));
                    look.card = list.get(i).cloned();
                    if let Some(k) = &look.card {
                        select_k(k);
                    }
                }
                if let Some(k) = to_card.filter(|k| Some(k) != look.card.as_ref()) {
                    look.card = Some(k.clone());
                    select_k(&k);
                }
                let open = look.open;
                looking.set(look);
                // The card open, its keys never leave it.
                if open { Handled::stay() } else { Handled::Yes }
            };
            let on_mouse = move |mouse: &MouseEvent| {
                let mut look = looking.get();
                match mouse.kind {
                    MouseKind::Down => {
                        let (Some(x), Some(y)) =
                            (mouse.x.checked_sub(area.x), mouse.y.checked_sub(area.y))
                        else {
                            return Handled::No;
                        };
                        if over.is_some_and(|r| r.contains(Position::new(x, y))) {
                            return Handled::Yes;
                        }
                        let Some((_, hit)) =
                            hits.iter().find(|(r, _)| r.contains(Position::new(x, y)))
                        else {
                            return Handled::No;
                        };
                        match hit.clone() {
                            Hit::Card(c, k) => {
                                if look.col == c && look.card.as_ref() == Some(&k) {
                                    look.open = true;
                                    open(&k);
                                } else {
                                    if look.col != c {
                                        // Its column was drawn from the top.
                                        look.top.set(0);
                                    }
                                    look.col = c;
                                    look.card = Some(k.clone());
                                    select(&k);
                                }
                            }
                            // A tab shows its column, it doesn't fold it.
                            Hit::Header(c) if tabs => {
                                if look.col != c {
                                    look.top.set(0);
                                    look.col = c;
                                    look.card = lists.get(c).and_then(|l| l.first().cloned());
                                    if let Some(k) = &look.card {
                                        select(k);
                                    }
                                }
                            }
                            Hit::Header(c) => {
                                if let Some(col) = col_keys.get(c) {
                                    let list = look.collapsed.get_or_insert_with(Vec::new);
                                    let state = !list.contains(col);
                                    if state {
                                        list.push(col.clone());
                                    } else {
                                        list.retain(|k| k != col);
                                    }
                                    emit.emit(ColumnCollapsed {
                                        column: col.clone(),
                                        state,
                                    });
                                }
                            }
                        }
                    }
                    MouseKind::ScrollDown | MouseKind::ScrollUp => {
                        let list = lists.get(look.col).cloned().unwrap_or_default();
                        let at = look
                            .card
                            .as_ref()
                            .and_then(|k| list.iter().position(|x| x == k))
                            .unwrap_or(0);
                        let next = if mouse.kind == MouseKind::ScrollDown {
                            at + 1
                        } else {
                            at.saturating_sub(1)
                        };
                        if let Some(k) = list.get(next).filter(|k| look.card.as_ref() != Some(k)) {
                            look.card = Some(k.clone());
                            select(k);
                        }
                    }
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .typing(typing)
                .on_mouse(on_mouse)
        }
    }
}
