//! Layouts for i3tui: the six breakpoints by terminal width, the 12-column
//! grid (`Container`, `Row`, `Col`) and hiding by breakpoint.
//!
//! Split, tabbed, stacked and floating panes are the tiling module's, in
//! `i3tui-tiles`.
//!
//! ```
//! use i3tui_kernel::Text;
//! use i3tui_layout::{Breakpoint, Col, Container, Row, Visibility};
//!
//! let page = Container::fixed()
//!     .child(Text::new("files").hidden_below(Breakpoint::Md))
//!     .child(
//!         Row::new()
//!             .child(Col::new(12).md(6).child(Text::new("left")))
//!             .child(Col::new(12).md(6).child(Text::new("right"))),
//!     );
//! # let _ = i3tui_kernel::Element::from(page);
//! ```
#![cfg_attr(docsrs, feature(doc_cfg))]

mod breakpoint;
mod by_breakpoint;
mod column;
mod container;
mod grid;
mod slot;
mod visibility;

pub use breakpoint::{
    Breakpoint, Breakpoints, Responsive, breakpoint_in, use_breakpoint, use_breakpoints,
};
pub use container::Container;
pub use grid::{Align, COLUMNS, Col, Justify, Row};
pub use visibility::Visibility;
