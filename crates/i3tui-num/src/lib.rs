//! Numbers for i3tui, held so they can't go wrong on screen or in a sort.
//!
//! - [`Finite`]: an `f64` that's never `NaN`, never infinite and never
//!   `-0`, with a total order and saturating arithmetic. Component props
//!   that are prices, values or ranges hold one.
//! - [`Number`] and [`Value`]: what a cell or a field holds, read once
//!   where it comes in, with one order and one rule for equality.
//! - The functions below print a number. Nothing else should: they never
//!   write `-0`, `NaN` or `inf`, and with too little room they shorten a
//!   number instead of cutting its digits.
//!
//! ```
//! use i3tui_num::{Finite, Value, fit};
//!
//! assert_eq!(Finite::new(-0.0), Some(Finite::ZERO));
//! assert_eq!(Finite::new(f64::NAN), None);
//! assert_eq!(Finite::MAX + Finite::ONE, Finite::MAX);
//! assert!(Value::from(2) < Value::text("10"));
//! assert!(Value::text("1.10").same(&Value::from(1.1)));
//! assert!(!Value::text("1.10").same(&Value::text("1.1")));
//! assert_eq!(fit(123_456.789, 2, 6), "123457");
//! assert_eq!(fit(123_456.789, 2, 5), "123k");
//! ```
#![cfg_attr(docsrs, feature(doc_cfg))]

mod finite;
mod show;
mod value;

pub use finite::{Finite, NotFinite};
pub use show::*;
pub use value::{Number, Text, Value};
