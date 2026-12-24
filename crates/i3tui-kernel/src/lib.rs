//! i3tui-kernel, the kernel of i3tui: a tree of containers built from
//! elements, rendered by components and drawn into a ratatui buffer.
//!
//! It has no terminal and no runtime. Time comes in through
//! [`Kernel::advance`], and a frame is drawn into a [`Buffer`] you hand it,
//! so everything is tested headless with [`testing::TestApp`].
//!
//! ```
//! use i3tui_kernel::testing::TestApp;
//! use i3tui_kernel::{Cx, Element, Text, component};
//!
//! fn hello(_cx: &mut Cx, name: &String) -> Element {
//!     Text::new(format!("Hello, {name}")).into()
//! }
//!
//! let t = TestApp::new(component(hello, "you".to_owned())).size(12, 1);
//! assert_eq!(t.screen(), "Hello, you");
//! ```
//!
//! [`Buffer`]: ratatui_core::buffer::Buffer
#![cfg_attr(docsrs, feature(doc_cfg))]

mod browser;
mod bus;
mod callback;
mod canvas;
mod clipboard;
mod component;
mod context;
mod cursor;
mod cx;
mod draw;
mod effect;
mod element;
mod emit;
mod event;
mod focus;
mod hand_over;
mod height_index;
mod hooks;
mod instrument;
mod kernel;
mod keymap;
mod layout;
mod module;
mod nav;
mod parts;
mod persist;
mod placing;
mod prefix;
mod reconcile;
mod repeat;
mod scroll;
mod sender;
mod shared;
mod store;
mod stream;
mod task;
pub mod testing;
mod tree;
mod view;
mod virtual_list;
mod walk;
mod wrappers;

pub use browser::Browser;
pub use bus::{Bus, BusCx};
pub use callback::Callback;
pub use canvas::{Canvas, Side};
pub use clipboard::Clipboard;
pub use component::{Component, component, element};
pub use context::Provider;
pub use cursor::{Cursor, CursorShape};
pub use cx::Cx;
pub use draw::{Draw, DrawCx, Text, leaf};
pub use effect::Cleanup;
pub use element::{Element, Fragment, Key, Stack};
pub use emit::{Coalesce, Emitter};
pub use event::{
    Event, HandedKeys, Handled, KeyCode, KeyEvent, Mods, MouseButton, MouseEvent, MouseKind,
};
pub use focus::{Focus, FocusedComponent};
pub use hand_over::{Asked, HandOver};
pub use height_index::HeightIndex;
pub use hooks::{Dispatch, Ref, State};
pub use instrument::{
    AppMetrics, ContainerMetrics, Counter, DRAW_SAMPLE, Drained, Failure, Gauge, Histogram, Level,
    MAX_GONE, MAX_SPANS, MetricsSnapshot, Origin, ParseLevelError, SpanGuard, SpanKind, SpanRecord,
    Timing, Why,
};
pub use kernel::Kernel;
pub use keymap::{BadKey, KeyAction, KeyHint, Keymap};
pub use layout::{Children, Layout, Limits, Size};
pub use module::{Module, ModuleError, Registry, registered};
pub use nav::{Dir, KeyMode, Resize};
pub use parts::{Hit, PartId};
pub use persist::{
    MAX_SHARED_ID, ModuleSnap, RestoreError, SharedSnap, Snapshot, Values, ViewSnap,
};
pub use prefix::TabMove;
pub use scroll::Scroll;
pub use sender::{Sender, Working};
pub use shared::{Mount, SharedId};
pub use store::{Providers, Setter, StoreProvider};
pub use stream::{Policy, Stream, StreamSender};
pub use task::Task;
pub use view::{ViewId, Viewport};
pub use virtual_list::{Edge, VirtualList};
pub use wrappers::{ErrorBoundary, FocusScope, KeepAlive};

/// The last `::` segment of a type's name, its generics cut off, so
/// `my_app::views::clock` names a container `clock`.
fn short_name(type_name: &'static str) -> &'static str {
    let plain = type_name.split('<').next().unwrap_or(type_name);
    plain.rsplit("::").next().unwrap_or(plain)
}

#[cfg(test)]
mod tests {
    use super::short_name;

    #[test]
    fn short_names_drop_the_module_and_the_generics() {
        assert_eq!(short_name("app::views::clock"), "clock");
        assert_eq!(short_name("app::Table<app::Row>"), "Table");
        assert_eq!(short_name("Text"), "Text");
    }
}
