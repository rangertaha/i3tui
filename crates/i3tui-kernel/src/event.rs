//! Input events and the callbacks that handle them. The kernel has its
//! own types so it never depends on a terminal library, the runner
//! converts.

use std::ops::{BitOr, BitOrAssign};
use std::rc::Rc;

use ratatui_core::layout::Rect;

use crate::element::Element;
use crate::instrument::{Link, SpanKind};
use crate::kernel::{Kernel, ViewId, Viewport};
#[cfg(test)]
use crate::testing::plant::{Fault, planted};
use crate::tree::{Node, NodeId, Tree};
use crate::wrappers::guard;

/// What the runner hands the kernel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A key pressed.
    Key(KeyEvent),
    /// A click, scroll, drag or move.
    Mouse(MouseEvent),
    /// Text pasted in one go.
    Paste(String),
    /// The terminal changed size.
    Resize(Viewport),
    /// The terminal window got focus.
    FocusGained,
    /// The terminal window lost focus.
    FocusLost,
}

/// Modifier keys held down, combined with `|`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods(pub u8);

impl Mods {
    /// No modifier.
    pub const NONE: Self = Self(0);
    /// Shift.
    pub const SHIFT: Self = Self(1);
    /// Control.
    pub const CTRL: Self = Self(1 << 1);
    /// Alt, or Option on a Mac.
    pub const ALT: Self = Self(1 << 2);
    /// Super, the Windows or Command key.
    pub const SUPER: Self = Self(1 << 3);

    /// Whether every modifier in `other` is held.
    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether none is held.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl BitOr for Mods {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for Mods {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

/// A key on the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCode {
    /// A character, `Char('a')` or `Char('A')`.
    Char(char),
    /// Enter or Return.
    Enter,
    /// Escape.
    Esc,
    /// Tab.
    Tab,
    /// Shift+Tab, as most terminals send it.
    BackTab,
    /// Backspace.
    Backspace,
    /// Delete.
    Delete,
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Insert.
    Insert,
    /// A function key, `F(1)` for F1.
    F(u8),
}

/// Given with a [`Provider`](crate::Provider) by a host that keeps its own
/// keys before it sends one on, a tiling pane's manager say: a key that
/// gets here, Alt held or not, is the tree's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HandedKeys;

/// A key press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    /// The key.
    pub code: KeyCode,
    /// Modifiers held with it.
    pub mods: Mods,
    /// How many presses this stands for. Held keys that arrive faster
    /// than frames are drawn come as one event, so a handler that moves
    /// a cursor moves it this many times.
    pub repeat: u16,
}

impl KeyEvent {
    /// One press of `code` with `mods`.
    #[must_use]
    pub fn new(code: KeyCode, mods: Mods) -> Self {
        Self {
            code,
            mods,
            repeat: 1,
        }
    }
}

impl From<KeyCode> for KeyEvent {
    fn from(code: KeyCode) -> Self {
        Self::new(code, Mods::NONE)
    }
}

/// What the mouse did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseKind {
    /// A button went down, a click.
    Down,
    /// A button came up.
    Up,
    /// Moved with a button down.
    Drag,
    /// The wheel rolled up.
    ScrollUp,
    /// The wheel rolled down.
    ScrollDown,
    /// Moved with no button down.
    Move,
}

/// Which mouse button a press, release or drag is of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MouseButton {
    /// The main button, and what a wheel turn or a move says.
    #[default]
    Left,
    /// The second button, for a context menu.
    Right,
    /// The wheel pressed.
    Middle,
}

/// A mouse event at a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MouseEvent {
    /// What happened.
    pub kind: MouseKind,
    /// The button it's of. `Left` for a wheel turn or a move.
    pub button: MouseButton,
    /// Column, from 0.
    pub x: u16,
    /// Row, from 0.
    pub y: u16,
    /// Modifiers held with it.
    pub mods: Mods,
    /// How many scroll steps this stands for, 1 for anything else.
    pub repeat: u16,
    /// The rect of the container whose handler gets it, in screen cells.
    /// The kernel sets it for each handler, a runner leaves it empty.
    pub area: Rect,
    /// The part it's on, of those the last frame drew in the handler's
    /// container and what's inside it, the one on top. See
    /// [`crate::Canvas::part`]. The kernel sets it for each handler.
    pub hit: Option<crate::Hit>,
}

impl MouseEvent {
    /// One `kind` at `(x, y)` with no modifier.
    #[must_use]
    pub fn new(kind: MouseKind, x: u16, y: u16) -> Self {
        Self {
            kind,
            button: MouseButton::Left,
            x,
            y,
            mods: Mods::NONE,
            repeat: 1,
            area: Rect::ZERO,
            hit: None,
        }
    }

    /// The same event, of `button`.
    #[must_use]
    pub fn with_button(mut self, button: MouseButton) -> Self {
        self.button = button;
        self
    }

    /// Where it is inside [`MouseEvent::area`], counted from its top left
    /// cell, `None` when it's outside.
    #[must_use]
    pub fn local(&self) -> Option<(u16, u16)> {
        let inside = self
            .area
            .contains(ratatui_core::layout::Position::new(self.x, self.y));
        inside.then(|| (self.x - self.area.x, self.y - self.area.y))
    }
}

/// How soon a second press on the same cell makes a double click.
pub(crate) const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(500);

/// What a callback says about an event: `Yes` stops it, `No` lets it go
/// on to the parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handled {
    /// Handled, it goes no further.
    Yes,
    /// Not handled, the parent gets it next.
    No,
}

impl Handled {
    /// Handled, by a component at its edge: a move key that had nowhere to
    /// go in it, `j` on a list's last row say. The focus goes on that way
    /// through the tree, as i3's does, unless the tree's keys are off
    /// ([`crate::Kernel::set_tree_keys`]). A component whose state didn't
    /// change and that called nothing needn't say so.
    #[must_use]
    pub fn edge() -> Self {
        crate::hooks::say(crate::hooks::Said::Edge);
        Self::Yes
    }

    /// Handled, and the focus stays, though nothing changed: `l` on a row
    /// with nothing to unfold, say.
    #[must_use]
    pub fn stay() -> Self {
        crate::hooks::say(crate::hooks::Said::Stay);
        Self::Yes
    }
}

/// A callback for events of type `E`, kept on a node.
pub(crate) type Handler<E> = Rc<dyn Fn(&E) -> Handled>;

impl Element {
    /// Runs `f` on keys while focus is on this container or under it.
    /// `Handled::No` passes the key to the parent.
    #[must_use]
    pub fn on_key(mut self, f: impl Fn(&KeyEvent) -> Handled + 'static) -> Self {
        self.attrs.on_key = Some(Rc::new(f));
        self
    }

    /// Runs `f` on keys while focus is on this container or under it,
    /// before the focused container hears them. Captures run from the
    /// root down, so an outer container's keys, a window manager's say,
    /// win over a focused input or terminal that would take every key.
    /// `Handled::Yes` stops the key there, and nothing under it or on
    /// the way back up hears it. `Handled::No` passes it on down.
    #[must_use]
    pub fn on_key_capture(mut self, f: impl Fn(&KeyEvent) -> Handled + 'static) -> Self {
        self.attrs.on_key_capture = Some(Rc::new(f));
        self
    }

    /// Runs `f` on a key nothing on focus's way took: not the focused
    /// container, nor its parents, nor Tab. It's for a key that belongs
    /// to the whole app wherever focus is, `:` to a footer's command
    /// line say, which a focused input still types as it takes every
    /// character first. Each such container shown in the view hears it,
    /// in tree order, until one says `Handled::Yes`; after them the
    /// modules' keymaps do. Behind an open modal none hear it.
    #[must_use]
    pub fn on_key_unhandled(mut self, f: impl Fn(&KeyEvent) -> Handled + 'static) -> Self {
        self.attrs.on_key_unhandled = Some(Rc::new(f));
        self
    }

    /// Runs `f` when a mouse button goes down over this container or
    /// under it. `Handled::No` passes the click to the parent.
    #[must_use]
    pub fn on_click(mut self, f: impl Fn(&MouseEvent) -> Handled + 'static) -> Self {
        self.attrs.on_click = Some(Rc::new(f));
        self
    }

    /// Runs `f` on a second press on the same cell within half a second
    /// of the first, after the second press's `on_click`, as time goes by
    /// [`Kernel::advance`]. `Handled::No` passes it to the parent.
    #[must_use]
    pub fn on_double_click(mut self, f: impl Fn(&MouseEvent) -> Handled + 'static) -> Self {
        self.attrs.on_double_click = Some(Rc::new(f));
        self
    }

    /// Calls `f` with `true` when the pointer comes onto this container or
    /// under it, and `false` when it leaves. It goes by the mouse events
    /// the runner sends, so the terminal must report moves. A shown modal
    /// covers what's behind it.
    #[must_use]
    pub fn on_hover(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.attrs.on_hover = Some(Rc::new(f));
        self
    }

    /// Runs `f` on text pasted while focus is on this container or under
    /// it. `Handled::No` passes it to the parent.
    #[must_use]
    pub fn on_paste(mut self, f: impl Fn(&str) -> Handled + 'static) -> Self {
        self.attrs.on_paste = Some(Rc::new(f));
        self
    }

    /// Runs `f` on every mouse event over this container or under it:
    /// presses, releases, drags, scrolls and moves, `kind` tells them
    /// apart. `Handled::No` passes the event to the parent.
    #[must_use]
    pub fn on_mouse(mut self, f: impl Fn(&MouseEvent) -> Handled + 'static) -> Self {
        self.attrs.on_mouse = Some(Rc::new(f));
        self
    }
}

impl Tree {
    /// Where `trail[at]` shows on screen, `trail` being what a click hit,
    /// deepest first. A scrolling container's row is laid out at its own
    /// origin, so each row above it moves the rect to where it shows.
    pub(crate) fn screen_rect(&self, trail: &[NodeId], at: usize) -> Rect {
        let Some(mut rect) = trail.get(at).and_then(|id| self.get(*id)).map(|n| n.rect) else {
            return Rect::ZERO;
        };
        for id in &trail[at..] {
            if let Some(shown) = self.get(*id).and_then(|node| node.shown) {
                rect.x = rect
                    .x
                    .saturating_sub(shown.from.0)
                    .saturating_add(shown.on.x);
                rect.y = rect
                    .y
                    .saturating_sub(shown.from.1)
                    .saturating_add(shown.on.y);
            }
        }
        rect
    }

    /// The handlers `pick` finds on `from` and each of its ancestors,
    /// nearest first, each with its node. Taken out before any runs, so a handler is free to
    /// do anything.
    /// It stops after `last` when given, so nothing behind a modal hears.
    pub(crate) fn handlers<E: ?Sized>(
        &self,
        trail: &[NodeId],
        last: Option<NodeId>,
        pick: impl Fn(&Node) -> Option<&Handler<E>>,
    ) -> Vec<(NodeId, Handler<E>)> {
        let mut found = Vec::new();
        for id in trail {
            let Some(node) = self.get(*id) else {
                break;
            };
            found.extend(pick(node).map(|handler| (*id, Rc::clone(handler))));
            if Some(*id) == last {
                break;
            }
        }
        found
    }
}

impl Kernel {
    /// Runs `handlers` in order until one handles `event`. One that
    /// panics is charged to its node's owner and counts as handled.
    pub(crate) fn bubble_through<E: ?Sized>(
        &mut self,
        handlers: &[(NodeId, Handler<E>)],
        event: &E,
    ) -> Handled {
        for (id, handler) in handlers {
            if self.run_handler(*id, || handler(event)) == Handled::Yes {
                return Handled::Yes;
            }
        }
        Handled::No
    }

    /// Runs mouse `handlers` found up `trail` in order until one handles
    /// `mouse`, each given its own node's rect.
    pub(crate) fn bubble_at(
        &mut self,
        view: ViewId,
        trail: &[NodeId],
        handlers: &[(NodeId, Handler<MouseEvent>)],
        mut mouse: MouseEvent,
    ) -> Handled {
        for (id, handler) in handlers {
            let at = trail.iter().position(|t| t == id).unwrap_or(0);
            mouse.area = self.tree.screen_rect(trail, at);
            mouse.hit = crate::parts::top_at(self.parts(view), &trail[..=at], mouse.x, mouse.y);
            if self.run_handler(*id, || handler(&mouse)) == Handled::Yes {
                return Handled::Yes;
            }
        }
        Handled::No
    }

    /// Runs `handler`, a callback on node `id`. A panic is charged to the
    /// node's owner and counts as handled.
    pub(crate) fn run_handler(&mut self, id: NodeId, handler: impl FnOnce() -> Handled) -> Handled {
        let span = self.tree.get(id).map(|node| {
            let instr = &self.tree.instr;
            instr.span(
                instr.level(node.level),
                &node.path,
                SpanKind::Event,
                None,
                Link::Enclosing,
            )
        });
        let answer = guard(handler);
        if let Some(span) = span {
            if answer != Ok(Handled::No) {
                span.note(|m| m.events += 1);
            }
            drop(span);
        }
        match answer {
            Ok(answer) => answer,
            Err(message) => {
                let owner = self.tree.owner(id);
                self.fail(owner, message);
                Handled::Yes
            }
        }
    }
}

/// Whether repeats of `code` may merge. Only keys that move or delete do,
/// as a handler can do them `repeat` times. Typed characters, Enter and
/// Tab each count on their own.
fn merges(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::Up
            | KeyCode::Down
            | KeyCode::Left
            | KeyCode::Right
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::Backspace
            | KeyCode::Delete
    )
}

/// Adds `next` into `into` when they're the same navigation key, or a
/// scroll the same way at the same cell. Says whether it did.
fn merge(into: &mut Event, next: &Event) -> bool {
    match (into, next) {
        (Event::Key(a), Event::Key(b))
            if merges(a.code) && a.code == b.code && a.mods == b.mods =>
        {
            a.repeat = a.repeat.saturating_add(b.repeat);
            true
        }
        (Event::Mouse(a), Event::Mouse(b))
            if matches!(a.kind, MouseKind::ScrollUp | MouseKind::ScrollDown)
                && (a.kind, a.x, a.y, a.mods) == (b.kind, b.x, b.y, b.mods) =>
        {
            a.repeat = a.repeat.saturating_add(b.repeat);
            true
        }
        _ => false,
    }
}

impl Kernel {
    /// Handles one event in `view`. A key goes to the focused container
    /// and up its ancestors, a mouse event to the container under the
    /// pointer and up. What callbacks change shows on the next frame.
    ///
    /// An event that comes after one that changed state, in a batch read
    /// before a frame, goes where it would a frame later: what changed is
    /// rendered first, so a key right after the one that opened a modal
    /// goes into the modal, not behind it.
    pub fn event(&mut self, view: ViewId, event: Event) {
        // The last net: callbacks are caught where they run, so a panic
        // here is the kernel's own.
        let handled = guard(|| {
            #[cfg(test)]
            crate::wrappers::fault();
            if self.has_changes() {
                self.render();
            }
            self.input_view = Some(view);
            match event {
                Event::Key(key) => self.key(view, &key),
                Event::Mouse(mouse) => self.mouse(view, mouse),
                Event::Paste(text) => self.paste(view, &text),
                Event::Resize(viewport) => self.resize(view, viewport),
                Event::FocusGained => self.window_focus(view, true),
                Event::FocusLost => self.window_focus(view, false),
            }
            // A callback may have asked for focus, and so may a handler of
            // what callbacks emitted.
            self.take_focus_requests();
            self.deliver_raised();
            self.take_focus_requests();
            self.take_failures();
        });
        self.input_view = None;
        if let Err(message) = handled {
            // The next frame clears `crashed`, the record stays.
            self.tree.instr.crashed(&message);
            self.crashed = Some(message.clone());
            crate::kernel::reraise(message);
        }
    }

    /// Whether something changed since the last render.
    pub(crate) fn has_changes(&self) -> bool {
        self.tree.has_dirty()
            || crate::hooks::with_store(self.store, |store| !store.dirty.is_empty())
                .unwrap_or(false)
    }

    /// Handles `events` in order, as one batch read before a frame.
    /// Repeats of the same key, and scrolls the same way at the same
    /// cell, merge into one event with their count in `repeat`.
    pub fn events(&mut self, view: ViewId, events: impl IntoIterator<Item = Event>) {
        let mut pending: Option<Event> = None;
        for event in events {
            if let Some(held) = &mut pending
                && merge(held, &event)
            {
                continue;
            }
            if let Some(held) = pending.replace(event) {
                self.event(view, held);
            }
        }
        if let Some(held) = pending {
            self.event(view, held);
        }
    }

    /// Adds a keymap of module `module`, for keys no container handled.
    pub(crate) fn add_fallback(
        &mut self,
        module: &'static str,
        f: impl Fn(&KeyEvent) -> Handled + 'static,
    ) {
        self.fallbacks.push((module, Rc::new(f)));
    }

    /// Runs the modules' keymaps in order until one handles `key`. One
    /// that panics counts as handled. It has no box to show in, so it's
    /// recorded by module name.
    fn fall_back(&mut self, key: &KeyEvent) -> Handled {
        let fallbacks = self.fallbacks.clone();
        for (module, handler) in fallbacks {
            match guard(|| handler(key)) {
                Ok(Handled::No) => {}
                Ok(Handled::Yes) => return Handled::Yes,
                Err(message) => {
                    self.tree.instr.module_failed(module, &message);
                    return Handled::Yes;
                }
            }
        }
        Handled::No
    }

    /// Where a key or paste starts in `view`, and the last container it
    /// may reach: an open modal gets them all, and they stop at it.
    /// Gives the trail from where it starts up through the view's root.
    pub(crate) fn typing_target(&self, view: ViewId) -> Option<(Vec<NodeId>, Option<NodeId>)> {
        let from = self.key_target(view)?;
        let root = Some(self.views.get(view)?.root);
        let modal = self.top_modal(view);
        // Up the way focus came, through the placement it was reached by.
        let focus = &self.views.get(view)?.focus;
        let trail = if focus.trail.first() == Some(&from)
            && focus.trail.iter().all(|id| self.tree.get(*id).is_some())
        {
            focus.trail.clone()
        } else {
            self.tree.trail(root, from)
        };
        match modal {
            Some(modal) if !trail.contains(&modal) => {
                Some((self.tree.trail(root, modal), Some(modal)))
            }
            _ => Some((trail, modal)),
        }
    }

    fn paste(&mut self, view: ViewId, text: &str) {
        let Some((from, last)) = self.typing_target(view) else {
            return;
        };
        let handlers = self.tree.handlers(&from, last, |node| node.on_paste());
        self.bubble_through(&handlers, text);
    }

    fn key(&mut self, view: ViewId, key: &KeyEvent) {
        let mut key = *key;
        let pressed = key.repeat;
        if self.before_key(view, &mut key) == Handled::Yes {
            return;
        }
        let key = &key;
        let Some((from, modal)) = self.typing_target(view) else {
            return;
        };
        if self.capture_key(&from, modal, key) == Handled::Yes {
            return;
        }
        let before = self.before_action(view, key, pressed);
        self.took = None;
        let normal = self.key_mode(view) == crate::KeyMode::Normal;
        let changes = crate::hooks::changes_noted();
        let _ = crate::hooks::take_said();
        let bubbled = self.bubble_key(&from, modal, key);
        let said = crate::hooks::take_said();
        let still = crate::hooks::changes_noted() == changes;
        let took = self.took.take();
        self.note_action(view, key, before, took);
        if bubbled == Handled::Yes {
            if let Some((node, key)) = took.filter(|_| normal)
                && match said {
                    crate::hooks::Said::Nothing => still && self.names_move(node, &key),
                    crate::hooks::Said::Edge => true,
                    crate::hooks::Said::Stay => false,
                }
            {
                self.leave_edge(view, &key);
            }
            return;
        }
        let back =
            key.code == KeyCode::BackTab || (key.code == KeyCode::Tab && key.mods == Mods::SHIFT);
        if back || (key.code == KeyCode::Tab && key.mods.is_empty()) {
            for _ in 0..key.repeat {
                self.tab(view, !back);
            }
            return;
        }
        if modal.is_none()
            && (self.unhandled_key(view, key) == Handled::Yes
                || self.fall_back(key) == Handled::Yes)
        {
            return;
        }
        // Last, moving round the tree: in a modal too, inside it.
        let _ = self.nav_key(view, key);
    }

    /// Offers `key`, which nothing on focus's way took, to each container
    /// shown in `view` with an [`Element::on_key_unhandled`], in tree
    /// order, until one takes it.
    fn unhandled_key(&mut self, view: ViewId, key: &KeyEvent) -> Handled {
        let Some(root) = self.views.get(view).map(|view| view.root) else {
            return Handled::No;
        };
        let mut handlers: Vec<(NodeId, Handler<KeyEvent>)> = self
            .tree
            .nodes()
            .filter_map(|(id, node)| Some((id, Rc::clone(node.on_key_unhandled()?))))
            .filter(|(id, _)| self.tree.shown_in(root, *id))
            .collect();
        if handlers.is_empty() {
            return Handled::No;
        }
        let order = self.tree.order([root]);
        handlers.sort_by_key(|(id, _)| order.get(id).copied().unwrap_or(usize::MAX));
        for (id, handler) in handlers {
            if self.run_handler(id, || handler(key)) == Handled::Yes {
                return Handled::Yes;
            }
        }
        Handled::No
    }

    /// Runs the key captures on `trail` from the top down, until one
    /// takes `key`. Above an open modal `last` none hear it, as with
    /// [`Kernel::bubble_key`].
    fn capture_key(&mut self, trail: &[NodeId], last: Option<NodeId>, key: &KeyEvent) -> Handled {
        let end = last
            .and_then(|last| trail.iter().position(|id| *id == last))
            .map_or(trail.len(), |at| at + 1);
        let handlers = self
            .tree
            .handlers(&trail[..end], None, |node| node.on_key_capture());
        let heard = self.heard_keys(&trail[..end], key);
        for (id, handler) in handlers.iter().rev() {
            let key = match &heard {
                None => Some(*key),
                Some(heard) => trail.iter().position(|t| t == id).and_then(|at| heard[at]),
            };
            let Some(key) = key else {
                continue;
            };
            if self.run_handler(*id, || handler(&key)) == Handled::Yes {
                return Handled::Yes;
            }
        }
        Handled::No
    }

    /// Tells what the pointer left it left, deepest first, then what it
    /// came onto it came, outermost first. `over` is what it's over now,
    /// deepest first.
    fn hover(&mut self, view: ViewId, over: &[NodeId]) {
        let Some(at) = self.views.get_mut(view) else {
            return;
        };
        let before = std::mem::replace(&mut at.hovered, over.to_vec());
        let left: Vec<NodeId> = before
            .iter()
            .copied()
            .filter(|id| !over.contains(id))
            .collect();
        let came: Vec<NodeId> = over
            .iter()
            .rev()
            .copied()
            .filter(|id| !before.contains(id))
            .collect();
        for (ids, inside) in [(left, false), (came, true)] {
            for id in ids {
                let Some(f) = self.tree.get(id).and_then(|node| node.on_hover()).cloned() else {
                    continue;
                };
                self.run_handler(id, || {
                    f(inside);
                    Handled::No
                });
            }
        }
    }

    fn mouse(&mut self, view: ViewId, mouse: MouseEvent) {
        let Some((root, viewport)) = self.views.get(view).map(|view| (view.root, view.viewport))
        else {
            return;
        };
        // The trail through the placement the pointer is on, which may
        // not be the first one Tab and keys go through.
        let Some(hit) = self.tree.hit_view(root, mouse.x, mouse.y, viewport) else {
            self.hover(view, &[]);
            return;
        };
        // A shown modal traps the mouse, what's behind it hears nothing.
        let modal = self.top_modal(view);
        #[cfg(test)]
        let modal = modal.filter(|_| {
            let wheel = matches!(mouse.kind, MouseKind::ScrollUp | MouseKind::ScrollDown);
            let leaks = if wheel {
                Fault::WheelThroughModal
            } else {
                Fault::ClickThroughModal
            };
            !planted(leaks)
        });
        if modal.is_some_and(|modal| !hit.contains(&modal)) {
            self.hover(view, &[]);
            return;
        }
        let over = match modal.and_then(|modal| hit.iter().position(|id| *id == modal)) {
            Some(at) => hit[..=at].to_vec(),
            None => hit.clone(),
        };
        self.hover(view, &over);
        if mouse.kind == MouseKind::Down {
            // The deepest focusable from what's hit up, inside the modal.
            let below_modal = modal.map_or(hit.len(), |modal| {
                hit.iter()
                    .position(|id| *id == modal)
                    .map_or(0, |at| at + 1)
            });
            let target = hit[..below_modal]
                .iter()
                .copied()
                .find(|id| self.tree.get(*id).is_some_and(|node| node.focusable));
            if let Some(target) = target {
                // Up the way the click came, through every placement it
                // went through, nested ones too.
                let above = hit.iter().position(|id| *id == target).unwrap_or(0);
                self.set_focus_along(view, hit[above..].to_vec());
            }
            let handlers = self.tree.handlers(&hit, modal, |node| node.on_click());
            self.bubble_at(view, &hit, &handlers, mouse);
            let now = self.now();
            // Only the main button makes a double click.
            let left = mouse.button == MouseButton::Left;
            let double = left
                && self.last_down.is_some_and(|(v, x, y, at)| {
                    (v, x, y) == (view, mouse.x, mouse.y) && now.saturating_sub(at) <= DOUBLE_CLICK
                });
            // A third press starts over, it isn't a second double.
            self.last_down = (left && !double).then_some((view, mouse.x, mouse.y, now));
            if double {
                let handlers = self
                    .tree
                    .handlers(&hit, modal, |node| node.on_double_click());
                self.bubble_at(view, &hit, &handlers, mouse);
            }
        }
        self.bubble_mouse(view, &hit, modal, mouse);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;

    use super::{Event, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, merge};
    use crate::{Kernel, Text, Viewport};

    #[test]
    fn only_the_same_key_or_scroll_merges() {
        let mut key = Event::Key(KeyEvent::from(KeyCode::Up));
        assert!(merge(&mut key, &Event::Key(KeyEvent::from(KeyCode::Up))));
        assert!(!merge(&mut key, &Event::Key(KeyEvent::from(KeyCode::Down))));
        assert!(!merge(
            &mut key,
            &Event::Key(KeyEvent::new(KeyCode::Up, Mods::SHIFT))
        ));
        assert_eq!(
            key,
            Event::Key(KeyEvent {
                repeat: 2,
                ..KeyEvent::from(KeyCode::Up)
            })
        );

        let mut click = Event::Mouse(MouseEvent::new(MouseKind::Down, 1, 1));
        let again = click.clone();
        assert!(!merge(&mut click, &again));
        let mut scroll = Event::Mouse(MouseEvent::new(MouseKind::ScrollUp, 1, 1));
        let again = scroll.clone();
        assert!(merge(&mut scroll, &again));
        assert!(!merge(
            &mut scroll,
            &Event::Mouse(MouseEvent::new(MouseKind::ScrollDown, 1, 1))
        ));
    }

    #[test]
    fn mods_combine_and_contain() {
        let both = Mods::CTRL | Mods::SHIFT;
        assert!(both.contains(Mods::CTRL));
        assert!(!both.contains(Mods::ALT));
        assert!(Mods::NONE.is_empty());
    }

    #[test]
    fn a_key_nothing_handles_reaches_the_fallbacks_in_order() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut kernel = Kernel::new();
        let view = kernel.add_view(
            Text::new("x").into(),
            Viewport {
                width: 4,
                height: 1,
            },
        );
        kernel.frame(view, &mut Buffer::empty(Rect::new(0, 0, 4, 1)));
        for (name, handles) in [("one", 'a'), ("two", 'b'), ("three", 'b')] {
            let log = Rc::clone(&log);
            kernel.add_fallback(name, move |key| {
                log.borrow_mut().push(name);
                if key.code == KeyCode::Char(handles) {
                    Handled::Yes
                } else {
                    Handled::No
                }
            });
        }
        kernel.event(view, Event::Key(KeyEvent::from(KeyCode::Char('b'))));
        assert_eq!(*log.borrow(), ["one", "two"]);
    }
}
