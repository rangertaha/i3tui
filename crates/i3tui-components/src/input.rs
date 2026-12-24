//! `Input`: one line of text. See docs/forms/input.md.

use std::rc::Rc;

use i3tui_kernel::{Callback, Element, element};

use crate::base::{Common, common_options};
use crate::field::{Rules, rule_options};
use crate::form::{Field, FieldValue};
use i3tui_kernel::KeyAction;

/// What an [`Input`] holds, which changes what it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InputKind {
    /// Any text.
    #[default]
    Text,
    /// Digits only, with a sign and a point.
    Number,
    /// Drawn as dots.
    Password,
    /// A leading `/`.
    Search,
}

/// A one-line text field.
#[derive(Clone)]
pub struct Input {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    value: String,
    label: Option<String>,
    help: Option<String>,
    placeholder: String,
    kind: InputKind,
    max_len: Option<usize>,
    floating: bool,
    width: Option<u16>,
    rules: Rules,
    on_change: Option<Callback<String>>,
    on_submit: Option<Callback<String>>,
}

impl Input {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[KeyAction::new(
        "submit",
        &["Enter"],
        "send what's typed, outside a form",
    )];

    /// A field holding `value`.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            props: Props {
                value: value.into(),
                label: None,
                help: None,
                placeholder: String::new(),
                kind: InputKind::Text,
                max_len: None,
                floating: false,
                width: None,
                rules: Rules::default(),
                on_change: None,
                on_submit: None,
            },
            common: Common::default(),
        }
    }

    /// A field tied to one field of a form's value: it shows it, and
    /// what you type changes it. Text that isn't a `V` is an error.
    #[must_use]
    pub fn bind<V: FieldValue>(field: Field<V>) -> Self {
        let value = field.get().to_text();
        let mut input = Self::new(value).on_change(move |text| {
            if let Ok(v) = V::from_text(&text) {
                field.set(v);
            }
        });
        input
            .props
            .rules
            .checks
            .push(Rc::new(|text: &str| V::from_text(text).map(|_| ())));
        input
    }

    /// Text above the box, or on its border below `Sm`.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Muted text under the box.
    #[must_use]
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.props.help = Some(help.into());
        self
    }

    /// Shown, muted, while it's empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.props.placeholder = placeholder.into();
        self
    }

    /// What it holds. `Text` by default.
    #[must_use]
    pub fn kind(mut self, kind: InputKind) -> Self {
        self.props.kind = kind;
        self
    }

    /// The most characters it takes.
    #[must_use]
    pub fn max_len(mut self, n: usize) -> Self {
        self.props.max_len = Some(n);
        self
    }

    /// The label on the border, saving a row.
    #[must_use]
    pub fn floating(mut self, floating: bool) -> Self {
        self.props.floating = floating;
        self
    }

    /// The box this many cells wide, instead of its column's width.
    #[must_use]
    pub fn width(mut self, cells: u16) -> Self {
        self.props.width = Some(cells);
        self
    }

    /// Called with the text when it changes.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    /// Called with the text on `Enter`, when it's not in a Form.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_submit = Some(Callback::new(f));
        self
    }

    rule_options!();
    common_options!();
}

impl From<Input> for Element {
    fn from(input: Input) -> Self {
        input.common.apply(element(imp::Input, input.props))
    }
}

/// Whether `kind` takes the character `c`.
fn takes(kind: InputKind, c: char) -> bool {
    match kind {
        InputKind::Number => c.is_ascii_digit() || c == '-' || c == '.',
        _ => true,
    }
}

mod imp {
    use std::rc::Rc;

    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent};
    use i3tui_text::Editor;
    use unicode_segmentation::UnicodeSegmentation;

    use super::{InputKind, Props, takes};
    use crate::base::{Cap, Shared, Skin, fire};
    use crate::field::{CheckFn, Dress, TextLine, dress, is_plain, press, use_field};

    pub(super) struct Input;

    impl Component for Input {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Input::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let ed = cx.use_ref(|| {
                let line = Editor::line(&p.value);
                // A password isn't kept to undo, or to paste back once cut.
                if p.kind == InputKind::Password {
                    line.secret()
                } else {
                    line
                }
            });
            let seen = cx.use_ref(|| p.value.clone());
            if *seen.borrow() != p.value {
                p.value.clone_into(&mut seen.borrow_mut());
                if ed.borrow().text() != p.value {
                    ed.borrow_mut().set_text(&p.value);
                }
            }
            // Set from outside, by a host: each new set shows.
            let remote = cx.use_lent::<crate::base::RemoteValue>();
            let remote_seen = cx.use_ref(|| 0u64);
            if let Some(remote) = remote
                && remote.seq != *remote_seen.borrow()
            {
                *remote_seen.borrow_mut() = remote.seq;
                let text = match &remote.value {
                    serde_json::Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                ed.borrow_mut().set_text(&text);
            }
            let tick = cx.use_state(|| 0u64);
            let left = cx
                .use_ref(Shared::<crate::reading::Scroll>::default)
                .borrow()
                .clone();
            let (text, cursor) = {
                let e = ed.borrow();
                (e.text(), e.cursor().1)
            };
            let check: Option<CheckFn> = p.rules.any().then(|| {
                let rules = p.rules.clone();
                let now = text.clone();
                Rc::new(move || rules.run(&now)) as CheckFn
            });
            let field = use_field(cx, p.label.as_deref(), &text, check);
            let place = field.place(skin.bp, p.floating);
            let label = field.label(p.label.as_deref());

            let (shown, at) = match p.kind {
                InputKind::Password => {
                    let before = text[..cursor].graphemes(true).count();
                    let all = text.graphemes(true).count();
                    ("•".repeat(all), before * '•'.len_utf8())
                }
                _ => (text.clone(), cursor),
            };
            let line = TextLine {
                text: shown,
                cursor: at,
                placeholder: p.placeholder.clone(),
                prefix: if p.kind == InputKind::Search {
                    "/ ".into()
                } else {
                    String::new()
                },
                style: skin.text(),
                muted: skin.muted(),
                bar: skin.ink(skin.glow()),
                right: String::new(),
                left,
                keep_caret: None,
            };
            let el = dress(
                &skin,
                &Dress {
                    label: label.as_deref(),
                    place,
                    help: p.help.as_deref(),
                    status: &field.status,
                    show_valid: p.rules.show_valid && p.rules.any(),
                    chip: None,
                },
                line.into(),
            );

            let kind = p.kind;
            let max = p.max_len;
            let change = p.on_change.clone();
            // Applies `edit` and says what changed: the cursor, the text.
            let edit = {
                let ed = ed.clone();
                move |edit: &dyn Fn(&mut Editor) -> bool| {
                    // Put back whole on an edit past the most it holds. An
                    // undo would take back the whole run of typing with it.
                    let saved = max.map(|_| ed.borrow().clone());
                    let before = ed.borrow().text();
                    let took = edit(&mut ed.borrow_mut());
                    let after = ed.borrow().text();
                    // Bytes: an edit that added to the text.
                    #[allow(clippy::disallowed_methods)]
                    let grew = after.len() > before.len();
                    if let Some(max) = max
                        && after.graphemes(true).count() > max
                        && grew
                    {
                        if let Some(saved) = saved {
                            *ed.borrow_mut() = saved;
                        }
                        return true;
                    }
                    if took {
                        tick.update(|t| *t = t.wrapping_add(1));
                    }
                    if after != before {
                        fire(change.as_ref(), after);
                    }
                    took
                }
            };
            let submit = p.on_submit.clone();
            let in_form = field.in_form;
            let on_paste = {
                let edit = edit.clone();
                move |pasted: &str| {
                    let kept: String = pasted.chars().filter(|c| takes(kind, *c)).collect();
                    edit(&|e: &mut Editor| {
                        e.insert(&kept);
                        true
                    });
                    Handled::Yes
                }
            };
            let on_key = move |key: &KeyEvent| {
                if is_plain(key, KeyCode::Enter) {
                    if in_form || submit.is_none() {
                        return Handled::No;
                    }
                    fire(submit.as_ref(), ed.borrow().text());
                    return Handled::Yes;
                }
                let Some(p) = press(key) else {
                    return Handled::No;
                };
                if let Some(c) = p.typed()
                    && !takes(kind, c)
                {
                    // Not a character it holds, but still typed at it.
                    return Handled::Yes;
                }
                let typed = p.typed().is_some();
                if edit(&|e: &mut Editor| e.press(p)) || typed {
                    Handled::Yes
                } else {
                    Handled::No
                }
            };
            let el = el
                .focusable(true)
                .typing(true)
                .on_key(on_key)
                .on_paste(on_paste);
            Cap::upto(p.width, el)
        }
    }
}
