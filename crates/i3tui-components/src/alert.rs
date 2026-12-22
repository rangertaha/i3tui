//! Alert: a one-line message you can dismiss. See docs/components/alert.md.

use i3tui_kernel::{Callback, Element, element};
use i3tui_theme::Variant;

use crate::base::{Common, Reporter, Slot, common_options};
use i3tui_kernel::KeyAction;

/// A one-line message. One word at the start is in the variant's colour,
/// the rest of the line is plain text.
#[derive(Clone)]
pub struct Alert {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    message: String,
    title: Option<String>,
    variant: Variant,
    dismissible: bool,
    action: Option<Slot>,
    on_close: Option<Callback<()>>,
    source: Option<String>,
    report: Reporter,
}

impl Alert {
    /// The keys it takes, as help lists them.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new(
        "dismiss",
        &["Esc", "x"],
        "dismiss it, when dismissible",
    )];

    /// An Info alert saying `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            props: Props {
                message: message.into(),
                title: None,
                variant: Variant::Info,
                dismissible: false,
                action: None,
                on_close: None,
                source: None,
                report: Reporter::default(),
            },
            common: Common::default(),
        }
    }

    /// Where it came from, for the notification centre. `app` by default.
    #[must_use]
    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.props.source = Some(source.into());
        self
    }

    /// The word before the message, in capitals. Only its first word is used.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Its colour and word. Info by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// Draws `✕`, and takes `Esc` and `x` while it has focus.
    #[must_use]
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.props.dismissible = dismissible;
        self
    }

    /// One control at the right of the line, such as a button.
    #[must_use]
    pub fn action(mut self, action: impl Into<Element>) -> Self {
        self.props.action = Some(Slot::new(vec![action.into()]));
        self
    }

    /// Called when it's dismissed. Hide it here.
    #[must_use]
    pub fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.props.on_close = Some(Callback::new(move |()| f()));
        self
    }

    common_options!();
}

impl From<Alert> for Element {
    fn from(mut alert: Alert) -> Self {
        alert.props.report = alert.common.reporter();
        alert.common.apply(element(imp::Alert, alert.props))
    }
}

/// The variant's own word: Primary and Secondary say `NOTE`.
pub(crate) fn word(variant: Variant) -> Option<&'static str> {
    match variant {
        Variant::Primary | Variant::Secondary => Some("NOTE"),
        v => v.word(),
    }
}

impl Props {
    /// The word drawn, or its letter when there's room for only that.
    fn word(&self, short: bool) -> Option<String> {
        let word = match &self.title {
            Some(title) => title.split_whitespace().next()?.to_uppercase(),
            None => word(self.variant)?.to_owned(),
        };
        if short {
            word.chars().next().map(String::from)
        } else {
            Some(word)
        }
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Variant;

    use super::Props;
    use crate::base::{Flow, Grow, Skin, Strip, bold, clicked, fire, is_char};

    pub(super) struct Alert;

    impl Component for Alert {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Alert::KEYS;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let skin = Skin::of(cx);
            // Kept in the notification centre once, as it appears.
            let notices = crate::notifications::use_notifications(cx);
            let said = (props.message.clone(), props.variant, props.source.clone());
            cx.use_effect(said, move |(message, variant, source)| {
                let notice = crate::notifications::Notified::new(
                    crate::notifications::Level::of(*variant),
                    source.clone().unwrap_or_else(|| "app".to_owned()),
                    message.clone(),
                );
                let _ = notices.push(&notice);
            });
            let colour = skin.variant(props.variant);
            let surface = skin.surface(props.variant);
            let muted = props.variant == Variant::Secondary;
            let mut mark = if muted {
                skin.muted()
            } else {
                skin.ink(colour)
            };
            let mut text = skin.text();
            // Light and Dark have their colour as the ground: the mark,
            // word and message take what reads on it, else Light is
            // light on light.
            if let Some(ground) = surface {
                mark = mark.patch(ground);
                text = text.patch(ground);
            }
            let mut line = Strip::new().seg("┃ ", mark);
            if let Some(word) = props.word(skin.bp < Breakpoint::Sm) {
                let space = if skin.bp < Breakpoint::Sm { " " } else { "  " };
                line = line.seg(word, mark.patch(bold())).seg(space, text);
            }
            line = line.fit(props.message.clone(), text);
            if let Some(ground) = surface {
                line = line.ground(ground);
            }
            let mut parts: Vec<Element> = vec![Element::from(line).hint(Grow)];
            if let Some(action) = &props.action {
                parts.extend(action.iter());
            }
            let dismiss = props.on_close.clone().filter(|_| props.dismissible);
            let sender = props.report.sender(cx);
            let heard = dismiss.is_some() || (props.dismissible && sender.listening());
            if props.dismissible {
                let (on, sender) = (dismiss.clone(), sender.clone());
                let close = Strip::new().seg("✕", skin.muted());
                parts.push(clicked(close.into(), move || {
                    fire(on.as_ref(), ());
                    sender.send("close", ());
                }));
            }
            Flow::row(2)
                .of(parts)
                .focusable(props.dismissible)
                .on_key(move |key: &KeyEvent| {
                    let out = key.code == KeyCode::Esc || is_char(key, 'x');
                    if out && heard {
                        fire(dismiss.as_ref(), ());
                        sender.send("close", ());
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                })
        }
    }
}
