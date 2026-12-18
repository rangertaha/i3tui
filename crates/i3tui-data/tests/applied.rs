//! A feed's list of what was applied, for a pane that is not drawn.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use i3tui_data::cell::{Cell, Change, Record};
use i3tui_data::source::{Changes, Every, Failure, Feed, Source};
use i3tui_data::store::Applied;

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
        Ok(vec![Record::new("a", vec![Cell::text("A")])])
    }
    async fn follow(&self) -> Option<Box<dyn Changes>> {
        let receiver = self.0.lock().ok()?.take()?;
        Some(Box::new(Received(receiver)))
    }
}

/// A pane not drawn never takes what was applied: a busy source behind
/// another tab grows the feed's list of it without end, every change
/// that did nothing counted too.
#[test]
fn what_was_applied_stays_bounded_while_the_pane_is_hidden() {
    const N: usize = 100_000;
    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
    else {
        panic!("a runtime");
    };
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    let feed = Feed::start(
        Arc::new(Following(Mutex::new(Some(receiver)))),
        runtime.handle(),
        Every::default(),
    );
    let same = Record::new("a", vec![Cell::text("A2")]);
    for _ in 0..N {
        let _ = sender.send(Change::Upsert(same.clone()));
    }
    // The last one in: a marker row.
    let _ = sender.send(Change::Upsert(Record::new("end", vec![])));
    let deadline = Instant::now() + Duration::from_secs(20);
    while feed.rows().get("end").is_none() {
        assert!(Instant::now() < deadline, "the changes never landed");
        std::thread::sleep(Duration::from_millis(5));
    }
    let applied = feed.take_applied();
    let nothing = applied.iter().filter(|a| **a == Applied::Nothing).count();
    assert!(
        applied.len() <= 1024,
        "held {} applied, {nothing} of them Nothing",
        applied.len()
    );
}
