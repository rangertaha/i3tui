//! i3tui-core, the pure core of i3tui: the tree and its commands, keys, the
//! config and the model, with nothing of the terminal in them.
//!
//! Everything here knows `std`, `serde` and `slotmap` only, so every
//! change of state is a function tested without a screen. The terminal,
//! the chrome and the [`Component`]s a pane shows are the `i3tui-tiles` crate's,
//! which re-exports these modules.
//!
//! - [`tree`]: workspaces, containers in i3's layouts, panes, the focus.
//! - [`ops`], [`moves`], [`floating`], [`scope`]: what changes the tree.
//! - [`command`]: i3's commands and i3tui's own, read from their text.
//! - [`keys`], [`keymap`]: chords, and modes of bindings read with vim's
//!   grammar (counts, operators, motions, sequences).
//! - [`config`]: the config in i3's grammar (`bindsym`, `mode`, `set`).
//! - [`i3`]: each of i3's config lines and commands, as i3tui takes it.
//! - [`duration`]: a length of time, read and written one way.
//! - [`model`]: what follows what, learned as you work.
//! - [`selection`]: a cursor and a view's top held by their item's key.
//!
//! ```
//! use i3tui_core::command::Command;
//! use i3tui_core::config::Config;
//! use i3tui_core::tree::{Layout, Tree};
//!
//! // Two panes side by side, the second split to put a third below it.
//! let mut tree = Tree::new();
//! let first = tree.new_pane();
//! tree.insert_pane(first);
//! let second = tree.new_pane();
//! tree.insert_pane(second);
//! tree.split(Layout::SplitV);
//! let third = tree.new_pane();
//! tree.insert_pane(third);
//! assert_eq!(tree.panes().len(), 3);
//! assert_eq!(tree.focused(), Some(third));
//!
//! // A command by its text, and a config by i3's grammar.
//! let command: Command = "focus left".parse().unwrap();
//! assert_eq!(command.to_string(), "focus left");
//! let config = Config::parse("bindsym $mod+Return open\nbindsym $mod+q kill");
//! assert!(config.is_ok());
//! assert!(Config::parse("bindsym $mod+Return no-such-command").is_err());
//! ```
//!
//! [`Component`]: https://docs.rs/i3tui
#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "tests write as they like")
)]
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod command;
pub mod config;
pub mod duration;
pub mod floating;
pub mod hmm;
pub mod i3;
pub mod include;
pub mod keymap;
pub mod keys;
mod lex;
pub mod line;
pub mod model;
pub mod moves;
pub mod note;
mod number;
pub mod operator;
pub mod ops;
#[cfg(test)]
mod reference;
pub mod scope;
pub mod selection;
pub mod trace;
pub mod tree;
pub mod usage;
