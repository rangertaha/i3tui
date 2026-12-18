//! A feed given a waker wakes the loop when what it holds changes, and
//! only then.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use i3tui_data::cell::{Cell, Record};
use i3tui_data::source::{Every, Failure, Feed, Source, Status};
use i3tui_data::waker::Waker;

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

/// A source that reads what a test sets, and counts its reads.
struct Set(Mutex<Result<Vec<Record>, Failure>>, AtomicUsize);

#[async_trait]
impl Source for Set {
    async fn read(&self) -> Result<Vec<Record>, Failure> {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0
            .lock()
            .map_or_else(|_| Ok(Vec::new()), |read| read.clone())
    }
}

/// Keeps the pane drawn with the focus until `ready`, for up to five
/// seconds.
fn until(feed: &Feed, ready: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ready() {
        assert!(Instant::now() < deadline, "never: {:?}", feed.status());
        feed.seen(true);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_feed_wakes_the_loop_when_its_rows_change_and_not_when_a_read_changes_nothing() {
    let runtime = runtime();
    let row = |name: &str| Record::new("a", vec![Cell::text(name)]);
    let source = Arc::new(Set(Mutex::new(Ok(vec![row("A")])), AtomicUsize::new(0)));
    let quick = Every {
        focused: Duration::from_millis(5),
        shown: Duration::from_millis(5),
        failed: Duration::from_millis(5),
    };
    let woken = Arc::new(AtomicUsize::new(0));
    let waker = Waker::default();
    {
        let woken = Arc::clone(&woken);
        waker.set(move || {
            woken.fetch_add(1, Ordering::SeqCst);
        });
    }
    let feed = Feed::start(source.clone(), runtime.handle(), quick);
    feed.wakes(&waker);
    // The first read may land before the waker is given: the loop's
    // first draw shows it. Whatever lands after wakes it.
    until(&feed, || feed.rows().len() == 1);
    let reads = source.1.load(Ordering::SeqCst);
    until(&feed, || source.1.load(Ordering::SeqCst) >= reads + 5);
    let before = woken.load(Ordering::SeqCst);
    let reads = source.1.load(Ordering::SeqCst);
    until(&feed, || source.1.load(Ordering::SeqCst) >= reads + 5);
    assert_eq!(
        woken.load(Ordering::SeqCst),
        before,
        "reads that changed nothing woke the loop"
    );
    if let Ok(mut read) = source.0.lock() {
        *read = Ok(vec![row("A2")]);
    }
    until(&feed, || woken.load(Ordering::SeqCst) > before);
    assert_eq!(
        feed.rows().get("a").map(|r| r.get(0).clone()),
        Some(Cell::text("A2"))
    );
    let before = woken.load(Ordering::SeqCst);
    if let Ok(mut read) = source.0.lock() {
        *read = Err(Failure("down".to_owned()));
    }
    until(&feed, || matches!(feed.status(), Status::Failed(_)));
    until(&feed, || woken.load(Ordering::SeqCst) > before);
}
