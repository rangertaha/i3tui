//! The hit map: what each frame drew where, for the mouse to land on.
//!
//! Drawing records every place a click can mean something (a pane, its
//! lines, its grip, a tab, a chip on the bar, a row of an overlay) with
//! the target it stands for and the layer it was drawn on. Mouse
//! handling only looks a point up here: it never places, measures or
//! lays anything out again, so what a click hits is what was drawn.

use ratatui::layout::{Position, Rect};

use crate::App;
use crate::manager::Manager;
use crate::tree::{NodeId, PaneId};

/// The layers a frame is drawn in, bottom first: a target on a higher
/// layer is on top, and within a layer the one recorded last is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Layer {
    /// The tiled panes, their tabs and a carousel's cards.
    Tiling,
    /// The lines between tiled panes, their grips, exploded outlines.
    Lines,
    /// A floating pane, the nth drawn: a later one is over it.
    Float(u16),
    /// The monitor's box.
    Monitor,
    /// The bar.
    Bar,
    /// The open overlay.
    Overlay,
}

/// What a click on an overlay lands on, as its draw recorded it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spot {
    /// Its box, off anything else: a click there keeps it open.
    Inside,
    /// Row `n` of its list.
    Row(usize),
    /// Choice `n` of a small set drawn apart from its list (the
    /// explorer's forms, a menu's entries).
    Choice(usize),
}

/// The edges of a floating pane under a point: a corner holds two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "four edges")]
pub(crate) struct Edges {
    pub(crate) left: bool,
    pub(crate) right: bool,
    pub(crate) top: bool,
    pub(crate) bottom: bool,
}

/// What a click or a turn of the wheel lands on: what the last draw put
/// there, on top of whatever else is under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// A workspace's chip on the bar.
    Workspace(u16),
    /// A tab or a stacked title: the node it shows.
    Tab(NodeId),
    /// A pane, tiled or floating.
    Pane(PaneId),
    /// A pane's grip, its mode's letter: a drag from it moves the pane.
    Grip(PaneId),
    /// The line between two tiled siblings, drawn as pane `pane`'s right
    /// line (`across`) or top line: `before` (left of it or above it)
    /// and `after` share `span`, the cells the two cover along it.
    Border {
        pane: PaneId,
        before: NodeId,
        after: NodeId,
        across: bool,
        span: (u16, u16),
    },
    /// A floating pane's lines, off its grip: the edges there.
    Edge(PaneId, Edges),
    /// The menu's name at the bar's left end: the menu.
    Menu,
    /// The notices' count on the bar: their list.
    Notices,
    /// An exploded container's outline: the container, selected.
    Group(NodeId),
    /// A row of the monitor: its pane, brought into view.
    Reach(PaneId),
    /// The monitor's box (its title, what no row covers): over the
    /// panes, so a press there is on neither their grips nor their lines.
    Monitor,
    /// The bar, off its chips: a click there does nothing.
    Bar,
    /// The screen's status line: a click there does nothing.
    Status,
    /// The command line, idle, at the left of the status line's row: it
    /// opens.
    Line,
    /// The open overlay.
    Overlay(Spot),
}

impl Target {
    /// The pane it is part of, for what a pane does with a press that
    /// takes nothing of its own (the wheel, the menu).
    pub(crate) const fn pane(self) -> Option<PaneId> {
        match self {
            Self::Pane(pane)
            | Self::Grip(pane)
            | Self::Border { pane, .. }
            | Self::Edge(pane, _) => Some(pane),
            _ => None,
        }
    }

    /// Its kind, as input monitoring names what a click lands on.
    pub(crate) const fn kind(self) -> &'static str {
        match self {
            Self::Workspace(_) => "workspace",
            Self::Tab(_) => "tab",
            Self::Pane(_) | Self::Grip(_) | Self::Border { .. } | Self::Edge(..) => "pane",
            Self::Menu => "menu",
            Self::Notices => "notices",
            Self::Group(_) => "group",
            Self::Reach(_) | Self::Monitor => "monitor",
            Self::Bar => "bar",
            Self::Status => "status line",
            Self::Line => "command line",
            Self::Overlay(_) => "overlay",
        }
    }
}

/// One place a target was drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hit {
    area: Rect,
    target: Target,
    layer: Layer,
}

/// What the last draw put where, for a click to land on.
#[derive(Debug, Clone, Default)]
pub(crate) struct Hits {
    /// Every target, in the order drawn.
    targets: Vec<Hit>,
    /// Each pane's inside, as drawn: where a click in it lands, the part
    /// of it its program shows (past its margin), and the cell of what
    /// its component drew that shows at its corner (a place cropped and
    /// panned: not its first).
    insides: Vec<(PaneId, Rect, Rect, Position)>,
    /// Each pane's inside within its lines as drawn, its status line too:
    /// where an overlay drawn in the pane goes.
    framed: Vec<(PaneId, Rect)>,
    /// The overlay's line typed in, when it has one.
    typing: Option<Rect>,
    /// The row of the overlay's list drawn as the one on.
    row_on: Option<usize>,
    /// The screen drawn on: nothing past it is a target.
    screen: Rect,
}

impl Hits {
    /// Nothing recorded yet, of a frame drawn on `screen`.
    pub(crate) fn on(screen: Rect) -> Self {
        Self {
            screen,
            ..Self::default()
        }
    }

    /// Records that `target` was drawn in `area` on `layer`, over what
    /// came before on it.
    pub(crate) fn put(&mut self, layer: Layer, area: Rect, target: Target) {
        let area = area.intersection(self.screen);
        if !area.is_empty() {
            self.targets.push(Hit {
                area,
                target,
                layer,
            });
        }
    }

    /// Records that pane `pane`'s inside was drawn in `area`, its first
    /// `margin` columns its own ([`crate::Component::margin`]).
    pub(crate) fn inside(&mut self, pane: PaneId, area: Rect, margin: u16) {
        let margin = margin.min(area.width);
        let program = Rect::new(area.x + margin, area.y, area.width - margin, area.height);
        self.insides.push((pane, area, program, Position::ORIGIN));
    }

    /// Records that pane `pane` was drawn with `inner` inside its lines.
    pub(crate) fn framed(&mut self, pane: PaneId, inner: Rect) {
        self.framed.push((pane, inner.intersection(self.screen)));
    }

    /// Pane `pane`'s inside within its lines as drawn, its status line
    /// too: none when it was not drawn, or has no inside.
    pub(crate) fn framed_of(&self, pane: PaneId) -> Option<Rect> {
        self.framed
            .iter()
            .rev()
            .find(|(id, _)| *id == pane)
            .map(|(_, inner)| *inner)
            .filter(|inner| !inner.is_empty())
    }

    /// Records that pane `pane`'s inside, last recorded, shows what its
    /// component drew from cell `from` (rows skipped, columns panned).
    pub(crate) fn cropped(&mut self, pane: PaneId, from: Position) {
        if let Some(inside) = self.insides.iter_mut().rev().find(|(id, ..)| *id == pane) {
            inside.3 = from;
        }
    }

    /// Screen point `at` as a cell of what pane `pane`'s component drew:
    /// the one way a click, a pick or the mouse reaches it, a cropped
    /// place's offset added. None outside its inside.
    pub(crate) fn cell_of(&self, pane: PaneId, at: Position) -> Option<Position> {
        let (_, inside, _, from) = self.insides.iter().rev().find(|(id, ..)| *id == pane)?;
        inside
            .contains(at)
            .then(|| Position::new(at.x - inside.x + from.x, at.y - inside.y + from.y))
    }

    /// Where pane `pane`'s cropped place starts in what its component
    /// drew: the origin for a place showing it whole.
    pub(crate) fn crop_of(&self, pane: PaneId) -> Position {
        self.insides
            .iter()
            .rev()
            .find(|(id, ..)| *id == pane)
            .map_or(Position::ORIGIN, |inside| inside.3)
    }

    /// Pane `pane`'s inside, as drawn.
    pub(crate) fn inside_of(&self, pane: PaneId) -> Option<Rect> {
        self.insides
            .iter()
            .rev()
            .find(|(id, ..)| *id == pane)
            .map(|(_, area, ..)| *area)
    }

    /// The part of pane `pane`'s inside its program shows, as drawn in
    /// this view: where a mouse reaches it.
    pub(crate) fn program_of(&self, pane: PaneId) -> Option<Rect> {
        self.insides
            .iter()
            .rev()
            .find(|(id, ..)| *id == pane)
            .map(|(_, _, program, _)| *program)
    }

    /// Screen point `at` as a cell of what pane `pane`'s program shows,
    /// held to it: as drawn last, else as it was at the press (`was`:
    /// it left the view since).
    pub(crate) fn held_cell(&self, pane: PaneId, at: Position, was: Rect) -> Position {
        let inside = self.program_of(pane).unwrap_or(was);
        let from = self.crop_of(pane);
        Position::new(
            at.x.saturating_sub(inside.x)
                .min(inside.width.saturating_sub(1))
                .saturating_add(from.x),
            at.y.saturating_sub(inside.y)
                .min(inside.height.saturating_sub(1))
                .saturating_add(from.y),
        )
    }

    /// Screen point `at` held to pane `pane`'s inside, and whether it is
    /// past its foot (true) or its top (false): a drag picking past its
    /// edge. None when it has no inside.
    pub(crate) fn held_inside(
        &self,
        pane: PaneId,
        at: Position,
    ) -> Option<(Position, Option<bool>)> {
        let inside = self.inside_of(pane).filter(|inside| !inside.is_empty())?;
        let kept = Position::new(
            at.x.clamp(inside.x, inside.right() - 1),
            at.y.clamp(inside.y, inside.bottom() - 1),
        );
        let past = if at.y < inside.y {
            Some(false)
        } else if at.y >= inside.bottom() {
            Some(true)
        } else {
            None
        };
        Some((kept, past))
    }

    /// Every target at `at`, the one on top first.
    pub(crate) fn under(&self, at: Position) -> Vec<Target> {
        let mut under: Vec<(usize, &Hit)> = self
            .targets
            .iter()
            .enumerate()
            .filter(|(_, hit)| hit.area.contains(at))
            .collect();
        under.sort_by_key(|(index, hit)| std::cmp::Reverse((hit.layer, *index)));
        under.into_iter().map(|(_, hit)| hit.target).collect()
    }

    /// Records the overlay's line typed in.
    pub(crate) const fn set_typing(&mut self, line: Option<Rect>) {
        self.typing = line;
    }

    /// Records the row of the overlay's list drawn as the one on.
    pub(crate) const fn set_row_on(&mut self, row: Option<usize>) {
        self.row_on = row;
    }

    /// The part of pane `pane`'s inside its program shows, when `at` is
    /// in it.
    pub(crate) fn program_at(&self, pane: PaneId, at: Position) -> Option<Rect> {
        self.program_of(pane).filter(|program| program.contains(at))
    }

    /// What is on top at `at`: the highest layer, the last drawn on it.
    pub(crate) fn at(&self, at: Position) -> Option<Target> {
        self.top(at).map(|hit| hit.target)
    }

    fn top(&self, at: Position) -> Option<&Hit> {
        self.targets
            .iter()
            .enumerate()
            .filter(|(_, hit)| hit.area.contains(at))
            .max_by_key(|(index, hit)| (hit.layer, *index))
            .map(|(_, hit)| hit)
    }

    /// Every target recorded, bottom first, each with its area: for the
    /// tests that check a click at any of its cells reaches it.
    pub(crate) fn listed(&self) -> Vec<(Rect, Layer, Target)> {
        let mut hits: Vec<(usize, &Hit)> = self.targets.iter().enumerate().collect();
        hits.sort_by_key(|(index, hit)| (hit.layer, *index));
        hits.into_iter()
            .map(|(_, hit)| (hit.area, hit.layer, hit.target))
            .collect()
    }
}

/// One place the last draw recorded for the mouse, as a test reads it.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitArea {
    /// Where it was drawn.
    pub area: Rect,
    /// What a click there reaches, as debug text (`Pane(3)`, `Tab(..)`).
    pub target: String,
    /// The pane it is part of, if any.
    pub pane: Option<PaneId>,
    /// Its place among the others, bottom first: one higher is over it.
    pub z: usize,
}

impl<A: App> Manager<A> {
    /// Every place the last draw recorded for the mouse, bottom first.
    #[doc(hidden)]
    #[must_use]
    pub fn hit_areas(&self) -> Vec<HitArea> {
        self.hits
            .listed()
            .into_iter()
            .enumerate()
            .map(|(z, (area, _, target))| HitArea {
                area,
                target: format!("{target:?}"),
                pane: target.pane(),
                z,
            })
            .collect()
    }

    /// What a click at `at` reaches, as the mouse reads it, as debug text.
    #[doc(hidden)]
    #[must_use]
    pub fn hit_at(&self, at: Position) -> Option<String> {
        self.hits.at(at).map(|target| format!("{target:?}"))
    }

    /// The screen the last draw drew on, or the one [`Manager::resize_screen`]
    /// set since.
    #[doc(hidden)]
    #[must_use]
    pub fn drawn_screen(&self) -> Rect {
        self.hits.screen
    }

    /// Takes `screen` as the size the next draw is on, the way a terminal
    /// resize does. What was hit stays until that draw.
    #[doc(hidden)]
    pub fn resize_screen(&mut self, screen: Rect) {
        self.hits.screen = screen;
    }

    /// Pane `pane`'s inside as the last draw drew it.
    #[doc(hidden)]
    #[must_use]
    pub fn drawn_inside(&self, pane: PaneId) -> Option<Rect> {
        self.hits.inside_of(pane)
    }

    /// The open overlay's line typed in, as the last draw drew it.
    #[doc(hidden)]
    #[must_use]
    pub fn drawn_typing(&self) -> Option<Rect> {
        self.hits.typing
    }

    /// The row of the open overlay's list the last draw drew as the one
    /// on, when it drew a list.
    #[doc(hidden)]
    #[must_use]
    pub fn drawn_row_on(&self) -> Option<usize> {
        self.hits.row_on
    }
}
