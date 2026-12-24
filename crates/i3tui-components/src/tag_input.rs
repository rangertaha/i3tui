//! `TagInput`: what you type turned into chips. See
//! docs/forms/tag-input.md.

use std::rc::Rc;

use i3tui_kernel::{Callback, Element, element};

use crate::base::{Common, common_options};
use crate::field::RuleFn;
use crate::form::Field;
use i3tui_kernel::KeyAction;

/// A match the completion offers, or an Autocomplete's option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub(crate) name: String,
    pub(crate) count: Option<u64>,
    pub(crate) note: String,
    pub(crate) group: String,
}

impl Suggestion {
    /// A match named `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            count: None,
            note: String::new(),
            group: String::new(),
        }
    }

    /// How often it's used, drawn at the right.
    #[must_use]
    pub fn count(mut self, n: u64) -> Self {
        self.count = Some(n);
        self
    }

    /// What it's for, drawn beside its name from `Lg`.
    #[must_use]
    pub fn describe(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }

    /// The heading it's listed under, in an
    /// [`Autocomplete`](crate::Autocomplete). Options of one group go
    /// together, the groups in the order they first come.
    #[must_use]
    pub fn group(mut self, heading: impl Into<String>) -> Self {
        self.group = heading.into();
        self
    }
}

impl From<&str> for Suggestion {
    fn from(name: &str) -> Self {
        Self::new(name)
    }
}

impl From<String> for Suggestion {
    fn from(name: String) -> Self {
        Self::new(name)
    }
}

/// Why something typed didn't become a chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// It's there already.
    Duplicate,
    /// There are as many as `.max` allows.
    Full,
    /// It's not in the list, and only the list is taken.
    NotInList,
    /// `.each` turned it down, saying why. It's kept as a red chip.
    Rule(String),
}

/// A chip was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagAdded {
    /// The chip's text.
    pub tag: String,
}

/// A chip was removed, or taken back into the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagRemoved {
    /// The chip's text.
    pub tag: String,
}

/// Something typed didn't become a chip as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagRejected {
    /// What was typed.
    pub text: String,
    /// Why.
    pub reason: Rejection,
}

/// The chips changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagsChanged {
    /// Every chip, in order.
    pub tags: Vec<String>,
}

type Complete = Rc<dyn Fn(&str) -> Vec<Suggestion>>;

/// An input that turns each thing you type into a chip.
#[derive(Clone)]
pub struct TagInput {
    props: Props,
    common: Common,
}

// Options, each on or off on its own.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone)]
struct Props {
    tags: Vec<String>,
    label: Option<String>,
    help: Option<String>,
    placeholder: String,
    complete: Option<Complete>,
    only_from_list: bool,
    separators: Vec<char>,
    min: Option<usize>,
    max: Option<usize>,
    each: Option<RuleFn>,
    unique: bool,
    case_sensitive: bool,
    removable: bool,
    on_change: Option<Callback<Vec<String>>>,
}

impl PartialEq for Props {
    fn eq(&self, o: &Self) -> bool {
        let same = |a: &Option<Complete>, b: &Option<Complete>| match (a, b) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let same_rule = |a: &Option<RuleFn>, b: &Option<RuleFn>| match (a, b) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.tags == o.tags
            && self.label == o.label
            && self.help == o.help
            && self.placeholder == o.placeholder
            && same(&self.complete, &o.complete)
            && self.only_from_list == o.only_from_list
            && self.separators == o.separators
            && self.min == o.min
            && self.max == o.max
            && same_rule(&self.each, &o.each)
            && self.unique == o.unique
            && self.case_sensitive == o.case_sensitive
            && self.removable == o.removable
            && self.on_change == o.on_change
    }
}

impl TagInput {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("add", &["Enter"], "add the tag typed, or the suggestion"),
        KeyAction::new("suggestion-next", &["Down"], "the suggestion below"),
        KeyAction::new("suggestion-prev", &["Up"], "the suggestion above"),
        KeyAction::new("left", &["Left", "h"], "to the tags, or the tag before"),
        KeyAction::new("right", &["Right", "l"], "the tag after, on the tags"),
        KeyAction::new("remove", &["Delete", "x"], "remove the tag, on the tags"),
        KeyAction::new(
            "remove-last",
            &["Backspace"],
            "remove the last tag, nothing typed",
        ),
        KeyAction::new(
            "close",
            &["Esc"],
            "close the suggestions, or leave the tags",
        ),
    ];

    /// An input holding `tags` as chips.
    #[must_use]
    pub fn new(tags: impl IntoIterator<Item = String>) -> Self {
        Self {
            props: Props {
                tags: tags.into_iter().collect(),
                label: None,
                help: None,
                placeholder: String::new(),
                complete: None,
                only_from_list: false,
                separators: vec![','],
                min: None,
                max: None,
                each: None,
                unique: true,
                case_sensitive: false,
                removable: true,
                on_change: None,
            },
            common: Common::default(),
        }
    }

    /// An input tied to one field of a form's value.
    #[must_use]
    pub fn bind(field: Field<Vec<String>>) -> Self {
        let tags = field.get();
        Self::new(tags).on_change(move |t| field.set(t))
    }

    /// Text above the field.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Muted text under the field, in place of the keys.
    #[must_use]
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.props.help = Some(help.into());
        self
    }

    /// Shown while there are no chips and no text.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.props.placeholder = placeholder.into();
        self
    }

    /// What matches what you typed, offered under the field.
    #[must_use]
    pub fn complete<I>(mut self, f: impl Fn(&str) -> I + 'static) -> Self
    where
        I: IntoIterator,
        I::Item: Into<Suggestion>,
    {
        self.props.complete = Some(Rc::new(move |typed: &str| {
            f(typed).into_iter().map(Into::into).collect()
        }));
        self
    }

    /// Only what's in the list becomes a chip.
    #[must_use]
    pub fn only_from_list(mut self, only: bool) -> Self {
        self.props.only_from_list = only;
        self
    }

    /// The keys that end a chip, besides `Enter`. `,` by default.
    #[must_use]
    pub fn separators(mut self, separators: impl IntoIterator<Item = char>) -> Self {
        self.props.separators = separators.into_iter().collect();
        self
    }

    /// At least this many, or a form's validation says so.
    #[must_use]
    pub fn min(mut self, n: usize) -> Self {
        self.props.min = Some(n);
        self
    }

    /// At most this many.
    #[must_use]
    pub fn max(mut self, n: usize) -> Self {
        self.props.max = Some(n);
        self
    }

    /// A check of each tag as it's made. One that fails is kept as a red
    /// chip, and a form won't submit while there's one.
    #[must_use]
    pub fn each(mut self, f: impl Fn(&str) -> Result<(), String> + 'static) -> Self {
        self.props.each = Some(Rc::new(f));
        self
    }

    /// Refuses repeats. On by default.
    #[must_use]
    pub fn unique(mut self, unique: bool) -> Self {
        self.props.unique = unique;
        self
    }

    /// `UI` and `ui` are two tags. Off by default.
    #[must_use]
    pub fn case_sensitive(mut self, case_sensitive: bool) -> Self {
        self.props.case_sensitive = case_sensitive;
        self
    }

    /// Chips can be removed, and show an `x`. On by default.
    #[must_use]
    pub fn removable(mut self, removable: bool) -> Self {
        self.props.removable = removable;
        self
    }

    /// Called with every chip after any add or remove.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<TagInput> for Element {
    fn from(input: TagInput) -> Self {
        input.common.apply(element(imp::TagInput, input.props))
    }
}

/// Tags a host set: a list, or one line with commas.
pub(crate) fn remote_tags(value: &serde_json::Value) -> Option<Vec<String>> {
    match value {
        serde_json::Value::Array(items) => Some(
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect(),
        ),
        serde_json::Value::String(line) => Some(
            line.split(',')
                .map(str::trim)
                .filter(|tag| !tag.is_empty())
                .map(str::to_owned)
                .collect(),
        ),
        _ => None,
    }
}

/// Tag `tag` drawn as a chip: on the glow colour, red when `bad`, on the
/// text colour with an `x` to remove it when the cursor is `here`.
/// Bracketed in plain looks.
pub(crate) fn chip(
    skin: &crate::base::Skin,
    tag: &str,
    here: bool,
    bad: bool,
    removable: bool,
) -> Element {
    use i3tui_theme::Role;
    let plain = skin.look.plain;
    let text = if here && removable {
        format!(" {tag} x ")
    } else if plain {
        format!("[{tag}]")
    } else {
        format!(" {tag} ")
    };
    let style = if plain {
        if here {
            crate::base::focus_style()
        } else {
            ratatui_core::style::Style::new()
        }
    } else if bad {
        skin.block(skin.role(Role::Danger))
    } else if here {
        skin.block(skin.role(Role::Text))
    } else {
        skin.block(skin.glow())
    };
    crate::base::Strip::new().seg(text, style).into()
}

/// A line under the field saying what just happened.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Notice {
    Repeat(String),
    Full,
    NotInList,
}

mod imp {
    use std::rc::Rc;

    use i3tui_kernel::{
        Callback, Component, Cx, Element, Emitter, Handled, KeyCode, KeyEvent, Mods, MouseEvent,
        MouseKind, Stack, State,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_text::Editor;
    use i3tui_theme::Role;

    use super::{
        Notice, Props, Rejection, Suggestion, TagAdded, TagRejected, TagRemoved, TagsChanged,
    };
    use crate::base::{Column, Flow, Shared, Skin, Strip, bold, clicked, fire};
    use crate::field::{CheckFn, Dress, Status, TextLine, dress, press, use_field};
    use crate::layer::{Anchor, Floating, Place, Placement, Want, Z, panel, use_layer};
    use crate::select::{
        Choice, Choices, FIELD, LIST, Matcher, find, listed_above, onward, row_hit,
    };

    pub(super) struct TagInput;

    /// The chips, and what changes them.
    #[derive(Clone)]
    struct Chips {
        tags: State<Vec<String>>,
        notice: State<Option<Notice>>,
        p: Rc<Props>,
        emit: Emitter,
    }

    impl Chips {
        fn same(&self, a: &str, b: &str) -> bool {
            if self.p.case_sensitive {
                a == b
            } else {
                a.to_lowercase() == b.to_lowercase()
            }
        }

        fn changed(&self, now: Vec<String>) {
            self.tags.set(now.clone());
            self.emit.emit_with(|| TagsChanged { tags: now.clone() });
            fire(self.p.on_change.as_ref(), now);
        }

        fn reject(&self, text: &str, reason: Rejection) {
            let text = text.to_owned();
            self.emit.emit_with(|| TagRejected { text, reason });
        }

        /// Makes a chip of `text`, if it may be one. Says whether it did.
        fn add(&self, text: &str, list: &[Suggestion]) -> bool {
            let text = text.trim();
            if text.is_empty() {
                return false;
            }
            let mut now = self.tags.get();
            if self.p.max.is_some_and(|max| now.len() >= max) {
                self.notice.set(Some(Notice::Full));
                self.reject(text, Rejection::Full);
                return false;
            }
            if self.p.only_from_list && !list.iter().any(|s| self.same(&s.name, text)) {
                self.notice.set(Some(Notice::NotInList));
                self.reject(text, Rejection::NotInList);
                return false;
            }
            if self.p.unique && now.iter().any(|t| self.same(t, text)) {
                self.notice.set(Some(Notice::Repeat(text.to_owned())));
                self.reject(text, Rejection::Duplicate);
                return false;
            }
            if let Some(Err(why)) = self.p.each.as_ref().map(|f| f(text)) {
                self.reject(text, Rejection::Rule(why));
            }
            self.notice.set(None);
            now.push(text.to_owned());
            let tag = text.to_owned();
            self.emit.emit_with(|| TagAdded { tag });
            self.changed(now);
            true
        }

        /// Takes chip `i` away, giving its text.
        fn remove(&self, i: usize) -> Option<String> {
            let mut now = self.tags.get();
            if i >= now.len() {
                return None;
            }
            let tag = now.remove(i);
            self.notice.set(None);
            let gone = tag.clone();
            self.emit.emit_with(|| TagRemoved { tag: gone });
            self.changed(now);
            Some(tag)
        }
    }

    impl Component for TagInput {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::TagInput::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let layer = use_layer(cx);
            // A host sets the tags as a list, or one line with commas.
            let tags = crate::base::use_follow_remote(cx, &p.tags, super::remote_tags);
            let ed = cx.use_ref(|| Editor::line(""));
            let tick = cx.use_state(|| 0u64);
            let chip_at = cx.use_state(|| None::<usize>);
            let pick = cx.use_state(|| None::<usize>);
            let hush = cx.use_state(|| false);
            let notice = cx.use_state(|| None::<Notice>);
            let left = cx
                .use_ref(Shared::<crate::reading::Scroll>::default)
                .borrow()
                .clone();
            let top = cx
                .use_ref(Shared::<crate::reading::Scroll>::default)
                .borrow()
                .clone();
            // Where the field and its list were drawn. Rendered again
            // when either moves, so the list opens by where the field is.
            let field_at = cx.use_part(FIELD);
            let above = listed_above(cx.use_part(LIST), field_at);
            let now = tags.get();
            let (typed, at) = {
                let e = ed.borrow();
                (e.text(), e.cursor().1)
            };
            let failing: Vec<(usize, String)> = now
                .iter()
                .enumerate()
                .filter_map(|(i, t)| p.each.as_ref().and_then(|f| f(t).err()).map(|why| (i, why)))
                .collect();
            let check: CheckFn = {
                let (min, n, failing, now) = (p.min, now.len(), failing.clone(), now.clone());
                Rc::new(move || {
                    if let Some((i, why)) = failing.first() {
                        return Status::Invalid(format!("\"{}\" {why}", now[*i]));
                    }
                    match min {
                        Some(min) if n < min => Status::Invalid(format!("Add at least {min}.")),
                        _ => Status::Valid,
                    }
                })
            };
            let field = use_field(cx, p.label.as_deref(), &format!("{now:?}"), Some(check));
            let chips = Chips {
                tags,
                notice,
                p: Rc::new(p.clone()),
                emit: cx.emitter(),
            };
            let on_chip = chip_at.get().filter(|i| *i < now.len());
            if on_chip.is_some() && !field.focused {
                chip_at.set(None);
            }

            // The matches for what's typed, without the chips there.
            let list: Vec<Suggestion> = match &p.complete {
                Some(f) if !typed.trim().is_empty() => f(typed.trim())
                    .into_iter()
                    .filter(|s| !now.iter().any(|t| chips.same(t, &s.name)))
                    .collect(),
                _ => Vec::new(),
            };
            let showing = field.focused
                && !hush.get()
                && on_chip.is_none()
                && !typed.trim().is_empty()
                && p.complete.is_some()
                && (!list.is_empty() || p.only_from_list);
            let picked = pick.get().filter(|i| *i < list.len());

            // The chips and the text after them.
            let mut row: Vec<Element> = Vec::new();
            for (i, tag) in now.iter().enumerate() {
                let bad = failing.iter().any(|(f, _)| *f == i);
                let here = on_chip == Some(i);
                let chips = chips.clone();
                let removable = p.removable;
                let drawn = super::chip(&skin, tag, here, bad, removable);
                row.push(clicked(drawn, move || {
                    if removable {
                        chips.remove(i);
                    }
                }));
            }
            row.push(
                TextLine {
                    text: typed.clone(),
                    cursor: at,
                    placeholder: if now.is_empty() {
                        p.placeholder.clone()
                    } else {
                        String::new()
                    },
                    prefix: String::new(),
                    style: skin.text(),
                    muted: skin.muted(),
                    bar: skin.ink(skin.glow()),
                    right: String::new(),
                    left,
                    keep_caret: false,
                }
                .into(),
            );
            let inside = Flow::row(1).wrap().of(row);
            let place = field.place(skin.bp, false);
            let label = field.label(p.label.as_deref());
            let boxed = dress(
                &skin,
                &Dress {
                    label: label.as_deref(),
                    place,
                    help: None,
                    status: &field.status,
                    show_valid: false,
                    chip: None,
                },
                inside,
            );

            // The help line.
            let n = now.len();
            let count = match p.max {
                Some(max) => format!(" {n} of {max}"),
                None => format!(" {n}"),
            };
            let full = p.max.is_some_and(|max| n >= max);
            let warn = skin.ink(skin.role(Role::Warning)).patch(bold());
            let mut lines: Vec<Element> = Vec::new();
            let mut first = Strip::new().seg(count, skin.muted());
            if full {
                first = first.seg(" FULL", warn);
            } else if let Some(help) = &p.help {
                first = first.seg(format!("  {help}"), skin.muted());
            } else if skin.bp >= Breakpoint::Sm {
                let seps: Vec<String> = p.separators.iter().map(char::to_string).collect();
                let mut keys = format!("  Enter or {} adds", seps.join(" "));
                if skin.bp >= Breakpoint::Md {
                    keys.push_str("  Backspace takes one back");
                }
                if skin.bp >= Breakpoint::Lg && p.complete.is_some() {
                    keys.push_str("  Tab completes");
                }
                first = first.seg(keys, skin.muted());
            }
            lines.push(first.into());
            if full {
                lines.push(
                    Strip::new()
                        .seg(" Remove one to add another.", skin.muted())
                        .into(),
                );
            }
            match notice.get() {
                Some(Notice::Repeat(tag)) => lines.push(
                    Strip::new()
                        .seg(" NOTE", skin.ink(skin.role(Role::Info)).patch(bold()))
                        .fit(format!("  \"{tag}\" is already there"), skin.muted())
                        .into(),
                ),
                Some(Notice::NotInList) if !showing => lines.push(
                    Strip::new()
                        .seg(" NO MATCH", warn)
                        .fit("  Only names from the list are added.", skin.muted())
                        .into(),
                ),
                _ => {}
            }
            let mut parts = vec![Element::from(Stack::new().child(boxed)).part(FIELD)];
            parts.extend(lines);

            let floats = if showing {
                let rows: Vec<Choice> = list
                    .iter()
                    .map(|s| Choice {
                        text: s.name.clone(),
                        hits: find(Matcher::Fuzzy, typed.trim(), &s.name)
                            .map(|(_, h)| h)
                            .unwrap_or_default(),
                        checked: None,
                        heading: false,
                        right: s.count.map(|c| c.to_string()).unwrap_or_default(),
                        note: if skin.bp >= Breakpoint::Lg {
                            s.note.clone()
                        } else {
                            String::new()
                        },
                    })
                    .collect();
                let most = if skin.bp < Breakpoint::Sm { 6 } else { 3 };
                let choices = Choices {
                    rows,
                    cursor: picked,
                    empty: "NO MATCH  Only names from the list are added.".into(),
                    text: skin.text(),
                    hit: skin.ink(skin.role(Role::Indicator)).patch(bold()),
                    muted: skin.muted(),
                    chosen: skin.cursor(),
                    most,
                    top: top.clone(),
                    above,
                };
                let (chips, list, ed) = (chips.clone(), list.clone(), ed.clone());
                let el = Element::from(choices)
                    .part(LIST)
                    .on_click(move |mouse: &MouseEvent| {
                        if mouse.kind != MouseKind::Down {
                            return Handled::No;
                        }
                        if let Some(i) = row_hit(mouse)
                            && let Some(s) = list.get(i)
                            && chips.add(&s.name, &list)
                        {
                            ed.borrow_mut().clear();
                            tick.update(|t| *t = t.wrapping_add(1));
                        }
                        Handled::Yes
                    });
                let rect = field_at;
                let wide = if skin.bp < Breakpoint::Sm {
                    rect.width
                } else if skin.bp >= Breakpoint::Lg {
                    (rect.width / 2).max(36)
                } else {
                    36.min(rect.width)
                };
                let place = Place {
                    anchor: Anchor::Beside(rect, Placement::Below),
                    width: Want::Cells(wide),
                    height: Want::Measure(10),
                };
                let mut floating = Floating::new(panel(&skin, skin.glow(), el), place);
                floating.backdrop = true;
                floating.dim = false;
                floating.on_backdrop = Some(Callback::new(move |()| hush.set(true)));
                layer.show(Z::Panel, floating)
            } else {
                layer.hide()
            };

            let seps = p.separators.clone();
            let removable = p.removable;
            let (ed_k, chips_k, list_k) = (ed.clone(), chips.clone(), list.clone());
            let bump = move || tick.update(|t| *t = t.wrapping_add(1));
            let add_typed = move |ed: &i3tui_kernel::Ref<Editor>| {
                let text = ed.borrow().text();
                if chips_k.add(&text, &list_k) {
                    ed.borrow_mut().clear();
                }
                pick.set(None);
                bump();
            };
            let chips_c = chips.clone();
            let list_c = list.clone();
            let in_form = field.in_form;
            let on_key = move |key: &KeyEvent| {
                let ed = &ed_k;
                let len = chips_c.tags.get().len();
                if let Some(i) = chip_at.get().filter(|i| *i < len) {
                    match key.code {
                        KeyCode::Char('h') | KeyCode::Left => {
                            chip_at.set(Some(i.saturating_sub(1)));
                        }
                        KeyCode::Char('l') | KeyCode::Right => {
                            chip_at.set((i + 1 < len).then_some(i + 1));
                        }
                        KeyCode::Char('x') | KeyCode::Delete if removable => {
                            chips_c.remove(i);
                            let left = len - 1;
                            chip_at.set((left > 0).then(|| i.min(left - 1)));
                        }
                        KeyCode::Enter => {
                            if let Some(tag) = chips_c.remove(i) {
                                ed.borrow_mut().set_text(&tag);
                            }
                            chip_at.set(None);
                        }
                        KeyCode::Esc => chip_at.set(None),
                        KeyCode::Tab | KeyCode::BackTab => {
                            chip_at.set(None);
                            return Handled::No;
                        }
                        _ => {}
                    }
                    bump();
                    return Handled::Yes;
                }
                let text = ed.borrow().text();
                let shown = list_c.len();
                match key.code {
                    KeyCode::Enter if key.mods.is_empty() => {
                        if let Some(s) = pick.get().and_then(|i| list_c.get(i)) {
                            if chips_c.add(&s.name, &list_c) {
                                ed.borrow_mut().clear();
                            }
                            pick.set(None);
                            bump();
                            return Handled::Yes;
                        }
                        if text.trim().is_empty() {
                            return if in_form { Handled::No } else { Handled::Yes };
                        }
                        add_typed(ed);
                        return Handled::Yes;
                    }
                    KeyCode::Char(c) if seps.contains(&c) && !key.mods.contains(Mods::CTRL) => {
                        add_typed(ed);
                        return Handled::Yes;
                    }
                    KeyCode::Down | KeyCode::Up if key.mods.is_empty() && shown > 0 => {
                        if onward(above, key.code == KeyCode::Down) {
                            pick.set(Some(pick.get().map_or(0, |i| (i + 1).min(shown - 1))));
                        } else {
                            pick.set(pick.get().and_then(|i| i.checked_sub(1)));
                        }
                        return Handled::Yes;
                    }
                    KeyCode::Tab if key.mods.is_empty() => {
                        if let Some(s) = pick.get().and_then(|i| list_c.get(i)) {
                            ed.borrow_mut().set_text(&s.name);
                            pick.set(None);
                            bump();
                            return Handled::Yes;
                        }
                        return Handled::No;
                    }
                    KeyCode::Backspace if key.mods.is_empty() && text.is_empty() && len > 0 => {
                        if let Some(tag) = chips_c.remove(len - 1) {
                            ed.borrow_mut().set_text(&tag);
                        }
                        bump();
                        return Handled::Yes;
                    }
                    KeyCode::Left
                        if key.mods.is_empty() && ed.borrow().cursor().1 == 0 && len > 0 =>
                    {
                        chip_at.set(Some(len - 1));
                        return Handled::Yes;
                    }
                    KeyCode::Esc if showing => {
                        hush.set(true);
                        return Handled::Yes;
                    }
                    _ => {}
                }
                let Some(pr) = press(key) else {
                    return Handled::No;
                };
                let took = ed.borrow_mut().press(pr);
                if ed.borrow().text() != text {
                    pick.set(None);
                    hush.set(false);
                    chips_c.notice.set(None);
                }
                if took {
                    bump();
                }
                if took || pr.typed().is_some() {
                    Handled::Yes
                } else {
                    Handled::No
                }
            };
            let (chips_p, list_p, ed_p) = (chips.clone(), list.clone(), ed.clone());
            let seps_p = p.separators.clone();
            let on_paste = move |pasted: &str| {
                for piece in pasted.split(|c: char| seps_p.contains(&c) || c == '\n') {
                    chips_p.add(piece, &list_p);
                }
                ed_p.borrow_mut().clear();
                tick.update(|t| *t = t.wrapping_add(1));
                Handled::Yes
            };
            let el = Column::of(parts)
                .focusable(true)
                .typing(chip_at.get().is_none())
                .on_key(on_key)
                .on_paste(on_paste);
            Element::from(Stack::new().child(el).child(floats))
        }
    }
}
