//! Where a person will go next in an i3tui app.
//!
//! Every component is known by its type, the id the app gave it and its
//! key. Each time the focus moves, the move is counted in three
//! transition matrices, one per level ([`Level`]), and the next component
//! is guessed from the finest level that has seen enough moves. A hidden
//! Markov model ([`Hmm`]), trained on recorded runs, adds what a person
//! seems to mean to do.
//!
//! An app starts from the initial matrix shipped here ([`INITIAL`]), how
//! people move between i3tui's own component types, plus any of its own
//! ([`Model::with_initial`]); from then on the matrices learn and are
//! saved where the app keeps its config.
//!
//! ```
//! use i3tui_intent::{Component, Model, Tracker};
//!
//! let mut tracker = Tracker::new(Model::initial());
//! tracker.focus(Component::new("DataTable").key("list"));
//! let guess = tracker.guess().expect("tables are in the initial matrix");
//! assert_eq!(guess.component.kind, "Drawer");
//! ```

mod component;
mod hmm;
mod matrix;
mod model;
pub mod record;
mod tracker;

pub use component::{Component, Level};
pub use hmm::{Belief, Hmm, Round};
pub use matrix::Matrix;
pub use model::{Error, INITIAL, Model};
pub use record::Recorder;
pub use tracker::{Guess, Tracker};
