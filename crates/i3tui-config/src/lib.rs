//! App config for i3tui: one TOML file per app, read by a provider, each
//! component reading its own section, typed and by id.
//!
//! - [`Lookup`] finds the file: `--config path`, then
//!   `~/.config/i3tui/<app>.toml`, then `<app>.toml` beside the app.
//! - `include = [...]` reads other files under it, later wins, and any
//!   path can name a `[paths]` key as `${data}`, with a fallback as
//!   `${name:-default}`. A component's path setting is a [`ConfigPath`].
//! - [`ConfigProvider`] keeps the [`Config`] in a store for everything
//!   below it, and hands `theme = "…"` to the theme.
//! - [`UseConfig::use_config`] reads a section into your type. Code wins,
//!   then what's saved, then the nearest section, then the defaults.
//! - What doesn't read is an [`Issue`], never a panic, and the app still
//!   starts.
//! - [`ReloadConfig`] or [`ConfigSetter::reload`] reads the file again,
//!   and only what changed renders.
//! - [`ConfigSetter::save`] keeps state like a pane's size in a file of
//!   its own under `[paths] data`. Your config file is never written.
//!
//! The docs are at <https://rangertaha.github.io/i3tui/customize/app-config.html>.
//!
//! ```
//! use i3tui_config::{Config, ConfigProvider, UseConfig};
//! use i3tui_kernel::{Cx, Element, Text, component};
//! use serde::Deserialize;
//!
//! #[derive(Clone, Default, Deserialize, PartialEq)]
//! #[serde(default)]
//! struct Prices {
//!     rows: u32,
//! }
//!
//! fn prices(cx: &mut Cx, _: &()) -> Element {
//!     let config: Prices = cx.use_config("prices");
//!     Text::new(format!("{} rows", config.rows)).into()
//! }
//!
//! let config = Config::from_toml("[components.prices]\nrows = 20\n");
//! let app: Element = ConfigProvider::new(config)
//!     .child(component(prices, ()))
//!     .into();
//! # drop(app);
//! ```
#![cfg_attr(docsrs, feature(doc_cfg))]

mod config;
mod hooks;
mod include;
mod issue;
mod locate;
mod lookup;
mod path;
mod provider;
mod refs;
mod setting;

pub use config::{Config, DATA, KEYS};
pub use hooks::UseConfig;
pub use issue::Issue;
pub use lookup::{LARGEST, Lookup};
pub use path::expand;
pub use provider::{ConfigProvider, ConfigSetter, ReloadConfig, Section};
pub use setting::ConfigPath;
