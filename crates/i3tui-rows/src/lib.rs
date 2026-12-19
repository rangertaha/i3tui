//! The rows behind a table or a list: columns, rows, sorting, actions and
//! alerts, read from the JSON a source sends. No terminal, no clock.

mod calendar;
pub mod model;
mod num;

pub use model::{
    Action, Alert, Column, Column as Field, ColumnKind, FieldKind, FieldSpec, LONGEST_CELL,
    LeftOut, MOST_ACTIONS, MOST_ALERTS, MOST_COLUMNS, MOST_ROWS, Model, Row, Stats, Tone, cut,
    instant_of, number_of, short, shown,
};
