//! Parts: named pieces of what a leaf or a container draws, and which
//! one the pointer is on.
//!
//! A leaf names a piece of its canvas with [`Canvas::part`], a container
//! names its whole rect with [`Element::part`]. Each frame the kernel
//! keeps where every part was drawn, on the screen, in the order it was
//! drawn. A click looks that up, so [`MouseEvent::hit`] says which part
//! it landed on and where inside it, and a handler doesn't work it out
//! again from its state. [`Cx::use_part`] reads where a part was drawn,
//! to place a panel beside it say.
//!
//! The list is kept from frame to frame and cleared, never freed, so a
//! steady frame allocates nothing for it.
//!
//! [`Canvas::part`]: crate::Canvas::part
//! [`Element::part`]: crate::Element::part
//! [`MouseEvent::hit`]: crate::MouseEvent::hit
//! [`Cx::use_part`]: crate::Cx::use_part

use std::cell::RefCell;

use ratatui_core::layout::{Position, Rect};

use crate::kernel::Kernel;
use crate::tree::{NodeId, Tree};
use crate::view::ViewId;

/// A part's name and which of its kind it is: `PartId::new("day", 14)`
/// for the 15th day of a month grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PartId {
    /// What kind of part it is.
    pub name: &'static str,
    /// Which one of that kind, 0 when there's only one.
    pub index: u32,
}

impl PartId {
    /// The `index`th part called `name`.
    #[must_use]
    pub const fn new(name: &'static str, index: u32) -> Self {
        Self { name, index }
    }

    /// The only part called `name`.
    #[must_use]
    pub const fn named(name: &'static str) -> Self {
        Self { name, index: 0 }
    }
}

/// The part a mouse event landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hit {
    /// Which part.
    pub part: PartId,
    /// The cells of it that showed, on the screen.
    pub rect: Rect,
    /// Where the pointer is from the part's top left. A part a scroll
    /// cut keeps counting from its own top left, the cells cut off too.
    pub local: (u16, u16),
}

/// One part as a frame drew it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drawn {
    /// The leaf that drew it, or the container it names.
    pub(crate) node: NodeId,
    pub(crate) id: PartId,
    /// The cells of it that showed, on the screen.
    pub(crate) shows: Rect,
    /// Its top left on the screen, left of or above the screen when a
    /// scroll cuts it.
    pub(crate) origin: (i32, i32),
    /// 0 under the overlays, an overlay's layer plus one in it.
    pub(crate) layer: u16,
    /// Which draw of a leaf named it, counted through the frame, so the
    /// parts one draw named can be told from another's. `None` for a
    /// container's part.
    pub(crate) draw: Option<u32>,
}

impl Drawn {
    /// The hit at `(x, y)`, which it shows.
    fn hit(&self, x: u16, y: u16) -> Hit {
        let from = |at: u16, origin: i32| u16::try_from(i32::from(at) - origin).unwrap_or(0);
        Hit {
            part: self.id,
            rect: self.shows,
            local: (from(x, self.origin.0), from(y, self.origin.1)),
        }
    }
}

thread_local! {
    /// The parts the frame being drawn recorded. A leaf may draw a kernel
    /// of its own, whose frame keeps the outer one's aside until it ends.
    static DRAWN: RefCell<Vec<Drawn>> = const { RefCell::new(Vec::new()) };
}

/// Starts a draw pass on `parts`, cleared, and gives back what the pass
/// before was recording, for [`end`].
pub(crate) fn begin(mut parts: Vec<Drawn>) -> Vec<Drawn> {
    parts.clear();
    DRAWN.with(|drawn| std::mem::replace(&mut *drawn.borrow_mut(), parts))
}

/// Forgets what the pass recorded so far, for a pass drawn again.
pub(crate) fn clear() {
    DRAWN.with(|drawn| drawn.borrow_mut().clear());
}

/// Ends the pass [`begin`] started, putting `outer` back, and gives the
/// parts it recorded.
pub(crate) fn end(outer: Vec<Drawn>) -> Vec<Drawn> {
    DRAWN.with(|drawn| std::mem::replace(&mut *drawn.borrow_mut(), outer))
}

/// Records a part the frame drew.
pub(crate) fn record(part: Drawn) {
    if part.shows.is_empty() {
        return;
    }
    DRAWN.with(|drawn| drawn.borrow_mut().push(part));
}

/// Whether `node` is `under` or inside it.
fn within(tree: &Tree, mut node: NodeId, under: NodeId) -> bool {
    loop {
        if node == under {
            return true;
        }
        match tree.get(node).and_then(|n| n.parent) {
            Some(parent) => node = parent,
            None => return false,
        }
    }
}

/// The part at `(x, y)` drawn by one of `nodes`, the one on top: the
/// highest layer, then the last drawn.
pub(crate) fn top_at(parts: &[Drawn], nodes: &[NodeId], x: u16, y: u16) -> Option<Hit> {
    let at = Position::new(x, y);
    parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.shows.contains(at) && nodes.contains(&part.node))
        .max_by_key(|(order, part)| (part.layer, *order))
        .map(|(_, part)| part.hit(x, y))
}

/// Where part `id` was drawn under `under`, the first time if it was
/// drawn more than once.
pub(crate) fn find(tree: &Tree, parts: &[Drawn], under: NodeId, id: PartId) -> Rect {
    parts
        .iter()
        .find(|part| part.id == id && within(tree, part.node, under))
        .map_or(Rect::ZERO, |part| part.shows)
}

/// Two parts one draw of a leaf named that share a cell. Parts of
/// different leaves may: a later sibling in a stack is drawn over an
/// earlier one, and the pointer finds the one on top.
#[cfg(feature = "testing")]
pub(crate) fn overlapping(parts: &[Drawn]) -> Option<(Drawn, Drawn)> {
    parts.iter().enumerate().find_map(|(i, a)| {
        a.draw?;
        parts[i + 1..]
            .iter()
            .take_while(|b| b.draw == a.draw)
            .find(|b| !a.shows.intersection(b.shows).is_empty())
            .map(|b| (*a, *b))
    })
}

impl Kernel {
    /// The parts `view`'s last frame drew, in the order it drew them.
    pub(crate) fn parts(&self, view: ViewId) -> &[Drawn] {
        self.views.get(view).map_or(&[], |view| &view.parts)
    }

    /// Notes where each part a render read with [`crate::Cx::use_part`]
    /// is now, in the pass just drawn. Each container whose part moved
    /// renders again, and says so, so the frame is drawn again before
    /// it's shown. One that isn't in the view rooted at `root`, in
    /// another view or a shared container, keeps what it read when
    /// nothing of it was drawn.
    pub(crate) fn parts_moved(&mut self, root: NodeId) -> bool {
        let mut moved = false;
        DRAWN.with(|drawn| {
            let drawn = drawn.borrow();
            let tree = &mut self.tree;
            for at in 0..tree.part_readers.len() {
                let id = tree.part_readers[at];
                let Some(node) = tree.get(id) else {
                    continue;
                };
                let elsewhere = !within(tree, id, root);
                let mut changed = false;
                for seen in 0..node.parts_seen.len() {
                    let (part, rect) = tree.node(id).parts_seen[seen];
                    let now = find(tree, &drawn, id, part);
                    if now != rect && !(elsewhere && now.is_empty()) {
                        tree.node_mut(id).parts_seen[seen].1 = now;
                        changed = true;
                    }
                }
                if changed {
                    tree.mark_dirty(id, crate::Why::Area);
                    moved = true;
                }
            }
        });
        moved
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Step, TestApp};
    use crate::{Cx, Element, PartId, Stack, Text, component};

    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn reader(cx: &mut Cx, (): &()) -> Element {
        let at = cx.use_part(PartId::named("word"));
        let width = cx.use_area().width;
        Stack::new()
            .child(
                Element::from(Text::new(format!("{width} {}", at.x))).part(PartId::named("word")),
            )
            .into()
    }

    #[test]
    fn a_reader_rendered_again_is_listed_once() {
        let mut t = TestApp::new(component(reader, ())).size(20, 1);
        t.frame();
        for width in [12, 16, 10, 18] {
            t.apply(Step::Resize(width, 1));
        }
        assert_eq!(t.with(|k| k.tree.part_readers.len()), 1);
    }
}
