//! How an Autocomplete draws, takes keys and gets its options.

use std::rc::Rc;

use i3tui_kernel::{
    Callback, Component, Cx, Element, Handled, KeyCode, KeyEvent, MouseEvent, MouseKind, Policy,
    Ref, Stack, State, Stream, StreamSender,
};
use i3tui_layout::Breakpoint;
use i3tui_runtime::SourceRef;
use i3tui_text::Editor;
use serde_json::{Value, json};

use super::{Answered, Props, Reply, Tell};
use crate::base::{Cap, Column, Flow, Grow, Shared, Skin, Strip, clicked, use_follow_remote};
use crate::card::Border;
use crate::field::{Dress, FieldCx, TextLine, dress, is_ctrl, press, use_field};
use crate::layer::{Anchor, Floating, Place, Placement, Want, Z, panel, use_layer};
use crate::reading::Scroll;
use crate::rows::Feed;
use crate::select::{Choice, Choices, FIELD, LIST, find, listed_above, onward, row_hit};
use crate::sourced::{events_to, use_source_lines, with_badge};
use crate::tag_input::{Suggestion, chip, remote_tags};

pub(super) struct Autocomplete;

/// It stops here from `Md`, so a wide screen doesn't stretch it.
const MAX: u16 = 40;

/// A source's answer is cut to at most this many options.
const MOST: usize = 1000;

/// An option as listed, with the characters what's typed matched.
#[derive(Clone)]
struct Listed {
    option: Suggestion,
    hits: Vec<usize>,
}

/// The options to list for `query`: each group's together, the groups in
/// the order they first come. Given ones are filtered by the matcher and
/// ranked; `loaded` ones were found by whoever loaded them, so they're
/// all listed, in their order, with the letters that match lit.
fn listed(p: &Props, query: &str, loaded: Option<&[Suggestion]>) -> Vec<Listed> {
    let from = loaded.unwrap_or(&p.options);
    let mut groups: Vec<&str> = Vec::new();
    for o in from {
        if !groups.contains(&o.group.as_str()) {
            groups.push(&o.group);
        }
    }
    let mut found: Vec<(usize, u8, usize, Listed)> = from
        .iter()
        .enumerate()
        .filter_map(|(i, o)| {
            let (rank, hits) = match find(p.matcher, query, &o.name) {
                Some((_, hits)) if loaded.is_some() => (0, hits),
                Some(found) => found,
                None if loaded.is_some() => (0, Vec::new()),
                None => return None,
            };
            let group = groups.iter().position(|g| *g == o.group).unwrap_or(0);
            let option = o.clone();
            Some((group, rank, i, Listed { option, hits }))
        })
        .collect();
    found.sort_by_key(|(group, rank, i, _)| (*group, *rank, *i));
    found.into_iter().map(|(_, _, _, listed)| listed).collect()
}

/// The list's rows, a heading over each named group, and which option
/// each row is, none for a heading.
fn rows_of(
    list: &[Listed],
    chosen: Option<&[String]>,
    notes: bool,
) -> (Vec<Choice>, Vec<Option<usize>>) {
    let mut rows = Vec::new();
    let mut by_row = Vec::new();
    let mut group: Option<&str> = None;
    for (i, l) in list.iter().enumerate() {
        let o = &l.option;
        if group != Some(o.group.as_str()) && !o.group.is_empty() {
            rows.push(Choice {
                text: o.group.clone(),
                hits: Vec::new(),
                checked: None,
                heading: true,
                right: String::new(),
                note: String::new(),
            });
            by_row.push(None);
        }
        group = Some(&o.group);
        rows.push(Choice {
            text: o.name.clone(),
            hits: l.hits.clone(),
            checked: chosen.map(|c| c.contains(&o.name)),
            heading: false,
            right: o.count.map(|n| n.to_string()).unwrap_or_default(),
            note: if notes { o.note.clone() } else { String::new() },
        });
        by_row.push(Some(i));
    }
    (rows, by_row)
}

/// The options in a source's answer: strings, or objects with a `label`
/// and, if it likes, a `group`, `count` and `note`.
fn options_of(line: &Value) -> Option<Vec<Suggestion>> {
    let items = line.get("options")?.as_array()?;
    let text = |o: &serde_json::Map<String, Value>, key: &str| {
        o.get(key).and_then(Value::as_str).map(str::to_owned)
    };
    let options = items
        .iter()
        .filter_map(|item| match item {
            Value::String(name) => Some(Suggestion::new(name.clone())),
            Value::Object(o) => {
                let name = text(o, "label").or_else(|| text(o, "name"))?;
                let mut s = Suggestion::new(name);
                if let Some(group) = text(o, "group") {
                    s = s.group(group);
                }
                if let Some(n) = o.get("count").and_then(Value::as_u64) {
                    s = s.count(n);
                }
                if let Some(note) = text(o, "note") {
                    s = s.describe(note);
                }
                Some(s)
            }
            _ => None,
        })
        .take(MOST)
        .collect();
    Some(options)
}

/// The value a host set: one option's text, or several as a list or one
/// line with commas when it's multiple.
fn read_remote(multiple: bool, value: &Value) -> Option<Vec<String>> {
    if multiple {
        return remote_tags(value);
    }
    match value {
        Value::Null => Some(Vec::new()),
        Value::String(text) if text.is_empty() => Some(Vec::new()),
        Value::String(text) => Some(vec![text.clone()]),
        _ => None,
    }
}

/// Its state, and what changes it, for the handlers.
#[derive(Clone)]
struct Ctl {
    p: Rc<Props>,
    values: State<Vec<String>>,
    ed: Ref<Editor>,
    tick: State<u64>,
    open: State<bool>,
    /// The option the arrows are on, by its place in the list.
    cursor: State<Option<usize>>,
    /// Typed over since the list opened or an option was picked, so the
    /// text is a query, not the value.
    dirty: State<bool>,
    /// The last query asked for, by its number.
    asked: State<(u64, String)>,
    answers: StreamSender<Answered>,
    out: Option<SourceRef>,
    tell: Tell,
    /// The chip the keys are on, none while they're in the text.
    chip_at: State<Option<usize>>,
}

impl Ctl {
    fn bump(&self) {
        self.tick.update(|t| *t = t.wrapping_add(1));
    }

    fn text(&self) -> String {
        self.ed.borrow().text()
    }

    fn loads(&self) -> bool {
        self.p.load.is_some() || self.out.is_some()
    }

    /// Asks the code or the source for the options of `query`.
    fn ask(&self, query: &str) {
        if !self.loads() {
            return;
        }
        let ask = self.asked.get().0.wrapping_add(1);
        self.asked.set((ask, query.to_owned()));
        if let Some(load) = &self.p.load {
            let answers = self.answers.clone();
            load(
                query,
                Reply {
                    sender: answers,
                    ask,
                },
            );
        }
        if let Some(out) = &self.out {
            let _ = out.send(&json!({ "query": query }));
        }
    }

    fn open_list(&self) {
        self.open.set(true);
        self.dirty.set(false);
        self.cursor.set(None);
        let query = if self.p.multiple {
            self.text().trim().to_owned()
        } else {
            String::new()
        };
        self.ask(&query);
    }

    /// What's typed changed.
    fn typed(&self) {
        self.dirty.set(true);
        self.cursor.set(None);
        self.open.set(true);
        self.ask(self.text().trim());
    }

    /// Whether what's typed waits to be taken.
    fn pending(&self) -> bool {
        if self.p.multiple {
            !self.text().trim().is_empty()
        } else {
            self.dirty.get()
        }
    }

    fn highlight(&self, to: Option<usize>, list: &[Listed]) {
        self.cursor.set(to);
        if let Some(o) = to.and_then(|i| list.get(i)) {
            self.tell.select(o.option.name.clone());
        }
    }

    /// The single value is now `now`.
    fn change(&self, now: Vec<String>) {
        if now == self.values.get() {
            return;
        }
        self.values.set(now.clone());
        self.tell.change(now.into_iter().next().unwrap_or_default());
    }

    /// The chosen options, when it's multiple, are now `now`.
    fn choose(&self, now: Vec<String>) {
        self.values.set(now.clone());
        self.tell.choose(now);
    }

    fn pick(&self, name: &str) {
        if self.p.multiple {
            let mut now = self.values.get();
            match now.iter().position(|v| v == name) {
                Some(at) => {
                    now.remove(at);
                }
                None => now.push(name.to_owned()),
            }
            self.choose(now);
            if !self.text().is_empty() {
                self.ed.borrow_mut().clear();
                self.ask("");
            }
            self.cursor.set(None);
        } else {
            self.ed.borrow_mut().set_text(name);
            self.open.set(false);
            self.dirty.set(false);
            self.change(vec![name.to_owned()]);
        }
        self.bump();
    }

    /// Takes what's typed as it is: as the value or a chip when it's
    /// free solo, and clearing the value when it's emptied. Otherwise the
    /// field shows the value again.
    fn commit(&self) {
        let text = self.text().trim().to_owned();
        if self.p.multiple {
            let now = self.values.get();
            if self.p.free_solo && !text.is_empty() {
                if !now.contains(&text) {
                    self.choose([now, vec![text]].concat());
                }
                self.ed.borrow_mut().clear();
            }
        } else {
            if self.dirty.get() && (self.p.free_solo || text.is_empty()) {
                self.change(if text.is_empty() {
                    Vec::new()
                } else {
                    vec![text]
                });
            }
            let shown = self.values.get().into_iter().next().unwrap_or_default();
            self.ed.borrow_mut().set_text(&shown);
            self.dirty.set(false);
        }
        self.open.set(false);
        self.bump();
    }

    fn remove(&self, at: usize) {
        let mut now = self.values.get();
        if at < now.len() {
            now.remove(at);
            self.choose(now);
        }
    }

    /// The `×`: no value, nothing typed.
    fn clear(&self) {
        self.ed.borrow_mut().clear();
        self.dirty.set(false);
        self.cursor.set(None);
        self.chip_at.set(None);
        if self.p.multiple {
            if !self.values.get().is_empty() {
                self.choose(Vec::new());
            }
        } else {
            self.change(Vec::new());
        }
        self.bump();
    }

    /// Whether the `×` shows: there's something to clear.
    fn clears(&self) -> bool {
        self.p.clearable && (!self.values.get().is_empty() || !self.text().is_empty())
    }
}

/// A key while the keys are on chip `i` of `len`.
fn on_chip(ctl: &Ctl, i: usize, len: usize, key: &KeyEvent) -> Handled {
    match key.code {
        KeyCode::Left => ctl.chip_at.set(Some(i.saturating_sub(1))),
        KeyCode::Right => ctl.chip_at.set((i + 1 < len).then_some(i + 1)),
        KeyCode::Delete | KeyCode::Backspace => {
            ctl.remove(i);
            let left = len - 1;
            ctl.chip_at.set((left > 0).then(|| i.min(left - 1)));
        }
        KeyCode::Tab | KeyCode::BackTab => {
            ctl.chip_at.set(None);
            return Handled::No;
        }
        KeyCode::Esc => ctl.chip_at.set(None),
        // A character or anything else goes back to the text.
        _ => {
            ctl.chip_at.set(None);
            return type_in(ctl, key);
        }
    }
    ctl.bump();
    Handled::Yes
}

/// What it does with a key, `on` the option the arrows are on.
fn on_key(ctl: &Ctl, list: &[Listed], on: Option<usize>, above: bool, key: &KeyEvent) -> Handled {
    let len = ctl.values.get().len();
    if let Some(i) = ctl.chip_at.get().filter(|i| ctl.p.multiple && *i < len) {
        return on_chip(ctl, i, len, key);
    }
    let open = ctl.open.get();
    let forward = match key.code {
        KeyCode::Down if key.mods.is_empty() => Some(onward(above, true)),
        KeyCode::Up if key.mods.is_empty() => Some(onward(above, false)),
        _ if is_ctrl(key, 'n') => Some(true),
        _ if is_ctrl(key, 'p') => Some(false),
        _ => None,
    };
    if let Some(forward) = forward {
        if !open {
            ctl.open_list();
        } else if !list.is_empty() {
            let end = list.len() - 1;
            let to = match (forward, on) {
                (true, None) => Some(0),
                (true, Some(i)) => Some((i + 1).min(end)),
                (false, Some(0)) if ctl.p.free_solo => None,
                (false, i) => i.map(|i| i.saturating_sub(1)),
            };
            ctl.highlight(to, list);
        }
        return Handled::Yes;
    }
    match key.code {
        KeyCode::Enter if key.mods.is_empty() => {
            if open && let Some(o) = on.and_then(|i| list.get(i)) {
                ctl.pick(&o.option.name);
                return Handled::Yes;
            }
            if open || ctl.pending() {
                ctl.commit();
                return Handled::Yes;
            }
            Handled::No
        }
        KeyCode::Esc if open => {
            ctl.open.set(false);
            Handled::Yes
        }
        KeyCode::Tab | KeyCode::BackTab => {
            if ctl.pending() {
                ctl.commit();
            }
            ctl.open.set(false);
            Handled::No
        }
        KeyCode::Left
            if key.mods.is_empty()
                && ctl.p.multiple
                && len > 0
                && ctl.ed.borrow().cursor().1 == 0 =>
        {
            ctl.open.set(false);
            ctl.chip_at.set(Some(len - 1));
            ctl.bump();
            Handled::Yes
        }
        KeyCode::Backspace if key.mods.is_empty() && ctl.p.multiple && ctl.text().is_empty() => {
            let n = ctl.values.get().len();
            if n > 0 {
                ctl.remove(n - 1);
            }
            Handled::Yes
        }
        _ => type_in(ctl, key),
    }
}

/// A key the text takes.
fn type_in(ctl: &Ctl, key: &KeyEvent) -> Handled {
    let Some(pr) = press(key) else {
        return Handled::No;
    };
    let before = ctl.text();
    let took = ctl.ed.borrow_mut().press(pr);
    if ctl.text() != before {
        ctl.typed();
    }
    if took {
        ctl.bump();
    }
    if took || pr.typed().is_some() {
        Handled::Yes
    } else {
        Handled::No
    }
}

/// The field: the chips when it's multiple, then the text.
fn field_box(skin: &Skin, ctl: &Ctl, field: &FieldCx, left: Shared<Scroll>) -> Element {
    let p = &ctl.p;
    let now = ctl.values.get();
    let (typed, at) = {
        let e = ctl.ed.borrow();
        (e.text(), e.cursor().1)
    };
    let line = TextLine {
        text: typed,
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
        right: if ctl.clears() { "× ▾" } else { "▾" }.into(),
        left,
        keep_caret: None,
    };
    let line = clear_on_click(Element::from(line), ctl);
    let inside = if p.multiple {
        let here = ctl.chip_at.get();
        let mut row: Vec<Element> = now
            .iter()
            .enumerate()
            .map(|(i, tag)| {
                let ctl = ctl.clone();
                let chip = chip(skin, tag, here == Some(i), false, true);
                clicked(chip, move || ctl.remove(i))
            })
            .collect();
        // The text takes the rest of the row, so its `×` and `▾` sit at
        // the right end.
        row.push(line.hint(Grow));
        Flow::row(1).wrap().of(row)
    } else {
        line
    };
    let label = field.label(p.label.as_deref());
    dress(
        skin,
        &Dress {
            label: label.as_deref(),
            place: field.place(skin.bp, false),
            help: None,
            status: &field.status,
            show_valid: false,
            chip: None,
        },
        inside,
    )
}

/// The text line, a click on its `×` clearing the field.
fn clear_on_click(line: Element, ctl: &Ctl) -> Element {
    if !ctl.clears() {
        return line;
    }
    let ctl = ctl.clone();
    line.on_click(move |mouse: &MouseEvent| {
        let Some((x, _)) = mouse.local() else {
            return Handled::No;
        };
        // `× ▾` at the right end: the `×` three cells in, a cell either
        // side of it taken too.
        let w = mouse.area.width;
        if mouse.kind != MouseKind::Down || x + 4 < w || x + 2 > w {
            return Handled::No;
        }
        ctl.clear();
        Handled::Yes
    })
}

/// The open list, under the field or over it.
struct Open {
    list: Rc<Vec<Listed>>,
    on: Option<usize>,
    waiting: bool,
    top: Shared<Scroll>,
    above: bool,
    field_at: ratatui_core::layout::Rect,
}

fn list_float(skin: &Skin, ctl: &Ctl, open: &Open) -> Floating {
    let chosen = ctl.p.multiple.then(|| ctl.values.get());
    let notes = skin.bp >= Breakpoint::Lg;
    let (rows, by_row) = rows_of(&open.list, chosen.as_deref(), notes);
    let cursor = open
        .on
        .and_then(|on| by_row.iter().position(|r| *r == Some(on)));
    let choices = Choices {
        rows,
        cursor,
        empty: if open.waiting {
            "Loading…".into()
        } else {
            "No options".into()
        },
        text: skin.text(),
        hit: skin
            .ink(skin.role(i3tui_theme::Role::Indicator))
            .patch(crate::base::bold()),
        muted: skin.muted(),
        chosen: skin.cursor(),
        most: 8,
        top: open.top.clone(),
        above: open.above,
    };
    let (picker, list) = (ctl.clone(), Rc::clone(&open.list));
    let el = Element::from(choices)
        .part(LIST)
        .on_click(move |mouse: &MouseEvent| {
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let at = row_hit(mouse).and_then(|row| by_row.get(row).copied().flatten());
            if let Some(o) = at.and_then(|i| list.get(i)) {
                picker.pick(&o.option.name);
            }
            Handled::Yes
        });
    // Below `Sm`, as Select's: across the screen, what's typed over it.
    let small = skin.bp < Breakpoint::Sm;
    let (el, place) = if small {
        let label = ctl.p.label.clone().unwrap_or_default();
        let typed = ctl.text();
        let head = Strip::new().fit(label, skin.text().patch(crate::base::bold()));
        let search = Strip::new().fit(
            if typed.is_empty() { "_".into() } else { typed },
            skin.text(),
        );
        let place = Place {
            anchor: Anchor::Center,
            width: Want::Fill,
            height: Want::Measure(u16::MAX),
        };
        (Column::of([head.into(), search.into(), el]), place)
    } else {
        let place = Place {
            anchor: Anchor::Beside(open.field_at, Placement::Below),
            width: Want::Cells(open.field_at.width.max(10)),
            height: Want::Measure(10),
        };
        (el, place)
    };
    let mut floating = Floating::new(panel(skin, skin.glow(), el), place);
    floating.backdrop = true;
    floating.dim = small;
    let away = ctl.clone();
    floating.on_backdrop = Some(Callback::new(move |()| away.commit()));
    floating
}

/// The answer to the last query, from the code's answers that came and
/// the source's lines, if one came.
fn answered(
    asked: &(u64, String),
    came: Vec<Answered>,
    lines: &[(usize, Value)],
) -> Option<Answered> {
    let mut found = came.into_iter().rfind(|(ask, _)| *ask == asked.0);
    for (_, line) in lines {
        let fits = line
            .get("query")
            .and_then(Value::as_str)
            .is_none_or(|q| q == asked.1);
        if fits && let Some(options) = options_of(line) {
            found = Some((asked.0, options));
        }
    }
    found
}

impl Component for Autocomplete {
    type Props = Props;

    const KEYS: &'static [i3tui_kernel::KeyAction] = super::Autocomplete::KEYS;

    fn render(&self, cx: &mut Cx, p: &Props) -> Element {
        let skin = Skin::of(cx);
        let layer = use_layer(cx);
        let multiple = p.multiple;
        let values = use_follow_remote(cx, &p.value, move |v| read_remote(multiple, v));
        let ed = cx.use_ref(|| Editor::line(""));
        let tick = cx.use_state(|| 0u64);
        let open = cx.use_state(|| false);
        let cursor = cx.use_state(|| None::<usize>);
        let dirty = cx.use_state(|| false);
        let chip_at = cx.use_state(|| None::<usize>);
        let asked = cx.use_state(|| (0u64, String::new()));
        let answer = cx.use_state(|| None::<Answered>);
        let shown = cx.use_ref(Vec::<String>::new);
        let left = cx.use_ref(Shared::<Scroll>::default).borrow().clone();
        let top = cx.use_ref(Shared::<Scroll>::default).borrow().clone();
        // At most 8 answers wait for a frame, the newest kept: only the
        // last query's counts.
        let stream = Stream::new().buffer(8).on_overflow(Policy::DropOldest);
        let (answers, came) = cx.use_stream::<Answered>(stream);
        let names: Vec<String> = p.source.iter().cloned().collect();
        let lines = use_source_lines(cx, &names, p.id.as_deref());
        let feed = p
            .source
            .as_ref()
            .map_or_else(|| Feed::rows([]), |name| Feed::source(name.clone()));
        let out = events_to(cx, &feed, p.source.as_deref());
        let field_at = cx.use_part(FIELD);
        let above = listed_above(cx.use_part(LIST), field_at);
        let now = values.get();
        let field = use_field(cx, p.label.as_deref(), &format!("{now:?}"), None);
        if let Some(found) = answered(&asked.get(), came, &lines) {
            answer.set(Some(found));
        }
        let props = Rc::new(p.clone());
        let ctl = Ctl {
            p: Rc::clone(&props),
            values,
            ed,
            tick,
            open,
            cursor,
            dirty,
            asked,
            answers,
            out,
            tell: Tell {
                p: props,
                sender: p.report.sender(cx),
            },
            chip_at,
        };
        follow_value(&ctl, &shown, field.focused);
        let waiting =
            p.loading || (ctl.loads() && answer.get().map(|(ask, _)| ask) != Some(asked.get().0));
        let loaded = ctl
            .loads()
            .then(|| answer.get().map(|(_, options)| options).unwrap_or_default());
        let typed = ctl.text();
        let query = if multiple || dirty.get() {
            typed.trim()
        } else {
            ""
        };
        let list = if waiting {
            Vec::new()
        } else {
            listed(p, query, loaded.as_deref())
        };
        let on = cursor
            .get()
            .filter(|i| *i < list.len())
            .or_else(|| (!p.free_solo && !list.is_empty()).then_some(0));
        let list = Rc::new(list);
        let showing = open.get() && (waiting || !list.is_empty() || !p.free_solo);
        let floats = if showing {
            let at = Open {
                list: Rc::clone(&list),
                on,
                waiting,
                top,
                above,
                field_at,
            };
            layer.show(Z::Panel, list_float(&skin, &ctl, &at))
        } else {
            layer.hide()
        };
        let boxed = field_box(&skin, &ctl, &field, left);
        let el = taking(boxed, ctl, list, on, above);
        let cap = match p.width {
            Some(w) => Some(w),
            None if skin.bp >= Breakpoint::Md && !field.in_form => Some(MAX),
            None => None,
        };
        // As tall as the field, so the list opens right under it.
        let el = Cap::upto(cap, Column::of([el]));
        let el = with_badge(cx, el, &feed, Some(Border::Auto));
        Element::from(Stack::new().child(el).child(floats))
    }
}

/// The field, taking keys and clicks.
fn taking(
    boxed: Element,
    ctl: Ctl,
    list: Rc<Vec<Listed>>,
    on: Option<usize>,
    above: bool,
) -> Element {
    let (keys, pastes) = (ctl.clone(), ctl.clone());
    Element::from(Stack::new().child(boxed))
        .part(FIELD)
        .focusable(true)
        .typing(ctl.chip_at.get().is_none())
        .on_key(move |key: &KeyEvent| on_key(&keys, &list, on, above, key))
        .on_paste(move |pasted: &str| {
            pastes.chip_at.set(None);
            let text = pasted.trim_end_matches(['\r', '\n']);
            pastes.ed.borrow_mut().insert(text);
            pastes.typed();
            pastes.bump();
            Handled::Yes
        })
        .on_click(move |mouse: &MouseEvent| {
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            if ctl.open.get() {
                ctl.open.set(false);
            } else {
                ctl.open_list();
            }
            Handled::Yes
        })
}

/// Keeps a single value's text in the field: when the value changes, and
/// whenever nothing is typed over it. The list closes as the focus
/// leaves, and what was typed over the value goes unless it's free solo.
fn follow_value(ctl: &Ctl, shown: &Ref<Vec<String>>, focused: bool) {
    if !focused {
        ctl.open.set(false);
        if ctl.dirty.get() && !ctl.p.free_solo && !ctl.p.multiple {
            ctl.dirty.set(false);
        }
    }
    let now = ctl.values.get();
    if ctl.p.multiple {
        return;
    }
    let changed = *shown.borrow() != now;
    if changed {
        now.clone_into(&mut shown.borrow_mut());
        ctl.dirty.set(false);
    }
    let value = now.into_iter().next().unwrap_or_default();
    if !ctl.dirty.get() && ctl.text() != value {
        ctl.ed.borrow_mut().set_text(&value);
    }
}
