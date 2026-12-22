//! The quit dialog: when you quit with work in flight it lists what's
//! running and asks first. See docs/components/quit-ask.md.

use i3tui_kernel::{Cx, Element, KeyCode, Mods, Module, Registry, Stack, component};
use i3tui_rows::num;
use i3tui_runtime::{Active, UseRuntime};
use i3tui_theme::Variant;

use crate::base::{Column, Common, Skin, Slot, Strip, common_options};
use crate::{Answer, Dialog};

/// Asks before the app quits while work is in flight: a script running,
/// a busy service, or what a component added with `Runtime::begin`. It
/// lists each by name, kind and progress, with Stay (and Esc) and Quit
/// anyway. A second quit while it asks quits. With nothing in flight
/// the app quits at once, and a signal or a panic never asks.
///
/// The [`RuntimeUi`] module puts one around every root.
pub struct QuitAsk {
    props: AskProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct AskProps {
    child: Slot,
}

impl QuitAsk {
    /// The dialog over `child`.
    #[must_use]
    pub fn new(child: impl Into<Element>) -> Self {
        Self {
            props: AskProps {
                child: Slot::new(vec![child.into()]),
            },
            common: Common::default(),
        }
    }

    common_options!();
}

impl From<QuitAsk> for Element {
    fn from(ask: QuitAsk) -> Self {
        ask.common.apply(component(quit_ask, ask.props))
    }
}

/// One line of the list: `build  script  40%`.
fn line(active: &Active) -> String {
    let progress = active
        .progress
        .map(|done| format!("  {}%", num::fixed(done.get() * 100.0, 0)))
        .unwrap_or_default();
    format!("{}  {}{progress}", active.name, active.kind)
}

fn quit_ask(cx: &mut Cx, props: &AskProps) -> Element {
    let skin = Skin::of(cx);
    let rt = cx.use_runtime();
    cx.use_effect(rt.clone(), |rt| {
        rt.add_asker();
        let rt = rt.clone();
        move || rt.remove_asker()
    });
    let asking = rt.asking();
    let active = if asking { rt.active() } else { Vec::new() };
    let message = if active.is_empty() {
        "Nothing is running now.".to_owned()
    } else {
        "Quitting stops these:".to_owned()
    };
    let list = Column::of(
        active
            .iter()
            .map(|active| Strip::new().fit(line(active), skin.text()).into()),
    );
    let answer = rt.clone();
    let again = rt.clone();
    let dialog = Dialog::new(message)
        .title("Quit while work is running?")
        .variant(Variant::Warning)
        .child(list)
        .button("Stay", Answer::No)
        .button_primary("Quit anyway", Answer::Yes)
        .open(asking)
        // Keys stop at the dialog, so a second quit is answered here.
        .on_key(move |key| {
            let quits = matches!(
                (key.code, key.mods),
                (KeyCode::Char('q'), Mods::NONE) | (KeyCode::Char('c'), Mods::CTRL)
            );
            if quits {
                again.quit_anyway();
            }
            quits
        })
        .on_answer(move |a| {
            if a == Answer::Yes {
                answer.quit_anyway();
            } else {
                answer.stay();
            }
        });
    props
        .child
        .iter()
        .fold(Stack::new(), Stack::child)
        .child(dialog)
        .into()
}

/// A module that puts a [`QuitAsk`] around every view's root, so quitting
/// with work in flight asks first. Add it after `Overlays`.
#[derive(Clone, Copy, Debug, Default)]
pub struct RuntimeUi;

impl Module for RuntimeUi {
    fn name(&self) -> &'static str {
        "runtime-ui"
    }

    fn register(&self, reg: &mut Registry) {
        reg.wrap_root(|root| QuitAsk::new(root).into());
    }
}
