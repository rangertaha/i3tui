//! Status line: one row of segments, as nvim's lualine draws its own, some
//! from the left edge and some up to the right one. See
//! docs/components/status-line.md.

use i3tui_kernel::{Element, element};
use i3tui_theme::Variant;
use ratatui_core::style::Color;

use crate::base::{Common, common_options};

/// A row of segments: the left's from the left edge, the right's up to
/// the right edge. When they don't all fit, the right's first segments
/// give way, then the left's last is cut short; the left's first, a
/// mode say, always shows.
#[derive(Clone)]
pub struct StatusLine {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    left: Vec<Segment>,
    right: Vec<Segment>,
    ground: Ground,
}

/// What a status line is drawn on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ground {
    /// The theme's bar, its plain text muted: a screen's own status line.
    #[default]
    Bar,
    /// The terminal's own background, its plain text muted: a pane's.
    Clear,
}

/// How a piece of a segment is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    /// The line's own text: muted on a clear ground.
    Plain,
    /// The theme's text.
    Text,
    /// Text in a variant's colour.
    Ink(Variant),
    /// A block of a variant's colour.
    Block(Variant),
    /// Text in a colour of its own, as a config sets one.
    Colour(Color),
    /// A block of a colour of its own: a mode's chip in the mode's colour.
    Chip(Color),
}

/// A segment: pieces of text, each in its tint, shown or given way
/// together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    pieces: Vec<(String, Tint, bool)>,
}

impl Segment {
    /// An empty segment.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// One text, a space either side of it: `" main "`.
    #[must_use]
    pub fn text(text: impl AsRef<str>, tint: Tint) -> Self {
        Self::new().add(format!(" {} ", text.as_ref()), tint)
    }

    /// A piece of text, as it is.
    #[must_use]
    pub fn add(mut self, text: impl Into<String>, tint: Tint) -> Self {
        self.pieces.push((text.into(), tint, false));
        self
    }

    /// A piece of text, bold.
    #[must_use]
    pub fn strong(mut self, text: impl Into<String>, tint: Tint) -> Self {
        self.pieces.push((text.into(), tint, true));
        self
    }

    /// How many cells it takes.
    #[must_use]
    pub fn width(&self) -> usize {
        self.pieces
            .iter()
            .map(|(text, _, _)| i3tui_text::cells::width(text).count())
            .sum()
    }

    fn is_empty(&self) -> bool {
        self.pieces.iter().all(|(text, _, _)| text.is_empty())
    }
}

impl Default for StatusLine {
    fn default() -> Self {
        Self::new()
    }
}

impl StatusLine {
    /// An empty line on the bar's ground.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                left: Vec::new(),
                right: Vec::new(),
                ground: Ground::Bar,
            },
            common: Common::default(),
        }
    }

    /// A segment after the left's.
    #[must_use]
    pub fn left(mut self, segment: Segment) -> Self {
        if !segment.is_empty() {
            self.props.left.push(segment);
        }
        self
    }

    /// A segment after the right's.
    #[must_use]
    pub fn right(mut self, segment: Segment) -> Self {
        if !segment.is_empty() {
            self.props.right.push(segment);
        }
        self
    }

    /// What it's drawn on: the bar (by default) or the terminal's own.
    #[must_use]
    pub fn ground(mut self, ground: Ground) -> Self {
        self.props.ground = ground;
        self
    }

    common_options!();
}

impl From<StatusLine> for Element {
    fn from(line: StatusLine) -> Self {
        line.common.apply(element(imp::StatusLine, line.props))
    }
}

mod imp {
    use i3tui_kernel::{Canvas, Component, Cx, Draw, DrawCx, Element, Limits, Size, leaf};
    use i3tui_text::cells::CellStr;
    use i3tui_theme::Role;
    use ratatui_core::style::{Color, Style};

    use super::{Ground, Props, Segment, Tint};
    use crate::base::{Skin, bold};

    pub(super) struct StatusLine;

    impl Component for StatusLine {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            // Its plain text muted, on either ground.
            let ground = match p.ground {
                _ if skin.look.plain => Style::new(),
                Ground::Bar => Style::new()
                    .bg(skin.role(Role::Bar))
                    .fg(skin.role(Role::Muted)),
                Ground::Clear => Style::new().bg(Color::Reset).fg(skin.role(Role::Muted)),
            };
            let style = |tint: Tint, strong: bool| {
                let style = match tint {
                    Tint::Plain => ground,
                    Tint::Text => ground.patch(skin.text()),
                    Tint::Ink(variant) => ground.patch(skin.ink(skin.variant(variant))),
                    Tint::Block(variant) => skin.block(skin.variant(variant)),
                    Tint::Colour(colour) => ground.patch(skin.ink(colour)),
                    Tint::Chip(colour) => skin.block(colour),
                };
                if strong { style.patch(bold()) } else { style }
            };
            let pieces = |segments: &[Segment]| -> Vec<Vec<(String, Style)>> {
                segments
                    .iter()
                    .map(|segment| {
                        segment
                            .pieces
                            .iter()
                            .map(|(text, tint, strong)| (text.clone(), style(*tint, *strong)))
                            .collect()
                    })
                    .collect()
            };
            leaf(Row {
                left: pieces(&p.left),
                right: pieces(&p.right),
                ground,
            })
        }
    }

    /// The row as drawn: each segment's pieces in their styles.
    #[derive(Clone, PartialEq)]
    struct Row {
        left: Vec<Vec<(String, Style)>>,
        right: Vec<Vec<(String, Style)>>,
        ground: Style,
    }

    fn wide(pieces: &[(String, Style)]) -> usize {
        pieces
            .iter()
            .map(|(text, _)| CellStr::new(text).width().count())
            .sum()
    }

    impl Draw for Row {
        fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
            let area = c.area();
            c.style(area, self.ground);
            let total = usize::from(area.width);
            // The left's first always shows; the right gives way to it
            // and to the rest of the left up to a few cells.
            let left_wide: usize = self.left.iter().map(|pieces| wide(pieces)).sum();
            let least = left_wide.min(self.left.first().map_or(0, |pieces| wide(pieces)) + 8);
            let mut skip = 0;
            while skip < self.right.len()
                && least
                    + self.right[skip..]
                        .iter()
                        .map(|pieces| wide(pieces))
                        .sum::<usize>()
                    > total
            {
                skip += 1;
            }
            let right: Vec<&(String, Style)> = self.right[skip..].iter().flatten().collect();
            let right_wide: usize = right
                .iter()
                .map(|(text, _)| CellStr::new(text).width().count())
                .sum();
            let mut room = total.saturating_sub(right_wide);
            let mut x = 0u16;
            for (text, style) in self.left.iter().flatten() {
                if room == 0 {
                    break;
                }
                let fit = CellStr::new(text).fit(room).to_string();
                let used = c.text((x, 0), &CellStr::new(&fit), *style).count();
                x = x.saturating_add(u16::try_from(used).unwrap_or(u16::MAX));
                room = room.saturating_sub(used);
            }
            let mut x = u16::try_from(total.saturating_sub(right_wide)).unwrap_or(u16::MAX);
            for (text, style) in right {
                x = x.saturating_add(c.text((x, 0), &CellStr::new(text), *style).get());
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            limits.clamp(Size {
                width: limits.max.width,
                height: 1,
            })
        }
    }
}
