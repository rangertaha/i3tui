//! `Stepper`: a form in steps, each checked before the next. See
//! docs/forms/stepper.md.

use std::rc::Rc;

use i3tui_kernel::{Callback, Element, element};

use crate::base::{Common, common_options};
use crate::field::FieldError;
use i3tui_kernel::KeyAction;

/// A check of a whole step, past its fields' own.
type StepCheck = Rc<dyn Fn() -> Result<(), String>>;

/// One step of a [`Stepper`].
#[derive(Clone)]
pub struct Step {
    name: String,
    content: Option<Element>,
    describe: Option<String>,
    validate: Option<StepCheck>,
    optional: bool,
}

impl Step {
    /// A step named `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            content: None,
            describe: None,
            validate: None,
            optional: false,
        }
    }

    /// The step's fields.
    #[must_use]
    pub fn content(mut self, content: impl Into<Element>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// A muted line under its name, at `Lg` and when vertical.
    #[must_use]
    pub fn describe(mut self, text: impl Into<String>) -> Self {
        self.describe = Some(text.into());
        self
    }

    /// A check before going on, for rules that span fields. Its error is
    /// said in the bar.
    #[must_use]
    pub fn validate(mut self, f: impl Fn() -> Result<(), String> + 'static) -> Self {
        self.validate = Some(Rc::new(f));
        self
    }

    /// Can be left empty: `Next` goes past it unchecked.
    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }
}

/// You moved to another step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepChanged {
    /// The step you were on.
    pub from: usize,
    /// The step you're on now.
    pub to: usize,
}

/// `Next` found fields in error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepBlocked {
    /// The step you're on.
    pub step: usize,
    /// What's wrong.
    pub errors: Vec<FieldError>,
}

/// The last step's button passed every check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepperDone;

/// It was closed before the end, with `Esc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepperCancelled {
    /// The step it was on.
    pub step: usize,
}

/// The steps, equal only to themselves.
#[derive(Clone)]
struct Steps(Rc<Vec<Step>>);

impl PartialEq for Steps {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A form in steps, each checked before the next.
#[derive(Clone)]
pub struct Stepper {
    props: Props,
    steps: Vec<Step>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    title: Option<String>,
    steps: Steps,
    vertical: bool,
    linear: bool,
    current: usize,
    finish: String,
    on_done: Option<Callback<()>>,
    on_cancel: Option<Callback<()>>,
}

impl Default for Stepper {
    fn default() -> Self {
        Self::new()
    }
}

impl Stepper {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["Enter"], "the next step, or finish on the last"),
        KeyAction::new("finish", &["Ctrl-s"], "finish, on the last step"),
        KeyAction::new("cancel", &["Esc"], "cancel"),
    ];

    /// A stepper with no steps.
    #[must_use]
    pub fn new() -> Self {
        Self {
            props: Props {
                title: None,
                steps: Steps(Rc::new(Vec::new())),
                vertical: false,
                linear: true,
                current: 0,
                finish: "Done".into(),
                on_done: None,
                on_cancel: None,
            },
            steps: Vec::new(),
            common: Common::default(),
        }
    }

    /// The name on its border.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Adds a step, after the ones before it.
    #[must_use]
    pub fn step(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }

    /// The steps in a column at the left.
    #[must_use]
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.props.vertical = vertical;
        self
    }

    /// Only to steps you've reached. On by default.
    #[must_use]
    pub fn linear(mut self, linear: bool) -> Self {
        self.props.linear = linear;
        self
    }

    /// The step shown, from your own state.
    #[must_use]
    pub fn current(mut self, i: usize) -> Self {
        self.props.current = i;
        self
    }

    /// The last step's button. `Done` by default.
    #[must_use]
    pub fn finish(mut self, label: impl Into<String>) -> Self {
        self.props.finish = label.into();
        self
    }

    /// Called when the last step's button passes every check.
    #[must_use]
    pub fn on_done(mut self, f: impl Fn() + 'static) -> Self {
        self.props.on_done = Some(Callback::new(move |()| f()));
        self
    }

    /// Called on `Esc`, before the end.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.props.on_cancel = Some(Callback::new(move |()| f()));
        self
    }

    common_options!();
}

impl From<Stepper> for Element {
    fn from(stepper: Stepper) -> Self {
        let mut props = stepper.props;
        props.steps = Steps(Rc::new(stepper.steps));
        stepper.common.apply(element(imp::Stepper, props))
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent, Provider, State};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::{Role, Variant};

    use super::{Props, StepBlocked, StepChanged, StepperCancelled, StepperDone};
    use crate::base::{Column, Flow, Grow, Skin, Strip, bold, clicked, fire};
    use crate::button::Button;
    use crate::card::Card;
    use crate::field::{Registry, is_ctrl, is_plain};
    use i3tui_text::cells::width;

    pub(super) struct Stepper;

    impl Component for Stepper {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Stepper::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let steps = p.steps.0.clone();
            let n = steps.len();
            let at_state =
                crate::base::use_follow_remote(cx, &p.current, crate::base::remote_index);
            let reached = cx.use_state(|| p.current);
            // Code moving `current` on reaches the steps before it too, as
            // finishing them would.
            let reached_for = cx.use_ref(|| p.current);
            if *reached_for.borrow() != p.current {
                *reached_for.borrow_mut() = p.current;
                if p.current > reached.get() {
                    reached.set(p.current);
                }
            }
            let errors: State<Vec<usize>> = cx.use_state(Vec::new);
            let message = cx.use_state(|| None::<String>);
            let registry = cx.use_ref(Registry::default).borrow().clone();
            let emit = cx.emitter();
            let at = at_state.get().min(n.saturating_sub(1));
            let last = at + 1 == n;
            if n == 0 {
                return Strip::new().into();
            }

            // Fewer steps than before: on the last of them.
            let here = move || at_state.get().min(n - 1);
            let go = move |to: usize| {
                let from = here();
                if to != from && to < n {
                    at_state.set(to);
                    message.set(None);
                    emit.emit(StepChanged { from, to });
                }
            };
            let linear = p.linear;
            let goto = move |to: usize| {
                if !linear || to <= reached.get() {
                    go(to);
                } else {
                    message.set(Some("Finish this step first".into()));
                }
            };
            let next = {
                let steps = steps.clone();
                let registry = registry.clone();
                let done = p.on_done.clone();
                move || {
                    let at = here();
                    let Some(step) = steps.get(at) else { return };
                    let mut found = if step.optional {
                        Vec::new()
                    } else {
                        registry.check_all()
                    };
                    let mut said = None;
                    if !step.optional
                        && let Some(Err(why)) = step.validate.as_ref().map(|f| f())
                    {
                        said = Some(why.clone());
                        found.push(crate::field::FieldError {
                            label: step.name.clone(),
                            message: why,
                        });
                    }
                    let mut counts = errors.get();
                    counts.resize(n, 0);
                    counts[at] = found.len();
                    errors.set(counts);
                    if !found.is_empty() {
                        let fix = found.len();
                        message.set(Some(said.unwrap_or_else(|| {
                            if fix == 1 {
                                "Fix 1 field to go on".into()
                            } else {
                                format!("Fix {fix} fields to go on")
                            }
                        })));
                        emit.emit(StepBlocked {
                            step: at,
                            errors: found,
                        });
                        return;
                    }
                    if at + 1 < n {
                        reached.set(reached.get().max(at + 1));
                        go(at + 1);
                        return;
                    }
                    // The end: every step's own check again, earlier ones too.
                    for (i, step) in steps.iter().enumerate() {
                        if !step.optional
                            && let Some(Err(why)) = step.validate.as_ref().map(|f| f())
                        {
                            go(i);
                            message.set(Some(why));
                            return;
                        }
                    }
                    emit.emit(StepperDone);
                    fire(done.as_ref(), ());
                }
            };
            let back = move || {
                let at = here();
                if at > 0 {
                    go(at - 1);
                }
            };

            // The steps row.
            let bp = skin.bp;
            let counts = errors.get();
            let chip = if skin.look.plain {
                crate::base::focus_style()
            } else {
                skin.block(skin.glow()).patch(bold())
            };
            let done_word = skin.ink(skin.variant(Variant::Success)).patch(bold());
            let danger = skin.block(skin.role(Role::Danger));
            let band = if skin.look.plain {
                ratatui_core::style::Style::new()
            } else {
                skin.ground(skin.shade())
            };
            let item = |i: usize, named: bool, short_done: bool| -> Element {
                let step = &steps[i];
                let done = i < reached.get() && i != at;
                let mut strip = Strip::new();
                if done {
                    strip = strip.seg("DONE ", done_word);
                    strip = if short_done {
                        strip.seg(format!("{}", i + 1), skin.text())
                    } else {
                        strip.seg(step.name.clone(), skin.text())
                    };
                } else if i == at {
                    strip = strip.seg(format!(" {} {} ", i + 1, step.name), chip);
                } else if named {
                    strip = strip.seg(format!("{} {}", i + 1, step.name), skin.muted());
                } else {
                    strip = strip.seg(format!("{}", i + 1), skin.muted());
                }
                if step.optional && (named || i == at) {
                    strip = strip.seg("  OPTIONAL", skin.muted().patch(bold()));
                }
                if let Some(e) = counts.get(i).copied().filter(|e| *e > 0) {
                    strip = strip.seg("  ", skin.text()).seg(format!(" E:{e} "), danger);
                }
                clicked(strip.into(), move || goto(i))
            };
            let steps_row: Element = if p.vertical {
                Column::of((0..n).flat_map(|i| {
                    let mut rows = vec![item(i, true, false)];
                    if let Some(d) = &steps[i].describe {
                        rows.push(Strip::new().fit(format!("  {d}"), skin.muted()).into());
                    }
                    rows.push(Strip::new().into());
                    rows
                }))
            } else if bp < Breakpoint::Sm {
                Flow::row(2).of([
                    Element::from(
                        Strip::new()
                            .seg(format!(" {} {} ", at + 1, steps[at].name), chip)
                            .ground(band),
                    )
                    .hint(Grow),
                    Strip::new()
                        .seg(format!("{} of {n} ", at + 1), skin.muted())
                        .into(),
                ])
            } else {
                let named = bp >= Breakpoint::Md;
                let row = Flow::row(4).of((0..n).map(|i| item(i, named || i == at, !named)));
                if bp >= Breakpoint::Lg {
                    let widths: Vec<u16> = steps.iter().map(|s| width(&s.name).get() + 7).collect();
                    let notes = Flow::row(4).of(steps.iter().zip(&widths).map(|(s, w)| {
                        let d = s.describe.clone().unwrap_or_default();
                        Element::from(
                            Strip::new()
                                .fit(i3tui_text::cells::CellStr::new(&d).pad(*w), skin.muted()),
                        )
                    }));
                    Column::of([row, notes])
                } else {
                    row
                }
            };

            // The body, its fields checked by `Next`.
            let body = steps[at]
                .content
                .clone()
                .unwrap_or_else(|| Strip::new().into())
                .key(at);
            let body: Element = Provider::new(registry.clone()).child(body).into();

            // The bar.
            let next_c = next.clone();
            let next_label = if last {
                p.finish.clone()
            } else {
                "Next".into()
            };
            let mut bar: Vec<Element> = vec![
                Button::new("Back").disabled(at == 0).on_press(back).into(),
                Button::new(next_label)
                    .variant(Variant::Primary)
                    .on_press(next_c)
                    .into(),
            ];
            let right = match message.get() {
                Some(m) => Strip::new().fit(m, skin.ink(skin.role(Role::Danger))),
                None if bp < Breakpoint::Sm => Strip::new(),
                None => {
                    let mut s = Strip::new();
                    if bp >= Breakpoint::Md {
                        s = s.seg("Ctrl+p back  Ctrl+n next    ", skin.muted());
                    }
                    s.seg(format!("Step {} of {n}", at + 1), skin.muted())
                }
            };
            bar.push(Element::from(Strip::new()).hint(Grow));
            bar.push(right.into());
            let bar = Flow::row(1).of(bar);

            let content = if p.vertical {
                let side = steps
                    .iter()
                    .map(|s| width(&s.name).get() + 16)
                    .max()
                    .unwrap_or(0);
                let main = Column::of([body.hint(Grow), bar]);
                Flow::row(2).of([crate::base::Cap::of(side, steps_row), main.hint(Grow)])
            } else {
                Column::of([steps_row, Strip::new().into(), body.hint(Grow), bar])
            };
            let cancel = p.on_cancel.clone();
            let registry_k = registry.clone();
            let el = content.on_key(move |key: &KeyEvent| {
                if is_ctrl(key, 'n') {
                    next();
                    return Handled::Yes;
                }
                if is_ctrl(key, 'p') {
                    back();
                    return Handled::Yes;
                }
                if is_ctrl(key, 's') && here() + 1 == n {
                    next();
                    return Handled::Yes;
                }
                if is_plain(key, KeyCode::Enter) {
                    if registry_k.on_last() {
                        next();
                        return Handled::Yes;
                    }
                    return if registry_k.step(true) {
                        Handled::Yes
                    } else {
                        Handled::No
                    };
                }
                if is_plain(key, KeyCode::Esc) {
                    emit.emit(StepperCancelled { step: here() });
                    if cancel.is_some() {
                        fire(cancel.as_ref(), ());
                        return Handled::Yes;
                    }
                }
                Handled::No
            });
            match &p.title {
                Some(t) => Card::new().title(t.clone()).child(el).into(),
                None => el,
            }
        }
    }
}
