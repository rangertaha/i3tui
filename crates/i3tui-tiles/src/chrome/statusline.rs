//! The status line, as lualine draws nvim's: the mode in its colour at
//! the left end, where the pane is in the tiling (`1>1>3`), its program
//! and where its cursor is at the right (`statusline mode | program
//! position`). The config names the segments and their order; more are
//! there (`git path status | keys host percent`).
//!
//! By default it is the screen's own ([`draw_screen`]), across its foot
//! on the bar's band, the command line on the row below: the mode written
//! whole on a wide screen, its first letter on a narrow one. A pane's own
//! (`statusbars focused`) is drawn on no colour, the mode's first letter
//! alone; every other pane keeps the row blank. A pane's is the command
//! line too: `:` types over it, a message shows on it, Esc gives it back.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::hosted::Hosted;
use crate::config::{Segment, StatusLine};
use crate::theme::Theme;
use i3tui_components::{Ground, Segment as Seg, Tint};
use i3tui_kernel::Element;

/// What a pane's status line can show, each part as its pane gives it.
#[derive(Debug, Default, Clone)]
pub(crate) struct Parts {
    /// The mode's word and its chip's style.
    pub(crate) mode: Option<(String, Style)>,
    /// The branch, and the changes: added, changed, deleted.
    pub(crate) git: Option<crate::git::Git>,
    /// The directory, home as `~`.
    pub(crate) path: Option<String>,
    /// Where the pane is in the tiling: `1>1>3`.
    pub(crate) pane: Option<String>,
    /// What the pane says about itself.
    pub(crate) status: Option<String>,
    /// The keys likely next: key, title.
    pub(crate) keys: Vec<(String, String)>,
    /// The program or title.
    pub(crate) program: Option<String>,
    /// The host, when not this one.
    pub(crate) host: Option<String>,
    /// Where the cursor is.
    pub(crate) position: Option<String>,
    /// The host's or plugins' own segments, by name.
    pub(crate) own: Vec<(String, String)>,
}

impl Parts {
    /// One segment as the `StatusLine` shows it, empty when it has nothing
    /// to show; the mode `whole` (`Command`), else its first letter.
    fn segment(&self, segment: &Segment, whole: bool, theme: &Theme) -> Seg {
        let chip = Tint::Chip(
            self.mode
                .as_ref()
                .and_then(|(_, style)| style.bg)
                .unwrap_or_else(|| theme.focused.colour()),
        );
        let one = |text: Option<&str>, tint| {
            text.filter(|text| !text.is_empty())
                .map_or_else(Seg::new, |text| Seg::text(text, tint))
        };
        match segment {
            Segment::Mode => self.mode.iter().fold(Seg::new(), |seg, (word, _)| {
                let word = if whole { titled(word) } else { initials(word) };
                seg.strong(format!(" {word} "), chip)
            }),
            Segment::Git => self.git.as_ref().map_or_else(Seg::new, |git| {
                let mut seg = Seg::new().add(format!("  {} ", git.branch), Tint::Text);
                for (count, sign, colour) in [
                    (git.added, '+', theme.ok),
                    (git.changed, '~', theme.warning),
                    (git.deleted, '-', theme.danger),
                ] {
                    if count > 0 {
                        seg = seg.add(format!("{sign}{count} "), Tint::Colour(colour.colour()));
                    }
                }
                seg
            }),
            Segment::Path => one(self.path.as_deref(), Tint::Text),
            Segment::Pane => one(self.pane.as_deref(), Tint::Text),
            Segment::Status => one(self.status.as_deref(), Tint::Plain),
            Segment::Keys => self.keys.iter().fold(Seg::new(), |seg, (keys, title)| {
                seg.strong(
                    format!(" {}", super::frame::key_text(keys)),
                    Tint::Colour(theme.focused.colour()),
                )
                .add(format!(" {title} "), Tint::Plain)
            }),
            Segment::Program => one(self.program.as_deref(), Tint::Plain),
            Segment::Host => one(
                self.host
                    .as_deref()
                    .map(|host| format!("@{host}"))
                    .as_deref(),
                Tint::Colour(theme.info.colour()),
            ),
            Segment::Position => one(self.position.as_deref(), chip),
            Segment::Percent => one(
                self.position
                    .as_deref()
                    .and_then(|place| place.split_whitespace().find(|word| word.ends_with('%'))),
                chip,
            ),
            Segment::Own(name) => one(
                self.own
                    .iter()
                    .find(|(named, _)| named == name)
                    .map(|(_, text)| text.as_str()),
                Tint::Text,
            ),
        }
    }
}

/// The mode's chip as the status line shows it: each word's first
/// letter (`C` for COMMAND, `V › S` for VISUAL › SCROLL).
pub(crate) fn initials(word: &str) -> String {
    word.split(' ')
        .map(|part| part.chars().next().map(String::from).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The mode's word as a wide status line writes it, each word's first
/// letter alone a capital (`Command`, `Visual › Scroll`).
pub(crate) fn titled(word: &str) -> String {
    word.split(' ')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first
                    .to_uppercase()
                    .chain(chars.flat_map(char::to_lowercase))
                    .collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// How wide the screen's status line is at least for the mode to be
/// written whole.
pub(crate) const WHOLE_MODE: u16 = 100;

/// The status line's components, kept between frames.
pub(crate) type LineHost = std::cell::RefCell<Option<Hosted<LineView>>>;

/// Draws a pane's status line on `line`, on the terminal's own
/// background: the left's segments from the left edge, the right's up to
/// the right edge, the right giving way first.
pub(crate) fn draw(
    host: &LineHost,
    buf: &mut Buffer,
    line: Rect,
    (shows, parts): (&StatusLine, &Parts),
    theme: &Theme,
) {
    draw_on(
        host,
        buf,
        line,
        (shows, parts),
        (Ground::Clear, false),
        theme,
    );
}

/// Draws the screen's status line on `line`, as nvim's: on the bar's
/// band, the mode written whole when the line is [`WHOLE_MODE`] wide.
pub(crate) fn draw_screen(
    host: &LineHost,
    buf: &mut Buffer,
    line: Rect,
    (shows, parts): (&StatusLine, &Parts),
    theme: &Theme,
) {
    let whole = line.width >= WHOLE_MODE;
    draw_on(host, buf, line, (shows, parts), (Ground::Bar, whole), theme);
}

/// Draws the screen's status line at the right end of `row`, the command
/// line's own (`statusbars line`), in what the `need` cells at the left
/// leave: its segments left out one at a time, the first first, the mode
/// last and only for what is `typed`. Gives the cells left of it.
pub(crate) fn draw_right(
    host: &LineHost,
    buf: &mut Buffer,
    row: Rect,
    (shows, parts): (&StatusLine, &Parts),
    (need, typed): (u16, bool),
    theme: &Theme,
) -> Rect {
    let row = row.intersection(buf.area);
    if row.is_empty() {
        return row;
    }
    blank(buf, row, theme.on_bar());
    let whole = row.width >= WHOLE_MODE;
    let mut segs: Vec<(bool, Seg)> = shows
        .left
        .iter()
        .chain(&shows.right)
        .map(|segment| {
            let seg = parts.segment(segment, whole, theme);
            (*segment == Segment::Mode, seg)
        })
        .filter(|(_, seg)| seg.width() > 0)
        .collect();
    let wide = |segs: &[(bool, Seg)]| segs.iter().map(|(_, seg)| seg.width()).sum::<usize>();
    let room = usize::from(row.width.saturating_sub(need));
    while wide(&segs) > room {
        if let Some(at) = segs.iter().position(|(mode, _)| !mode) {
            segs.remove(at);
        } else {
            // The mode alone: what is typed takes its cells, a message
            // is cut before it.
            if typed || wide(&segs) > usize::from(row.width) {
                segs.clear();
            }
            break;
        }
    }
    let width = u16::try_from(wide(&segs)).unwrap_or(row.width);
    let left = Rect {
        width: row.width - width,
        ..row
    };
    if width > 0 {
        let view = LineView {
            left: Vec::new(),
            right: segs.into_iter().map(|(_, seg)| seg).collect(),
            ground: Ground::Bar,
        };
        let at = Rect::new(left.right(), row.y, width, 1);
        draw_view(host, buf, at, view, theme);
    }
    left
}

/// Draws a status line on `line`, on `ground`, the mode whole or not.
fn draw_on(
    host: &LineHost,
    buf: &mut Buffer,
    line: Rect,
    (shows, parts): (&StatusLine, &Parts),
    (ground, whole): (Ground, bool),
    theme: &Theme,
) {
    let line = line.intersection(buf.area);
    if line.is_empty() {
        return;
    }
    let segments = |list: &[Segment]| -> Vec<Seg> {
        list.iter()
            .map(|segment| parts.segment(segment, whole, theme))
            .collect()
    };
    let view = LineView {
        left: segments(&shows.left),
        right: segments(&shows.right),
        ground,
    };
    draw_view(host, buf, line, view, theme);
}

/// Draws `view` on `line`.
fn draw_view(host: &LineHost, buf: &mut Buffer, line: Rect, view: LineView, theme: &Theme) {
    // What marks the row (the underline of the edge the next pane opens
    // at) stays: the line is drawn over it.
    let marks: Vec<(u16, Option<ratatui::style::Color>)> = (line.x..line.right())
        .filter(|x| buf[(*x, line.y)].modifier.contains(Modifier::UNDERLINED))
        .map(|x| (x, Some(buf[(x, line.y)].underline_color)))
        .collect();
    let mut host = host.borrow_mut();
    let host = match host.as_mut() {
        Some(host) => {
            host.set(view);
            host
        }
        None => host.insert(Hosted::new(LineView::tree, view).opaque()),
    };
    host.draw(line, theme, false, buf);
    for (x, colour) in marks {
        let cell = &mut buf[(x, line.y)];
        cell.modifier.insert(Modifier::UNDERLINED);
        if let Some(colour) = colour {
            cell.underline_color = colour;
        }
    }
}

/// What a status line shows.
#[derive(Clone, PartialEq)]
pub(crate) struct LineView {
    left: Vec<Seg>,
    right: Vec<Seg>,
    ground: Ground,
}

impl LineView {
    fn tree(&self, _: &super::hosted::Outbox<()>) -> Element {
        let line = self.left.iter().fold(
            i3tui_components::StatusLine::new().ground(self.ground),
            |line, seg| line.left(seg.clone()),
        );
        self.right
            .iter()
            .fold(line, |line, seg| line.right(seg.clone()))
            .into()
    }
}

/// Blanks `line` in `style`, keeping what marks it (the underline of
/// the edge the next pane opens at).
fn blank(buf: &mut Buffer, line: Rect, style: Style) {
    for x in line.x..line.x + line.width {
        buf[(x, line.y)].set_symbol(" ");
    }
    buf.set_style(line, style);
}

/// Blanks `line`, a pane's status line while it has not the focus: it
/// keeps the row (the focus moving never resizes a program), shows
/// nothing, and lets the terminal's background through.
pub(crate) fn draw_hidden(buf: &mut Buffer, line: Rect) {
    let line = line.intersection(buf.area);
    if line.is_empty() {
        return;
    }
    blank(buf, line, Style::reset());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(buf: &Buffer, w: u16) -> String {
        (0..w).map(|x| buf[(x, 0)].symbol().to_owned()).collect()
    }

    /// Every segment i3tui has, as the config would name them.
    fn full() -> StatusLine {
        StatusLine {
            left: vec![Segment::Mode, Segment::Git, Segment::Path, Segment::Status],
            right: vec![
                Segment::Keys,
                Segment::Program,
                Segment::Host,
                Segment::Position,
            ],
        }
    }

    fn parts() -> Parts {
        Parts {
            mode: Some(("COMMAND".to_owned(), Style::default())),
            git: Some(crate::git::Git {
                branch: "main".to_owned(),
                added: 1,
                changed: 4,
                deleted: 2,
            }),
            path: Some("~/Projects/imux".to_owned()),
            program: Some("zsh".to_owned()),
            position: Some("42% 12:4".to_owned()),
            ..Parts::default()
        }
    }

    #[test]
    fn the_left_from_the_left_edge_the_right_up_to_the_right_edge() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 70, 1));
        let area = buf.area;
        draw(
            &LineHost::default(),
            &mut buf,
            area,
            (&full(), &parts()),
            &Theme::default(),
        );
        let line = text(&buf, 70);
        assert!(
            line.starts_with(" C   main +1 ~4 -2  ~/Projects/imux"),
            "{line:?}"
        );
        assert!(line.ends_with(" zsh  42% 12:4 "), "{line:?}");
    }

    #[test]
    fn the_right_gives_way_first_the_mode_last() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 22, 1));
        let area = buf.area;
        draw(
            &LineHost::default(),
            &mut buf,
            area,
            (&full(), &parts()),
            &Theme::default(),
        );
        let line = text(&buf, 22);
        assert!(line.starts_with(" C "), "{line:?}");
        assert!(
            line.ends_with(" 42% 12:4 "),
            "the place kept last: {line:?}"
        );
        assert!(!line.contains("zsh"), "{line:?}");
    }

    #[test]
    fn the_screen_s_line_writes_the_mode_whole_when_wide_and_where_the_pane_is() {
        // The pane's place is left out by default.
        let with_pane = StatusLine {
            left: vec![Segment::Mode, Segment::Pane],
            ..StatusLine::default()
        };
        let parts = Parts {
            pane: Some("1>1>3".to_owned()),
            position: Some("1:1".to_owned()),
            ..parts()
        };
        let theme = Theme::default();
        let mut buf = Buffer::empty(Rect::new(0, 0, 120, 1));
        let area = buf.area;
        draw_screen(
            &LineHost::default(),
            &mut buf,
            area,
            (&StatusLine::default(), &parts),
            &theme,
        );
        let line = text(&buf, 120);
        assert!(line.starts_with(" Command   "), "{line:?}");
        assert!(!line.contains("1>1>3"), "{line:?}");
        assert!(line.ends_with(" zsh  1:1 "), "{line:?}");
        // On the bar's band, not the terminal's background.
        assert_eq!(buf[(60, 0)].bg, theme.on_bar().bg.unwrap_or_default());
        // Narrow: the mode's first letter.
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 1));
        let area = buf.area;
        draw_screen(
            &LineHost::default(),
            &mut buf,
            area,
            (&with_pane, &parts),
            &theme,
        );
        assert!(
            text(&buf, 40).starts_with(" C  1>1>3 "),
            "{:?}",
            text(&buf, 40)
        );
        assert_eq!(titled("VISUAL › SCROLL"), "Visual › Scroll");
    }

    #[test]
    fn the_mode_shows_by_its_first_letter_on_no_colour_of_the_line_s_own() {
        assert_eq!(initials("COMMAND"), "C");
        assert_eq!(initials("VISUAL › SCROLL"), "V › S");
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 1));
        let area = buf.area;
        draw(
            &LineHost::default(),
            &mut buf,
            area,
            (&full(), &parts()),
            &Theme::default(),
        );
        let path = buf[(20, 0)].clone();
        assert_eq!(path.bg, ratatui::style::Color::Reset, "{path:?}");
    }

    #[test]
    fn a_status_line_without_the_focus_is_hidden_its_row_kept_blank() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 20, 1));
        buf.set_string(
            0,
            0,
            "something",
            Style::default().bg(ratatui::style::Color::Red),
        );
        let area = buf.area;
        draw_hidden(&mut buf, area);
        assert_eq!(text(&buf, 20), " ".repeat(20));
        assert_eq!(buf[(0, 0)].bg, ratatui::style::Color::Reset);
    }
}
