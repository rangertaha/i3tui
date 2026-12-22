//! Dialog: a box over the screen that asks something and waits for an
//! answer. See docs/components/dialog.md.

use std::marker::PhantomData;
use std::rc::Rc;

use i3tui_kernel::{Callback, Element, KeyAction, KeyEvent, element};
use i3tui_theme::Variant;

use crate::base::{Common, Slot, common_options};
use crate::modal::KeyFirst;

/// A yes or a no, for a dialog that asks one. With these as its answers,
/// `y` and `n` answer it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
    /// Yes, go ahead.
    Yes,
    /// No, don't.
    No,
}

/// How wide a dialog is, from `Sm` up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DialogSize {
    /// 40 cells.
    Narrow,
    /// 60 cells.
    #[default]
    Normal,
    /// 90 cells.
    Wide,
}

impl DialogSize {
    fn cells(self) -> u16 {
        match self {
            Self::Narrow => 40,
            Self::Normal => 60,
            Self::Wide => 90,
        }
    }
}

/// A dialog over a dimmed screen. Focus and keys stay in it while it's
/// open, and go back where they were when it closes.
#[derive(Clone)]
pub struct Dialog<T = Answer> {
    props: Props<T>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props<T> {
    message: String,
    title: Option<String>,
    body: Slot,
    buttons: Vec<(String, T, bool)>,
    variant: Variant,
    size: DialogSize,
    open: bool,
    on_answer: Option<Callback<T>>,
    on_key: Option<KeyFirst>,
}

impl<T: Clone + PartialEq + 'static> Dialog<T> {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("cancel", &["Esc"], "the first button's answer"),
        KeyAction::new(
            "yes",
            &["y"],
            "yes, when the answers are `Answer::Yes` and `Answer::No`",
        ),
        KeyAction::new(
            "no",
            &["n"],
            "no, when the answers are `Answer::Yes` and `Answer::No`",
        ),
    ];

    /// A closed dialog saying `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            props: Props {
                message: message.into(),
                title: None,
                body: Slot::default(),
                buttons: Vec::new(),
                variant: Variant::Primary,
                size: DialogSize::Normal,
                open: false,
                on_answer: None,
                on_key: None,
            },
            common: Common::default(),
        }
    }

    /// The first row, bold.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Adds a body other than text under the message, such as a form.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        let mut body: Vec<Element> = self.props.body.iter().collect();
        body.push(child.into());
        self.props.body = Slot::new(body);
        self
    }

    /// An answer. The first one is also what `Esc` answers.
    #[must_use]
    pub fn button(mut self, label: &str, value: T) -> Self {
        self.props.buttons.push((label.to_owned(), value, false));
        self
    }

    /// The answer you want most, in the variant's colour.
    #[must_use]
    pub fn button_primary(mut self, label: &str, value: T) -> Self {
        self.props.buttons.push((label.to_owned(), value, true));
        self
    }

    /// The edge and the primary button's colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// How wide it is. `Normal` by default.
    #[must_use]
    pub fn size(mut self, size: DialogSize) -> Self {
        self.props.size = size;
        self
    }

    /// Shown or not. Closed by default.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.props.open = open;
        self
    }

    /// Called with the answer of the button pressed. Close it here.
    #[must_use]
    pub fn on_answer(mut self, f: impl Fn(T) + 'static) -> Self {
        self.props.on_answer = Some(Callback::new(f));
        self
    }

    /// Offered each key that reaches the dialog before its own Esc, `y`
    /// and `n`. Keys stop at an open dialog, so this is how one answers a
    /// key of its own. Give back true when you took it.
    #[must_use]
    pub fn on_key(mut self, f: impl Fn(&KeyEvent) -> bool + 'static) -> Self {
        self.props.on_key = Some(KeyFirst(Rc::new(f)));
        self
    }

    common_options!();
}

impl<T: Clone + PartialEq + 'static> From<Dialog<T>> for Element {
    fn from(dialog: Dialog<T>) -> Self {
        dialog
            .common
            .apply(element(imp::Dialog(PhantomData), dialog.props))
    }
}

mod imp {
    use std::any::Any;
    use std::marker::PhantomData;

    use i3tui_kernel::{Component, Cx, Element};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;

    use super::{Answer, Props};
    use crate::base::{Align, Column, Flow, Para, Skin, Strip, bold, fire, is_char};
    use crate::button::Button;
    use crate::layer::panel;
    use crate::modal::Modal;
    use crate::tooltip::CloseReason;

    pub(super) struct Dialog<T>(pub(super) PhantomData<T>);

    /// The answer `y` or `n` gives, when the answers are an [`Answer`].
    fn yes_no<T: Clone + 'static>(buttons: &[(String, T, bool)], want: Answer) -> Option<T> {
        buttons
            .iter()
            .find(|(_, v, _)| (v as &dyn Any).downcast_ref::<Answer>() == Some(&want))
            .map(|(_, v, _)| v.clone())
    }

    /// Its title, message, body and buttons, one under another.
    fn rows<T: Clone + PartialEq + 'static>(
        skin: &Skin,
        p: &Props<T>,
        small: bool,
    ) -> Vec<Element> {
        let mut rows: Vec<Element> = Vec::new();
        let mut title = p.title.clone().unwrap_or_default();
        if skin.look.plain
            && let Some(word) = p.variant.word()
        {
            title = if title.is_empty() {
                word.to_owned()
            } else {
                format!("{word}  {title}")
            };
        }
        if !title.is_empty() {
            let style = skin.ink(skin.role(Role::Title)).patch(bold());
            rows.push(Strip::new().fit(title, style).into());
            rows.push(Strip::new().into());
        }
        if !p.message.is_empty() {
            rows.push(Para::new(p.message.clone(), skin.text()).into());
        }
        rows.extend(p.body.iter());
        rows.push(Strip::new().into());
        let buttons = p.buttons.iter().map(|(label, value, primary)| {
            let mut button = Button::new(label.clone());
            if *primary {
                button = button.variant(p.variant);
            }
            let (on, value) = (p.on_answer.clone(), value.clone());
            Element::from(button.on_press(move || fire(on.as_ref(), value.clone())))
        });
        if small {
            // Stacked, the answer you want most on top.
            let mut stacked: Vec<Element> = buttons.collect();
            stacked.reverse();
            rows.push(Column::of(stacked));
        } else {
            rows.push(Flow::row(4).align(Align::End).of(buttons));
        }
        rows
    }

    impl<T: Clone + PartialEq + 'static> Component for Dialog<T> {
        type Props = Props<T>;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Dialog::<T>::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props<T>) -> Element {
            let skin = Skin::of(cx);
            let small = skin.bp < Breakpoint::Sm;
            let edge = skin.variant(p.variant);
            let shown = panel(&skin, edge, Column::of(rows(&skin, p, small)));
            let mut modal = Modal::new().child(shown).open(p.open).inner();
            modal = if small {
                modal.fill()
            } else {
                modal.width(p.size.cells())
            };
            // Esc is the first button's answer; a click away is nothing.
            let (buttons, on) = (p.buttons.clone(), p.on_answer.clone());
            modal = modal.on_close(move |reason| {
                if reason == CloseReason::Esc
                    && let Some((_, answer, _)) = buttons.first()
                {
                    fire(on.as_ref(), answer.clone());
                }
            });
            let (buttons, on, first) = (p.buttons.clone(), p.on_answer.clone(), p.on_key.clone());
            modal
                .on_key(move |key| {
                    if first.as_ref().is_some_and(|first| (first.0)(key)) {
                        return true;
                    }
                    let answer = if is_char(key, 'y') {
                        yes_no(&buttons, Answer::Yes)
                    } else if is_char(key, 'n') {
                        yes_no(&buttons, Answer::No)
                    } else {
                        None
                    };
                    answer.is_some_and(|answer| {
                        fire(on.as_ref(), answer);
                        true
                    })
                })
                .into()
        }
    }
}
