//! A List's rows in and out, in Table's format: the changes it's fed,
//! applied once a frame, and the events, changes and exports it sends.
//! See the "Streaming in and out" part of docs/components/table.md.

mod feed;
mod levels;
mod marks;
mod out;
mod window;

pub(crate) use feed::{Fed, use_feed};
pub use feed::{Feed, FeedSource};
pub(crate) use levels::{Levels, render_levels};
pub(crate) use marks::{FLASH, SLIDE, alert_tone, field_text, flash, sign_tone, slide_in};
pub use out::{Changes, Format, ListEvent, export};
pub(crate) use out::{Sinks, emit};
pub(crate) use window::{Order, View, Window};
