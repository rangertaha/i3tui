//! Views: one root each, with its own viewport, focus and key mode, all
//! drawn from the one tree. See docs/kernel/views.md.

use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::focus::ViewFocus;
use crate::kernel::Kernel;
use crate::tree::NodeId;

slotmap::new_key_type! {
    /// A view the kernel draws, from [`Kernel::add_view`].
    pub struct ViewId;
}

/// The size a view is drawn at, in cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Viewport {
    /// Columns.
    pub width: u16,
    /// Rows.
    pub height: u16,
}

impl Viewport {
    /// A viewport `width` columns by `height` rows.
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self { width, height }
    }
}

pub(crate) struct View {
    pub(crate) root: NodeId,
    pub(crate) viewport: Viewport,
    /// The tree's change count when this view was last drawn, `None`
    /// before its first frame or after a resize. While it's behind, the
    /// view needs a frame, whichever view's frame made the change.
    pub(crate) drawn_at: Option<u64>,
    pub(crate) focus: ViewFocus,
    pub(crate) mode: String,
    /// The focus path a restore gave it, applied after the first render.
    pub(crate) restore_focus: Option<String>,
    /// What the pointer was last over, deepest first, for hover.
    pub(crate) hovered: Vec<NodeId>,
    /// Where the last frame put the terminal's cursor.
    pub(crate) cursor: Option<crate::cursor::Cursor>,
    /// Lost the window's focus: drawn with no focus, and no cursor.
    pub(crate) blurred: bool,
    /// The parts the last frame drew, in the order it drew them.
    pub(crate) parts: Vec<crate::parts::Drawn>,
    /// Keys in flight and where the focus has been.
    pub(crate) nav: crate::nav::Nav,
    /// The last action, for `.`, and the marks.
    pub(crate) repeat: crate::repeat::Repeat,
}

impl View {
    pub(crate) fn new(root: NodeId, viewport: Viewport) -> Self {
        Self {
            root,
            viewport,
            drawn_at: None,
            focus: ViewFocus::default(),
            mode: "normal".to_owned(),
            restore_focus: None,
            hovered: Vec::new(),
            cursor: None,
            blurred: false,
            parts: Vec::new(),
            nav: crate::nav::Nav::default(),
            repeat: crate::repeat::Repeat::default(),
        }
    }
}

impl Kernel {
    /// Draws `view` at a new size from the next frame on. Containers that
    /// read its [`Viewport`] render again. A view that's gone is skipped.
    pub fn resize(&mut self, view: ViewId, viewport: Viewport) {
        // What has the focus stays in sight, if it was, as the view gets
        // shorter: the next layout may leave it past the edge of what it
        // scrolls in. Another width alone leaves scrolls where they want
        // to be, the same again once it's back.
        let takes = |node: Option<NodeId>| {
            node.and_then(|node| self.tree.get(node))
                .is_some_and(|node| node.focusable)
        };
        let seen = self.views.get(view).is_some_and(|view| {
            viewport.height < view.viewport.height
                && takes(view.focus.node)
                && self.tree.whole_in_view(&view.focus.trail)
        });
        if let Some(view) = self.views.get_mut(view) {
            if seen {
                view.focus.unrevealed = view.focus.node;
            }
            view.viewport = viewport;
            view.drawn_at = None;
            let root = view.root;
            self.tree.provide(root, Rc::new(viewport));
        }
    }

    /// Removes `view`: its focus, its modals and its tree, cleanups run in
    /// tree order. Shared containers it showed stay, unless one was
    /// spawned with [`Kernel::spawn_dropping`] and this was its last
    /// placement.
    pub fn remove_view(&mut self, view: ViewId) {
        let Some(removed) = self.views.remove(view) else {
            return;
        };
        self.view_order.retain(|id| *id != view);
        self.tree.remove(removed.root);
        self.drop_removed();
        self.drop_orphans();
        self.share_focus();
        // Shared containers on its focus trail that stay mounted may have
        // lost focus with it. Those that read focus render again.
        let held: Vec<NodeId> = self
            .views
            .values()
            .flat_map(|view| view.focus.trail.iter().copied())
            .collect();
        for id in removed.focus.trail {
            if !held.contains(&id) && self.tree.get(id).is_some_and(|node| node.watches_focus) {
                self.tree.mark_dirty(id, crate::Why::Context);
            }
        }
    }

    /// The key mode of `view`, `normal` until [`Kernel::set_mode`]
    /// changes it. Empty for a view that's gone.
    #[must_use]
    pub fn mode(&self, view: ViewId) -> &str {
        self.views.get(view).map_or("", |view| &view.mode)
    }

    /// Sets the key mode of `view`, `insert` say, or a leader sequence.
    /// Each view has its own.
    pub fn set_mode(&mut self, view: ViewId, mode: impl Into<String>) {
        if let Some(view) = self.views.get_mut(view) {
            view.mode = mode.into();
        }
    }
}
