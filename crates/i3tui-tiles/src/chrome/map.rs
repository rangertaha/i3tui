//! The map: the trees of every workspace as one list, in a panel that
//! slides up from the command line as the leader's does, the node on
//! previewed above it over the workspace's area: the node and the panes
//! under it laid out as `explode` draws them, each pane as it shows.
//!
//! A workspace after the other, each container with its layout, each
//! pane, the floating ones last. Its keys are vim's: `j` `k` down and up
//! the rows, `h` to the parent, `l` to the first child, `gg` `G` the
//! first and last; Shift with them marks the nodes passed over, for
//! what follows to take them all.
//!
//! **The selection is the focus.** The node on is the focused node on
//! screen behind the map, on whichever workspace it is. Enter closes the
//! map and stays on the node; Escape takes the marks off, then closes it
//! and puts the focus back where it was when the map opened, or after
//! the last change made in it. The model learns nothing from the
//! selection moving.
//!
//! **Nodes are copied and moved here, and only here.** `y` yanks the
//! marked nodes (or the one on), `d` (`x`) deletes them, their panes
//! running on, and `p` (`P`) puts what was yanked or deleted after (before)
//! the node on, on any workspace. `$mod+h j k l` move the node on as on
//! screen, as do COMMAND's moves (`$mod+Shift+…`, `$mod+Shift+1…0` to a
//! workspace); `u` undoes a kill.

use super::Canvas;
use crate::manager::Spot;
use i3tui_core::selection::Selection;
use ratatui::layout::Position;

use ratatui::layout::Rect;

use super::hosted::{Hosted, Outbox};
use super::{Flow, Overlay};
use crate::app::App;
use crate::command::Command;
use crate::config::DEFAULT_MODE;
use crate::keys::{Chord, Key};
use crate::layout::Screen;
use crate::manager::Manager;
use crate::scope::Focus;
use crate::theme::Theme;
use crate::tree::{Direction, FocusState, Kind, NodeId, PaneId, Tree};
use i3tui_components::{Border, Drawer, Edge, List, ListItem};
use i3tui_kernel::{
    Canvas as KCanvas, Children, Cx, Draw, DrawCx, Element, Layout, Limits, Size, Stack, component,
    leaf,
};
use i3tui_text::cells::CellStr;
use i3tui_theme::{Role, Variant, use_theme};
use ratatui::style::Style;

/// A node the map lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapNode {
    /// A node of a workspace's tree.
    Node(NodeId),
    /// A floating pane.
    Float(PaneId),
}

/// A row of the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapRow {
    /// The node.
    pub node: MapNode,
    /// The workspace it is on.
    pub workspace: u16,
    /// How deep it is in its workspace's tree: 0 for the root.
    pub depth: usize,
    /// Its name.
    pub name: String,
    /// What it is: `pane · table`, `hsplit · 2`.
    pub what: String,
    /// Whether it is the pane that has the focus.
    pub focused: bool,
}

/// Every node of every workspace, a workspace after the other.
pub(crate) fn rows<A: App>(manager: &Manager<A>) -> Vec<MapRow> {
    let tree = manager.tree();
    let mut out = Vec::new();
    for (n, ws) in tree.workspaces() {
        walk(manager, tree, ws.root, n, 0, &mut out);
        for float in &ws.floating {
            out.push(MapRow {
                node: MapNode::Float(float.pane),
                workspace: n,
                depth: 1,
                name: format!("floating {}", manager.pane_name(float.pane)),
                what: format!("{} · floating", what_pane(manager, float.pane)),
                focused: n == tree.current() && tree.focused() == Some(float.pane),
            });
        }
    }
    out
}

fn what_pane<A: App>(manager: &Manager<A>, pane: PaneId) -> String {
    format!(
        "pane · {}",
        manager.pane_title(pane).unwrap_or_default().to_lowercase()
    )
}

fn walk<A: App>(
    manager: &Manager<A>,
    tree: &Tree,
    id: NodeId,
    n: u16,
    depth: usize,
    out: &mut Vec<MapRow>,
) {
    let (name, what, focused) = match tree.node(id).map(|node| &node.kind) {
        Some(Kind::Pane(pane)) => (
            manager.pane_name(*pane),
            what_pane(manager, *pane),
            n == tree.current() && tree.focused() == Some(*pane),
        ),
        Some(Kind::Container(con)) => {
            let name = con.label.clone().unwrap_or_else(|| {
                if depth > 0 {
                    return "container".to_owned();
                }
                let name = tree
                    .workspace(n)
                    .map(|ws| ws.name.as_str())
                    .unwrap_or_default();
                format!("workspace {n} {name}").trim_end().to_owned()
            });
            (
                name,
                format!("{} · {}", con.layout.long_name(), con.children.len()),
                false,
            )
        }
        None => return,
    };
    out.push(MapRow {
        node: MapNode::Node(id),
        workspace: n,
        depth,
        name,
        what,
        focused,
    });
    for child in tree
        .container(id)
        .map(|con| con.children.clone())
        .unwrap_or_default()
    {
        walk(manager, tree, child, n, depth + 1, out);
    }
}

/// The map overlay.
pub(crate) struct Map {
    /// The node on: the tree changes under it as panes come and go.
    on: Selection<MapNode>,
    /// The node of each row drawn, in order: what a click goes to.
    drawn: Vec<MapNode>,
    /// The nodes marked, in the order they were.
    marked: Vec<MapNode>,
    /// `g` pressed, waiting for the second of `gg`.
    g: bool,
    /// Where the focus was when the map opened, or after the last change
    /// made in it: where Escape puts it back.
    origin: FocusState,
    /// What the last change said.
    note: Option<String>,
    /// How many rows a page is: the list's height as last drawn.
    page: usize,
    /// It drawn as components, made at its first draw.
    hosted: Option<Hosted<MapView, Heard>>,
    /// Whether Enter kept where the browsing went: closed any other way
    /// (Esc, the way out, another overlay opened), the focus goes back.
    kept: bool,
}

/// The tallest the panel rises: this share of the tiling, in tenths.
const PANEL_TENTHS: u32 = 4;

/// The panel over `tiling` for `count` rows: as tall as its rows and its
/// rule, up to a share of the tiling, risen so far from the command line.
fn panel_area<A: App>(manager: &Manager<A>, tiling: Rect, count: usize) -> Rect {
    let most = u16::try_from(u32::from(tiling.height) * PANEL_TENTHS / 10)
        .unwrap_or(tiling.height)
        .max(3)
        .min(tiling.height);
    // Its rows, the Drawer's frame and title, and the keys' line.
    let full = crate::text::cells(count + 4)
        .clamp(3, most.max(3))
        .min(tiling.height);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share of a height that fits in u16"
    )]
    let high = ((f32::from(full) * manager.panel_rise().clamp(0.0, 1.0)).ceil() as u16)
        .clamp(1, full.max(1));
    Rect::new(
        tiling.x,
        tiling.y + tiling.height.saturating_sub(high),
        tiling.width,
        high.min(tiling.height),
    )
}

impl Map {
    /// The map, opened where the focus is. The workspace showing stays
    /// listed while the map is open, even when it is empty.
    pub(crate) fn open<A: App>(manager: &mut Manager<A>) -> Self {
        let origin = manager.tree().focus_state();
        let current = manager.tree().current();
        manager.tree_mut().pin(Some(current));
        let mut map = Self {
            on: Selection::new(),
            drawn: Vec::new(),
            marked: Vec::new(),
            g: false,
            origin,
            note: None,
            page: 10,
            hosted: None,
            kept: false,
        };
        let rows = rows(manager);
        map.set(Self::row_of_focus(manager, &rows), &rows);
        map
    }

    /// On the row at `at` of `rows`.
    fn set(&mut self, at: usize, rows: &[MapRow]) {
        self.on
            .select(at, rows.len(), |at| rows.get(at).map(|row| &row.node));
    }

    /// The row on among `rows`: its node's, or where it was when the
    /// node is gone.
    fn place(&self, rows: &[MapRow]) -> Option<usize> {
        let last = rows.len().checked_sub(1)?;
        Some(
            self.on
                .key()
                .and_then(|node| rows.iter().position(|row| row.node == *node))
                .unwrap_or_else(|| self.on.index().min(last)),
        )
    }

    /// The row of the focused node.
    fn row_of_focus<A: App>(manager: &Manager<A>, rows: &[MapRow]) -> usize {
        let tree = manager.tree();
        let focus = match tree.scope() {
            Some(Focus::Floating(pane)) => Some(MapNode::Float(pane)),
            Some(Focus::Node(node)) => Some(MapNode::Node(node)),
            None => tree.current_workspace().map(|ws| MapNode::Node(ws.root)),
        };
        rows.iter()
            .position(|row| Some(row.node) == focus)
            .unwrap_or(0)
    }

    /// Focuses `node` on screen, as a unit.
    fn focus<A: App>(manager: &mut Manager<A>, node: MapNode) {
        match node {
            MapNode::Node(id) => drop(manager.tree_mut().focus_node(id)),
            MapNode::Float(pane) => drop(manager.tree_mut().set_focus(pane)),
        }
        manager.tree_mut().tidy();
    }

    /// The node on, as the rows are now.
    fn node_on<A: App>(&self, manager: &Manager<A>) -> Option<MapNode> {
        let rows = rows(manager);
        rows.get(self.place(&rows)?).map(|row| row.node)
    }

    /// Makes the row on the focused node.
    fn select<A: App>(&mut self, manager: &mut Manager<A>) {
        if let Some(node) = self.node_on(manager) {
            Self::focus(manager, node);
            self.follow(manager, node);
        }
    }

    /// Puts the row on at `node`, wherever it is now.
    fn follow<A: App>(&mut self, manager: &Manager<A>, node: MapNode) {
        if let Some(at) = rows(manager).iter().position(|row| row.node == node) {
            self.on.select_key(node, at);
        }
    }

    /// The move a `$mod` key makes: `$mod+h j k l` as vim's directions,
    /// else COMMAND's binding of it (a move, or a send to a workspace).
    fn move_of<A: App>(chord: Chord, manager: &Manager<A>) -> Option<Command> {
        if !chord.modifier {
            return None;
        }
        if !chord.shift && !chord.ctrl {
            let dir = match chord.key {
                Key::Char('h') => Some(Direction::Left),
                Key::Char('j') => Some(Direction::Down),
                Key::Char('k') => Some(Direction::Up),
                Key::Char('l') => Some(Direction::Right),
                _ => None,
            };
            if let Some(dir) = dir {
                return Some(Command::Move(dir));
            }
        }
        match manager.config().mode_binding(DEFAULT_MODE, &chord)? {
            command @ (Command::Move(_) | Command::MoveToWorkspace(_)) => Some(command.clone()),
            _ => None,
        }
    }

    /// Runs `change` on the tree from the node on, and stays on what has
    /// the focus after it: where Escape puts it back from now on.
    fn change<A: App>(
        &mut self,
        manager: &mut Manager<A>,
        action: &'static str,
        change: impl FnOnce(&mut Manager<A>),
    ) {
        if let Some(node) = self.node_on(manager) {
            Self::focus(manager, node);
        }
        manager.act(action);
        change(manager);
        manager.after();
        let rows = rows(manager);
        self.set(Self::row_of_focus(manager, &rows), &rows);
        self.origin = manager.tree().focus_state();
        self.note = manager.message().map(str::to_owned);
    }

    /// Moves the node on as it moves on screen, and stays on it.
    fn move_on<A: App>(&mut self, manager: &mut Manager<A>, command: &Command) {
        let Some(node) = self.node_on(manager) else {
            return;
        };
        Self::focus(manager, node);
        manager.act("move");
        manager.run(command);
        manager.after();
        self.follow(manager, node);
        Self::focus(manager, node);
        self.origin = manager.tree().focus_state();
        self.note = manager.message().map(str::to_owned);
    }

    /// The nodes `y` and `d` take: the marked ones, still in the tree,
    /// or the one on.
    fn taken<A: App>(&self, manager: &Manager<A>) -> Vec<Focus> {
        let rows = rows(manager);
        let marked: Vec<Focus> = rows
            .iter()
            .filter(|row| self.marked.contains(&row.node))
            .map(|row| as_focus(row.node))
            .collect();
        if marked.is_empty() {
            self.node_on(manager).map(as_focus).into_iter().collect()
        } else {
            marked
        }
    }

    /// The row a plain motion key goes to from the row on, if it is one:
    /// `j` `k` (and the arrows) a row, `h` the parent, `l` the first
    /// child, `G` the last, `gg` the first, half a page with Ctrl+d
    /// Ctrl+u, a page with Ctrl+f Ctrl+b and Page Down Page Up.
    fn motion(&mut self, key: Key, ctrl: bool, rows: &[MapRow], page: usize) -> Option<usize> {
        let last = rows.len().checked_sub(1)?;
        let on = self.place(rows)?;
        let depth = rows.get(on)?.depth;
        let g = std::mem::take(&mut self.g);
        Some(match (key, ctrl) {
            (Key::Char('j') | Key::Down, false) => (on + 1).min(last),
            (Key::Char('k') | Key::Up, false) => on.saturating_sub(1),
            (Key::Char('h') | Key::Left, false) => rows[..on]
                .iter()
                .rposition(|row| row.depth < depth)
                .unwrap_or(on),
            (Key::Char('l') | Key::Right, false) => rows
                .get(on + 1)
                .filter(|row| row.depth > depth)
                .map_or(on, |_| on + 1),
            (Key::Char('G') | Key::End, false) => last,
            (Key::Home, false) => 0,
            (Key::Char('g'), false) if g => 0,
            (Key::Char('g'), false) => {
                self.g = true;
                return None;
            }
            (Key::Char('d'), true) => (on + page / 2).min(last),
            (Key::Char('u'), true) => on.saturating_sub(page / 2),
            (Key::Char('f'), true) | (Key::PageDown, false) => (on + page.max(1)).min(last),
            (Key::Char('b'), true) | (Key::PageUp, false) => on.saturating_sub(page.max(1)),
            _ => return None,
        })
    }

    /// The node on marked, and the one a Shift motion goes to: going back
    /// over a marked node takes the mark off the one left, as vim's
    /// selection shrinks.
    fn extend<A: App>(&mut self, manager: &Manager<A>, to: usize) {
        let rows = rows(manager);
        let (Some(from), Some(next)) = (
            self.place(&rows)
                .and_then(|at| rows.get(at))
                .map(|row| row.node),
            rows.get(to).map(|row| row.node),
        ) else {
            return;
        };
        if from == next {
            if !self.marked.contains(&from) {
                self.marked.push(from);
            }
            return;
        }
        if self.marked.contains(&next) {
            self.marked.retain(|node| *node != from);
        } else {
            if !self.marked.contains(&from) {
                self.marked.push(from);
            }
            self.marked.push(next);
        }
    }

    /// A key, before the pane on is worked out again.
    fn take_key<A: App>(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        if let Some(command) = Self::move_of(chord, manager) {
            self.g = false;
            self.move_on(manager, &command);
            return Flow::Stay;
        }
        if chord.modifier || chord.alt {
            return Flow::Stay;
        }
        // Shift with a letter is the upper-case letter, as vim reads it.
        let key = match chord.key {
            Key::Char(c) if chord.shift => Key::Char(c.to_ascii_uppercase()),
            key => key,
        };
        let rows = rows(manager);
        let page = self.page;
        // Shift with a motion: the nodes passed over marked.
        let lower = match key {
            Key::Char(c @ ('H' | 'J' | 'K' | 'L')) => Some(Key::Char(c.to_ascii_lowercase())),
            Key::Up | Key::Down | Key::Left | Key::Right if chord.shift => Some(key),
            _ => None,
        };
        if let Some(motion) = lower {
            self.g = false;
            if let Some(to) = self.motion(motion, false, &rows, page) {
                self.extend(manager, to);
                self.set(to, &rows);
                self.note = None;
                self.select(manager);
            }
            return Flow::Stay;
        }
        if let Some(to) = self.motion(key, chord.ctrl, &rows, page) {
            self.set(to, &rows);
            self.note = None;
            self.select(manager);
            return Flow::Stay;
        }
        if chord.ctrl {
            return Flow::Stay;
        }
        match key {
            Key::Esc if !self.marked.is_empty() => self.marked.clear(),
            Key::Esc | Key::Char('q') => return Flow::Close,
            Key::Enter => {
                if rows.is_empty() {
                    return Flow::Close;
                }
                self.select(manager);
                let (from, before) = (self.origin.current(), self.origin.previous());
                let tree = manager.tree_mut();
                tree.set_previous(if tree.current() == from {
                    before
                } else {
                    Some(from)
                });
                self.kept = true;
                return Flow::Close;
            }
            Key::Char('y') => {
                let taken = self.taken(manager);
                manager.act("yank");
                manager.yank_nodes(&taken);
                self.marked.clear();
                self.note = manager.message().map(str::to_owned);
            }
            Key::Char('d' | 'x') => {
                let taken = self.taken(manager);
                self.marked.clear();
                self.change(manager, "delete", |m| m.delete_nodes(&taken));
            }
            Key::Char(c @ ('p' | 'P')) => {
                self.change(manager, "put", |m| m.put(c == 'P'));
            }
            Key::Char('u') => self.change(manager, "undo", |m| m.run(&Command::Undo)),
            _ => {}
        }
        Flow::Stay
    }
}

/// The `$mod` keys that send a node to a workspace, as bound:
/// `Alt+Shift+1…0`.
/// The hints of `hints` (a key, what it does, how much it is needed)
/// that fit in `width` cells on a status line, in their order: a space
/// first, each `key does` two spaces apart; the least needed left out
/// until the rest fit.
fn fit_hints<'a>(hints: &[(&'a str, &'a str, u8)], width: usize) -> Vec<(&'a str, &'a str)> {
    let cost = |(key, does, _): &(&str, &str, u8)| {
        i3tui_text::cells::width(key).count() + 1 + i3tui_text::cells::width(does).count() + 2
    };
    let mut kept: Vec<&(&str, &str, u8)> = hints.iter().collect();
    // The last hint's two trailing spaces may run past the edge.
    while kept.iter().map(|hint| cost(hint)).sum::<usize>() + 1 > width + 2 {
        let Some(least) = kept
            .iter()
            .enumerate()
            .min_by_key(|(_, hint)| hint.2)
            .map(|(at, _)| at)
        else {
            break;
        };
        kept.remove(least);
    }
    kept.into_iter()
        .map(|(key, does, _)| (*key, *does))
        .collect()
}

fn send_keys<A: App>(manager: &Manager<A>) -> Option<String> {
    let key = |n: u16| manager.mod_key_of(&Command::MoveToWorkspace(n));
    let first = key(1)?;
    Some(match key(10) {
        Some(last) => format!("{first}…{}", last.rsplit('+').next().unwrap_or(&last)),
        None => first,
    })
}

/// A row's node as the focus names it.
const fn as_focus(node: MapNode) -> Focus {
    match node {
        MapNode::Node(id) => Focus::Node(id),
        MapNode::Float(pane) => Focus::Floating(pane),
    }
}

impl<A: App> Overlay<A> for Map {
    fn kind(&self) -> &'static str {
        "map"
    }

    /// Its keys move and change the tree: a paste would be read as
    /// them.
    fn takes_paste(&self) -> bool {
        false
    }

    fn pane(&self) -> Option<PaneId> {
        None
    }

    /// It shows the whole tree, a pane gone included: it acts on what
    /// is there as each key comes.
    fn closes_with(&self) -> Option<PaneId> {
        None
    }

    fn rises(&self) -> bool {
        true
    }

    fn key(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        self.take_key(chord, manager)
    }

    /// The node on, over the tiling above the panel: the workspace's
    /// area given to it while the map is open.
    fn preview_tree(&self, manager: &Manager<A>, screen: &Screen) -> Option<(MapNode, Rect)> {
        let rows = rows(manager);
        let node = rows.get(self.place(&rows)?)?.node;
        let panel = panel_area(manager, screen.tiling, rows.len());
        let tiling = screen.tiling;
        let area = Rect::new(
            tiling.x,
            tiling.y,
            tiling.width,
            panel.y.saturating_sub(tiling.y),
        );
        (!area.is_empty()).then_some((node, area))
    }

    /// A click on a row goes there, as Enter on it; the wheel moves
    /// the row on, as `j` `k` do; a click outside is Esc.
    fn mouse(
        &mut self,
        mouse: ratatui::crossterm::event::MouseEvent,
        manager: &mut Manager<A>,
    ) -> Option<Flow> {
        // Off the panel, a click goes as any: on the preview it stays,
        // outside it is Esc.
        let said = self
            .hosted
            .as_mut()
            .and_then(|hosted| hosted.mouse(mouse))?;
        for said in said {
            let (Heard::Pick(row) | Heard::On(row)) = said;
            let Some(node) = self.drawn.get(row).copied() else {
                continue;
            };
            self.on.select_key(node, row);
            self.note = None;
            if matches!(said, Heard::Pick(_)) {
                return Some(self.key(Chord::plain(Key::Enter), manager));
            }
            self.select(manager);
        }
        Some(Flow::Stay)
    }

    /// A click off the panel: on the preview it stays, outside it is Esc.
    fn click(&mut self, spot: Option<Spot>, manager: &mut Manager<A>) -> Flow {
        match spot {
            Some(_) => Flow::Stay,
            None => self.key(Chord::plain(Key::Esc), manager),
        }
    }

    fn draw(
        &mut self,
        manager: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        let rows = rows(manager);
        let at = self
            .on
            .resolve(rows.len(), |at| rows.get(at).map(|row| &row.node))
            .unwrap_or(0);
        self.drawn = rows.iter().map(|row| row.node).collect();
        self.marked
            .retain(|node| rows.iter().any(|row| row.node == *node));
        let panel = buf.place(panel_area(manager, screen.tiling, rows.len()));
        if panel.is_empty() {
            return None;
        }
        let marks = if self.marked.is_empty() {
            String::new()
        } else {
            format!(" · {} marked", self.marked.len())
        };
        let mover = manager.show_chord(Chord {
            modifier: true,
            ..Chord::plain(Key::Char('h'))
        });
        // Its title: the map, its marks, what the last change said.
        let title = self.note.as_ref().map_or_else(
            || format!("Map{marks}"),
            |note| format!("Map{marks} · {note}"),
        );
        // The keys, as many as fit, the least needed left out first.
        let send = send_keys(manager);
        let move_keys = format!("{mover}jkl");
        let mut hints = vec![
            ("hjkl", "go", 8),
            ("HJKL", "mark", 3),
            ("y", "yank", 4),
            ("d", "cut", 2),
            ("p P", "put", 5),
            (move_keys.as_str(), "move", 6),
        ];
        if let Some(keys) = send.as_deref() {
            hints.push((keys, "send", 0));
        }
        hints.extend([("Enter", "stay", 1), ("Esc", "back", 7)]);
        // Inside the Drawer's frame and its padding.
        let inside = usize::from(panel.width.saturating_sub(4));
        let hints = fit_hints(&hints, inside)
            .into_iter()
            .map(|(key, does)| (key.to_owned(), does.to_owned()))
            .collect();
        // Its frame and title take three rows, the keys' line one.
        self.page = usize::from(panel.height.saturating_sub(4)).max(1);
        let view = MapView {
            title,
            rows: rows
                .iter()
                .map(|row| {
                    let branch = if row.depth > 0 { "└ " } else { "" };
                    let focused = if row.focused { " ◂ focused" } else { "" };
                    MapLine {
                        text: format!("{}{branch}{}", "  ".repeat(row.depth), row.name),
                        what: format!("{}{focused}", row.what),
                        marked: self.marked.contains(&row.node),
                    }
                })
                .collect(),
            on: at,
            hints,
        };
        let smooth = manager.smooth();
        let hosted = match &mut self.hosted {
            Some(hosted) => {
                hosted.set(view);
                hosted
            }
            None => self.hosted.insert(Hosted::new(MapView::tree, view)),
        };
        hosted.draw(panel, theme, smooth, buf);
        // The node on is previewed over the workspace's area above the
        // panel, drawn before it (`preview_tree`).
        None
    }

    fn closed(&mut self, manager: &mut Manager<A>) {
        if self.kept {
            manager.tree_mut().pin(None);
        } else {
            Overlay::<A>::settle(self, manager.tree_mut());
        }
    }

    fn settle(&self, tree: &mut crate::tree::Tree) {
        tree.restore_focus(&self.origin);
        tree.pin(None);
        tree.tidy();
    }
}

/// What the map's panel shows.
#[derive(Clone, PartialEq)]
struct MapView {
    title: String,
    rows: Vec<MapLine>,
    on: usize,
    /// The keys that fit, and what each does.
    hints: Vec<(String, String)>,
}

/// A row of the panel.
#[derive(Clone, PartialEq)]
struct MapLine {
    /// Its name, set in by its depth.
    text: String,
    /// What it is, and whether it has the focus.
    what: String,
    marked: bool,
}

/// What the panel answers: a row clicked, the wheel's row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Heard {
    Pick(usize),
    On(usize),
}

impl MapView {
    fn tree(&self, out: &Outbox<Heard>) -> Element {
        Drawer::new(component(map_body, (self.clone(), out.clone())))
            .title(self.title.clone())
            .edge(Edge::Bottom)
            .share(100)
            .open(true)
            .into()
    }
}

/// The rows, a mark before each one marked, and the keys under them.
fn map_body(cx: &mut Cx, (view, out): &(MapView, Outbox<Heard>)) -> Element {
    let theme = use_theme(cx);
    let style = |role| Style::new().fg(theme.colour(role));
    let items = view.rows.iter().enumerate().map(|(i, row)| {
        let item = ListItem::new(&row.text)
            .key(i.to_string())
            .detail(&row.what);
        if row.marked {
            item.chip("+", Variant::Warning)
        } else {
            item
        }
    });
    let (picked, moved) = (out.clone(), out.clone());
    let list = List::new(items)
        .border(Border::None)
        .selected(view.on)
        .on_pick(move |key| {
            if let Ok(i) = key.parse() {
                picked.send(Heard::Pick(i));
            }
        })
        .on_select(move |key| {
            if let Ok(i) = key.parse() {
                moved.send(Heard::On(i));
            }
        });
    Element::from(Stack::new().child(list).child(leaf(Hints {
        pairs: view.hints.clone(),
        key: style(Role::Focused),
        does: style(Role::Muted),
    })))
    .layout(Foot)
}

/// The keys, each in the accent and what it does after it.
#[derive(Clone, PartialEq)]
struct Hints {
    pairs: Vec<(String, String)>,
    key: Style,
    does: Style,
}

impl Draw for Hints {
    fn draw(&self, c: &mut KCanvas<'_>, _: &DrawCx) {
        let mut x = 0;
        for (key, does) in &self.pairs {
            x += c.text((x, 0), &CellStr::new(key), self.key).get();
            x += c
                .text((x, 0), &CellStr::new(&format!(" {does}  ")), self.does)
                .get();
        }
    }
}

/// The first child over all but the last row, the second on that row.
struct Foot;

impl Layout for Foot {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.clamp(limits.max)
    }

    fn arrange(&self, area: Rect, _: &mut Children<'_>, out: &mut Vec<Rect>) {
        let rows = area.height.saturating_sub(1);
        out.push(Rect::new(area.x, area.y, area.width, rows));
        out.push(Rect::new(
            area.x,
            area.y + rows,
            area.width,
            area.height - rows,
        ));
    }
}
