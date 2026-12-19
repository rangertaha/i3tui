//! What the charts and data components share: their box and name, the
//! axes down the side and along the bottom, times as an axis says them,
//! and how a pick goes out on FDC3. The math under it, scaling, bars and
//! round numbers, is `i3tui_rows::plot`, shared with the widgets.

use chrono::NaiveDateTime;
use i3tui_fdc3::{Context, Desktop, UseFdc3};
use i3tui_kernel::{Cx, Draw, DrawCx, Limits, Size};
use i3tui_rows::num;
use i3tui_theme::Role;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::base::{Outline, Shrink, Skin, bold, put, put_fit, width};
use crate::card::{Border, Framed};

/// When a component's pick goes out on its FDC3 channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Broadcast {
    /// When it's picked, with `Enter` or a click.
    #[default]
    OnPick,
    /// As the cursor moves too, at most once a frame.
    OnSelect,
    /// Never.
    Never,
}

/// A box with a name in its top line, as look.md draws them: green lines
/// and a chip for the name while it has focus.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Boxed {
    lines: Option<(Outline, Outline)>,
    title: String,
    name: (Style, Style),
}

impl Boxed {
    /// `border`'s lines named `title`. `Auto` draws none inside a
    /// container that draws its own. It reads the tree, so call it at the
    /// top of a render.
    pub(crate) fn new(cx: &mut Cx, skin: &Skin, border: Border, title: Option<&str>) -> Self {
        let framed = cx.use_context::<Framed>().is_some_and(|f| f.0);
        let border = match border {
            Border::Auto if framed => Border::None,
            b => b,
        };
        let chip = if skin.look.plain {
            crate::base::focus_style()
        } else {
            skin.block(skin.role(Role::Focused))
        };
        Self {
            lines: border.glyphs().map(|g| {
                (
                    Outline::container(skin, g, skin.role(Role::Unfocused)),
                    Outline::focused(skin, g),
                )
            }),
            title: title.unwrap_or_default().to_owned(),
            name: (
                skin.ink(skin.role(Role::Title)).patch(bold()),
                chip.patch(bold()),
            ),
        }
    }

    /// Cells its lines take on each side.
    pub(crate) fn edge(&self) -> u16 {
        u16::from(self.lines.is_some())
    }

    /// Draws its lines and name around `area` and gives what's inside.
    pub(crate) fn draw(&self, buf: &mut Buffer, area: Rect, focused: bool) -> Rect {
        let Some((still, lit)) = self.lines else {
            return area;
        };
        let outline = if focused { lit } else { still };
        outline.draw(buf, area);
        let name = if focused { self.name.1 } else { self.name.0 };
        let room = area.width.saturating_sub(4);
        if !self.title.is_empty() && room > 2 {
            let x = area.x + 2;
            let mut used = put(buf, area, x, area.y, " ", 1, name);
            used += put_fit(
                buf,
                area,
                (x + used, area.y),
                &self.title,
                room - 2,
                Shrink::End,
                name,
            );
            put(buf, area, x + used, area.y, " ", 1, name);
        }
        Rect::new(
            area.x.saturating_add(1),
            area.y.saturating_add(1),
            area.width.saturating_sub(2),
            area.height.saturating_sub(2),
        )
    }
}

/// A time as an axis says it: the clock within two days, else the day.
pub(crate) fn time_text(at: NaiveDateTime, span_secs: i64) -> String {
    if span_secs > 2 * 86_400 {
        at.format("%-d %b").to_string()
    } else {
        at.format("%H:%M").to_string()
    }
}

/// A value down an axis, short enough for it.
pub(crate) fn axis_number(value: f64) -> String {
    let whole = (value - value.round()).abs() < 1e-9;
    num::fit(value, if whole { 0 } else { 2 }, 6)
}

/// The value axis down the left of `plot`: a label and `┤` on the rows
/// `labels` gives, `│` between, right-aligned in `room` cells before the
/// line. `labels` are (row from the top, text).
pub(crate) fn y_axis(
    buf: &mut Buffer,
    plot: Rect,
    room: u16,
    labels: &[(u16, String)],
    (text, line): (Style, Style),
) {
    let x = plot.x.saturating_sub(1);
    for y in plot.y..plot.bottom() {
        put(buf, plot.union(Rect::new(x, y, 1, 1)), x, y, "│", 1, line);
    }
    let outer = Rect::new(
        plot.x.saturating_sub(room + 1),
        plot.y,
        room + 1 + plot.width,
        plot.height,
    );
    for (row, label) in labels {
        let y = plot.y + row;
        if y >= plot.bottom() {
            continue;
        }
        let w = width(label).min(room.saturating_sub(1));
        let at = x.saturating_sub(1 + w);
        put(buf, outer, at, y, label, w, text);
        put(buf, outer, x, y, "┤", 1, line);
    }
}

/// The time axis under `plot`: `└` and a line with `┬` at each of
/// `ticks` (cells from the plot's left), and under it, when `labels`,
/// each tick's text centred on it where it doesn't run into the last.
pub(crate) fn x_axis(
    buf: &mut Buffer,
    area: Rect,
    plot: Rect,
    ticks: &[(u16, String)],
    labels: bool,
    (text, line): (Style, Style),
) {
    let y = plot.bottom();
    if y >= area.bottom() {
        return;
    }
    put(buf, area, plot.x.saturating_sub(1), y, "└", 1, line);
    for x in plot.x..plot.right() {
        put(buf, area, x, y, "─", 1, line);
    }
    let mut free = area.x;
    for (at, label) in ticks {
        let x = plot.x + at;
        if x >= plot.right() {
            continue;
        }
        put(buf, area, x, y, "┬", 1, line);
        let w = width(label);
        let start = x.saturating_sub(w / 2);
        if labels && y + 1 < area.bottom() && start >= free && start + w <= area.right() {
            put(buf, area, start, y + 1, label, w, text);
            free = start + w + 1;
        }
    }
}

/// A row of keys and what they do, muted, at `x`, `y` in `room` cells.
pub(crate) fn keys_line(buf: &mut Buffer, area: Rect, (x, y): (u16, u16), keys: &str, skin: &Skin) {
    put(
        buf,
        area,
        x,
        y,
        keys,
        area.right().saturating_sub(x),
        skin.muted(),
    );
}

/// A component's way onto FDC3: where its picks go, and the newest
/// context heard on its channel when it's new since the last frame. It's
/// a hook, call it at the top of a render.
pub(crate) fn use_channel(cx: &mut Cx) -> (Desktop, Option<Context>) {
    let desktop = cx.use_fdc3();
    let heard = cx.use_context_listener("*").get();
    let seen = cx.use_ref(|| None::<Context>);
    let fresh = (*seen.borrow() != heard).then(|| heard.clone()).flatten();
    *seen.borrow_mut() = heard;
    (desktop, fresh)
}

/// A picture made in a render and painted as it is: a component that
/// lays itself out by its own area draws into one at the top left, so a
/// frame only copies its cells.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Painted {
    pub(crate) cells: Buffer,
    /// The size it asks for. All it's given when none.
    pub(crate) want: Option<Size>,
}

impl Painted {
    /// A blank picture the size of `area`.
    pub(crate) fn blank(area: Rect) -> Self {
        Self {
            cells: Buffer::empty(Rect::new(0, 0, area.width, area.height)),
            want: None,
        }
    }
}

impl Draw for Painted {
    fn draw(&self, area: Rect, buf: &mut Buffer, _cx: &DrawCx) {
        let area = area.intersection(buf.area);
        let from = self.cells.area;
        for y in 0..area.height.min(from.height) {
            for x in 0..area.width.min(from.width) {
                buf[(area.x + x, area.y + y)] = self.cells[(x, y)].clone();
            }
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        self.want.map_or(limits.max, |want| limits.clamp(want))
    }
}

/// A function given to a builder, equal only to its clones, so a prop
/// that holds one can still be compared.
pub(crate) struct Given<F: ?Sized>(pub(crate) std::rc::Rc<F>);

impl<F: ?Sized> Clone for Given<F> {
    fn clone(&self) -> Self {
        Self(std::rc::Rc::clone(&self.0))
    }
}

impl<F: ?Sized> PartialEq for Given<F> {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}
