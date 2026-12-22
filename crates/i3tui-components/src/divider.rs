//! Divider: a line between things, across or down, with words in it if
//! you like. See docs/components/divider.md.

use i3tui_kernel::{Element, element};

use crate::base::{Common, common_options};

/// A thin line across (`─`) or down (`│`) the room it's given, sitting
/// back in the lines' colour, or strong in a heavy line. Words in it,
/// `── Section ──`, go at its start, centre or end.
#[derive(Clone)]
pub struct Divider {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    down: bool,
    text: Option<String>,
    align: TextAlign,
    strong: bool,
    inset: bool,
}

/// Where a divider's words go along it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// Near its start: the left, or the top.
    Start,
    /// In its middle.
    #[default]
    Center,
    /// Near its end: the right, or the bottom.
    End,
}

impl Default for Divider {
    fn default() -> Self {
        Self::new()
    }
}

impl Divider {
    /// A line across.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                down: false,
                text: None,
                align: TextAlign::Center,
                strong: false,
                inset: false,
            },
            common: Common::default(),
        }
    }

    /// A line down, one cell wide.
    #[must_use]
    pub fn vertical() -> Self {
        let mut divider = Self::new();
        divider.props.down = true;
        divider
    }

    /// Words in the line, a space either side: `── Section ──`. Down a
    /// vertical one, a letter a row.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.props.text = Some(text.into());
        self
    }

    /// Where the words go: `Start`, `Center` (by default) or `End`.
    #[must_use]
    pub fn align(mut self, align: TextAlign) -> Self {
        self.props.align = align;
        self
    }

    /// A heavy line (`━`, `┃`) in the lines' full colour, its words bold,
    /// where it's muted by default.
    #[must_use]
    pub fn strong(mut self, strong: bool) -> Self {
        self.props.strong = strong;
        self
    }

    /// A margin at each end, two cells across or a row down, where it
    /// runs the full length by default.
    #[must_use]
    pub fn inset(mut self, inset: bool) -> Self {
        self.props.inset = inset;
        self
    }

    common_options!();
}

impl From<Divider> for Element {
    fn from(divider: Divider) -> Self {
        divider.common.apply(element(imp::Divider, divider.props))
    }
}

mod imp {
    use i3tui_kernel::{Canvas, Component, Cx, Draw, DrawCx, Element, Limits, Size, leaf};
    use i3tui_text::cells::CellStr;
    use i3tui_theme::Role;
    use ratatui_core::style::Style;

    use super::{Props, TextAlign};
    use crate::base::{Skin, bold};
    use crate::card::Border;

    /// Cells left at each end of an inset line across; down, a row.
    const INSET_ACROSS: u16 = 2;
    /// Line cells before the words at the start or after them at the end.
    const LEAD: u16 = 2;

    pub(super) struct Divider;

    impl Component for Divider {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let border = if p.strong {
                Border::Heavy
            } else {
                Border::Plain
            };
            let [.., across, down] = border.glyphs().unwrap_or(["", "", "", "", "─", "│"]);
            // Muted, as a fixed container's lines; strong, in their full
            // colour.
            let unfocused = skin.role(Role::Unfocused);
            let (line, words) = if p.strong {
                (
                    skin.ink(unfocused),
                    skin.ink(skin.role(Role::Title)).patch(bold()),
                )
            } else {
                (skin.ink(skin.theme().blended(unfocused)), skin.muted())
            };
            leaf(Rule {
                glyph: if p.down { down } else { across },
                down: p.down,
                text: p.text.clone().unwrap_or_default(),
                align: p.align,
                inset: p.inset,
                line,
                words,
            })
        }
    }

    /// The line as drawn.
    #[derive(Clone, PartialEq)]
    struct Rule {
        glyph: &'static str,
        down: bool,
        text: String,
        align: TextAlign,
        inset: bool,
        line: Style,
        words: Style,
    }

    impl Rule {
        /// Where the words start along a line `long` cells, words
        /// `wide` cells with their spaces.
        fn words_at(&self, long: u16, wide: u16) -> u16 {
            let room = long.saturating_sub(wide);
            match self.align {
                TextAlign::Start => LEAD.min(room),
                TextAlign::Center => room / 2,
                TextAlign::End => room.saturating_sub(LEAD),
            }
        }

        fn across(&self, c: &mut Canvas<'_>) {
            let area = c.area();
            let margin = if self.inset { INSET_ACROSS } else { 0 };
            let long = area.width.saturating_sub(margin * 2);
            for x in 0..long {
                c.cell((margin + x, 0), self.glyph, self.line);
            }
            if self.text.is_empty() || long < 3 {
                return;
            }
            let words = CellStr::new(&self.text).fit(long.saturating_sub(2));
            let shown = format!(" {} ", words.as_str());
            let wide = CellStr::new(&shown).width().get();
            let at = margin + self.words_at(long, wide);
            c.text((at, 0), &CellStr::new(&shown), self.words);
        }

        fn down(&self, c: &mut Canvas<'_>) {
            let area = c.area();
            let margin = u16::from(self.inset);
            let long = area.height.saturating_sub(margin * 2);
            for y in 0..long {
                c.cell((0, margin + y), self.glyph, self.line);
            }
            let letters: Vec<&str> = CellStr::new(&self.text)
                .graphemes()
                .filter(|g| g.cells.get() > 0)
                .map(|g| g.text)
                .collect();
            if letters.is_empty() || long < 3 {
                return;
            }
            let shown = u16::try_from(letters.len())
                .unwrap_or(u16::MAX)
                .min(long - 2);
            let at = margin + self.words_at(long, shown + 2);
            c.cell((0, at), " ", self.words);
            for (y, letter) in (at + 1..).zip(letters.iter().take(usize::from(shown))) {
                c.cell((0, y), letter, self.words);
            }
            c.cell((0, at + 1 + shown), " ", self.words);
        }
    }

    impl Draw for Rule {
        fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
            if c.area().is_empty() {
                return;
            }
            if self.down {
                self.down(c);
            } else {
                self.across(c);
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            let size = if self.down {
                let wide = CellStr::new(&self.text)
                    .graphemes()
                    .map(|g| g.cells.get())
                    .max()
                    .unwrap_or(1)
                    .max(1);
                Size {
                    width: wide,
                    height: limits.max.height,
                }
            } else {
                Size {
                    width: limits.max.width,
                    height: 1,
                }
            };
            limits.clamp(size)
        }
    }
}
