//! What the files and text components share: the search line they type
//! into, the keys that move a cursor through rows, the scrollbar, a
//! double click, and text cut in the middle so its end still shows.

use std::time::{Duration, Instant};

use i3tui_kernel::{KeyCode, KeyEvent, Mods, MouseEvent, MouseKind};
use i3tui_text::Editor;
use i3tui_theme::Role;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::base::{Skin, put};
use crate::field::press;
use i3tui_text::cells::{CellStr, width};

/// Rows the wheel moves a step.
pub(crate) const WHEEL: usize = 3;

/// How soon a second press on the same cell makes a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// What a key did to a search line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Typed {
    /// The text changed, or the cursor in it moved.
    Changed,
    /// `Enter`: the search stays, the line closes.
    Done,
    /// `Esc`: the search goes.
    Cancelled,
    /// Not a key for the line.
    Ignored,
}

/// The `/` line: what's typed into it, through the one editor, and
/// whether it takes keys.
#[derive(Clone, Debug, Default)]
pub(crate) struct Search {
    line: Editor,
    pub(crate) typing: bool,
}

impl Search {
    /// What's typed.
    pub(crate) fn query(&self) -> String {
        self.line.text()
    }

    /// Opens the line, empty.
    pub(crate) fn start(&mut self) {
        self.line.clear();
        self.typing = true;
    }

    /// Opens the line holding `text`.
    pub(crate) fn start_with(&mut self, text: &str) {
        self.line.set_text(text);
        self.typing = true;
    }

    /// No search.
    pub(crate) fn clear(&mut self) {
        self.line.clear();
        self.typing = false;
    }

    /// A key while the line takes typing.
    pub(crate) fn key(&mut self, key: &KeyEvent) -> Typed {
        match key.code {
            KeyCode::Esc => {
                self.clear();
                Typed::Cancelled
            }
            KeyCode::Enter => {
                self.typing = false;
                Typed::Done
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Tab | KeyCode::BackTab => Typed::Ignored,
            _ => match press(key) {
                Some(p) if self.line.press(p) => Typed::Changed,
                _ => Typed::Ignored,
            },
        }
    }

    /// The line as drawn after its mark: the text, the cursor a block on
    /// it while it takes typing. Gives the text before the cursor, the
    /// grapheme under it and what's after.
    pub(crate) fn parts(&self) -> (String, String, String) {
        let (before, after) = self.line.split();
        let mut rest = after.chars();
        let under = rest.next().map(String::from).unwrap_or_default();
        (before.to_owned(), under, rest.collect())
    }

    /// Draws `mark` then the line at `x`, `y`, the cursor a cyan block
    /// while it takes typing. Gives the cells used.
    pub(crate) fn draw(
        &self,
        buf: &mut Buffer,
        area: Rect,
        (x, y): (u16, u16),
        mark: &str,
        skin: &Skin,
    ) -> u16 {
        let room = area.right().saturating_sub(x);
        let mut used = put(buf, area, x, y, mark, room, skin.muted());
        let (before, under, after) = self.parts();
        let text = skin.text();
        used += put(
            buf,
            area,
            x + used,
            y,
            &before,
            room.saturating_sub(used),
            text,
        );
        if self.typing {
            let block = if skin.look.plain {
                crate::base::focus_style()
            } else {
                skin.block(skin.glow())
            };
            let under = if under.is_empty() { " " } else { &under };
            used += put(
                buf,
                area,
                x + used,
                y,
                under,
                room.saturating_sub(used),
                block,
            );
        } else {
            used += put(
                buf,
                area,
                x + used,
                y,
                &under,
                room.saturating_sub(used),
                text,
            );
        }
        used + put(
            buf,
            area,
            x + used,
            y,
            &after,
            room.saturating_sub(used),
            text,
        )
    }
}

/// A count and a `g` waiting for its second press, the state a cursor's
/// keys keep between presses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pending {
    g: bool,
}

/// Where `key` moves a cursor at `at` of `len` rows, `page` of them on
/// screen: `j` `k` and the arrows, `g g` and `Home`, `G` and `End`,
/// `Ctrl+d` `Ctrl+u`, `Ctrl+f` `Ctrl+b`, `PageDown` `PageUp`. A first `g` is taken and
/// waits, `Some(at)`.
pub(crate) fn motion(
    key: &KeyEvent,
    pending: &mut Pending,
    at: usize,
    len: usize,
    page: usize,
) -> Option<usize> {
    let none = key.mods.is_empty();
    let plain = none || key.mods == Mods::SHIFT;
    let ctrl = key.mods == Mods::CTRL;
    let last = len.saturating_sub(1);
    let page = page.max(1);
    let half = (page / 2).max(1);
    if key.code == KeyCode::Char('g') && none {
        if pending.g {
            pending.g = false;
            return Some(0);
        }
        pending.g = true;
        return Some(at);
    }
    pending.g = false;
    let to = match key.code {
        KeyCode::Char('G') if plain => last,
        KeyCode::Char('j') | KeyCode::Down if none => at.saturating_add(1),
        KeyCode::Char('k') | KeyCode::Up if none => at.saturating_sub(1),
        KeyCode::Char('d') if ctrl => at.saturating_add(half),
        KeyCode::Char('u') if ctrl => at.saturating_sub(half),
        KeyCode::Char('f') if ctrl => at.saturating_add(page),
        KeyCode::Char('b') if ctrl => at.saturating_sub(page),
        KeyCode::PageDown if none => at.saturating_add(page),
        KeyCode::PageUp if none => at.saturating_sub(page),
        KeyCode::Home if none => 0,
        KeyCode::End if none => last,
        _ => return None,
    };
    let to = to.min(last);
    crate::base::note_edge(at, to);
    Some(to)
}

/// How far the wheel moves, in rows: down is positive.
pub(crate) fn wheel(mouse: &MouseEvent) -> Option<isize> {
    let rows = isize::try_from(usize::from(mouse.repeat.max(1)) * WHEEL).unwrap_or(isize::MAX);
    match mouse.kind {
        MouseKind::ScrollDown => Some(rows),
        MouseKind::ScrollUp => Some(-rows),
        _ => None,
    }
}

/// The last press, to tell a double click.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Clicks {
    last: Option<(u16, u16, Instant)>,
}

impl Clicks {
    /// Whether a press at `x`, `y` is the second of a double click.
    pub(crate) fn double(&mut self, x: u16, y: u16) -> bool {
        let now = Instant::now();
        let double = self
            .last
            .is_some_and(|(lx, ly, at)| lx == x && ly == y && now - at < DOUBLE_CLICK);
        self.last = if double { None } else { Some((x, y, now)) };
        double
    }
}

/// Where a scrollbar's thumb starts and how long it is, for `rows` rows
/// showing `total` from `first`. None when they all fit.
///
/// Every scrollbar's thumb comes from here, so a tiny or empty bar can't
/// underflow in one of them.
pub(crate) fn thumb(total: usize, first: usize, rows: usize) -> Option<(usize, usize)> {
    thumb_in(total, first, rows, rows)
}

/// Where a thumb starts and how long it is in a bar `cells` long, for
/// `shown` of `total` showing from `first`. None when they all show or
/// there's no bar.
pub(crate) fn thumb_in(
    total: usize,
    first: usize,
    shown: usize,
    cells: usize,
) -> Option<(usize, usize)> {
    if total <= shown || cells == 0 {
        return None;
    }
    // In u128, so no product overflows.
    let wide = |n: usize| u128::try_from(n).unwrap_or(u128::MAX);
    let (all, wide_cells) = (wide(total), wide(cells));
    let len = usize::try_from(wide_cells * wide(shown) / all)
        .unwrap_or(cells)
        .clamp(1, cells);
    let at = usize::try_from((wide(first) * wide_cells).div_ceil(all)).unwrap_or(cells);
    Some((at.min(cells - len), len))
}

/// Draws a scrollbar down the last column of `inside`, the box the rows
/// are in: a muted track and a cyan thumb. A box with no width gets none,
/// so it's never drawn on the border beside it.
pub(crate) fn scrollbar(
    buf: &mut Buffer,
    inside: Rect,
    (total, first): (usize, usize),
    skin: &Skin,
) {
    if inside.width == 0 {
        return;
    }
    let (x, y, rows) = (inside.right() - 1, inside.y, inside.height);
    let Some((at, len)) = thumb(total, first, usize::from(rows)) else {
        return;
    };
    let area = Rect::new(x, y, 1, rows);
    for r in 0..rows {
        let on = (at..at + len).contains(&usize::from(r));
        let (glyph, style) = if on {
            ("┃", skin.ink(skin.glow()))
        } else {
            ("│", skin.ink(skin.role(Role::Unfocused)))
        };
        put(buf, area, x, y + r, glyph, 1, style);
    }
}

/// `text` in `cells` cells, cut in the middle with `…` so its start and
/// its end both show: `release-notes-…final-draft.md`.
pub(crate) fn cut_middle(text: &str, cells: u16) -> String {
    if width(text).get() <= cells {
        return text.to_owned();
    }
    if cells <= 1 {
        return "…".repeat(usize::from(cells));
    }
    let keep = cells - 1;
    let head = CellStr::new(text).cut(keep / 2 + keep % 2).as_str();
    let tail = CellStr::new(text).last(keep / 2);
    format!("{head}…{tail}")
}

/// A path in `cells` cells, cut from the middle: its start (`~/` or `/`)
/// and as many of its last parts as fit, `~/P…/i3tui-widgets/src`.
pub(crate) fn cut_path(path: &str, cells: u16) -> String {
    if width(path).get() <= cells {
        return path.to_owned();
    }
    let parts: Vec<&str> = path.split('/').collect();
    let head = parts.first().copied().unwrap_or("");
    let second = parts.get(1).copied().unwrap_or("");
    // The first letter of the part after the start, so it says where.
    let lead = format!("{head}/{}…", second.chars().next().unwrap_or(' '));
    let mut tail = String::new();
    for part in parts.iter().skip(2).rev() {
        let next = if tail.is_empty() {
            (*part).to_owned()
        } else {
            format!("{part}/{tail}")
        };
        if width(&lead).get() + 1 + width(&next).get() > cells {
            break;
        }
        tail = next;
    }
    if tail.is_empty() {
        return cut_middle(path, cells);
    }
    format!("{lead}/{tail}")
}

/// Draws `text` at `x`, `y` in `room` cells in `style`, the byte ranges
/// `marks` in `hit`. Gives the cells written.
#[allow(clippy::too_many_arguments)]
pub(crate) fn put_marked(
    buf: &mut Buffer,
    area: Rect,
    (x, y): (u16, u16),
    text: &str,
    room: u16,
    style: Style,
    marks: &[(usize, usize)],
    hit: Style,
) -> u16 {
    let used = put(buf, area, x, y, text, room, style);
    mark(buf, area, (x, y), text, used, marks, hit);
    used
}

/// Lays `hit` over the byte ranges `marks` of `text`, drawn at `x`, `y`
/// in `used` cells.
pub(crate) fn mark(
    buf: &mut Buffer,
    area: Rect,
    (x, y): (u16, u16),
    text: &str,
    used: u16,
    marks: &[(usize, usize)],
    hit: Style,
) {
    for (start, end) in marks {
        let (Some(before), Some(part)) = (text.get(..*start), text.get(*start..*end)) else {
            continue;
        };
        let from = width(before).get();
        if from >= used {
            continue;
        }
        let wide = width(part).get().min(used - from);
        let at = Rect::new(x + from, y, wide, 1).intersection(area);
        buf.set_style(at.intersection(buf.area), hit);
    }
}

/// What a search's matches are drawn in: orange, bold.
pub(crate) fn hit_style(skin: &Skin) -> Style {
    skin.ink(skin.role(Role::Indicator))
        .patch(crate::base::bold())
}

/// A view's first row, kept as you left it.
///
/// A frame at another size with the cursor where it was shows what fits
/// there and keeps the view as it was, so a resize there and back shows
/// the same rows. Only a move of the cursor, or a frame at the size the
/// view was kept at, keeps a new one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scroll {
    /// The first row as kept.
    kept: usize,
    /// The cursor, and the rows and how many there were, when it was kept.
    kept_for: Option<((usize, usize), (usize, usize))>,
    /// The first row last drawn.
    shown: usize,
}

impl Scroll {
    /// The row the view starts at so the cursor's row `at` shows in
    /// `rows` of `total` rows, moved from the kept one only as far as it
    /// must.
    pub(crate) fn view(&mut self, at: usize, rows: usize, total: usize) -> usize {
        self.view_of((at, 0), at, rows, total)
    }

    /// [`Scroll::view`] for rows that wrap, where the cursor's row moves
    /// with the width: `cursor` is where it is in the text.
    pub(crate) fn view_of(
        &mut self,
        cursor: (usize, usize),
        at: usize,
        rows: usize,
        total: usize,
    ) -> usize {
        let top = in_view(self.kept, at, rows, total);
        let size = (rows, total);
        if self
            .kept_for
            .is_none_or(|(was, kept_size)| was != cursor || kept_size == size)
        {
            self.kept = top;
            self.kept_for = Some((cursor, size));
        }
        self.shown = top;
        top
    }

    /// The first row last drawn, where a click or the wheel counts from.
    pub(crate) fn top(&self) -> usize {
        self.shown
    }

    /// Starts the view at `top`, kept at the next frame.
    pub(crate) fn set(&mut self, top: usize) {
        self.kept = top;
        self.shown = top;
        self.kept_for = None;
    }
}

/// The row the view starts at so `at` shows in `rows` rows, moved from
/// `top` only as far as it must. Never stored back: a view that keeps its
/// first row keeps it in a [`Scroll`].
pub(crate) fn in_view(top: usize, at: usize, rows: usize, total: usize) -> usize {
    let rows = rows.max(1);
    let mut top = top.min(total.saturating_sub(rows));
    if at < top {
        top = at;
    } else if at >= top + rows {
        top = at + 1 - rows;
    }
    top
}

#[cfg(test)]
mod tests {
    use super::{thumb, thumb_in};

    #[test]
    fn a_thumb_fits_any_bar_however_small() {
        assert_eq!(thumb_in(10, 3, 2, 0), None);
        assert_eq!(thumb_in(10, 3, 20, 4), None);
        assert_eq!(thumb_in(100, 99, 5, 1), Some((0, 1)));
        assert_eq!(thumb(usize::MAX, usize::MAX, 3), Some((2, 1)));
        for cells in 1..12 {
            for first in 0..40 {
                let (at, len) = thumb_in(40, first, 7, cells).unwrap_or((0, 0));
                assert!(len >= 1 && at + len <= cells, "{cells} {first}");
            }
        }
    }
}
