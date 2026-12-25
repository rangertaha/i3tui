//! Drawer: a panel that slides in from an edge of its parent, over what's
//! there. See docs/components/drawer.md.

use i3tui_kernel::{Callback, Element, element};

use crate::base::{Common, Reporter, Slot, common_options};
use crate::layer::Edge;
use crate::tooltip::CloseReason;
use i3tui_kernel::KeyAction;

/// A panel that slides in from one edge of its own area, over the
/// content under it, by a share of that area. A click outside it, the
/// focus leaving it or `Esc` slides it away again.
#[derive(Clone)]
pub struct Drawer {
    props: Props,
    common: Common,
}

// One flag for each way it can be drawn and held.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, PartialEq)]
struct Props {
    panel: Slot,
    over: Slot,
    title: Option<String>,
    edge: Edge,
    share: u16,
    cells: Option<u16>,
    open: bool,
    push: bool,
    passive: bool,
    bare: bool,
    outline: bool,
    seam: bool,
    cut: bool,
    top_line: bool,
    notice: Option<(String, i3tui_theme::Variant)>,
    dim: Option<u16>,
    refocus: u64,
    on_close: Option<Callback<CloseReason>>,
    report: Reporter,
}

impl Drawer {
    /// The keys it takes, for help.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new("close", &["Esc"], "slide it away")];

    /// A closed drawer holding `panel`, over nothing yet.
    #[must_use]
    pub fn new(panel: impl Into<Element>) -> Self {
        Self {
            props: Props {
                panel: Slot::new(vec![panel.into()]),
                over: Slot::new(Vec::new()),
                title: None,
                edge: Edge::Right,
                share: 40,
                cells: None,
                open: false,
                push: false,
                passive: false,
                bare: false,
                outline: true,
                seam: false,
                cut: false,
                top_line: false,
                notice: None,
                dim: None,
                refocus: 0,
                on_close: None,
                report: Reporter::default(),
            },
            common: Common::default(),
        }
    }

    /// What it slides over: the content of its area, drawn whole and
    /// covered in part while it's open.
    #[must_use]
    pub fn over(mut self, content: impl Into<Element>) -> Self {
        self.props.over = Slot::new(vec![content.into()]);
        self
    }

    /// Its first row, bold.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// The edge it slides in from: `Right` unless set.
    #[must_use]
    pub fn edge(mut self, edge: Edge) -> Self {
        self.props.edge = edge;
        self
    }

    /// How much of its area it covers open, in percent of the width (from
    /// the left or right) or height (from the top or bottom), 1 to 100:
    /// 40 unless set.
    #[must_use]
    pub fn share(mut self, percent: u16) -> Self {
        self.props.share = percent.clamp(1, 100);
        self
    }

    /// How many cells it covers open, in place of a share: across from
    /// the left or right, down from the top or bottom. Never more than
    /// its area.
    #[must_use]
    pub const fn cells(mut self, cells: u16) -> Self {
        self.props.cells = Some(cells);
        self
    }

    /// Leaves the focus and the clicks where they are: it takes neither,
    /// nor covers the content, so what's beside it keeps its keys and its
    /// clicks, and closes it itself. A List's levels slide in so.
    #[must_use]
    pub const fn passive(mut self, passive: bool) -> Self {
        self.props.passive = passive;
        self
    }

    /// Open but not in use, as an nvim window you've moved away from: it
    /// slides to `share` percent of the area, draws dimmed, and leaves
    /// the content beside it its clicks. `None` puts it back.
    #[must_use]
    pub const fn dim(mut self, share: Option<u16>) -> Self {
        self.props.dim = share;
        self
    }

    /// Each time this changes, the open drawer takes the focus back, as
    /// it does when it opens: after [`Self::dim`], say.
    #[must_use]
    pub const fn refocus(mut self, n: u64) -> Self {
        self.props.refocus = n;
        self
    }

    /// No frame nor title of its own: what's in it draws its own.
    #[must_use]
    pub const fn bare(mut self, bare: bool) -> Self {
        self.props.bare = bare;
        self
    }

    /// Without its outline and the space inside it: what's in it fills
    /// the panel to its edge. Outlined unless set.
    #[must_use]
    pub const fn outline(mut self, outline: bool) -> Self {
        self.props.outline = outline;
        self
    }

    /// Without its outline, a line all the same where it meets what it
    /// slides over: down the left of one on the right, along the top of
    /// one at the bottom. None unless set.
    #[must_use]
    pub const fn seam(mut self, seam: bool) -> Self {
        self.props.seam = seam;
        self
    }

    /// Cuts the two corners on the side it meets the content, each a thin
    /// diagonal one cell big: the top and bottom left of one that slides
    /// in from the right. Off unless set.
    #[must_use]
    pub const fn cut_corners(mut self, cut: bool) -> Self {
        self.props.cut = cut;
        self
    }

    /// A bright line along its top in its edge's colour, so it stands out
    /// from what's above, a navbar say. A drawer on the left or right has
    /// it on the row kept clear there, joining the cut corner; one from
    /// the top or bottom gives it its first row. Off unless set; one with
    /// an outline has one already.
    #[must_use]
    pub const fn top_line(mut self, line: bool) -> Self {
        self.props.top_line = line;
        self
    }

    /// A line at its foot, in a thin box in `variant`'s colour: what just
    /// happened in it, a save or what went wrong. Empty text shows none.
    #[must_use]
    pub fn notice(mut self, text: impl Into<String>, variant: i3tui_theme::Variant) -> Self {
        let text = text.into();
        self.props.notice = (!text.trim().is_empty()).then_some((text, variant));
        self
    }

    /// Pushes the content aside as it slides in, squeezing it into what's
    /// left of the area, instead of sliding over it. Over unless set.
    #[must_use]
    pub fn push(mut self, push: bool) -> Self {
        self.props.push = push;
        self
    }

    /// Slid in or not. It slides as this changes.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.props.open = open;
        self
    }

    /// Called with why, while it's open: [`CloseReason::Esc`] on `Esc`,
    /// [`CloseReason::Outside`] on a click outside it or the focus leaving
    /// it. Set `open(false)` here to slide it away.
    #[must_use]
    pub fn on_close(mut self, f: impl Fn(CloseReason) + 'static) -> Self {
        self.props.on_close = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Drawer> for Element {
    fn from(mut drawer: Drawer) -> Self {
        drawer.props.report = drawer.common.reporter();
        drawer.common.apply(element(imp::Drawer, drawer.props))
    }
}

/// The cells `share` percent of `cells` is, at least one of any.
fn share_of(cells: u16, share: u16) -> u16 {
    let full = (u32::from(cells) * u32::from(share)).div_ceil(100);
    u16::try_from(full).unwrap_or(u16::MAX).min(cells)
}

/// The cells of `full` shown `age` into a slide in, or out: a List's
/// levels slide the same.
fn shown(open: bool, full: u16, age: std::time::Duration) -> u16 {
    if open {
        full - crate::rows::slide_in(age, full)
    } else {
        full - crate::rows::slide_out(age, full)
    }
}

/// The width `age` into a slide from `from` cells to `to`, easing out.
fn between(from: u16, to: u16, age: std::time::Duration) -> u16 {
    let done = (age.as_secs_f32() / crate::rows::SLIDE.as_secs_f32()).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - done).powi(3);
    let (start, end) = (f32::from(from), f32::from(to));
    // A width in cells, between two widths that are.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let width = (start + (end - start) * eased).round() as u16;
    width
}

mod imp {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    use i3tui_kernel::{
        Children, Component, Cx, Element, Handled, KeyCode, KeyEvent, Layout, Limits, Size, Stack,
        element,
    };
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;

    use super::{CloseReason, Props, between, share_of, shown};
    use crate::base::{Column, Grow, Reporter, Skin, Slot, Strip, bold, fire};
    use crate::layer::{Edge, Lines, flat_panel, panel, seamed_panel};

    use crate::rows::SLIDE;

    /// A frame while it slides.
    const FRAME: Duration = Duration::from_millis(16);

    pub(super) struct Drawer;

    /// Which way it was last set, and since when it's been sliding there.
    struct Motion {
        open: bool,
        since: Option<Duration>,
        /// The width it was last at, and since when it's been sliding
        /// from there to another: a dim or its end.
        full: u16,
        resized: Option<(u16, Duration)>,
    }

    /// Where a slide from one width to another stands: from which
    /// width, since when, or none once it's there. `slides` says a new
    /// width may slide: open, settled, and not still.
    fn resized(m: &mut Motion, full: u16, slides: bool, now: Duration) -> Option<(u16, Duration)> {
        if m.full != full {
            let from = m.full;
            m.full = full;
            if from > 0 && slides {
                m.resized = Some((from, now));
            }
        }
        if m.resized
            .is_some_and(|(_, at)| now.saturating_sub(at) >= SLIDE)
        {
            m.resized = None;
        }
        m.resized
    }

    /// `framed` on its panel: none when bare, its outline, a seam on the
    /// side it meets the content, a line along its top, or flat.
    fn edged(p: &Props, skin: &Skin, framed: Element) -> Element {
        let edged = plain_edged(p, skin, framed);
        // Its inner side's corners and its top trimmed, when asked; only
        // a drawer from the left or right has them.
        let inner = match p.edge {
            Edge::Right => Some(false),
            Edge::Left => Some(true),
            Edge::Top | Edge::Bottom => None,
        };
        let line = p.top_line && !p.outline && !p.bare;
        let Some(right) = inner.filter(|_| p.cut || line) else {
            return edged;
        };
        let style = Style::new().fg(skin.glow());
        let mut stack = Stack::new().child(edged);
        if line {
            let style = style.bg(skin.floating());
            stack = stack.child(i3tui_kernel::leaf(Fill("▔", style)));
        }
        if p.cut {
            let style = style.bg(skin.role(i3tui_theme::Role::Ground));
            let (top, bottom) = if right {
                ("╲", "╱")
            } else {
                ("╱", "╲")
            };
            stack = stack
                .child(i3tui_kernel::leaf(Fill(top, style)))
                .child(i3tui_kernel::leaf(Fill(bottom, style)));
        }
        Element::from(stack).layout(Trimmed { right, line })
    }

    /// One symbol in every cell it has.
    #[derive(Clone, PartialEq)]
    struct Fill(&'static str, Style);

    impl i3tui_kernel::Draw for Fill {
        fn draw(&self, c: &mut i3tui_kernel::Canvas<'_>, _: &i3tui_kernel::DrawCx) {
            let area = c.area();
            for y in 0..area.height {
                for x in 0..area.width {
                    c.cell((x, y), self.0, self.1);
                }
            }
        }
    }

    /// The panel over the whole area, then what trims its edge: the line
    /// along its top if it has one, then its inner side's two corners.
    /// Each has only the cells it draws, as a leaf takes the clicks on
    /// the cells it has.
    struct Trimmed {
        /// The inner side is the right one.
        right: bool,
        line: bool,
    }

    impl Layout for Trimmed {
        fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
            children.measure(0, limits)
        }

        fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
            out.push(area);
            let fits = area.width > 1 && area.height > 1;
            if self.line {
                out.push(Rect {
                    height: u16::from(fits),
                    ..area
                });
            }
            let x = if self.right {
                area.right().saturating_sub(1)
            } else {
                area.x
            };
            let size = u16::from(fits);
            for y in [area.y, area.bottom().saturating_sub(1)] {
                if out.len() < children.len() {
                    out.push(Rect::new(x, y, size, size));
                }
            }
        }
    }

    /// `framed` with its notice under it, when it has one.
    fn noticed(p: &Props, skin: &Skin, framed: Element) -> Element {
        let Some((text, variant)) = &p.notice else {
            return framed;
        };
        Column::of([
            framed.hint(Grow),
            i3tui_kernel::leaf(Notice {
                text: text.clone(),
                line: skin.ink(skin.variant(*variant)),
                text_style: skin.text(),
            }),
        ])
    }

    /// One line in a thin box: a drawer's notice.
    #[derive(Clone, PartialEq)]
    struct Notice {
        text: String,
        line: ratatui_core::style::Style,
        text_style: ratatui_core::style::Style,
    }

    impl i3tui_kernel::Draw for Notice {
        fn draw(&self, c: &mut i3tui_kernel::Canvas<'_>, _: &i3tui_kernel::DrawCx) {
            let area = c.area();
            if area.width < 4 || area.height < 3 {
                return;
            }
            let (right, bottom) = (area.width - 1, area.height - 1);
            for x in 1..right {
                c.cell((x, 0), "─", self.line);
                c.cell((x, bottom), "─", self.line);
            }
            for y in 1..bottom {
                c.cell((0, y), "│", self.line);
                c.cell((right, y), "│", self.line);
            }
            c.cell((0, 0), "┌", self.line);
            c.cell((right, 0), "┐", self.line);
            c.cell((0, bottom), "└", self.line);
            c.cell((right, bottom), "┘", self.line);
            crate::base::write_fit(
                c,
                (2, 1),
                &self.text,
                area.width - 4,
                crate::base::Shrink::End,
                self.text_style,
            );
        }

        fn measure(&self, limits: i3tui_kernel::Limits) -> i3tui_kernel::Size {
            limits.clamp(i3tui_kernel::Size {
                width: limits.max.width,
                height: 3,
            })
        }
    }

    /// `framed` on its panel, as `edged` puts it, before any corner's cut.
    fn plain_edged(p: &Props, skin: &Skin, framed: Element) -> Element {
        // One on a side has its line over the row kept clear, from `edged`.
        let top = p.top_line && matches!(p.edge, Edge::Top | Edge::Bottom);
        if p.bare {
            framed
        } else if p.outline {
            panel(skin, skin.glow(), framed)
        } else if p.seam || top {
            let side = p.seam.then_some(match p.edge {
                Edge::Left => Edge::Right,
                Edge::Right => Edge::Left,
                Edge::Top => Edge::Bottom,
                Edge::Bottom => Edge::Top,
            });
            seamed_panel(skin, Lines { side, top }, framed)
        } else {
            flat_panel(skin, framed)
        }
    }

    /// `framed` a line down, clear of the top, on a side, drawn as a
    /// panel.
    fn spaced(p: &Props, framed: Element) -> Element {
        if matches!(p.edge, Edge::Left | Edge::Right) && !p.bare {
            Column::of(vec![Strip::new().into(), framed.hint(Grow)])
        } else {
            framed
        }
    }

    /// `framed`, dimmed when it's not in use.
    fn dimmed(framed: Element, dim: bool) -> Element {
        if dim {
            Element::from(
                Stack::new()
                    .child(framed)
                    .child(i3tui_kernel::leaf(crate::layer::Dim::on())),
            )
        } else {
            framed
        }
    }

    impl Component for Drawer {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Drawer::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let now = cx.now();
            // Shown open, it slides in, as it does when opened after.
            let motion = cx.use_ref(|| Motion {
                open: p.open,
                since: (p.open && !skin.look.still).then_some(now),
                full: 0,
                resized: None,
            });
            let (open, since) = {
                let mut m = motion.borrow_mut();
                if m.open != p.open {
                    m.open = p.open;
                    m.since = (!skin.look.still).then_some(now);
                }
                if m.since
                    .is_some_and(|since| now.saturating_sub(since) >= SLIDE)
                {
                    m.since = None;
                }
                (m.open, m.since)
            };
            cx.use_tick_when(FRAME, since.is_some());
            let along = match p.edge {
                Edge::Left | Edge::Right => area.width,
                Edge::Top | Edge::Bottom => area.height,
            };
            let full = match p.dim {
                Some(share) => share_of(along, share),
                None => p
                    .cells
                    .map_or_else(|| share_of(along, p.share), |cells| cells.min(along)),
            };
            // From one width to another, it slides there too.
            let resizing = resized(
                &mut motion.borrow_mut(),
                full,
                open && since.is_none() && !skin.look.still,
                now,
            );
            cx.use_tick_when(FRAME, resizing.is_some());
            let full = resizing.map_or(full, |(from, at)| {
                between(from, full, now.saturating_sub(at))
            });
            let cells = match since {
                Some(since) => shown(open, full, now.saturating_sub(since)),
                None if open => full,
                None => 0,
            };

            let on_close = p.on_close.clone();
            let sender = p.report.sender(cx);
            let heard = on_close.is_some() || sender.listening();
            let close: Rc<dyn Fn(CloseReason)> = Rc::new(move |reason| {
                fire(on_close.as_ref(), reason);
                sender.send("close", crate::modal::word(reason));
            });

            let mut under = Stack::new();
            for child in p.over.iter() {
                under = under.child(child);
            }
            // Over the content while it's open: a click there slides it
            // away, and reaches nothing under it.
            let away = Rc::clone(&close);
            let cover: Element = Element::from(Stack::new()).on_click(move |_| {
                if heard {
                    away(CloseReason::Outside);
                }
                Handled::Yes
            });
            let framed: Element = if p.passive {
                // Its title and body, with none of the panel's focus.
                let mut rows: Vec<Element> = Vec::new();
                if let Some(title) = &p.title {
                    let style = skin.ink(skin.glow()).patch(bold());
                    rows.push(Strip::new().fit(title.clone(), style).into());
                }
                rows.extend(p.panel.iter().map(|el| el.hint(Grow)));
                Column::of(rows)
            } else {
                element(
                    Panel,
                    PanelProps {
                        body: p.panel.clone(),
                        title: p.title.clone(),
                        open: p.open,
                        settled: p.open && since.is_none(),
                        refocus: p.refocus,
                        close: Closer(Rc::clone(&close)),
                        heard,
                        report: p.report.clone(),
                    },
                )
            };
            let framed = noticed(p, &skin, spaced(p, framed));
            let framed = dimmed(edged(p, &skin, framed), p.dim.is_some());
            // Slid away, it's hidden, so the focus in it goes back to
            // what's under it, and nothing in it hears a key.
            let framed = framed.hidden(cells == 0);
            Element::from(Stack::new().child(under).child(cover).child(framed)).layout(Edges {
                edge: p.edge,
                cells,
                covered: p.open && !p.passive && p.dim.is_none(),
                push: p.push,
            })
        }
    }

    /// The panel's place: its `cells` on its edge. The content gets the
    /// whole area, or what the panel leaves when it pushes; the cover the
    /// content's place while it's open.
    #[derive(Clone, Copy, PartialEq)]
    struct Edges {
        edge: Edge,
        cells: u16,
        covered: bool,
        push: bool,
    }

    impl Layout for Edges {
        fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
            let mut size = Size::default();
            if !children.is_empty() {
                size = children.measure(0, limits);
            }
            limits.clamp(size)
        }

        fn arrange(&self, area: Rect, _: &mut Children<'_>, out: &mut Vec<Rect>) {
            let n = self.cells;
            let panel = match self.edge {
                Edge::Left => Rect::new(area.x, area.y, n.min(area.width), area.height),
                Edge::Right => {
                    let w = n.min(area.width);
                    Rect::new(area.right() - w, area.y, w, area.height)
                }
                Edge::Top => Rect::new(area.x, area.y, area.width, n.min(area.height)),
                Edge::Bottom => {
                    let h = n.min(area.height);
                    Rect::new(area.x, area.bottom() - h, area.width, h)
                }
            };
            let content = if self.push {
                match self.edge {
                    Edge::Left => {
                        Rect::new(panel.right(), area.y, area.width - panel.width, area.height)
                    }
                    Edge::Right => Rect::new(area.x, area.y, area.width - panel.width, area.height),
                    Edge::Top => Rect::new(
                        area.x,
                        panel.bottom(),
                        area.width,
                        area.height - panel.height,
                    ),
                    Edge::Bottom => {
                        Rect::new(area.x, area.y, area.width, area.height - panel.height)
                    }
                }
            } else {
                area
            };
            let cover = if self.covered {
                content
            } else {
                Rect::default()
            };
            out.extend([content, cover, panel]);
        }
    }

    /// A close, compared by the closure it holds.
    #[derive(Clone)]
    struct Closer(Rc<dyn Fn(CloseReason)>);

    impl PartialEq for Closer {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    /// What's inside the panel: it takes the focus as it opens, gives
    /// `Esc` to the close, and closes when the focus leaves it.
    struct Panel;

    #[derive(Clone, PartialEq)]
    struct PanelProps {
        body: Slot,
        title: Option<String>,
        open: bool,
        /// Open, and done sliding in.
        settled: bool,
        /// Changed: it takes the focus back.
        refocus: u64,
        close: Closer,
        heard: bool,
        report: Reporter,
    }

    impl Component for Panel {
        type Props = PanelProps;

        fn render(&self, cx: &mut Cx, p: &PanelProps) -> Element {
            let skin = Skin::of(cx);
            let has = cx.use_focus_holds();
            let focus = cx.use_focus();
            // Opening, it takes the focus, for its Esc; slid in, it takes
            // it again unless something in it holds it. A field with
            // autofocus asks once it's slid in, after, so it wins.
            cx.use_effect(p.open, move |open: &bool| {
                if *open {
                    focus.request();
                }
            });
            cx.use_effect(p.refocus, move |n: &u64| {
                if *n != 0 {
                    focus.request();
                }
            });
            cx.use_effect(p.settled, move |settled: &bool| {
                if *settled && !has {
                    focus.request();
                }
            });
            // The focus was in it and went elsewhere, while it's open.
            let had = cx.use_ref(|| Rc::new(Cell::new(false)));
            let had = Rc::clone(&had.borrow());
            // Closed, what it had is put away: opened again, it starts
            // without, as it may not render while hidden to see it go.
            if !p.open {
                had.set(false);
            }
            let close = p.close.clone();
            let (open, heard) = (p.open, p.heard);
            cx.use_effect(has, move |has: &bool| {
                let left = had.replace(*has) && !*has;
                if left && open && heard {
                    (close.0)(CloseReason::Outside);
                }
            });

            let mut rows: Vec<Element> = Vec::new();
            if let Some(title) = &p.title {
                let style = skin.ink(skin.glow()).patch(bold());
                rows.push(Strip::new().fit(title.clone(), style).into());
            }
            let sliding = super::Sliding(p.open && !p.settled);
            rows.extend(p.body.iter().map(|el| {
                Element::from(i3tui_kernel::Provider::new(sliding).child(el.clone())).hint(Grow)
            }));
            let close = p.close.clone();
            Column::of(rows)
                .focusable(true)
                .on_key(move |key: &KeyEvent| {
                    if key.code == KeyCode::Esc && open && heard {
                        (close.0)(CloseReason::Esc);
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                })
        }
    }
}

/// Given to what's in a drawer while it slides in: its fields have
/// little or no room yet, so an autofocus waits for it to be in.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Sliding(pub(crate) bool);

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{share_of, shown};

    #[test]
    fn a_slide_starts_where_it_was_and_ends_where_it_goes() {
        assert_eq!(shown(true, 30, Duration::ZERO), 0);
        assert_eq!(shown(true, 30, Duration::from_secs(1)), 30);
        assert_eq!(shown(false, 30, Duration::ZERO), 30);
        assert_eq!(shown(false, 30, Duration::from_secs(1)), 0);
    }

    #[test]
    fn the_share_is_of_the_cells_there_and_never_more() {
        assert_eq!(share_of(80, 40), 32);
        assert_eq!(share_of(3, 100), 3);
        assert_eq!(share_of(0, 40), 0);
        // A share of a cell still shows.
        assert_eq!(share_of(1, 1), 1);
    }
}
