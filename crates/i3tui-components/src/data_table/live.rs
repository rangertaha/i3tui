//! [`LiveSource`]: rows that change by themselves, fed as a List is fed
//! (a schema, then rows, upserts and removes), and shown by as many
//! tables as like, each in its own order. [`LiveSource::of`] shares one
//! per runtime source: its lines are read once, on one thread, however
//! many components show them.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use i3tui_rows::{Model, Row};
use i3tui_runtime::{Runtime, unit_of};
use serde_json::{Map, Value};

use super::source::{Changed, DataSource, Found, Page, Query, Watch, Watchers, answer};

/// How long a shared source goes on reading once no one shows it, so a
/// view closed and opened again finds its rows still there.
pub(crate) const GRACE: Duration = Duration::from_secs(5);

/// How often the reading thread looks up from its lines to see whether
/// it's still wanted.
const LOOK: Duration = Duration::from_millis(100);

/// Rows that change by themselves. Clones share the rows.
pub struct LiveSource {
    live: Arc<Live>,
}

struct Live {
    model: Mutex<Model>,
    /// Bumped on every change, so a query knows its rows are old.
    version: AtomicU64,
    /// The rows as JSON, made again only when a query finds them old,
    /// and the orders tables asked for.
    kept: Mutex<Kept>,
    watchers: Watchers,
    /// How many [`LiveSource`]s show it, for a shared one's thread.
    users: AtomicUsize,
    grace: Mutex<Duration>,
}

#[derive(Default)]
struct Kept {
    version: u64,
    rows: Vec<Value>,
    found: Vec<Found>,
}

/// The shared sources, by runtime and source name.
type Shared = HashMap<(usize, String), Arc<Live>>;

static SHARED: LazyLock<Mutex<Shared>> = LazyLock::new(Mutex::default);

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Live {
    fn new() -> Self {
        Self {
            model: Mutex::new(Model::default()),
            version: AtomicU64::new(1),
            kept: Mutex::default(),
            watchers: Watchers::new(),
            users: AtomicUsize::new(0),
            grace: Mutex::new(GRACE),
        }
    }

    fn apply(&self, message: &Value) -> Result<(), String> {
        let now = i3tui_theme::Zone::default().stamp();
        let done = lock(&self.model).apply(message, &now);
        self.version.fetch_add(1, Ordering::AcqRel);
        self.watchers.changed();
        done
    }
}

impl Default for LiveSource {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveSource {
    /// No rows yet: give it a schema, then rows, with
    /// [`LiveSource::apply`].
    #[must_use]
    pub fn new() -> Self {
        let live = Arc::new(Live::new());
        live.users.fetch_add(1, Ordering::AcqRel);
        Self { live }
    }

    /// The rows of the runtime's source `name`, shared: the first asked
    /// for starts reading its lines on a thread of its own, and every
    /// other gets the same rows. It goes on reading for
    /// [`LiveSource::grace`] after the last is dropped, five seconds unless said.
    #[must_use]
    pub fn of(runtime: &Runtime, name: &str) -> Self {
        let mut shared = lock(&SHARED);
        let key = (runtime.id(), name.to_owned());
        let live = if let Some(live) = shared.get(&key) {
            Arc::clone(live)
        } else {
            let live = Arc::new(Live::new());
            shared.insert(key.clone(), Arc::clone(&live));
            read(runtime, key, Arc::clone(&live));
            live
        };
        // Counted under the lock, so the thread can't stop between.
        live.users.fetch_add(1, Ordering::AcqRel);
        drop(shared);
        Self { live }
    }

    /// How long a shared source goes on reading once no one shows it,
    /// five seconds unless said.
    #[must_use]
    pub fn grace(self, wait: Duration) -> Self {
        *lock(&self.live.grace) = wait;
        self
    }

    /// Takes one message, as a List's source sends it: `{"schema": ...}`,
    /// `{"rows": [...]}`, `{"upsert": [...]}`, `{"remove": [...]}`. Every
    /// table showing the rows hears of it.
    ///
    /// # Errors
    ///
    /// Why the message doesn't read; what read of it is kept.
    pub fn apply(&self, message: &Value) -> Result<(), String> {
        self.live.apply(message)
    }

    /// Keeps at most the last `most` rows, or all of them with `None`.
    pub fn keep_last(&self, most: Option<usize>) {
        lock(&self.live.model).keep_last(most);
        self.live.version.fetch_add(1, Ordering::AcqRel);
        self.live.watchers.changed();
    }

    /// How many rows there are now.
    #[must_use]
    pub fn len(&self) -> usize {
        lock(&self.live.model).len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether `self` and `other` show the same rows.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.live, &other.live)
    }
}

impl Clone for LiveSource {
    fn clone(&self) -> Self {
        self.live.users.fetch_add(1, Ordering::AcqRel);
        Self {
            live: Arc::clone(&self.live),
        }
    }
}

impl Drop for LiveSource {
    fn drop(&mut self) {
        self.live.users.fetch_sub(1, Ordering::AcqRel);
    }
}

impl fmt::Debug for LiveSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveSource")
            .field("rows", &self.len())
            .finish_non_exhaustive()
    }
}

/// A row as JSON: its key under `key`, then its cells.
fn json_of(row: &Row) -> Value {
    let mut fields = Map::new();
    fields.insert("key".to_owned(), Value::String(row.key.clone()));
    for (field, value) in &row.cells {
        fields.insert(field.clone(), value.clone());
    }
    Value::Object(fields)
}

impl DataSource for LiveSource {
    fn query(&self, query: &Query) -> Result<Page, String> {
        let mut kept = lock(&self.live.kept);
        let version = self.live.version.load(Ordering::Acquire);
        if kept.version != version {
            let mut model = lock(&self.live.model);
            let n = model.len();
            kept.rows = model.rows(0, n).into_iter().map(json_of).collect();
            drop(model);
            kept.found.clear();
            kept.version = version;
        }
        let Kept { rows, found, .. } = &mut *kept;
        Ok(answer(rows, found, query))
    }

    fn update(&self, _key: &str, _changes: &Map<String, Value>) -> Result<Value, String> {
        Err("these rows come from a feed and can't be changed here".to_owned())
    }

    fn insert(&self, _row: &Value) -> Result<Value, String> {
        Err("these rows come from a feed and can't be added to here".to_owned())
    }

    fn delete(&self, _key: &str) -> Result<(), String> {
        Err("these rows come from a feed and can't be deleted here".to_owned())
    }

    fn watch(&self, changed: Changed) -> Option<Watch> {
        Some(self.live.watchers.add(changed))
    }
}

/// Reads the runtime's source `key.1` into `live` on a thread of its
/// own, until no one has shown it for its grace.
fn read(runtime: &Runtime, key: (usize, String), live: Arc<Live>) {
    let lines = runtime.source(&key.1).subscribe();
    // The units panel says who uses each unit: these shared rows do.
    let unit = unit_of(&key.1).to_owned();
    let user = format!("{} (shared rows)", key.1);
    runtime.register_user(&unit, &user);
    let runtime = runtime.clone();
    std::thread::spawn(move || {
        let mut idle: Option<Instant> = None;
        loop {
            if let Some(item) = lines.recv_timeout(LOOK) {
                // A line that doesn't read is skipped, as a List skips it.
                if let Some(Ok(message)) = lines.read(item) {
                    let _ = live.apply(&message);
                }
                continue;
            }
            if live.users.load(Ordering::Acquire) > 0 {
                idle = None;
                continue;
            }
            let since = *idle.get_or_insert_with(Instant::now);
            if since.elapsed() < *lock(&live.grace) {
                continue;
            }
            let mut shared = lock(&SHARED);
            // Asked for again meanwhile: go on.
            if live.users.load(Ordering::Acquire) > 0 {
                idle = None;
                continue;
            }
            if shared.get(&key).is_some_and(|it| Arc::ptr_eq(it, &live)) {
                shared.remove(&key);
            }
            drop(shared);
            runtime.unregister_user(&unit, &user);
            return;
        }
    });
}
