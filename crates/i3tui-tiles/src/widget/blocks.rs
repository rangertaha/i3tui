//! The parts of a terminal that shows its commands in blocks: a command's
//! head, a rule with labels, the box a command is typed in, and its
//! completions.
//!
//! Each is given what it shows and draws it, keeping nothing, so a pane
//! with many blocks in view makes them afresh every frame. The pane has
//! the keys and the text.
//!
//! ```
//! use std::time::Duration;
//! use i3tui_tiles::theme::Theme;
//! use i3tui_tiles::widget::blocks::{BlockHead, Status};
//! use ratatui::{buffer::Buffer, layout::Rect};
//!
//! let area = Rect::new(0, 0, 40, 1);
//! let mut buf = Buffer::empty(area);
//! BlockHead::new("cargo test", Status::Failed(Some(101), Some(Duration::from_millis(3200))))
//!     .place("~/src")
//!     .draw(area, &mut buf, &Theme::default());
//! ```

use std::borrow::Cow;
use std::time::Duration;

use i3tui_text::cells::{CellStr, width};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};

use crate::text::{cells, clear, put};
use crate::theme::{Glyphs, Theme};

/// The cells a mark and the space after it take.
const MARK: u16 = 2;

/// The fewest cells a command keeps beside its status.
const LEAST: usize = 8;

/// `unicode`, or `ascii` where the theme's glyphs are.
fn either(theme: &Theme, unicode: &'static str, ascii: &'static str) -> &'static str {
    if theme.glyphs == Glyphs::ASCII {
        ascii
    } else {
        unicode
    }
}

/// How a command is getting on, or how it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Running, for this long.
    Running(Duration),
    /// It ended with 0, after this long if that's known.
    Ok(Option<Duration>),
    /// It failed, with this code if it has one, after this long if that's
    /// known.
    Failed(Option<i32>, Option<Duration>),
    /// It ended and no code is known.
    Ended(Option<Duration>),
}

impl Status {
    /// It in words: `✓ 1.2s`, `✗ 101 · 3.4s`. The mark tells the states
    /// apart without colour.
    #[must_use]
    pub fn text(self, theme: &Theme) -> String {
        let (mark, code, time) = match self {
            Self::Running(time) => {
                let mark = either(theme, "…", "~");
                return format!("{mark} running {}", time_text(time));
            }
            Self::Ok(time) => (either(theme, "✓", "ok"), None, time),
            Self::Failed(code, time) => (either(theme, "✗", "x"), code, time),
            Self::Ended(time) => (either(theme, "·", "-"), None, time),
        };
        let mut text = mark.to_owned();
        if let Some(code) = code {
            text = format!("{text} {code}");
        }
        if let Some(time) = time {
            let gap = if code.is_some() {
                either(theme, " · ", ", ")
            } else {
                " "
            };
            text = format!("{text}{gap}{}", time_text(time));
        }
        text
    }

    /// Its colour.
    fn style(self, theme: &Theme) -> Style {
        match self {
            Self::Running(_) => theme.warning.into(),
            Self::Ok(_) => theme.ok.into(),
            Self::Failed(..) => theme.danger.into(),
            Self::Ended(_) => theme.dim(),
        }
    }
}

/// A time as a status says it: `340ms`, `1.2s`, `3m05s`, `2h07m`.
fn time_text(time: Duration) -> String {
    let (ms, secs) = (time.as_millis(), time.as_secs());
    match secs {
        0 => format!("{ms}ms"),
        1..60 => format!("{secs}.{}s", ms % 1000 / 100),
        60..3600 => format!("{}m{:02}s", secs / 60, secs % 60),
        _ => format!("{}h{:02}m", secs / 3600, secs / 60 % 60),
    }
}

/// The row over a command's output: a mark and the command at the left,
/// where it ran and its [`Status`] at the right.
///
/// In a narrow row the place goes first, then the command is cut, and the
/// status goes last, when it would leave the command under eight cells.
#[derive(Debug, Clone)]
pub struct BlockHead<'a> {
    command: &'a str,
    place: &'a str,
    status: Status,
    folded: bool,
    picked: bool,
}

impl<'a> BlockHead<'a> {
    /// The head of `command`. A line's end in it shows as `↵`.
    #[must_use]
    pub const fn new(command: &'a str, status: Status) -> Self {
        Self {
            command,
            place: "",
            status,
            folded: false,
            picked: false,
        }
    }

    /// Where it ran, before the status.
    #[must_use]
    pub const fn place(mut self, place: &'a str) -> Self {
        self.place = place;
        self
    }

    /// Its output is folded away: the mark is `▸`, not `❯`.
    #[must_use]
    pub const fn folded(mut self, folded: bool) -> Self {
        self.folded = folded;
        self
    }

    /// It's the block picked: the whole row as a selected one.
    #[must_use]
    pub const fn picked(mut self, picked: bool) -> Self {
        self.picked = picked;
        self
    }

    /// Draws it on the first row of `area`.
    pub fn draw(&self, area: Rect, buf: &mut Buffer, theme: &Theme) {
        if area.is_empty() {
            return;
        }
        let row = Rect { height: 1, ..area };
        // Picked, all of it is in the selection's colours: its own might
        // not read on that ground.
        let style = |own: Style| {
            if self.picked {
                theme.selected_row()
            } else {
                own
            }
        };
        clear(buf, row);
        buf.set_style(row.intersection(buf.area), style(theme.plain()));

        let command: Cow<'_, str> = if self.command.contains('\n') {
            Cow::Owned(self.command.replace('\n', either(theme, "↵", "\\n")))
        } else {
            Cow::Borrowed(self.command)
        };
        let command = CellStr::new(&command);
        let room = usize::from(row.width.saturating_sub(MARK));
        let wide = usize::from(command.width().get());

        // A cell each side of what's at the right.
        let status = format!(" {} ", self.status.text(theme));
        let status_wide = usize::from(width(&status).get());
        let place = if self.place.is_empty() {
            String::new()
        } else {
            format!(" {} ", self.place)
        };
        let place_wide = usize::from(width(&place).get());
        let shows_status = wide.min(LEAST) + status_wide <= room;
        let shows_place = !place.is_empty() && wide + place_wide + status_wide <= room;

        let mark = if self.folded {
            theme.glyphs.folded
        } else {
            either(theme, "❯", theme.glyphs.open)
        };
        let bold = |style: Style| style.add_modifier(Modifier::BOLD);
        let accent = style(theme.focused.into());
        put(buf, row.x, row.y, mark, 1, bold(accent));
        let left = room - if shows_status { status_wide } else { 0 };
        let (x, plain) = (row.x + MARK.min(row.width), style(theme.plain()));
        put(buf, x, row.y, command.fit(left), left, bold(plain));
        if shows_status {
            let x = row.right() - cells(status_wide);
            let colour = style(self.status.style(theme));
            put(buf, x, row.y, &status, status_wide, colour);
            if shows_place {
                let x = x - cells(place_wide);
                put(buf, x, row.y, &place, place_wide, style(theme.dim()));
            }
        }
    }
}

/// A line across with a label at its left and one at its right. In a
/// narrow row the right one has the room it needs and the left is cut.
#[derive(Debug, Clone, Copy, Default)]
pub struct LabelledRule<'a> {
    left: &'a str,
    right: &'a str,
}

impl<'a> LabelledRule<'a> {
    /// A rule with `left` and `right` on it, either empty for none.
    #[must_use]
    pub const fn new(left: &'a str, right: &'a str) -> Self {
        Self { left, right }
    }

    /// Draws it on the first row of `area`.
    pub fn draw(&self, area: Rect, buf: &mut Buffer, theme: &Theme) {
        if area.is_empty() {
            return;
        }
        let row = Rect { height: 1, ..area };
        clear(buf, row);
        let line = either(theme, "─", "-").repeat(usize::from(row.width));
        let across = usize::from(row.width);
        let stroke = theme.plain().patch(Theme::coloured(theme.unfocused));
        put(buf, row.x, row.y, &line, across, stroke);
        // A cell of the line at each end.
        let mut room = across.saturating_sub(2);
        if !self.right.is_empty() {
            let text = CellStr::new(self.right).fit(room.saturating_sub(2));
            let wide = usize::from(text.width().get()) + 2;
            if wide > 2 && wide <= room {
                let x = row.right() - 1 - cells(wide);
                put(buf, x, row.y, format!(" {text} "), wide, theme.dim());
                room = room.saturating_sub(wide + 1);
            }
        }
        if !self.left.is_empty() && room > 4 {
            let text = CellStr::new(self.left).fit(room - 2);
            let info = theme.info.into();
            put(buf, row.x + 1, row.y, format!(" {text} "), room, info);
        }
    }
}

/// The box a command is typed in: a mark, then its lines, the later ones
/// in line with the first. The pane has the text and its keys; this draws
/// what it's given and says where the cursor is.
#[derive(Debug, Clone)]
pub struct PromptBox<'a> {
    lines: Vec<&'a str>,
    cursor: (u16, u16),
    reading: bool,
    hint: Option<&'a str>,
}

impl<'a> PromptBox<'a> {
    /// A box of `lines`, each a row, already wrapped to the width that
    /// [`PromptBox::room`] gives. The cursor is at the start.
    #[must_use]
    pub fn new(lines: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            lines: lines.into_iter().collect(),
            cursor: (0, 0),
            reading: false,
            hint: None,
        }
    }

    /// The cells a line has in a box `width` wide.
    #[must_use]
    pub const fn room(width: u16) -> u16 {
        width.saturating_sub(MARK)
    }

    /// The cursor's line and its column in it, in cells.
    #[must_use]
    pub const fn cursor(mut self, row: u16, col: u16) -> Self {
        self.cursor = (row, col);
        self
    }

    /// What's typed goes to a program that's reading, not to the shell:
    /// the mark is `↳`, not `❯`.
    #[must_use]
    pub const fn reading(mut self, reading: bool) -> Self {
        self.reading = reading;
        self
    }

    /// `hint`, muted, in place of the text: that the input is hidden, say.
    #[must_use]
    pub const fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Draws it in `area` and gives the cursor's cell, none with no room
    /// for it. With more lines than rows, those round the cursor show.
    pub fn draw(&self, area: Rect, buf: &mut Buffer, theme: &Theme) -> Option<Position> {
        if area.is_empty() {
            return None;
        }
        clear(buf, area);
        buf.set_style(area.intersection(buf.area), theme.plain());
        let (row, col) = self.cursor;
        let first = row.saturating_sub(area.height - 1);
        if first == 0 {
            let (mark, colour) = if self.reading {
                (either(theme, "↳", "?"), theme.warning)
            } else {
                (either(theme, "❯", ">"), theme.focused)
            };
            let style = Style::from(colour).add_modifier(Modifier::BOLD);
            put(buf, area.x, area.y, mark, 1, style);
        }
        let (x, room) = (
            area.x + MARK.min(area.width),
            usize::from(Self::room(area.width)),
        );
        if let Some(hint) = self.hint {
            let hint = CellStr::new(hint).fit(room);
            put(buf, x, area.y, hint, room, theme.dim());
        } else {
            let shown = self.lines.iter().skip(usize::from(first));
            for (y, line) in (area.y..area.bottom()).zip(shown) {
                put(buf, x, y, line, room, theme.plain());
            }
        }
        (room > 0).then(|| {
            let last = area.right() - 1;
            Position::new(x.saturating_add(col).min(last), area.y + row - first)
        })
    }
}

/// The words a line can be completed with, over the bottom of an area: a
/// window of them round the one it has now, that one selected.
#[derive(Debug, Clone, Copy)]
pub struct Completions<'a, S> {
    words: &'a [S],
    at: usize,
    rows: u16,
}

impl<'a, S: AsRef<str>> Completions<'a, S> {
    /// `words`, the one at `at` selected, eight rows of them at most.
    #[must_use]
    pub const fn new(words: &'a [S], at: usize) -> Self {
        Self { words, at, rows: 8 }
    }

    /// At most `rows` rows.
    #[must_use]
    pub const fn rows(mut self, rows: u16) -> Self {
        self.rows = rows;
        self
    }

    /// Draws them on the last rows of `area`, in line with what's typed
    /// in a [`PromptBox`] under it. Gives the cells they cover and the
    /// first word shown, for a click on one; none with nothing to show.
    pub fn draw(&self, area: Rect, buf: &mut Buffer, theme: &Theme) -> Option<(Rect, usize)> {
        let rows = usize::from(self.rows.min(area.height)).min(self.words.len());
        if rows == 0 || area.width == 0 {
            return None;
        }
        let at = self.at.min(self.words.len() - 1);
        let first = at.saturating_sub(rows / 2).min(self.words.len() - rows);
        let shown = &self.words[first..first + rows];
        let widest = shown.iter().map(|word| width(word.as_ref()).get()).max();
        // A cell each side of the word.
        let wide = widest.unwrap_or(0).saturating_add(2).min(area.width);
        let height = cells(rows);
        let menu = Rect::new(
            area.x + MARK.min(area.width - wide),
            area.bottom() - height,
            wide,
            height,
        );
        clear(buf, menu);
        for ((n, word), y) in shown.iter().enumerate().zip(menu.y..) {
            let style = if first + n == at {
                theme.selected_row()
            } else {
                Style::from(theme.text).patch(theme.bar)
            };
            let row = Rect::new(menu.x, y, menu.width, 1);
            buf.set_style(row.intersection(buf.area), style);
            let room = usize::from(wide.saturating_sub(2));
            let word = CellStr::new(word.as_ref()).fit(room);
            put(buf, menu.x + 1, y, word, room, style);
        }
        Some((menu, first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `draw` leaves on a screen of `width` by `height`.
    fn drawn(
        width: u16,
        height: u16,
        draw: impl FnOnce(Rect, &mut Buffer),
    ) -> (Vec<String>, Buffer) {
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        draw(area, &mut buf);
        let rows = (0..height)
            .map(|y| (0..width).map(|x| buf[(x, y)].symbol()).collect())
            .collect();
        (rows, buf)
    }

    fn head(width: u16, head: &BlockHead<'_>) -> String {
        drawn(width, 1, |area, buf| {
            head.draw(area, buf, &Theme::default());
        })
        .0
        .remove(0)
    }

    const SECOND: Option<Duration> = Some(Duration::from_millis(1250));

    /// `left` and `right` at the ends of a row of `width`.
    fn spread(left: &str, right: &str, width: usize) -> String {
        let gap = cells(width) - super::width(left).get() - super::width(right).get();
        format!("{left}{}{right}", " ".repeat(usize::from(gap)))
    }

    #[test]
    fn a_head_says_how_the_command_ended() {
        for (status, right) in [
            (Status::Ok(SECOND), "~/src  ✓ 1.2s "),
            (Status::Failed(Some(2), SECOND), "~/src  ✗ 2 · 1.2s "),
            (Status::Failed(None, SECOND), "~/src  ✗ 1.2s "),
            (Status::Ended(None), "~/src  · "),
            (
                Status::Running(Duration::from_secs(65)),
                "~/src  … running 1m05s ",
            ),
        ] {
            let row = head(34, &BlockHead::new("make", status).place("~/src"));
            assert_eq!(row, spread("❯ make", right, 34));
        }
    }

    #[test]
    fn a_narrow_head_loses_its_place_then_the_command_s_end_then_the_status() {
        let long = BlockHead::new("cargo test --workspace", Status::Ok(SECOND)).place("~/src");
        let whole = "❯ cargo test --workspace ~/src  ✓ 1.2s ";
        assert_eq!(head(39, &long), whole);
        assert_eq!(
            head(38, &long),
            spread("❯ cargo test --workspace", "✓ 1.2s ", 38)
        );
        assert_eq!(head(20, &long), "❯ cargo tes… ✓ 1.2s ");
        assert_eq!(head(17, &long), "❯ cargo test --w…");
        for width in 0..4 {
            head(width, &long);
        }
    }

    #[test]
    fn a_head_folds_and_shows_the_ends_of_its_lines() {
        let two = BlockHead::new("for i in a b\ndo", Status::Ok(None)).folded(true);
        assert_eq!(head(24, &two), "▸ for i in a b↵do     ✓ ");
    }

    #[test]
    fn a_picked_head_shows_without_colour_too() {
        let theme = Theme::default().without_colour();
        let picked = BlockHead::new("ls", Status::Failed(Some(1), None)).picked(true);
        let (rows, buf) = drawn(12, 1, |area, buf| picked.draw(area, buf, &theme));
        assert_eq!(rows, ["❯ ls    ✗ 1 "]);
        assert!((0..12).all(|x| buf[(x, 0)].modifier.contains(Modifier::REVERSED)));
    }

    #[test]
    fn ascii_glyphs_leave_no_others_and_still_tell_the_states_apart() {
        let theme = Theme::default().with_glyphs(Glyphs::ASCII);
        let states = [
            Status::Running(Duration::ZERO),
            Status::Ok(None),
            Status::Failed(Some(1), SECOND),
            Status::Ended(None),
        ];
        let texts = states.map(|status| status.text(&theme));
        assert_eq!(texts, ["~ running 0ms", "ok", "x 1, 1.2s", "-"]);
        let (rows, _) = drawn(20, 4, |_, buf| {
            let row = |y| Rect::new(0, y, 20, 1);
            BlockHead::new("a\nb", states[2]).draw(row(0), buf, &theme);
            LabelledRule::new("here", "keys").draw(row(1), buf, &theme);
            PromptBox::new(["x"]).draw(row(2), buf, &theme);
            PromptBox::new(["x"])
                .reading(true)
                .draw(row(3), buf, &theme);
        });
        assert!(rows.concat().is_ascii(), "{rows:?}");
    }

    #[test]
    fn a_rule_keeps_its_right_label_and_cuts_the_left() {
        let rule = |width| {
            let rule = LabelledRule::new("~/src/i3tui", "Enter runs");
            drawn(width, 1, |area, buf| {
                rule.draw(area, buf, &Theme::default());
            })
            .0
            .remove(0)
        };
        assert_eq!(rule(32), "─ ~/src/i3tui ───── Enter runs ─");
        assert_eq!(rule(24), "─ ~/src/… ─ Enter runs ─");
        assert_eq!(rule(14), "─ Enter runs ─");
        assert_eq!(rule(3), "───");
        assert_eq!(rule(0), "");
    }

    #[test]
    fn a_box_lines_up_its_rows_and_says_where_the_cursor_is() {
        let mut at = None;
        let (rows, _) = drawn(12, 2, |area, buf| {
            at = PromptBox::new(["for x in y", "do"]).cursor(1, 2).draw(
                area,
                buf,
                &Theme::default(),
            );
        });
        assert_eq!(rows, ["❯ for x in y", "  do        "]);
        assert_eq!(at, Some(Position::new(4, 1)));
    }

    #[test]
    fn a_box_too_short_shows_the_lines_round_the_cursor() {
        let mut at = None;
        let (rows, _) = drawn(6, 2, |area, buf| {
            at = PromptBox::new(["a", "b", "c", "d"]).cursor(2, 1).draw(
                area,
                buf,
                &Theme::default(),
            );
        });
        assert_eq!(rows, ["  b   ", "  c   "]);
        assert_eq!(at, Some(Position::new(3, 1)));
    }

    #[test]
    fn a_hint_takes_the_text_s_place() {
        let mut at = None;
        let (rows, _) = drawn(12, 1, |area, buf| {
            at = PromptBox::new(["secret"])
                .reading(true)
                .hint("(hidden)")
                .draw(area, buf, &Theme::default());
        });
        assert_eq!(rows, ["↳ (hidden)  "]);
        assert_eq!(at, Some(Position::new(2, 0)));
    }

    #[test]
    fn a_box_with_no_room_has_no_cursor() {
        for (width, height) in [(0, 0), (1, 1), (2, 1)] {
            let mut at = Some(Position::ORIGIN);
            drawn(width, height, |area, buf| {
                at = PromptBox::new(["a"]).draw(area, buf, &Theme::default());
            });
            assert_eq!(at, None, "{width}x{height}");
        }
    }

    #[test]
    fn completions_show_a_window_round_the_one_chosen() {
        let words = ["one", "two", "three", "four", "five", "six"];
        let theme = Theme::default().without_colour();
        let menu = |at, rows| {
            let mut over = None;
            let (screen, buf) = drawn(12, 5, |area, buf| {
                over = Completions::new(&words, at)
                    .rows(rows)
                    .draw(area, buf, &theme);
            });
            let picked: Vec<u16> = (0..5)
                .filter(|&y| buf[(3, y)].modifier.contains(Modifier::REVERSED))
                .collect();
            (screen, picked, over)
        };
        let (screen, picked, over) = menu(3, 3);
        assert_eq!(
            screen[2..],
            ["   three    ", "   four     ", "   five     "]
        );
        assert_eq!(picked, [3]);
        assert_eq!(over, Some((Rect::new(2, 2, 7, 3), 2)));
        // At the ends the window stays on the words.
        assert_eq!(menu(0, 3).1, [2]);
        assert_eq!(menu(5, 3).1, [4]);
        assert_eq!(menu(99, 3).1, [4]);
        assert_eq!(menu(0, 0).2, None);
    }

    #[test]
    fn what_falls_off_the_screen_is_left_out() {
        let theme = Theme::default();
        let mut buf = Buffer::empty(Rect::new(0, 0, 10, 2));
        let off = Rect::new(6, 1, 20, 4);
        BlockHead::new("ls", Status::Ok(None)).draw(off, &mut buf, &theme);
        LabelledRule::new("a", "b").draw(off, &mut buf, &theme);
        PromptBox::new(["a", "b"]).draw(off, &mut buf, &theme);
        Completions::new(&["a"], 0).draw(off, &mut buf, &theme);
    }
}
