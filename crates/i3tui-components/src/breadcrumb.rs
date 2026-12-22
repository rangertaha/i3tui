//! Breadcrumb: where you are in a hierarchy. See
//! docs/components/breadcrumb.md.

use i3tui_kernel::{Callback, Children, Element, Layout, Limits, Size, element};
use i3tui_theme::Variant;
use ratatui_core::layout::Rect;

use crate::base::{Common, Reporter, common_options};
use i3tui_kernel::KeyAction;

/// A row of items, root first, you can go back up through.
#[derive(Clone)]
pub struct Breadcrumb {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    items: Vec<String>,
    separator: String,
    max_items: usize,
    variant: Option<Variant>,
    on_submit: Option<Callback<usize>>,
    report: Reporter,
}

impl Breadcrumb {
    /// The keys it takes, as help lists them.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new(
            "prev",
            &["h", "Left"],
            "the item before, over the folded ones",
        ),
        KeyAction::new(
            "next",
            &["l", "Right"],
            "the item after, over the folded ones",
        ),
        KeyAction::new("first", &["Home"], "the first item"),
        KeyAction::new("last", &["End", "G"], "the last item"),
        KeyAction::new("go", &["Enter"], "go to it"),
    ];

    /// The path, root first.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            props: Props {
                items: items.into_iter().map(Into::into).collect(),
                separator: " › ".to_owned(),
                max_items: 0,
                variant: None,
                on_submit: None,
                report: Reporter::default(),
            },
            common: Common::default(),
        }
    }

    /// Between items. `" › "` by default, `" / "` is the ASCII one.
    #[must_use]
    pub fn separator(mut self, separator: &str) -> Self {
        separator.clone_into(&mut self.props.separator);
        self
    }

    /// Keeps the first and last items and folds the middle into `…`. 0,
    /// the default, keeps them all.
    #[must_use]
    pub fn max_items(mut self, n: usize) -> Self {
        self.props.max_items = n;
        self
    }

    /// The separator's colour.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = Some(variant);
        self
    }

    /// Called with how many items to keep when you pick one: 1 for the
    /// root, so `path.truncate(depth)` goes there.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.props.on_submit = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Breadcrumb> for Element {
    fn from(mut crumb: Breadcrumb) -> Self {
        crumb.props.report = crumb.common.reporter();
        crumb.common.apply(element(imp::Breadcrumb, crumb.props))
    }
}

/// What a child of the row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Crumb {
    Item(usize),
    /// The separator before item `n`.
    Sep(usize),
    Fold,
}

/// Places the items, folding the middle into `…` when there are more
/// than `max` or they don't fit: middle items go first, then the first
/// one. The last item always shows, cut if it must be.
struct CrumbLayout {
    max: usize,
}

/// Which items show: the first or not, and every item from `from` on.
#[derive(Clone, Copy)]
struct Shown {
    first: bool,
    from: usize,
}

impl Shown {
    fn folds(self) -> bool {
        if self.first {
            self.from > 1
        } else {
            self.from > 0
        }
    }

    fn has(self, i: usize) -> bool {
        (self.first && i == 0) || i >= self.from || !self.folds()
    }
}

impl CrumbLayout {
    fn find(children: &Children<'_>, what: Crumb) -> Option<usize> {
        (0..children.len()).find(|i| children.hint::<Crumb>(*i) == Some(&what))
    }

    /// Each child's width, by what it is.
    fn widths(children: &mut Children<'_>) -> (Vec<u16>, Vec<u16>, u16) {
        let limits = Limits {
            min: Size::default(),
            max: Size {
                width: u16::MAX,
                height: 1,
            },
        };
        let mut items = Vec::new();
        let mut seps = Vec::new();
        let mut fold = 0;
        for i in 0..children.len() {
            let w = children.measure(i, limits).width;
            match children.hint::<Crumb>(i) {
                Some(Crumb::Item(_)) => items.push(w),
                Some(Crumb::Sep(_)) => seps.push(w),
                Some(Crumb::Fold) => fold = w,
                None => {}
            }
        }
        (items, seps, fold)
    }

    fn used(shown: Shown, items: &[u16], sep: u16, fold: u16) -> u16 {
        let mut count = 0u16;
        let mut used = 0u16;
        for (i, w) in items.iter().enumerate() {
            if shown.has(i) {
                used = used.saturating_add(*w);
                count += 1;
            }
        }
        if shown.folds() {
            used = used.saturating_add(fold);
            count += 1;
        }
        used.saturating_add(sep.saturating_mul(count.saturating_sub(1)))
    }

    fn shown(&self, items: &[u16], sep: u16, fold: u16, room: u16) -> Shown {
        let n = items.len();
        let mut shown = Shown {
            first: true,
            from: 0,
        };
        if self.max > 0 && n > self.max {
            shown.from = n - self.max.saturating_sub(2).max(1);
        }
        while Self::used(shown, items, sep, fold) > room && shown.from + 1 < n {
            shown.from = shown.from.max(1) + 1;
        }
        if Self::used(shown, items, sep, fold) > room && n > 1 {
            shown.first = false;
            shown.from = n - 1;
        }
        shown
    }
}

impl Layout for CrumbLayout {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let (items, seps, fold) = Self::widths(children);
        let sep = seps.first().copied().unwrap_or(0);
        let shown = self.shown(&items, sep, fold, u16::MAX);
        limits.clamp(Size {
            width: Self::used(shown, &items, sep, fold),
            height: 1,
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let (items, seps, fold) = Self::widths(children);
        let sep = seps.first().copied().unwrap_or(0);
        let shown = self.shown(&items, sep, fold, area.width);
        let mut rects = vec![Rect::ZERO; children.len()];
        let mut x = area.x;
        let mut put = |rects: &mut Vec<Rect>, at: Option<usize>, w: u16| {
            let room = area.right().saturating_sub(x);
            if let Some(at) = at {
                rects[at] = Rect::new(x, area.y, w.min(room), area.height.min(1));
            }
            x = x.saturating_add(w.min(room));
        };
        let mut placed = false;
        for (i, w) in items.iter().enumerate() {
            if shown.folds() && i == shown.from {
                if placed {
                    // The separator of the first hidden item joins the first to `…`.
                    put(&mut rects, Self::find(children, Crumb::Sep(1)), sep);
                }
                put(&mut rects, Self::find(children, Crumb::Fold), fold);
                placed = true;
            }
            if !shown.has(i) {
                continue;
            }
            if placed {
                put(&mut rects, Self::find(children, Crumb::Sep(i)), sep);
            }
            put(&mut rects, Self::find(children, Crumb::Item(i)), *w);
            placed = true;
        }
        out.extend(rects);
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyEvent, Stack};

    use i3tui_text::cells::width;

    use super::{Crumb, CrumbLayout, Props};
    use crate::base::{Shrink, Skin, Strip, bold, clicked, fire, focus_style, is_press, step};

    pub(super) struct Breadcrumb;

    impl Component for Breadcrumb {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Breadcrumb::KEYS;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let skin = Skin::of(cx);
            let n = props.items.len();
            let last = n.saturating_sub(1);
            // Where `h` and `l` are, the last item until they move. They
            // step only over the items that show, as the layout folds them
            // for `max_items` and for room, so the cursor is never on one
            // you can't see.
            let cursor = cx.use_state(|| None::<usize>);
            let widths: Vec<u16> = props.items.iter().map(|item| width(item).get()).collect();
            let shown = CrumbLayout {
                max: props.max_items,
            }
            .shown(
                &widths,
                width(&props.separator).get(),
                width("…").get(),
                cx.use_area().width,
            );
            let visible: Vec<usize> = (0..n).filter(|i| shown.has(*i)).collect();
            let wanted = cursor.get().unwrap_or(last).min(last);
            let pos = visible.iter().rposition(|i| *i <= wanted).unwrap_or(0);
            let at = visible.get(pos).copied().unwrap_or(last);
            let current = if skin.look.plain { bold() } else { skin.text() };
            let sep_style = props
                .variant
                .map_or_else(|| skin.muted(), |v| skin.ink(skin.variant(v)));
            let mut stack = Stack::new();
            let sender = props.report.sender(cx);
            for (i, item) in props.items.iter().enumerate() {
                if i > 0 {
                    let sep = Strip::new().seg(props.separator.clone(), sep_style);
                    stack = stack.child(Element::from(sep).hint(Crumb::Sep(i)));
                }
                let (style, shrink) = if i == last {
                    (current, Shrink::KeepExt)
                } else {
                    (skin.muted(), Shrink::End)
                };
                let mut strip = Strip::new().piece(item.clone(), style, shrink);
                if i == at {
                    strip = strip.focus(focus_style());
                }
                let pick = props.on_submit.clone();
                let sender = sender.clone();
                let el = clicked(strip.into(), move || {
                    cursor.set(Some(i));
                    fire(pick.as_ref(), i + 1);
                    sender.send("submit", i + 1);
                });
                stack = stack.child(el.hint(Crumb::Item(i)));
            }
            let fold = Strip::new().seg("…", skin.muted());
            stack = stack.child(Element::from(fold).hint(Crumb::Fold));
            let pick = props.on_submit.clone();
            Element::from(stack)
                .layout(CrumbLayout {
                    max: props.max_items,
                })
                .focusable(n > 0)
                .on_key(move |key: &KeyEvent| {
                    if let Some(s) = step(key) {
                        let to = s.from(pos, visible.len());
                        cursor.set(Some(visible.get(to).copied().unwrap_or(at)));
                        Handled::Yes
                    } else if is_press(key) && key.code == i3tui_kernel::KeyCode::Enter {
                        fire(pick.as_ref(), at + 1);
                        sender.send("submit", at + 1);
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                })
        }
    }
}
