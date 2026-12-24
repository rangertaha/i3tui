//! The edge chart: two columns of names, and the weighted edges from
//! those on the left to those on the right drawn between them, a heavier
//! edge as a thicker line. See docs/charts/edge-chart.md.

use std::collections::BTreeMap;

use i3tui_components::Border;
use i3tui_components::extend::{Boxed, Common, Painted, Reporter, Sender, Skin, put};
use i3tui_kernel::{
    Callback, Component, Cx, Element, Handled, KeyAction, KeyCode, KeyEvent, Mods, MouseEvent,
    MouseKind, Ref, State, element, leaf,
};
use i3tui_rows::num::Finite;
use i3tui_text::cells::width;
use i3tui_theme::{Role, Tone};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Modifier, Style};

use crate::surface::{Cells, Surface};

/// Which column a name is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    /// Where edges start.
    #[default]
    Left,
    /// Where edges end.
    Right,
}

impl Side {
    /// The other column.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    const fn word(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// A name picked in an [`EdgeChart`], and its edges' weight in all.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    /// Its column.
    pub side: Side,
    /// Its name.
    pub name: String,
    /// The weights of its edges, added up.
    pub weight: f64,
}

/// One edge: from a name on the left to one on the right, so heavy.
#[derive(Clone, Debug, PartialEq)]
struct Edge {
    from: String,
    to: String,
    weight: Finite,
}

/// An edge chart: names down the left and the right, an edge between two
/// as a curve whose thickness says its weight. The name under the cursor
/// or the mouse lights its edges and the names at their other ends, and
/// dims the rest.
#[derive(Clone)]
pub struct EdgeChart {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    edges: Vec<Edge>,
    left: Vec<String>,
    right: Vec<String>,
    title: Option<String>,
    border: Border,
    on_select: Option<Callback<Picked>>,
    on_submit: Option<Callback<Picked>>,
    reporter: Reporter,
}

impl Default for EdgeChart {
    fn default() -> Self {
        Self::new()
    }
}

impl EdgeChart {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("up", &["k", "Up"], "the name above"),
        KeyAction::new("down", &["j", "Down"], "the name below"),
        KeyAction::new("left", &["h", "Left"], "over to the left column"),
        KeyAction::new("right", &["l", "Right"], "over to the right column"),
        KeyAction::new("first", &["g", "Home"], "the column's first name"),
        KeyAction::new("last", &["G", "End"], "the column's last name"),
        KeyAction::new("submit", &["Enter"], "picks the name"),
    ];

    /// An empty chart: give it edges.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                edges: Vec::new(),
                left: Vec::new(),
                right: Vec::new(),
                title: None,
                border: Border::Auto,
                on_select: None,
                on_submit: None,
                reporter: Reporter::default(),
            },
            common: Common::default(),
        }
    }

    /// An edge from `from`, on the left, to `to`, on the right, `weight`
    /// heavy. A name not in its column yet goes at its end. A weight
    /// that isn't a number, or isn't above 0, draws no edge.
    #[must_use]
    pub fn edge(mut self, from: impl Into<String>, to: impl Into<String>, weight: f64) -> Self {
        let (from, to) = (from.into(), to.into());
        add(&mut self.props.left, &from);
        add(&mut self.props.right, &to);
        if let Some(weight) = Finite::new(weight).filter(|w| w.get() > 0.0) {
            self.props.edges.push(Edge { from, to, weight });
        }
        self
    }

    /// The left column's names, in this order, before those its edges
    /// bring.
    #[must_use]
    pub fn left<S: Into<String>>(mut self, names: impl IntoIterator<Item = S>) -> Self {
        self.props.left = given(names, &self.props.left);
        self
    }

    /// The right column's names, in this order, before those its edges
    /// bring.
    #[must_use]
    pub fn right<S: Into<String>>(mut self, names: impl IntoIterator<Item = S>) -> Self {
        self.props.right = given(names, &self.props.right);
        self
    }

    /// Its name, in its top line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Called as the cursor moves onto a name, from the keys or a click.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(&Picked) + 'static) -> Self {
        self.props.on_select = Some(Callback::new(move |p: Picked| f(&p)));
        self
    }

    /// Called when a name is picked with Enter or a double click.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(&Picked) + 'static) -> Self {
        self.props.on_submit = Some(Callback::new(move |p: Picked| f(&p)));
        self
    }

    i3tui_components::common_options!();
}

impl From<EdgeChart> for Element {
    fn from(mut chart: EdgeChart) -> Self {
        chart.props.reporter = chart.common.reporter();
        let el = element(Shown, chart.props);
        chart.common.apply(el)
    }
}

/// `name` at the end of `names` when it isn't there.
fn add(names: &mut Vec<String>, name: &str) {
    if !names.iter().any(|n| n == name) {
        names.push(name.to_owned());
    }
}

/// `names` in their order, then those of `had` they leave out.
fn given<S: Into<String>>(names: impl IntoIterator<Item = S>, had: &[String]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for name in names.into_iter().map(Into::into).chain(had.iter().cloned()) {
        add(&mut all, &name);
    }
    all
}

/// The drawing, named as the chart so its keys remap under
/// `[keys.edgechart]`.
mod shown {
    pub(super) struct EdgeChart;
}
use shown::EdgeChart as Shown;

/// A cursor, the rows it was shown in and the names there were.
type Seen = ((Side, usize), u16, (usize, usize));

/// Where the person is: the cursor's name, the mouse's, and how far
/// down each column is scrolled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Look {
    cursor: (Side, usize),
    hover: Option<(Side, usize)>,
    tops: (usize, usize),
    /// The cursor, the rows and the names it was last scrolled to, so the
    /// wheel can look away.
    seen: Option<Seen>,
}

impl Look {
    const fn top(&self, side: Side) -> usize {
        match side {
            Side::Left => self.tops.0,
            Side::Right => self.tops.1,
        }
    }

    const fn top_mut(&mut self, side: Side) -> &mut usize {
        match side {
            Side::Left => &mut self.tops.0,
            Side::Right => &mut self.tops.1,
        }
    }
}

/// Where the last frame put things, in the chart's own cells.
#[derive(Clone, Copy, Debug, Default)]
struct Laid {
    /// The rows of names.
    rows: Rect,
    /// The left names' columns, and the right's.
    left: (u16, u16),
    right: (u16, u16),
    /// How many names each column has.
    counts: (usize, usize),
}

impl Laid {
    /// The column and the name at `(x, y)`, none off the names.
    fn hit(&self, look: &Look, (x, y): (u16, u16)) -> Option<(Side, usize)> {
        let row = usize::from(
            y.checked_sub(self.rows.y)
                .filter(|r| *r < self.rows.height)?,
        );
        let side = if (self.left.0..self.left.0 + self.left.1).contains(&x) {
            Side::Left
        } else if (self.right.0..self.right.0 + self.right.1).contains(&x) {
            Side::Right
        } else {
            return None;
        };
        let at = look.top(side) + row;
        (at < self.count(side)).then_some((side, at))
    }

    const fn count(&self, side: Side) -> usize {
        match side {
            Side::Left => self.counts.0,
            Side::Right => self.counts.1,
        }
    }
}

/// The styles it draws with.
struct Inks {
    muted: Style,
    text: Style,
    cursor: Style,
    /// A left name's edges, and a right name's.
    out: Style,
    into: Style,
}

impl Inks {
    fn of(skin: &Skin) -> Self {
        Self {
            muted: skin.muted(),
            text: skin.text(),
            cursor: skin.cursor(),
            out: skin.ink(skin.role(Role::Focused)),
            into: skin.tone(Tone::Warn, false).0,
        }
    }

    const fn lit(&self, side: Side) -> Style {
        match side {
            Side::Left => self.out,
            Side::Right => self.into,
        }
    }
}

impl Component for Shown {
    type Props = Props;

    const KEYS: &'static [i3tui_kernel::KeyAction] = EdgeChart::KEYS;

    fn render(&self, cx: &mut Cx, p: &Props) -> Element {
        let skin = Skin::of(cx);
        let area = cx.use_area();
        let focused = cx.use_focus().shown();
        let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
        let look = cx.use_state(Look::default);
        let laid = cx.use_ref(Laid::default);
        let mut painted = Painted::blank(area);
        let whole = painted.cells.area;
        let inner = boxed.draw(&mut painted.cells, whole, focused);
        let mut v = look.get();
        let counts = (p.left.len(), p.right.len());
        v.cursor = held(v.cursor, counts);
        let at = lay_out(inner, p, counts);
        let seen = Some((v.cursor, at.rows.height, counts));
        if v.seen != seen {
            scroll_to(&mut v, &at);
            v.seen = seen;
        }
        if v != look.get() {
            look.set(v);
        }
        *laid.borrow_mut() = at;
        let inks = Inks::of(&skin);
        let lit = v.hover.or(focused.then_some(v.cursor));
        draw(&mut painted.cells, p, (&at, &v, lit), &inks, focused);
        let h = Handlers {
            look,
            laid,
            props: p.clone(),
            sender: p.reporter.sender(cx),
        };
        leaf(painted)
            .focusable(true)
            .on_key(on_key(h.clone()))
            .on_mouse(on_mouse(h.clone()))
            .on_double_click(on_double(h.clone()))
            .on_hover(on_hover(h.look))
    }
}

/// `cursor` held to the names there are, over to the other column when
/// its own has none.
fn held((side, at): (Side, usize), (left, right): (usize, usize)) -> (Side, usize) {
    let count = |s: Side| if s == Side::Left { left } else { right };
    // Over only when there's something there: with no names at all it
    // stays, or each render would send it back.
    let side = if count(side) == 0 && count(side.other()) > 0 {
        side.other()
    } else {
        side
    };
    (side, at.min(count(side).saturating_sub(1)))
}

/// The columns' widths in `inner`: each as wide as its widest name, at
/// most a third, and the band between them what's left.
fn lay_out(inner: Rect, p: &Props, counts: (usize, usize)) -> Laid {
    let widest = |names: &[String]| names.iter().map(|n| width(n).get()).max().unwrap_or(0);
    let most = inner.width / 3;
    let lw = widest(&p.left).min(most);
    let rw = widest(&p.right).min(most);
    Laid {
        rows: inner,
        left: (inner.x, lw),
        right: (inner.right().saturating_sub(rw), rw),
        counts,
    }
}

/// Scrolls the cursor's column so the cursor is in view, and holds both
/// in their names.
fn scroll_to(v: &mut Look, at: &Laid) {
    let rows = usize::from(at.rows.height.max(1));
    for side in [Side::Left, Side::Right] {
        let most = at.count(side).saturating_sub(rows);
        let top = v.top_mut(side);
        *top = (*top).min(most);
    }
    let (side, cursor) = v.cursor;
    let top = v.top_mut(side);
    if cursor < *top {
        *top = cursor;
    } else if cursor >= *top + rows {
        *top = cursor + 1 - rows;
    }
}

/// How many dots thick an edge `weight` of `heaviest` is: 1 to 4, a
/// braille dot a quarter of a row.
fn thickness(weight: f64, heaviest: f64) -> usize {
    if heaviest <= 0.0 {
        return 1;
    }
    let share = (weight / heaviest).clamp(0.0, 1.0);
    // Between 0 and 3 by the clamp above.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let more = (share * 3.0).round() as usize;
    1 + more
}

/// The dots off an edge's middle each stroke of a thick one is drawn at.
const STROKES: [f64; 4] = [0.0, 0.25, -0.25, 0.5];

/// The points of a curve from `(x0, y0)` to `(x1, y1)`, level at both
/// ends and steepest halfway.
fn curve((x0, y0): (f64, f64), (x1, y1): (f64, f64)) -> Vec<(f64, f64)> {
    let steps = ((x1 - x0).abs() * 2.0).clamp(2.0, 400.0);
    // Held to 2 to 400 above.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = steps as usize;
    (0..=n)
        .map(|i| {
            // At most 400: exact in an f64.
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / n as f64;
            let ease = t * t * (3.0 - 2.0 * t);
            (x0 + (x1 - x0) * t, y0 + (y1 - y0) * ease)
        })
        .collect()
}

/// The name's row in the rows of names, which may be off them.
fn row_of(look: &Look, side: Side, at: usize) -> f64 {
    let top = look.top(side);
    // Names in a column are far fewer than 2^52.
    #[allow(clippy::cast_precision_loss)]
    let row = at as f64 - top as f64;
    row
}

/// Draws the edges in the band, the dim ones first so the lit ones are
/// drawn over them, then the names.
fn draw(
    buf: &mut Buffer,
    p: &Props,
    (at, look, lit): (&Laid, &Look, Option<(Side, usize)>),
    inks: &Inks,
    focused: bool,
) {
    let rows = at.rows;
    if p.left.is_empty() && p.right.is_empty() {
        put(
            buf,
            rows,
            rows.x + 1,
            rows.y,
            "no edges yet",
            rows.width,
            inks.muted,
        );
        return;
    }
    let lit_name = lit.and_then(|(side, i)| Some((side, names(p, side).get(i)?.as_str())));
    let touches = |e: &Edge| match lit_name {
        Some((Side::Left, name)) => e.from == name,
        Some((Side::Right, name)) => e.to == name,
        None => false,
    };
    let index = |names: &[String]| -> BTreeMap<String, usize> {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i))
            .collect()
    };
    let (lefts, rights) = (index(&p.left), index(&p.right));
    let heaviest = p.edges.iter().map(|e| e.weight.get()).fold(0.0, f64::max);
    let band = Rect::new(
        at.left.0 + at.left.1,
        rows.y,
        at.right.0.saturating_sub(at.left.0 + at.left.1),
        rows.height,
    );
    if band.width >= 4 {
        let mut surface = Cells::new(buf, band);
        let ends = (0.5, f64::from(band.width) - 1.5);
        for lit_pass in [false, true] {
            for e in p.edges.iter().filter(|e| touches(e) == lit_pass) {
                let (Some(&l), Some(&r)) = (lefts.get(&e.from), rights.get(&e.to)) else {
                    continue;
                };
                let style = match (lit_pass, lit_name) {
                    (true, Some((side, _))) => inks.lit(side),
                    (false, Some(_)) => inks.muted.add_modifier(Modifier::DIM),
                    _ => inks.muted,
                };
                let (yl, yr) = (row_of(look, Side::Left, l), row_of(look, Side::Right, r));
                for off in STROKES.iter().take(thickness(e.weight.get(), heaviest)) {
                    let points = curve((ends.0, yl + off), (ends.1, yr + off));
                    surface.line(&points, style);
                }
            }
        }
    }
    let ends: Vec<(Side, &str)> = match lit_name {
        Some((Side::Left, name)) => p
            .edges
            .iter()
            .filter(|e| e.from == name)
            .map(|e| (Side::Right, e.to.as_str()))
            .collect(),
        Some((Side::Right, name)) => p
            .edges
            .iter()
            .filter(|e| e.to == name)
            .map(|e| (Side::Left, e.from.as_str()))
            .collect(),
        None => Vec::new(),
    };
    for side in [Side::Left, Side::Right] {
        let (x, w) = if side == Side::Left {
            at.left
        } else {
            at.right
        };
        for (row, name) in names(p, side)
            .iter()
            .enumerate()
            .skip(look.top(side))
            .take(usize::from(rows.height))
        {
            let y = rows.y + u16::try_from(row - look.top(side)).unwrap_or(0);
            let style = if focused && look.cursor == (side, row) {
                inks.cursor
            } else if lit == Some((side, row)) {
                inks.text.add_modifier(Modifier::BOLD)
            } else if ends.contains(&(side, name.as_str())) {
                inks.lit(side.other())
            } else if lit.is_some() {
                inks.muted
            } else {
                inks.text
            };
            let shown = width(name).get().min(w);
            // The left names line up at their right, by the band.
            let from = if side == Side::Left { x + w - shown } else { x };
            put(buf, rows, from, y, name, shown, style);
        }
    }
}

fn names(p: &Props, side: Side) -> &[String] {
    match side {
        Side::Left => &p.left,
        Side::Right => &p.right,
    }
}

/// What the handlers share.
#[derive(Clone)]
struct Handlers {
    look: State<Look>,
    laid: Ref<Laid>,
    props: Props,
    sender: Sender,
}

impl Handlers {
    /// The name at `(side, at)`, its weight in all.
    fn picked(&self, (side, at): (Side, usize)) -> Option<Picked> {
        let name = names(&self.props, side).get(at)?.clone();
        let weight = self
            .props
            .edges
            .iter()
            .filter(|e| match side {
                Side::Left => e.from == name,
                Side::Right => e.to == name,
            })
            .map(|e| e.weight.get())
            .sum();
        Some(Picked { side, name, weight })
    }

    /// Tells `on_select`, or `on_submit`, and `on_event`, of the name at
    /// `place`.
    fn tell(&self, place: (Side, usize), submit: bool) {
        let Some(picked) = self.picked(place) else {
            return;
        };
        let on = if submit {
            &self.props.on_submit
        } else {
            &self.props.on_select
        };
        if let Some(on) = on {
            on.call(picked.clone());
        }
        let value = serde_json::json!({
            "side": picked.side.word(),
            "name": picked.name,
            "weight": picked.weight,
        });
        if submit {
            self.sender.send("submit", value);
        } else {
            self.sender.send("select", value);
        }
    }

    /// Puts the cursor on `place`, telling `on_select` when it moved.
    fn go(&self, mut v: Look, place: (Side, usize)) {
        let laid = *self.laid.borrow();
        let place = held(place, laid.counts);
        let moved = v.cursor != place;
        v.cursor = place;
        scroll_to(&mut v, &laid);
        self.look.set(v);
        if moved {
            self.tell(place, false);
        }
    }
}

fn on_key(h: Handlers) -> impl Fn(&KeyEvent) -> Handled {
    move |key: &KeyEvent| {
        if !(key.mods.is_empty() || key.mods == Mods::SHIFT) {
            return Handled::No;
        }
        let v = h.look.get();
        let (side, at) = v.cursor;
        let last = h.laid.borrow().count(side).saturating_sub(1);
        let place = match key.code {
            KeyCode::Char('k') | KeyCode::Up => (side, at.saturating_sub(1)),
            KeyCode::Char('j') | KeyCode::Down => (side, (at + 1).min(last)),
            KeyCode::Char('h') | KeyCode::Left => (Side::Left, at),
            KeyCode::Char('l') | KeyCode::Right => (Side::Right, at),
            KeyCode::Char('g') | KeyCode::Home => (side, 0),
            KeyCode::Char('G') | KeyCode::End => (side, last),
            KeyCode::Enter => {
                h.tell(v.cursor, true);
                return Handled::Yes;
            }
            _ => return Handled::No,
        };
        h.go(v, place);
        Handled::Yes
    }
}

fn on_mouse(h: Handlers) -> impl Fn(&MouseEvent) -> Handled {
    move |mouse: &MouseEvent| {
        let laid = *h.laid.borrow();
        let mut v = h.look.get();
        // In the chart's own cells.
        let local = (
            mouse.x.saturating_sub(mouse.area.x),
            mouse.y.saturating_sub(mouse.area.y),
        );
        let hit = laid.hit(&v, local);
        match mouse.kind {
            MouseKind::Move => {
                if v.hover == hit {
                    return Handled::No;
                }
                v.hover = hit;
                h.look.set(v);
            }
            MouseKind::Down => {
                let Some(place) = hit else {
                    return Handled::No;
                };
                h.go(v, place);
            }
            MouseKind::ScrollUp | MouseKind::ScrollDown => {
                let side = hit.map_or(v.cursor.0, |(s, _)| s);
                let rows = usize::from(laid.rows.height.max(1));
                let most = laid.count(side).saturating_sub(rows);
                let by = usize::from(mouse.repeat.max(1)) * 3;
                let top = v.top_mut(side);
                *top = if mouse.kind == MouseKind::ScrollUp {
                    top.saturating_sub(by)
                } else {
                    (*top + by).min(most)
                };
                v.hover = laid.hit(&v, local);
                h.look.set(v);
            }
            _ => return Handled::No,
        }
        Handled::Yes
    }
}

/// A double click submits the edge the clicks were on.
fn on_double(h: Handlers) -> impl Fn(&MouseEvent) -> Handled {
    move |mouse: &MouseEvent| {
        let local = (
            mouse.x.saturating_sub(mouse.area.x),
            mouse.y.saturating_sub(mouse.area.y),
        );
        let v = h.look.get();
        let Some(place) = h.laid.borrow().hit(&v, local) else {
            return Handled::No;
        };
        h.tell(place, true);
        Handled::Yes
    }
}

fn on_hover(look: State<Look>) -> impl Fn(bool) {
    move |over: bool| {
        let mut v = look.get();
        if !over && v.hover.is_some() {
            v.hover = None;
            look.set(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heavier_edge_is_thicker() {
        assert_eq!(thickness(1.0, 10.0), 1);
        assert_eq!(thickness(5.0, 10.0), 3);
        assert_eq!(thickness(10.0, 10.0), 4);
        assert_eq!(thickness(3.0, 0.0), 1);
    }

    #[test]
    fn a_curve_is_level_at_its_ends() {
        let points = curve((0.0, 0.0), (10.0, 6.0));
        assert_eq!(points.first(), Some(&(0.0, 0.0)));
        assert_eq!(points.last(), Some(&(10.0, 6.0)));
        let (a, b) = (points[0], points[1]);
        let (y, z) = (points[points.len() - 2], points[points.len() - 1]);
        assert!((b.1 - a.1) < 0.1 && (z.1 - y.1) < 0.1);
    }

    #[test]
    fn the_cursor_goes_over_when_its_column_is_empty() {
        assert_eq!(held((Side::Left, 3), (0, 2)), (Side::Right, 1));
        assert_eq!(held((Side::Right, 9), (4, 2)), (Side::Right, 1));
        assert_eq!(held((Side::Right, 2), (0, 0)), (Side::Right, 0));
    }

    #[test]
    fn names_given_come_first_and_once() {
        let had = vec!["b".to_owned(), "c".to_owned()];
        assert_eq!(given(["c", "a"], &had), ["c", "a", "b"]);
    }
}
