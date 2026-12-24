//! The one row engine under a List and a `StreamTable`: the changes they're fed,
//! applied once a frame, the cursor, search, actions and menu they share,
//! and the events, changes and exports they send. See the "Streaming in
//! and out" part of docs/components/table.md.

mod actions;
mod control;
mod engine;
mod feed;
mod levels;
pub(crate) mod marks;
mod menu;
mod out;
mod pushed;
mod window;

pub(crate) use actions::{Actions, Does};
pub use control::TableControl;
pub(crate) use control::columns_event;
pub(crate) use engine::{
    Ctl, Filter, Found, Host, Kept, Placed, Shown, Widths, Wiring, facts, find, on_channel,
    path_text, settle, shown_order, use_rows,
};
pub(crate) use feed::{Fed, LineRead, use_feed};
pub use feed::{Feed, FeedSource, SourceFeed};
pub(crate) use levels::{Levels, Took, own_field, render_levels};
pub(crate) use marks::{
    FLASH, SLIDE, Times, alert_tone, cell_text, field_text, flash, sign_tone, slide_in, slide_out,
    text_tone, time_text, trend_tone,
};
pub(crate) use menu::{Tab, fields, name_of, next_new_for, next_numbers, numbers_word};
pub use out::{Changes, Format, ListEvent, TableEvent, export};
pub(crate) use out::{Sinks, Taps, Writer, chosen_rows, emit};
pub use pushed::{FeedSender, FeedStream, feed_channel};
pub(crate) use window::{Order, Window};
