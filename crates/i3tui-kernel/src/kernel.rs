//! The kernel: views of a tree, rendered, laid out and drawn a frame at a time.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};
use slotmap::SlotMap;

use crate::cx::Cx;
use crate::draw::Text;
use crate::element::Element;
use crate::hooks::{self, StoreId};
use crate::tree::{NodeId, NodeKind, Tree};

/// How many times a container may render in one frame. One that sets its
/// own state on every render would loop forever, so past this it shows
/// an error instead.
const MAX_PASSES: u32 = 50;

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
pub struct Kernel {
    tree: Tree,
    views: SlotMap<ViewId, View>,
    now: Duration,
    /// Where hooks keep their slots, see [`hooks`].
    store: StoreId,
}

impl Default for Kernel {
    fn default() -> Self {
        Self {
            tree: Tree::default(),
            views: SlotMap::with_key(),
            now: Duration::ZERO,
            store: hooks::new_store(),
        }
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        hooks::drop_store(self.store);
    }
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
        self.drop_removed();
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
            || hooks::with_store(self.store, |store| !store.dirty.is_empty()).unwrap_or(false)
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

    /// Renders since mount of the container at `path`, `None` when
    /// there's none.
    pub(crate) fn renders(&self, path: &str) -> Option<usize> {
        self.tree.find(path).map(|id| self.tree.node(id).renders)
    }

    /// Whether a container is mounted at `path`.
    pub(crate) fn mounted(&self, path: &str) -> bool {
        self.tree.find(path).is_some()
    }

    /// Renders dirty components, shallowest first, until none is left. A
    /// state write during a render dirties its node for another pass.
    fn render(&mut self) {
        let mut passes: HashMap<NodeId, u32> = HashMap::new();
        loop {
            self.take_writes();
            let Some(id) = self.tree.take_dirty() else {
                break;
            };
            let node = self.tree.node(id);
            let NodeKind::Component { component, props } = &node.kind else {
                continue;
            };
            let (component, props) = (Rc::clone(component), Rc::clone(props));
            let path = Rc::clone(&node.path);
            let pass = passes.entry(id).or_default();
            *pass += 1;
            let element = if *pass > MAX_PASSES {
                render_loop()
            } else {
                let mut cx = Cx::new(path, self.store, id);
                let element = component.render(&mut cx, props.as_any());
                cx.finish();
                self.tree.node_mut(id).renders += 1;
                element
            };
            self.tree.reconcile(id, vec![element]);
            self.drop_removed();
        }
    }

    /// Moves nodes dirtied by state writes onto the tree's dirty list.
    fn take_writes(&mut self) {
        let dirty = hooks::with_store(self.store, |store| std::mem::take(&mut store.dirty))
            .unwrap_or_default();
        for id in dirty {
            self.tree.mark_dirty(id);
        }
    }

    /// Drops the hook slots of removed nodes.
    fn drop_removed(&mut self) {
        let removed = self.tree.take_removed();
        if removed.is_empty() {
            return;
        }
        let slots = hooks::with_store(self.store, |store| {
            removed
                .into_iter()
                .filter_map(|id| store.hooks.remove(id))
                .collect::<Vec<_>>()
        });
        // Dropped after the store's borrow, as a value's Drop may use a
        // hook handle.
        drop(slots);
    }
}

/// What a container shows in place of its output once it's rendered
/// [`MAX_PASSES`] times in a frame. Red stands in for the theme's danger
/// style, there's no theme yet.
fn render_loop() -> Element {
    Text::new("render loop")
        .style(Style::default().fg(Color::Red))
        .into()
}
