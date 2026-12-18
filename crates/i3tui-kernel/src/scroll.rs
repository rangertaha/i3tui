//! Scrolling, for any container: an offset kept on the node, the keys
//! and the wheel that move it, and only the rows near the viewport
//! mounted. See docs/kernel/large-data.md.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::rc::Rc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

use crate::draw::{AnyDraw, DrawCx};
use crate::element::{Attrs, Element, ElementKind, Key};
use crate::event::{Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind};
use crate::height_index::HeightIndex;
use crate::hooks::Slot;
use crate::kernel::{Kernel, Viewport};
use crate::layout::{Limits, Size};
use crate::reconcile::{flatten, name, segments};
use crate::tree::{NodeId, Shown, Tree};
use crate::virtual_list::{Edge, ListSpec};
use crate::wrappers::guard;

/// Rows the wheel moves a notch.
const WHEEL_ROWS: u64 = 3;

/// How many times a draw lays out again for rows a scroll mounted, so
/// the frame shows them. What's left waits for the next frame.
pub(crate) const MAX_REWINDOWS: u32 = 4;

/// Which ways a container's content can be larger than its rect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Scroll {
    /// Children get the rect they're given.
    #[default]
    None,
    /// Children one under another, scrolled up and down.
    Vertical,
    /// Children side by side, scrolled left and right.
    Horizontal,
    /// Children one under another, each as wide as it wants, scrolled
    /// both ways.
    Both,
}

impl Element {
    /// Lets this container's content be larger than its rect. Its
    /// children are placed one after another along the way it scrolls,
    /// each as big as it measures, and its own layout isn't used.
    ///
    /// Only children near the viewport are mounted, see
    /// [`Element::overscan`]. One that has focus, or keeps state with
    /// `use_persisted`, stays mounted however far it's scrolled. One
    /// scrolled out gets its state back when it mounts again, for a few
    /// windows' worth of rows.
    #[must_use]
    pub fn scroll(mut self, scroll: Scroll) -> Self {
        self.attrs.scroll = scroll;
        self
    }

    /// How many rows above and below the viewport stay mounted, so a
    /// short scroll finds them ready. Two viewports by default.
    #[must_use]
    pub fn overscan(mut self, rows: u16) -> Self {
        self.attrs.overscan = Some(rows);
        self
    }
}

/// What a scrolling container's rows are made from.
enum Rows {
    /// Its children, each with its path segment.
    Elements(Vec<(Element, Rc<str>)>),
    /// A row function, see [`crate::VirtualList`].
    List(Rc<ListSpec>),
}

/// What a scrolling container keeps between frames.
///
/// The offset isn't saved in snapshots yet.
pub(crate) struct Scroller {
    mode: Scroll,
    overscan: Option<u16>,
    rows: Rows,
    heights: HeightIndex,
    /// Rows scrolled past along the way it scrolls, as shown.
    offset: u64,
    /// Where the user, or focus, put the top of the viewport: a row and
    /// how far into it. A resize clamps what's shown but leaves this, so
    /// when the room comes back so do the rows that were there.
    want: (u64, u64),
    /// Columns scrolled past, with [`Scroll::Both`].
    cross: u64,
    /// Where the user, or focus, put it across. A narrower view clamps
    /// `cross` but leaves this, so it's back when the room is.
    want_cross: u64,
    /// The widest row laid out, with [`Scroll::Both`].
    wide: u16,
    /// The viewport's length along the way it scrolls, at the last layout.
    view: u16,
    /// Its width across, at the last layout.
    cross_view: u16,
    /// Keeps the last row in view as rows are added.
    following: bool,
    /// A `g` came, a second goes to the top.
    pending_g: bool,
    /// Laid out once, so [`Edge::Bottom`] has been applied.
    placed: bool,
    /// The rows mounted at the last windowing.
    window: Range<u64>,
    /// The state of rows that left the window and are still in the data,
    /// oldest first, by segment: each component under the row by path,
    /// with the slots it had. A row mounting again gets them back.
    stash: Stash,
}

/// What to stash of a row that left a window, see `Tree::plan_row`:
/// its components by path, and for each scroll in it, by path, the
/// stash it had and a plan for each of its rows by segment.
#[derive(Default)]
pub(crate) struct RowPlan {
    pub(crate) components: Vec<(NodeId, Rc<str>)>,
    pub(crate) inner: Vec<InnerPlan>,
}

/// A scroll inside a row: its path, the stash it had, and a plan for
/// each of its rows by segment.
pub(crate) type InnerPlan = (Rc<str>, Stash, Vec<(Rc<str>, RowPlan)>);

/// Rows' state kept by a scroller, oldest first, by segment.
pub(crate) type Stash = VecDeque<(Rc<str>, RowState)>;

/// The state of a row: each of its components' slots by path, and the
/// stash of each scrolling container in it by path, so rows of a scroll
/// inside a row keep their state when the outer row goes and comes back.
#[derive(Default)]
pub(crate) struct RowState {
    pub(crate) slots: Vec<(Rc<str>, Vec<Slot>)>,
    pub(crate) inner: Vec<(Rc<str>, Stash)>,
}

/// Where a scroller wants to be once End, or a start at the bottom, put
/// it at the end: still the end as rows measure taller or shorter than
/// the estimate.
const AT_END: (u64, u64) = (u64::MAX, 0);

/// How many windows of rows a scroller stashes the state of.
const STASHED_WINDOWS: u64 = 4;

/// The row index in a list row's segment, `Name#i`.
fn row_of(segment: &str) -> Option<u64> {
    segment.rsplit_once('#')?.1.parse().ok()
}

impl Scroller {
    /// Its stash, taken off it, `None` when it holds nothing.
    pub(crate) fn take_stash(&mut self) -> Option<Stash> {
        (!self.stash.is_empty()).then(|| std::mem::take(&mut self.stash))
    }

    /// Takes back a stash it had before it was mounted again.
    pub(crate) fn give_stash(&mut self, stash: Stash) {
        self.stash = stash;
    }

    fn new(attrs: &Attrs) -> Self {
        let (rows, heights) = match &attrs.list {
            Some(list) => (
                Rows::List(Rc::clone(list)),
                HeightIndex::new(list.len, list.estimate),
            ),
            None => (Rows::Elements(Vec::new()), HeightIndex::new(0, 1)),
        };
        Self {
            mode: attrs.scroll,
            overscan: attrs.overscan,
            rows,
            heights,
            offset: 0,
            want: (0, 0),
            cross: 0,
            want_cross: 0,
            wide: 0,
            view: 0,
            cross_view: 0,
            following: false,
            pending_g: false,
            placed: false,
            window: 0..0,
            stash: VecDeque::new(),
        }
    }

    fn list(&self) -> Option<&ListSpec> {
        match &self.rows {
            Rows::List(list) => Some(list),
            Rows::Elements(_) => None,
        }
    }

    /// Whether row `row` meets the viewport along the way it scrolls.
    fn row_in_view(&self, row: u64) -> bool {
        if row >= self.heights.len() {
            return false;
        }
        let start = self.heights.offset_of(row);
        let end = start + u64::from(self.heights.get(row).max(1));
        start < self.offset + u64::from(self.view) && end > self.offset
    }

    fn max_offset(&self) -> u64 {
        self.heights.total().saturating_sub(u64::from(self.view))
    }

    fn max_cross(&self) -> u64 {
        u64::from(self.wide.saturating_sub(self.cross_view))
    }

    fn at_bottom(&self) -> bool {
        self.placed && self.offset >= self.max_offset()
    }

    /// Moves the offset to `offset`, as the user or focus asked, and
    /// keeps the row there as where it wants to be.
    fn go(&mut self, offset: u64) {
        self.offset = offset;
        self.want = if offset == 0 || self.heights.is_empty() {
            (0, 0)
        } else {
            let row = self.heights.row_at(offset);
            (row, offset - self.heights.offset_of(row))
        };
    }

    /// Puts the offset back on the row it wants, as heights changed
    /// since it was put there. Following, the end is where it wants to
    /// be, see [`Tree::layout_scroll`].
    fn restore(&mut self) {
        if self.following || self.heights.is_empty() {
            return;
        }
        if self.want == AT_END {
            self.offset = self.max_offset();
            return;
        }
        let (row, into) = self.want;
        if row >= self.heights.len() {
            // Rows went from under it, the last there is will do.
            self.go(self.heights.total());
            return;
        }
        let into = into.min(u64::from(self.heights.get(row)).saturating_sub(1));
        self.offset = self.heights.offset_of(row) + into;
    }

    /// The rows that should be mounted: those meeting the viewport and
    /// the overscan either side.
    fn range(&self) -> Range<u64> {
        if self.heights.is_empty() {
            return 0..0;
        }
        let around = u64::from(self.overscan.unwrap_or(self.view.saturating_mul(2)));
        let top = self.offset.saturating_sub(around);
        let bottom = self
            .offset
            .saturating_add(u64::from(self.view))
            .saturating_add(around);
        if bottom <= top {
            return 0..0;
        }
        // `row_at` gives the last row starting at `top`: rows measured 0
        // tall before it start there too, and are taken in, else they
        // are never mounted to be measured again.
        let mut first = self.heights.row_at(top);
        while first > 0
            && self.heights.get(first - 1) == 0
            && self.heights.offset_of(first - 1) >= top
        {
            first -= 1;
        }
        first..self.heights.row_at(bottom - 1) + 1
    }

    /// Moves the offset by `by` rows. Going up stops following.
    fn by(&mut self, by: i64) {
        if by < 0 {
            self.following = false;
        }
        self.go(self.offset.saturating_add_signed(by).min(self.max_offset()));
    }

    fn go_end(&mut self) {
        self.go(self.max_offset());
        self.want = AT_END;
        self.following = self.list().is_some_and(|list| list.follow);
    }

    fn go_top(&mut self) {
        self.go(0);
        self.following = false;
    }

    fn cross_by(&mut self, by: i64) {
        self.cross = self.cross.saturating_add_signed(by).min(self.max_cross());
        self.want_cross = self.cross;
    }

    /// Takes the new list a render gave: rows added at the top push the
    /// offset down by their height, so the row on screen stays still,
    /// and rows added at the bottom are followed when following.
    fn take_list(&mut self, new: &Rc<ListSpec>) -> u64 {
        let Rows::List(old) = &self.rows else {
            self.heights = HeightIndex::new(new.len, new.estimate);
            self.rows = Rows::List(Rc::clone(new));
            return 0;
        };
        let added = new.prepended.saturating_sub(old.prepended);
        // End holds the end only for a list that follows: one that
        // doesn't stays on the rows it shows as rows come. Not when it
        // showed none, so a list that starts at the bottom still opens
        // at its end once its first rows load.
        if !new.follow && self.want == AT_END && old.len > 0 && (new.len != old.len || added > 0) {
            self.go(self.offset);
        }
        let bottom = self.at_bottom();
        // At the very top the new rows show, as there's nowhere above to
        // keep them. A capped list drops as many off the bottom, so its
        // length may not grow at all.
        let shift = if added > 0 && added <= new.len {
            self.heights.push_front(added, new.estimate);
            if self.want != (0, 0) && self.want != AT_END {
                self.want.0 += added;
            }
            added
        } else {
            0
        };
        let len = self.heights.len();
        if new.len >= len {
            self.heights.push_back(new.len - len, new.estimate);
        } else if shift > 0 && new.len >= added {
            // Rows went off the bottom to make room for the new ones.
            self.heights.truncate(new.len);
            self.stash
                .retain(|(segment, _)| row_of(segment).is_some_and(|row| row < new.len));
        } else {
            self.heights = HeightIndex::new(new.len, new.estimate);
            // Rows that went from the data take their state with them.
            self.stash
                .retain(|(segment, _)| row_of(segment).is_some_and(|row| row < new.len));
        }
        // Rows renumbered by those added on top aren't the rows stashed
        // under their old numbers any more.
        if added > 0 {
            self.stash.clear();
        }
        self.restore();
        if !new.follow {
            self.following = false;
        } else if new.len > len && bottom {
            self.following = true;
        }
        self.rows = Rows::List(Rc::clone(new));
        shift
    }

    /// Whether row `i`, one of its children, holds a focusable as built,
    /// see [`holds_focusable`]. `None` for a list's rows.
    fn child_focusable(&self, i: u64) -> Option<bool> {
        let Rows::Elements(rows) = &self.rows else {
            return None;
        };
        let (element, _) = rows.get(usize::try_from(i).ok()?)?;
        Some(holds_focusable(element))
    }

    /// The element and segment of row `i`.
    fn row(&self, i: u64) -> Option<(Element, Rc<str>)> {
        match &self.rows {
            Rows::Elements(rows) => {
                let (element, segment) = rows.get(usize::try_from(i).ok()?)?;
                Some((element.clone(), Rc::clone(segment)))
            }
            Rows::List(list) => {
                if i >= list.len {
                    return None;
                }
                let element = match (list.row)(i) {
                    // A row is one container, so its children have one
                    // place to go.
                    Element {
                        kind: ElementKind::Fragment(children),
                        ..
                    } => children
                        .into_iter()
                        .fold(crate::Stack::new(), crate::Stack::child)
                        .into(),
                    element => element,
                };
                let segment = format!("{}#{i}", name(&element)).into();
                Some((element.key(i), segment))
            }
        }
    }

    /// Row `row`'s whole size, `width` wide in [`Scroll::Both`], and
    /// where it shows in `area`: an empty rect when it's out of view.
    fn place(&self, row: u64, width: u16, area: Rect) -> (Size, Shown) {
        let vertical = self.mode != Scroll::Horizontal;
        let both = self.mode == Scroll::Both;
        let start = self.heights.offset_of(row);
        let length = self.heights.get(row);
        let low = start.max(self.offset);
        let high = (start + u64::from(length)).min(self.offset + u64::from(self.view));
        // Rows are at most u16 long and what shows is inside the
        // viewport, so these all fit.
        let fit = |n: u64| u16::try_from(n).unwrap_or(u16::MAX);
        let (whole, left) = match self.mode {
            Scroll::Horizontal => (
                Size {
                    width: length,
                    height: area.height,
                },
                0,
            ),
            Scroll::Both => (
                Size {
                    width,
                    height: length,
                },
                self.cross,
            ),
            Scroll::Vertical | Scroll::None => (
                Size {
                    width: area.width,
                    height: length,
                },
                0,
            ),
        };
        let right = (left + u64::from(area.width)).min(u64::from(whole.width));
        let on = if low >= high || (both && left >= right) {
            Rect::ZERO
        } else if vertical {
            let across = if both { fit(right - left) } else { area.width };
            let y = area.y.saturating_add(fit(low - self.offset));
            Rect::new(area.x, y, across, fit(high - low))
        } else {
            let x = area.x.saturating_add(fit(low - self.offset));
            Rect::new(x, area.y, fit(high - low), area.height)
        };
        let from = if vertical {
            (fit(left), fit(low.saturating_sub(start)))
        } else {
            (fit(low.saturating_sub(start)), 0)
        };
        let on = on.intersection(area);
        (whole, Shown { on, from })
    }

    /// The size the scrolling container wants inside `limits`: its
    /// content along the way it scrolls, `total` long, all it can get
    /// across.
    fn measure(&self, limits: Limits, total: u64) -> Size {
        let total = u16::try_from(total).unwrap_or(u16::MAX);
        let size = match self.mode {
            Scroll::Horizontal => Size {
                width: total,
                height: limits.max.height,
            },
            Scroll::Both => Size {
                width: self.wide.max(limits.max.width),
                height: total,
            },
            Scroll::Vertical | Scroll::None => Size {
                width: limits.max.width,
                height: total,
            },
        };
        limits.clamp(size)
    }
}

impl Tree {
    /// Gives node `id` the scrolling `attrs` ask for: a scroller made,
    /// changed or taken away. Before its children are reconciled, so
    /// they go through the window.
    pub(crate) fn set_scroll(&mut self, id: NodeId, attrs: &Attrs) {
        let node = self.node_mut(id);
        if attrs.scroll == Scroll::None {
            if node.scroll.take().is_some() {
                // Its children were a window, a component renders all of them.
                self.mark_dirty(id, crate::Why::Parent);
                self.touch(id);
            }
            return;
        }
        let Some(scroller) = &mut node.scroll else {
            node.scroll = Some(Box::new(Scroller::new(attrs)));
            // A component that was there before renders again, so all its
            // children go through the window.
            if self.is_component(id) {
                self.mark_dirty(id, crate::Why::Parent);
            }
            return;
        };
        let changed = scroller.mode != attrs.scroll || scroller.overscan != attrs.overscan;
        scroller.mode = attrs.scroll;
        scroller.overscan = attrs.overscan;
        let shift = match &attrs.list {
            Some(list) => scroller.take_list(list),
            None => 0,
        };
        if shift > 0 {
            self.shift_rows(id, shift);
        }
        if changed {
            self.touch(id);
        }
    }

    /// Renumbers a list's mounted rows after `by` rows came above them,
    /// so each keeps its state under its new index.
    fn shift_rows(&mut self, id: NodeId, by: u64) {
        let parent_path = Rc::clone(&self.node(id).path);
        for child in self.node(id).children.clone() {
            let node = self.node_mut(child);
            node.row += by;
            let row = node.row;
            node.key = Some(Key::Int(row));
            let name = node
                .segment
                .rsplit_once('#')
                .map_or(&*node.segment, |(name, _)| name);
            let segment: Rc<str> = format!("{name}#{row}").into();
            let path = format!("{parent_path}/{segment}").into();
            self.set_path(child, segment, path);
        }
        self.touch(id);
    }

    /// Reconciles a scrolling container: keeps all its elements and
    /// mounts the ones in its window.
    pub(crate) fn reconcile_scroll(&mut self, id: NodeId, elements: Vec<Element>) {
        if let Some(scroller) = &mut self.node_mut(id).scroll
            && let Rows::Elements(rows) = &mut scroller.rows
        {
            let mut flat = Vec::with_capacity(elements.len());
            flatten(elements, &mut flat);
            let named = segments(&flat);
            let before: Vec<Rc<str>> = rows.iter().map(|(_, segment)| Rc::clone(segment)).collect();
            *rows = flat
                .into_iter()
                .zip(named)
                .map(|(element, segment)| (element, segment.into()))
                .collect();
            let len = rows.len() as u64;
            let had = scroller.heights.len();
            let segments: HashSet<&Rc<str>> = rows.iter().map(|(_, segment)| segment).collect();
            scroller
                .stash
                .retain(|(segment, _)| segments.contains(segment));
            let same = before.len() <= rows.len()
                && before
                    .iter()
                    .zip(rows.iter())
                    .all(|(was, (_, now))| was == now);
            if same {
                scroller.heights.push_back(len - had, 1);
            } else {
                // Rows went or moved: each keeps the height it measured,
                // by its segment. Else the offset is read over the
                // wrong heights and every row on screen is let go.
                let mut was: HashMap<&str, VecDeque<u64>> = HashMap::new();
                for (at, segment) in (0u64..).zip(&before) {
                    was.entry(segment).or_default().push_back(at);
                }
                let mut heights = HeightIndex::new(len, 1);
                for (at, (_, segment)) in (0u64..).zip(rows.iter()) {
                    if let Some(from) = was.get_mut(&**segment).and_then(VecDeque::pop_front) {
                        let height = scroller.heights.get(from);
                        if height != 1 {
                            heights.set(at, height);
                        }
                    }
                }
                scroller.heights = heights;
            }
        }
        self.window(id);
    }

    /// Mounts the rows of scrolling container `id` that meet its
    /// viewport and overscan, and unmounts the rest, but for those
    /// [`Tree::keep`] holds.
    pub(crate) fn window(&mut self, id: NodeId) {
        let Some(scroller) = self.node_mut(id).scroll.take() else {
            return;
        };
        let range = scroller.range();
        // A VirtualList's rows come from the app's row function. If it
        // panics the scroller goes back, the rows stay as they were and
        // the list shows the failure.
        let built = guard(|| self.rows_for(id, &scroller, range.clone()));
        let in_data: HashSet<Rc<str>> = match &scroller.rows {
            Rows::Elements(rows) => rows.iter().map(|(_, s)| Rc::clone(s)).collect(),
            Rows::List(_) => HashSet::new(),
        };
        let len = scroller.heights.len();
        let list = scroller.list().is_some();
        self.node_mut(id).scroll = Some(scroller);
        match built {
            Ok(rows) => {
                self.unstash(id, &rows);
                let in_data = |segment: &str| {
                    if list {
                        row_of(segment).is_some_and(|row| row < len)
                    } else {
                        in_data.contains(segment)
                    }
                };
                self.reconcile_rows(id, rows, &in_data);
                if let Some(scroller) = &mut self.node_mut(id).scroll {
                    scroller.window = range;
                }
            }
            Err(message) => self.failures.get_mut().push((id, message)),
        }
    }

    /// Hands the stashed state of rows of `id` about to mount back, for
    /// their components to take as they mount.
    fn unstash(&mut self, id: NodeId, rows: &[(u64, Element, Rc<str>)]) {
        let mounted: HashSet<Rc<str>> = self
            .node(id)
            .children
            .iter()
            .map(|child| Rc::clone(&self.node(*child).segment))
            .collect();
        let Some(scroller) = self.node_mut(id).scroll.as_mut() else {
            return;
        };
        let coming: HashSet<&Rc<str>> = rows
            .iter()
            .map(|(_, _, segment)| segment)
            .filter(|segment| !mounted.contains(*segment))
            .collect();
        if coming.is_empty() || scroller.stash.is_empty() {
            return;
        }
        let mut back = Vec::new();
        let mut inner = Vec::new();
        scroller.stash.retain_mut(|(segment, state)| {
            if coming.contains(segment) {
                back.append(&mut state.slots);
                inner.append(&mut state.inner);
                false
            } else {
                true
            }
        });
        self.restoring.extend(back);
        self.restoring_stashes.extend(inner);
    }

    /// Keeps the state of a row of scroller `id` that left its window,
    /// dropping the oldest past [`STASHED_WINDOWS`] windows of rows.
    pub(crate) fn stash(&mut self, id: NodeId, segment: Rc<str>, state: RowState) {
        let Some(scroller) = self.get_mut(id).and_then(|node| node.scroll.as_mut()) else {
            return;
        };
        scroller.stash.retain(|(at, _)| *at != segment);
        scroller.stash.push_back((segment, state));
        let window = scroller
            .window
            .end
            .saturating_sub(scroller.window.start)
            .max(1);
        let cap = usize::try_from(window.saturating_mul(STASHED_WINDOWS)).unwrap_or(usize::MAX);
        while scroller.stash.len() > cap {
            scroller.stash.pop_front();
        }
    }

    /// The rows of scrolling container `id` to mount: those in `range`,
    /// and those kept out of it.
    fn rows_for(
        &self,
        id: NodeId,
        scroller: &Scroller,
        range: Range<u64>,
    ) -> Vec<(u64, Element, Rc<str>)> {
        let mut rows: Vec<(u64, Element, Rc<str>)> = range
            .filter_map(|i| {
                scroller
                    .row(i)
                    .map(|(element, segment)| (i, element, segment))
            })
            .collect();
        let shown: HashSet<Rc<str>> = rows.iter().map(|(_, _, s)| Rc::clone(s)).collect();
        // Where each plain child is now, by segment.
        let places: HashMap<Rc<str>, u64> = match &scroller.rows {
            Rows::Elements(all) => all
                .iter()
                .enumerate()
                .map(|(i, (_, segment))| (Rc::clone(segment), i as u64))
                .collect(),
            Rows::List(_) => HashMap::new(),
        };
        // Rows kept out of the window get their newest element too, so
        // their props and handlers are current. One gone from the data
        // goes.
        for child in &self.node(id).children {
            let node = self.node(*child);
            if !self.keep.contains(child) || shown.contains(&node.segment) {
                continue;
            }
            let at = match &scroller.rows {
                Rows::Elements(_) => places.get(&node.segment).copied(),
                Rows::List(_) => Some(node.row),
            };
            if let Some((at, (element, segment))) = at.and_then(|at| Some((at, scroller.row(at)?)))
            {
                rows.push((at, element, segment));
            }
        }
        rows
    }

    /// The rows scrolling container `id` mounted at its last windowing.
    pub(crate) fn window_of(&self, id: NodeId) -> Option<Range<u64>> {
        self.get(id)?.scroll.as_ref().map(|s| s.window.clone())
    }

    /// The offset of scrolling container `id` and the most it can be,
    /// for the test kit.
    #[cfg(feature = "testing")]
    pub(crate) fn scroll_offset(&self, id: NodeId) -> Option<(u64, u64)> {
        let scroller = self.get(id)?.scroll.as_ref()?;
        Some((scroller.offset, scroller.max_offset()))
    }

    /// Where scrolling container `id` wants to be: a row and how far
    /// into it.
    pub(crate) fn scroll_want(&self, id: NodeId) -> Option<(u64, u64)> {
        self.get(id)?.scroll.as_ref().map(|scroller| scroller.want)
    }

    /// Where scrolling container `id` wants to be and whether it follows
    /// its end, to put it back with [`Tree::scroll_reset`].
    pub(crate) fn scroll_mark(&self, id: NodeId) -> Option<ScrollMark> {
        self.get(id)?
            .scroll
            .as_ref()
            .map(|scroller| (scroller.want, scroller.following))
    }

    /// Puts scrolling container `id` back to `mark`, as it was before a
    /// search through its rows moved it. Its window is left to mount.
    pub(crate) fn scroll_reset(&mut self, id: NodeId, mark: ScrollMark) {
        let Some(scroller) = self.get_mut(id).and_then(|node| node.scroll.as_mut()) else {
            return;
        };
        let (want, following) = mark;
        scroller.want = want;
        scroller.following = following;
        scroller.restore();
        // Following, the end is where it is. The window goes by the
        // offset, so it's put there now, not at the next layout.
        if following {
            scroller.offset = scroller.max_offset();
        }
        self.touch(id);
    }

    /// Whether the rows on `trail`, a node and what's above it nearest
    /// first, are each in their scroller's viewport, by where the
    /// scrollers are now. A row with no height counts by where it starts.
    pub(crate) fn trail_in_view(&self, trail: &[NodeId]) -> bool {
        trail.windows(2).all(|pair| {
            let (Some(child), Some(parent)) = (self.get(pair[0]), self.get(pair[1])) else {
                return false;
            };
            match &parent.scroll {
                Some(scroller) if child.parent == Some(pair[1]) => scroller.row_in_view(child.row),
                _ => true,
            }
        })
    }

    /// Puts scrolling container `id` back where it wanted to be, `to`,
    /// if it's still where it was put, `from`, and says whether it did.
    /// Otherwise something moved it since, and that stays.
    pub(crate) fn scroll_back(&mut self, id: NodeId, to: (u64, u64), from: (u64, u64)) -> bool {
        let Some(scroller) = self.get_mut(id).and_then(|node| node.scroll.as_mut()) else {
            return false;
        };
        if scroller.want != from {
            return false;
        }
        scroller.want = to;
        scroller.restore();
        self.touch(id);
        true
    }

    /// Takes the scrolling containers whose window is out of date.
    pub(crate) fn take_stale(&mut self) -> Vec<NodeId> {
        std::mem::take(&mut self.stale)
    }

    /// Lays out scrolling container `id` in `area`: its rows measured,
    /// the offset kept on the same row as heights change, and each row
    /// placed at its offset, cut to the viewport.
    pub(crate) fn layout_scroll(&mut self, id: NodeId, area: Rect, viewport: Viewport) {
        let Some(mut scroller) = self.node_mut(id).scroll.take() else {
            return;
        };
        let ids = self.node(id).children.clone();
        if area.is_empty() {
            // No room hides it, and like anything hidden it keeps what it
            // holds: its rows, its offset and the viewport it had, so the
            // same rows are there when it has room again.
            for child in &ids {
                self.node_mut(*child).shown = None;
                self.layout(*child, Rect::ZERO, viewport);
            }
            self.node_mut(id).scroll = Some(scroller);
            return;
        }
        let vertical = scroller.mode != Scroll::Horizontal;
        let both = scroller.mode == Scroll::Both;
        // Rows are measured against all the room there is along the
        // scroll, so a tall row gets its real height. One that answers
        // the whole limit didn't say, it gets one viewport, not 65535 rows.
        let limits = Limits {
            min: Size::default(),
            max: match scroller.mode {
                Scroll::Horizontal => Size {
                    width: u16::MAX,
                    height: area.height,
                },
                Scroll::Both => Size {
                    width: u16::MAX,
                    height: u16::MAX,
                },
                Scroll::Vertical | Scroll::None => Size {
                    width: area.width,
                    height: u16::MAX,
                },
            },
        };
        let said = |n: u16, view: u16| if n == u16::MAX { view.max(1) } else { n };
        let mut widths = Vec::with_capacity(ids.len());
        let mut wide = 0;
        for child in &ids {
            let size = self.measure(*child, limits);
            let row = self.node(*child).row;
            let along = if vertical {
                said(size.height, area.height)
            } else {
                said(size.width, area.width)
            };
            scroller.heights.set(row, along);
            let width = if vertical && !both {
                size.width
            } else {
                said(size.width, area.width)
            };
            widths.push(width.max(area.width));
            wide = wide.max(width);
        }
        scroller.wide = wide;
        (scroller.view, scroller.cross_view) = if vertical {
            (area.height, area.width)
        } else {
            (area.width, area.height)
        };
        scroller.restore();
        if !scroller.placed {
            scroller.placed = true;
            if scroller
                .list()
                .is_some_and(|list| list.start_at == Edge::Bottom)
            {
                scroller.go_end();
            }
        }
        if scroller.following {
            scroller.offset = scroller.max_offset();
        }
        scroller.offset = scroller.offset.min(scroller.max_offset());
        scroller.cross = scroller.want_cross.min(scroller.max_cross());

        for (child, width) in ids.iter().zip(widths) {
            if self.node(*child).hidden {
                self.node_mut(*child).shown = None;
                self.layout(*child, Rect::ZERO, viewport);
                continue;
            }
            let (whole, shown) = scroller.place(self.node(*child).row, width, area);
            if shown.on.width == whole.width && shown.on.height == whole.height {
                self.node_mut(*child).shown = None;
                self.layout(*child, shown.on, viewport);
            } else {
                // Cut or out of view: laid out whole at its own origin,
                // drawn into a scratch buffer and the part in view copied.
                self.node_mut(*child).shown = Some(shown);
                let local = Rect::new(0, 0, whole.width, whole.height);
                self.layout(*child, local, viewport);
            }
        }
        if scroller.range() != scroller.window && !self.stale.contains(&id) {
            self.stale.push(id);
        }
        self.node_mut(id).scroll = Some(scroller);
    }

    /// Scrolls every scrolling container on `trail`, a node and what's
    /// above it nearest first, the least it takes to show the node whole,
    /// or its start when it's longer than the viewport. Rects are from
    /// the last layout, which is where it is until the next one.
    pub(crate) fn reveal(&mut self, trail: &[NodeId]) {
        let Some(node) = trail.first().and_then(|id| self.get(*id)) else {
            return;
        };
        // Where it is from the top left of `child`, and its size.
        let (mut x, mut y) = (0u64, 0u64);
        let mut width = u64::from(node.rect.width.max(1));
        let mut height = u64::from(node.rect.height.max(1));
        for pair in trail.windows(2) {
            let (child, parent) = (pair[0], pair[1]);
            let (Some(at), Some(above)) = (self.get(child), self.get(parent)) else {
                return;
            };
            // A shared container fills the placement it shows in.
            if at.parent != Some(parent) {
                continue;
            }
            let row = at.row;
            let (rect, parent_rect) = (at.rect, above.rect);
            let Some(scroller) = self.node_mut(parent).scroll.as_mut() else {
                x += u64::from(rect.x.saturating_sub(parent_rect.x));
                y += u64::from(rect.y.saturating_sub(parent_rect.y));
                continue;
            };
            let before = (scroller.offset, scroller.cross);
            let vertical = scroller.mode != Scroll::Horizontal;
            let (along, length) = if vertical { (y, height) } else { (x, width) };
            let start = scroller.heights.offset_of(row) + along;
            if scroller.view > 0 {
                let to = least(scroller.offset, u64::from(scroller.view), start, length);
                if to < scroller.offset {
                    scroller.following = false;
                }
                scroller.go(to.min(scroller.max_offset()));
            }
            if scroller.mode == Scroll::Both && scroller.cross_view > 0 {
                let to = least(scroller.cross, u64::from(scroller.cross_view), x, width);
                scroller.cross = to;
                scroller.want_cross = to;
            }
            let view = u64::from(scroller.view);
            // Now where it is in the viewport.
            if vertical {
                y = start.saturating_sub(scroller.offset);
                height = height.min(view);
                x = x.saturating_sub(scroller.cross);
            } else {
                x = start.saturating_sub(scroller.offset);
                width = width.min(view);
            }
            if (scroller.offset, scroller.cross) != before {
                self.touch(parent);
            }
        }
    }

    /// Scrolls `scroller` the least it takes to show `row`.
    fn show_row(&mut self, id: NodeId, row: u64) {
        let Some(scroller) = self.node_mut(id).scroll.as_mut() else {
            return;
        };
        let start = scroller.heights.offset_of(row);
        let length = u64::from(scroller.heights.get(row).max(1));
        let to = least(scroller.offset, u64::from(scroller.view), start, length);
        if to < scroller.offset {
            scroller.following = false;
        }
        scroller.go(to.min(scroller.max_offset()));
        self.touch(id);
    }

    /// The size scrolling container `id` wants inside `limits`. Its
    /// mounted rows are measured now, as a layout would, so the answer
    /// doesn't lag a layout behind. One that answers all the room along
    /// the scroll makes it answer all the room too: inside another
    /// scroll it then gets one viewport, like any row that does, and
    /// nested scrolls settle in one layout.
    pub(crate) fn measure_scroll(&self, id: NodeId, limits: Limits) -> Option<Size> {
        let node = self.node(id);
        let scroller = node.scroll.as_ref()?;
        let vertical = scroller.mode != Scroll::Horizontal;
        let rows = Limits {
            min: Size::default(),
            max: match scroller.mode {
                Scroll::Horizontal => Size {
                    width: u16::MAX,
                    height: limits.max.height,
                },
                Scroll::Both => Size {
                    width: u16::MAX,
                    height: u16::MAX,
                },
                Scroll::Vertical | Scroll::None => Size {
                    width: limits.max.width,
                    height: u16::MAX,
                },
            },
        };
        let mut total = scroller.heights.total();
        for child in &node.children {
            let size = self.measure(*child, rows);
            let along = if vertical { size.height } else { size.width };
            if along == u16::MAX {
                total = u64::MAX;
                break;
            }
            let row = self.node(*child).row;
            total = total - u64::from(scroller.heights.get(row)) + u64::from(along);
        }
        Some(scroller.measure(limits, total))
    }

    /// Scrolls container `id` for `key`. Says whether it moved, so a
    /// container at its end lets an outer one scroll.
    fn scroll_key(&mut self, id: NodeId, key: &KeyEvent) -> Handled {
        let Some(scroller) = self.get_mut(id).and_then(|node| node.scroll.as_mut()) else {
            return Handled::No;
        };
        let before = (scroller.offset, scroller.cross, scroller.following);
        let times = i64::from(key.repeat.max(1));
        let page = i64::from(scroller.view.saturating_sub(1).max(1));
        let along = scroller.mode != Scroll::Horizontal;
        let across = scroller.mode == Scroll::Both;
        let plain = key.mods.is_empty();
        let g = key.code == KeyCode::Char('g') && plain;
        let pending = std::mem::take(&mut scroller.pending_g);
        match key.code {
            _ if g => {
                if pending {
                    scroller.go_top();
                } else {
                    // The first `g` waits for the second, nothing else gets it.
                    scroller.pending_g = true;
                    return Handled::Yes;
                }
            }
            KeyCode::Char('G') if plain || key.mods == Mods::SHIFT => scroller.go_end(),
            KeyCode::Up if along && plain => scroller.by(-times),
            KeyCode::Down if along && plain => scroller.by(times),
            KeyCode::Left if plain && !along => scroller.by(-times),
            KeyCode::Right if plain && !along => scroller.by(times),
            KeyCode::Left if plain && across => scroller.cross_by(-times),
            KeyCode::Right if plain && across => scroller.cross_by(times),
            KeyCode::PageUp if plain => scroller.by(-page * times),
            KeyCode::PageDown if plain => scroller.by(page * times),
            KeyCode::Home if plain => scroller.go_top(),
            KeyCode::End if plain => scroller.go_end(),
            _ => return Handled::No,
        }
        self.moved(id, before)
    }

    /// Scrolls container `id` for a wheel event, 3 rows a notch. Shift
    /// turns the wheel sideways with [`Scroll::Both`].
    fn scroll_wheel(&mut self, id: NodeId, mouse: MouseEvent) -> Handled {
        let Some(scroller) = self.get_mut(id).and_then(|node| node.scroll.as_mut()) else {
            return Handled::No;
        };
        let notch = match mouse.kind {
            MouseKind::ScrollDown => 1,
            MouseKind::ScrollUp => -1,
            _ => return Handled::No,
        };
        let before = (scroller.offset, scroller.cross, scroller.following);
        let by = notch * i64::from(mouse.repeat.max(1)) * WHEEL_ROWS.cast_signed();
        if scroller.mode == Scroll::Both && mouse.mods.contains(Mods::SHIFT) {
            scroller.cross_by(by);
        } else {
            scroller.by(by);
        }
        self.moved(id, before)
    }

    /// Lays `id` out again when its offset or following changed.
    fn moved(&mut self, id: NodeId, before: (u64, u64, bool)) -> Handled {
        let Some(scroller) = self.get(id).and_then(|node| node.scroll.as_ref()) else {
            return Handled::No;
        };
        if (scroller.offset, scroller.cross, scroller.following) == before {
            return Handled::No;
        }
        self.touch(id);
        Handled::Yes
    }

    /// Draws leaf `draw`, laid out at `rect`, into the part of `buf`
    /// it meets: into a scratch buffer of its whole size, then the part
    /// in `buf` copied over, so a leaf cut by a scroll shows the right part.
    pub(crate) fn draw_cut(draw: &dyn AnyDraw, rect: Rect, buf: &mut Buffer, cx: &DrawCx) {
        let shows = rect.intersection(buf.area);
        let whole = Rect::new(0, 0, rect.width, rect.height);
        let mut scratch = Buffer::empty(whole);
        // What's drawn there already goes in first, so the cells the
        // leaf leaves alone keep it, as they would drawn straight in.
        let at = (shows.x - rect.x, shows.y - rect.y);
        copy(
            buf,
            (shows.x, shows.y),
            &mut scratch,
            Rect::new(at.0, at.1, shows.width, shows.height),
        );
        draw.draw(
            whole,
            &mut scratch,
            &DrawCx::new(cx.now(), whole, cx.focused()),
        );
        copy(&scratch, at, buf, shows);
    }
}

/// Whether `element` holds a focusable as built, not counting what a
/// component or shared container under it renders.
fn holds_focusable(element: &Element) -> bool {
    if element.attrs.hidden {
        return false;
    }
    if element.attrs.focusable {
        return true;
    }
    match &element.kind {
        ElementKind::Component { .. } | ElementKind::Mount(_) | ElementKind::Leaf(_) => false,
        ElementKind::Container { children, .. } | ElementKind::Fragment(children) => {
            children.iter().any(holds_focusable)
        }
    }
}

/// How many windows one Tab press may mount in a scrolling container
/// with no [`crate::VirtualList::focusable_rows`] to ask.
const MAX_LOOKS: u32 = 3;

/// What one Tab press mounted in a scrolling container.
#[derive(Default)]
pub(crate) struct Tried {
    /// Rows mounted, each looked at already.
    pub(crate) ranges: Vec<Range<u64>>,
    /// Windows mounted.
    pub(crate) mounts: u32,
    /// Where it was before Tab first scrolled it to look, see
    /// [`Tree::scroll_mark`].
    pub(crate) was: Option<ScrollMark>,
}

/// Where a scrolling container wants to be, and whether it follows its end.
pub(crate) type ScrollMark = ((u64, u64), bool);

/// The first row of `rows` not in any of `tried` that `focusable` takes,
/// or the last when not `forward`. With no `focusable` any row will do.
fn untried(
    rows: Range<u64>,
    tried: &[Range<u64>],
    forward: bool,
    focusable: Option<&dyn Fn(u64) -> bool>,
) -> Option<u64> {
    let (mut low, mut high) = (rows.start, rows.end);
    // Each step skips a tried range or a row, so it ends.
    while low < high {
        let at = if forward { low } else { high - 1 };
        match tried.iter().find(|range| range.contains(&at)) {
            None if focusable.is_none_or(|f| f(at)) => return Some(at),
            None if forward => low = at + 1,
            None => high = at,
            Some(range) if forward => low = range.end,
            Some(range) => high = range.start,
        }
    }
    None
}

/// How far apart two neighbouring places in Tab order are, so gaps at
/// the same place can be told apart by depth.
const GAP_STEP: i64 = 1 << 18;

/// The nodes under a Tab scope in walk order, hidden subtrees not
/// entered, shared containers at the placement they count at.
#[derive(Default)]
struct Walk {
    /// Each node's place in the walk.
    pre: HashMap<NodeId, i64>,
    /// The place of the last node under each scrolling container.
    last: HashMap<NodeId, i64>,
    /// The scrolling containers, with their depth.
    scrollers: Vec<(NodeId, i64)>,
    /// Where each shared container counts, see [`Tree::placements`].
    picked: HashMap<NodeId, NodeId>,
}

impl Walk {
    fn visit(&mut self, tree: &Tree, id: NodeId, depth: i64) {
        let Some(node) = tree.get(id) else {
            return;
        };
        let at = i64::try_from(self.pre.len()).unwrap_or(i64::MAX / 4);
        // A focusable with no room where its shared container counts is
        // placed at the placement that gives it room.
        if !tree.room_at.contains_key(&id) {
            self.pre.insert(id, at);
        }
        if node.hidden {
            return;
        }
        // Into a shared container at the placement it counts at, as Tab
        // order goes.
        if let crate::tree::NodeKind::Mount(shared) = node.kind {
            for there in tree.room_by_mount.get(&id).into_iter().flatten() {
                let at = i64::try_from(self.pre.len()).unwrap_or(i64::MAX / 4);
                self.pre.insert(*there, at);
            }
            if let Some(holder) = tree.holder(shared)
                && self.picked.get(&holder).is_none_or(|at| *at == id)
                && !self.pre.contains_key(&holder)
            {
                self.visit(tree, holder, depth + 1);
            }
            return;
        }
        for child in &node.children {
            self.visit(tree, *child, depth + 1);
        }
        if node.scroll.is_some() {
            let last = i64::try_from(self.pre.len()).unwrap_or(i64::MAX / 4) - 1;
            self.last.insert(id, last);
            self.scrollers.push((id, depth));
        }
    }

    /// The runs of rows that aren't mounted, each with its place in Tab
    /// order: just before the mounted row after it, or after the last
    /// node under its container. Runs at one place go deepest first.
    fn gaps(&self, tree: &Tree) -> Vec<(i64, NodeId, Range<u64>)> {
        let mut gaps = Vec::new();
        for (scroller, depth) in &self.scrollers {
            let node = tree.node(*scroller);
            let len = node.scroll.as_ref().map_or(0, |s| s.heights.len());
            let mut next = 0;
            for child in &node.children {
                let row = tree.node(*child).row;
                if row > next
                    && let Some(at) = self.pre.get(child)
                {
                    gaps.push((at * 2 * GAP_STEP, *scroller, next..row));
                }
                next = next.max(row + 1);
            }
            if next < len {
                let last = self.last[scroller];
                // After everything under it, deeper ones first.
                let key = (last * 2 + 1) * GAP_STEP + GAP_STEP / 4 - (*depth).min(GAP_STEP / 8);
                gaps.push((key, *scroller, next..len));
            }
        }
        gaps
    }
}

/// The offset closest to `offset` that shows `length` rows from `start`
/// in a viewport of `view`, or `start` when they don't fit.
fn least(offset: u64, view: u64, start: u64, length: u64) -> u64 {
    if length >= view || start < offset {
        start
    } else if start + length > offset + view {
        start + length - view
    } else {
        offset
    }
}

/// Copies the cells of `from` starting at `at` into `to`'s `area`.
pub(crate) fn copy(from: &Buffer, at: (u16, u16), to: &mut Buffer, area: Rect) {
    for y in 0..area.height {
        for x in 0..area.width {
            let cell = from.cell((at.0.saturating_add(x), at.1.saturating_add(y)));
            if let (Some(cell), Some(into)) = (cell, to.cell_mut((area.x + x, area.y + y))) {
                *into = cell.clone();
            }
        }
    }
}

impl Kernel {
    /// Runs a key up `trail` from its first node until one handles it,
    /// stopping after `last` when given. At each node its own `on_key`
    /// goes first, then a scrolling container scrolls.
    pub(crate) fn bubble_key(
        &mut self,
        trail: &[NodeId],
        last: Option<NodeId>,
        key: &KeyEvent,
    ) -> Handled {
        // Any other key between two `g`s cancels them.
        if !(key.code == KeyCode::Char('g') && key.mods.is_empty()) {
            for id in trail {
                if let Some(scroller) = self.tree.get_mut(*id).and_then(|n| n.scroll.as_mut()) {
                    scroller.pending_g = false;
                }
            }
        }
        for id in trail {
            let Some(node) = self.tree.get(*id) else {
                break;
            };
            if let Some(handler) = node.on_key().cloned()
                && self.run_handler(*id, || handler(key)) == Handled::Yes
            {
                return Handled::Yes;
            }
            if self.tree.scroll_key(*id, key) == Handled::Yes {
                self.scrolled_by_user(*id);
                return Handled::Yes;
            }
            if Some(*id) == last {
                break;
            }
        }
        Handled::No
    }

    /// Runs a mouse event up `trail` like [`Kernel::bubble_key`]: each
    /// node's `on_mouse`, then the wheel scrolls a scrolling container.
    pub(crate) fn bubble_mouse(
        &mut self,
        trail: &[NodeId],
        last: Option<NodeId>,
        mouse: MouseEvent,
    ) -> Handled {
        for id in trail {
            let Some(node) = self.tree.get(*id) else {
                break;
            };
            if let Some(handler) = node.on_mouse().cloned()
                && self.run_handler(*id, || handler(&mouse)) == Handled::Yes
            {
                return Handled::Yes;
            }
            if self.tree.scroll_wheel(*id, mouse) == Handled::Yes {
                self.scrolled_by_user(*id);
                return Handled::Yes;
            }
            if Some(*id) == last {
                break;
            }
        }
        Handled::No
    }

    /// Leaves where the user scrolled `scroller` to: focus moved since
    /// the last frame isn't scrolled back into view after its layout. In
    /// every view whose focus is inside it, as a shared one shows in
    /// several and any of them would scroll it back.
    fn scrolled_by_user(&mut self, scroller: NodeId) {
        let input = self.input_view;
        for (id, view) in &mut self.views {
            if Some(id) == input || view.focus.trail.contains(&scroller) {
                view.focus.unrevealed = None;
            }
        }
    }

    /// Tells the tree which nodes a window must not unmount: those with
    /// focus in some view or under them, those waiting to get focus
    /// back, and those holding `use_persisted` state or above one.
    pub(crate) fn note_kept(&mut self) {
        // Filled again in place, so a frame needn't allocate.
        let mut keep = std::mem::take(&mut self.tree.keep);
        keep.clear();
        let tree = &self.tree;
        let up_from = |keep: &mut HashSet<NodeId>, node: NodeId| {
            let mut at = Some(node);
            while let Some(id) = at {
                if !keep.insert(id) {
                    break;
                }
                at = tree.get(id).and_then(|node| node.parent);
            }
        };
        crate::hooks::with_store(self.store, |store| {
            keep.extend(store.focus_chain.iter().copied());
            for node in store.kept.nodes() {
                up_from(&mut keep, node);
            }
        });
        // A container waiting to get focus back stays, or it couldn't,
        // and so does the one focus goes back to if it hides again.
        let lost = self
            .views
            .values()
            .flat_map(|view| [view.focus.lost, view.focus.gave])
            .flatten();
        for node in lost {
            up_from(&mut keep, node);
        }
        self.tree.keep = keep;
    }

    /// Windows the scrolling containers whose last layout found their
    /// window out of date. [`Kernel::note_kept`] must have run first.
    pub(crate) fn rewindow(&mut self) {
        let stale = self.tree.take_stale();
        if stale.is_empty() {
            return;
        }
        for id in stale {
            if self.tree.get(id).is_some() {
                self.tree.window(id);
            }
        }
        self.drop_removed();
    }

    /// The first row of a scrolling container in `scope` that isn't
    /// mounted and comes between a Tab's `from` and `to` in Tab order,
    /// going `forward` or back and wrapping round the scope. With no
    /// `to` (nothing mounted to focus) the whole way round counts. Rows
    /// in `past`, those this Tab mounted already, don't count.
    pub(crate) fn unmounted_between(
        &self,
        from: Option<NodeId>,
        to: Option<NodeId>,
        scope: NodeId,
        forward: bool,
        past: &HashMap<NodeId, Tried>,
    ) -> Option<(NodeId, u64)> {
        let mut walk = Walk {
            picked: self.tree.placements(scope),
            ..Walk::default()
        };
        walk.visit(&self.tree, scope, 0);
        // Each place in Tab order as a number: a node at twice its walk
        // index, rows that aren't mounted between, see `Walk::gaps`.
        let span = i64::try_from(walk.pre.len()).unwrap_or(i64::MAX / 4) * 2 + 2;
        let whole = span * GAP_STEP;
        let place = |id: NodeId| walk.pre.get(&id).map(|at| at * 2 * GAP_STEP + GAP_STEP / 2);
        let start = from
            .and_then(place)
            .unwrap_or(if forward { -1 } else { whole });
        let far = |key: i64| {
            if forward {
                (key - start).rem_euclid(whole)
            } else {
                (start - key).rem_euclid(whole)
            }
        };
        let end = match to.and_then(place).map(far) {
            Some(0) | None => whole,
            Some(end) => end,
        };
        let mut best: Option<(i64, NodeId, u64)> = None;
        for (key, scroller, rows) in walk.gaps(&self.tree) {
            let distance = far(key);
            if distance == 0
                || distance >= end
                || best.is_some_and(|(nearest, ..)| nearest <= distance)
            {
                continue;
            }
            let tried = past.get(&scroller);
            let Some(scroll) = self.tree.node(scroller).scroll.as_ref() else {
                continue;
            };
            let focusable = scroll.list().and_then(|list| list.focusable.clone());
            let ranges = tried.map_or(&[][..], |t| t.ranges.as_slice());
            let looked = tried.is_some_and(|t| t.mounts >= MAX_LOOKS);
            let found = if let Some(focusable) = focusable {
                untried(rows, ranges, forward, Some(&*focusable))
            } else if !looked {
                untried(rows, ranges, forward, None)
            } else if scroll.list().is_none() {
                // Without a hint each look renders a window, so a few is
                // all one press gets. A plain container's rows are there
                // to read, and one with a focusable as built still counts.
                let sure = |row: u64| scroll.child_focusable(row).unwrap_or(false);
                untried(rows, ranges, forward, Some(&sure))
            } else {
                None
            };
            if let Some(row) = found {
                best = Some((distance, scroller, row));
            }
        }
        best.map(|(_, scroller, row)| (scroller, row))
    }

    /// Each node's place in the Tab order walk of `scope`, through the
    /// placements shared containers count at, placements themselves too.
    pub(crate) fn tab_places(&self, scope: NodeId) -> HashMap<NodeId, i64> {
        let mut walk = Walk {
            picked: self.tree.placements(scope),
            ..Walk::default()
        };
        walk.visit(&self.tree, scope, 0);
        walk.pre
    }

    /// Scrolls `scroller` to show `row`, mounts its window and renders
    /// it.
    pub(crate) fn mount_row(&mut self, scroller: NodeId, row: u64) {
        self.tree.show_row(scroller, row);
        self.note_kept();
        self.tree.window(scroller);
        self.drop_removed();
        self.render();
    }

    /// How many children the container at `path` has mounted.
    pub(crate) fn children(&self, path: &str) -> Option<usize> {
        self.tree
            .find(path)
            .map(|id| self.tree.node(id).children.len())
    }
}
