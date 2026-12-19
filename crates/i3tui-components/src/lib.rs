//! The Bootstrap components for i3tui.
//!
//! Every component is a container. You build one with plain Rust builders,
//! nest it in any other container, and it takes the theme, the breakpoint
//! and focus from the tree around it. See docs/components/.
//!
//! What floats, a Modal, an Offcanvas, a Popover, a Tooltip or a Toast,
//! draws over the page from the nearest [`Layers`] and [`Toasts`]. Add the
//! [`Overlays`] module, or wrap your root in them yourself.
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

mod accordion;
mod alert;
mod badge;
mod base;
mod breadcrumb;
mod button;
mod card;
mod layer;
mod list_group;
mod modal;
mod navbar;
mod offcanvas;
mod pagination;
mod placeholder;
mod progress;
mod spinner;
mod tabs;
mod toast;
mod tooltip;

pub use accordion::Accordion;
pub use alert::Alert;
pub use badge::Badge;
pub use base::{Look, use_look};
pub use breadcrumb::Breadcrumb;
pub use button::{Button, ButtonGroup};
pub use card::{Border, Card};
pub use layer::{Edge, Layers, Overlays, Placement};
pub use list_group::{ListGroup, ListItem};
pub use modal::{Answer, Modal, ModalSize};
pub use navbar::Navbar;
pub use offcanvas::Offcanvas;
pub use pagination::Pagination;
pub use placeholder::Placeholder;
pub use progress::Progress;
pub use spinner::{Spinner, SpinnerStyle};
pub use tabs::{Nav, TabStyle, Tabs};
pub use toast::{Corner, Toast, ToastQueue, Toasts, use_toasts};
pub use tooltip::{CloseReason, Opens, Popover, Tooltip, WithTooltip};
