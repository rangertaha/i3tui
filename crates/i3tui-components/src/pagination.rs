//! Pagination: page numbers with previous and next. See
//! docs/components/pagination.md.

use i3tui_kernel::{Callback, Element, element};
use i3tui_layout::Breakpoint;
use i3tui_theme::Variant;

use crate::base::{Common, common_options};
use i3tui_kernel::KeyAction;

/// Page numbers with previous and next, for results split into pages or
/// the steps of a wizard.
#[derive(Clone)]
pub struct Pagination {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    pages: usize,
    current: usize,
    window: usize,
    labels: (String, String),
    variant: Variant,
    on_change: Option<Callback<usize>>,
}

impl Pagination {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("prev", &["h", "Left"], "the page before"),
        KeyAction::new("next", &["l", "Right"], "the page after"),
        KeyAction::new("first", &["Home", "g g"], "the first page"),
        KeyAction::new("last", &["End", "G"], "the last page"),
    ];

    /// `pages` pages, on the first.
    #[must_use]
    pub fn new(pages: usize) -> Self {
        Self {
            props: Props {
                pages,
                current: 1,
                window: 2,
                labels: ("‹ Prev".to_owned(), "Next ›".to_owned()),
                variant: Variant::Primary,
                on_change: None,
            },
            common: Common::default(),
        }
    }

    /// The page shown, from 1.
    #[must_use]
    pub fn current(mut self, n: usize) -> Self {
        self.props.current = n;
        self
    }

    /// Pages shown either side of the current one at `Md`. `Sm` shows
    /// one, `Lg` and up two more.
    #[must_use]
    pub fn window(mut self, n: usize) -> Self {
        self.props.window = n;
        self
    }

    /// The end buttons. `("‹ Prev", "Next ›")` by default.
    #[must_use]
    pub fn labels(mut self, prev: &str, next: &str) -> Self {
        self.props.labels = (prev.to_owned(), next.to_owned());
        self
    }

    /// The current page's colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// Called with the new page, from 1.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Pagination> for Element {
    fn from(pagination: Pagination) -> Self {
        pagination
            .common
            .apply(element(imp::Pagination, pagination.props))
    }
}

/// One stop in the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Page(usize),
    Gap,
}

/// The pages shown around `current` of `pages`: the first, the last and
/// `window` either side, a gap of one page filled in and longer gaps
/// shown as `…`.
fn stops(pages: usize, current: usize, window: usize) -> Vec<Stop> {
    let low = current.saturating_sub(window).max(1);
    let high = current.saturating_add(window).min(pages);
    let mut shown: Vec<usize> = vec![1];
    shown.extend(low..=high);
    shown.push(pages);
    shown.sort_unstable();
    shown.dedup();
    let mut stops = Vec::new();
    let mut last = 0;
    for page in shown {
        match page - last {
            1 => {}
            2 => stops.push(Stop::Page(page - 1)),
            _ if last > 0 => stops.push(Stop::Gap),
            _ => {}
        }
        stops.push(Stop::Page(page));
        last = page;
    }
    stops
}

/// How many pages either side show at `bp`, and whether there's room for
/// the end buttons' words. `None` below `Sm`, which shows `‹ 3 / 9 ›`.
fn shape(bp: Breakpoint, window: usize) -> Option<(usize, bool)> {
    match bp {
        Breakpoint::Xs => None,
        Breakpoint::Sm => Some((1, false)),
        Breakpoint::Md => Some((window, true)),
        _ => Some((window + 2, true)),
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyEvent};

    use super::{Props, Stop, shape, stops};
    use crate::base::{
        Align, Flow, Skin, Step, Strip, bold, clicked, fire, focus_style, is_char, step,
    };

    pub(super) struct Pagination;

    impl Component for Pagination {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Pagination::KEYS;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let skin = Skin::of(cx);
            // Set by a first `g`, so a second one goes to the first page.
            let g = cx.use_ref(|| false);
            let pages = props.pages.max(1);
            let current = props.current.clamp(1, pages);
            let change = props.on_change.clone();
            let go = move |page: usize| {
                if page != current {
                    fire(change.as_ref(), page);
                }
            };
            let text = skin.text();
            let muted = skin.muted();
            let block = skin.block(skin.variant(props.variant)).patch(bold());
            let end = |label: &str, live: bool, to: usize| -> Element {
                let strip = Strip::new().seg(label.to_owned(), if live { text } else { muted });
                let go = go.clone();
                if live {
                    clicked(strip.into(), move || go(to))
                } else {
                    strip.into()
                }
            };
            let mut row: Vec<Element> = Vec::new();
            match shape(skin.bp, props.window) {
                None => {
                    row.push(end("‹", current > 1, current.saturating_sub(1)));
                    row.push(
                        Strip::new()
                            .seg(format!("{current} / {pages}"), text)
                            .focus(focus_style())
                            .into(),
                    );
                    row.push(end("›", current < pages, current + 1));
                }
                Some((window, words)) => {
                    let (prev, next) = if words {
                        (props.labels.0.as_str(), props.labels.1.as_str())
                    } else {
                        ("‹", "›")
                    };
                    row.push(end(prev, current > 1, current.saturating_sub(1)));
                    for stop in stops(pages, current, window) {
                        let Stop::Page(page) = stop else {
                            row.push(Strip::new().seg("…", muted).into());
                            continue;
                        };
                        let strip = if page == current {
                            let label = if skin.look.plain {
                                format!("[{page}]")
                            } else {
                                format!(" {page} ")
                            };
                            Strip::new().seg(label, block).focus(focus_style())
                        } else {
                            Strip::new().seg(page.to_string(), text)
                        };
                        let go = go.clone();
                        row.push(clicked(strip.into(), move || go(page)));
                    }
                    row.push(end(next, current < pages, current + 1));
                }
            }
            Flow::row(1)
                .align(Align::Center)
                .of(row)
                .focusable(true)
                .on_key(move |key: &KeyEvent| {
                    let first_g = is_char(key, 'g') && !*g.borrow();
                    let to = if is_char(key, 'g') && !first_g {
                        Some(1)
                    } else {
                        step(key).map(|s| match s {
                            Step::Back => current.saturating_sub(1).max(1),
                            Step::On => (current + 1).min(pages),
                            Step::First => 1,
                            Step::Last => pages,
                        })
                    };
                    *g.borrow_mut() = first_g;
                    match to {
                        Some(page) => {
                            go(page);
                            Handled::Yes
                        }
                        None if first_g => Handled::Yes,
                        None => Handled::No,
                    }
                })
        }
    }
}
