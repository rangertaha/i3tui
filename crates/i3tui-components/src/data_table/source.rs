//! Where a [`DataTable`](super::DataTable)'s rows live: a [`DataSource`]
//! answers a [`Query`] with a [`Page`], and takes the edits made in the
//! table. [`MemorySource`] keeps them in memory, for tests, examples and
//! small sets.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use serde_json::{Map, Value};

use crate::list::Dir;

/// What the table asks for: the rows from `offset`, at most `limit`, in
/// the order and with the filters and search given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    /// The column key to sort by, and which way. `None` is the source's
    /// own order.
    pub sort: Option<(String, Dir)>,
    /// Each `(column key, text)` a row's value must contain, case
    /// ignored.
    pub filters: Vec<(String, String)>,
    /// Text any of the row's values must contain, case ignored. Empty
    /// matches all.
    pub search: String,
    /// The first row wanted, from 0.
    pub offset: usize,
    /// How many rows at most.
    pub limit: usize,
}

impl Query {
    /// The same query with another window: the sort, filters and search
    /// kept.
    #[must_use]
    pub fn window(&self, offset: usize, limit: usize) -> Self {
        Self {
            offset,
            limit,
            ..self.clone()
        }
    }

    /// Whether `other` asks for the same rows in the same order, whatever
    /// the window.
    #[must_use]
    pub fn same_rows(&self, other: &Self) -> bool {
        self.sort == other.sort && self.filters == other.filters && self.search == other.search
    }
}

/// A source's answer: the rows asked for, and how many rows match the
/// query in all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    /// The rows, each a JSON object with the key field in it.
    pub rows: Vec<Value>,
    /// How many rows match, so the table knows where the end is.
    pub total: usize,
}

/// Where a data table's rows live. Each call runs on the table's own
/// thread, so it may block: a request to a service, a database query.
/// An error is a short message the table shows.
pub trait DataSource: Send + Sync + 'static {
    /// The rows `query` asks for.
    ///
    /// # Errors
    ///
    /// Why they can't be had, shown in place of the rows.
    fn query(&self, query: &Query) -> Result<Page, String>;

    /// Sets `changes`, field to new value, on the row keyed `key`, and
    /// gives the row as the source keeps it now.
    ///
    /// # Errors
    ///
    /// Why the change is refused: the cell goes back and shows it.
    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String>;

    /// Adds `row`, and gives it as the source keeps it, key and all.
    ///
    /// # Errors
    ///
    /// Why it can't be added.
    fn insert(&self, row: &Value) -> Result<Value, String>;

    /// Removes the row keyed `key`.
    ///
    /// # Errors
    ///
    /// Why it can't be removed.
    fn delete(&self, key: &str) -> Result<(), String>;

    /// Calls `changed`, from any thread, each time the rows change by
    /// themselves: a feed's new rows, another table's edit. The calls
    /// stop when the [`Watch`] given is dropped. A source whose rows
    /// change only through the table gives `None`, as this does.
    fn watch(&self, changed: Changed) -> Option<Watch> {
        drop(changed);
        None
    }
}

/// What a source calls when its rows changed, from any thread.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// A watch on a source's rows, from [`DataSource::watch`]: the calls
/// stop when it's dropped.
#[must_use = "the calls stop when it's dropped"]
pub struct Watch(Option<Box<dyn FnOnce() + Send>>);

impl Watch {
    /// A watch that runs `stop` when it's dropped.
    pub fn new(stop: impl FnOnce() + Send + 'static) -> Self {
        Self(Some(Box::new(stop)))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            stop();
        }
    }
}

impl fmt::Debug for Watch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Watch")
    }
}

/// Who watches a source, for a source of your own: [`Watchers::add`]
/// in its `watch`, [`Watchers::changed`] after each change.
#[derive(Clone, Default)]
pub struct Watchers(Arc<Mutex<Watching>>);

#[derive(Default)]
struct Watching {
    next: u64,
    all: Vec<(u64, Changed)>,
}

impl Watchers {
    /// No one yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Calls `changed` on each change until the watch is dropped.
    pub fn add(&self, changed: Changed) -> Watch {
        let mut watching = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        watching.next += 1;
        let id = watching.next;
        watching.all.push((id, changed));
        drop(watching);
        let list: Weak<Mutex<Watching>> = Arc::downgrade(&self.0);
        Watch::new(move || {
            if let Some(list) = list.upgrade() {
                let mut watching = list.lock().unwrap_or_else(PoisonError::into_inner);
                watching.all.retain(|(at, _)| *at != id);
            }
        })
    }

    /// Says the rows changed, to each watcher.
    pub fn changed(&self) {
        // Called outside the lock, so a watcher may watch or stop.
        let all: Vec<Changed> = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .all
            .iter()
            .map(|(_, changed)| Arc::clone(changed))
            .collect();
        for changed in all {
            changed();
        }
    }

    /// How many watch.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .all
            .len()
    }

    /// Whether no one watches.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl fmt::Debug for Watchers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Watchers({})", self.len())
    }
}

/// How many orders a source keeps at once: one for each table showing
/// it its own way, the least lately asked for going first.
const ORDERS: usize = 8;

/// Rows kept in memory, sorted, filtered and searched as a service
/// would: for tests, examples, and sets small enough to hold.
#[derive(Debug, Default)]
pub struct MemorySource {
    key: String,
    rows: Mutex<Vec<Value>>,
    next: Mutex<u64>,
    /// The rows the last few queries found, each ordered only as far as
    /// the pages asked for so far. Dropped when the rows change.
    found: Mutex<Vec<Found>>,
    watchers: Watchers,
}

impl MemorySource {
    /// Rows keyed by their `key` field.
    #[must_use]
    pub fn new(rows: impl IntoIterator<Item = Value>) -> Self {
        Self::keyed("key", rows)
    }

    /// Rows keyed by their `key` field: an inserted row without one gets
    /// the next number.
    #[must_use]
    pub fn keyed(key: impl Into<String>, rows: impl IntoIterator<Item = Value>) -> Self {
        let rows: Vec<Value> = rows.into_iter().collect();
        let next = rows.len() as u64 + 1;
        Self {
            key: key.into(),
            rows: Mutex::new(rows),
            next: Mutex::new(next),
            found: Mutex::new(Vec::new()),
            watchers: Watchers::new(),
        }
    }

    /// Forgets the queries' rows, after a change, and tells whoever
    /// watches: another table showing the same rows.
    fn changed(&self) {
        self.found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.watchers.changed();
    }

    fn key_of(&self, row: &Value) -> Option<String> {
        match row.get(&self.key)? {
            Value::String(s) => Some(s.clone()),
            other => Some(other.to_string()),
        }
    }
}

/// A value as text, for filters and search.
pub(super) fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A value as it sorts: numbers as numbers, the rest as text in lower
/// case, worked out once a row rather than once a comparison.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SortKey {
    Number(f64),
    Text(String),
    Missing,
}

impl SortKey {
    fn of(value: Option<&Value>) -> Self {
        match value {
            None | Some(Value::Null) => Self::Missing,
            Some(n @ Value::Number(_)) => {
                Self::Number(i3tui_rows::number_of(n).map_or(0.0, f64::from))
            }
            Some(other) => Self::Text(text(other).to_lowercase()),
        }
    }

    /// How two keys order `dir` way: a missing value last whichever way,
    /// numbers before text.
    fn order(&self, other: &Self, dir: Dir) -> Ordering {
        let way = |o: Ordering| if dir == Dir::Desc { o.reverse() } else { o };
        match (self, other) {
            (Self::Missing, Self::Missing) => Ordering::Equal,
            (Self::Missing, _) => Ordering::Greater,
            (_, Self::Missing) => Ordering::Less,
            (Self::Number(a), Self::Number(b)) => way(a.total_cmp(b)),
            (Self::Text(a), Self::Text(b)) => way(a.cmp(b)),
            (Self::Number(_), Self::Text(_)) => way(Ordering::Less),
            (Self::Text(_), Self::Number(_)) => way(Ordering::Greater),
        }
    }
}

/// Whether `row` passes `query`'s filters and search.
pub(crate) fn matches(row: &Value, query: &Query) -> bool {
    let filtered = query.filters.iter().all(|(key, want)| {
        row.get(key)
            .is_some_and(|v| text(v).to_lowercase().contains(&want.to_lowercase()))
    });
    let search = query.search.to_lowercase();
    let found = search.is_empty()
        || row.as_object().is_some_and(|fields| {
            fields
                .values()
                .any(|v| text(v).to_lowercase().contains(&search))
        });
    filtered && found
}

/// The rows a query found, each its sort key and its place in the
/// source, ordered no further than asked: between two neighbouring
/// `bounds` sit the rows of those ranks, in any order unless the bucket
/// starts in `sorted`. A page then costs a partition or two, about one
/// pass over the rows, not a sort of them all.
#[derive(Debug)]
pub(crate) struct Found {
    query: Query,
    rows: Vec<(SortKey, usize)>,
    bounds: BTreeSet<usize>,
    sorted: BTreeSet<usize>,
}

impl Found {
    fn new(query: Query, rows: Vec<(SortKey, usize)>) -> Self {
        let n = rows.len();
        let mut found = Self {
            query,
            rows,
            bounds: BTreeSet::from([0, n]),
            sorted: BTreeSet::new(),
        };
        if found.query.sort.is_none() {
            // The source's own order is already theirs.
            found.sorted.insert(0);
        }
        found
    }

    /// How row `a` orders before row `b`: by key, then by place, so equal
    /// keys keep the source's order and every run gives the same.
    fn cmp(&self, a: &(SortKey, usize), b: &(SortKey, usize)) -> Ordering {
        let dir = self.query.sort.as_ref().map_or(Dir::Asc, |(_, d)| *d);
        a.0.order(&b.0, dir).then(a.1.cmp(&b.1))
    }

    /// Makes `at` a bound: the bucket it falls in partitioned there.
    fn split(&mut self, at: usize) {
        if self.bounds.contains(&at) {
            return;
        }
        let from = self.bounds.range(..at).next_back().copied().unwrap_or(0);
        if self.sorted.contains(&from) {
            // A sorted bucket split stays sorted both sides.
            self.sorted.insert(at);
        } else {
            let mut bucket = std::mem::take(&mut self.rows);
            let cmp = |a: &(SortKey, usize), b: &(SortKey, usize)| self.cmp(a, b);
            let to = self
                .bounds
                .range(at..)
                .next()
                .copied()
                .unwrap_or(bucket.len());
            bucket[from..to].select_nth_unstable_by(at - from, cmp);
            self.rows = bucket;
        }
        self.bounds.insert(at);
    }

    /// Rows `from..to` in order.
    fn window(&mut self, from: usize, to: usize) -> &[(SortKey, usize)] {
        let n = self.rows.len();
        let (from, to) = (from.min(n), to.min(n));
        if from < to {
            self.split(from);
            self.split(to);
            let starts: Vec<usize> = self.bounds.range(from..to).copied().collect();
            for start in starts {
                if self.sorted.insert(start) {
                    let end = self.bounds.range(start + 1..).next().copied().unwrap_or(n);
                    let mut rows = std::mem::take(&mut self.rows);
                    rows[start..end].sort_unstable_by(|a, b| self.cmp(a, b));
                    self.rows = rows;
                }
            }
        }
        &self.rows[from..to]
    }
}

/// The page of `rows` `query` asks for, from the orders `kept`: the
/// query's own if it's there, made and put first if not.
pub(crate) fn answer(rows: &[Value], kept: &mut Vec<Found>, query: &Query) -> Page {
    let at = kept.iter().position(|f| f.query.same_rows(query));
    let found = if let Some(at) = at {
        kept.remove(at)
    } else {
        let found: Vec<(SortKey, usize)> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| matches(row, query))
            .map(|(i, row)| {
                let key = query
                    .sort
                    .as_ref()
                    .map_or(SortKey::Missing, |(k, _)| SortKey::of(row.get(k)));
                (key, i)
            })
            .collect();
        Found::new(query.window(0, 0), found)
    };
    kept.insert(0, found);
    kept.truncate(ORDERS);
    let Some(found) = kept.first_mut() else {
        return Page::default();
    };
    let total = found.rows.len();
    let end = query.offset.saturating_add(query.limit);
    let page = found
        .window(query.offset, end)
        .iter()
        .filter_map(|(_, i)| rows.get(*i).cloned())
        .collect();
    Page { rows: page, total }
}

impl DataSource for MemorySource {
    fn query(&self, query: &Query) -> Result<Page, String> {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let mut kept = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(answer(&rows, &mut kept, query))
    }

    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let row = rows
            .iter_mut()
            .find(|row| self.key_of(row).as_deref() == Some(key))
            .ok_or_else(|| format!("no row {key}"))?;
        let fields = row.as_object_mut().ok_or("the row isn't an object")?;
        for (field, value) in changes {
            if *field == self.key {
                return Err(format!("{field} is the key, it can't change"));
            }
            fields.insert(field.clone(), value.clone());
        }
        let row = row.clone();
        drop(rows);
        self.changed();
        Ok(row)
    }

    fn insert(&self, row: &Value) -> Result<Value, String> {
        let mut row = row.clone();
        let fields = row.as_object_mut().ok_or("a row is an object")?;
        let mut next = self.next.lock().unwrap_or_else(PoisonError::into_inner);
        if !fields.contains_key(&self.key) {
            fields.insert(self.key.clone(), Value::String(next.to_string()));
        }
        *next += 1;
        drop(next);
        let key = self.key_of(&row).unwrap_or_default();
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        if rows
            .iter()
            .any(|r| self.key_of(r).as_deref() == Some(key.as_str()))
        {
            return Err(format!("there's already a row {key}"));
        }
        rows.push(row.clone());
        drop(rows);
        self.changed();
        Ok(row)
    }

    fn delete(&self, key: &str) -> Result<(), String> {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let before = rows.len();
        rows.retain(|row| self.key_of(row).as_deref() != Some(key));
        let gone = rows.len() < before;
        drop(rows);
        self.changed();
        if gone {
            Ok(())
        } else {
            Err(format!("no row {key}"))
        }
    }

    fn watch(&self, changed: Changed) -> Option<Watch> {
        Some(self.watchers.add(changed))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{DataSource, MemorySource, Query};
    use crate::list::Dir;

    fn people() -> MemorySource {
        MemorySource::new([
            json!({"key": "1", "name": "Ada", "born": 1815}),
            json!({"key": "2", "name": "alan", "born": 1912}),
            json!({"key": "3", "name": "Grace", "born": 1906}),
            json!({"key": "4", "name": "Edsger", "born": null}),
        ])
    }

    fn names(source: &MemorySource, query: &Query) -> Vec<String> {
        let page = source.query(query).unwrap_or_default();
        page.rows
            .iter()
            .map(|r| r["name"].as_str().unwrap_or_default().to_owned())
            .collect()
    }

    #[test]
    fn a_query_sorts_filters_searches_and_pages() {
        let source = people();
        let by_born = Query {
            sort: Some(("born".into(), Dir::Desc)),
            limit: 10,
            ..Query::default()
        };
        // Numbers as numbers, a missing one last whichever way.
        assert_eq!(names(&source, &by_born), ["alan", "Grace", "Ada", "Edsger"]);
        let by_name = Query {
            sort: Some(("name".into(), Dir::Asc)),
            limit: 10,
            ..Query::default()
        };
        assert_eq!(names(&source, &by_name), ["Ada", "alan", "Edsger", "Grace"]);
        let searched = Query {
            search: "A".into(),
            limit: 10,
            ..Query::default()
        };
        assert_eq!(names(&source, &searched), ["Ada", "alan", "Grace"]);
        let filtered = Query {
            filters: vec![("born".into(), "19".into())],
            limit: 10,
            ..Query::default()
        };
        assert_eq!(names(&source, &filtered), ["alan", "Grace"]);
        let page = source.query(&by_name.window(1, 2)).unwrap_or_default();
        assert_eq!(page.total, 4);
        assert_eq!(page.rows.len(), 2);
        assert_eq!(page.rows[0]["name"], "alan");
    }

    #[test]
    fn edits_change_the_rows_and_refuse_what_cant_be() {
        let source = people();
        let changes = json!({"name": "Ada Lovelace"});
        let row = source.update("1", changes.as_object().unwrap_or(&serde_json::Map::new()));
        assert_eq!(row.map(|r| r["name"].clone()), Ok(json!("Ada Lovelace")));
        let key = json!({"key": "9"});
        assert!(
            source
                .update("1", key.as_object().unwrap_or(&serde_json::Map::new()))
                .is_err()
        );
        assert!(source.update("99", &serde_json::Map::new()).is_err());
        let added = source.insert(&json!({"name": "Barbara"}));
        assert_eq!(added.map(|r| r["key"].clone()), Ok(json!("5")));
        assert!(source.insert(&json!({"key": "1"})).is_err());
        assert_eq!(source.delete("2"), Ok(()));
        assert!(source.delete("2").is_err());
        assert_eq!(source.query(&Query::default()).map(|p| p.total), Ok(4));
    }

    #[test]
    fn a_change_is_in_the_next_query_whatever_was_kept() {
        let source = people();
        let by_born = Query {
            sort: Some(("born".into(), Dir::Asc)),
            limit: 10,
            ..Query::default()
        };
        assert_eq!(names(&source, &by_born)[0], "Ada");
        let changes = json!({"born": 2000});
        let _ = source.update("1", changes.as_object().unwrap_or(&serde_json::Map::new()));
        assert_eq!(names(&source, &by_born), ["Grace", "alan", "Ada", "Edsger"]);
        let _ = source.delete("3");
        assert_eq!(names(&source, &by_born), ["alan", "Ada", "Edsger"]);
    }

    proptest::proptest! {
        /// Whatever pages are asked for, in whatever order, each is the
        /// slice a full sort would give: ties by place, missing last.
        #[test]
        fn pages_are_slices_of_the_full_order(
            values in proptest::collection::vec(proptest::option::of(0u8..6), 0..300),
            desc in proptest::bool::ANY,
            windows in proptest::collection::vec((0usize..320, 1usize..40), 1..12),
        ) {
            let rows: Vec<serde_json::Value> = values
                .iter()
                .enumerate()
                .map(|(i, v)| json!({"key": i.to_string(), "v": v}))
                .collect();
            let source = MemorySource::new(rows);
            let dir = if desc { Dir::Desc } else { Dir::Asc };
            // The order a full, stable sort gives.
            let mut full: Vec<usize> = (0..values.len()).collect();
            full.sort_by(|a, b| match (values[*a], values[*b]) {
                (None, None) => std::cmp::Ordering::Equal,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(_), None) => std::cmp::Ordering::Less,
                (Some(x), Some(y)) if desc => y.cmp(&x),
                (Some(x), Some(y)) => x.cmp(&y),
            });
            let sorted = Query { sort: Some(("v".into(), dir)), ..Query::default() };
            for (offset, limit) in windows {
                let page = source.query(&sorted.window(offset, limit)).unwrap_or_default();
                let got: Vec<usize> = page
                    .rows
                    .iter()
                    .filter_map(|r| r["key"].as_str()?.parse().ok())
                    .collect();
                let want: Vec<usize> = full.iter().skip(offset).take(limit).copied().collect();
                proptest::prop_assert_eq!(page.total, values.len());
                proptest::prop_assert_eq!(got, want, "rows {}..{}", offset, offset + limit);
            }
        }
    }
}
