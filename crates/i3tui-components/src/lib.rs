//! The Bootstrap components for i3tui.
//!
//! Every component is a container. You build one with plain Rust builders,
//! nest it in any other container, and it takes the theme, the breakpoint
//! and focus from the tree around it. See docs/components/.
//!
//! ```
//! use i3tui_components::{Badge, Button, Card};
//! use i3tui_kernel::Element;
//! use i3tui_theme::Variant;
//!
//! let card: Element = Card::new()
//!     .title("Inbox")
//!     .subtitle("today")
//!     .child(Badge::count(12).variant(Variant::Info))
//!     .footer(Button::new("Open").variant(Variant::Primary))
//!     .into();
//! ```

mod alert;
mod badge;
mod base;
mod breadcrumb;
mod button;
mod card;
mod pagination;
mod placeholder;
mod progress;
mod spinner;

pub use alert::Alert;
pub use badge::Badge;
pub use base::{Look, use_look};
pub use breadcrumb::Breadcrumb;
pub use button::{Button, ButtonGroup};
pub use card::{Border, Card};
pub use pagination::Pagination;
pub use placeholder::Placeholder;
pub use progress::Progress;
pub use spinner::{Spinner, SpinnerStyle};
