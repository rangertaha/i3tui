//! Toast: a short notice in a corner that goes away by itself. See
//! docs/components/toast.md.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use i3tui_kernel::{
    Callback, Children, Cx, Element, Layout, Limits, Setter, Size, StoreProvider, element,
};
use i3tui_text::bounded::Ring;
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

/// A toast showing.
#[derive(Clone)]
struct Entry {
    id: u64,
    toast: Toast,
}

/// The most toasts showing or waiting. Past it the oldest is dismissed,
/// so a flood of sticky ones can't grow without end.
pub const MOST_TOASTS: usize = 100;

/// The toasts a [`Toasts`] shows, its store's value.
#[derive(Clone)]
struct Shown {
    /// The last [`MOST_TOASTS`].
    entries: Ring<Entry>,
    next: u64,
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            entries: Ring::new(MOST_TOASTS),
            next: 0,
        }
    }
}

impl PartialEq for Shown {
    // A toast is never changed once pushed, so its id stands for it.
    fn eq(&self, other: &Self) -> bool {
        self.next == other.next
            && self.entries.len() == other.entries.len()
            && self
                .entries
                .iter()
                .zip(&other.entries)
                .all(|(a, b)| a.id == b.id)
    }
}

#[derive(Clone)]
struct Queue {
    set: Setter<Shown>,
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
            (Some(a), Some(b)) => a.set == b.set && Rc::ptr_eq(&a.notices, &b.notices),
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
        let mut gone = Vec::new();
        queue.set.update(|shown| {
            shown.next += 1;
            gone = shown.entries.push_out(Entry {
                id: shown.next,
                toast,
            });
        });
        for f in gone.into_iter().filter_map(|entry| entry.toast.on_dismiss) {
            f.call(());
        }
    }

    /// Dismisses the newest toast.
    pub fn dismiss(&self) {
        let Some(queue) = &self.0 else { return };
        let mut gone = None;
        queue.set.update(|shown| gone = shown.entries.pop_back());
        if let Some(f) = gone.and_then(|entry| entry.toast.on_dismiss) {
            f.call(());
        }
    }

    /// How many are showing or waiting.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0
            .as_ref()
            .and_then(|q| q.set.get())
            .map_or(0, |shown| shown.entries.len())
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
    inset: u16,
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
                inset: 0,
            },
        }
    }

    /// Where they stack. `BottomRight` by default.
    #[must_use]
    pub fn corner(mut self, corner: Corner) -> Self {
        self.props.corner = corner;
        self
    }

    /// Keeps `rows` clear along the edge they stack from, so they come
    /// out of what's there, a footer say, rather than over it: each rises
    /// from that edge as it shows. None by default.
    #[must_use]
    pub const fn inset(mut self, rows: u16) -> Self {
        self.props.inset = rows;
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
        StoreProvider::new(Shown::default())
            .child(element(imp::Toasts, toasts.props))
            .into()
    }
}

/// What a child of the host is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    /// A toast, and how much of it is out yet, in thousandths: it rises
    /// from the edge as it shows.
    Toast(u16),
    More,
}

/// How long a toast takes to rise out of the edge.
const RISE: std::time::Duration = std::time::Duration::from_millis(160);

/// The widest a toast is, from `Sm` up.
const WIDEST: u16 = 40;

/// The page over the whole area, then each toast from the corner, the
/// newest nearest it, and `+n more` past the last.
struct ToastLayout {
    corner: Corner,
    full: bool,
    inset: u16,
}

impl Layout for ToastLayout {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        children.measure(0, limits)
    }

    fn arrange(&self, whole: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let bottom = matches!(self.corner, Corner::BottomLeft | Corner::BottomRight);
        // The toasts' own room: clear of the inset along their edge.
        let inset = self.inset.min(whole.height);
        let area = Rect {
            y: if bottom { whole.y } else { whole.y + inset },
            height: whole.height - inset,
            ..whole
        };
        let w = if self.full {
            area.width
        } else {
            WIDEST.min(area.width)
        };
        let right = matches!(self.corner, Corner::TopRight | Corner::BottomRight);
        let mut used = 0u16;
        for i in 0..children.len() {
            let piece = children.hint::<Piece>(i).copied();
            let Some(piece) = piece else {
                out.push(whole);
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
                // Only what's out yet: its first rows, the rest still
                // under the edge.
                Piece::Toast(out) => (
                    w,
                    u16::try_from(
                        (u32::from(size.height) * u32::from(out.min(1000))).div_ceil(1000),
                    )
                    .unwrap_or(size.height),
                ),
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
    use std::collections::HashMap;
    use std::rc::Rc;
    use std::time::Duration;

    use i3tui_kernel::{Component, Cx, Element, Provider};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Variant;

    use super::{Entry, Piece, Props, Queue, RISE, Shown, ToastLayout, ToastQueue};
    use crate::alert::word;
    use crate::base::{Flow, Grow, Skin, Strip, bold};
    use crate::layer::panel;

    pub(super) struct Toasts;

    impl Component for Toasts {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let skin = Skin::of(cx);
            let (shown, set) = cx.use_store::<Shown>();
            let notices = crate::notifications::use_notifications(cx);
            let cell = cx.use_memo((), || Rc::new(RefCell::new(notices.clone())));
            if *cell.borrow() != notices {
                *cell.borrow_mut() = notices;
            }
            // When each toast first showed, as a push has no clock.
            let born = cx.use_ref(HashMap::<u64, Duration>::new);
            let timed = shown.entries.iter().any(|e| !e.toast.sticky);
            // Only while one can run out; else an hour apart, which keeps
            // the hook order.
            let now = cx.use_tick(if timed {
                Duration::from_millis(250)
            } else {
                Duration::from_secs(3600)
            });
            let (gone, entries): (Vec<Entry>, Vec<Entry>) = {
                let mut born = born.borrow_mut();
                born.retain(|id, _| shown.entries.iter().any(|e| e.id == *id));
                shown.entries.into_iter().partition(|e| {
                    let at = *born.entry(e.id).or_insert(now);
                    !e.toast.sticky && now >= at + e.toast.timeout
                })
            };
            if !gone.is_empty() {
                set.update(|shown| {
                    shown.entries.retain(|e| !gone.iter().any(|g| g.id == e.id));
                });
            }
            for entry in gone {
                if let Some(f) = entry.toast.on_dismiss {
                    f.call(());
                }
            }
            // How far each is out of the edge, while any is still rising.
            // Only out of an inset edge: with none, they're there at once.
            let still = skin.look.still || props.inset == 0;
            let out_of = |id: u64| -> u16 {
                let at = born.borrow().get(&id).copied().unwrap_or(now);
                let gone = now.saturating_sub(at).as_millis();
                if still || gone >= RISE.as_millis() {
                    1000
                } else {
                    u16::try_from(gone * 1000 / RISE.as_millis().max(1)).unwrap_or(1000)
                }
            };
            let rising = entries.iter().any(|e| out_of(e.id) < 1000);
            cx.use_tick_when(Duration::from_millis(16), rising);
            let queue = Queue { set, notices: cell };
            let mut provider = Provider::new(ToastQueue(Some(queue)));
            for child in props.child.iter() {
                provider = provider.child(child.key("page"));
            }
            for entry in entries.iter().rev().take(props.max) {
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
                provider = provider.child(el.key(entry.id).hint(Piece::Toast(out_of(entry.id))));
            }
            let more = entries.len().saturating_sub(props.max);
            if more > 0 {
                let strip = Strip::new().seg(format!("+{more} more"), skin.muted());
                provider = provider.child(Element::from(strip).key("more").hint(Piece::More));
            }
            Element::from(provider).layout(ToastLayout {
                corner: props.corner,
                full: skin.bp < Breakpoint::Sm,
                inset: props.inset,
            })
        }
    }
}
