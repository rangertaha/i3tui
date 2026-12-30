//! `Select`: one option or several from a list that opens under the
//! field, which is also a search box. See docs/forms/select.md.

use i3tui_kernel::{Callback, Canvas, Draw, DrawCx, Element, Limits, PartId, Size, element};
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;
use unicode_segmentation::UnicodeSegmentation;

use crate::base::{Common, Shared, bold, common_options, write};
use crate::form::Field;
use i3tui_kernel::KeyAction;
use i3tui_text::cells::width;

/// How what you type finds options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Matcher {
    /// The letters in order, not together: `bl` finds `bootstrap-light`.
    #[default]
    Fuzzy,
    /// The option starts with it.
    Prefix,
    /// The option has it anywhere.
    Contains,
}

/// How well `query` matches `option`, lower first, and the characters
/// it matched. A match at the start comes first, then at a word's
/// start, then anywhere. Case is ignored.
pub(crate) fn find(matcher: Matcher, query: &str, option: &str) -> Option<(u8, Vec<usize>)> {
    if query.is_empty() {
        return Some((0, Vec::new()));
    }
    let q: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let o: Vec<char> = option.chars().flat_map(char::to_lowercase).collect();
    // not drawn: letters matched one to one
    if o.len() != option.chars().count() {
        // A letter that lowers to several: fall back to a plain search.
        let lower = option.to_lowercase();
        return lower
            .contains(&query.to_lowercase())
            .then(|| (2, Vec::new()));
    }
    let word_start = |i: usize| i == 0 || !o[i - 1].is_alphanumeric();
    let together =
        |from: usize| -> bool { from + q.len() <= o.len() && o[from..from + q.len()] == q[..] };
    let run = |from: usize| (from..from + q.len()).collect::<Vec<_>>();
    match matcher {
        Matcher::Prefix => together(0).then(|| (0, run(0))),
        Matcher::Contains => (0..o.len()).find(|i| together(*i)).map(|i| {
            (
                if i == 0 {
                    0
                } else if word_start(i) {
                    1
                } else {
                    2
                },
                run(i),
            )
        }),
        Matcher::Fuzzy => {
            if together(0) {
                return Some((0, run(0)));
            }
            if let Some(i) = (0..o.len()).find(|i| word_start(*i) && together(*i)) {
                return Some((1, run(i)));
            }
            let mut at = Vec::with_capacity(q.len());
            let mut from = 0;
            for c in &q {
                let i = (from..o.len()).find(|i| o[*i] == *c)?;
                at.push(i);
                from = i + 1;
            }
            let rank = if at.first() == Some(&0) {
                0
            } else if at.first().is_some_and(|i| word_start(*i)) {
                1
            } else {
                2
            };
            Some((rank, at))
        }
    }
}

/// What a select bound to a form holds: the chosen option's index or
/// its text.
pub trait SelectValue: Clone + 'static {
    /// The chosen option's index among `options`.
    fn index(&self, options: &[String]) -> usize;
    /// The value for option `i` of `options`.
    fn from_index(i: usize, options: &[String]) -> Self;
}

impl SelectValue for usize {
    fn index(&self, _options: &[String]) -> usize {
        *self
    }

    fn from_index(i: usize, _options: &[String]) -> Self {
        i
    }
}

impl SelectValue for String {
    fn index(&self, options: &[String]) -> usize {
        options.iter().position(|o| o == self).unwrap_or(0)
    }

    fn from_index(i: usize, options: &[String]) -> Self {
        options.get(i).cloned().unwrap_or_default()
    }
}

/// Pick one option, or several, from a list that opens under the field.
#[derive(Clone)]
pub struct Select {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    options: Vec<String>,
    selected: usize,
    chosen: Vec<usize>,
    multi: bool,
    search: bool,
    matcher: Matcher,
    label: Option<String>,
    width: Option<u16>,
    on_change: Option<Callback<usize>>,
    on_choose: Option<Callback<Vec<usize>>>,
    on_search: Option<Callback<String>>,
}

impl Select {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("pick", &["Enter"], "open the list, or pick the option"),
        KeyAction::new("toggle", &["Space"], "open the list, or tick the option"),
        KeyAction::new("next", &["Down", "Ctrl-n", "j"], "the option below"),
        KeyAction::new("prev", &["Up", "Ctrl-p", "k"], "the option above"),
        KeyAction::new("close", &["Esc"], "close the list"),
    ];

    /// A select of `options`, the first chosen.
    #[must_use]
    pub fn new(options: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            props: Props {
                options: options.into_iter().map(Into::into).collect(),
                selected: 0,
                chosen: Vec::new(),
                multi: false,
                search: true,
                matcher: Matcher::Fuzzy,
                label: None,
                width: None,
                on_change: None,
                on_choose: None,
                on_search: None,
            },
            common: Common::default(),
        }
    }

    /// A select tied to one field of a form's value.
    #[must_use]
    pub fn bind<V: SelectValue>(
        field: Field<V>,
        options: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let select = Self::new(options);
        let all = select.props.options.clone();
        let at = field.get().index(&all);
        select
            .selected(at)
            .on_change(move |i| field.set(V::from_index(i, &all)))
    }

    /// The chosen option. The first by default.
    #[must_use]
    pub fn selected(mut self, i: usize) -> Self {
        self.props.selected = i;
        self
    }

    /// The chosen options, when it's multi.
    #[must_use]
    pub fn chosen(mut self, chosen: impl IntoIterator<Item = usize>) -> Self {
        self.props.chosen = chosen.into_iter().collect();
        self
    }

    /// Choose several, each with a check.
    #[must_use]
    pub fn multi(mut self, multi: bool) -> Self {
        self.props.multi = multi;
        self
    }

    /// The field is a search box while it's open. On by default.
    #[must_use]
    pub fn search(mut self, search: bool) -> Self {
        self.props.search = search;
        self
    }

    /// How what you type finds options. `Fuzzy` by default.
    #[must_use]
    pub fn matcher(mut self, matcher: Matcher) -> Self {
        self.props.matcher = matcher;
        self
    }

    /// Text above the field, or on its border below `Sm`.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// The field this many cells wide.
    #[must_use]
    pub fn width(mut self, cells: u16) -> Self {
        self.props.width = Some(cells);
        self
    }

    /// Called with the option chosen.
    #[must_use]
    pub fn on_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.props.on_change = Some(Callback::new(f));
        self
    }

    /// Called with every chosen option, in order, when it's multi.
    #[must_use]
    pub fn on_choose(mut self, f: impl Fn(Vec<usize>) + 'static) -> Self {
        self.props.on_choose = Some(Callback::new(f));
        self
    }

    /// Called with what's typed when it changes.
    #[must_use]
    pub fn on_search(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_search = Some(Callback::new(f));
        self
    }

    common_options!();
}

impl From<Select> for Element {
    fn from(select: Select) -> Self {
        select.common.apply(element(imp::Select, select.props))
    }
}

/// One row of an open list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    pub(crate) text: String,
    /// The characters what's typed matched.
    pub(crate) hits: Vec<usize>,
    pub(crate) checked: Option<bool>,
    /// A group's heading, not an option: muted, and never the cursor's.
    pub(crate) heading: bool,
    /// A word at the right, like how often it's used.
    pub(crate) right: String,
    /// A muted line between the text and the word, from `Lg`.
    pub(crate) note: String,
}

/// An open list's rows: the one you're on glows, matched letters are
/// bold in the indicator colour. Above its field, it lists from the
/// bottom up, so the best match stays next to the field. Each row it
/// draws is part [`ROW`], indexed by its place in `rows`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choices {
    pub(crate) rows: Vec<Choice>,
    pub(crate) cursor: Option<usize>,
    pub(crate) empty: String,
    pub(crate) text: Style,
    pub(crate) hit: Style,
    pub(crate) muted: Style,
    pub(crate) chosen: Style,
    pub(crate) most: u16,
    pub(crate) top: Shared<crate::reading::Scroll>,
    /// It's over the field it opens from, so it runs bottom up.
    pub(crate) above: bool,
}

/// A row of an open list, by its place in the list's rows.
pub(crate) const ROW: &str = "row";
/// An open list, the whole of it.
pub(crate) const LIST: PartId = PartId::named("list");
/// The field a list opens from.
pub(crate) const FIELD: PartId = PartId::named("field");

/// The row of an open list a click landed on.
pub(crate) fn row_hit(mouse: &i3tui_kernel::MouseEvent) -> Option<usize> {
    let hit = mouse.hit.filter(|hit| hit.part.name == ROW)?;
    usize::try_from(hit.part.index).ok()
}

/// Whether a list drawn at `list` is over its field at `field`, where
/// it runs bottom up.
pub(crate) fn listed_above(list: Rect, field: Rect) -> bool {
    field.height > 0 && list.height > 0 && list.bottom() <= field.y
}

/// Whether an arrow goes on through a list's rows, `Down` given as `down`.
/// The arrows follow the screen, so over its field, where the list runs
/// bottom up, `Up` goes on and `Down` comes back.
pub(crate) fn onward(above: bool, down: bool) -> bool {
    down != above
}

impl Draw for Choices {
    #[allow(clippy::many_single_char_names)]
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let area = c.area();
        if area.is_empty() {
            return;
        }
        if self.rows.is_empty() {
            write(c, (0, 0), &self.empty, area.width, self.muted);
            return;
        }
        let h = usize::from(area.height);
        let n = self.rows.len();
        let mut scroll = self.top.get();
        let top = scroll.view(self.cursor.unwrap_or(scroll.top()), h, n);
        self.top.set(scroll);
        for line in 0..h.min(n - top) {
            let i = top + line;
            let row = &self.rows[i];
            let line = u16::try_from(line).unwrap_or(0);
            let y = if self.above {
                area.height - 1 - line
            } else {
                line
            };
            let index = u32::try_from(i).unwrap_or(u32::MAX);
            let mut c = c.part(PartId::new(ROW, index), Rect::new(0, y, area.width, 1));
            if row.heading {
                write(
                    &mut c,
                    (0, 0),
                    &row.text,
                    area.width,
                    self.muted.patch(bold()),
                );
                continue;
            }
            let on = self.cursor == Some(i);
            let lay = |s: Style| if on { s.patch(self.chosen) } else { s };
            if on {
                c.style(Rect::new(0, 0, area.width, 1), self.chosen);
            }
            let mut x = 0;
            if let Some(checked) = row.checked {
                let mark = if checked { "[x] " } else { "[ ] " };
                x += write(&mut c, (x, 0), mark, area.width, lay(self.text));
            }
            let rw = width(&row.right).get();
            let end = area.width.saturating_sub(if rw > 0 { rw + 1 } else { 0 });
            // A character as seen may be several: an accent, a joined emoji.
            let mut ci = 0;
            for g in row.text.graphemes(true) {
                // not drawn: which characters these are, as `hits` has them
                let chars = ci..ci + g.chars().count();
                ci = chars.end;
                let w = width(g).get();
                if x + w > end {
                    break;
                }
                let style = if chars.clone().any(|ci| row.hits.contains(&ci)) {
                    self.hit
                } else {
                    self.text
                };
                x += write(&mut c, (x, 0), g, w, lay(style));
            }
            if !row.note.is_empty() {
                let at = area.width / 3;
                if at > x + 1 && at < end {
                    write(&mut c, (at, 0), &row.note, end - at, lay(self.muted));
                }
            }
            if rw > 0 && rw < area.width {
                write(
                    &mut c,
                    (area.width - rw, 0),
                    &row.right,
                    rw,
                    lay(self.muted),
                );
            }
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        let wide = self
            .rows
            .iter()
            .map(|r| width(&r.text).get() + width(&r.right).get() + 6)
            .max()
            .unwrap_or_else(|| width(&self.empty).get());
        let n = u16::try_from(self.rows.len()).unwrap_or(u16::MAX).max(1);
        limits.clamp(Size {
            width: wide,
            height: n.min(self.most),
        })
    }
}

impl From<Choices> for Element {
    fn from(choices: Choices) -> Self {
        i3tui_kernel::leaf(choices)
    }
}

mod imp {
    use std::rc::Rc;

    use i3tui_kernel::{
        Callback, Component, Cx, Element, Handled, KeyCode, KeyEvent, MouseEvent, MouseKind, Stack,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_text::Editor;
    use i3tui_theme::Role;

    use super::{Choice, Choices, FIELD, LIST, Props, find, listed_above, onward, row_hit};
    use crate::base::{Cap, Column, Shared, Skin, Strip, bold, fire, use_follow};
    use crate::field::{Dress, TextLine, dress, is_ctrl, is_plain, press, use_field};
    use crate::layer::{Anchor, Floating, Place, Want, Z, panel, use_layer};

    pub(super) struct Select;

    /// A select stops here from `Md`, so a wide screen doesn't stretch it.
    const MAX: u16 = 40;

    impl Component for Select {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Select::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let layer = use_layer(cx);
            let n = p.options.len();
            let chosen = crate::base::use_follow_remote(cx, &p.selected, crate::base::remote_index);
            let picks = use_follow(cx, &p.chosen);
            // Picks past the end of fewer options go with them, so none
            // comes back if the options grow again.
            if picks.get().iter().any(|i| *i >= n) {
                picks.set(picks.get().into_iter().filter(|i| *i < n).collect());
            }
            let open = cx.use_state(|| false);
            let cursor = cx.use_state(|| 0usize);
            let query = cx.use_ref(|| Editor::line(""));
            let tick = cx.use_state(|| 0u64);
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
            let at = chosen.get().min(n.saturating_sub(1));
            let value = if p.multi {
                format!("{:?}", picks.get())
            } else {
                at.to_string()
            };
            let field = use_field(cx, p.label.as_deref(), &value, None);
            if open.get() && !field.focused {
                open.set(false);
            }
            let is_open = open.get();
            let (typed, typed_at) = {
                let q = query.borrow();
                (q.text(), q.cursor().1)
            };
            let matches: Vec<(usize, Vec<usize>)> = {
                let mut found: Vec<(u8, usize, Vec<usize>)> = p
                    .options
                    .iter()
                    .enumerate()
                    .filter_map(|(i, o)| find(p.matcher, &typed, o).map(|(r, hits)| (r, i, hits)))
                    .collect();
                found.sort_by_key(|(r, i, _)| (*r, *i));
                found.into_iter().map(|(_, i, hits)| (i, hits)).collect()
            };
            let on = cursor.get().min(matches.len().saturating_sub(1));
            let picked = picks.get();
            let count = if p.multi {
                format!("{} chosen", picked.len())
            } else {
                format!("{} / {n}", matches.len())
            };
            let closed_text = if p.multi {
                picked
                    .iter()
                    .filter_map(|i| p.options.get(*i).cloned())
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                p.options.get(at).cloned().unwrap_or_default()
            };
            let line = if is_open && p.search {
                TextLine {
                    text: typed.clone(),
                    cursor: typed_at,
                    placeholder: String::new(),
                    prefix: String::new(),
                    style: skin.text(),
                    muted: skin.muted(),
                    bar: skin.ink(skin.glow()),
                    right: count.clone(),
                    left,
                    keep_caret: None,
                }
            } else {
                TextLine {
                    text: String::new(),
                    cursor: 0,
                    placeholder: closed_text,
                    prefix: String::new(),
                    style: skin.text(),
                    muted: skin.text(),
                    bar: skin.ink(skin.glow()),
                    right: "▾".into(),
                    left,
                    keep_caret: None,
                }
            };
            let small = skin.bp < Breakpoint::Sm;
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
                line.into(),
            );

            let change = p.on_change.clone();
            let choose_cb = p.on_choose.clone();
            let options = Rc::new(p.options.clone());
            let multi = p.multi;
            let pick = {
                let query = query.clone();
                move |i: usize| {
                    if multi {
                        let mut now = picks.get();
                        if let Some(pos) = now.iter().position(|x| *x == i) {
                            now.remove(pos);
                        } else {
                            now.push(i);
                            now.sort_unstable();
                        }
                        picks.set(now.clone());
                        fire(choose_cb.as_ref(), now);
                    } else {
                        open.set(false);
                        query.borrow_mut().clear();
                        if i != chosen.get() {
                            chosen.set(i);
                        }
                        fire(change.as_ref(), i);
                    }
                }
            };

            let floats = if is_open {
                let rows: Vec<Choice> = matches
                    .iter()
                    .map(|(i, hits)| Choice {
                        text: options[*i].clone(),
                        hits: hits.clone(),
                        checked: multi.then(|| picked.contains(i)),
                        heading: false,
                        right: String::new(),
                        note: String::new(),
                    })
                    .collect();
                let list = Choices {
                    rows,
                    cursor: (!matches.is_empty()).then_some(on),
                    empty: "No option matches.".into(),
                    text: skin.text(),
                    hit: skin.ink(skin.role(Role::Indicator)).patch(bold()),
                    muted: skin.muted(),
                    chosen: skin.cursor(),
                    most: 8,
                    top: top.clone(),
                    above,
                };
                let by_row: Vec<usize> = matches.iter().map(|(i, _)| *i).collect();
                let on_pick = pick.clone();
                let list_el = Element::from(list)
                    .part(LIST)
                    .on_click(move |mouse: &MouseEvent| {
                        if mouse.kind != MouseKind::Down {
                            return Handled::No;
                        }
                        if let Some(i) = row_hit(mouse).and_then(|row| by_row.get(row)) {
                            on_pick(*i);
                        }
                        Handled::Yes
                    });
                let (content, place) = if small {
                    let head = Strip::new()
                        .fit(label.clone().unwrap_or_default(), skin.text().patch(bold()))
                        .into();
                    let search = Strip::new()
                        .fit(
                            if typed.is_empty() {
                                "_".into()
                            } else {
                                typed.clone()
                            },
                            skin.text(),
                        )
                        .seg(format!("   {count}"), skin.muted())
                        .into();
                    (
                        Column::of([head, search, list_el]),
                        Place {
                            anchor: Anchor::Center,
                            width: Want::Fill,
                            height: Want::Measure(u16::MAX),
                        },
                    )
                } else {
                    let rect = field_at;
                    (
                        list_el,
                        Place {
                            anchor: Anchor::Beside(rect, crate::layer::Placement::Below),
                            width: Want::Cells(rect.width.max(10)),
                            height: Want::Measure(10),
                        },
                    )
                };
                let mut floating = Floating::new(panel(&skin, skin.glow(), content), place);
                floating.backdrop = true;
                floating.dim = small;
                floating.on_backdrop = Some(Callback::new(move |()| open.set(false)));
                layer.show(Z::Panel, floating)
            } else {
                layer.hide()
            };

            let search = p.search;
            let searched = p.on_search.clone();
            let found = matches.len();
            let first_on = matches.iter().position(|(i, _)| *i == at).unwrap_or(0);
            let by_row: Vec<usize> = matches.iter().map(|(i, _)| *i).collect();
            let open_up = {
                let query = query.clone();
                move || {
                    query.borrow_mut().clear();
                    cursor.set(first_on);
                    open.set(true);
                }
            };
            let type_in = {
                let query = query.clone();
                move |key: &KeyEvent| -> bool {
                    let Some(pr) = press(key) else { return false };
                    let before = query.borrow().text();
                    let took = query.borrow_mut().press(pr);
                    let after = query.borrow().text();
                    if after != before {
                        cursor.set(0);
                        fire(searched.as_ref(), after);
                    }
                    if took {
                        tick.update(|t| *t = t.wrapping_add(1));
                    }
                    took || pr.typed().is_some()
                }
            };
            let on_paste = {
                let (open_up, query) = (open_up.clone(), query.clone());
                let searched = p.on_search.clone();
                move |pasted: &str| {
                    if !search {
                        return Handled::No;
                    }
                    if !open.get() {
                        open_up();
                    }
                    // A line copied whole brings its end, which finds nothing.
                    query
                        .borrow_mut()
                        .insert(pasted.trim_end_matches(['\r', '\n']));
                    cursor.set(0);
                    tick.update(|t| *t = t.wrapping_add(1));
                    fire(searched.as_ref(), query.borrow().text());
                    Handled::Yes
                }
            };
            let on_key = {
                let open_up = open_up.clone();
                move |key: &KeyEvent| {
                    if !open.get() {
                        if is_plain(key, KeyCode::Enter) || (is_plain(key, KeyCode::Char(' '))) {
                            open_up();
                            return Handled::Yes;
                        }
                        let letter = matches!(key.code, KeyCode::Char(c) if c != 'j' && c != 'k')
                            && !key.mods.contains(i3tui_kernel::Mods::CTRL)
                            && !key.mods.contains(i3tui_kernel::Mods::ALT);
                        if letter && search {
                            open_up();
                            cursor.set(0);
                            type_in(key);
                            return Handled::Yes;
                        }
                        return Handled::No;
                    }
                    // Open, no move leaves: the list would close.
                    let last = found.saturating_sub(1);
                    match key.code {
                        KeyCode::Esc => {
                            open.set(false);
                            query.borrow_mut().clear();
                            Handled::Yes
                        }
                        KeyCode::Tab | KeyCode::BackTab => {
                            open.set(false);
                            Handled::No
                        }
                        KeyCode::Down | KeyCode::Up if key.mods.is_empty() => {
                            let down = key.code == KeyCode::Down;
                            if onward(above, down) {
                                cursor.set((on + 1).min(last));
                            } else {
                                cursor.set(on.saturating_sub(1));
                            }
                            Handled::stay()
                        }
                        _ if is_ctrl(key, 'n') => {
                            cursor.set((on + 1).min(last));
                            Handled::stay()
                        }
                        _ if is_ctrl(key, 'p') => {
                            cursor.set(on.saturating_sub(1));
                            Handled::stay()
                        }
                        KeyCode::Enter if key.mods.is_empty() => {
                            if let Some(i) = by_row.get(on) {
                                pick(*i);
                            }
                            Handled::Yes
                        }
                        KeyCode::Char(' ') if multi || !search => {
                            if let Some(i) = by_row.get(on) {
                                pick(*i);
                            }
                            Handled::Yes
                        }
                        _ if !search => match key.code {
                            KeyCode::Char('j') => {
                                cursor.set((on + 1).min(last));
                                Handled::stay()
                            }
                            KeyCode::Char('k') => {
                                cursor.set(on.saturating_sub(1));
                                Handled::stay()
                            }
                            _ => Handled::No,
                        },
                        _ => {
                            if type_in(key) {
                                Handled::Yes
                            } else {
                                Handled::No
                            }
                        }
                    }
                }
            };
            let on_click = move |mouse: &MouseEvent| {
                if mouse.kind != MouseKind::Down {
                    return Handled::No;
                }
                if open.get() {
                    open.set(false);
                } else {
                    open_up();
                }
                Handled::Yes
            };
            let el = Element::from(Stack::new().child(boxed))
                .part(FIELD)
                .focusable(true)
                .typing(open.get() && p.search)
                .on_key(on_key)
                .on_paste(on_paste)
                .on_click(on_click);
            let cap = match p.width {
                Some(w) => Some(w),
                None if skin.bp >= Breakpoint::Md && !field.in_form => Some(MAX),
                None => None,
            };
            // As tall as the field, so the list opens right under it.
            let el = Cap::upto(cap, Column::of([el]));
            Element::from(Stack::new().child(el).child(floats))
        }
    }
}
