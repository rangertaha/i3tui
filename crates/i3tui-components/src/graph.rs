//! Graph: nodes and edges drawn with box lines, laid out in layers, each
//! node's state a word. See docs/components/graph.md.
//!
//! Nodes and edges are rows in `StreamTable`'s change format, fed the way a
//! `StreamTable` is: a node is a row keyed by its id, an edge a row of its own
//! with a `from` and a `to`. The graph's own JSON lines, `{"node": ..}`
//! and `{"edge": [..]}`, are turned into those changes as they're read,
//! so code, a stream and a process all take the one path. The layout is
//! made again only when the graph changes, and a frame draws only what's
//! in the pane.

use std::io::Read;

use futures_core::Stream;
use i3tui_fdc3::Channel;
use i3tui_kernel::{Coalesce, Element, KeyAction, element};
use serde_json::{Map, Value, json};

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::plot::Broadcast;
use crate::rows::{Feed, on_channel};

/// A node's state, always drawn as its word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum State {
    /// It ran and finished.
    Done,
    /// It's running.
    Run,
    /// It ran and failed.
    Error,
    /// It hasn't started.
    #[default]
    Wait,
}

impl State {
    /// The state a source names, by its word or a word pipelines use.
    #[must_use]
    pub fn named(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "done" | "ok" | "success" | "passed" | "finished" => Self::Done,
            "run" | "running" | "busy" | "working" | "started" => Self::Run,
            "error" | "failed" | "fail" | "failure" | "danger" => Self::Error,
            _ => Self::Wait,
        }
    }

    /// Its word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Done => "DONE",
            Self::Run => "RUN",
            Self::Error => "ERROR",
            Self::Wait => "WAIT",
        }
    }

    fn letter(self) -> &'static str {
        &self.word()[..1]
    }
}

/// How big a node is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Zoom {
    /// By the pane's width: the map below `Sm`, words at `Sm`, boxes
    /// from `Md`.
    #[default]
    Auto,
    /// A box with the name, the state and the detail.
    Boxes,
    /// The name and the state on one line.
    Words,
    /// A letter for the state, the whole graph at once.
    Map,
}

/// Which way the layers run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Down in a pane taller than it is wide, else right.
    #[default]
    Auto,
    /// Left to right.
    Right,
    /// Top to bottom.
    Down,
}

/// The cursor moved to a node. One a frame, the latest.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeSelected {
    /// The node's key.
    pub key: String,
    /// Its state.
    pub state: State,
    /// The context it goes out as.
    pub context: Value,
}

impl Coalesce for NodeSelected {}

/// A node was picked, with `Enter` or a second click.
#[derive(Clone, Debug, PartialEq)]
pub struct NodePicked {
    /// The node's key.
    pub key: String,
    /// Its state.
    pub state: State,
    /// The context it goes out as.
    pub context: Value,
}

/// Boxes, words and map switched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoomChanged {
    /// The zoom now.
    pub zoom: Zoom,
}

/// The source changed the graph. At most once a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphChanged {
    /// How many nodes it has.
    pub nodes: usize,
    /// How many edges.
    pub edges: usize,
    /// How many nodes are in each state: done, run, error, wait.
    pub by_state: [usize; 4],
}

impl Coalesce for GraphChanged {}

/// Nodes and edges drawn with box lines.
pub struct Graph {
    nodes: Vec<Value>,
    edges: Vec<Value>,
    props: Props,
    channel: Option<Channel>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    feed: Feed,
    zoom: Zoom,
    direction: Direction,
    title: Option<String>,
    broadcast: Broadcast,
    border: Border,
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

impl Graph {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("left", &["h", "Left"], "the node to the left"),
        KeyAction::new("right", &["l", "Right"], "the node to the right"),
        KeyAction::new("down", &["j", "Down"], "the node below"),
        KeyAction::new("up", &["k", "Up"], "the node above"),
        KeyAction::new("first", &["g g"], "the first node"),
        KeyAction::new("last", &["G"], "the last node"),
        KeyAction::new("pick", &["Enter"], "pick the node"),
        KeyAction::new("zoom-in", &["+"], "bigger boxes"),
        KeyAction::new("zoom-out", &["-"], "smaller boxes"),
        KeyAction::new("zoom", &["z"], "the next zoom"),
        KeyAction::new("running", &["r"], "the next running node"),
        KeyAction::new("pan-left", &["H"], "scroll left"),
        KeyAction::new("pan-right", &["L"], "scroll right"),
        KeyAction::new("pan-up", &["K"], "scroll up").moves(),
        KeyAction::new("pan-down", &["J"], "scroll down").moves(),
        KeyAction::new("search", &["/"], "search the nodes"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("clear", &["Esc"], "clear the search"),
    ];

    /// An empty graph, filled by [`Graph::node`] and [`Graph::edge`] or a
    /// source.
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            props: Props {
                feed: Feed::rows([]),
                zoom: Zoom::Auto,
                direction: Direction::Auto,
                title: None,
                broadcast: Broadcast::OnPick,
                border: Border::Auto,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// Adds a node, named by `key`, shown as `label`.
    #[must_use]
    pub fn node(mut self, key: &str, label: &str, state: State) -> Self {
        self.nodes
            .push(json!({"key": key, "label": label, "state": state.word()}));
        self
    }

    /// Adds a node with a short detail under its state, like `62%`.
    #[must_use]
    pub fn node_with(mut self, key: &str, label: &str, state: State, detail: &str) -> Self {
        self.nodes
            .push(json!({"key": key, "label": label, "state": state.word(), "detail": detail}));
        self
    }

    /// Adds an edge from one node's key to another's.
    #[must_use]
    pub fn edge(mut self, from: &str, to: &str) -> Self {
        self.edges.push(edge_row(from, to));
        self
    }

    /// Nodes and edges from a feed in `StreamTable`'s change format, or the
    /// graph's own lines.
    #[must_use]
    pub fn feed(mut self, feed: Feed) -> Self {
        self.props.feed = feed;
        self
    }

    /// The graph's own JSON lines, one change a line: `{"node": ..}`,
    /// `{"edge": [..]}`, `{"remove": [..]}`, `{"unlink": [..]}`,
    /// `{"status": ..}`, `{"clear": true}`.
    #[must_use]
    pub fn json_lines(self, reader: impl Read + Send + 'static) -> Self {
        self.feed(Feed::json_lines_with(reader, table_change))
    }

    /// The graph's changes from any stream, as `json_lines` reads them.
    #[must_use]
    pub fn stream(self, stream: impl Stream<Item = Value> + Send + 'static) -> Self {
        self.feed(Feed::stream_with(stream, table_change))
    }

    /// How big a node is drawn. By the width by default.
    #[must_use]
    pub fn zoom(mut self, zoom: Zoom) -> Self {
        self.props.zoom = zoom;
        self
    }

    /// Which way the layers run. By the pane's shape by default.
    #[must_use]
    pub fn direction(mut self, direction: Direction) -> Self {
        self.props.direction = direction;
        self
    }

    /// The name in the top line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// The FDC3 channel nodes go out and come in on.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    /// When a node goes out on the channel. On pick by default.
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

impl From<Graph> for Element {
    fn from(graph: Graph) -> Self {
        let Graph {
            nodes,
            edges,
            mut props,
            channel,
            common,
        } = graph;
        if !nodes.is_empty() || !edges.is_empty() {
            props.feed = Feed::rows(nodes.into_iter().chain(edges));
        }
        common.apply(on_channel(element(imp::Graph, props), channel))
    }
}

/// The key of an edge's row. The separator is a control character, so
/// no node's key makes one by chance.
fn edge_key(from: &str, to: &str) -> String {
    format!("\u{1f}edge\u{1f}{from}\u{1f}{to}")
}

fn edge_row(from: &str, to: &str) -> Value {
    json!({"key": edge_key(from, to), "from": from, "to": to})
}

/// A graph line as a `StreamTable` change. A `StreamTable` change goes through as it is.
fn table_change(line: Value) -> Value {
    let Value::Object(object) = line else {
        return line;
    };
    let pair = |v: &Value| -> Option<(String, String)> {
        let list = v.as_array()?;
        Some((
            list.first()?.as_str()?.to_owned(),
            list.get(1)?.as_str()?.to_owned(),
        ))
    };
    if let Some(Value::Object(node)) = object.get("node") {
        let mut row: Map<String, Value> = node.clone();
        if let Some(id) = row.remove("id") {
            row.insert("key".into(), id);
        }
        return json!({"upsert": [row]});
    }
    if let Some((from, to)) = object.get("edge").and_then(pair) {
        return json!({"upsert": [edge_row(&from, &to)]});
    }
    if let Some((from, to)) = object.get("unlink").and_then(pair) {
        return json!({"remove": [edge_key(&from, &to)]});
    }
    if object.get("clear") == Some(&Value::Bool(true)) {
        return json!({"clear": "rows"});
    }
    Value::Object(object)
}

/// `at` moved `by` within `(least, most)`. Already outside after a resize,
/// it only comes back in, so a pan never goes on into nothing and needs as
/// many presses back.
fn pan(at: i32, by: i32, (least, most): (i32, i32)) -> i32 {
    let to = at.saturating_add(by);
    if by > 0 {
        to.min(most.max(at))
    } else {
        to.max(least.min(at))
    }
}

mod imp {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
    use std::rc::Rc;

    use i3tui_fdc3::Context;
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, Stream,
        leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_rows::{Model, Row, Touched};
    use i3tui_theme::Role;
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;
    use serde_json::{Value, json};

    use super::{
        Direction, GraphChanged, NodePicked, NodeSelected, Props, State, Zoom, ZoomChanged, pan,
    };
    use crate::base::{Shrink, Skin, bold, put, put_fit};
    use crate::plot::{Boxed, Broadcast, Painted, use_channel};
    use crate::rows::{Taps, use_feed};
    use i3tui_text::cells::width;

    use std::fmt::Write as _;

    pub(super) struct Graph;

    #[derive(Clone, Debug, PartialEq)]
    struct Node {
        label: String,
        state: State,
        detail: String,
        context: Option<Value>,
    }

    impl Node {
        fn of(row: &Row) -> Self {
            let text = |k: &str| match row.cells.get(k) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Null) | None => String::new(),
                Some(v) => v.to_string(),
            };
            let label = text("label");
            Self {
                label: if label.is_empty() {
                    row.key.clone()
                } else {
                    label
                },
                state: State::named(&text("state")),
                detail: text("detail"),
                context: row.context.clone(),
            }
        }

        fn context(&self, key: &str) -> Value {
            self.context.clone().unwrap_or_else(|| {
                json!({"type": "i3tui.graphNode", "id": {"key": key}, "name": self.label, "state": self.state.word()})
            })
        }
    }

    /// The graph as fed, and what's worked out from it when it changes.
    #[derive(Default)]
    struct Kept {
        nodes: HashMap<String, Node>,
        edges: BTreeSet<(String, String)>,
        /// Each node's layer and place in it, kept so nodes don't swap
        /// places under you as the graph changes.
        layers: Vec<Vec<String>>,
        at: HashMap<String, (usize, usize)>,
        before: HashMap<String, Vec<String>>,
        after: HashMap<String, Vec<String>>,
        /// Counts the times the graph changed.
        version: u64,
        /// Nodes that came after the first snapshot, until you move onto
        /// them.
        new: BTreeSet<String>,
        /// Whether the first rows have come.
        started: bool,
        drawn: Option<Drawn>,
    }

    /// Where every node and line goes for one zoom and direction, in the
    /// screen's own axes, rows first so a frame reads only its rows.
    struct Drawn {
        made_for: (u64, Zoom, bool),
        boxes: BTreeMap<(i32, i32), (String, Rect32)>,
        lines: BTreeMap<(i32, i32), u8>,
        arrows: BTreeMap<(i32, i32), &'static str>,
        size: (i32, i32),
        shape: Shape,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Rect32 {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    }

    /// A node's size and the room between layers, along the layers
    /// (main) and across them (cross).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Shape {
        main: i32,
        cross: i32,
        main_gap: i32,
        cross_gap: i32,
        /// Cells of line before the trunk, and after it before the head.
        out_run: i32,
        in_run: i32,
        arrow: bool,
        /// Where along the cross axis a line leaves and arrives.
        port: i32,
        zoom: Zoom,
        down: bool,
    }

    /// A node's box lines.
    const THIN: [&str; 6] = ["┌", "┐", "└", "┘", "─", "│"];

    const UP: u8 = 1;
    const DOWN: u8 = 2;
    const LEFT: u8 = 4;
    const RIGHT: u8 = 8;

    fn glyph(bits: u8) -> &'static str {
        match bits {
            b if b == LEFT | RIGHT || b == LEFT || b == RIGHT => "─",
            b if b == UP | DOWN || b == UP || b == DOWN => "│",
            b if b == DOWN | RIGHT => "┌",
            b if b == DOWN | LEFT => "┐",
            b if b == UP | RIGHT => "└",
            b if b == UP | LEFT => "┘",
            b if b == UP | DOWN | RIGHT => "├",
            b if b == UP | DOWN | LEFT => "┤",
            b if b == LEFT | RIGHT | DOWN => "┬",
            b if b == LEFT | RIGHT | UP => "┴",
            0 => " ",
            _ => "┼",
        }
    }

    fn schema() -> Value {
        json!({"columns": [{"key": "label"}, {"key": "state"}, {"key": "detail"}, {"key": "from"}, {"key": "to"}]})
    }

    impl Kept {
        fn take(&mut self, model: &mut Model) -> bool {
            let touched = model.take_touched();
            // The nodes there were, when all are read again.
            let mut had = HashMap::new();
            let keys: Vec<String> = match &touched {
                Touched::All => {
                    had = std::mem::take(&mut self.nodes);
                    self.edges.clear();
                    model.resort();
                    (0..model.len())
                        .filter_map(|n| model.sorted_key(n).cloned())
                        .collect()
                }
                Touched::Rows(keys) if keys.is_empty() => return false,
                Touched::Rows(keys) => keys.clone(),
            };
            for key in keys {
                let row = model.get(&key);
                if key.starts_with("\u{1f}edge\u{1f}") {
                    let mut parts = key.split('\u{1f}').skip(2);
                    if let (Some(from), Some(to)) = (parts.next(), parts.next()) {
                        let edge = (from.to_owned(), to.to_owned());
                        if row.is_some() {
                            self.edges.insert(edge);
                        } else {
                            self.edges.remove(&edge);
                        }
                    }
                    continue;
                }
                if let Some(row) = row {
                    if self.started && !self.nodes.contains_key(&key) && !had.contains_key(&key) {
                        self.new.insert(key.clone());
                    }
                    self.nodes.insert(key, Node::of(row));
                } else {
                    self.nodes.remove(&key);
                    self.new.remove(&key);
                }
            }
            let nodes = &self.nodes;
            self.new.retain(|key| nodes.contains_key(key));
            self.started = true;
            self.relayer();
            self.version = self.version.wrapping_add(1);
            true
        }

        /// Each node in a layer after everything it needs, in an order
        /// that keeps lines from crossing and nodes where they were.
        #[allow(clippy::too_many_lines)]
        fn relayer(&mut self) {
            let mut before: HashMap<String, Vec<String>> = HashMap::new();
            let mut after: HashMap<String, Vec<String>> = HashMap::new();
            for (from, to) in &self.edges {
                if self.nodes.contains_key(from) && self.nodes.contains_key(to) && from != to {
                    after.entry(from.clone()).or_default().push(to.clone());
                    before.entry(to.clone()).or_default().push(from.clone());
                }
            }
            // Longest path from the sources. A loop's nodes left over go a
            // layer after what placed them.
            let mut keys: Vec<&String> = self.nodes.keys().collect();
            keys.sort();
            let mut needs: HashMap<&str, usize> = keys
                .iter()
                .map(|k| (k.as_str(), before.get(*k).map_or(0, Vec::len)))
                .collect();
            let mut layer: HashMap<String, usize> = HashMap::new();
            let mut ready: VecDeque<&String> = keys
                .iter()
                .filter(|k| needs[k.as_str()] == 0)
                .copied()
                .collect();
            loop {
                while let Some(k) = ready.pop_front() {
                    // A loop brings its first node round again: it keeps
                    // the layer it got, or the loop would go on for ever.
                    if layer.contains_key(k.as_str()) {
                        continue;
                    }
                    let l = before.get(k).map_or(0, |bs| {
                        bs.iter()
                            .filter_map(|b| layer.get(b))
                            .map(|l| l + 1)
                            .max()
                            .unwrap_or(0)
                    });
                    layer.insert(k.clone(), l);
                    for next in after.get(k).into_iter().flatten() {
                        if let Some(n) = needs.get_mut(next.as_str()) {
                            *n = n.saturating_sub(1);
                            if *n == 0 {
                                ready.push_back(
                                    keys.iter().find(|x| **x == next).copied().unwrap_or(k),
                                );
                            }
                        }
                    }
                }
                let Some(stuck) = keys.iter().find(|k| !layer.contains_key(k.as_str())) else {
                    break;
                };
                if let Some(n) = needs.get_mut(stuck.as_str()) {
                    *n = 0;
                }
                ready.push_back(stuck);
            }
            let most = layer.values().copied().max().map_or(0, |m| m + 1);
            let mut layers: Vec<Vec<String>> = vec![Vec::new(); most];
            for (k, l) in &layer {
                layers[*l].push(k.clone());
            }
            // Where each was, so it stays; a new one by what it needs.
            let was = &self.at;
            let mut placed: HashMap<String, f64> = HashMap::new();
            for (l, nodes) in layers.iter_mut().enumerate() {
                let score = |k: &String, placed: &HashMap<String, f64>| -> f64 {
                    if let Some((wl, wi)) = was.get(k)
                        && *wl == l
                    {
                        #[allow(clippy::cast_precision_loss)]
                        return *wi as f64;
                    }
                    let froms: Vec<f64> = before
                        .get(k)
                        .into_iter()
                        .flatten()
                        .filter_map(|b| placed.get(b).copied())
                        .collect();
                    if froms.is_empty() {
                        f64::MAX / 2.0
                    } else {
                        #[allow(clippy::cast_precision_loss)]
                        let n = froms.len() as f64;
                        froms.iter().sum::<f64>() / n + 0.5
                    }
                };
                let mut scored: Vec<(f64, String)> = nodes
                    .iter()
                    .map(|k| (score(k, &placed), k.clone()))
                    .collect();
                scored.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                *nodes = scored.into_iter().map(|(_, k)| k).collect();
                for (i, k) in nodes.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    placed.insert(k.clone(), i as f64);
                }
            }
            self.at = layers
                .iter()
                .enumerate()
                .flat_map(|(l, ns)| ns.iter().enumerate().map(move |(i, k)| (k.clone(), (l, i))))
                .collect();
            self.layers = layers;
            for list in before.values_mut().chain(after.values_mut()) {
                list.sort_by_key(|k| self.at.get(k).map_or(0, |p| p.1));
            }
            self.before = before;
            self.after = after;
            self.drawn = None;
        }

        fn shape(&self, zoom: Zoom, down: bool) -> Shape {
            let widest = |f: &dyn Fn(&Node) -> i32| self.nodes.values().map(f).max().unwrap_or(4);
            let w = |s: &str| i32::from(width(s).get());
            match (zoom, down) {
                (Zoom::Map, _) => Shape {
                    main: 1,
                    cross: 1,
                    main_gap: 3,
                    cross_gap: 1,
                    out_run: 1,
                    in_run: 1,
                    arrow: false,
                    port: 0,
                    zoom,
                    down,
                },
                (Zoom::Words, false) => Shape {
                    main: widest(&|n| w(&n.label) + 1 + w(n.state.word())) + 2,
                    cross: 1,
                    main_gap: 3,
                    cross_gap: 1,
                    out_run: 0,
                    in_run: 1,
                    arrow: true,
                    port: 0,
                    zoom,
                    down,
                },
                (Zoom::Boxes, false) => Shape {
                    main: widest(&|n| (w(&n.label)).max(w(n.state.word()) + 2 + w(&n.detail))) + 4,
                    cross: 4,
                    main_gap: 5,
                    cross_gap: 1,
                    out_run: 2,
                    in_run: 1,
                    arrow: true,
                    port: 1,
                    zoom,
                    down,
                },
                (_, true) => {
                    let cross = widest(&|n| w(&n.label) + 1 + w(n.state.word())) + 4;
                    Shape {
                        main: 3,
                        cross,
                        main_gap: 3,
                        cross_gap: 2,
                        out_run: 1,
                        in_run: 0,
                        arrow: true,
                        port: cross / 2,
                        zoom,
                        down,
                    }
                }
                (Zoom::Auto, false) => self.shape(Zoom::Boxes, false),
            }
        }

        /// Lays every node and line out for `zoom`, rows first.
        #[allow(clippy::too_many_lines, clippy::many_single_char_names)]
        fn draw_out(&mut self, zoom: Zoom, down: bool) {
            let made_for = (self.version, zoom, down);
            if self.drawn.as_ref().is_some_and(|d| d.made_for == made_for) {
                return;
            }
            let s = self.shape(zoom, down);
            let tallest = self.layers.iter().map(Vec::len).max().unwrap_or(0);
            let stride = s.cross + s.cross_gap;
            let span = |n: usize| i32::try_from(n).unwrap_or(0) * stride - s.cross_gap;
            let full = span(tallest);
            let place = |l: usize, i: usize, n: usize| -> (i32, i32) {
                let main = i32::try_from(l).unwrap_or(0) * (s.main + s.main_gap);
                // Each layer centred across the tallest.
                let cross = (full - span(n)) / 2 + i32::try_from(i).unwrap_or(0) * stride;
                (main, cross)
            };
            // (main, cross) to the screen's (x, y).
            let screen = |main: i32, cross: i32| if down { (cross, main) } else { (main, cross) };
            let mut boxes = BTreeMap::new();
            let mut corner: HashMap<&str, (i32, i32)> = HashMap::new();
            for (l, nodes) in self.layers.iter().enumerate() {
                for (i, k) in nodes.iter().enumerate() {
                    let (main, cross) = place(l, i, nodes.len());
                    corner.insert(k.as_str(), (main, cross));
                    let (x, y) = screen(main, cross);
                    let (w, h) = screen(s.main, s.cross);
                    boxes.insert((y, x), (k.clone(), Rect32 { x, y, w, h }));
                }
            }
            let mut lines: BTreeMap<(i32, i32), u8> = BTreeMap::new();
            let mut arrows = BTreeMap::new();
            // A step along main sets left and right on the screen when
            // the layers run right, up and down when they run down.
            let (fwd, back, cdn, cup) = if down {
                (DOWN, UP, RIGHT, LEFT)
            } else {
                (RIGHT, LEFT, DOWN, UP)
            };
            let mut mark = |main: i32, cross: i32, bits: u8| {
                let (x, y) = screen(main, cross);
                *lines.entry((y, x)).or_insert(0) |= bits;
            };
            for (from, to) in &self.edges {
                let (Some(&(m0, c0)), Some(&(m1, c1))) =
                    (corner.get(from.as_str()), corner.get(to.as_str()))
                else {
                    continue;
                };
                let (y0, y1) = (c0 + s.port, c1 + s.port);
                let start = m0 + s.main;
                let end = m1 - 1;
                if m1 <= m0 {
                    // A back edge, as in a loop: drawn under the nodes,
                    // with its head where it arrives.
                    continue;
                }
                let trunk = start + s.out_run;
                for m in start..trunk {
                    mark(m, y0, fwd | back);
                }
                if y0 == y1 {
                    mark(trunk, y0, fwd | back);
                } else {
                    let (lo, hi) = (y0.min(y1), y0.max(y1));
                    mark(trunk, y0, back | if y1 > y0 { cdn } else { cup });
                    for c in lo + 1..hi {
                        mark(trunk, c, cup | cdn);
                    }
                    mark(trunk, y1, fwd | if y1 > y0 { cup } else { cdn });
                }
                let head = if s.arrow { end } else { end + 1 };
                for m in trunk + 1..head {
                    mark(m, y1, fwd | back);
                }
                if s.arrow {
                    let (x, y) = screen(end, y1);
                    arrows.insert((y, x), if down { "▼" } else { "▶" });
                }
            }
            let (mw, cw) = (
                i32::try_from(self.layers.len()).unwrap_or(0) * (s.main + s.main_gap) - s.main_gap,
                full,
            );
            let (w, h) = screen(mw, cw);
            self.drawn = Some(Drawn {
                made_for,
                boxes,
                lines,
                arrows,
                size: (w.max(0), h.max(0)),
                shape: s,
            });
        }
    }

    /// What the person is doing to it.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Looking {
        cursor: Option<String>,
        zoom: Option<Zoom>,
        /// The pane's top left, in the graph's cells.
        scroll: (i32, i32),
        /// The node the pane last scrolled to, and how it was drawn then,
        /// so `HJKL` can look away.
        followed: Followed,
        typing: Option<String>,
        query: Option<String>,
        g: bool,
    }

    /// What the person chose, a node and a zoom, and how it was drawn when
    /// the pane last scrolled to it: the zoom, the way down and the size.
    type Followed = Option<((String, Option<Zoom>), (Zoom, bool, (u16, u16)))>;

    impl Looking {
        /// Looks from `scroll`, as drawn, before a pan moves on from it.
        fn look_from(&mut self, scroll: (i32, i32), drawn: &Followed) {
            self.scroll = scroll;
            self.followed.clone_from(drawn);
        }
    }

    fn state_style(skin: &Skin, state: State) -> Style {
        let role = match state {
            State::Done => Role::Ok,
            State::Run => Role::Info,
            State::Error => Role::Danger,
            State::Wait => Role::Muted,
        };
        skin.ink(skin.role(role)).patch(bold())
    }

    impl Component for Graph {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Graph::KEYS;

        #[allow(
            clippy::too_many_lines,
            clippy::many_single_char_names,
            clippy::similar_names
        )]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let fed = use_feed(
                cx,
                &p.feed,
                Some(&schema()),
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
            let looking = cx.use_state(Looking::default);
            let mut look = looking.get();
            let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
            let status = {
                let mut fed = fed.borrow_mut();
                let changed = kept.borrow_mut().take(&mut fed.model);
                if changed {
                    let st = kept.borrow();
                    let mut by_state = [0; 4];
                    for n in st.nodes.values() {
                        by_state[match n.state {
                            State::Done => 0,
                            State::Run => 1,
                            State::Error => 2,
                            State::Wait => 3,
                        }] += 1;
                    }
                    emit.emit_latest(GraphChanged {
                        nodes: st.nodes.len(),
                        edges: st.edges.len(),
                        by_state,
                    });
                }
                fed.model.status.clone()
            };
            let mut st = kept.borrow_mut();
            if let Some(key) = heard
                .as_ref()
                .filter(|c| c.is("i3tui.graphNode"))
                .and_then(|c| c.as_json()["id"]["key"].as_str().map(str::to_owned))
                .filter(|k| st.nodes.contains_key(k))
            {
                look.cursor = Some(key);
            }
            let first = st.layers.iter().find_map(|l| l.first().cloned());
            if look
                .cursor
                .as_ref()
                .is_none_or(|k| !st.nodes.contains_key(k))
            {
                look.cursor.clone_from(&first);
            }
            if let Some(k) = &look.cursor {
                st.new.remove(k);
            }
            let zoom = match look.zoom.unwrap_or(p.zoom) {
                Zoom::Auto if skin.bp < Breakpoint::Sm => Zoom::Map,
                Zoom::Auto if skin.bp < Breakpoint::Md => Zoom::Words,
                Zoom::Auto => Zoom::Boxes,
                z => z,
            };
            let down = match p.direction {
                Direction::Right => false,
                Direction::Down => true,
                Direction::Auto => area.height.saturating_mul(2) > area.width && zoom != Zoom::Map,
            };
            st.draw_out(zoom, down);
            let first_zoom = cx.use_ref(|| zoom);
            if *first_zoom.borrow() != zoom {
                *first_zoom.borrow_mut() = zoom;
                emit.emit(ZoomChanged { zoom });
            }

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let inner = boxed.draw(buf, buf.area, focused);
            let view = Rect::new(
                inner.x + 1,
                inner.y,
                inner.width.saturating_sub(2),
                inner.height.saturating_sub(1),
            );
            let Some(drawn) = st.drawn.as_ref() else {
                drop(st);
                return leaf(painted);
            };
            let s = drawn.shape;
            // The cursor's node kept in view, drawn another way too. A
            // resize alone scrolls only what's drawn, so the size it had
            // brings back what it showed.
            let size = (view.width, view.height);
            let following: Followed = look
                .cursor
                .clone()
                .map(|k| ((k, look.zoom), (zoom, down, size)));
            let chosen = |f: &Followed| f.as_ref().map(|(chosen, _)| chosen.clone());
            let moved = chosen(&look.followed) != chosen(&following);
            let mut scroll = look.scroll;
            if let Some((_, r)) = look
                .cursor
                .as_ref()
                .filter(|_| look.followed != following)
                .and_then(|k| drawn.boxes.values().find(|(n, _)| n == k))
            {
                let (vw, vh) = (i32::from(view.width), i32::from(view.height));
                let (sx, sy) = &mut scroll;
                // Its left and top last: they show when it's bigger than
                // the pane.
                if r.x + r.w > *sx + vw {
                    *sx = r.x + r.w - vw + 1;
                }
                if r.x < *sx {
                    *sx = r.x - 1;
                }
                if r.y + r.h > *sy + vh {
                    *sy = r.y + r.h - vh;
                }
                if r.y < *sy {
                    *sy = r.y;
                }
            }
            // Centred when it all fits.
            let (gw, gh) = drawn.size;
            // How far the pane may scroll each way, with the cell of room
            // the cursor's node is kept in view with.
            let span_x = (-1, (gw - i32::from(view.width) + 1).max(-1));
            let span_y = (0, (gh - i32::from(view.height)).max(0));
            scroll.0 = scroll.0.clamp(span_x.0, span_x.1);
            scroll.1 = scroll.1.clamp(span_y.0, span_y.1);
            if moved {
                look.scroll = scroll;
                look.followed.clone_from(&following);
            }
            let off_x = if gw < i32::from(view.width) {
                (i32::from(view.width) - gw) / 2
            } else {
                -scroll.0
            };
            let off_y = if gh < i32::from(view.height) {
                (i32::from(view.height) - gh) / 2
            } else {
                -scroll.1
            };
            let to_screen = |x: i32, y: i32| -> Option<(u16, u16)> {
                let sx = i32::from(view.x) + x + off_x;
                let sy = i32::from(view.y) + y + off_y;
                let inside = sx >= i32::from(view.x)
                    && sy >= i32::from(view.y)
                    && sx < i32::from(view.right())
                    && sy < i32::from(view.bottom());
                inside.then(|| {
                    (
                        u16::try_from(sx).unwrap_or(0),
                        u16::try_from(sy).unwrap_or(0),
                    )
                })
            };
            let (top, bottom) = (-off_y, -off_y + i32::from(view.height));
            let cursor = look.cursor.clone().unwrap_or_default();
            let line_style = skin.ink(skin.theme().blended(skin.role(Role::Unfocused)));
            for (&(y, x), bits) in drawn.lines.range((top, i32::MIN)..(bottom, i32::MIN)) {
                if let Some((sx, sy)) = to_screen(x, y) {
                    put(buf, view, sx, sy, glyph(*bits), 1, line_style);
                }
            }
            for (&(y, x), head) in drawn.arrows.range((top, i32::MIN)..(bottom, i32::MIN)) {
                if let Some((sx, sy)) = to_screen(x, y) {
                    put(buf, view, sx, sy, head, 1, line_style);
                }
            }
            let tallest = if down { s.main } else { s.cross };
            let glow = skin.glow();
            for (_, (key, r)) in drawn
                .boxes
                .range((top - tallest, i32::MIN)..(bottom, i32::MIN))
            {
                let Some(node) = st.nodes.get(key) else {
                    continue;
                };
                let on = *key == cursor;
                let new = st.new.contains(key);
                let name_style = if new {
                    skin.ink(skin.role(Role::New)).patch(bold())
                } else if on {
                    skin.ink(glow).patch(bold())
                } else {
                    skin.text()
                };
                let state = state_style(&skin, node.state);
                match (s.zoom, s.down) {
                    (Zoom::Map, _) => {
                        let Some((sx, sy)) = to_screen(r.x, r.y) else {
                            continue;
                        };
                        let colour = match node.state {
                            State::Done => skin.role(Role::Ok),
                            State::Run => skin.role(Role::Info),
                            State::Error => skin.role(Role::Danger),
                            State::Wait => skin.role(Role::Muted),
                        };
                        let block = if skin.look.plain {
                            Style::new()
                        } else {
                            skin.block(colour)
                        };
                        put(
                            buf,
                            view,
                            sx,
                            sy,
                            node.state.letter(),
                            1,
                            block.patch(bold()),
                        );
                        if on {
                            put(
                                buf,
                                view,
                                sx.saturating_sub(1),
                                sy,
                                "›",
                                1,
                                skin.ink(glow).patch(bold()),
                            );
                            put(buf, view, sx + 1, sy, "‹", 1, skin.ink(glow).patch(bold()));
                        }
                    }
                    (Zoom::Words, false) => {
                        let Some((sx, sy)) = to_screen(r.x, r.y) else {
                            continue;
                        };
                        let room = u16::try_from(r.w).unwrap_or(0);
                        if on {
                            let lit = if skin.look.plain {
                                crate::base::focus_style()
                            } else {
                                skin.cursor()
                            };
                            let wide =
                                width(&node.label).get() + 1 + width(node.state.word()).get() + 2;
                            buf.set_style(
                                Rect::new(sx, sy, wide.min(room), 1).intersection(view),
                                lit,
                            );
                        }
                        let mut x = sx + 1;
                        x += put(buf, view, x, sy, &node.label, room, name_style);
                        put(buf, view, x + 1, sy, node.state.word(), room, state);
                    }
                    _ => {
                        // A box: thin and dim, or glowing for the cursor's.
                        let outline = if on {
                            crate::base::Outline::new(&skin, THIN, skin.ink(glow))
                        } else if node.state == State::Error {
                            crate::base::Outline::new(
                                &skin,
                                THIN,
                                skin.ink(skin.role(Role::Danger)),
                            )
                        } else {
                            crate::base::Outline::container(&skin, THIN, skin.role(Role::Unfocused))
                        };
                        // Clipped to the pane, by drawing into a scratch
                        // the size of the box.
                        let mut cell = Buffer::empty(Rect::new(
                            0,
                            0,
                            u16::try_from(r.w).unwrap_or(0),
                            u16::try_from(r.h).unwrap_or(0),
                        ));
                        let whole = cell.area;
                        outline.draw(&mut i3tui_kernel::Canvas::over(&mut cell, whole));
                        let inside = whole.width.saturating_sub(4);
                        if s.down {
                            let mut x = 2;
                            x += put_fit(
                                &mut cell,
                                whole,
                                (x, 1),
                                &node.label,
                                inside,
                                Shrink::End,
                                name_style,
                            );
                            put(&mut cell, whole, x + 1, 1, node.state.word(), inside, state);
                        } else {
                            put_fit(
                                &mut cell,
                                whole,
                                (2, 1),
                                &node.label,
                                inside,
                                Shrink::End,
                                name_style,
                            );
                            let w = put(&mut cell, whole, 2, 2, node.state.word(), inside, state);
                            if !node.detail.is_empty() {
                                put_fit(
                                    &mut cell,
                                    whole,
                                    (4 + w, 2),
                                    &node.detail,
                                    inside.saturating_sub(w + 2),
                                    Shrink::End,
                                    skin.text(),
                                );
                            }
                        }
                        for yy in 0..whole.height {
                            for xx in 0..whole.width {
                                if let Some((sx, sy)) =
                                    to_screen(r.x + i32::from(xx), r.y + i32::from(yy))
                                {
                                    buf[(sx, sy)] = cell[(xx, yy)].clone();
                                }
                            }
                        }
                    }
                }
            }
            // The bar: the layout's chip, the node in words, the keys.
            let bar_y = inner.bottom().saturating_sub(1);
            if inner.height > 2 {
                let band = if skin.look.plain {
                    Style::new()
                } else {
                    skin.ground(skin.band())
                };
                let r = Rect::new(inner.x, bar_y, inner.width, 1);
                buf.set_style(r, band);
                let chip = if zoom == Zoom::Map { " MAP " } else { " DAG " };
                let chip_style = if skin.look.plain {
                    crate::base::focus_style()
                } else {
                    skin.block(glow).patch(bold())
                };
                let mut x = inner.x + 1 + put(buf, r, inner.x + 1, bar_y, chip, 5, chip_style);
                let said = if let Some(t) = &look.typing {
                    format!("/ {t}▏")
                } else {
                    let mut said = String::new();
                    if let Some(node) = st.nodes.get(&cursor) {
                        said = format!("{}  {}", node.label, node.state.word());
                        let names = |ks: Option<&Vec<String>>| {
                            ks.map(|ks| {
                                ks.iter()
                                    .filter_map(|k| st.nodes.get(k))
                                    .map(|n| n.label.clone())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            })
                            .unwrap_or_default()
                        };
                        let needs = names(st.before.get(&cursor));
                        let blocks = names(st.after.get(&cursor));
                        if skin.bp >= Breakpoint::Md {
                            if !needs.is_empty() {
                                let _ = write!(said, "  needs {needs}");
                            }
                            if !blocks.is_empty() {
                                let _ = write!(said, "  blocks {blocks}");
                            }
                        } else {
                            let place = st
                                .layers
                                .iter()
                                .flatten()
                                .position(|k| *k == cursor)
                                .map_or(0, |n| n + 1);
                            let _ = write!(said, "  {place}/{}", st.nodes.len());
                        }
                    }
                    if let Some(status) = status.as_ref().filter(|s| !s.is_empty()) {
                        said = format!("{status}  {said}");
                    }
                    if !st.new.is_empty() {
                        let names: Vec<&str> = st
                            .new
                            .iter()
                            .filter_map(|k| st.nodes.get(k))
                            .map(|n| n.label.as_str())
                            .collect();
                        let _ = write!(said, "  {} new: {}", names.len(), names.join(", "));
                    }
                    if zoom == Zoom::Map {
                        let _ = write!(said, "  {} nodes", st.nodes.len());
                    }
                    said
                };
                x += 2;
                let keys = "hjkl ⏎ + - r /";
                let kw = width(keys).get();
                let room = r.right().saturating_sub(x + 1);
                let with_keys = skin.bp >= Breakpoint::Md && room > kw + width(&said).get() + 2;
                let text_room = if with_keys { room - kw - 2 } else { room };
                put_fit(
                    buf,
                    r,
                    (x, bar_y),
                    &said,
                    text_room,
                    Shrink::End,
                    band.patch(skin.text()),
                );
                if with_keys {
                    put(
                        buf,
                        r,
                        r.right() - kw - 1,
                        bar_y,
                        keys,
                        kw,
                        band.patch(skin.muted()),
                    );
                }
            }
            // What the handlers need, cut down to keys and places.
            let order: Vec<String> = st.layers.iter().flatten().cloned().collect();
            let at = st.at.clone();
            let layers = st.layers.clone();
            let before = st.before.clone();
            let after = st.after.clone();
            let contexts: HashMap<String, (State, Value, String)> = st
                .nodes
                .iter()
                .map(|(k, n)| (k.clone(), (n.state, n.context(k), n.label.clone())))
                .collect();
            let hit_boxes: Vec<(String, Rect32)> = drawn.boxes.values().cloned().collect();
            drop(st);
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
                        .and_then(|(_, c, _)| Context::try_from(c.clone()).ok())
                    {
                        desktop.broadcast(c);
                    }
                }
            };
            let select = {
                let (contexts, send) = (Rc::clone(&contexts), send.clone());
                move |key: &str| {
                    if let Some((state, context, _)) = contexts.get(key) {
                        emit.emit_latest(NodeSelected {
                            key: key.to_owned(),
                            state: *state,
                            context: context.clone(),
                        });
                    }
                    if broadcast == Broadcast::OnSelect {
                        send(key);
                    }
                }
            };
            let pick = {
                let contexts = Rc::clone(&contexts);
                move |key: &str| {
                    if let Some((state, context, _)) = contexts.get(key) {
                        emit.emit(NodePicked {
                            key: key.to_owned(),
                            state: *state,
                            context: context.clone(),
                        });
                    }
                    if broadcast != Broadcast::Never {
                        send(key);
                    }
                }
            };
            let (select_k, pick_k, contexts_k) =
                (select.clone(), pick.clone(), Rc::clone(&contexts));
            let typing = look.typing.is_some();
            let from_key = following.clone();
            let on_key = move |key: &KeyEvent| {
                let mut look = looking.get();
                let here = look.cursor.clone().unwrap_or_default();
                if let Some(typed) = look.typing.as_mut() {
                    match key.code {
                        KeyCode::Esc => look.typing = None,
                        KeyCode::Enter => {
                            look.query = look.typing.take().filter(|t| !t.is_empty());
                        }
                        KeyCode::Backspace => {
                            typed.pop();
                        }
                        KeyCode::Char(c) if key.mods.is_empty() || key.mods == Mods::SHIFT => {
                            typed.push(c);
                            let q = typed.to_lowercase();
                            if let Some(k) = order.iter().find(|k| {
                                contexts_k
                                    .get(*k)
                                    .is_some_and(|(_, _, l)| l.to_lowercase().contains(&q))
                            }) {
                                look.cursor = Some(k.clone());
                                select_k(k);
                            }
                        }
                        _ => return Handled::No,
                    }
                    looking.set(look);
                    return Handled::Yes;
                }
                if !key.mods.is_empty() && key.mods != Mods::SHIFT {
                    return Handled::No;
                }
                let place = at.get(&here).copied();
                // Along an edge to the nearest node that way, or along the
                // layer, the keys following the screen.
                let nearest = |from: Option<&Vec<String>>| -> Option<String> {
                    let (_, i) = place?;
                    from?
                        .iter()
                        .min_by_key(|k| at.get(*k).map_or(usize::MAX, |p| p.1.abs_diff(i)))
                        .cloned()
                };
                let in_layer = |step: isize| -> Option<String> {
                    let (l, i) = place?;
                    layers.get(l)?.get(i.checked_add_signed(step)?).cloned()
                };
                let (forth, back, next, prev) = if down {
                    ('j', 'k', 'l', 'h')
                } else {
                    ('l', 'h', 'j', 'k')
                };
                let g = key.code == KeyCode::Char('g');
                let mut to: Option<String> = None;
                match key.code {
                    KeyCode::Char(c) if c == forth => to = nearest(after.get(&here)),
                    KeyCode::Char(c) if c == back => to = nearest(before.get(&here)),
                    KeyCode::Char(c) if c == next => to = in_layer(1),
                    KeyCode::Char(c) if c == prev => to = in_layer(-1),
                    KeyCode::Right => {
                        to = if down {
                            in_layer(1)
                        } else {
                            nearest(after.get(&here))
                        }
                    }
                    KeyCode::Left => {
                        to = if down {
                            in_layer(-1)
                        } else {
                            nearest(before.get(&here))
                        }
                    }
                    KeyCode::Down => {
                        to = if down {
                            nearest(after.get(&here))
                        } else {
                            in_layer(1)
                        }
                    }
                    KeyCode::Up => {
                        to = if down {
                            nearest(before.get(&here))
                        } else {
                            in_layer(-1)
                        }
                    }
                    KeyCode::Char('g') if look.g => to = order.first().cloned(),
                    KeyCode::Char('g') => {}
                    KeyCode::Char('G') => to = order.last().cloned(),
                    KeyCode::Enter => {
                        pick_k(&here);
                        return Handled::Yes;
                    }
                    KeyCode::Char('+') => {
                        look.zoom = Some(match zoom {
                            Zoom::Map => Zoom::Words,
                            _ => Zoom::Boxes,
                        });
                    }
                    KeyCode::Char('-') => {
                        look.zoom = Some(match zoom {
                            Zoom::Boxes | Zoom::Auto => Zoom::Words,
                            _ => Zoom::Map,
                        });
                    }
                    KeyCode::Char('z') => {
                        look.zoom = Some(match zoom {
                            Zoom::Boxes | Zoom::Auto => Zoom::Words,
                            Zoom::Words => Zoom::Map,
                            Zoom::Map => Zoom::Boxes,
                        });
                    }
                    KeyCode::Char('r') => {
                        let from = order.iter().position(|k| *k == here).map_or(0, |n| n + 1);
                        to = order
                            .iter()
                            .cycle()
                            .skip(from)
                            .take(order.len())
                            .find(|k| contexts_k.get(*k).is_some_and(|(s, _, _)| *s == State::Run))
                            .cloned();
                    }
                    KeyCode::Char('H') => {
                        look.look_from(scroll, &from_key);
                        look.scroll.0 = pan(scroll.0, -4, span_x);
                    }
                    KeyCode::Char('L') => {
                        look.look_from(scroll, &from_key);
                        look.scroll.0 = pan(scroll.0, 4, span_x);
                    }
                    KeyCode::Char('K') => {
                        look.look_from(scroll, &from_key);
                        look.scroll.1 = pan(scroll.1, -2, span_y);
                    }
                    KeyCode::Char('J') => {
                        look.look_from(scroll, &from_key);
                        look.scroll.1 = pan(scroll.1, 2, span_y);
                    }
                    KeyCode::Char('/') => look.typing = Some(String::new()),
                    KeyCode::Char('n' | 'N') if look.query.is_some() => {
                        let q = look.query.clone().unwrap_or_default().to_lowercase();
                        let found: Vec<&String> = order
                            .iter()
                            .filter(|k| {
                                contexts_k
                                    .get(*k)
                                    .is_some_and(|(_, _, l)| l.to_lowercase().contains(&q))
                            })
                            .collect();
                        let n = found.len();
                        if n > 0 {
                            let i = found.iter().position(|k| **k == here);
                            let fwd = key.code == KeyCode::Char('n');
                            let next = match i {
                                Some(i) if fwd => (i + 1) % n,
                                Some(i) => (i + n - 1) % n,
                                None => 0,
                            };
                            to = Some(found[next].clone());
                        }
                    }
                    KeyCode::Esc if look.query.is_some() => look.query = None,
                    _ => return Handled::No,
                }
                look.g = g && !look.g;
                if let Some(k) = to.filter(|k| *k != here) {
                    look.cursor = Some(k.clone());
                    select_k(&k);
                }
                looking.set(look);
                Handled::Yes
            };
            let on_mouse = move |mouse: &MouseEvent| {
                let mut look = looking.get();
                match mouse.kind {
                    MouseKind::Down => {
                        let x = i32::from(mouse.x) - i32::from(area.x) - i32::from(view.x) - off_x;
                        let y = i32::from(mouse.y) - i32::from(area.y) - i32::from(view.y) - off_y;
                        let Some((k, _)) = hit_boxes.iter().find(|(_, r)| {
                            x >= r.x - i32::from(zoom == Zoom::Map)
                                && x < r.x + r.w + i32::from(zoom == Zoom::Map)
                                && y >= r.y
                                && y < r.y + r.h
                        }) else {
                            return Handled::No;
                        };
                        // A second click on the node you're on picks it.
                        if look.cursor.as_ref() == Some(k) {
                            pick(k);
                        } else {
                            look.cursor = Some(k.clone());
                            select(k);
                        }
                    }
                    MouseKind::ScrollUp | MouseKind::ScrollDown => {
                        let step = if mouse.kind == MouseKind::ScrollUp {
                            -2
                        } else {
                            2
                        };
                        if mouse.mods.contains(Mods::SHIFT) {
                            look.look_from(scroll, &following);
                            look.scroll.0 = pan(scroll.0, step * 2, span_x);
                        } else {
                            look.look_from(scroll, &following);
                            look.scroll.1 = pan(scroll.1, step, span_y);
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
