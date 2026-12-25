//! The integration tests of i3tui, as one test binary.
//!
//! Each module below is a file under `tests/it/`; a module path narrows a
//! run to one of them:
//!
//! ```text
//! cargo test -p i3tui-tiles --test it moves::
//! ```
//!
//! A test that needs a process of its own (it sets an environment
//! variable, changes the working directory, or installs something
//! process-wide that the others must not see) stays a file of its own
//! under `tests/`, and is listed here with why. There are none.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

mod channels;
mod chooser_empty;
mod chrome;
mod command_mode;
mod component_pane;
mod config_issues;
mod esc_in_pane;
mod explorer;
mod finders;
mod hit_map;
mod host_look;
mod i3;
mod i3_focus_audit;
mod i3_tree_audit;
mod items;
mod kept;
mod key_spellings;
mod layers;
mod manager;
mod map_keys;
mod menu_keys;
mod modes;
mod mouse;
mod moves;
mod new_workspace_layout;
mod notices;
mod one_row;
mod operator;
mod overlay_cursors;
mod overlay_tops;
mod pane_own;
mod parts_keys;
mod paths;
mod persist;
mod places;
mod pool;
mod progress;
mod props;
mod quoting;
mod raw;
mod regress_chrome;
mod regress_config;
mod regress_core;
mod regress_focus;
mod regress_manager;
mod regress_undo;
mod reload_under_overlays;
mod screen;
mod shape;
mod shell_panes;
mod shown_theme;
mod simple_keys;
mod startup;
mod status_keys;
mod support;
mod text_cells;
mod theme_drift;
mod tiling;
mod tiny_screens;
mod tree;
mod typed_lines;
mod views;
mod visual;
mod weights;
