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
#![cfg_attr(docsrs, feature(doc_cfg))]

mod accordion;
mod alert;
#[cfg(all(unix, feature = "terminal"))]
mod askpass;
#[cfg(not(all(unix, feature = "terminal")))]
#[path = "askpass_none.rs"]
mod askpass;
mod autocomplete;
mod badge;
mod base;
mod breadcrumb;
mod button;
pub mod calendar;
mod candles;
mod card;
mod chart;
mod check;
mod data_table;
mod date_picker;
mod dialog;
mod diff;
mod divider;
mod drawer;
pub mod editor;
mod field;
mod file_browser;
mod file_viewer;
mod footer;
mod form;
pub mod graph;
mod heatmap;
mod history;
#[cfg(all(unix, feature = "terminal"))]
mod hosting;
pub mod i3;
#[cfg(feature = "images")]
mod image;
mod input;
mod inspector;
pub mod kanban;
mod kbd;
pub mod ladder;
mod layer;
mod link;
mod list;
mod log_view;
mod markdown;
mod menu;
mod menu_bar;
mod modal;
mod mode;
mod navbar;
pub mod notifications;
mod offcanvas;
pub mod order_ticket;
mod pagination;
mod placeholder;
mod plot;
mod progress;
pub mod qr;
mod range;
mod reading;
mod rows;
mod runtime_ui;
mod select;
mod sourced;
mod sparks;
mod spinner;
mod status_line;
mod stepper;
mod table;
mod tabs;
mod tag_input;
mod term;
pub mod terminal;
mod textarea;
mod ticker_tape;
mod timeline;
pub mod timer;
mod toast;
mod tooltip;
mod transition;
mod tree;
mod treemap;
mod units;
mod vim;
mod windows;
mod workspaces;

/// What a component crate built on this one uses to keep the contract
/// (docs/extend/contract.md) and draw as these do: the shared options
/// and their [`common_options!`] macro, the skin, the box with its name,
/// text put into cells, and rows read from a feed or a source.
pub mod extend {
    pub use crate::base::{Common, Disabled, Events, Reporter, Sender, Skin, put};
    pub use crate::plot::{Boxed, Painted};
    pub use crate::sourced::{Sourcing, number, time, use_fed_rows, with_badge};
    #[doc(hidden)]
    pub use i3tui_kernel::Key;
    #[doc(hidden)]
    pub use serde_json;
}

pub use accordion::Accordion;
pub use alert::Alert;
pub use autocomplete::{Autocomplete, Reply};
pub use badge::Badge;
pub use base::{ComponentEvent, EventTap, PaneNotes, Remote};
pub use base::{Look, use_look};
pub use breadcrumb::Breadcrumb;
pub use button::{Button, ButtonGroup};
pub use calendar::Calendar;
pub use candles::{Candles, Ohlc};
pub use card::{Border, Card};
pub use chart::{Chart, ChartKind, Series};
pub use check::{Check, Radio, Switch};
#[cfg(feature = "rest")]
pub use data_table::RestSource;
pub use data_table::{
    Changed, DataSource, DataTable, LiveSource, MemorySource, Page, Query, RestApi, TableLayout,
    Watch, Watchers, rest,
};
pub use date_picker::{Date, DatePicker, DateTime, Day, Days, today};
pub use dialog::{Answer, Dialog, DialogSize};
pub use diff::{Diff, FoldChanged, HunkSelected, Layout, LayoutChanged, LinePicked, Side};
pub use divider::{Divider, TextAlign};
pub use drawer::Drawer;
pub use editor::Editor;
pub use field::FieldError;
pub use file_browser::{
    Action as FileAction, ActionDenied, FileBrowser, FileOpen, FileSelected, FindChanged,
    FolderEntered, FolderLeft, FolderReloaded, HiddenToggled, KindMark, OpenHow, PathJumped,
    Reason, SortBy, SortChanged, View, ViewChanged,
};
pub use file_viewer::{FileViewer, Followed};
pub use footer::Footer;
pub use form::{Field, FieldValue, Form, FormLayout, FormState, UseForm, validate};
pub use graph::Graph;
pub use heatmap::{DayPicked, DaySelected, Heatmap, Steps};
pub use history::{Entry, HISTORY_BYTES, History, HistoryForgot, HistoryPicked, How, Kind};
#[cfg(feature = "images")]
pub use i3tui_content::image::Picture;
pub use i3tui_content::log::Level;
#[cfg(feature = "images")]
pub use image::Image;
pub use input::{Input, InputKind};
pub use inspector::Inspector;
pub use kanban::Kanban;
pub use kbd::{Kbd, KbdClicked, ModKey, use_mod_key};
pub use ladder::Ladder;
pub use layer::{Edge, Layers, Overlays, Placement};
pub use link::Link;
pub use list::{Dir, List, ListItem, Numbers};
pub use log_view::{LONGEST_LOG_LINE, Levels, LogLine, LogView};
pub use markdown::Markdown;
pub use menu::{Menu, MenuItem};
pub use menu_bar::MenuBar;
pub use modal::{Backdrop, Modal};
pub use mode::Mode;
pub use navbar::{NavLink, Navbar};
pub use notifications::{Notifications, use_notifications};
pub use offcanvas::Offcanvas;
pub use order_ticket::OrderTicket;
pub use pagination::Pagination;
pub use placeholder::Placeholder;
pub use plot::Broadcast;
pub use progress::{Gauge, Progress, State as GaugeState};
pub use qr::Qr;
pub use range::Range;
pub use rows::{
    Changes, Feed, FeedSender, FeedSource, FeedStream, Format, ListEvent, SourceFeed, TableControl,
    TableEvent, export, feed_channel,
};
pub use runtime_ui::{QuitAsk, RuntimeUi};
pub use select::{Matcher, Select, SelectValue};
pub use sparks::Sparks;
pub use spinner::{Spinner, SpinnerStyle};
pub use status_line::{Ground, Segment, StatusLine, Tint};
pub use stepper::{Step, StepBlocked, StepChanged, Stepper, StepperCancelled, StepperDone};
pub use table::{Action, Case, Colours, Column, Headings, Resort, StreamTable};
/// The stream table's old name.
#[deprecated(since = "0.2.0", note = "renamed StreamTable")]
pub type Table = StreamTable;
pub use tabs::{Nav, TabStyle, Tabs};
pub use tag_input::{
    Rejection, Suggestion, TagAdded, TagInput, TagRejected, TagRemoved, TagsChanged,
};
pub use terminal::Terminal;
pub use textarea::Textarea;
pub use ticker_tape::{
    Direction, HeadlineOpened, Pause, Speed, SymbolPicked, SymbolSelected, TapeChanged, TickerTape,
};
pub use timeline::{Span, Timeline};
pub use timer::Timer;
pub use toast::{Corner, MOST_TOASTS, Toast, ToastQueue, Toasts, use_toasts};
pub use tooltip::{CloseReason, Opens, Popover, Tooltip, WithTooltip};
pub use transition::{Collapse, Fade, Grow, Slide};
pub use tree::Tree;
pub use treemap::{GroupClosed, GroupOpened, Scale, TilePicked, TileSelected, Treemap};
pub use units::{FailedUnits, ScriptRun, SourceBadge, UnitDetail, UnitsPanel, uptime};
pub use windows::Windows;
pub use workspaces::Workspaces;
