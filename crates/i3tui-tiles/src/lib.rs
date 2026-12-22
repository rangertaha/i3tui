//! The component tile manager, i3tui: an i3-style tiling framework for
//! terminal interfaces.
//!
//! A host registers its components ([`Components`]) and i3tui places them:
//! workspaces, containers in i3's layouts, panes, and a floating layer,
//! moved and focused as i3 moves and focuses them. Tree commands hang on
//! `$mod` keys and binding modes; every other key goes to the component
//! of the focused pane.
//!
//! * [`i3tui_core`] is pure: the [`Tree`] and its commands, [`Command`]
//!   by name, keys, the [`Config`] in i3's grammar, and the [`Model`] of
//!   what follows what. It knows nothing of the terminal; i3tui re-exports
//!   its modules (`i3tui_tiles::tree`, `i3tui_tiles::keymap`).
//! * [`Manager`] is what a host holds: it takes events, returns
//!   [`Effect`]s, and keeps the session, which [`persist`] stores.
//! * [`Component`] is the boundary: what a pane shows is the host's. It
//!   asks for things by typed outcomes ([`Outcome`]): one of i3tui's
//!   commands, a copy, a pane to open, or a message of the application's
//!   own ([`App`]: `Manager<A: App>`, `Outcome::Send(A::Msg)`, handed back
//!   as `Effect::Send`). [`NoApp`], the default, is an application with no
//!   messages.
//! * The chrome is i3tui's: the bar, the command line, the which-key panel
//!   of the leader, the picker, settings, help and the map, drawn by
//!   [`Manager::view`].
//!
//! i3tui depends on no application crate and no runtime: its host owns
//! the terminal and the loop.
#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "tests write as they like")
)]
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod actions;
pub mod app;
mod arranged;
mod chrome;
mod compact;
pub mod component;
pub mod component_pane;
pub mod components;
pub mod environment;
mod git;
pub mod input;
mod layout;
pub mod manager;
pub mod memo;
pub mod metrics;
pub use i3tui_content::paths;
pub mod persist;
pub mod programs;
mod render;
pub use crate::git::{branch_of, branch_seen};
pub use crate::render::EDGE_FLASH;
pub mod state;
#[cfg(feature = "testing")]
pub mod testing;
pub mod text;
pub mod theme;
mod tiling;
pub mod time;
mod tour;
pub mod widget;

pub use crate::app::{App, NoApp};
pub use crate::chrome::frame::{Bars, Outline};
pub use crate::chrome::fuzzy;
pub use crate::chrome::help::{HelpRow, HelpTab};
pub use crate::chrome::map::{MapNode, MapRow};
#[doc(hidden)]
pub use crate::chrome::typed::LineState;
pub use crate::compact::Task;
pub use crate::component::{
    Choice, ChooserSource, Component, Components, Group, METRICS, MenuEntry, Outcome, PaneCtx,
    PaneView, Panes, Pick, Progress, STATS, SegmentPane, Subject, Tone,
};
pub use crate::component_pane::ComponentPane;
pub use crate::manager::{ChannelLook, Effect, Event, Manager, Notice, Signal, View};
pub use crate::state::{PaneState, State, StateError, keeping_shapes};
pub use crate::theme::{
    Bg, Fg, Glyphs, HostLook, Hue, Ink, Picks, Source, Stroke, THEMES, Theme, ThemeInputs,
    contrast, shown_theme,
};
pub use crate::tiling::Tiling;
pub use i3tui_core::command::{
    Command, CommandError, ErrorsArg, FocusArg, Level, NoticesArg, PickerTab, ScrollBy, Sibling,
    TimerArg, TimerSpan, WorkspaceArg, unquoted,
};
pub use i3tui_core::config::{
    BUILT_IN_CONFIG, BUILT_IN_MODES, BarPosition, ChannelDef, Config, ConfigError, DEFAULT_CONFIG,
    DEFAULT_MODE, INPUT_MODE, IntentLauncher, Leader, MOST_CHANNELS, Map, Rgb, Role, Segment,
    StatusLine, VISUAL_MODE, channel_colour, mode_word, uncommented,
};
pub use i3tui_core::keymap::{Act, Bind, Border, Keymaps, ModeMap, Motion};
pub use i3tui_core::keys::{Chord, Key, KeyError, ModKey};
pub use i3tui_core::line::{LineEdit, Recall};
pub use i3tui_core::model::{LevelStats, Model, Table};
pub use i3tui_core::note::{Note, Resized, What};
pub use i3tui_core::ops::{Dimension, LayoutArg};
pub use i3tui_core::scope::{Focus, ScopePart, ScopeStep};
pub use i3tui_core::selection;
pub use i3tui_core::trace;
pub use i3tui_core::tree::FocusState;
pub use i3tui_core::tree::{
    Axis, Container, Direction, Float, Invalid, Kind, Layout, Node, NodeId, PaneId, Tree, Workspace,
};
pub use i3tui_core::usage::{self, Usage};
pub use i3tui_core::{
    command, config, floating, include, keymap, keys, model, moves, note, ops, scope, tree,
};
