//! The terminal runner for i3tui.
//!
//! The only part of i3tui that does terminal I/O: it sets the terminal up and
//! puts it back on any exit or panic, reads input, loads modules and writes
//! each frame.
