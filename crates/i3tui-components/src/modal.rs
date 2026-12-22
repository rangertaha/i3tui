//! Modal: the base of what floats over the screen. It shows its child
//! over a backdrop, keeps focus, keys and clicks inside while it's open,
//! gives focus back when it closes, and says when `Esc` or a click away
//! asks it to close. A [`Dialog`](crate::Dialog) is one with a panel and
//! buttons. See docs/components/modal.md.

use std::rc::Rc;

use i3tui_kernel::{Callback, Element, KeyAction, KeyEvent, element};

use crate::base::{Common, Reporter, Slot, common_options};
use crate::layer::Want;
use crate::tooltip::CloseReason;

/// What a modal puts behind its child.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Backdrop {
    /// What's behind is dimmed, and a click on it is a click away.
    #[default]
    Dim,
    /// What's behind shows as it is, and a click on it is a click away.
    Clear,
    /// Nothing: what's behind shows as it is, and a click there does
    /// nothing. Focus and keys still stay inside.
    None,
}

/// The base of what floats over the screen: its child in the middle,
/// over a backdrop. Focus and keys stay in it while it's open, and go
/// back where they were when it closes. `Esc` and a click on the
/// backdrop call `on_close` with why; closing it is yours, with
/// `.open(false)`.
#[derive(Clone)]
pub struct Modal {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    child: Slot,
    open: bool,
    backdrop: Backdrop,
    width: Want,
    on_close: Option<Callback<CloseReason>>,
    on_key: Option<KeyFirst>,
    report: Reporter,
    /// Disabled: `Esc` and a click away ask nothing.
    disabled: bool,
    /// Inside a component that names its keys, a Dialog say: it names
    /// none of its own, so the keys it hears are that one's, remapped.
    inner: bool,
}

/// A key handler tried before the modal's own keys, equal by identity.
#[derive(Clone)]
pub(crate) struct KeyFirst(pub(crate) Rc<dyn Fn(&KeyEvent) -> bool>);

impl PartialEq for KeyFirst {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Default for Modal {
    fn default() -> Self {
        Self::new()
    }
}

impl Modal {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new("close", &["Esc"], "asks it to close")];

    /// A closed modal with nothing in it.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                child: Slot::new(Vec::new()),
                open: false,
                backdrop: Backdrop::Dim,
                width: Want::Measure(u16::MAX),
                on_close: None,
                on_key: None,
                report: Reporter::default(),
                disabled: false,
                inner: false,
            },
            common: Common::default(),
        }
    }

    /// What it shows, in the middle of the screen, as wide and tall as
    /// it measures. Give it a panel: the modal draws nothing of its own.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.props.child = Slot::new(vec![child.into()]);
        self
    }

    /// Shown while true.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.props.open = open;
        self
    }

    /// What's behind it. `Dim` by default.
    #[must_use]
    pub fn backdrop(mut self, backdrop: Backdrop) -> Self {
        self.props.backdrop = backdrop;
        self
    }

    /// The child this many cells wide, or the whole width where there
    /// are fewer. As wide as it measures by default.
    #[must_use]
    pub fn width(mut self, cells: u16) -> Self {
        self.props.width = Want::Cells(cells);
        self
    }

    /// Inside a component that names its keys: this one names none, so
    /// that one's remaps reach the keys it hears.
    #[must_use]
    pub(crate) const fn inner(mut self) -> Self {
        self.props.inner = true;
        self
    }

    /// The child as wide as the screen.
    #[must_use]
    pub(crate) const fn fill(mut self) -> Self {
        self.props.width = Want::Fill;
        self
    }

    /// Called when `Esc` ([`CloseReason::Esc`]) or a click on the
    /// backdrop ([`CloseReason::Outside`]) asks it to close.
    #[must_use]
    pub fn on_close(mut self, f: impl Fn(CloseReason) + 'static) -> Self {
        self.props.on_close = Some(Callback::new(f));
        self
    }

    /// Offered each key that reaches the modal before its own `Esc`.
    /// Keys stop at an open modal, so this is how one answers a key its
    /// child doesn't take. True when it took the key.
    #[must_use]
    pub fn on_key(mut self, f: impl Fn(&KeyEvent) -> bool + 'static) -> Self {
        self.props.on_key = Some(KeyFirst(Rc::new(f)));
        self
    }

    common_options!();
}

impl From<Modal> for Element {
    fn from(mut modal: Modal) -> Self {
        modal.props.report = modal.common.reporter();
        // It floats out of the shared cover's reach, so it stops input
        // itself.
        modal.props.disabled = modal.common.take_disabled();
        let el = if modal.props.inner {
            element(imp::Inner, modal.props)
        } else {
            element(imp::Modal, modal.props)
        };
        modal.common.apply(el)
    }
}

/// The word `on_event` gets for `reason`.
pub(crate) const fn word(reason: CloseReason) -> &'static str {
    match reason {
        CloseReason::Esc => "esc",
        CloseReason::Outside => "outside",
        CloseReason::Trigger => "trigger",
        CloseReason::Code => "code",
    }
}

mod imp {
    use std::rc::Rc;

    use i3tui_kernel::{Callback, Component, Cx, Element, Handled, KeyCode, KeyEvent};

    use super::{Backdrop, Props, word};
    use crate::base::{Column, fire};
    use crate::layer::{Anchor, Floating, Place, Want, Z, use_layer};
    use crate::tooltip::CloseReason;

    pub(super) struct Modal;

    /// A modal inside a component that names its keys.
    pub(super) struct Inner;

    impl Component for Modal {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Modal::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            render(cx, p)
        }
    }

    impl Component for Inner {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            render(cx, p)
        }
    }

    fn render(cx: &mut Cx, p: &Props) -> Element {
        let layer = use_layer(cx);
        if !p.open {
            return layer.hide();
        }
        let sender = p.report.sender(cx);
        let on_close = p.on_close.clone();
        let close: Rc<dyn Fn(CloseReason)> = Rc::new(move |reason| {
            fire(on_close.as_ref(), reason);
            sender.send("close", word(reason));
        });
        let place = Place {
            anchor: Anchor::Center,
            width: p.width,
            height: Want::Measure(u16::MAX),
        };
        let mut floating = Floating::new(Column::of(p.child.iter()), place);
        floating.modal = true;
        floating.backdrop = p.backdrop != Backdrop::None;
        floating.dim = p.backdrop == Backdrop::Dim;
        if floating.backdrop && !p.disabled {
            let away = Rc::clone(&close);
            floating.on_backdrop = Some(Callback::new(move |()| away(CloseReason::Outside)));
        }
        let first = p.on_key.clone().filter(|_| !p.disabled);
        let disabled = p.disabled;
        floating.on_key = Some(Rc::new(move |key: &KeyEvent| {
            if first.as_ref().is_some_and(|first| (first.0)(key)) {
                return Handled::Yes;
            }
            if disabled {
                return Handled::Yes;
            }
            if key.code == KeyCode::Esc {
                close(CloseReason::Esc);
                return Handled::Yes;
            }
            Handled::No
        }));
        layer.show(Z::Panel, floating)
    }
}
