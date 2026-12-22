//! What a leaf draws on: its own cells of the frame and nothing else.
//!
//! A [`Canvas`] is a leaf's rect of the buffer. Everything written
//! through it is clipped to that rect, and text goes through
//! [`i3tui_text::cells`], so a wide grapheme is never cut in half.
//! [`Canvas::take`] cuts a strip off one side as a canvas of its own, so
//! two pieces of a leaf never share a cell.
//!
//! [`Canvas::part`] names a piece of it, so a click on that piece says
//! so in [`crate::MouseEvent::hit`].
//!
//! The cursor is a request: [`Canvas::cursor_at`] asks for it, and the
//! kernel decides at the end of the frame whether it shows.
//!
//! A leaf cut by a scroll draws into a scratch buffer of its whole size,
//! and only the part in view is copied out. [`ToScreen`] says how the
//! scratch's cells map to the frame's.

use i3tui_text::cells::{self, CellStr, Cells};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::{Position, Rect};
use ratatui_core::style::Style;

use crate::cursor::CursorShape;
use crate::draw::{AnyDraw, DrawCx};
use crate::parts::{self, PartId};
use crate::tree::NodeId;

/// A side of a canvas, for [`Canvas::take`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// The top rows.
    Top,
    /// The bottom rows.
    Bottom,
    /// The left columns.
    Left,
    /// The right columns.
    Right,
}

/// A leaf's cells of the frame. Every write is clipped to them.
pub struct Canvas<'f> {
    buf: &'f mut Buffer,
    /// Where it is, in the buffer's cells. Local (0, 0) is its top left.
    rect: Rect,
    /// The cells it may write: its rect within the buffer.
    clip: Rect,
    /// How the buffer's cells map to the frame's, for the cursor.
    to_screen: ToScreen,
    /// Whether the leaf drawing has focus, so its cursor shows.
    focused: bool,
    /// The leaf drawing and its layer, for the parts it names. A canvas
    /// no leaf of the tree draws on names none.
    owner: Option<Owner>,
}

/// The leaf a canvas is drawn by, the layer it's in, and which draw of
/// the frame this is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Owner {
    pub(crate) node: NodeId,
    pub(crate) layer: u16,
    pub(crate) draw: u32,
}

impl<'f> Canvas<'f> {
    /// `rect` of `buf`.
    pub(crate) fn new(buf: &'f mut Buffer, rect: Rect, to_screen: ToScreen, focused: bool) -> Self {
        let clip = rect.intersection(buf.area);
        Self {
            buf,
            rect,
            clip,
            to_screen,
            focused,
            owner: None,
        }
    }

    /// `area` of a buffer of your own, to draw into with the same calls
    /// a leaf uses. It names no parts and never shows the cursor.
    #[must_use]
    pub fn over(buf: &'f mut Buffer, area: Rect) -> Self {
        Self::new(buf, area, ToScreen::frame(Rect::ZERO), false)
    }

    /// The same, drawn by `owner`, whose parts it records.
    pub(crate) fn owned(mut self, owner: Owner) -> Self {
        self.owner = Some(owner);
        self
    }

    /// Its size, from (0, 0).
    #[must_use]
    pub fn area(&self) -> Rect {
        Rect::new(0, 0, self.rect.width, self.rect.height)
    }

    /// The buffer's cell for local `at`, if it's one this canvas may write.
    fn on(&self, (x, y): (u16, u16)) -> Option<(u16, u16)> {
        let x = self.rect.x.checked_add(x)?;
        let y = self.rect.y.checked_add(y)?;
        self.clip.contains(Position::new(x, y)).then_some((x, y))
    }

    /// Writes `text` from local `at` to its right edge, in `style`. Only
    /// whole graphemes are written, and only what falls inside. Gives
    /// the cells it took from `at`, any clipped off its left included,
    /// so the next piece of text can go right after it.
    pub fn text(&mut self, at: (u16, u16), text: &CellStr<'_>, style: Style) -> Cells {
        let (Some(x), Some(y)) = (self.rect.x.checked_add(at.0), self.rect.y.checked_add(at.1))
        else {
            return Cells::ZERO;
        };
        if y < self.clip.y || y >= self.clip.bottom() || x >= self.clip.right() {
            return Cells::ZERO;
        }
        // Graphemes left of the clip are dropped, a wide one across its
        // edge too, so the rest starts on a cell of its own.
        let mut text = *text;
        let mut x = x;
        let mut skipped = Cells::ZERO;
        if x < self.clip.x {
            let (head, rest) = text.split(self.clip.x - x);
            x += head.width().get();
            skipped = head.width();
            text = rest;
            if x < self.clip.x {
                let Some(g) = text.graphemes().next() else {
                    return Cells::ZERO;
                };
                x += g.cells.get();
                skipped += g.cells;
                text = CellStr::new(&text.as_str()[g.end()..]);
            }
        }
        let room = self.clip.right().saturating_sub(x);
        skipped + text.draw(self.buf, (x, y), room, style)
    }

    /// Gives local `area` `style`, over the style its cells have.
    pub fn style(&mut self, area: Rect, style: Style) {
        let Some(area) = self.screen_rect(area) else {
            return;
        };
        self.buf.set_style(area, style);
    }

    /// Gives each cell of local `area` the text and ground colours `f`
    /// makes of the ones it has, for what fades or tints what's drawn
    /// under it.
    pub fn recolour(
        &mut self,
        area: Rect,
        f: impl Fn(
            ratatui_core::style::Color,
            ratatui_core::style::Color,
        ) -> (ratatui_core::style::Color, ratatui_core::style::Color),
    ) {
        let Some(area) = self.screen_rect(area) else {
            return;
        };
        for at in area.positions() {
            let cell = &mut self.buf[at];
            let (fg, bg) = f(cell.fg, cell.bg);
            cell.set_fg(fg).set_bg(bg);
        }
    }

    /// Writes `symbol` in local cell `at`, in `style`. A symbol wider
    /// than a cell is written only when it fits whole.
    pub fn cell(&mut self, at: (u16, u16), symbol: &str, style: Style) {
        if cells::width(symbol) > 1u16 {
            self.text(at, &CellStr::new(symbol), style);
            return;
        }
        if let Some(on) = self.on(at) {
            self.buf[on].set_symbol(symbol).set_style(style);
        }
    }

    /// Puts every cell it may write back as a new buffer has it, for
    /// what covers whatever was drawn under it.
    pub fn clear(&mut self) {
        for at in self.clip.positions() {
            self.buf[at].reset();
        }
    }

    /// Cuts `n` rows or columns off `side` and gives them as a canvas of
    /// their own. This one keeps the rest, so no cell is in both.
    pub fn take(&mut self, side: Side, n: impl Into<Cells>) -> Canvas<'_> {
        let r = self.rect;
        let n = n.into().get();
        let taken = match side {
            Side::Top | Side::Bottom => n.min(r.height),
            Side::Left | Side::Right => n.min(r.width),
        };
        let (piece, rest) = match side {
            Side::Top => (
                Rect::new(r.x, r.y, r.width, taken),
                Rect::new(r.x, r.y + taken, r.width, r.height - taken),
            ),
            Side::Bottom => (
                Rect::new(r.x, r.bottom() - taken, r.width, taken),
                Rect::new(r.x, r.y, r.width, r.height - taken),
            ),
            Side::Left => (
                Rect::new(r.x, r.y, taken, r.height),
                Rect::new(r.x + taken, r.y, r.width - taken, r.height),
            ),
            Side::Right => (
                Rect::new(r.right() - taken, r.y, taken, r.height),
                Rect::new(r.x, r.y, r.width - taken, r.height),
            ),
        };
        let clip = self.clip;
        self.rect = rest;
        self.clip = clip.intersection(rest);
        Canvas {
            buf: self.buf,
            rect: piece,
            clip: clip.intersection(piece),
            to_screen: self.to_screen,
            focused: self.focused,
            owner: self.owner,
        }
    }

    /// Names local `area` part `id` and gives it as a canvas of its own,
    /// cut to this one. A click there gets it in
    /// [`crate::MouseEvent::hit`]. Unlike [`Canvas::take`] this one keeps
    /// its cells, so name parts that don't share any: the kernel's checks
    /// say when two on the same layer do.
    pub fn part(&mut self, id: PartId, area: Rect) -> Canvas<'_> {
        let piece = self.within(area);
        if let Some(owner) = piece.owner {
            parts::record(parts::Drawn {
                node: owner.node,
                id,
                shows: piece.to_screen.shows(piece.clip),
                origin: piece.to_screen.origin(piece.rect),
                layer: owner.layer,
                draw: Some(owner.draw),
            });
        }
        piece
    }

    /// Local `area` as a canvas of its own, cut to this one, so what's
    /// drawn there stays inside it. Unlike [`Canvas::take`] this one
    /// keeps its cells.
    pub fn within(&mut self, area: Rect) -> Canvas<'_> {
        let r = self.rect;
        let x = r.x.saturating_add(area.x);
        let y = r.y.saturating_add(area.y);
        let rect = Rect::new(x, y, area.width, area.height).intersection(r);
        Canvas {
            buf: self.buf,
            rect,
            clip: self.clip.intersection(rect),
            to_screen: self.to_screen,
            focused: self.focused,
            owner: self.owner,
        }
    }

    /// Asks for the terminal's cursor at local `at`, drawn as `shape`.
    /// It shows only when the leaf has focus and the cell is one this
    /// canvas may write and the frame shows. The last request in a frame
    /// wins.
    pub fn cursor_at(&mut self, at: (u16, u16), shape: CursorShape) {
        if !self.focused {
            return;
        }
        if let Some((x, y)) = self.on(at) {
            let node = self.owner.map(|owner| owner.node);
            crate::cursor::request(self.to_screen, node, x, y, shape);
        }
    }

    /// Copies `from`'s cells to local `at` on, its top left first, as far
    /// as they fit. For what a component drew into a buffer of its own.
    pub fn copy(&mut self, at: (u16, u16), from: &Buffer) {
        let area = from.area;
        for y in 0..area.height {
            for x in 0..area.width {
                let (Some(lx), Some(ly)) = (at.0.checked_add(x), at.1.checked_add(y)) else {
                    continue;
                };
                if let (Some(on), Some(cell)) =
                    (self.on((lx, ly)), from.cell((area.x + x, area.y + y)))
                {
                    self.buf[on] = cell.clone();
                }
            }
        }
    }

    /// Local `area` as the buffer's cells it may write, `None` when it
    /// has none.
    fn screen_rect(&self, area: Rect) -> Option<Rect> {
        let x = self.rect.x.checked_add(area.x)?;
        let y = self.rect.y.checked_add(area.y)?;
        let area = Rect::new(x, y, area.width, area.height).intersection(self.clip);
        (!area.is_empty()).then_some(area)
    }
}

/// How cells of the buffer a leaf draws into map to the frame's buffer.
/// A leaf cut by a scroll draws into a scratch buffer of its own, at
/// other coordinates, and only part of it is copied out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ToScreen {
    /// Added to a cell of the buffer drawn into to give the frame's cell.
    shift: (i32, i32),
    /// The frame's cells a leaf's drawing ends up in.
    clip: Rect,
}

impl ToScreen {
    /// Drawing straight into the frame's buffer, shown within `clip`.
    pub(crate) fn frame(clip: Rect) -> Self {
        Self {
            shift: (0, 0),
            clip,
        }
    }

    /// The frame's cell for `x`, `y`, `None` when it isn't shown.
    pub(crate) fn map(self, x: u16, y: u16) -> Option<(u16, u16)> {
        let x = u16::try_from(i32::from(x) + self.shift.0).ok()?;
        let y = u16::try_from(i32::from(y) + self.shift.1).ok()?;
        let clip = self.clip;
        (x >= clip.x && x < clip.right() && y >= clip.y && y < clip.bottom()).then_some((x, y))
    }

    /// The frame's cells `rect`, in the buffer drawn into, shows in.
    pub(crate) fn shows(self, rect: Rect) -> Rect {
        self.rect(rect).intersection(self.clip)
    }

    /// The top left of `rect`, in the buffer drawn into, on the frame.
    /// Left of or above the frame when a scroll cut it.
    pub(crate) fn origin(self, rect: Rect) -> (i32, i32) {
        (
            i32::from(rect.x) + self.shift.0,
            i32::from(rect.y) + self.shift.1,
        )
    }

    /// `rect`, in the buffer drawn into, as the frame's cells.
    fn rect(self, rect: Rect) -> Rect {
        let x = i32::from(rect.x) + self.shift.0;
        let y = i32::from(rect.y) + self.shift.1;
        let (Ok(left), Ok(top)) = (u16::try_from(x.max(0)), u16::try_from(y.max(0))) else {
            return Rect::default();
        };
        // What starts left of or above the frame loses that part.
        let width = rect
            .width
            .saturating_sub(u16::try_from(-x.min(0)).unwrap_or(u16::MAX));
        let height = rect
            .height
            .saturating_sub(u16::try_from(-y.min(0)).unwrap_or(u16::MAX));
        Rect::new(left, top, width, height)
    }

    /// Drawing into a buffer whose cell `from` is copied to this one's
    /// `on`, along with the cells after it that fit in `on`.
    pub(crate) fn copied(self, from: (u16, u16), on: Rect) -> Self {
        Self {
            shift: (
                self.shift.0 + i32::from(on.x) - i32::from(from.0),
                self.shift.1 + i32::from(on.y) - i32::from(from.1),
            ),
            clip: self.clip.intersection(self.rect(on)),
        }
    }

    /// Only what lands in `area` of the buffer drawn into shows.
    pub(crate) fn within(self, area: Rect) -> Self {
        Self {
            clip: self.clip.intersection(self.rect(area)),
            ..self
        }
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

/// Runs `draw` on a scratch buffer standing for the cells of a row cut
/// by a scroll: `from` is the row's cell shown at `on`'s top left in
/// `buf`. What's in `buf` goes into the scratch first, so cells the row
/// leaves alone keep it, and the part shown is copied back.
pub(crate) fn in_scratch(
    buf: &mut Buffer,
    from: (u16, u16),
    on: Rect,
    to_screen: ToScreen,
    draw: impl FnOnce(&mut Buffer, ToScreen),
) {
    let part = Rect::new(from.0, from.1, on.width, on.height);
    let mut scratch = Buffer::empty(part);
    copy(buf, (on.x, on.y), &mut scratch, part);
    draw(&mut scratch, to_screen.copied(from, on));
    copy(&scratch, from, buf, on);
}

/// Draws leaf `draw`, laid out at `rect`, into the part of `buf` it
/// meets: into a scratch buffer of its whole size, then the part in
/// `buf` copied over, so a leaf cut by a scroll shows the right part.
pub(crate) fn draw_cut(
    draw: &dyn AnyDraw,
    rect: Rect,
    buf: &mut Buffer,
    cx: &DrawCx,
    owner: Owner,
) {
    let shows = rect.intersection(buf.area);
    let whole = Rect::new(0, 0, rect.width, rect.height);
    let at = (shows.x - rect.x, shows.y - rect.y);
    let on = Rect::new(at.0, at.1, shows.width, shows.height);
    let mut scratch = Buffer::empty(whole);
    // What's drawn there already goes in first, so the cells the leaf
    // leaves alone keep it, as they would drawn straight in.
    copy(buf, (shows.x, shows.y), &mut scratch, on);
    let to_screen = cx.to_screen().copied(at, shows);
    let mut canvas = Canvas::new(&mut scratch, whole, to_screen, cx.focused()).owned(owner);
    draw.draw(
        &mut canvas,
        &DrawCx::mapped(cx.now(), whole, cx.focused(), to_screen),
    );
    copy(&scratch, at, buf, shows);
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::{Position, Rect};
    use ratatui_core::style::{Color, Style};

    use super::{Canvas, Side, ToScreen};
    use crate::cursor::CursorShape;
    use i3tui_text::cells::CellStr;

    /// Text that's hard to fit: wide, joined and combining graphemes.
    const WORDS: &[&str] = &[
        "a",
        "hello",
        "宽字",
        "e\u{301}x",
        "👨\u{200d}👩\u{200d}👧",
        "لا",
        "a❤\u{fe0f}b",
        "日本語のテキスト",
        "",
    ];

    /// One thing done to a canvas.
    #[derive(Clone, Debug)]
    enum Op {
        Text(u16, u16, usize),
        Style(u16, u16, u16, u16),
        Cell(u16, u16, usize),
        Cursor(u16, u16),
        /// Copies a buffer this wide and high in at a cell.
        Copy(u16, u16, u16, u16),
        Clear,
        /// Runs the ops on a piece of it, cut to it.
        Within(u16, u16, u16, u16, Vec<Op>),
        /// Takes a strip and runs the ops on it, then goes on with the rest.
        Take(u8, u16, Vec<Op>),
    }

    fn op() -> impl Strategy<Value = Op> {
        let leaf = prop_oneof![
            (0..40u16, 0..20u16, 0..WORDS.len()).prop_map(|(x, y, w)| Op::Text(x, y, w)),
            (0..40u16, 0..20u16, 0..40u16, 0..20u16).prop_map(|(x, y, w, h)| Op::Style(x, y, w, h)),
            (0..40u16, 0..20u16, 0..WORDS.len()).prop_map(|(x, y, w)| Op::Cell(x, y, w)),
            (0..40u16, 0..20u16).prop_map(|(x, y)| Op::Cursor(x, y)),
            (0..40u16, 0..20u16, 0..40u16, 0..20u16).prop_map(|(x, y, w, h)| Op::Copy(x, y, w, h)),
            Just(Op::Clear),
        ];
        leaf.prop_recursive(3, 32, 6, |inner| {
            prop_oneof![
                (0..4u8, 0..30u16, prop::collection::vec(inner.clone(), 0..6))
                    .prop_map(|(side, n, ops)| Op::Take(side, n, ops)),
                (
                    0..40u16,
                    0..20u16,
                    0..40u16,
                    0..20u16,
                    prop::collection::vec(inner, 0..6)
                )
                    .prop_map(|(x, y, w, h, ops)| Op::Within(x, y, w, h, ops)),
            ]
        })
    }

    /// Runs `ops` on `canvas`, and checks each taken piece and what's
    /// left of the canvas never share a cell.
    fn run(canvas: &mut Canvas<'_>, ops: &[Op]) {
        let style = Style::default().fg(Color::Red).bg(Color::Blue);
        for op in ops {
            match op {
                Op::Text(x, y, w) => {
                    let _ = canvas.text((*x, *y), &CellStr::new(WORDS[*w]), style);
                }
                Op::Style(x, y, w, h) => canvas.style(Rect::new(*x, *y, *w, *h), style),
                Op::Cell(x, y, w) => canvas.cell((*x, *y), WORDS[*w], style),
                Op::Cursor(x, y) => canvas.cursor_at((*x, *y), CursorShape::Bar),
                Op::Copy(x, y, w, h) => {
                    let mut from = Buffer::empty(Rect::new(3, 2, *w, *h));
                    for at in from.area.positions() {
                        from[at].set_symbol("#").set_style(style);
                    }
                    canvas.copy((*x, *y), &from);
                }
                Op::Clear => canvas.clear(),
                Op::Within(x, y, w, h, inner) => {
                    let mut piece = canvas.within(Rect::new(*x, *y, *w, *h));
                    run(&mut piece, inner);
                }
                Op::Take(side, n, inner) => {
                    let side =
                        [Side::Top, Side::Bottom, Side::Left, Side::Right][usize::from(*side)];
                    let before = canvas.rect;
                    let piece_rect = {
                        let mut piece = canvas.take(side, *n);
                        let taken = piece.rect;
                        run(&mut piece, inner);
                        taken
                    };
                    let rest = canvas.rect;
                    assert!(piece_rect.intersection(rest).is_empty());
                    assert_eq!(
                        u32::from(piece_rect.width) * u32::from(piece_rect.height)
                            + u32::from(rest.width) * u32::from(rest.height),
                        u32::from(before.width) * u32::from(before.height),
                        "a take keeps every cell, in one piece or the other"
                    );
                }
            }
        }
    }

    proptest! {
        /// Whatever is written through a canvas, through takes and takes
        /// of takes, no cell outside its rect changes, and the cursor
        /// asked for lands inside it.
        #[test]
        fn writes_through_a_canvas_never_land_outside_its_rect(
            x in 0..30u16,
            y in 0..15u16,
            w in 0..30u16,
            h in 0..15u16,
            ops in prop::collection::vec(op(), 0..24),
        ) {
            let screen = Rect::new(0, 0, 40, 20);
            let rect = Rect::new(x, y, w, h);
            let mut buf = Buffer::empty(screen);
            for at in screen.positions() {
                buf[at].set_symbol("·");
            }
            let before = buf.clone();
            crate::cursor::begin();
            {
                let mut canvas = Canvas::new(&mut buf, rect, ToScreen::frame(screen), true);
                run(&mut canvas, &ops);
            }
            let inside = rect.intersection(screen);
            for at in screen.positions() {
                if !inside.contains(at) {
                    prop_assert_eq!(&buf[at], &before[at], "{:?} changed outside {:?}", at, rect);
                }
            }
            if let Some(asked) = crate::cursor::take() {
                let cursor = asked.cursor;
                prop_assert!(inside.contains(Position::new(cursor.x, cursor.y)));
            }
        }
    }

    #[test]
    fn text_starts_on_a_whole_grapheme_when_the_clip_cuts_its_left() {
        // The canvas starts left of the buffer, so its first two cells
        // aren't there.
        let mut buf = Buffer::empty(Rect::new(2, 0, 6, 1));
        let mut canvas = Canvas::new(
            &mut buf,
            Rect::new(0, 0, 8, 1),
            ToScreen::frame(buf_area()),
            false,
        );
        let used = canvas.text((1, 0), &CellStr::new("宽ab"), Style::default());
        // 宽 takes cells 1 and 2, the clip starts at 2: it's dropped.
        assert_eq!(used.get(), 4);
        assert_eq!(buf[(2, 0)].symbol(), " ");
        assert_eq!(buf[(3, 0)].symbol(), "a");
        assert_eq!(buf[(4, 0)].symbol(), "b");
    }

    fn buf_area() -> Rect {
        Rect::new(0, 0, 8, 1)
    }

    #[test]
    fn a_take_shrinks_the_canvas_it_was_taken_from() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 10, 4));
        let mut canvas = Canvas::new(
            &mut buf,
            Rect::new(0, 0, 10, 4),
            ToScreen::frame(buf_area()),
            false,
        );
        let top = canvas.take(Side::Top, 1u16).area();
        assert_eq!(top, Rect::new(0, 0, 10, 1));
        assert_eq!(canvas.area(), Rect::new(0, 0, 10, 3));
        {
            let mut right = canvas.take(Side::Right, 20u16);
            assert_eq!(right.area(), Rect::new(0, 0, 10, 3));
            right.text((0, 0), &CellStr::new("x"), Style::default());
        }
        assert!(canvas.area().is_empty());
        assert_eq!(buf[(0, 1)].symbol(), "x");
    }
}
