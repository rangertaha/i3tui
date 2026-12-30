//! The mouse: a press, its drag and its release.
//!
//! Every target here is read from the hit map the last draw recorded
//! ([`super::Hits`]): nothing is placed or measured again, so a click
//! lands on what was drawn under it. The guard in `tests/it/hit_map.rs`
//! fails when code here calls the layout or the geometry it draws with.

use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

use super::{Edges, Manager, Target};
use crate::App;
use crate::command::Command;
use crate::component::{PaneCtx, Pick};
use crate::config::{INPUT_MODE, VISUAL_MODE};
use crate::tree::{PaneId, Tree};

impl<A: App> Manager<A> {
    /// A left click goes to what is under it, as the last draw placed it;
    /// the wheel scrolls the pane under it, without focusing it.
    /// Offers `mouse`, at `at` on the screen, to the focused pane's
    /// component (the wheel to the pane's under it, focused or not) when
    /// it falls on what its program shows, on top there: whether it took
    /// it. Shift keeps the mouse i3tui's.
    fn offer_to_pane(&mut self, mouse: MouseEvent, at: Position) -> Option<PaneId> {
        let wheel = matches!(
            mouse.kind,
            MouseEventKind::ScrollUp
                | MouseEventKind::ScrollDown
                | MouseEventKind::ScrollLeft
                | MouseEventKind::ScrollRight
        );
        let id = match self.hits.at(at) {
            Some(Target::Pane(id)) if wheel => id,
            _ => self.tree.focused()?,
        };
        let area = self.hits.program_at(id, at)?;
        (!mouse.modifiers.contains(KeyModifiers::SHIFT)
            // On top there: not under a float drawn over it.
            && self.hits.at(at) == Some(Target::Pane(id))
            && self.send_mouse(id, mouse, at, area))
        .then_some(id)
    }

    /// Hands `mouse`, at `at` on the screen, to pane `id`'s component, as
    /// a cell of what its program shows (held to it): as drawn in this
    /// view, else as it was at the press (`was`: it left the view since).
    /// Whether it took it.
    fn send_mouse(&mut self, id: PaneId, mouse: MouseEvent, at: Position, was: Rect) -> bool {
        let cell = self.hits.held_cell(id, at, was);
        let Some(pane) = self.panes.get_mut(&id) else {
            return false;
        };
        let mut within = mouse;
        within.column = cell.x;
        within.row = cell.y;
        if !pane.instance.mouse(within) {
            return false;
        }
        let asked = pane.instance.asked();
        self.follow(id, asked);
        true
    }

    /// A right-click on a pane its program does not take (its lines,
    /// its grip): the pane focused, the menu open on its PANE items.
    fn right_click(&mut self, target: Option<Target>) {
        if let Some(pane) = target.and_then(Target::pane) {
            self.tree.set_focus(pane);
            self.after();
            self.run(&Command::Menu);
        }
    }

    /// A press starts a gesture ([`Gesture`]) that whoever took it keeps
    /// until the release, the one record of a press: its drag and
    /// release are its taker's alone, wherever they fall and whatever
    /// opened or moved since (a program is told of its release over an
    /// overlay, its pane gone from view; nothing of a press i3tui or an
    /// overlay took).
    pub(super) fn mouse(&mut self, mouse: MouseEvent) {
        // A press or a scroll is another key: a sequence's first key
        // waiting runs its own binding first, where the focus is now,
        // never later from wherever the click put it (or under a menu).
        if matches!(
            mouse.kind,
            MouseEventKind::Down(_) | MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
        ) && let Some((keys, _)) = self.sequence.take()
        {
            let _ = self.run_waited(&keys);
            self.settle_mode(true);
        }
        let at = Position::new(mouse.column, mouse.row);
        let gesture = match mouse.kind {
            MouseEventKind::Drag(_) | MouseEventKind::Up(_) => self.mouse_held,
            _ => None,
        };
        if matches!(mouse.kind, MouseEventKind::Up(_)) {
            self.mouse_held = None;
        }
        if let Some(Gesture::Pane(id, was)) = gesture {
            self.send_mouse(id, mouse, at, was);
            return;
        }
        // A pick's release, over an overlay opened since the press: told
        // to its pane all the same, which would wait for it till the next.
        if let (MouseEventKind::Up(MouseButton::Left), Some(Gesture::Pick(pane))) =
            (mouse.kind, gesture)
        {
            self.released(pane);
            return;
        }
        if self.overlay_mouse(mouse, at) {
            return;
        }
        if self.held_drag(mouse.kind, gesture, at) {
            return;
        }
        if let Some(id) = self.offer_to_pane(mouse, at) {
            if let MouseEventKind::Down(_) = mouse.kind {
                let was = self.hits.program_of(id).unwrap_or_default();
                self.mouse_held = Some(Gesture::Pane(id, was));
            }
            // A program that reads the mouse has the click; the pane is
            // typed in from then on all the same.
            if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                self.clicked_into(id, false);
                self.after();
            }
            return;
        }
        if let MouseEventKind::Down(_) = mouse.kind {
            self.mouse_held = Some(Gesture::Own);
        }
        let target = self.hits.at(at);
        // The right button on a line between panes holds it, to resize
        // them by a drag; anywhere else, the pane's menu. A grip is a
        // left press's: the right one takes the line under it.
        if mouse.kind == MouseEventKind::Down(MouseButton::Right) {
            let under = self
                .hits
                .under(at)
                .into_iter()
                .find(|target| !matches!(target, Target::Grip(_)));
            if !self.grab(under, at) {
                self.right_click(target);
            }
            return;
        }
        if self.wheel_pans(target, mouse) {
            return;
        }
        let down = match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => None,
            MouseEventKind::ScrollDown => Some(true),
            MouseEventKind::ScrollUp => Some(false),
            _ => return,
        };
        if down.is_none() && self.grab(target, at) {
            return;
        }
        if down.is_none()
            && let Some(Target::Pane(pane)) = target
            && self.pressed_in(pane, at, mouse.modifiers)
        {
            return;
        }
        if let Some(down) = down {
            match target {
                // Over a tabs' line (or a stack's titles): tab to tab.
                Some(Target::Tab(node)) => self.wheel_tabs(node, down),
                // Over a pane, its lines or its grip: it scrolls.
                Some(target) => {
                    if let Some(pane) = target.pane() {
                        self.wheel_in(pane, at, down);
                    }
                }
                None => {}
            }
            return;
        }
        self.left_click(target, at);
    }

    /// An open overlay takes the mouse: a click on what its draw
    /// recorded, or off it; the wheel moves its rows as the arrows do.
    /// Whether one was open.
    fn overlay_mouse(&mut self, mouse: MouseEvent, at: Position) -> bool {
        let Some(mut overlay) = self.overlay.take() else {
            return false;
        };
        if let MouseEventKind::Down(_) = mouse.kind {
            self.mouse_held = Some(Gesture::Own);
        }
        if let Some(flow) = overlay.mouse(mouse, self) {
            self.flow(flow, overlay);
            return true;
        }
        let flow = match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let spot = match self.hits.at(at) {
                    Some(Target::Overlay(spot)) => Some(spot),
                    _ => None,
                };
                Some(overlay.click(spot, self))
            }
            MouseEventKind::ScrollDown => Some(overlay.wheel(true, self)),
            MouseEventKind::ScrollUp => Some(overlay.wheel(false, self)),
            _ => None,
        };
        match flow {
            Some(flow) => self.flow(flow, overlay),
            None => self.overlay = Some(overlay),
        }
        true
    }

    /// The rest of a press i3tui holds (a floating pane by its top, a
    /// pick, a line between panes): a drag moves it. Whether it was one.
    fn held_drag(&mut self, kind: MouseEventKind, gesture: Option<Gesture>, at: Position) -> bool {
        match (kind, gesture) {
            (MouseEventKind::Drag(MouseButton::Left), Some(Gesture::Float(pane, from, float))) => {
                // Moved: not a click, so no half of a double one.
                if at != from {
                    self.last_grip = None;
                }
                self.drag_float((pane, from, float), at);
                true
            }
            (
                MouseEventKind::Drag(MouseButton::Left | MouseButton::Right),
                Some(Gesture::FloatSize(pane, edges, from, float)),
            ) => {
                self.size_float((pane, edges, from, float), at);
                true
            }
            (MouseEventKind::Drag(MouseButton::Left), Some(Gesture::Pick(pane))) => {
                self.drag(pane, at);
                true
            }
            (MouseEventKind::Drag(MouseButton::Left), Some(Gesture::Lift(pane, from))) => {
                if at != from {
                    self.lift(pane, at);
                }
                true
            }
            // A floating pane's grip let go where it went down: a click;
            // a second soon after, the pane tiled again where it was.
            (MouseEventKind::Up(MouseButton::Left), Some(Gesture::Float(pane, _, _)))
                if self.lifted.take() == Some(pane) =>
            {
                true
            }
            (MouseEventKind::Up(MouseButton::Left), Some(Gesture::Float(pane, from, _)))
                if at == from =>
            {
                let now = std::time::Instant::now();
                let double = self.last_grip.is_some_and(|(when, on)| {
                    on == pane && now.duration_since(when) < Self::DOUBLE
                });
                self.last_grip = if double { None } else { Some((now, pane)) };
                if double {
                    self.tree.tile_back(pane);
                    self.after();
                }
                true
            }
            // Let go where it went down: a click on the pane.
            (MouseEventKind::Up(MouseButton::Left), Some(Gesture::Lift(pane, from))) => {
                self.left_click(Some(Target::Pane(pane)), from);
                true
            }
            (
                MouseEventKind::Drag(MouseButton::Left | MouseButton::Right),
                Some(Gesture::Border {
                    before,
                    after,
                    across,
                    span,
                }),
            ) => {
                self.drag_border((before, after, across, span), at);
                true
            }
            // The rest of a press i3tui took: its own.
            (MouseEventKind::Drag(_) | MouseEventKind::Up(_), Some(_)) => true,
            _ => false,
        }
    }

    /// Over a place too small for its pane, the wheel sideways (or with
    /// Shift) pans along it: whether it did.
    fn wheel_pans(&mut self, target: Option<Target>, mouse: MouseEvent) -> bool {
        let Some(pane) = target.and_then(Target::pane) else {
            return false;
        };
        if !self.pans.contains_key(&pane) {
            return false;
        }
        let shift = mouse.modifiers.contains(KeyModifiers::SHIFT);
        let right = match mouse.kind {
            MouseEventKind::ScrollRight => true,
            MouseEventKind::ScrollLeft => false,
            MouseEventKind::ScrollDown if shift => true,
            MouseEventKind::ScrollUp if shift => false,
            _ => return false,
        };
        self.pan(pane, right);
        true
    }

    /// A pane clicked, `other` than the one focused before: focused and in
    /// INPUT, to type in at once (INPUT's pane the one clicked, so the
    /// focus moving does not end it). VISUAL stays when the click is in
    /// its own pane: there a click moves the selection.
    fn clicked_into(&mut self, pane: PaneId, other: bool) {
        if self.mode == INPUT_MODE {
            if other {
                self.mode_pane = Some(pane);
            }
        } else if other || self.mode != VISUAL_MODE {
            self.run(&Command::Mode(INPUT_MODE.to_owned()));
        }
    }

    /// A left click on `target` (none: nothing there), outside any pane's
    /// own handling.
    fn left_click(&mut self, target: Option<Target>, at: Position) {
        // A pane's lines or grip that held nothing (it is tiled again
        // since the draw): a click on the pane.
        let target = target.map(|target| target.pane().map_or(target, Target::Pane));
        self.message = None;
        // A double click is two on one pane: anything else between ends it.
        if !matches!(target, Some(Target::Pane(_))) {
            self.last_click = None;
        }
        match target {
            Some(Target::Workspace(n)) => {
                self.run(&Command::Workspace(crate::command::WorkspaceArg::Number(n)));
            }
            Some(Target::Tab(node)) => {
                self.act("click");
                if let Some(pane) = self
                    .tree
                    .focused_leaf_under(node)
                    .and_then(|leaf| self.tree.pane_at(leaf))
                {
                    self.tree.set_focus(pane);
                }
            }
            Some(Target::Pane(pane)) => {
                self.act("click");
                let other = self.tree.focused() != Some(pane);
                self.tree.set_focus(pane);
                self.clicked_into(pane, other);
                self.click_in(pane, at);
            }
            Some(Target::Menu) => {
                self.act("click");
                self.run(&Command::Menu);
            }
            Some(Target::Line) => {
                self.act("click");
                self.run(&Command::CommandLine(String::new()));
            }
            Some(Target::Notices) => {
                self.run(&Command::Notices(crate::command::NoticesArg::List));
            }
            Some(Target::Group(node)) => {
                self.act("click");
                let _ = self.tree.focus_node(node);
            }
            Some(Target::Reach(pane)) => {
                self.act("click");
                if let Err(why) = self.bring_into_view(pane) {
                    self.fail(why);
                }
            }
            Some(
                Target::Monitor
                | Target::Bar
                | Target::Status
                | Target::Overlay(_)
                | Target::Grip(_)
                | Target::Border { .. }
                | Target::Edge(..),
            )
            | None => return,
        }
        self.after();
    }

    /// How soon a second click on the same cell is a double click.
    const DOUBLE: std::time::Duration = std::time::Duration::from_millis(400);

    /// Hands a click at `at` to pane `pane`'s component, where it falls
    /// inside it (a second on the same cell soon after: a double click),
    /// and does what it asks.
    fn click_in(&mut self, pane: PaneId, at: Position) {
        let Some(within) = self.hits.cell_of(pane, at) else {
            return;
        };
        let now = std::time::Instant::now();
        let double = self.last_click.is_some_and(|(when, on, was)| {
            on == pane && was == at && now.duration_since(when) < Self::DOUBLE
        });
        self.last_click = if double { None } else { Some((now, pane, at)) };
        let name = self.pane_name(pane);
        let Some(found) = self.panes.get_mut(&pane) else {
            return;
        };
        let before = found.mode.clone();
        let mut ctx = PaneCtx {
            id: pane,
            name: &name,
            model: &mut found.model,
            message: &mut self.message,
            mode: &mut found.mode,
            failed: None,
        };
        let outcome = found.instance.click(within, double, &mut ctx);
        self.refocused(pane, Some(&before));
        self.follow(pane, outcome);
    }

    /// A press on what holds: a pane's grip (its mode's letter, top
    /// left), a floating pane's lines, the line between two tiled panes.
    /// A floating pane's grip holds it to move, a tiled one's for a drag
    /// to lift it out floating ([`Self::lift`]); a floating pane's lines
    /// hold the edges under them, to size it; the line between two
    /// panes holds it, for a drag to move it ([`Self::drag_border`]).
    /// Whether it was one.
    fn grab(&mut self, target: Option<Target>, at: Position) -> bool {
        match target {
            Some(Target::Grip(pane)) => {
                if let Some(float) = self.tree.float_of(pane) {
                    self.mouse_held = Some(Gesture::Float(pane, at, float));
                    self.tree.set_focus(pane);
                    self.after();
                } else {
                    self.mouse_held = Some(Gesture::Lift(pane, at));
                }
                true
            }
            Some(Target::Edge(pane, edges)) => {
                let Some(float) = self.tree.float_of(pane) else {
                    return false;
                };
                self.mouse_held = Some(Gesture::FloatSize(pane, edges, at, float));
                self.tree.set_focus(pane);
                self.after();
                true
            }
            Some(Target::Border {
                before,
                after,
                across,
                span,
                ..
            }) => {
                self.mouse_held = Some(Gesture::Border {
                    before,
                    after,
                    across,
                    span,
                });
                true
            }
            _ => false,
        }
    }

    /// A floating pane held by `edges` when it was `float`, the mouse gone
    /// from `from` to `at`: those edges moved with it, the others kept.
    fn size_float(&mut self, grab: (PaneId, Edges, Position, crate::tree::Float), at: Position) {
        let (pane, edges, from, float) = grab;
        let Some(tiling) = self.tiling.filter(|tiling| !tiling.is_empty()) else {
            return;
        };
        let by = |to: u16, was: u16, cells: u16| {
            (i32::from(to) - i32::from(was)) * 100 / i32::from(cells.max(1))
        };
        let (dx, dy) = (
            by(at.x, from.x, tiling.width),
            by(at.y, from.y, tiling.height),
        );
        let (mut x, mut y) = (i32::from(float.x), i32::from(float.y));
        let (mut right, mut bottom) = (x + i32::from(float.w), y + i32::from(float.h));
        if edges.left {
            x = (x + dx).clamp(0, right - 1);
        }
        if edges.right {
            right = (right + dx).clamp(x + 1, 100);
        }
        if edges.top {
            y = (y + dy).clamp(0, bottom - 1);
        }
        if edges.bottom {
            bottom = (bottom + dy).clamp(y + 1, 100);
        }
        let cut = |value: i32| u16::try_from(value.clamp(0, 100)).unwrap_or(0);
        let (w, h) = (cut(right - x), cut(bottom - y));
        // Narrower than it may be: the edge held stops, the other stays.
        let x = if edges.left {
            cut(right).saturating_sub(w.max(Tree::FLOAT_MIN_W))
        } else {
            cut(x)
        };
        let y = if edges.top {
            cut(bottom).saturating_sub(h.max(Tree::FLOAT_MIN_H))
        } else {
            cut(y)
        };
        if self.tree.float_set(pane, x, y, w, h) {
            self.after();
        }
    }

    /// Tiled pane `pane`, held by its top line, dragged to `at`: made
    /// floating, its top left corner where the mouse is, then held as a
    /// floating pane by its top border, so the drag goes on moving it.
    fn lift(&mut self, pane: PaneId, at: Position) {
        let Some(tiling) = self.tiling.filter(|tiling| !tiling.is_empty()) else {
            return;
        };
        self.tree.set_focus(pane);
        self.run(&Command::FloatingToggle);
        // Refused (a locked one): the drag holds nothing, and its end is no
        // click.
        if self.tree.float_of(pane).is_none() {
            self.mouse_held = Some(Gesture::Own);
            self.after();
            return;
        }
        let percent = |cell: u16, from: u16, cells: u16| {
            u16::try_from((u32::from(cell.saturating_sub(from)) * 100 / u32::from(cells)).min(100))
                .unwrap_or(0)
        };
        let (x, y) = (
            percent(at.x, tiling.x, tiling.width),
            percent(at.y, tiling.y, tiling.height),
        );
        self.tree.float_to(pane, x, y);
        self.after();
        self.lifted = Some(pane);
        self.last_grip = None;
        self.mouse_held = self
            .tree
            .float_of(pane)
            .map(|float| Gesture::Float(pane, at, float))
            .or(Some(Gesture::Own));
    }

    /// The line held between `before` and `after`, which cover `span`
    /// along it as drawn at the press, dragged to `at`: the two share
    /// their cells so the line is where the mouse is, the rest of their
    /// container as it was. The person's size: under a pane's minimum
    /// too, kept as its minimum ([`Self::sized_by_person`]).
    fn drag_border(
        &mut self,
        held: (crate::tree::NodeId, crate::tree::NodeId, bool, (u16, u16)),
        at: Position,
    ) {
        let (before, after, across, (start, end)) = held;
        let weight = |node| self.tree.node(node).map_or(1.0, |node| node.weight);
        let (was_before, was_after) = (weight(before), weight(after));
        let length = f32::from(end.saturating_sub(start).max(1));
        // The line is the last cell of `before` (a right line), or the
        // first of `after` (a top line).
        let line = if across { at.x + 1 } else { at.y };
        let cells = line.clamp(
            start.saturating_add(2),
            end.saturating_sub(2).max(start + 2),
        );
        let share = f32::from(cells - start) / length;
        let total = was_before + was_after;
        let (now_before, now_after) = (share * total, (1.0 - share) * total);
        if (now_before - was_before).abs() < f32::EPSILON {
            return;
        }
        let done = self.sized_by_person(|tree| {
            tree.resize_node(before, now_before - was_before);
            tree.resize_node(after, now_after - was_after);
        });
        if done.is_ok() {
            self.after();
        }
    }

    /// A drag of a floating pane held by its top border to `at`: it
    /// moves as far as the mouse did since the button went down, in
    /// hundredths of the tiling.
    fn drag_float(&mut self, grab: (PaneId, Position, crate::tree::Float), at: Position) {
        let (pane, from, float) = grab;
        let Some(tiling) = self.tiling.filter(|tiling| !tiling.is_empty()) else {
            return;
        };
        let shift = |start: u16, by: i32, cells: u16| {
            let moved = i32::from(start) + by * 100 / i32::from(cells);
            u16::try_from(moved.clamp(0, 100)).unwrap_or(0)
        };
        let x = shift(float.x, i32::from(at.x) - i32::from(from.x), tiling.width);
        let y = shift(float.y, i32::from(at.y) - i32::from(from.y), tiling.height);
        if self.tree.float_to(pane, x, y) {
            self.after();
        }
    }

    /// A drag in pane `id` to `at`: past its top or its foot, it scrolls
    /// a line that way first, the pick kept to its edge.
    /// The left button down over pane `pane`: with Shift or Ctrl a pick
    /// (true: done), not a click; else, inside it (not on its border,
    /// title or status line, where its component has no place to pick
    /// from), the press held for a drag to pick from.
    fn pressed_in(&mut self, pane: PaneId, at: Position, keys: KeyModifiers) -> bool {
        let how = if keys.contains(KeyModifiers::SHIFT) {
            Some(Pick::Extend)
        } else if keys.contains(KeyModifiers::CONTROL) {
            Some(Pick::Toggle)
        } else {
            None
        };
        if let Some(how) = how {
            self.tree.set_focus(pane);
            self.pick(pane, at, how);
            self.after();
            return true;
        }
        if self.hits.cell_of(pane, at).is_some() {
            self.mouse_held = Some(Gesture::Pick(pane));
        }
        false
    }

    fn drag(&mut self, id: PaneId, at: Position) {
        // No room inside (a terminal two rows high): nothing to pick.
        let Some((kept, past)) = self.hits.held_inside(id, at) else {
            return;
        };
        // Past its top or foot: picked to the edge first, where the view
        // is now (a first pick anchoring where the press was, before the
        // view moves), then scrolled and picked again.
        if let Some(down) = past {
            self.pick(id, kept, Pick::Drag);
            self.scroll(id, down);
        }
        self.pick(id, kept, Pick::Drag);
        self.after();
    }

    /// Tells pane `id` the button that pressed in it for picking is up.
    fn released(&mut self, id: PaneId) {
        let name = self.pane_name(id);
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        let mut ctx = PaneCtx {
            id,
            name: &name,
            model: &mut pane.model,
            message: &mut self.message,
            mode: &mut pane.mode,
            failed: None,
        };
        let outcome = pane.instance.released(&mut ctx);
        self.follow(id, outcome);
        self.after();
    }

    /// Hands pane `id` a pick at `at` (on the screen).
    fn pick(&mut self, id: PaneId, at: Position, how: Pick) {
        let Some(within) = self.hits.cell_of(id, at) else {
            return;
        };
        let name = self.pane_name(id);
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        let mut ctx = PaneCtx {
            id,
            name: &name,
            model: &mut pane.model,
            message: &mut self.message,
            mode: &mut pane.mode,
            failed: None,
        };
        let outcome = pane.instance.select(within, how, &mut ctx);
        self.follow(id, outcome);
    }
}

/// Who took a mouse button's press, until its release: the one record
/// of a press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Gesture {
    /// A pane's program, with what it showed at the press: its drag and
    /// release are its own.
    Pane(PaneId, Rect),
    /// i3tui's drag in a pane: picking its text.
    Pick(PaneId),
    /// A floating pane held by its grip (its mode's letter): it, where the
    /// button went down,
    /// and where it was then.
    Float(PaneId, Position, crate::tree::Float),
    /// A floating pane held by its edges (`Edges`): sized as they move.
    FloatSize(PaneId, Edges, Position, crate::tree::Float),
    /// A tiled pane held by its grip (its mode's letter),
    /// where the button went down: a drag lifts it out floating and moves
    /// it ([`Manager::lift`]); let go where it was, a click.
    Lift(PaneId, Position),
    /// The line between two tiled siblings, held: `before` (the node left
    /// of it or above it) and `after` share their place as it moves, the
    /// cells along `across` (true: a line down, moved left and right).
    Border {
        before: crate::tree::NodeId,
        after: crate::tree::NodeId,
        across: bool,
        span: (u16, u16),
    },
    /// i3tui otherwise (a click, a pick, an overlay): no program hears the
    /// rest.
    Own,
}
