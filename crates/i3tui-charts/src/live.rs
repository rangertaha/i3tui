//! Live data: bars sent from any thread through a [`Live`] handle, and
//! rows read from a feed or a runtime source, laid over the bars the
//! series were given.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use i3tui_components::Ohlc;
use i3tui_components::extend::{number, time};
use i3tui_kernel::{Cx, Stream, StreamSender};
use i3tui_rows::Row;

use crate::pane::Pane;
use crate::series::Series;

/// A change to a series' bars, by its id.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Change {
    /// All its bars, as `Series::set_data`.
    Set(String, Vec<Ohlc>),
    /// One bar, as `Series::update`.
    Update(String, Ohlc),
}

/// Changes waiting for the chart, and its stream once it's drawn.
#[derive(Default)]
struct Hub {
    waiting: Vec<Change>,
    sender: Option<StreamSender<Change>>,
}

/// Sends bars to a chart's series from any thread: give a clone to
/// [`FinanceChart::live`](crate::FinanceChart::live) and keep one to send
/// with. Bars sent before the chart is drawn wait for it.
#[derive(Clone, Default)]
pub struct Live {
    hub: Arc<Mutex<Hub>>,
}

impl fmt::Debug for Live {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Live")
    }
}

impl PartialEq for Live {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.hub, &other.hub)
    }
}

impl Live {
    /// A handle no chart has yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// All the bars of series `id`, in place of those it had.
    pub fn set_data(&self, id: impl Into<String>, bars: impl Into<Vec<Ohlc>>) {
        self.send(Change::Set(id.into(), bars.into()));
    }

    /// One bar of series `id`: in place of its newest when their times
    /// match, else after it. One older than its newest is dropped.
    pub fn update(&self, id: impl Into<String>, bar: Ohlc) {
        self.send(Change::Update(id.into(), bar));
    }

    /// A poisoned lock only means a sender panicked while it held it.
    fn lock(&self) -> MutexGuard<'_, Hub> {
        self.hub.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send(&self, change: Change) {
        let mut hub = self.lock();
        let change = match &hub.sender {
            Some(sender) => match sender.send(change) {
                Ok(()) => return,
                // The chart went: wait for the next one.
                Err(change) => change,
            },
            None => change,
        };
        hub.sender = None;
        hub.waiting.push(change);
    }
}

/// The changes sent to `live` since the chart last drew, oldest first.
/// It's a hook, call it each render, with a handle or without.
pub(crate) fn use_live(cx: &mut Cx, live: Option<&Live>) -> Vec<Change> {
    let (sender, mut changes) = cx.use_stream::<Change>(Stream::new());
    if let Some(live) = live {
        let mut hub = live.lock();
        if hub.sender.is_none() {
            hub.sender = Some(sender);
            let mut waiting = std::mem::take(&mut hub.waiting);
            waiting.append(&mut changes);
            changes = waiting;
        }
    }
    changes
}

/// The series changed by what was sent, by id, kept from frame to frame.
#[derive(Default)]
pub(crate) struct Overlay {
    series: HashMap<String, Series>,
}

impl Overlay {
    /// Applies `changes`, each to its series in `panes`. A change to a
    /// series no pane has is dropped.
    pub(crate) fn apply(&mut self, changes: Vec<Change>, panes: &[Pane]) {
        for change in changes {
            let id = match &change {
                Change::Set(id, _) | Change::Update(id, _) => id.clone(),
            };
            let given = || {
                panes
                    .iter()
                    .flat_map(|pane| &pane.series)
                    .find(|one| one.id() == id)
            };
            let series = match self.series.get_mut(&id) {
                Some(series) => series,
                None => match given() {
                    Some(series) => self.series.entry(id).or_insert_with(|| series.clone()),
                    None => continue,
                },
            };
            match change {
                Change::Set(_, bars) => series.set_data(bars),
                Change::Update(_, bar) => {
                    series.update(bar);
                }
            }
        }
    }

    /// `panes` with each series changed given its changed bars.
    pub(crate) fn lay_over(&self, panes: &[Pane]) -> Vec<Pane> {
        if self.series.is_empty() {
            return panes.to_vec();
        }
        panes
            .iter()
            .map(|pane| Pane {
                series: pane
                    .series
                    .iter()
                    .map(|one| match self.series.get(one.id()) {
                        Some(changed) => one.with_bars(changed.shared_bars()),
                        None => one.clone(),
                    })
                    .collect(),
                ..pane.clone()
            })
            .collect()
    }
}

/// Bars read from fed rows, each with the id of the series it's for:
/// the row's `series`, or none for the first.
pub(crate) type Fed = Rc<Vec<(Option<String>, Ohlc)>>;

/// The bars in `rows`, oldest first: `time`, `open`, `high`, `low` and
/// `close`, a `volume` if they like and a `series` to say whose.
pub(crate) fn fed_bars(rows: &[&Row], zone: i3tui_theme::Zone) -> Vec<(Option<String>, Ohlc)> {
    let mut bars: Vec<(Option<String>, Ohlc)> = rows
        .iter()
        .filter_map(|row| {
            let cell = |name: &str| number(row.cells.get(name));
            let bar = Ohlc::new(
                time(row.cells.get("time"), zone)?,
                cell("open")?.get(),
                cell("high")?.get(),
                cell("low")?.get(),
                cell("close")?.get(),
            );
            let bar = bar.volume(cell("volume").unwrap_or_default().get());
            let id = row.cells.get("series").and_then(serde_json::Value::as_str);
            Some((id.map(str::to_owned), bar))
        })
        .collect();
    bars.sort_by_key(|(_, bar)| bar.time);
    bars
}

/// `panes` with `fed` bars updated into their series, those with no id
/// into the first series.
pub(crate) fn feed_in(panes: &mut [Pane], fed: &[(Option<String>, Ohlc)]) {
    if fed.is_empty() {
        return;
    }
    let first = panes
        .iter()
        .flat_map(|pane| &pane.series)
        .next()
        .map(|one| one.id().to_owned());
    for one in panes.iter_mut().flat_map(|pane| pane.series.iter_mut()) {
        for (id, bar) in fed {
            let theirs = id.as_deref().or(first.as_deref());
            if theirs == Some(one.id()) {
                one.update(*bar);
            }
        }
    }
}
