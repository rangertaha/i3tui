//! The kernel: views of a tree, rendered, laid out and drawn a frame at a time.

use std::rc::Rc;
use std::time::Duration;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use slotmap::SlotMap;

use crate::component::Cx;
use crate::element::Element;
use crate::tree::{NodeId, NodeKind, Tree};

slotmap::new_key_type! {
    /// A view the kernel draws, from [`Kernel::add_view`].
    pub struct ViewId;
}

/// The size a view is drawn at, in cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Viewport {
    /// Columns.
    pub width: u16,
    /// Rows.
    pub height: u16,
}

struct View {
    root: NodeId,
    viewport: Viewport,
}

/// The tree of containers and the views drawn from it.
///
/// It reads no clock and does no I/O: time comes from [`Kernel::advance`]
/// and each frame goes into the buffer you pass.
#[derive(Default)]
pub struct Kernel {
    tree: Tree,
    views: SlotMap<ViewId, View>,
    now: Duration,
}

impl Kernel {
    /// A kernel with no views.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Mounts `root` as a new view. It renders on the first frame.
    pub fn add_view(&mut self, root: Element, viewport: Viewport) -> ViewId {
        let node = self.tree.add_root();
        self.tree.reconcile(node, vec![root]);
        self.views.insert(View {
            root: node,
            viewport,
        })
    }

    /// Draws `view` into `buf`: renders what's dirty, lays the view out in
    /// its viewport and draws its leaves. A view that's gone draws nothing.
    pub fn frame(&mut self, view: ViewId, buf: &mut Buffer) {
        self.render();
        let Some(view) = self.views.get(view) else {
            return;
        };
        let area = Rect::new(
            buf.area.x,
            buf.area.y,
            view.viewport.width,
            view.viewport.height,
        )
        .intersection(buf.area);
        let root = view.root;
        self.tree.layout(root, area);
        // Leaves draw only their own cells, so clear the view first or a
        // removed leaf's text would stay.
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.reset();
                }
            }
        }
        self.tree.draw(root, buf, self.now);
    }

    /// Whether something changed since the last frame.
    #[must_use]
    pub fn needs_frame(&self) -> bool {
        self.tree.has_dirty()
    }

    /// Sets the time since start, what [`DrawCx::now`] reads.
    ///
    /// [`DrawCx::now`]: crate::DrawCx::now
    pub fn advance(&mut self, now: Duration) {
        self.now = now;
    }

    /// Draws `view` at a new size from the next frame on.
    pub(crate) fn resize(&mut self, view: ViewId, viewport: Viewport) {
        if let Some(view) = self.views.get_mut(view) {
            view.viewport = viewport;
        }
    }

    /// Renders dirty components, shallowest first, until none is left.
    fn render(&mut self) {
        while let Some(id) = self.tree.take_dirty() {
            let node = self.tree.node(id);
            let NodeKind::Component { component, props } = &node.kind else {
                continue;
            };
            let mut cx = Cx::new(Rc::clone(&node.path));
            let element = component.render(&mut cx, props.as_any());
            self.tree.reconcile(id, vec![element]);
        }
    }
}
