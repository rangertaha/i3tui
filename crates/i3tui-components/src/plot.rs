//! What the charts and data components share: their box and name, the
//! axes down the side and along the bottom, times as an axis says them,
//! and how a pick goes out on FDC3. The math under it, scaling, bars and
//! round numbers, is `i3tui_rows::plot`, shared with the widgets.

use chrono::NaiveDateTime;
use i3tui_fdc3::{Context, Desktop, UseFdc3};
use i3tui_kernel::{Canvas, Cx, Draw, DrawCx, Limits, PartId, Size};
use i3tui_rows::num;
use i3tui_theme::Role;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::base::{Outline, Shrink, Skin, bold, put, put_fit};
use crate::card::Border;
use i3tui_text::cells::width;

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
    /// Room kept at the right of its top line for a source badge.
    badge: bool,
}

impl Boxed {
    /// `border`'s lines named `title`. `Auto` draws none inside a
    /// container that draws its own. It reads the tree, so call it at the
    /// top of a render.
    pub(crate) fn new(cx: &mut Cx, skin: &Skin, border: Border, title: Option<&str>) -> Self {
        let framed = crate::card::framed(cx);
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
            badge: false,
            name: (
                skin.ink(skin.role(Role::Title)).patch(bold()),
                chip.patch(bold()),
            ),
        }
    }

    /// Keeps room on its top line for the badge of a source it's fed
    /// by, so the name never runs under it.
    pub(crate) const fn badge(mut self, fed: bool) -> Self {
        self.badge = fed;
        self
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
        let badge = if self.badge {
            crate::units::BADGE_MOST
        } else {
            0
        };
        let room = area.width.saturating_sub(4 + badge);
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

/// A time as an axis says it: the clock within two days, the day within
/// a year, else the month and year, so labels a year apart never read
/// the same. Ticks over a year are weeks apart and more, so no two fall
/// in one month.
pub(crate) fn time_text(at: NaiveDateTime, span_secs: i64) -> String {
    if span_secs > 366 * 86_400 {
        at.format("%b %Y").to_string()
    } else if span_secs > 2 * 86_400 {
        at.format("%-d %b").to_string()
    } else {
        at.format("%H:%M").to_string()
    }
}

/// `t` moved by `by`, held at the ends of time instead of panicking.
pub(crate) fn moved(t: NaiveDateTime, by: chrono::TimeDelta) -> NaiveDateTime {
    t.checked_add_signed(by)
        .unwrap_or(if by < chrono::TimeDelta::zero() {
            NaiveDateTime::MIN
        } else {
            NaiveDateTime::MAX
        })
}

/// Round steps for a time axis, in seconds: a minute up to a week.
const TIME_STEPS: [i64; 14] = [
    60, 120, 300, 600, 900, 1800, 3600, 7200, 10_800, 21_600, 43_200, 86_400, 172_800, 604_800,
];

/// The round times from `from` to `to` an axis `cells` wide labels, one
/// at most every `room` cells. The step is a round one when it fits, else
/// whole weeks, so there are never more labels than room for them, however
/// far apart the ends are.
pub(crate) fn time_ticks(
    from: NaiveDateTime,
    to: NaiveDateTime,
    cells: u16,
    room: u16,
) -> Vec<NaiveDateTime> {
    let span = i128::from((to - from).num_seconds().max(1));
    let (cells, room) = (i128::from(cells), i128::from(room.max(1)));
    let most = (cells / room).max(1);
    let step = TIME_STEPS
        .iter()
        .map(|s| i128::from(*s))
        .find(|s| s * cells / span >= room)
        .unwrap_or_else(|| {
            let week = 604_800;
            (span.div_euclid(most) / week + 1) * week
        });
    let start = i128::from(from.and_utc().timestamp());
    let end = i128::from(to.and_utc().timestamp());
    let first = (start + step - 1).div_euclid(step) * step;
    (0..=most)
        .map_while(|k| {
            let tick = first + k * step;
            (tick <= end).then_some(tick)
        })
        .filter_map(|tick| i64::try_from(tick).ok())
        .filter_map(|tick| chrono::DateTime::from_timestamp(tick, 0))
        .map(|t| t.naive_utc())
        .collect()
}

/// The values a value axis labels, `hi` down to `lo` by `tick`, at most
/// `most + 1` of them. None when the step is no step: not a number, zero,
/// or too small to move a value as large as these.
pub(crate) fn value_ticks(lo: f64, hi: f64, tick: f64, most: usize) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite() && tick.is_finite() && tick > 0.0) {
        return Vec::new();
    }
    let gaps = ((hi - lo) / tick).round();
    if !gaps.is_finite() || gaps < 0.0 {
        return Vec::new();
    }
    let most = u32::try_from(most).unwrap_or(u32::MAX);
    let mut out = Vec::new();
    for k in 0..=most {
        let k = f64::from(k);
        if k > gaps {
            break;
        }
        // `-0` reads oddly on an axis.
        out.push(hi - k * tick + 0.0);
    }
    out
}

/// The places for values `tick` apart: none for whole ticks, else 2, or
/// more when the tick needs them. One rule for an axis's labels and the
/// prices said beside it, so they agree.
pub(crate) fn tick_places(tick: f64) -> usize {
    num::tick_places(tick)
}

/// A value down an axis `tick` apart from the next, short enough for it.
/// Every label on an axis has the same places, so `121` never sits over
/// `120.50`.
pub(crate) fn axis_number(value: f64, tick: f64) -> String {
    num::on_tick(value, tick, AXIS_ROOM)
}

/// The most cells a label down an axis takes.
pub(crate) const AXIS_ROOM: usize = 6;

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
        let w = width(label).get().min(room.saturating_sub(1));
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
        let w = width(label).get();
        let start = x.saturating_sub(w / 2);
        if labels && y + 1 < area.bottom() && start >= free && start + w <= area.right() {
            put(buf, area, start, y + 1, label, w, text);
            free = start + w + 1;
        }
    }
}

/// A row of keys and what they do, muted, at `x`, `y` in `room` cells.
pub(crate) fn keys_line(buf: &mut Buffer, area: Rect, (x, y): (u16, u16), keys: &str, skin: &Skin) {
    // Drawn only where the line is clear, a cell before them included, so
    // they never cover what the bar says. A narrow pane on a wide screen
    // has no room for them.
    let end = x
        .saturating_add(i3tui_text::cells::width(keys).get())
        .min(area.right());
    let clear = (x.saturating_sub(1).max(area.x)..end).all(|cx| {
        buf.cell((cx, y))
            .is_none_or(|cell| cell.symbol() == " " || cell.symbol().is_empty())
    });
    if !clear {
        return;
    }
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
    /// The parts it names as it's drawn, in its own cells.
    pub(crate) parts: Vec<(PartId, Rect)>,
}

impl Painted {
    /// A blank picture the size of `area`.
    pub(crate) fn blank(area: Rect) -> Self {
        Self {
            cells: Buffer::empty(Rect::new(0, 0, area.width, area.height)),
            want: None,
            parts: Vec::new(),
        }
    }
}

impl Draw for Painted {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        let area = area.intersection(buf.area);
        let from = self.cells.area;
        for y in 0..area.height.min(from.height) {
            for x in 0..area.width.min(from.width) {
                buf[(area.x + x, area.y + y)] = self.cells[(x, y)].clone();
            }
        }
        for (id, part) in &self.parts {
            let _ = c.part(*id, *part);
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

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, NaiveDateTime, TimeDelta};

    use super::{moved, time_ticks, value_ticks};

    #[test]
    fn time_ticks_stay_few_however_far_apart_the_ends() {
        let ticks = time_ticks(NaiveDateTime::MIN, NaiveDateTime::MAX, 80, 10);
        assert!(ticks.len() <= 9, "{} ticks", ticks.len());
        assert!(ticks.windows(2).all(|w| w[0] < w[1]));
        let noon = NaiveDate::from_ymd_opt(2026, 12, 19)
            .and_then(|d| d.and_hms_opt(12, 0, 0))
            .unwrap_or_default();
        let hour = time_ticks(noon, noon + TimeDelta::hours(1), 60, 10);
        assert!(!hour.is_empty() && hour.len() <= 7);
        assert!(time_ticks(noon, noon, 0, 0).len() <= 1);
    }

    #[test]
    fn value_ticks_end_when_the_step_moves_nothing() {
        // 1e300 + 1 is 1e300, so a loop stepping down by 1 never ends.
        assert_eq!(value_ticks(1e300, 1e300 + 1.0, 1.0, 10), vec![1e300]);
        assert_eq!(value_ticks(f64::NAN, 1.0, 0.5, 10), Vec::<f64>::new());
        assert_eq!(value_ticks(0.0, 1.0, 0.0, 10), Vec::<f64>::new());
        assert!(value_ticks(f64::MIN, f64::MAX, 1e300, 10).len() <= 11);
        let ticks = value_ticks(-1.0, 1.0, 0.5, 10);
        assert_eq!(ticks, vec![1.0, 0.5, 0.0, -0.5, -1.0]);
        assert!(ticks.iter().all(|v| !(*v == 0.0 && v.is_sign_negative())));
    }

    #[test]
    fn a_time_moved_past_the_ends_stays_at_them() {
        assert_eq!(
            moved(NaiveDateTime::MAX, TimeDelta::days(1)),
            NaiveDateTime::MAX
        );
        assert_eq!(
            moved(NaiveDateTime::MIN, -TimeDelta::days(1)),
            NaiveDateTime::MIN
        );
    }
}
