//! `Button` and `ButtonGroup`. See docs/components/buttons.md.

use std::time::Duration;

use i3tui_kernel::{Callback, Component, Cx, Element, element};
use i3tui_theme::Variant;
use ratatui_core::style::Style;

use crate::base::{
    Common, Flow, Skin, Strip, bold, clicked, common_options, fire, focus_style, is_press, step,
    use_frame,
};
use crate::spinner::SpinnerStyle;

/// Does something when pressed: its label on a block of colour.
#[derive(Clone)]
pub struct Button {
    props: ButtonProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct ButtonProps {
    label: String,
    variant: Variant,
    outline: bool,
    disabled: bool,
    loading: bool,
    on_press: Option<Callback<()>>,
}

impl Button {
    /// A Secondary button labelled `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            props: ButtonProps {
                label: label.into(),
                variant: Variant::Secondary,
                outline: false,
                disabled: false,
                loading: false,
                on_press: None,
            },
            common: Common::default(),
        }
    }

    /// Its colour.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// The label in the colour, with no block behind it.
    #[must_use]
    pub fn outline(mut self, outline: bool) -> Self {
        self.props.outline = outline;
        self
    }

    /// Drawn muted, skipped by Tab, and takes no presses.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.props.disabled = disabled;
        self
    }

    /// A spinner before the label, and no presses.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.props.loading = loading;
        self
    }

    /// Called on Enter, Space or a click.
    #[must_use]
    pub fn on_press(mut self, f: impl Fn() + 'static) -> Self {
        self.props.on_press = Some(Callback::new(move |()| f()));
        self
    }

    common_options!();
}

impl From<Button> for Element {
    fn from(button: Button) -> Self {
        button.common.apply(element(imp::Button, button.props))
    }
}

/// A button's label and style as drawn, focus aside.
fn face(skin: &Skin, props: &ButtonProps) -> (String, Style) {
    let plain = skin.look.plain;
    if props.disabled {
        let text = if plain {
            format!("[ {} ] (off)", props.label)
        } else {
            format!("[{}]", props.label)
        };
        let style = if plain {
            Style::new()
        } else {
            skin.muted().bg(skin.shade())
        };
        return (text, style);
    }
    // On a ground the brackets take the padding's place, as its first and
    // last cells; plain, with no ground, they stand a space off the label.
    let text = if plain {
        format!("[ {} ]", props.label)
    } else {
        format!("[{}]", props.label)
    };
    let colour = match props.variant {
        Variant::Secondary if !props.outline => skin.shade(),
        v => skin.variant(v),
    };
    let mut style = if props.outline {
        skin.ink(colour)
    } else {
        skin.block(colour)
    };
    if props.variant == Variant::Primary {
        style = style.patch(bold());
    }
    (text, style)
}

/// What a loading button draws: a spinner in its block, so it ticks only
/// while it's loading.
#[derive(Clone, PartialEq)]
struct LoadingProps {
    text: String,
    style: Style,
}

struct Loading;

impl Component for Loading {
    type Props = LoadingProps;

    fn render(&self, cx: &mut Cx, props: &LoadingProps) -> Element {
        let still = Skin::of(cx).look.still;
        let n = use_frame(cx, Duration::from_millis(80), still);
        // The spinner inside the brackets, before the label.
        let label = props.text.strip_prefix('[').unwrap_or(&props.text);
        let label = label.strip_prefix(' ').unwrap_or(label);
        Strip::new()
            .seg(format!("[{} ", SpinnerStyle::Braille.frame(n)), props.style)
            .seg(label.to_owned(), props.style)
            .focus(focus_style())
            .into()
    }
}

/// Related buttons in one row. With `.selected` it's a toggle group, the
/// chosen one filled.
#[derive(Clone)]
pub struct ButtonGroup {
    props: GroupProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct GroupProps {
    labels: Vec<String>,
    selected: Option<usize>,
    variant: Variant,
    on_change: Option<Callback<usize>>,
}

impl ButtonGroup {
    /// One button per label.
    #[must_use]
    pub fn new(labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            props: GroupProps {
                labels: labels.into_iter().map(Into::into).collect(),
                selected: None,
                variant: Variant::Primary,
                on_change: None,
            },
            common: Common::default(),
        }
    }

    /// The chosen button, which makes it a toggle group.
    #[must_use]
    pub fn selected(mut self, i: usize) -> Self {
        self.props.selected = Some(i);
        self
    }

    /// The chosen button's colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// Called with a button's index when it's chosen: by `h` and `l`,
    /// Enter, Space or a click.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<ButtonGroup> for Element {
    fn from(group: ButtonGroup) -> Self {
        group.common.apply(element(imp::ButtonGroup, group.props))
    }
}

mod imp {
    use super::{
        ButtonProps, Component, Cx, Element, Flow, GroupProps, Loading, LoadingProps, Skin, Strip,
        bold, clicked, face, fire, focus_style, is_press, step,
    };
    use i3tui_kernel::{Handled, KeyEvent};

    pub(super) struct Button;

    impl Component for Button {
        type Props = ButtonProps;

        fn render(&self, cx: &mut Cx, props: &ButtonProps) -> Element {
            let skin = Skin::of(cx);
            let (text, style) = face(&skin, props);
            let inner: Element = if props.loading {
                i3tui_kernel::element(Loading, LoadingProps { text, style }).pause_when_hidden()
            } else {
                let strip = Strip::new().seg(text, style);
                if props.disabled {
                    strip.into()
                } else {
                    strip.focus(focus_style()).into()
                }
            };
            let live = !props.disabled && !props.loading;
            let press = props.on_press.clone().filter(|_| live);
            let on_click = press.clone();
            let el = inner
                .focusable(!props.disabled)
                .on_key(move |key: &KeyEvent| {
                    if is_press(key) && press.is_some() {
                        fire(press.as_ref(), ());
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                });
            clicked(el, move || fire(on_click.as_ref(), ()))
        }
    }

    pub(super) struct ButtonGroup;

    impl Component for ButtonGroup {
        type Props = GroupProps;

        fn render(&self, cx: &mut Cx, props: &GroupProps) -> Element {
            let skin = Skin::of(cx);
            // Where the keys are, when the group doesn't say what's chosen.
            let cursor = cx.use_state(|| 0usize);
            let len = props.labels.len();
            let at = props
                .selected
                .unwrap_or_else(|| cursor.get())
                .min(len.saturating_sub(1));
            let chosen = skin.block(skin.variant(props.variant));
            let rest = skin.block(skin.shade());
            let plain = skin.look.plain;
            let buttons = props.labels.iter().enumerate().map(|(i, label)| {
                let on = props.selected == Some(i);
                let text = match (plain, on) {
                    (true, true) => format!("[{label}]"),
                    _ => format!(" {label} "),
                };
                let mut strip = if on {
                    Strip::new().seg(text, chosen.patch(bold()))
                } else {
                    Strip::new().seg(text, rest)
                };
                if i == at {
                    strip = strip.focus(focus_style());
                }
                let change = props.on_change.clone();
                clicked(strip.into(), move || {
                    cursor.set(i);
                    fire(change.as_ref(), i);
                })
            });
            let change = props.on_change.clone();
            Flow::row(1)
                .wrap()
                .of(buttons)
                .focusable(len > 0)
                .on_key(move |key: &KeyEvent| {
                    let to = match step(key) {
                        Some(s) => s.from(at, len),
                        None if is_press(key) => at,
                        None => return Handled::No,
                    };
                    cursor.set(to);
                    if to != at || is_press(key) {
                        fire(change.as_ref(), to);
                    }
                    Handled::Yes
                })
        }
    }
}
