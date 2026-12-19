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
mod candles;
mod card;
mod chart;
mod check;
mod date_picker;
mod field;
mod form;
mod heatmap;
mod input;
mod layer;
mod list;
mod modal;
mod navbar;
mod offcanvas;
mod pagination;
mod placeholder;
mod plot;
mod progress;
mod range;
mod rows;
mod select;
mod sparks;
mod spinner;
mod stepper;
mod table;
mod tabs;
mod tag_input;
mod textarea;
mod ticker_tape;
mod timeline;
mod toast;
mod tooltip;
mod treemap;

pub use accordion::Accordion;
pub use alert::Alert;
pub use badge::Badge;
pub use base::{Look, use_look};
pub use breadcrumb::Breadcrumb;
pub use button::{Button, ButtonGroup};
pub use candles::{Candles, Ohlc};
pub use card::{Border, Card};
pub use chart::{Chart, ChartKind, Series};
pub use check::{Check, Radio, Switch};
pub use date_picker::{Date, DatePicker, DateTime, Day, Days, today};
pub use field::FieldError;
pub use form::{Field, FieldValue, Form, FormLayout, FormState, UseForm, validate};
pub use heatmap::{DayPicked, DaySelected, Heatmap, Steps};
pub use input::{Input, InputKind};
pub use layer::{Edge, Layers, Overlays, Placement};
pub use list::{Dir, List, ListItem, Numbers};
pub use modal::{Answer, Modal, ModalSize};
pub use navbar::Navbar;
pub use offcanvas::Offcanvas;
pub use pagination::Pagination;
pub use placeholder::Placeholder;
pub use plot::Broadcast;
pub use progress::Progress;
pub use range::Range;
pub use rows::{Changes, Feed, FeedSource, Format, ListEvent, TableEvent, export};
pub use select::{Matcher, Select, SelectValue};
pub use sparks::Sparks;
pub use spinner::{Spinner, SpinnerStyle};
pub use stepper::{Step, StepBlocked, StepChanged, Stepper, StepperCancelled, StepperDone};
pub use table::{Action, Case, Colours, Column, Headings, Resort, Table};
pub use tabs::{Nav, TabStyle, Tabs};
pub use tag_input::{
    Rejection, Suggestion, TagAdded, TagInput, TagRejected, TagRemoved, TagsChanged,
};
pub use textarea::Textarea;
pub use ticker_tape::{
    Direction, HeadlineOpened, Pause, Speed, SymbolPicked, SymbolSelected, TapeChanged, TickerTape,
};
pub use timeline::{Span, Timeline};
pub use toast::{Corner, Toast, ToastQueue, Toasts, use_toasts};
pub use tooltip::{CloseReason, Opens, Popover, Tooltip, WithTooltip};
pub use treemap::{GroupClosed, GroupOpened, Scale, TilePicked, TileSelected, Treemap};
