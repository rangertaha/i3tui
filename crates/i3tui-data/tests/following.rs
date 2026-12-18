//! A feed following a source's changes as the source fails, panics or
//! is let go.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use i3tui_data::cell::{Cell, Change, Record};
use i3tui_data::source::{Changes, Every, Failure, Feed, Source, Status};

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
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ready(feed) {
        assert!(Instant::now() < deadline, "never: {:?}", feed.status());
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Changes whose connection is gone: each asked for fails at once, and
/// is counted.
struct Broken(Arc<AtomicUsize>);

#[async_trait]
impl Changes for Broken {
    async fn next(&mut self) -> Option<Result<Change, Failure>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Some(Err(Failure("the connection is gone".to_owned())))
    }
}

struct Disconnected(Arc<AtomicUsize>);

#[async_trait]
impl Source for Disconnected {
    async fn read(&self) -> Result<Vec<Record>, Failure> {
        Ok(vec![Record::new("a", vec![Cell::text("A")])])
    }
    async fn follow(&self) -> Option<Box<dyn Changes>> {
        Some(Box::new(Broken(Arc::clone(&self.0))))
    }
}

#[test]
fn changes_that_fail_without_rest_are_asked_again_at_the_failed_pace() {
    let runtime = runtime();
    let asked = Arc::new(AtomicUsize::new(0));
    let every = Every {
        failed: Duration::from_millis(50),
        ..Every::default()
    };
    let feed = Feed::start(
        Arc::new(Disconnected(Arc::clone(&asked))),
        runtime.handle(),
        every,
    );
    until(&feed, |feed| matches!(feed.status(), Status::Failed(_)));
    std::thread::sleep(Duration::from_millis(300));
    let then = asked.load(Ordering::SeqCst);
    drop(feed);
    std::thread::sleep(Duration::from_millis(100));
    let after = asked.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(200));
    let last = asked.load(Ordering::SeqCst);
    // Not waited for: a task that never yields would hold it for ever.
    runtime.shutdown_background();
    assert!(then < 50, "asked {then} times in 300 ms");
    assert_eq!(last, after, "goes on once let go");
}
