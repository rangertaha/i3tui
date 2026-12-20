//! The rows behind a table or a list: columns, rows, sorting, actions and
//! alerts, read from the JSON a source sends, and the number and chart
//! math the components and the widgets share, with a ladder's book and a
//! timer's digits, and a gauge's reading. No terminal, no clock.
//!
//! A cell is read once, by [`value_of`], into a [`num::Value`]: whole
//! numbers exact past 2^53, other numbers [`num::Finite`], never `NaN`,
//! an infinity or `-0`. Sorting, matching a `when` and showing a cell all
//! go from there, and [`num`] is the one way a number is printed.
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod book;
pub mod calendar;
pub mod gauge;
pub mod model;
pub mod num;
pub mod plot;
pub mod progress;
pub mod tasks;
pub mod timer;

pub use model::{
    Action, ActionState, Alert, Column, Column as Field, ColumnKind, FieldKind, FieldSpec,
    LONGEST_CELL, LeftOut, MOST_ACTIONS, MOST_ALERTS, MOST_COLUMNS, MOST_KEPT, MOST_ROWS, Model,
    Row, Stats, Tone, Touched, When, cut, inside, instant_of, key_of, number_of, short, shown,
    value_at, value_of,
};
