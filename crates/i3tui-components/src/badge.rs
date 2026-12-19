//! Badge: a small label or count. See docs/components/badge.md.

use i3tui_kernel::{Element, element};
use i3tui_theme::Variant;

use crate::base::{Common, Skin, Strip, bold, common_options};

/// A small label or count, drawn inline on a block of its variant's colour.
#[derive(Clone)]
pub struct Badge {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    what: What,
    variant: Variant,
    letter: Letter,
    max: u64,
}

/// The letter before a count.
#[derive(Clone, Copy, PartialEq)]
enum Letter {
    /// The variant's own.
    Variant,
    /// One you gave, or none.
    Own(Option<char>),
}

#[derive(Clone, PartialEq)]
enum What {
    Text(String),
    Count(u64),
}

impl Badge {
    /// A text badge.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self::of(What::Text(text.into()))
    }

    /// A count, like `I:12`, and `99+` past its max.
    #[must_use]
    pub fn count(n: u64) -> Self {
        Self::of(What::Count(n))
    }

    fn of(what: What) -> Self {
        Self {
            props: Props {
                what,
                variant: Variant::Secondary,
                letter: Letter::Variant,
                max: 99,
            },
            common: Common::default(),
        }
    }

    /// Its colour, and the letter before a count. `Secondary` by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// The letter before a count, `None` for just the number.
    #[must_use]
    pub fn letter(mut self, letter: impl Into<Option<char>>) -> Self {
        self.props.letter = Letter::Own(letter.into());
        self
    }

    /// The number past which a count shows `n+`. 99 by default.
    #[must_use]
    pub fn max(mut self, max: u64) -> Self {
        self.props.max = max;
        self
    }

    common_options!();
}

impl From<Badge> for Element {
    fn from(badge: Badge) -> Self {
        badge.common.apply(element(imp::Badge, badge.props))
    }
}

impl Props {
    fn text(&self) -> String {
        match &self.what {
            What::Text(text) => text.clone(),
            What::Count(n) => {
                let number = if *n > self.max {
                    format!("{}+", self.max)
                } else {
                    n.to_string()
                };
                let letter = match self.letter {
                    Letter::Variant => self.variant.letter(),
                    Letter::Own(letter) => letter,
                };
                match letter {
                    Some(letter) => format!("{letter}:{number}"),
                    None => number,
                }
            }
        }
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element};
    use i3tui_theme::Variant;

    use super::{Props, Skin, Strip, bold};

    pub(super) struct Badge;

    impl Component for Badge {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let skin = Skin::of(cx);
            let colour = match props.variant {
                Variant::Secondary => skin.shade(),
                v => skin.variant(v),
            };
            let mut style = skin.block(colour);
            if props.variant == Variant::Primary {
                style = style.patch(bold());
            }
            // The block's own cell either side; with no colour they keep
            // the layout the same.
            Strip::new()
                .seg(format!(" {} ", props.text()), style)
                .into()
        }
    }
}
