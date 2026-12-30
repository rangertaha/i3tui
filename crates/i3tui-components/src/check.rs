//! `Check`, `Radio` and `Switch`. See docs/forms/check.md.

use i3tui_kernel::{Callback, Element, element};
use i3tui_theme::Variant;

use crate::base::{Common, common_options};
use crate::form::Field;
use i3tui_kernel::KeyAction;

/// A yes or no box.
#[derive(Clone)]
pub struct Check {
    props: CheckProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct CheckProps {
    label: String,
    on: bool,
    indeterminate: bool,
    switch: bool,
    variant: Variant,
    on_change: Option<Callback<bool>>,
}

impl CheckProps {
    fn new(label: &str, on: bool, switch: bool) -> Self {
        Self {
            label: label.to_owned(),
            on,
            indeterminate: false,
            switch,
            variant: Variant::Primary,
            on_change: None,
        }
    }
}

impl Check {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] =
        &[KeyAction::new("toggle", &["Space"], "tick or untick it")];

    /// A box labelled `label`, ticked when `on`.
    #[must_use]
    pub fn new(label: &str, on: bool) -> Self {
        Self {
            props: CheckProps::new(label, on, false),
            common: Common::default(),
        }
    }

    /// A box tied to one field of a form's value.
    #[must_use]
    pub fn bind(field: Field<bool>, label: &str) -> Self {
        let on = field.get();
        Self::new(label, on).on_change(move |b| field.set(b))
    }

    /// Drawn `[-]`, partly on.
    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.props.indeterminate = indeterminate;
        self
    }

    /// The mark's colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// Called with the new state when it's toggled.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Check> for Element {
    fn from(check: Check) -> Self {
        check.common.apply(element(imp::Check, check.props))
    }
}

/// A check drawn as a toggle.
#[derive(Clone)]
pub struct Switch {
    props: CheckProps,
    common: Common,
}

impl Switch {
    /// What it does from the keyboard, and with which keys: a check's,
    /// remapped under `[keys.check]`.
    pub const KEYS: &'static [KeyAction] = Check::KEYS;

    /// A toggle labelled `label`, on when `on`.
    #[must_use]
    pub fn new(label: &str, on: bool) -> Self {
        Self {
            props: CheckProps::new(label, on, true),
            common: Common::default(),
        }
    }

    /// A toggle tied to one field of a form's value.
    #[must_use]
    pub fn bind(field: Field<bool>, label: &str) -> Self {
        let on = field.get();
        Self::new(label, on).on_change(move |b| field.set(b))
    }

    /// The knob's colour when on. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// Called with the new state when it's toggled.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Switch> for Element {
    fn from(switch: Switch) -> Self {
        switch.common.apply(element(imp::Switch, switch.props))
    }
}

/// One of a few choices.
#[derive(Clone)]
pub struct Radio {
    props: RadioProps,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct RadioProps {
    labels: Vec<String>,
    selected: usize,
    inline: bool,
    variant: Variant,
    on_change: Option<Callback<usize>>,
}

impl Radio {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["j", "Down", "l", "Right"], "the option after"),
        KeyAction::new("prev", &["k", "Up", "h", "Left"], "the option before"),
        KeyAction::new("first", &["Home"], "the first option"),
        KeyAction::new("last", &["End", "G"], "the last option"),
        KeyAction::new("choose", &["Space"], "choose it"),
    ];

    /// One choice per label.
    #[must_use]
    pub fn new<'a>(labels: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            props: RadioProps {
                labels: labels.into_iter().map(str::to_owned).collect(),
                selected: 0,
                inline: false,
                variant: Variant::Primary,
                on_change: None,
            },
            common: Common::default(),
        }
    }

    /// Choices tied to one field of a form's value, its index.
    #[must_use]
    pub fn bind<'a>(field: Field<usize>, labels: impl IntoIterator<Item = &'a str>) -> Self {
        let at = field.get();
        Self::new(labels)
            .selected(at)
            .on_change(move |i| field.set(i))
    }

    /// The chosen one. The first by default.
    #[must_use]
    pub fn selected(mut self, i: usize) -> Self {
        self.props.selected = i;
        self
    }

    /// In a row instead of a column, stacked when they don't fit.
    #[must_use]
    pub fn inline(mut self, inline: bool) -> Self {
        self.props.inline = inline;
        self
    }

    /// The mark's colour. Primary by default.
    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.props.variant = variant;
        self
    }

    /// Called with the index of the choice made.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Radio> for Element {
    fn from(radio: Radio) -> Self {
        radio.common.apply(element(imp::Radio, radio.props))
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyEvent};

    use super::{CheckProps, RadioProps};
    use crate::base::{
        ByWidth, Column, Flow, Skin, Strip, bold, clicked, fire, focus_style, is_char, line_step,
        step,
    };
    use crate::field::use_field;
    use i3tui_text::cells::width;

    pub(super) struct Check;

    /// A switch: drawn as a check is, its own kind so its keys remap
    /// under `[keys.switch]`.
    pub(super) struct Switch;

    impl Component for Switch {
        type Props = CheckProps;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Switch::KEYS;

        fn render(&self, cx: &mut Cx, p: &CheckProps) -> Element {
            Check.render(cx, p)
        }
    }

    impl Component for Check {
        type Props = CheckProps;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Check::KEYS;

        fn render(&self, cx: &mut Cx, p: &CheckProps) -> Element {
            let skin = Skin::of(cx);
            let on = crate::base::use_follow_remote(cx, &p.on, serde_json::Value::as_bool);
            let state = if on.get() { "on" } else { "off" };
            let _ = use_field(cx, Some(&p.label), state, None);
            let mark = skin.ink(skin.variant(p.variant)).patch(bold());
            let strip = if p.switch {
                let (knob, word) = if on.get() {
                    ("●━━", " on")
                } else {
                    ("━━○", " off")
                };
                let knob_style = if on.get() { mark } else { skin.muted() };
                Strip::new()
                    .fit(format!("{}  ", p.label), skin.text())
                    .seg(knob, knob_style)
                    .seg(format!(" {word}"), skin.muted())
            } else {
                let glyph = if p.indeterminate {
                    "[-]"
                } else if on.get() {
                    "[x]"
                } else {
                    "[ ]"
                };
                Strip::new()
                    .seg(glyph, mark)
                    .seg(" ", skin.text())
                    .fit(p.label.clone(), skin.text())
            };
            let change = p.on_change.clone();
            let toggle = move || {
                let now = !on.get();
                on.set(now);
                fire(change.as_ref(), now);
            };
            let press = toggle.clone();
            let el = Element::from(strip.focus(focus_style()))
                .focusable(true)
                .on_key(move |key: &KeyEvent| {
                    if is_char(key, ' ') && key.mods.is_empty() {
                        press();
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                });
            clicked(el, toggle)
        }
    }

    pub(super) struct Radio;

    impl Component for Radio {
        type Props = RadioProps;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Radio::KEYS;

        fn render(&self, cx: &mut Cx, p: &RadioProps) -> Element {
            let skin = Skin::of(cx);
            let n = p.labels.len();
            let chosen = crate::base::use_follow_remote(cx, &p.selected, crate::base::remote_index);
            // On the one chosen, whoever chose it.
            let cursor = crate::base::use_follow(cx, &chosen.get());
            let at = cursor.get().min(n.saturating_sub(1));
            let picked = chosen.get();
            let _ = use_field(cx, None, &picked.to_string(), None);
            let mark = skin.ink(skin.variant(p.variant)).patch(bold());
            let change = p.on_change.clone();
            let choose = move |i: usize| {
                cursor.set(i);
                chosen.set(i);
                fire(change.as_ref(), i);
            };
            let items = |gap: &str| -> Vec<Element> {
                p.labels
                    .iter()
                    .enumerate()
                    .map(|(i, label)| {
                        let glyph = if i == picked { "(•)" } else { "( )" };
                        let mut strip = Strip::new()
                            .seg(glyph, mark)
                            .seg(" ", skin.text())
                            .seg(label.clone(), skin.text());
                        if !gap.is_empty() && i + 1 < n {
                            strip = strip.seg(gap.to_owned(), skin.text());
                        }
                        // The option you're on glows, as a list's row does.
                        if i == at {
                            strip = strip.focus(skin.cursor());
                        }
                        let choose = choose.clone();
                        clicked(strip.into(), move || choose(i))
                    })
                    .collect()
            };
            let column = Column::of(items(""));
            let el = if p.inline {
                let row_w = p
                    .labels
                    .iter()
                    .map(|l| width(l).get() + 4)
                    .sum::<u16>()
                    .saturating_add(3 * u16::try_from(n.saturating_sub(1)).unwrap_or(0));
                ByWidth::of(row_w, Flow::row(0).of(items("   ")), column)
            } else {
                column
            };
            el.focusable(n > 0).on_key(move |key: &KeyEvent| {
                if is_char(key, ' ') && key.mods.is_empty() {
                    choose(at);
                    return Handled::Yes;
                }
                match line_step(key).or_else(|| step(key)) {
                    Some(s) => {
                        cursor.set(s.from(at, n));
                        Handled::Yes
                    }
                    None => Handled::No,
                }
            })
        }
    }
}
