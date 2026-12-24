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

/// The bars sent for one series: all of them once, and those after.
#[derive(Default)]
struct Sent {
    all: Option<Vec<Ohlc>>,
    after: Vec<Ohlc>,
}

/// What was sent, for a chart drawn later or drawn again, and the streams
/// of the charts drawn now.
#[derive(Default)]
struct Hub {
    sent: Vec<(String, Sent)>,
    senders: Vec<StreamSender<Change>>,
}

impl Hub {
    /// Keeps `change` as the series it's for will have it.
    fn keep(&mut self, change: &Change) {
        let (Change::Set(id, _) | Change::Update(id, _)) = change;
        let known = self.sent.iter().position(|(there, _)| there == id);
        let at = known.unwrap_or(self.sent.len());
        if known.is_none() {
            self.sent.push((id.clone(), Sent::default()));
        }
        let sent = &mut self.sent[at].1;
        match change {
            Change::Set(_, bars) => {
                *sent = Sent {
                    all: Some(bars.clone()),
                    after: Vec::new(),
                };
            }
            Change::Update(_, bar) => match sent.after.last_mut() {
                Some(last) if last.time == bar.time => *last = *bar,
                Some(last) if last.time > bar.time => {}
                _ => sent.after.push(*bar),
            },
        }
    }

    /// Every change a chart with none of them needs.
    fn all(&self) -> Vec<Change> {
        let mut all = Vec::new();
        for (id, sent) in &self.sent {
            if let Some(bars) = &sent.all {
                all.push(Change::Set(id.clone(), bars.clone()));
            }
            all.extend(
                sent.after
                    .iter()
                    .map(|bar| Change::Update(id.clone(), *bar)),
            );
        }
        all
    }
}

/// Sends bars to a chart's series from any thread: give a clone to
/// [`FinanceChart::live`](crate::FinanceChart::live) and keep one to send
/// with. A chart drawn later, or drawn again after it was closed, has the
/// bars sent before, and several charts can share one.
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
        self.send(&Change::Set(id.into(), bars.into()));
    }

    /// One bar of series `id`: in place of its newest when their times
    /// match, else after it. One older than its newest is dropped.
    pub fn update(&self, id: impl Into<String>, bar: Ohlc) {
        self.send(&Change::Update(id.into(), bar));
    }

    /// A poisoned lock only means a sender panicked while it held it.
    fn lock(&self) -> MutexGuard<'_, Hub> {
        self.hub.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send(&self, change: &Change) {
        let mut hub = self.lock();
        hub.keep(change);
        // A chart that went is dropped.
        hub.senders
            .retain(|sender| sender.send(change.clone()).is_ok());
    }
}

/// The changes sent to `live` since the chart last drew, oldest first: all
/// of them for a chart new to it. It's a hook, call it each render, with a
/// handle or without.
pub(crate) fn use_live(cx: &mut Cx, live: Option<&Live>) -> Vec<Change> {
    let (sender, changes) = cx.use_stream::<Change>(Stream::new());
    let joined = cx.use_ref(|| None::<Live>);
    if let Some(live) = live
        && joined.borrow().as_ref() != Some(live)
    {
        *joined.borrow_mut() = Some(live.clone());
        let mut hub = live.lock();
        hub.senders.push(sender);
        return hub.all();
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
