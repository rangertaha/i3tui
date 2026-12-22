//! Link: text that opens a URL or does something when followed. See
//! docs/components/link.md.

use i3tui_kernel::{Callback, Element, element};
use i3tui_theme::Variant;

use crate::base::{Common, Reporter, common_options};
use i3tui_kernel::KeyAction;

/// Underlined text you follow with Enter or a click. With a URL, the
/// host opens it in the system's browser, and the URL shows beside the
/// link while it has focus or the pointer rests on it.
#[derive(Clone)]
pub struct Link {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    label: String,
    url: Option<String>,
    variant: Option<Variant>,
    on_press: Option<Callback<()>>,
    on_open: Option<Callback<String>>,
    report: Reporter,
}

impl Link {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new("follow", &["Enter"], "follow it")];

    /// A link saying `label`, going nowhere yet.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            props: Props {
                label: label.into(),
                url: None,
                variant: None,
                on_press: None,
                on_open: None,
                report: Reporter::default(),
            },
            common: Common::default(),
        }
    }

    /// A link saying `label` that opens `url`.
    #[must_use]
    pub fn to(label: impl Into<String>, url: impl Into<String>) -> Self {
        Self::new(label).url(url)
    }

    /// The URL it opens, handed to the host's browser when followed.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.props.url = Some(url.into());
        self
    }

    /// Its colour. The theme's link colour (`info`) by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = Some(variant);
        self
    }

    /// Calls `f` each time it's followed: Enter on it or a click.
    #[must_use]
    pub fn on_press(mut self, f: impl Fn() + 'static) -> Self {
        self.props.on_press = Some(Callback::new(move |()| f()));
        self
    }

    /// Calls `f` with its URL each time it's followed with no host's
    /// browser above it to open it: this is where the app opens it
    /// itself. Where the host opens it, `f` isn't called, so nothing
    /// opens it twice.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.props.on_open = Some(Callback::new(move |url: String| f(&url)));
        self
    }

    common_options!();
}

impl From<Link> for Element {
    fn from(mut link: Link) -> Self {
        link.props.report = link.common.reporter();
        link.common.apply(element(imp::Link, link.props))
    }
}

mod imp {
    use i3tui_kernel::{Browser, Component, Cx, Element, Handled, KeyCode, KeyEvent};
    use i3tui_theme::Role;
    use ratatui_core::style::{Modifier, Style};

    use super::Props;
    use crate::base::{Skin, Strip, clicked, fire, focus_style};
    use crate::tooltip::{Tooltip, WithTooltip};

    pub(super) struct Link;

    impl Component for Link {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Link::KEYS;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let browser = cx.use_context::<Browser>();
            let sender = p.report.sender(cx);
            // Underlined in any look, so it reads as a link without colour.
            let colour = p
                .variant
                .map_or_else(|| skin.role(Role::Info), |v| skin.variant(v));
            let style = skin
                .ink(colour)
                .patch(Style::new().add_modifier(Modifier::UNDERLINED));
            let strip = Strip::new()
                .fit(p.label.clone(), style)
                .focus(focus_style());
            let (url, press, open, label) = (
                p.url.clone(),
                p.on_press.clone(),
                p.on_open.clone(),
                p.label.clone(),
            );
            let follow = move || {
                if let Some(url) = &url {
                    // The host's browser opens it; else the app is told.
                    if let Some(browser) = &browser {
                        browser.open(url.clone());
                    } else {
                        fire(open.as_ref(), url.clone());
                        sender.send("open", url);
                    }
                }
                fire(press.as_ref(), ());
                sender.send("press", &label);
            };
            let on_click = follow.clone();
            let el = Element::from(strip)
                .focusable(true)
                .on_key(move |key: &KeyEvent| {
                    if key.code == KeyCode::Enter && key.mods.is_empty() {
                        follow();
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                });
            let el = clicked(el, on_click);
            match &p.url {
                Some(url) => el.tooltip(Tooltip::new(url.clone())),
                None => el,
            }
        }
    }
}
