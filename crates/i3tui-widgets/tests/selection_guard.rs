//! Cursors and tops held by key, under random changes to the items.
//!
//! Each widget below that keeps a cursor into refreshing items is fed
//! rows inserted, removed, reordered and updated around the cursor's
//! row, from a fixed seed, and must keep:
//!
//! - the cursor on its item while the item is there,
//! - the cursor on a neighbour once it's gone (the item now at its
//!   place, or the widget's own rule),
//! - the cursor in sight,
//! - the top line where it was when rows change above it, unless the
//!   cursor would leave the view.
//!
//! Once these were patched widget by widget after each bug. A widget that
//! keeps its cursor as an index again fails here.
use i3tui_tiles::{Chord, Key, Theme};
use i3tui_widgets::candles::CandleChart;
use i3tui_widgets::inspector::Inspector;
use i3tui_widgets::list::ListModel;
use i3tui_widgets::logview::{Level, Log};
use i3tui_widgets::miller::Miller;
use i3tui_widgets::table::Table;
use i3tui_widgets::timeline::{Entry, Source, Timeline};
use i3tui_widgets::tree::{Node, Tree, TreeSource};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;

/// Rows in sight.
const ROWS: usize = 6;

/// Cases per widget, each a run of changes.
const CASES: u64 = 60;

/// Changes per case.
const CHANGES: usize = 40;

/// A xorshift: the same cases every run, and no crate for it.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number below `n` (none for nought).
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        usize::try_from(self.next() % n as u64).unwrap_or(0)
    }

    /// A place near `at` among `len`: within a few rows either side.
    fn near(&mut self, at: usize, len: usize) -> usize {
        let from = at.saturating_sub(3);
        (from + self.below(7)).min(len)
    }
}

/// One change to `items`, aimed at or around the item at `on`: an
/// insert, a removal (often the item itself), a reorder or an update
/// (no change to the keys). New keys count up from `next`.
fn change(rng: &mut Rng, items: &mut Vec<u32>, next: &mut u32, on: usize) {
    match rng.below(9) {
        0 | 1 => {
            // Rows come above the cursor's, as a feed's newest do.
            let at = rng.below(on + 1).min(items.len());
            for _ in 0..=rng.below(3) {
                items.insert(at, *next);
                *next += 1;
            }
        }
        2 => {
            let at = rng.near(on, items.len());
            items.insert(at, *next);
            *next += 1;
        }
        3 if !items.is_empty() => {
            let at = on.min(items.len() - 1);
            items.remove(at);
        }
        4 if !items.is_empty() => {
            let at = rng.below(on + 1).min(items.len() - 1);
            items.remove(at);
        }
        5 if items.len() > 1 => {
            let at = rng.near(on, items.len() - 1);
            items.remove(at);
        }
        6 if items.len() > 1 => {
            let (a, b) = (rng.below(items.len()), rng.near(on, items.len() - 1));
            items.swap(a, b);
        }
        7 if items.len() > 2 => {
            // One from below the cursor's moved above it.
            let from = rng.below(items.len());
            let item = items.remove(from);
            let to = rng.below(on.min(items.len()) + 1);
            items.insert(to, item);
        }
        _ => {}
    }
}

/// A widget under test: its items set, its cursor's item, its top's.
trait Subject {
    /// The items, in the order shown.
    fn set(&mut self, items: &[u32]);
    /// The key of the cursor's item.
    fn on(&mut self) -> Option<u32>;
    /// The cursor moved `by` rows.
    fn step(&mut self, by: isize);
    /// The key of the item drawn first in [`ROWS`] rows, if it says.
    fn top(&mut self, items: &[u32]) -> Option<u32>;
}

/// Runs `make`'s widget through the cases, as [the module](self) says.
fn check<S: Subject>(name: &str, make: impl Fn() -> S) {
    for seed in 0..CASES {
        let mut rng = Rng::new(seed + 1);
        let mut subject = make();
        let mut items: Vec<u32> = (0..20).collect();
        let mut next = 100;
        subject.set(&items);
        subject.step(isize::try_from(rng.below(20)).unwrap_or(0));
        for step in 0..CHANGES {
            let case = format!("{name}, seed {seed}, change {step}");
            let on = subject.on();
            let place = on.and_then(|on| items.iter().position(|item| *item == on));
            let top = subject.top(&items);
            change(&mut rng, &mut items, &mut next, place.unwrap_or(0));
            subject.set(&items);
            let now = subject.on();
            if items.is_empty() {
                continue;
            }
            match on {
                Some(key) if items.contains(&key) => {
                    assert_eq!(now, Some(key), "{case}: the cursor left its item");
                }
                Some(_) => {
                    let near = items[place.unwrap_or(0).min(items.len() - 1)];
                    assert_eq!(now, Some(near), "{case}: not on the item at its place");
                }
                None => {}
            }
            let Some(cursor) = now.and_then(|now| items.iter().position(|item| *item == now))
            else {
                panic!("{case}: the cursor is on no item");
            };
            if let Some(first) = subject.top(&items) {
                let first = items.iter().position(|item| *item == first);
                let Some(first) = first else {
                    panic!("{case}: the top is on no item");
                };
                assert!(
                    (first..first + ROWS).contains(&cursor),
                    "{case}: the cursor out of sight"
                );
                // The old top still there, the cursor in sight from it and
                // no blank rows below: the view did not move.
                let kept = top.and_then(|top| items.iter().position(|item| *item == top));
                if let Some(was) = kept
                    && (was..was + ROWS).contains(&cursor)
                    && was + ROWS <= items.len()
                {
                    assert_eq!(first, was, "{case}: the top jumped");
                }
            }
            if rng.below(3) == 0 {
                let by = isize::try_from(rng.below(9)).unwrap_or(0) - 4;
                subject.step(by);
            }
        }
    }
}

struct ListSubject(ListModel);

impl Subject for ListSubject {
    fn set(&mut self, items: &[u32]) {
        self.0.set_rows(
            items
                .iter()
                .map(|n| (n.to_string(), vec![format!("row {n}")]))
                .collect(),
        );
    }

    fn on(&mut self) -> Option<u32> {
        self.0.selected()?.key.parse().ok()
    }

    fn step(&mut self, by: isize) {
        self.0.step(by);
    }

    fn top(&mut self, items: &[u32]) -> Option<u32> {
        items.get(self.0.keep_in_sight(ROWS)).copied()
    }
}

#[test]
fn a_list_keeps_its_cursor_and_top_on_their_rows() {
    check("list", || ListSubject(ListModel::new(vec!["n".to_owned()])));
}

struct TableSubject(Table);

impl TableSubject {
    fn new() -> Self {
        let mut table = Table::new(Theme::default()).with_status(false);
        let schema = json!({"schema": {"columns": [{"key": "n", "name": "N"}]}});
        assert_eq!(table.apply(&schema, "09:30:00"), Ok(()));
        Self(table)
    }

    fn press(&mut self, key: char) {
        self.0.key(Chord::plain(Key::Char(key)));
    }
}

impl Subject for TableSubject {
    fn set(&mut self, items: &[u32]) {
        let rows: Vec<_> = items
            .iter()
            .map(|n| json!({"key": n.to_string(), "n": format!("r{n}")}))
            .collect();
        assert_eq!(self.0.apply(&json!({ "rows": rows }), "09:30:00"), Ok(()));
        if self.0.cursor().row.is_none() {
            // Off the headings, onto the first row.
            self.press('j');
        }
    }

    fn on(&mut self) -> Option<u32> {
        self.0.row_key()?.parse().ok()
    }

    fn step(&mut self, by: isize) {
        // Never up onto the headings: only rows are tried here.
        let at = self.0.cursor().row.unwrap_or(0);
        let by = by.max(-isize::try_from(at).unwrap_or(0));
        let key = if by < 0 { 'k' } else { 'j' };
        for _ in 0..by.unsigned_abs() {
            self.press(key);
        }
    }

    fn top(&mut self, _items: &[u32]) -> Option<u32> {
        let height = u16::try_from(ROWS + 1).unwrap_or(7);
        let area = Rect::new(0, 0, 20, height);
        let mut buf = Buffer::empty(area);
        self.0.render(area, &mut buf);
        let line: String = (0..20).map(|x| buf[(x, 1)].symbol().to_owned()).collect();
        line.trim().strip_prefix('r')?.trim().parse().ok()
    }
}

#[test]
fn a_table_keeps_its_cursor_and_top_on_their_rows() {
    check("table", TableSubject::new);
}

/// A flat tree whose nodes the test changes, read again as `r` does.
#[derive(Clone, Default)]
struct Nodes(Rc<RefCell<Vec<u32>>>);

impl TreeSource for Nodes {
    fn children(&self, path: &[String]) -> Vec<Node> {
        if !path.is_empty() {
            return Vec::new();
        }
        self.0
            .borrow()
            .iter()
            .map(|n| Node::new(&n.to_string(), &format!("node {n}"), false))
            .collect()
    }
}

struct TreeSubject(Tree<Nodes>, Nodes);

impl Subject for TreeSubject {
    fn set(&mut self, items: &[u32]) {
        *self.1.0.borrow_mut() = items.to_vec();
        self.0.reload();
        let _ = self.0.shown();
    }

    fn on(&mut self) -> Option<u32> {
        self.0.path().first()?.parse().ok()
    }

    fn step(&mut self, by: isize) {
        self.0.step(by);
    }

    fn top(&mut self, _items: &[u32]) -> Option<u32> {
        None
    }
}

#[test]
fn a_tree_keeps_its_cursor_on_its_node_as_nodes_are_read_again() {
    check("tree", || {
        let nodes = Nodes::default();
        TreeSubject(Tree::new(nodes.clone()), nodes)
    });
}

struct MillerSubject(Miller<Nodes>, Nodes);

impl Subject for MillerSubject {
    fn set(&mut self, items: &[u32]) {
        *self.1.0.borrow_mut() = items.to_vec();
        self.0.reload();
    }

    fn on(&mut self) -> Option<u32> {
        self.0.selected().last()?.parse().ok()
    }

    fn step(&mut self, by: isize) {
        self.0.step(by);
    }

    fn top(&mut self, _items: &[u32]) -> Option<u32> {
        None
    }
}

#[test]
fn a_miller_column_keeps_its_cursor_on_its_node_as_nodes_are_read_again() {
    check("miller", || {
        let nodes = Nodes::default();
        MillerSubject(Miller::new(nodes.clone()), nodes)
    });
}

/// A timeline of one source, an entry a day: a card each, in order.
struct TimelineSubject(Timeline);

impl Subject for TimelineSubject {
    fn set(&mut self, items: &[u32]) {
        let entries = items
            .iter()
            .zip(0..)
            .map(|(n, day)| Entry::at(n.to_string(), day * 86_400, vec![format!("e{n}")]))
            .collect();
        self.0.set_sources(vec![Source {
            name: "events".to_owned(),
            columns: vec!["what".to_owned()],
            entries,
        }]);
    }

    fn on(&mut self) -> Option<u32> {
        self.0.selected()?.key.parse().ok()
    }

    fn step(&mut self, by: isize) {
        for _ in 0..by.unsigned_abs() {
            self.0.next_card(by > 0);
        }
    }

    fn top(&mut self, _items: &[u32]) -> Option<u32> {
        None
    }
}

#[test]
fn a_timeline_keeps_its_cursor_on_its_entry_as_its_sources_come_again() {
    check("timeline", || TimelineSubject(Timeline::new()));
}

/// A log fed lines and filtered: the cursor stays on its line while
/// the filter keeps it, else on the nearest kept before; the top too.
#[test]
fn a_log_keeps_its_cursor_and_top_on_their_lines_as_lines_come_and_filters_change() {
    for seed in 0..CASES {
        let mut rng = Rng::new(seed + 1);
        let mut log = Log::new(80);
        for n in 0..40 {
            log.push(
                Level::Info,
                &format!("line {n} {}", ["x", "y"][rng.below(2)]),
            );
        }
        log.step(-isize::try_from(rng.below(30) + 1).unwrap_or(1));
        let number = |log: &Log, at: usize| log.kept_line(at).map(|line| line.number);
        for step in 0..CHANGES {
            let case = format!("log, seed {seed}, change {step}");
            let on = number(&log, log.cursor());
            let first = log.keep_in_sight(ROWS);
            let top = number(&log, first);
            let stepped = rng.below(4) == 1;
            match rng.below(3) {
                _ if stepped => log.step(isize::try_from(rng.below(7)).unwrap_or(0) - 3),
                0 => log.set_filter(["", "x", "y"][rng.below(3)]),
                _ => {
                    for n in 0..rng.below(4) {
                        let word = ["x", "y"][rng.below(2)];
                        log.push(Level::Info, &format!("more {step} {n} {word}"));
                    }
                }
            }
            if log.kept() == 0 || log.following() {
                continue;
            }
            let numbers: Vec<u64> = (0..log.kept()).filter_map(|at| number(&log, at)).collect();
            let now = number(&log, log.cursor());
            if let Some(on) = on.filter(|_| !stepped) {
                let want = if numbers.contains(&on) {
                    Some(on)
                } else {
                    // The nearest kept before it, else the first.
                    numbers
                        .iter()
                        .rev()
                        .find(|n| **n < on)
                        .or(numbers.first())
                        .copied()
                };
                assert_eq!(now, want, "{case}: the cursor's line");
            }
            let cursor = log.cursor();
            let first = log.keep_in_sight(ROWS);
            assert!(
                (first..first + ROWS).contains(&cursor),
                "{case}: out of sight"
            );
            let kept = top.and_then(|top| numbers.iter().position(|n| *n == top));
            if let Some(was) = kept
                && (was..was + ROWS).contains(&cursor)
                && was + ROWS <= numbers.len()
            {
                assert_eq!(first, was, "{case}: the top jumped");
            }
        }
    }
}

/// An inspector's containers opened all at once, one opened and one
/// closed: the cursor stays on its path, the top on its line.
#[test]
fn an_inspector_keeps_its_cursor_and_top_on_their_paths_as_containers_open() {
    let value = json!(
        (0..30)
            .map(|n| json!({"name": format!("item {n}"), "tags": [n, n + 1]}))
            .collect::<Vec<_>>()
    );
    for seed in 0..CASES {
        let mut rng = Rng::new(seed + 1);
        let mut inspector = Inspector::new(value.clone());
        for step in 0..CHANGES / 2 {
            let case = format!("inspector, seed {seed}, change {step}");
            inspector.step(isize::try_from(rng.below(13)).unwrap_or(0) - 6);
            let path = inspector.path();
            let first = inspector.keep_in_sight(ROWS);
            let top = inspector.shown().get(first).map(|line| line.path.clone());
            match rng.below(3) {
                0 => inspector.open_all(),
                1 => {
                    let _ = inspector.open();
                }
                _ => inspector.close_all(),
            }
            let lines = inspector.shown();
            if lines.iter().any(|line| line.path == path) {
                assert_eq!(inspector.path(), path, "{case}: the cursor left its path");
            }
            let cursor = inspector.cursor();
            let now = inspector.keep_in_sight(ROWS);
            assert!((now..now + ROWS).contains(&cursor), "{case}: out of sight");
            let kept = top.and_then(|top| lines.iter().position(|line| line.path == top));
            if let Some(was) = kept
                && (was..was + ROWS).contains(&cursor)
                && was + ROWS <= lines.len()
            {
                assert_eq!(now, was, "{case}: the top jumped");
            }
        }
    }
}

/// Candles sent again, some gone and some new: the crosshair stays on
/// its candle by its time, and follows the newest once it's gone.
#[test]
fn candles_keep_the_crosshair_on_its_candle_by_its_time() {
    let send = |chart: &mut CandleChart, times: &[u32]| {
        let all: Vec<_> = times
            .iter()
            .map(
                |t| json!({"time": format!("t{t:05}"), "open": 1, "high": 2, "low": 0, "close": 1}),
            )
            .collect();
        assert_eq!(chart.apply(&json!({ "candles": all })), Ok(()));
    };
    for seed in 0..CASES {
        let mut rng = Rng::new(seed + 1);
        let mut chart = CandleChart::new(Theme::default());
        let mut times: Vec<u32> = (0..30).map(|t| t * 10).collect();
        send(&mut chart, &times);
        for step in 0..CHANGES {
            let case = format!("candles, seed {seed}, change {step}");
            for _ in 0..rng.below(5) {
                chart.key(Chord::plain(Key::Char(['h', 'l'][rng.below(2)])));
            }
            let on = chart.shown().map(|c| c.time.clone());
            let newest = times.last().map(|t| format!("t{t:05}"));
            let following = on == newest;
            match rng.below(3) {
                0 => {
                    let at = rng.below(times.len());
                    times.remove(at);
                }
                1 => {
                    let new = times.last().map_or(0, |t| t + 10);
                    times.push(new);
                }
                _ => {
                    // One in between, as a late candle is.
                    let at = rng.below(times.len());
                    let time = times[at].saturating_sub(5);
                    if !times.contains(&time) {
                        times.insert(at, time);
                    }
                }
            }
            send(&mut chart, &times);
            let now = chart.shown().map(|c| c.time.clone());
            let newest = times.last().map(|t| format!("t{t:05}"));
            if following {
                continue;
            }
            match on {
                Some(on) if times.iter().any(|t| format!("t{t:05}") == on) => {
                    assert_eq!(now, Some(on), "{case}: the crosshair left its candle");
                }
                _ => assert_eq!(now, newest, "{case}: not following the newest"),
            }
        }
    }
}
