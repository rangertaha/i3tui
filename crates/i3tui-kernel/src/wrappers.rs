//! Error boundaries, focus scopes and keep-alive.
//!
//! Every container is its own error boundary: a panic in its render, its
//! callbacks, effects or bus handlers is caught and shown in its own box,
//! and the rest of the app keeps going. [`ErrorBoundary`] is for a group
//! that should fail together. The kernel never touches the process panic
//! hook, so whether a panic prints is the host's call.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};

use crate::draw::{Draw, DrawCx, Text};
use crate::element::{Element, ElementKind, Stack};
use crate::hooks::with_store;
use crate::instrument::{Level, Origin, Why};
use crate::kernel::Kernel;
use crate::layout::{LayoutRef, Limits, Size};
use crate::tree::{NodeId, NodeKind, Tree};

/// Runs `f`, giving back the first line of its panic message if it panics.
pub(crate) fn guard<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| message(&*payload))
}

/// The first line of a panic's message, or `panicked` when it isn't text.
pub(crate) fn message(payload: &(dyn Any + Send)) -> String {
    let text = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
    text.and_then(|text| text.lines().next())
        .filter(|line| !line.is_empty())
        .unwrap_or("panicked")
        .to_owned()
}

/// A failure as it's drawn: `ERROR` and the message in red. The word says
/// it without colour, where a glyph wouldn't. Red stands in for the
/// theme's danger style.
pub(crate) fn failure(message: &str) -> Text {
    Text::new(format!("ERROR {message}")).style(Style::default().fg(Color::Red))
}

/// What [`ErrorBoundary`] shows when it has no fallback of its own.
fn shows_failure(message: &str) -> Element {
    failure(message).into()
}

/// Clears `rect` and draws `message` there as a failure.
pub(crate) fn draw_failure(rect: Rect, buf: &mut Buffer, message: &str, cx: &DrawCx) {
    let rect = rect.intersection(buf.area);
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.reset();
            }
        }
    }
    failure(message).draw(rect, buf, cx);
}

/// What an [`ErrorBoundary`] node keeps.
pub(crate) struct Boundary {
    pub(crate) fallback: fn(&str) -> Element,
    /// What failed below it. Kept while the fallback shows, so a new
    /// fallback gets the same message; a new key mounts a new boundary.
    pub(crate) caught: Option<String>,
    /// The fallback is mounted in place of its child.
    pub(crate) showing: bool,
}

/// Shows a fallback in place of its child when anything under it fails,
/// so a group of containers fails together. It keeps showing it until
/// its key changes, which mounts its child again.
pub struct ErrorBoundary {
    child: Element,
    fallback: fn(&str) -> Element,
}

impl ErrorBoundary {
    /// A boundary around `child`, showing the failure in red until a
    /// fallback is set.
    #[must_use]
    pub fn new(child: impl Into<Element>) -> Self {
        Self {
            child: child.into(),
            fallback: shows_failure,
        }
    }

    /// What it shows when something under it fails, given the first line
    /// of the panic message.
    #[must_use]
    pub fn fallback(mut self, f: fn(&str) -> Element) -> Self {
        self.fallback = f;
        self
    }
}

impl From<ErrorBoundary> for Element {
    fn from(boundary: ErrorBoundary) -> Self {
        let mut el = Self::new(ElementKind::Container {
            name: "ErrorBoundary",
            layout: LayoutRef::stack(),
            provides: None,
            children: vec![boundary.child],
        });
        el.attrs.boundary = Some(boundary.fallback);
        el
    }
}

/// Keeps Tab inside its child once focus is in it, the same as
/// [`Element::focus_scope`].
pub struct FocusScope {
    child: Element,
}

impl FocusScope {
    /// A focus scope around `child`.
    #[must_use]
    pub fn new(child: impl Into<Element>) -> Self {
        Self {
            child: child.into(),
        }
    }
}

impl From<FocusScope> for Element {
    fn from(scope: FocusScope) -> Self {
        one(scope.child).focus_scope()
    }
}

/// Keeps its child mounted and its ticks, posts and effects running
/// while it's hidden, even under a container that set
/// [`Element::pause_when_hidden`].
pub struct KeepAlive {
    child: Element,
    hidden: bool,
}

impl KeepAlive {
    /// Keeps `child` alive while hidden.
    #[must_use]
    pub fn new(child: impl Into<Element>) -> Self {
        Self {
            child: child.into(),
            hidden: false,
        }
    }

    /// Hides it when `hidden`, the same as [`Element::hidden`].
    #[must_use]
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }
}

impl From<KeepAlive> for Element {
    fn from(keep: KeepAlive) -> Self {
        let mut el = one(keep.child);
        el.attrs.keep_alive = true;
        el.attrs.hidden |= keep.hidden;
        el
    }
}

/// `el`, or a fragment put in a stack: a fragment's own flags don't
/// survive flattening.
fn one(el: Element) -> Element {
    match el.kind {
        ElementKind::Fragment(children) => {
            let mut stack = Stack::new();
            for child in children {
                stack = stack.child(child);
            }
            let mut wrapped = Element::from(stack);
            wrapped.key = el.key;
            wrapped.attrs = el.attrs;
            wrapped
        }
        _ => el,
    }
}

impl Element {
    /// Pauses ticks, posts and effects in this container and under it
    /// while it's hidden. Its state is kept either way. A [`KeepAlive`]
    /// under it keeps running.
    #[must_use]
    pub fn pause_when_hidden(mut self) -> Self {
        self.attrs.pause_when_hidden = true;
        self
    }
}

impl Tree {
    /// Who a callback on node `id` is charged to: the component whose
    /// render made it, the nearest one above. The node itself when no
    /// component is above it.
    pub(crate) fn owner(&self, id: NodeId) -> NodeId {
        let mut at = self.get(id).and_then(|node| node.parent);
        while let Some(above) = at {
            let Some(node) = self.get(above) else {
                break;
            };
            if matches!(node.kind, NodeKind::Component { .. }) {
                return above;
            }
            at = node.parent;
        }
        id
    }

    /// Whether node `id`'s ticks, posts and effects wait: something above
    /// it failed, or it's in a hidden container that pauses when hidden
    /// with no [`KeepAlive`] in between. A failed node's own ticks and
    /// posts still come, they're how it retries.
    pub(crate) fn paused(&self, id: NodeId) -> bool {
        let mut kept = false;
        let mut own = true;
        let mut at = Some(id);
        while let Some(node) = at.and_then(|id| self.get(id)) {
            if !own && node.failed.is_some() {
                return true;
            }
            kept |= node.keep_alive;
            if !kept && node.hidden && node.pause_when_hidden {
                return true;
            }
            own = false;
            at = node.parent;
        }
        false
    }

    /// Whether component `id` waits to render: it or a container above
    /// it is hidden, or got no room from a layout though it wants some,
    /// a background tab say, with no [`KeepAlive`] in between.
    ///
    /// No room counts only outside shared containers, where each
    /// placement lays them out again. One that wants no room, nothing
    /// to show yet, still renders, or it could never grow.
    pub(crate) fn asleep(&self, id: NodeId) -> bool {
        let mut kept = false;
        let mut empty = None;
        let mut top = id;
        let mut at = Some(id);
        while let Some(node) = at.and_then(|id| self.get(id)) {
            let here = at.unwrap_or(id);
            kept |= node.keep_alive;
            if !kept {
                if node.hidden {
                    return true;
                }
                if empty.is_none() && self.no_room(here) {
                    empty = Some(here);
                }
            }
            top = here;
            at = node.parent;
        }
        let Some(empty) = empty else {
            return false;
        };
        !self.holders.contains_key(&top) && self.wants_room(empty)
    }

    /// Whether `id` was laid out with no room while its parent had some.
    fn no_room(&self, id: NodeId) -> bool {
        let Some(node) = self.get(id) else {
            return false;
        };
        node.arranged.is_some()
            && node.rect.is_empty()
            && node.shown.is_none()
            && node
                .parent
                .and_then(|parent| self.get(parent))
                .is_some_and(|parent| !parent.rect.is_empty())
    }

    /// Whether `id` would take room inside its parent's rect.
    fn wants_room(&self, id: NodeId) -> bool {
        let Some(parent) = self.get(id).and_then(|node| node.parent) else {
            return false;
        };
        let area = self.node(parent).rect;
        let limits = Limits {
            min: Size::default(),
            max: Size {
                width: area.width,
                height: area.height,
            },
        };
        let size = self.measure(id, limits);
        size.width > 0 && size.height > 0
    }

    /// Puts dirty component `id` aside until it shows.
    pub(crate) fn defer(&mut self, id: NodeId) {
        let node = self.node_mut(id);
        if !node.deferred {
            node.deferred = true;
            let why = node.why;
            self.deferred.push((id, why));
        }
    }

    /// Queues the components put aside that show now. Quick when nothing
    /// showed since the last call.
    pub(crate) fn wake(&mut self) {
        if !self.showed {
            return;
        }
        self.showed = false;
        if self.deferred.is_empty() {
            return;
        }
        let deferred = std::mem::take(&mut self.deferred);
        for (id, why) in deferred {
            if self.get(id).is_none() {
                continue;
            }
            if self.asleep(id) {
                self.deferred.push((id, why));
                continue;
            }
            self.node_mut(id).deferred = false;
            self.mark_dirty(id, why.unwrap_or(Why::State));
        }
    }

    /// The nearest [`ErrorBoundary`] above `id` that can still catch, `None`
    /// when there's none. One showing its fallback already can't, as then
    /// the fallback itself failed, so the failure goes on up to the group
    /// round it.
    fn boundary_above(&self, id: NodeId) -> Option<NodeId> {
        let mut at = self.get(id).and_then(|node| node.parent);
        while let Some(above) = at {
            let node = self.get(above)?;
            if let Some(boundary) = &node.boundary
                && !boundary.showing
            {
                return Some(above);
            }
            at = node.parent;
        }
        None
    }
}

impl Kernel {
    /// Charges a panic to node `id`: the nearest [`ErrorBoundary`] above
    /// takes it, else the node shows it in its own box. Quiet when the
    /// node is gone.
    pub(crate) fn fail(&mut self, id: NodeId, message: String) {
        let Some(node) = self.tree.get(id) else {
            return;
        };
        // Recorded where it was caught, whoever shows it.
        let instr = &self.tree.instr;
        let level = instr.level(node.level);
        if level != Level::Off {
            instr.container(&node.path, |m| m.failures += 1);
            instr.failed(level, Origin::Container(node.path.to_string()), &message);
        }
        if let Some(at) = self.tree.boundary_above(id) {
            if let Some(boundary) = self.tree.node_mut(at).boundary.as_mut()
                && boundary.caught.is_none()
            {
                boundary.caught = Some(message);
                self.tree.caught.push(at);
            }
            return;
        }
        let node = self.tree.node_mut(id);
        // The same failure again changes nothing to draw.
        if node.failed.as_ref() != Some(&message) {
            node.failed = Some(message);
            self.tree.touch(id);
        }
    }

    /// Charges what callbacks made by `use_callback` caught.
    pub(crate) fn take_failures(&mut self) {
        let failures =
            with_store(self.store, |store| std::mem::take(&mut store.failures)).unwrap_or_default();
        for (id, message) in failures {
            self.fail(id, message);
        }
    }

    /// Mounts the fallback of each boundary that caught a failure.
    pub(crate) fn apply_caught(&mut self) {
        for at in std::mem::take(&mut self.tree.caught) {
            let Some(boundary) = self.tree.get_mut(at).and_then(|n| n.boundary.as_mut()) else {
                continue;
            };
            let Some(message) = boundary.caught.clone() else {
                continue;
            };
            boundary.showing = true;
            let fallback = boundary.fallback;
            let el = guard(|| fallback(&message)).unwrap_or_else(|again| shows_failure(&again));
            // The fallback mounts fresh. Kept in place of a child equal to
            // it, it would be the failed node, never rendered again.
            self.tree.reconcile(at, Vec::new());
            self.drop_removed();
            self.tree.reconcile(at, vec![el]);
            self.tree.touch(at);
            self.drop_removed();
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Makes the next frame panic in the kernel's own code.
    static FAULT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Makes the next frame or event panic in the kernel's own code.
#[cfg(all(test, feature = "instrument"))]
pub(crate) fn arm_fault() {
    FAULT.with(|f| f.set(true));
}

/// Panics once after [`FAULT`] is set, standing in for a kernel bug.
#[cfg(test)]
pub(crate) fn fault() {
    assert!(!FAULT.with(|f| f.replace(false)), "kernel fault");
}

#[cfg(test)]
mod tests {
    use super::{FAULT, guard, message};
    use crate::testing::TestApp;
    use crate::{Stack, Text};

    #[test]
    fn the_root_net_catches_a_kernel_panic_and_the_next_frame_recovers() {
        let mut t = TestApp::new(Stack::new().child(Text::new("fine")).into()).size(20, 1);
        FAULT.with(|f| f.set(true));
        let framed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.frame()));
        // A debug build raises it again after the frame is drawn, a
        // release build keeps going.
        assert_eq!(framed.is_err(), cfg!(debug_assertions));
        assert_eq!(t.screen(), "ERROR kernel fault");
        assert_eq!(
            t.with(|k| k.crashed.clone()),
            Some("kernel fault".to_owned())
        );
        t.frame();
        assert_eq!(t.screen(), "fine");
        assert_eq!(t.with(|k| k.crashed.clone()), None);
    }

    #[test]
    fn a_message_keeps_its_first_line() {
        assert_eq!(message(&"one\ntwo"), "one");
        assert_eq!(message(&String::from("owned")), "owned");
        assert_eq!(message(&7u8), "panicked");
        assert_eq!(message(&""), "panicked");
    }

    #[test]
    fn guard_gives_back_the_value_or_the_message() {
        assert_eq!(guard(|| 3), Ok(3));
        assert_eq!(guard(|| -> u8 { panic!("no") }), Err("no".to_owned()));
    }
}
