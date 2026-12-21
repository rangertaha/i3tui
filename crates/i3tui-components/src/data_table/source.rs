//! Where a [`DataTable`](super::DataTable)'s rows live: a [`DataSource`]
//! answers a [`Query`] with a [`Page`], and takes the edits made in the
//! table. [`MemorySource`] keeps them in memory, for tests, examples and
//! small sets.

use std::cmp::Ordering;
use std::sync::{Mutex, PoisonError};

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
}

/// Rows kept in memory, sorted, filtered and searched as a service
/// would: for tests, examples, and sets small enough to hold.
#[derive(Debug, Default)]
pub struct MemorySource {
    key: String,
    rows: Mutex<Vec<Value>>,
    next: Mutex<u64>,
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
        }
    }

    fn key_of(&self, row: &Value) -> Option<String> {
        match row.get(&self.key)? {
            Value::String(s) => Some(s.clone()),
            other => Some(other.to_string()),
        }
    }
}

/// A value as text, for filters and search.
fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// How two values order: numbers as numbers, the rest as text; a missing
/// value last.
fn order(a: Option<&Value>, b: Option<&Value>) -> Ordering {
    match (a, b) {
        (None | Some(Value::Null), None | Some(Value::Null)) => Ordering::Equal,
        (None | Some(Value::Null), _) => Ordering::Greater,
        (_, None | Some(Value::Null)) => Ordering::Less,
        (Some(Value::Number(a)), Some(Value::Number(b))) => a
            .as_f64()
            .unwrap_or_default()
            .total_cmp(&b.as_f64().unwrap_or_default()),
        (Some(a), Some(b)) => text(a).to_lowercase().cmp(&text(b).to_lowercase()),
    }
}

/// Whether a row has no value there.
fn missing(value: Option<&Value>) -> bool {
    matches!(value, None | Some(Value::Null))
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

impl DataSource for MemorySource {
    fn query(&self, query: &Query) -> Result<Page, String> {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let mut found: Vec<&Value> = rows.iter().filter(|row| matches(row, query)).collect();
        if let Some((key, dir)) = &query.sort {
            // Stable, so equal rows keep the source's order.
            found.sort_by(|a, b| {
                let (a, b) = (a.get(key), b.get(key));
                // A row with no value goes last whichever way.
                match (missing(a), missing(b)) {
                    (true, false) => Ordering::Greater,
                    (false, true) => Ordering::Less,
                    _ if *dir == Dir::Desc => order(a, b).reverse(),
                    _ => order(a, b),
                }
            });
        }
        let total = found.len();
        let rows = found
            .into_iter()
            .skip(query.offset)
            .take(query.limit)
            .cloned()
            .collect();
        Ok(Page { rows, total })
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
        Ok(row.clone())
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
        Ok(row)
    }

    fn delete(&self, key: &str) -> Result<(), String> {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let before = rows.len();
        rows.retain(|row| self.key_of(row).as_deref() != Some(key));
        if rows.len() == before {
            Err(format!("no row {key}"))
        } else {
            Ok(())
        }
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
}
