//! Spinner: a small animated glyph that says work is going on. See
//! docs/components/spinner.md.

use std::time::Duration;

use i3tui_kernel::{Component, Cx, Element, element};
use i3tui_theme::Variant;

use crate::base::{Common, Skin, Strip, bold, common_options, use_frame};

/// The frames a spinner turns through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpinnerStyle {
    /// `⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏`.
    #[default]
    Braille,
    /// `| / - \`, plain ASCII.
    Line,
    /// `⣾ ⣽ ⣻ ⢿ ⡿ ⣟ ⣯ ⣷`.
    Dots,
}

impl SpinnerStyle {
    /// Its frames, in turn.
    #[must_use]
    pub const fn frames(self) -> &'static [&'static str] {
        match self {
            Self::Braille => &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
            Self::Line => &["|", "/", "-", "\\"],
            Self::Dots => &["⣾", "⣽", "⣻", "⢿", "⡿", "⣟", "⣯", "⣷"],
        }
    }

    /// Frame `n`, going round.
    pub(crate) fn frame(self, n: u64) -> &'static str {
        let frames = self.frames();
        let len = u64::try_from(frames.len()).unwrap_or(1);
        frames[usize::try_from(n % len).unwrap_or(0)]
    }
}

/// A small animated glyph and an optional label.
#[derive(Clone)]
pub struct Spinner {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    pub(crate) label: Option<String>,
    pub(crate) style: SpinnerStyle,
    pub(crate) interval: Duration,
    pub(crate) variant: Variant,
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl Spinner {
    /// A braille spinner in Primary, a frame every 80 ms.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                label: None,
                style: SpinnerStyle::Braille,
                interval: Duration::from_millis(80),
                variant: Variant::Primary,
            },
            common: Common::default(),
        }
    }

    /// Text after the glyph, cut with `…` when there's no room.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Its frames.
    #[must_use]
    pub fn style(mut self, style: SpinnerStyle) -> Self {
        self.props.style = style;
        self
    }

    /// Time per frame.
    #[must_use]
    pub fn interval(mut self, interval: Duration) -> Self {
        self.props.interval = interval;
        self
    }

    /// The glyph's colour.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    common_options!();
}

impl From<Spinner> for Element {
    fn from(spinner: Spinner) -> Self {
        // A hidden spinner asks for no ticks.
        spinner
            .common
            .apply(element(Spin, spinner.props).pause_when_hidden())
    }
}

/// The spinner itself. Named for its path segment.
struct Spin;

impl Component for Spin {
    type Props = Props;

    fn render(&self, cx: &mut Cx, props: &Props) -> Element {
        spin(cx, props)
    }
}

fn spin(cx: &mut Cx, props: &Props) -> Element {
    let skin = Skin::of(cx);
    let n = use_frame(cx, props.interval, skin.look.still);
    let mut glyph = skin.ink(skin.variant(props.variant));
    if props.variant == Variant::Primary {
        glyph = glyph.patch(bold());
    }
    let strip = Strip::new().seg(props.style.frame(n), glyph);
    match &props.label {
        Some(label) => strip.seg(" ", skin.text()).fit(label.clone(), skin.text()),
        None => strip,
    }
    .into()
}
