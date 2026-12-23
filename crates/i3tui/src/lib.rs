//! Build fast, responsive terminal apps out of containers.
//!
//! i3tui is a small kernel for terminal UIs. Everything on screen is a
//! container, the way everything in React is a component. Layouts, i3-style
//! tiling, breakpoints, themes, components, live data and the terminal loop are
//! modules on top of it.
//!
//! This crate brings them together, with the Bootstrap components and
//! [`App::builder()`]. The docs are at <https://rangertaha.github.io/i3tui/>.
//!
//! The docs come first: until 0.1 ships, the API they describe is still
//! being written.
#![cfg_attr(docsrs, feature(doc_cfg))]

pub use i3tui_app as app;
pub use i3tui_app::{App, Error};
pub use i3tui_config as config;
pub use i3tui_intent as intent;
pub use i3tui_kernel as kernel;
pub use i3tui_link as link;
pub use i3tui_num as num;
pub use i3tui_runtime as runtime;
pub use i3tui_theme as theme;

#[cfg(feature = "components")]
pub use i3tui_components as components;
#[cfg(feature = "data")]
pub use i3tui_data as data;
#[cfg(feature = "fdc3")]
pub use i3tui_fdc3 as fdc3;
#[cfg(feature = "layout")]
pub use i3tui_layout as layout;
#[cfg(feature = "rows")]
pub use i3tui_rows as rows;
#[cfg(feature = "tiling")]
pub use i3tui_tiles as tiles;

/// What [`App`]'s `run` gives.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// What most apps use, in one import: `use i3tui::prelude::*;`.
pub mod prelude {
    pub use crate::App;
    pub use i3tui_config::{ConfigProvider, UseConfig};
    pub use i3tui_kernel::{
        Callback, Cx, Element, Fragment, Handled, KeyCode, KeyEvent, Mods, Provider, Stack, Text,
        component,
    };
    pub use i3tui_runtime::UseRuntime;
    pub use i3tui_theme::{Role, Theme, ThemeProvider, ThemeSwitch, Variant, use_theme};

    #[cfg(feature = "components")]
    pub use i3tui_components::{
        Accordion, Alert, Badge, Breadcrumb, Button, ButtonGroup, Card, Check, Dialog, Input,
        Layers, List, ListItem, Modal, Navbar, Offcanvas, Pagination, Placeholder, Progress, Radio,
        Select, Spinner, Switch, Tabs, Textarea, Tooltip,
    };
    #[cfg(feature = "fdc3")]
    pub use i3tui_fdc3::UseFdc3;
    #[cfg(feature = "layout")]
    pub use i3tui_layout::{
        Breakpoint, Breakpoints, Col, Container, Row, Visibility, use_breakpoint,
    };
}

#[cfg(doctest)]
mod docs;
