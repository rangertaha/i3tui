//! `Form`, the value it edits, and the fields bound to it. See
//! docs/forms/form.md and docs/forms/validation.md.

use std::rc::Rc;

use i3tui_kernel::{Callback, Cx, Element, State, element};
use i3tui_theme::Variant;

use crate::base::{Common, common_options};
use crate::field::{FieldError, Registry};
use i3tui_kernel::KeyAction;

/// What a field bound to a form holds, as text and back.
pub trait FieldValue: Clone + PartialEq + 'static {
    /// The value as the field shows it.
    fn to_text(&self) -> String;
    /// The value typed, or what to say when it isn't one.
    fn from_text(text: &str) -> Result<Self, String>;
}

impl FieldValue for String {
    fn to_text(&self) -> String {
        self.clone()
    }

    fn from_text(text: &str) -> Result<Self, String> {
        Ok(text.to_owned())
    }
}

macro_rules! number_values {
    ($($t:ty),*) => {
        $(
            impl FieldValue for $t {
                fn to_text(&self) -> String {
                    self.to_string()
                }

                fn from_text(text: &str) -> Result<Self, String> {
                    text.trim().parse().map_err(|_| "Use a number.".to_owned())
                }
            }
        )*
    };
}
number_values!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, f32, f64);

/// One field of a form's value: how to read it and how to change it.
/// [`FormState::field`] makes one.
pub struct Field<V> {
    get: Rc<dyn Fn() -> V>,
    set: Rc<dyn Fn(V)>,
}

impl<V> Clone for Field<V> {
    fn clone(&self) -> Self {
        Self {
            get: Rc::clone(&self.get),
            set: Rc::clone(&self.set),
        }
    }
}

impl<V> PartialEq for Field<V> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.get, &other.get) && Rc::ptr_eq(&self.set, &other.set)
    }
}

impl<V: 'static> Field<V> {
    /// A field read by `get` and changed by `set`, for a value kept
    /// somewhere else.
    pub fn new(get: impl Fn() -> V + 'static, set: impl Fn(V) + 'static) -> Self {
        Self {
            get: Rc::new(get),
            set: Rc::new(set),
        }
    }

    /// What it holds now.
    #[must_use]
    pub fn get(&self) -> V {
        (self.get)()
    }

    /// Changes it.
    pub fn set(&self, value: V) {
        (self.set)(value);
    }
}

/// The value a form edits, from [`UseForm::use_form`], and the fields
/// bound to it.
pub struct FormState<T: 'static> {
    value: State<T>,
    registry: Registry,
}

impl<T> Clone for FormState<T> {
    fn clone(&self) -> Self {
        Self {
            value: self.value,
            registry: self.registry.clone(),
        }
    }
}

impl<T: Clone + PartialEq + 'static> FormState<T> {
    /// The value as it is now.
    #[must_use]
    pub fn get(&self) -> T {
        self.value.get()
    }

    /// Replaces the value, and so what every bound field shows.
    pub fn set(&self, value: T) {
        self.value.set(value);
    }

    /// One field of the value, for a control's `bind`.
    pub fn field<V: Clone + 'static>(&self, lens: impl Fn(&mut T) -> &mut V + 'static) -> Field<V> {
        let lens = Rc::new(lens);
        let value = self.value;
        let read = Rc::clone(&lens);
        Field::new(
            move || {
                let mut all = value.get();
                read(&mut all).clone()
            },
            move |v| value.update(|all| *lens(all) = v),
        )
    }

    /// Runs every bound field's checks, as a submit does: each shows
    /// what it found and focus moves to the first that failed.
    #[must_use]
    pub fn check(&self) -> Vec<FieldError> {
        self.registry.check_all()
    }

    pub(crate) fn registry(&self) -> Registry {
        self.registry.clone()
    }
}

/// `cx.use_form(value)`: the value a [`Form`] edits.
pub trait UseForm {
    /// Holds `init` as the value being edited, between renders.
    fn use_form<T: Clone + PartialEq + 'static>(&mut self, init: T) -> FormState<T>;
}

impl UseForm for Cx {
    fn use_form<T: Clone + PartialEq + 'static>(&mut self, init: T) -> FormState<T> {
        let value = self.use_state(|| init);
        let registry = self.use_ref(Registry::default).borrow().clone();
        FormState { value, registry }
    }
}

/// Where a form's labels go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FormLayout {
    /// Beside the fields, from `Md`; above them below it.
    #[default]
    Horizontal,
    /// Above the fields.
    Vertical,
}

/// One row of a form.
#[derive(Clone)]
enum FormRow {
    Field(Option<String>, Element),
    Section(String),
}

/// A form's rows, equal only to themselves.
#[derive(Clone)]
struct Rows(Rc<Vec<FormRow>>);

impl PartialEq for Rows {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Fields together: their labels lined up, `Enter` and `Tab` between
/// them, validation and one submit.
pub struct Form<T: 'static> {
    state: FormState<T>,
    title: Option<String>,
    rows: Vec<FormRow>,
    layout: FormLayout,
    submit: String,
    cancel: Option<String>,
    submit_variant: Variant,
    on_submit: Option<Rc<dyn Fn(T)>>,
    on_cancel: Option<Callback<()>>,
    on_invalid: Option<Callback<Vec<FieldError>>>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    title: Option<String>,
    rows: Rows,
    layout: FormLayout,
    submit: String,
    cancel: Option<String>,
    submit_variant: Variant,
    registry: Registry,
    on_submit: Callback<()>,
    on_cancel: Option<Callback<()>>,
    on_invalid: Option<Callback<Vec<FieldError>>>,
}

impl<T: Clone + PartialEq + 'static> Form<T> {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("next", &["Enter"], "the next field, or send on the last"),
        KeyAction::new("send", &["Ctrl-s"], "send the form"),
        KeyAction::new("cancel", &["Esc"], "cancel, when it can be"),
        KeyAction::new("down", &["Down"], "the next field"),
        KeyAction::new("up", &["Up"], "the field before"),
    ];

    /// A form over `form`'s value.
    #[must_use]
    pub fn new(form: &FormState<T>) -> Self {
        Self {
            state: form.clone(),
            title: None,
            rows: Vec::new(),
            layout: FormLayout::Horizontal,
            submit: "Submit".into(),
            cancel: None,
            submit_variant: Variant::Primary,
            on_submit: None,
            on_cancel: None,
            on_invalid: None,
            common: Common::default(),
        }
    }

    /// Its name on the border.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A labelled field.
    #[must_use]
    pub fn field(mut self, label: impl Into<String>, field: impl Into<Element>) -> Self {
        self.rows
            .push(FormRow::Field(Some(label.into()), field.into()));
        self
    }

    /// A field with no label column, like a check.
    #[must_use]
    pub fn field_bare(mut self, field: impl Into<Element>) -> Self {
        self.rows.push(FormRow::Field(None, field.into()));
        self
    }

    /// A heading between fields.
    #[must_use]
    pub fn section(mut self, title: impl Into<String>) -> Self {
        self.rows.push(FormRow::Section(title.into()));
        self
    }

    /// Labels beside the fields or above them.
    #[must_use]
    pub fn layout(mut self, layout: FormLayout) -> Self {
        self.layout = layout;
        self
    }

    /// The submit button's label. `Submit` by default.
    #[must_use]
    pub fn submit(mut self, label: impl Into<String>) -> Self {
        self.submit = label.into();
        self
    }

    /// A cancel button labelled `label`.
    #[must_use]
    pub fn cancel(mut self, label: impl Into<String>) -> Self {
        self.cancel = Some(label.into());
        self
    }

    /// The submit button's colour. Primary by default.
    #[must_use]
    pub fn submit_variant(mut self, variant: Variant) -> Self {
        self.submit_variant = variant;
        self
    }

    /// Called with the value when it's submitted and every field is
    /// valid.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(T) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Called on `Esc` or the cancel button.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::new(move |()| f()));
        self
    }

    /// Called with what's wrong when a submit finds errors.
    #[must_use]
    pub fn on_invalid(mut self, f: impl Fn(Vec<FieldError>) + 'static) -> Self {
        self.on_invalid = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl<T: Clone + PartialEq + 'static> From<Form<T>> for Element {
    fn from(form: Form<T>) -> Self {
        let state = form.state.clone();
        let f = form.on_submit;
        let props = Props {
            title: form.title,
            rows: Rows(Rc::new(form.rows)),
            layout: form.layout,
            submit: form.submit,
            cancel: form.cancel,
            submit_variant: form.submit_variant,
            registry: form.state.registry(),
            on_submit: Callback::new(move |()| {
                if let Some(f) = &f {
                    f(state.get());
                }
            }),
            on_cancel: form.on_cancel,
            on_invalid: form.on_invalid,
        };
        form.common.apply(element(imp::Form, props))
    }
}

/// Checks for [`Input::validate`](crate::Input::validate) and the other
/// text fields.
pub mod validate {
    use std::fmt::Display;
    use std::ops::RangeInclusive;
    use std::str::FromStr;

    use unicode_segmentation::UnicodeSegmentation;

    /// A number inside `range`.
    pub fn range<N>(range: RangeInclusive<N>) -> impl Fn(&str) -> Result<(), String> + 'static
    where
        N: PartialOrd + FromStr + Display + 'static,
    {
        move |text: &str| {
            let wrong = || format!("Use a number from {} to {}.", range.start(), range.end());
            match text.trim().parse::<N>() {
                Ok(n) if range.contains(&n) => Ok(()),
                _ => Err(wrong()),
            }
        }
    }

    /// A length inside `range`, in characters as you see them.
    pub fn len(range: RangeInclusive<usize>) -> impl Fn(&str) -> Result<(), String> + 'static {
        move |text: &str| {
            let n = text.graphemes(true).count();
            if range.contains(&n) {
                Ok(())
            } else if range.start() == range.end() {
                Err(format!("Use {} characters.", range.start()))
            } else {
                Err(format!(
                    "Use {} to {} characters.",
                    range.start(),
                    range.end()
                ))
            }
        }
    }
}

/// Places a label beside its field, on the box's middle row, and the
/// field after the label column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Beside(u16);

impl i3tui_kernel::Layout for Beside {
    fn measure(
        &self,
        limits: i3tui_kernel::Limits,
        children: &mut i3tui_kernel::Children<'_>,
    ) -> i3tui_kernel::Size {
        let max = i3tui_kernel::Size {
            width: limits.max.width.saturating_sub(self.0),
            height: limits.max.height,
        };
        let field = children.measure(
            1,
            i3tui_kernel::Limits {
                min: i3tui_kernel::Size::default(),
                max,
            },
        );
        limits.clamp(i3tui_kernel::Size {
            width: field.width + self.0,
            height: field.height,
        })
    }

    fn arrange(
        &self,
        area: ratatui_core::layout::Rect,
        children: &mut i3tui_kernel::Children<'_>,
        out: &mut Vec<ratatui_core::layout::Rect>,
    ) {
        use ratatui_core::layout::Rect;
        let max = i3tui_kernel::Size {
            width: area.width.saturating_sub(self.0),
            height: area.height,
        };
        let h = children
            .measure(
                1,
                i3tui_kernel::Limits {
                    min: i3tui_kernel::Size::default(),
                    max,
                },
            )
            .height;
        let y = area.y + u16::from(h >= 3);
        out.push(Rect::new(area.x, y, self.0.min(area.width), 1));
        out.push(Rect::new(
            area.x + self.0.min(area.width),
            area.y,
            max.width,
            area.height,
        ));
    }
}

mod imp {
    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent, Provider};
    use i3tui_layout::Breakpoint;
    use i3tui_theme::{Role, Variant};

    use super::{Beside, FormLayout, FormRow, Props};
    use crate::alert::Alert;
    use crate::base::{Align, Cap, Column, Flow, Skin, Strip, bold, fire};
    use crate::button::Button;
    use crate::card::Card;
    use crate::field::{FieldSlot, LabelPlace, is_ctrl, is_plain};
    use i3tui_text::cells::width;

    /// A field in a Form stops growing here, so a wide screen doesn't
    /// stretch an input.
    const MAX_FIELD: u16 = 72;

    pub(super) struct Form;

    impl Component for Form {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Form::<()>::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let failed = cx.use_state(|| 0usize);
            let beside = p.layout == FormLayout::Horizontal && skin.bp >= Breakpoint::Md;
            let place = if beside {
                LabelPlace::Beside
            } else if skin.bp < Breakpoint::Sm {
                LabelPlace::Border
            } else {
                LabelPlace::Above
            };
            let label_w = p
                .rows
                .0
                .iter()
                .filter_map(|row| match row {
                    FormRow::Field(Some(label), _) => Some(width(label).get()),
                    _ => None,
                })
                .max()
                .map_or(0, |w| w + 4);

            let submit = {
                let registry = p.registry.clone();
                let done = p.on_submit.clone();
                let invalid = p.on_invalid.clone();
                move || {
                    let errors = registry.check_all();
                    failed.set(errors.len());
                    if errors.is_empty() {
                        done.call(());
                    } else {
                        fire(invalid.as_ref(), errors);
                    }
                }
            };

            let mut parts: Vec<Element> = Vec::new();
            let n = failed.get();
            if n > 0 {
                let what = if n == 1 {
                    "1 field needs a look.".to_owned()
                } else {
                    format!("{n} fields need a look.")
                };
                parts.push(Alert::new(what).variant(Variant::Danger).into());
            }
            for (index, row) in p.rows.0.iter().enumerate() {
                match row {
                    FormRow::Section(title) => parts.push(
                        Strip::new()
                            .fit(
                                title.clone(),
                                skin.ink(skin.role(Role::Title)).patch(bold()),
                            )
                            .into(),
                    ),
                    FormRow::Field(label, field) => {
                        let slot = FieldSlot {
                            index,
                            label: label.clone(),
                            place,
                        };
                        let field: Element = Provider::new(slot).child(field.clone()).into();
                        // The same shape either way, the label given no
                        // room when it's not beside, so a resize across
                        // `Md` doesn't mount the field again and lose its
                        // focus.
                        let (name, label_w, cap) = if beside {
                            (label.clone().unwrap_or_default(), label_w, Some(MAX_FIELD))
                        } else {
                            (String::new(), 0, None)
                        };
                        parts.push(
                            Element::from(
                                i3tui_kernel::Stack::new()
                                    .child(Strip::new().fit(name, skin.text()))
                                    .child(Cap::upto(cap, field)),
                            )
                            .layout(Beside(label_w)),
                        );
                    }
                }
            }
            parts.push(Strip::new().into());
            let on_press = submit.clone();
            let primary = Button::new(p.submit.clone())
                .variant(p.submit_variant)
                .on_press(on_press);
            let cancel = p.cancel.clone().map(|label| {
                let f = p.on_cancel.clone();
                Button::new(label).on_press(move || fire(f.as_ref(), ()))
            });
            // Keyed, so a resize across `Sm` that stacks them or puts them
            // side by side keeps the focus on the one that had it.
            let small = skin.bp < Breakpoint::Sm;
            let align = if small { Align::Center } else { Align::Start };
            let primary = Flow::row(0).align(align).of([primary.into()]).key("submit");
            let cancel = cancel.map(|c| Flow::row(0).align(align).of([c.into()]).key("cancel"));
            parts.push(if small {
                Column::of([primary].into_iter().chain(cancel))
            } else {
                Flow::row(2)
                    .align(Align::End)
                    .of(cancel.into_iter().chain([primary]))
            });

            let registry = p.registry.clone();
            let cancel = p.on_cancel.clone();
            // It scrolls, so a form taller than its pane still has room
            // for every field and its buttons, and Tab reaches them.
            let rows = Element::from(
                parts
                    .into_iter()
                    .fold(i3tui_kernel::Stack::new(), i3tui_kernel::Stack::child),
            )
            .scroll(i3tui_kernel::Scroll::Vertical);
            let body = Element::from(Provider::new(p.registry.clone()).child(rows)).on_key(
                move |key: &KeyEvent| {
                    if is_plain(key, KeyCode::Enter) {
                        if registry.on_last() {
                            submit();
                            return Handled::Yes;
                        }
                        return if registry.step(true) {
                            Handled::Yes
                        } else {
                            Handled::No
                        };
                    }
                    if is_ctrl(key, 's') {
                        submit();
                        return Handled::Yes;
                    }
                    if is_plain(key, KeyCode::Esc) && cancel.is_some() {
                        fire(cancel.as_ref(), ());
                        return Handled::Yes;
                    }
                    let way = match key.code {
                        KeyCode::Down if key.mods.is_empty() => true,
                        KeyCode::Up if key.mods.is_empty() => false,
                        _ => return Handled::No,
                    };
                    if registry.step(way) {
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                },
            );
            match &p.title {
                Some(title) => Card::new().title(title.clone()).child(body).into(),
                None => body,
            }
        }
    }
}
