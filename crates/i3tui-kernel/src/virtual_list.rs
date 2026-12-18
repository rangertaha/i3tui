//! A list of any length: rows made by a function, only those near the
//! viewport mounted.

use std::rc::Rc;

use crate::element::{Element, ElementKind};
use crate::layout::LayoutRef;
use crate::scroll::Scroll;

/// Which end a list opens at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Edge {
    /// The first row.
    #[default]
    Top,
    /// The last row, for logs and chats.
    Bottom,
}

/// What a list's element carries to its scrolling container.
pub(crate) struct ListSpec {
    pub(crate) len: u64,
    pub(crate) row: Rc<dyn Fn(u64) -> Element>,
    pub(crate) estimate: u16,
    pub(crate) start_at: Edge,
    pub(crate) follow: bool,
    pub(crate) prepended: u64,
    pub(crate) focusable: Option<Rc<dyn Fn(u64) -> bool>>,
}

/// `len` rows, each made by a function from its index, scrolled up and
/// down. Only the rows in view, and the overscan either side, are
/// mounted, so ten million rows cost what a hundred do.
///
/// Each row is keyed by its index, so it keeps its state while it stays
/// mounted.
///
/// ```
/// use i3tui_kernel::testing::TestApp;
/// use i3tui_kernel::{Text, VirtualList};
///
/// let list = VirtualList::new(10_000_000, |i| Text::new(format!("row {i}")).into());
/// let t = TestApp::new(list.into()).size(10, 2);
/// assert_eq!(t.screen(), "row 0\nrow 1");
/// ```
#[derive(Clone)]
pub struct VirtualList {
    len: u64,
    row: Rc<dyn Fn(u64) -> Element>,
    estimate: u16,
    start_at: Edge,
    follow: bool,
    prepended: u64,
    focusable: Option<Rc<dyn Fn(u64) -> bool>>,
}

impl VirtualList {
    /// A list of `len` rows, row `i` made by `row(i)`.
    pub fn new(len: u64, row: impl Fn(u64) -> Element + 'static) -> Self {
        Self {
            len,
            row: Rc::new(row),
            estimate: 1,
            start_at: Edge::Top,
            follow: false,
            prepended: 0,
            focusable: None,
        }
    }

    /// How tall a row is taken to be until it's drawn, 1 by default and never less.
    #[must_use]
    pub fn estimate(mut self, rows: u16) -> Self {
        // A row taken as 0 tall puts every row at offset 0, so the list
        // would open on its last row.
        self.estimate = rows.max(1);
        self
    }

    /// Which end it opens at.
    #[must_use]
    pub fn start_at(mut self, edge: Edge) -> Self {
        self.start_at = edge;
        self
    }

    /// Keeps the last row in view as rows are added, like `tail -f`, from
    /// when it's at the bottom until you scroll up. `End` or `G` picks it
    /// up again.
    #[must_use]
    pub fn follow(mut self, follow: bool) -> Self {
        self.follow = follow;
        self
    }

    /// Which rows have something Tab can focus, so Tab finds the next one
    /// by asking this, however far, and mounts only that row. Without
    /// it Tab mounts rows to look, at most 3 windows a press, and past
    /// that goes on to what's after the list.
    #[must_use]
    pub fn focusable_rows(mut self, focusable: impl Fn(u64) -> bool + 'static) -> Self {
        self.focusable = Some(Rc::new(focusable));
        self
    }

    /// How many rows were added above the first, ever. When it grows by
    /// `n`, the list takes the first `n` rows as new, and moves down by
    /// their height so the row on screen stays still.
    #[must_use]
    pub fn prepended(mut self, count: u64) -> Self {
        self.prepended = count;
        self
    }
}

impl From<VirtualList> for Element {
    fn from(list: VirtualList) -> Self {
        let mut element = Self::new(ElementKind::Container {
            name: "VirtualList",
            layout: LayoutRef::stack(),
            provides: None,
            children: Vec::new(),
        });
        element.attrs.scroll = Scroll::Vertical;
        element.attrs.list = Some(Rc::new(ListSpec {
            len: list.len,
            row: list.row,
            estimate: list.estimate,
            start_at: list.start_at,
            follow: list.follow,
            prepended: list.prepended,
            focusable: list.focusable,
        }));
        element
    }
}
