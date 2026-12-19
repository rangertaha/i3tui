//! Toast: a short notice in a corner that goes away by itself. See
//! docs/components/toast.md.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use i3tui_kernel::{Callback, Children, Cx, Element, Layout, Limits, Size, element};
use i3tui_theme::Variant;
use ratatui_core::layout::Rect;

use crate::base::Slot;
use crate::notifications::{Level, Notices, Notified};

/// The corner toasts stack from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Corner {
    /// The top left.
    TopLeft,
    /// The top right.
    TopRight,
    /// The bottom left.
    BottomLeft,
    /// The bottom right.
    #[default]
    BottomRight,
}

/// One notice. Push it with [`ToastQueue::push`].
#[derive(Clone)]
pub struct Toast {
    message: String,
    variant: Variant,
    timeout: Duration,
    sticky: bool,
    action: Option<Element>,
    on_dismiss: Option<Callback<()>>,
    source: Option<String>,
}

impl Toast {
    /// An Info toast saying `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            variant: Variant::Info,
            timeout: Duration::from_secs(4),
            sticky: false,
            action: None,
            on_dismiss: None,
            source: None,
        }
    }

    /// Where it came from, for the notification centre. `app` by default.
    #[must_use]
    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Its colour and word. Info by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    /// How long it stays. 4 s by default.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Stays until it's dismissed.
    #[must_use]
    pub fn sticky(mut self, sticky: bool) -> Self {
        self.sticky = sticky;
        self
    }

    /// One control at the right, such as a button.
    #[must_use]
    pub fn action(mut self, action: impl Into<Element>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// Called when it goes away, by time or by [`ToastQueue::dismiss`].
    #[must_use]
    pub fn on_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Callback::new(move |()| f()));
        self
    }
}

/// A toast showing, with when it came.
struct Entry {
    id: u64,
    toast: Toast,
    /// Set by the first render that shows it, as a push has no clock.
    born: Option<Duration>,
}

#[derive(Clone)]
struct Queue {
    entries: Rc<RefCell<Vec<Entry>>>,
    next: Rc<RefCell<u64>>,
    bump: Callback<()>,
    /// The notification centre above, which keeps every toast.
    notices: Rc<RefCell<Notices>>,
}

/// Where toasts go: the nearest [`Toasts`], from [`use_toasts`]. With no
/// `Toasts` above, what you push goes nowhere.
#[derive(Clone)]
pub struct ToastQueue(Option<Queue>);

impl PartialEq for ToastQueue {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(&a.entries, &b.entries),
            (None, None) => true,
            _ => false,
        }
    }
}

impl ToastQueue {
    /// Shows `toast`, newest nearest the corner.
    pub fn push(&self, toast: Toast) {
        let Some(queue) = &self.0 else { return };
        let notice = Notified::new(
            Level::of(toast.variant),
            toast.source.clone().unwrap_or_else(|| "app".to_owned()),
            toast.message.clone(),
        );
        // A muted source is kept in the centre but doesn't pop up.
        if !queue.notices.borrow().push(&notice) {
            return;
        }
        let id = {
            let mut next = queue.next.borrow_mut();
            *next += 1;
            *next
        };
        queue.entries.borrow_mut().push(Entry {
            id,
            toast,
            born: None,
        });
        queue.bump.call(());
    }

    /// Dismisses the newest toast.
    pub fn dismiss(&self) {
        let Some(queue) = &self.0 else { return };
        let gone = queue.entries.borrow_mut().pop();
        if let Some(entry) = gone {
            queue.bump.call(());
            if let Some(f) = entry.toast.on_dismiss {
                f.call(());
            }
        }
    }

    /// How many are showing or waiting.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.as_ref().map_or(0, |q| q.entries.borrow().len())
    }

    /// Whether none are.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The nearest [`Toasts`]' queue.
pub fn use_toasts(cx: &mut Cx) -> ToastQueue {
    cx.use_context::<ToastQueue>().unwrap_or(ToastQueue(None))
}

/// Draws toasts over `child` and gives it a [`ToastQueue`]. The
/// [`Overlays`](crate::Overlays) module puts one around every root.
pub struct Toasts {
    props: Props,
}

#[derive(Clone, PartialEq)]
struct Props {
    child: Slot,
    corner: Corner,
    max: usize,
}

impl Toasts {
    /// Toasts over `child`.
    #[must_use]
    pub fn new(child: impl Into<Element>) -> Self {
        Self {
            props: Props {
                child: Slot::new(vec![child.into()]),
                corner: Corner::BottomRight,
                max: 4,
            },
        }
    }

    /// Where they stack. `BottomRight` by default.
    #[must_use]
    pub fn corner(mut self, corner: Corner) -> Self {
        self.props.corner = corner;
        self
    }

    /// How many show; older ones fold into `+n more`. 4 by default.
    #[must_use]
    pub fn max(mut self, n: usize) -> Self {
        self.props.max = n.max(1);
        self
    }
}

impl From<Toasts> for Element {
    fn from(toasts: Toasts) -> Self {
        element(imp::Toasts, toasts.props)
    }
}

/// What a child of the host is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    Toast,
    More,
}

/// The widest a toast is, from `Sm` up.
const WIDEST: u16 = 40;

/// The page over the whole area, then each toast from the corner, the
/// newest nearest it, and `+n more` past the last.
struct ToastLayout {
    corner: Corner,
    full: bool,
}

impl Layout for ToastLayout {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        children.measure(0, limits)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let w = if self.full {
            area.width
        } else {
            WIDEST.min(area.width)
        };
        let right = matches!(self.corner, Corner::TopRight | Corner::BottomRight);
        let bottom = matches!(self.corner, Corner::BottomLeft | Corner::BottomRight);
        let mut used = 0u16;
        for i in 0..children.len() {
            let piece = children.hint::<Piece>(i).copied();
            let Some(piece) = piece else {
                out.push(area);
                continue;
            };
            let limits = Limits {
                min: Size::default(),
                max: Size {
                    width: w,
                    height: area.height,
                },
            };
            let size = children.measure(i, limits);
            let (wide, h) = match piece {
                Piece::Toast => (w, size.height),
                Piece::More => (size.width.min(w), 1),
            };
            let h = h.min(area.height.saturating_sub(used));
            let x = if right {
                // `+n more` sits a cell in from the edge, under the text.
                let pad = u16::from(piece == Piece::More) * 2;
                area.right().saturating_sub(wide + pad)
            } else {
                area.x + u16::from(piece == Piece::More) * 2
            };
            let y = if bottom {
                area.bottom().saturating_sub(used + h)
            } else {
                area.y + used
            };
            out.push(Rect::new(x.max(area.x), y, wide, h));
            used = used.saturating_add(h);
        }
    }
}

mod imp {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    use i3tui_kernel::{Component, Cx, Element, Provider};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Variant;

    use super::{Entry, Piece, Props, Queue, ToastLayout, ToastQueue};
    use crate::alert::word;
    use crate::base::{Flow, Grow, Skin, Strip, bold};
    use crate::layer::panel;

    pub(super) struct Toasts;

    impl Component for Toasts {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let skin = Skin::of(cx);
            let version = cx.use_state(|| 0u64);
            let bump = cx.use_callback(move |()| version.update(|v| *v = v.wrapping_add(1)));
            let notices = crate::notifications::use_notifications(cx);
            let queue = cx.use_memo((), || Queue {
                entries: Rc::new(RefCell::new(Vec::<Entry>::new())),
                next: Rc::default(),
                bump,
                notices: Rc::new(RefCell::new(notices.clone())),
            });
            if *queue.notices.borrow() != notices {
                *queue.notices.borrow_mut() = notices;
            }
            let timed = queue.entries.borrow().iter().any(|e| !e.toast.sticky);
            // Only while one can run out; else an hour apart, which keeps
            // the hook order.
            let now = cx.use_tick(if timed {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(3600)
            });
            let gone: Vec<Entry> = {
                let mut entries = queue.entries.borrow_mut();
                for entry in entries.iter_mut() {
                    entry.born.get_or_insert(now);
                }
                let (out, keep): (Vec<Entry>, Vec<Entry>) = entries.drain(..).partition(|e| {
                    !e.toast.sticky && e.born.is_some_and(|b| now >= b + e.toast.timeout)
                });
                *entries = keep;
                out
            };
            for entry in gone {
                if let Some(f) = entry.toast.on_dismiss {
                    f.call(());
                }
            }
            let mut provider = Provider::new(ToastQueue(Some(queue.clone())));
            for child in props.child.iter() {
                provider = provider.child(child.key("page"));
            }
            let entries = queue.entries.borrow();
            let shown = entries.iter().rev().take(props.max);
            for entry in shown {
                let toast = &entry.toast;
                let colour = skin.variant(toast.variant);
                let ink = if toast.variant == Variant::Secondary {
                    skin.muted()
                } else {
                    skin.ink(colour)
                };
                let mut line = Strip::new();
                if let Some(word) = word(toast.variant) {
                    line = line.seg(word, ink.patch(bold())).seg("  ", skin.text());
                }
                line = line.fit(toast.message.clone(), skin.text());
                let mut parts = vec![Element::from(line).hint(Grow)];
                parts.extend(toast.action.clone());
                let el = panel(&skin, colour, Flow::row(2).of(parts));
                provider = provider.child(el.key(entry.id).hint(Piece::Toast));
            }
            let more = entries.len().saturating_sub(props.max);
            if more > 0 {
                let strip = Strip::new().seg(format!("+{more} more"), skin.muted());
                provider = provider.child(Element::from(strip).key("more").hint(Piece::More));
            }
            Element::from(provider).layout(ToastLayout {
                corner: props.corner,
                full: skin.bp < Breakpoint::Sm,
            })
        }
    }
}
