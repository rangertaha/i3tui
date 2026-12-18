//! [`Source`]s and their [`Feed`]s: where a pane's rows come from, read
//! in the background and kept as they change.
//!
//! A source reads what there is ([`Source::read`]) and, where it can,
//! follows what changes ([`Source::follow`]): a stream of [`Change`]s. A
//! [`Feed`] runs one on tokio, paced as its pane is seen ([`Pace`]): it
//! reads, then follows; a source that cannot follow is read again at its
//! pane's pace, each read merged into the rows held as the changes it
//! comes to ([`Rows::merge`]), so a view changes in place either way. A
//! view takes what was applied since it last looked
//! ([`Feed::take_applied`]). Given a [`Waker`] ([`Feed::wakes`]), a feed
//! wakes the application's loop each time what it holds changes.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;

use crate::cell::{Change, Record};
use crate::pace::{Pace, Seen};
use crate::store::{Applied, Rows};
use crate::waker::Waker;

/// Why a source gave nothing, in words for the pane to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure(pub String);

/// Changes as a source follows them.
#[async_trait]
pub trait Changes: Send {
    /// The next change, waiting for one; `None` once it is over.
    async fn next(&mut self) -> Option<Result<Change, Failure>>;
}

/// Where rows come from.
#[async_trait]
pub trait Source: Send + Sync + 'static {
    /// Every row there is now.
    async fn read(&self) -> Result<Vec<Record>, Failure>;

    /// The changes from now on, when it can tell them; none by default:
    /// its feed reads it again at its pane's pace.
    async fn follow(&self) -> Option<Box<dyn Changes>> {
        None
    }
}

/// Where a feed stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Status {
    /// Its first read is on its way.
    #[default]
    Loading,
    /// It has read, and follows or reads again.
    Live,
    /// Its last read failed, in the source's words; the rows held stay.
    Failed(String),
}

/// How often a feed reads a source that cannot follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Every {
    /// With its pane focused.
    pub focused: Duration,
    /// With its pane shown, not focused.
    pub shown: Duration,
    /// After a failure.
    pub failed: Duration,
}

impl Default for Every {
    fn default() -> Self {
        Self {
            focused: Duration::from_secs(5),
            shown: Duration::from_secs(15),
            failed: Duration::from_secs(10),
        }
    }
}

/// What a feed holds, shared with its task.
#[derive(Debug, Default)]
struct Held {
    rows: Rows,
    status: Status,
    /// What changed since a view last took it.
    applied: Vec<Applied>,
    /// More changed than [`Held::MOST_APPLIED`] since then: `applied` is
    /// one [`Applied::Reset`], all the rows new.
    overflowed: bool,
}

impl Held {
    /// The most changes kept for a view that has not looked (a pane on
    /// another tab): past it they are one [`Applied::Reset`].
    const MOST_APPLIED: usize = 1024;

    /// Keeps what `applied` did for the view, none of what did nothing:
    /// whether any did something.
    fn note(&mut self, applied: impl IntoIterator<Item = Applied>) -> bool {
        let mut any = false;
        for applied in applied {
            if applied == Applied::Nothing {
                continue;
            }
            any = true;
            if !self.overflowed {
                self.applied.push(applied);
            }
        }
        if self.applied.len() > Self::MOST_APPLIED {
            self.applied = vec![Applied::Reset];
            self.overflowed = true;
        }
        any
    }

    /// Sets the status: whether it is another.
    fn set_status(&mut self, status: Status) -> bool {
        let other = self.status != status;
        self.status = status;
        other
    }
}

/// A source read in the background, its rows kept.
pub struct Feed {
    held: Arc<Mutex<Held>>,
    pace: Arc<Pace>,
    /// Woken when what it holds changes: set to wake the loop by
    /// [`Feed::wakes`].
    waker: Waker,
    task: tokio::task::JoinHandle<()>,
}

impl std::fmt::Debug for Feed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Feed").finish_non_exhaustive()
    }
}

impl Feed {
    /// Starts reading `source` on `runtime`, at `every`'s pace.
    #[must_use]
    pub fn start(source: Arc<dyn Source>, runtime: &tokio::runtime::Handle, every: Every) -> Self {
        let held = Arc::new(Mutex::new(Held::default()));
        let pace = Arc::new(Pace::new());
        let waker = Waker::default();
        let feed = Fed {
            held: Arc::clone(&held),
            pace: Arc::clone(&pace),
            waker: waker.clone(),
        };
        let task = runtime.spawn(run(source, feed, every));
        Self {
            held,
            pace,
            waker,
            task,
        }
    }

    /// Wakes `waker` each time what it holds changes (rows, its status),
    /// so the loop draws it then rather than at its next look. A change
    /// before this is called is drawn by the loop's first draw.
    pub fn wakes(&self, waker: &Waker) {
        let waker = waker.clone();
        self.waker.set(move || waker.wake());
    }

    /// Its pane was drawn, with the focus or not.
    pub fn seen(&self, focused: bool) {
        self.pace.seen(focused);
    }

    /// Reads (or follows) again now.
    pub fn refresh(&self) {
        self.pace.wake();
    }

    /// Its rows, as held now.
    #[must_use]
    pub fn rows(&self) -> RowsGuard<'_> {
        RowsGuard(lock(&self.held))
    }

    /// Where it stands.
    #[must_use]
    pub fn status(&self) -> Status {
        lock(&self.held).status.clone()
    }

    /// What changed since this was last asked, oldest first.
    #[must_use]
    pub fn take_applied(&self) -> Vec<Applied> {
        let mut held = lock(&self.held);
        held.overflowed = false;
        std::mem::take(&mut held.applied)
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// A feed's rows, borrowed while held.
pub struct RowsGuard<'a>(MutexGuard<'a, Held>);

impl std::ops::Deref for RowsGuard<'_> {
    type Target = Rows;
    fn deref(&self) -> &Rows {
        &self.0.rows
    }
}

fn lock(held: &Mutex<Held>) -> MutexGuard<'_, Held> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a feed's task shares with the feed.
struct Fed {
    held: Arc<Mutex<Held>>,
    pace: Arc<Pace>,
    waker: Waker,
}

impl Fed {
    /// Changes what is held by `change`: when it says it changed
    /// something, the loop is woken, the lock let go first.
    fn change(&self, change: impl FnOnce(&mut Held) -> bool) {
        let changed = change(&mut lock(&self.held));
        if changed {
            self.waker.wake();
        }
    }
}

/// The feed's task: read, then follow, or read again at the pace.
async fn run(source: Arc<dyn Source>, fed: Fed, every: Every) {
    let pace = &fed.pace;
    loop {
        // A source that panics fails as one that said so: its feed goes
        // on, at the failed pace, rather than loading for ever.
        let failed = match Caught(Box::pin(round(&*source, &fed, every))).await {
            Ok(Some(failed)) => failed,
            Ok(None) => continue,
            Err(said) => {
                fed.change(|held| held.set_status(Status::Failed(said)));
                true
            }
        };
        // Not drawn, it waits to be, failed or not: a feed works not at
        // all while no one sees it.
        let wait = match pace.take() {
            Seen::Unseen => None,
            _ if failed => Some(every.failed),
            Seen::Shown => Some(every.shown),
            Seen::Focused => Some(every.focused),
        };
        match wait {
            Some(wait) => {
                pace.wait(wait).await;
            }
            None => pace.park().await,
        }
    }
}

/// One read, then the changes followed after it: whether the read
/// failed, or none when a wake asks to read again now.
async fn round(source: &dyn Source, fed: &Fed, every: Every) -> Option<bool> {
    // Followed before it is read: a change made while it is read comes
    // after the read, never lost between the two (one the read already
    // holds, applied again, changes nothing).
    let changes = source.follow().await;
    let read = source.read().await;
    let failed = read.is_err();
    fed.change(|held| match read {
        Ok(records) => {
            let applied = held.rows.merge(records);
            held.note(applied) | held.set_status(Status::Live)
        }
        Err(Failure(said)) => held.set_status(Status::Failed(said)),
    });
    // Woken while following, it reads again now; its changes over (a
    // stream closed or never opened), it waits at the pace, as a read
    // that follows nothing does.
    if !failed
        && let Some(mut changes) = changes
        && follow(&mut *changes, fed, every.failed).await
    {
        return None;
    }
    Some(failed)
}

/// A future whose panic is caught: what it panicked with, as words.
struct Caught<F>(std::pin::Pin<Box<F>>);

impl<F: Future> Future for Caught<F> {
    type Output = Result<F::Output, String>;

    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let inner = self.0.as_mut();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| inner.poll(cx))) {
            Ok(std::task::Poll::Ready(done)) => std::task::Poll::Ready(Ok(done)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(panic) => {
                let said = panic
                    .downcast_ref::<&str>()
                    .map(|said| (*said).to_owned())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                std::task::Poll::Ready(Err(format!("the source panicked: {said}")))
            }
        }
    }
}

/// Applies `changes` as they come, until they are over (false) or a wake
/// asks to read again (true). A change after a failure is live again. A
/// failure right after another waits `failed` before it asks again: a
/// stream whose connection is gone may fail at once each time it is
/// asked, and would hold its thread for ever.
async fn follow(changes: &mut dyn Changes, fed: &Fed, failed: Duration) -> bool {
    let pace = &fed.pace;
    let mut failing = false;
    loop {
        if failing && pace.wait(failed).await {
            return true;
        }
        tokio::select! {
            change = changes.next() => match change {
                Some(Ok(change)) => {
                    fed.change(|held| {
                        let applied = held.rows.apply(change);
                        held.note([applied]) | held.set_status(Status::Live)
                    });
                    failing = false;
                }
                Some(Err(Failure(said))) => fed.change(|held| {
                    failing = matches!(held.status, Status::Failed(_));
                    held.set_status(Status::Failed(said))
                }),
                None => return false,
            },
            () = pace.woken() => return true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell::Cell;

    fn row(id: &str, name: &str) -> Record {
        Record::new(id, vec![Cell::text(name)])
    }

    /// A source answering what it is given, one answer a read.
    struct Answers(Mutex<Vec<Result<Vec<Record>, Failure>>>);

    #[async_trait]
    impl Source for Answers {
        async fn read(&self) -> Result<Vec<Record>, Failure> {
            let mut answers = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if answers.len() > 1 {
                answers.remove(0)
            } else {
                answers[0].clone()
            }
        }
    }

    /// A source that follows: it reads one row, then sends what a test
    /// pushes.
    struct Following(Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<Change>>>);

    struct Received(tokio::sync::mpsc::UnboundedReceiver<Change>);

    #[async_trait]
    impl Changes for Received {
        async fn next(&mut self) -> Option<Result<Change, Failure>> {
            self.0.recv().await.map(Ok)
        }
    }

    #[async_trait]
    impl Source for Following {
        async fn read(&self) -> Result<Vec<Record>, Failure> {
            Ok(vec![row("a", "A")])
        }
        async fn follow(&self) -> Option<Box<dyn Changes>> {
            let receiver = self
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()?;
            Some(Box::new(Received(receiver)))
        }
    }

    fn runtime() -> tokio::runtime::Runtime {
        match tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(err) => panic!("{err}"),
        }
    }

    /// Waits until `ready` holds of `feed`, for up to five seconds.
    fn until(feed: &Feed, ready: impl Fn(&Feed) -> bool) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !ready(feed) {
            assert!(
                std::time::Instant::now() < deadline,
                "never: {:?}",
                feed.status()
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_source_read_again_is_merged_as_the_changes_it_comes_to() {
        let runtime = runtime();
        let quick = Every {
            focused: Duration::from_millis(5),
            shown: Duration::from_millis(5),
            failed: Duration::from_millis(5),
        };
        let source = Arc::new(Answers(Mutex::new(vec![
            Ok(vec![row("a", "A"), row("b", "B")]),
            Ok(vec![row("b", "B2"), row("c", "C")]),
        ])));
        let feed = Feed::start(source, runtime.handle(), quick);
        until(&feed, |feed| {
            feed.rows().len() == 2 && feed.rows().get("c").is_some()
        });
        let applied = feed.take_applied();
        assert_eq!(applied[0], Applied::Reset, "the first read");
        // Then: a gone, b changed, c new.
        assert!(applied.contains(&Applied::Deleted(0)), "{applied:?}");
        assert!(
            applied.iter().any(|a| matches!(a, Applied::Updated(_))),
            "{applied:?}"
        );
        assert!(
            applied.iter().any(|a| matches!(a, Applied::Inserted(_))),
            "{applied:?}"
        );
        assert_eq!(feed.status(), Status::Live);
    }

    #[test]
    fn a_failure_is_said_and_the_rows_held_stay() {
        let runtime = runtime();
        let source = Arc::new(Answers(Mutex::new(vec![
            Ok(vec![row("a", "A")]),
            Err(Failure("the service could not be reached".to_owned())),
        ])));
        let quick = Every {
            focused: Duration::from_millis(5),
            ..Every::default()
        };
        let feed = Feed::start(source, runtime.handle(), quick);
        until(&feed, |feed| matches!(feed.status(), Status::Failed(_)));
        assert_eq!(feed.rows().len(), 1, "kept");
    }

    #[test]
    fn a_following_source_s_changes_are_applied_as_they_come() {
        let runtime = runtime();
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        let feed = Feed::start(
            Arc::new(Following(Mutex::new(Some(receiver)))),
            runtime.handle(),
            Every::default(),
        );
        until(&feed, |feed| feed.rows().len() == 1);
        let _ = sender.send(Change::Upsert(row("b", "B")));
        until(&feed, |feed| feed.rows().len() == 2);
        let _ = sender.send(Change::Delete("a".into()));
        until(&feed, |feed| feed.rows().get("a").is_none());
        assert_eq!(
            feed.take_applied(),
            [Applied::Reset, Applied::Inserted(1), Applied::Deleted(0)]
        );
    }

    /// A source told of its changes as a service tells its subscribers:
    /// only those subscribed when the change is made hear it. One is
    /// made while it is read.
    struct Broadcasting(tokio::sync::broadcast::Sender<Change>);

    struct Heard(tokio::sync::broadcast::Receiver<Change>);

    #[async_trait]
    impl Changes for Heard {
        async fn next(&mut self) -> Option<Result<Change, Failure>> {
            self.0.recv().await.ok().map(Ok)
        }
    }

    #[async_trait]
    impl Source for Broadcasting {
        async fn read(&self) -> Result<Vec<Record>, Failure> {
            // Made after the read's snapshot, before it answers.
            let _ = self.0.send(Change::Upsert(row("b", "B")));
            Ok(vec![row("a", "A")])
        }
        async fn follow(&self) -> Option<Box<dyn Changes>> {
            Some(Box::new(Heard(self.0.subscribe())))
        }
    }

    #[test]
    fn a_change_made_while_it_is_read_is_never_lost() {
        let runtime = runtime();
        let (sender, _) = tokio::sync::broadcast::channel(16);
        let feed = Feed::start(
            Arc::new(Broadcasting(sender)),
            runtime.handle(),
            Every::default(),
        );
        until(&feed, |feed| feed.rows().get("b").is_some());
        assert!(feed.rows().get("a").is_some());
    }

    /// A source whose changes end at once (a stream that closed), and
    /// that counts its reads.
    struct Closing(std::sync::atomic::AtomicUsize);

    struct Ended;

    #[async_trait]
    impl Changes for Ended {
        async fn next(&mut self) -> Option<Result<Change, Failure>> {
            None
        }
    }

    #[async_trait]
    impl Source for Closing {
        async fn read(&self) -> Result<Vec<Record>, Failure> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(vec![row("a", "A")])
        }
        async fn follow(&self) -> Option<Box<dyn Changes>> {
            Some(Box::new(Ended))
        }
    }

    #[test]
    fn changes_that_end_wait_at_the_pace_before_it_reads_again() {
        let runtime = runtime();
        let source = Arc::new(Closing(std::sync::atomic::AtomicUsize::new(0)));
        // Never seen: read once, then parked until seen.
        let feed = Feed::start(source.clone(), runtime.handle(), Every::default());
        until(&feed, |feed| feed.rows().len() == 1);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(source.0.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    /// A source that always fails, and counts its reads.
    struct Down(std::sync::atomic::AtomicUsize);

    #[async_trait]
    impl Source for Down {
        async fn read(&self) -> Result<Vec<Record>, Failure> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Err(Failure("down".to_owned()))
        }
    }

    #[test]
    fn a_failing_source_never_drawn_waits_to_be_before_it_tries_again() {
        let runtime = runtime();
        let source = Arc::new(Down(std::sync::atomic::AtomicUsize::new(0)));
        let quick = Every {
            focused: Duration::from_millis(10),
            failed: Duration::from_millis(10),
            ..Every::default()
        };
        let feed = Feed::start(source.clone(), runtime.handle(), quick);
        until(&feed, |feed| matches!(feed.status(), Status::Failed(_)));
        std::thread::sleep(Duration::from_millis(300));
        // Read as it started, and once more: then parked, never drawn.
        let reads = source.0.load(std::sync::atomic::Ordering::Relaxed);
        assert!(reads <= 2, "{reads} reads");
    }

    /// A source that follows with what a test pushes, failures too.
    struct Failing(Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<Result<Change, Failure>>>>);

    struct Told(tokio::sync::mpsc::UnboundedReceiver<Result<Change, Failure>>);

    #[async_trait]
    impl Changes for Told {
        async fn next(&mut self) -> Option<Result<Change, Failure>> {
            self.0.recv().await
        }
    }

    #[async_trait]
    impl Source for Failing {
        async fn read(&self) -> Result<Vec<Record>, Failure> {
            Ok(vec![row("a", "A")])
        }
        async fn follow(&self) -> Option<Box<dyn Changes>> {
            let receiver = self
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()?;
            Some(Box::new(Told(receiver)))
        }
    }

    #[test]
    fn a_change_after_a_failure_while_following_is_live_again() {
        let runtime = runtime();
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        let feed = Feed::start(
            Arc::new(Failing(Mutex::new(Some(receiver)))),
            runtime.handle(),
            Every::default(),
        );
        until(&feed, |feed| feed.rows().len() == 1);
        let _ = sender.send(Err(Failure("a passing hiccup".to_owned())));
        until(&feed, |feed| matches!(feed.status(), Status::Failed(_)));
        let _ = sender.send(Ok(Change::Upsert(row("b", "B"))));
        until(&feed, |feed| feed.rows().len() == 2);
        assert_eq!(feed.status(), Status::Live);
    }

    #[test]
    fn past_the_most_kept_what_was_applied_is_one_reset_until_taken() {
        let mut held = Held::default();
        held.note((0..=Held::MOST_APPLIED).map(Applied::Inserted));
        assert_eq!(held.applied, [Applied::Reset]);
        held.note([Applied::Deleted(0)]);
        assert_eq!(held.applied, [Applied::Reset], "all new already");
        held.overflowed = false;
        held.applied.clear();
        held.note([Applied::Nothing, Applied::Updated(2)]);
        assert_eq!(held.applied, [Applied::Updated(2)]);
    }
}
