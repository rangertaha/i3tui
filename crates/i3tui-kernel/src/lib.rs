//! The kernel of i3tui.
//!
//! It holds a tree of containers and does six things with it: render, lay
//! out, draw, route events, schedule frames and load modules. Everything
//! else is a module. It does no terminal I/O: mount a tree, send events,
//! draw into a [`Buffer`] and check what it drew.

pub use ratatui_core::buffer::Buffer;
