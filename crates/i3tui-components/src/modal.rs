//! Modal: a dialog over the screen that asks something and waits for an
//! answer. See docs/components/modal.md.

use std::marker::PhantomData;
use std::rc::Rc;

use i3tui_kernel::{Callback, Element, KeyEvent, element};
use i3tui_theme::Variant;

use crate::base::{Common, Slot, common_options};

/// A yes or a no, for a modal that asks one. With these as its answers,
/// `y` and `n` answer it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
    /// Yes, go ahead.
    Yes,
    /// No, don't.
    No,
}

/// How wide a modal is, from `Sm` up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModalSize {
    /// 40 cells.
    Narrow,
    /// 60 cells.
    #[default]
    Normal,
    /// 90 cells.
    Wide,
}

impl ModalSize {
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
pub struct Modal<T = Answer> {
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
    size: ModalSize,
    open: bool,
    on_answer: Option<Callback<T>>,
    on_key: Option<KeyFirst>,
}

/// A key handler tried before the modal's own keys, equal by identity.
#[derive(Clone)]
struct KeyFirst(Rc<dyn Fn(&KeyEvent) -> bool>);

impl PartialEq for KeyFirst {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: Clone + PartialEq + 'static> Modal<T> {
    /// A closed modal saying `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            props: Props {
                message: message.into(),
                title: None,
                body: Slot::default(),
                buttons: Vec::new(),
                variant: Variant::Primary,
                size: ModalSize::Normal,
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
    pub fn size(mut self, size: ModalSize) -> Self {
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

    /// Offered each key that reaches the modal before its own Esc, `y`
    /// and `n`. Keys stop at an open modal, so this is how one answers a
    /// key of its own. Give back true when you took it.
    #[must_use]
    pub fn on_key(mut self, f: impl Fn(&KeyEvent) -> bool + 'static) -> Self {
        self.props.on_key = Some(KeyFirst(Rc::new(f)));
        self
    }

    common_options!();
}

impl<T: Clone + PartialEq + 'static> From<Modal<T>> for Element {
    fn from(modal: Modal<T>) -> Self {
        modal
            .common
            .apply(element(imp::Modal(PhantomData), modal.props))
    }
}

mod imp {
    use std::any::Any;
    use std::marker::PhantomData;
    use std::rc::Rc;

    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;

    use super::{Answer, Props};
    use crate::base::{Align, Column, Flow, Para, Skin, Strip, bold, fire, is_char};
    use crate::button::Button;
    use crate::layer::{Anchor, Floating, Place, Want, Z, panel, use_layer};

    pub(super) struct Modal<T>(pub(super) PhantomData<T>);

    /// The answer `y` or `n` gives, when the answers are an [`Answer`].
    fn yes_no<T: Clone + 'static>(buttons: &[(String, T, bool)], want: Answer) -> Option<T> {
        buttons
            .iter()
            .find(|(_, v, _)| (v as &dyn Any).downcast_ref::<Answer>() == Some(&want))
            .map(|(_, v, _)| v.clone())
    }

    impl<T: Clone + PartialEq + 'static> Component for Modal<T> {
        type Props = Props<T>;

        fn render(&self, cx: &mut Cx, p: &Props<T>) -> Element {
            let skin = Skin::of(cx);
            let layer = use_layer(cx);
            if !p.open {
                return layer.hide();
            }
            let small = skin.bp < Breakpoint::Sm;
            let edge = skin.variant(p.variant);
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
            let width = if small {
                Want::Fill
            } else {
                Want::Cells(p.size.cells())
            };
            let place = Place {
                anchor: Anchor::Center,
                width,
                height: Want::Measure(u16::MAX),
            };
            let mut floating = Floating::new(panel(&skin, edge, Column::of(rows)), place);
            floating.backdrop = true;
            floating.modal = true;
            let buttons = p.buttons.clone();
            let on = p.on_answer.clone();
            let first = p.on_key.clone();
            floating.on_key = Some(Rc::new(move |key: &KeyEvent| {
                if first.as_ref().is_some_and(|first| (first.0)(key)) {
                    return Handled::Yes;
                }
                let answer = if key.code == KeyCode::Esc {
                    buttons.first().map(|(_, v, _)| v.clone())
                } else if is_char(key, 'y') {
                    yes_no(&buttons, Answer::Yes)
                } else if is_char(key, 'n') {
                    yes_no(&buttons, Answer::No)
                } else {
                    None
                };
                match answer {
                    Some(answer) => {
                        fire(on.as_ref(), answer);
                        Handled::Yes
                    }
                    None => Handled::No,
                }
            }));
            layer.show(Z::Panel, floating)
        }
    }
}
