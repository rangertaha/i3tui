//! Build fast, responsive terminal apps out of containers.
//!
//! i3tui is a small kernel for terminal UIs. Everything on screen is a
//! container, the way everything in React is a component. Layouts, i3-style
//! tiling, breakpoints, themes, widgets, live data and the terminal loop are
//! modules on top of it.
//!
//! This crate brings them together, with the Bootstrap components and
//! `App::builder()`. The docs are at <https://rangertaha.github.io/i3tui/>.
//!
//! The docs come first: until 0.1 ships, the API they describe is still
//! being written.

pub use i3tui_app as app;
pub use i3tui_kernel as kernel;
pub use i3tui_theme as theme;

#[cfg(feature = "components")]
pub use i3tui_components as components;
#[cfg(feature = "data")]
pub use i3tui_data as data;
#[cfg(feature = "layout")]
pub use i3tui_layout as layout;
#[cfg(feature = "rows")]
pub use i3tui_rows as rows;
#[cfg(feature = "tiling")]
pub use i3tui_tiles as tiles;
#[cfg(feature = "widgets")]
pub use i3tui_widgets as widgets;

#[cfg(doctest)]
mod docs;
