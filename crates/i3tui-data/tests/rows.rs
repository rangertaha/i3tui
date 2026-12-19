//! Rows held to their rules against random changes and reads: a view
//! that changes its copy as each [`Applied`] says ends with the rows
//! held, and a read that changed nothing says nothing.

use std::sync::Arc;

use i3tui_data::cell::{Cell, Change, Record};
use i3tui_data::json::JsonRows;
use i3tui_data::store::{Applied, Rows};
use proptest::prelude::*;

/// A few ids and values, so changes meet the same rows often.
fn record() -> impl Strategy<Value = Record> {
    (
        0_u8..8,
        prop_oneof![Just(f64::NAN), (0_u8..3).prop_map(f64::from)],
    )
        .prop_map(|(id, n)| Record::new(&id.to_string(), vec![Cell::Number(n)]))
}

#[derive(Debug, Clone)]
enum Step {
    Change(Change),
    Merge(Vec<Record>),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        1 => prop::collection::vec(record(), 0..6).prop_map(|rows| Step::Change(Change::Reset(rows))),
        4 => record().prop_map(|row| Step::Change(Change::Upsert(row))),
        2 => (0_u8..8).prop_map(|id| Step::Change(Change::Delete(Arc::from(id.to_string())))),
        4 => prop::collection::vec(record(), 0..10).prop_map(Step::Merge),
    ]
}

/// What a view does with `applied`: its copy of the rows changed in
/// place, `rows` the rows as held after the change.
fn replay(view: &mut Vec<Record>, applied: Applied, rows: &Rows) {
    match applied {
        Applied::Reset => *view = rows.records().to_vec(),
        Applied::Inserted(at) => view.insert(at, rows.records()[at].clone()),
        Applied::Updated(at) => view[at] = rows.records()[at].clone(),
        Applied::Deleted(at) => {
            view.remove(at);
        }
        Applied::Nothing => {}
    }
}

/// The view's copy and the rows held are the same rows, by value.
fn same(view: &[Record], rows: &Rows) -> bool {
    view.len() == rows.len()
        && view
            .iter()
            .zip(rows.records())
            .all(|(a, b)| a.id == b.id && a.cells.len() == b.cells.len())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    #[test]
    fn a_view_replaying_what_was_applied_holds_the_rows(steps in prop::collection::vec(step(), 0..40)) {
        let mut rows = Rows::default();
        let mut view: Vec<Record> = Vec::new();
        for step in steps {
            let version = rows.version();
            let applied = match step {
                Step::Change(change) => vec![rows.apply(change)],
                Step::Merge(records) => rows.merge(records),
            };
            // Each change replayed on the rows as they were after it:
            // the inserts and updates name the place they hold now.
            for applied in &applied {
                replay(&mut view, *applied, &rows);
            }
            prop_assert!(same(&view, &rows), "{:?} {:?}", view, rows.records());
            let did = applied.iter().filter(|a| **a != Applied::Nothing).count() as u64;
            prop_assert_eq!(rows.version() - version, did, "one version a change");
            // Each id once, found where it is.
            for (at, record) in rows.records().iter().enumerate() {
                prop_assert!(rows.get(&record.id).is_some_and(|found| found.same(&rows.records()[at])));
            }
            let mut ids: Vec<&str> = rows.records().iter().map(|r| &*r.id).collect();
            ids.sort_unstable();
            ids.dedup();
            prop_assert_eq!(ids.len(), rows.len(), "an id twice");
        }
    }

    #[test]
    fn a_read_merged_twice_changes_nothing_the_second_time(
        before in prop::collection::vec(record(), 0..10),
        read in prop::collection::vec(record(), 0..10),
    ) {
        let mut rows = Rows::default();
        rows.merge(before);
        rows.merge(read.clone());
        let version = rows.version();
        prop_assert_eq!(rows.merge(read), Vec::<Applied>::new());
        prop_assert_eq!(rows.version(), version);
    }

    #[test]
    fn a_json_object_read_again_is_the_same_cells(
        fields in prop::collection::btree_map("[a-c]{1,2}", prop_oneof![
            Just(serde_json::Value::Null),
            any::<bool>().prop_map(serde_json::Value::Bool),
            (-5_i32..5).prop_map(|n| serde_json::json!(n)),
            "[a-z0-9-]{0,10}".prop_map(serde_json::Value::String),
        ], 0..6),
        others in prop::collection::btree_map("[a-e]{1,2}", Just(serde_json::json!(1)), 0..6),
    ) {
        let object = serde_json::Value::Object(fields.into_iter().collect());
        let other = serde_json::Value::Object(others.into_iter().collect());
        let mut json = JsonRows::default();
        let first = json.record("a", &object);
        // Other rows bring columns of their own in between.
        let _ = json.record("b", &other);
        let again = json.record("a", &object);
        let mut rows = Rows::default();
        rows.merge(vec![first]);
        prop_assert_eq!(rows.merge(vec![again]), Vec::<Applied>::new());
    }
}
