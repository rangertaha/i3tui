//! Inspector: any JSON or serde value as a tree you open, read and copy
//! from. See docs/components/inspector.md.

use std::rc::Rc;

use i3tui_fdc3::Channel;
use i3tui_kernel::{Callback, Element, KeyAction, element};
use serde_json::Value;

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::rows::on_channel;

/// A JSON value as a tree of keys and values, opened and closed, the
/// cursor's value or path copied.
#[derive(Clone)]
pub struct Inspector {
    props: Props,
    channel: Option<Channel>,
    common: Common,
}

#[derive(Clone)]
struct Props {
    value: Rc<Value>,
    title: Option<String>,
    open_depth: usize,
    border: Border,
    listen: bool,
    on_copy: Option<Callback<String>>,
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        // By pointer: comparing two big values would cost a walk of both.
        Rc::ptr_eq(&self.value, &other.value)
            && self.title == other.title
            && self.open_depth == other.open_depth
            && self.border == other.border
            && self.listen == other.listen
            && self.on_copy == other.on_copy
    }
}

impl Inspector {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("down", &["j", "Down"], "the line below"),
        KeyAction::new("up", &["k", "Up"], "the line above"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new("page-up", &["PageUp", "Ctrl-b"], "a page up"),
        KeyAction::new("first", &["Home", "g g"], "the first line"),
        KeyAction::new("last", &["G", "End"], "the last line"),
        KeyAction::new("centre", &["z z"], "scroll the row to the middle"),
        KeyAction::new("to-top", &["z t"], "scroll the row to the top"),
        KeyAction::new("to-bottom", &["z b"], "scroll the row to the bottom"),
        KeyAction::new("open", &["l", "Right", "Enter"], "open it, or step in"),
        KeyAction::new("close", &["h", "Left"], "close it, or go to its parent"),
        KeyAction::new(
            "fold",
            &["z", "z a", "z o", "z c", "z R", "z M"],
            "then a toggle, o open, c close, R open all, M close all",
        ),
        KeyAction::new("copy", &["y"], "copy the value"),
        KeyAction::new("copy-path", &["Y"], "copy its path"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("clear", &["Esc"], "clear the search"),
    ];

    /// `value`, its root and first level open.
    #[must_use]
    pub fn new(value: Value) -> Self {
        Self {
            props: Props {
                value: Rc::new(value),
                title: None,
                open_depth: 1,
                border: Border::Auto,
                listen: false,
                on_copy: None,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// Any serde value, as JSON.
    ///
    /// # Errors
    ///
    /// Why it can't be one, like a map whose keys aren't text.
    pub fn of<T: serde::Serialize>(value: &T) -> Result<Self, serde_json::Error> {
        Ok(Self::new(serde_json::to_value(value)?))
    }

    /// The root's name, and the name in the top line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// How many levels are open at first. 1 by default: the root's
    /// members show.
    #[must_use]
    pub fn open_depth(mut self, depth: usize) -> Self {
        self.props.open_depth = depth;
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Called with what `y` or `Y` copied. No clipboard reaches a
    /// component, so your app puts it there.
    #[must_use]
    pub fn on_copy(mut self, f: impl Fn(String) + 'static) -> Self {
        self.props.on_copy = Some(Callback::new(f));
        self
    }

    /// Shows the newest context that comes in on FDC3 channel `channel`.
    /// It only listens.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self.props.listen = true;
        self
    }

    common_options!();
}

impl From<Inspector> for Element {
    fn from(inspector: Inspector) -> Self {
        let el = element(imp::Inspector, inspector.props);
        inspector.common.apply(on_channel(el, inspector.channel))
    }
}

mod imp {
    use std::cell::RefCell;
    use std::collections::{HashMap, HashSet};
    use std::rc::Rc;

    use i3tui_content::inspect::{self, Shown, Step};
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, State,
        leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;
    use ratatui_core::layout::Rect;
    use serde_json::Value;

    use super::Props;
    use crate::base::{Shrink, Skin, fire, put, put_fit};
    use crate::plot::{Boxed, Painted, keys_line, use_channel};
    use crate::reading::{Clicks, Pending, Search, Typed, hit_style, motion, scrollbar, wheel};
    use crate::rows::{Order, Window};
    use i3tui_text::cells::{CellStr, width};

    pub(super) struct Inspector;

    /// A row as drawn: a line of the value, or a piece of an opened
    /// string under it.
    #[derive(Clone)]
    struct Row {
        line: usize,
        wrapped: Option<String>,
    }

    /// What an inspector keeps between frames.
    #[derive(Default)]
    struct Kept {
        /// The value shown: the code's, or the newest context heard.
        value: Rc<Value>,
        given: Option<Rc<Value>>,
        open: HashSet<Vec<Step>>,
        /// Long strings opened with `Enter`, read whole.
        unfolded: HashSet<Vec<Step>>,
        lines: Vec<Shown>,
        rows: Vec<Row>,
        keys: Vec<String>,
        places: HashMap<String, usize>,
        /// The width the rows were made for, and whether they're stale.
        made_for: u16,
        stale: bool,
        win: Window,
        pending: Pending,
        z: bool,
        search: Search,
        clicks: Clicks,
        drawn: Rect,
        top: usize,
    }

    struct Rows<'a> {
        keys: &'a [String],
        places: &'a HashMap<String, usize>,
    }

    impl Order for Rows<'_> {
        fn len(&self) -> usize {
            self.keys.len()
        }

        fn key(&self, place: usize) -> Option<&str> {
            self.keys.get(place).map(String::as_str)
        }

        fn place(&self, key: &str) -> Option<usize> {
            self.places.get(key).copied()
        }
    }

    fn key_of(path: &[Step]) -> String {
        format!("{path:?}")
    }

    /// The cells an opened string wraps in, its indent taken off.
    fn wrap_room(width: u16, depth: usize) -> u16 {
        let indent = u16::try_from(depth * 2 + 4).unwrap_or(u16::MAX);
        width.saturating_sub(indent + 1).max(8)
    }

    impl Kept {
        fn rebuild(&mut self, cells: u16) {
            if !self.stale && self.made_for == cells {
                return;
            }
            self.lines = inspect::lines(&self.value, &self.open);
            self.rows.clear();
            self.keys.clear();
            for (n, line) in self.lines.iter().enumerate() {
                self.rows.push(Row {
                    line: n,
                    wrapped: None,
                });
                self.keys.push(key_of(&line.path));
                if self.unfolded.contains(&line.path)
                    && let Some(Value::String(text)) = inspect::value_at(&self.value, &line.path)
                {
                    let quoted = format!("“{text}”");
                    for (i, piece) in CellStr::new(&quoted)
                        .wrap(wrap_room(cells, line.depth))
                        .map(String::from)
                        .enumerate()
                    {
                        self.rows.push(Row {
                            line: n,
                            wrapped: Some(piece),
                        });
                        self.keys.push(format!("{}#{i}", key_of(&line.path)));
                    }
                }
            }
            self.places = self
                .keys
                .iter()
                .enumerate()
                .map(|(at, key)| (key.clone(), at))
                .collect();
            self.made_for = cells;
            self.stale = false;
        }

        fn at(&self) -> usize {
            self.win
                .cursor()
                .and_then(|key| self.places.get(key).copied())
                .unwrap_or_else(|| self.win.at().min(self.rows.len().saturating_sub(1)))
        }

        fn go(&mut self, place: usize) {
            let Self {
                win, keys, places, ..
            } = self;
            win.go(&Rows { keys, places }, place);
        }

        fn line(&self) -> Option<&Shown> {
            self.rows
                .get(self.at())
                .and_then(|r| self.lines.get(r.line))
        }

        /// Opens every container above `path` and puts the cursor on it.
        fn reveal(&mut self, path: &[Step]) {
            for end in 0..path.len() {
                self.open.insert(path[..end].to_vec());
            }
            self.stale = true;
            let cells = self.made_for;
            self.rebuild(cells);
            if let Some(place) = self.places.get(&key_of(path)).copied() {
                self.go(place);
            }
        }

        /// A new value: what was open stays open where it still is.
        fn show(&mut self, value: Rc<Value>, depth: usize) {
            let first = self.lines.is_empty() && self.open.is_empty();
            self.value = value;
            if first {
                self.open = inspect::containers(&self.value, depth.saturating_sub(1))
                    .into_iter()
                    .collect();
            }
            self.stale = true;
        }
    }

    /// The type a value says in the type column.
    fn type_of(value: &Value) -> &'static str {
        match value {
            Value::Object(_) => "object",
            Value::Array(_) => "array",
            Value::String(_) => "string",
            Value::Number(_) => "number",
            Value::Bool(_) => "bool",
            Value::Null => "null",
        }
    }

    /// The size a value says in the size column.
    fn size_of(value: &Value) -> String {
        match value {
            Value::Object(m) => format!("{} keys", m.len()),
            Value::Array(a) => format!("{} items", a.len()),
            Value::String(s) => format!("{} chars", s.chars().count()), // not drawn: a count shown as a number
            _ => String::new(),
        }
    }

    /// The path as the bar shows it: the root's name, then each step
    /// after a dot.
    fn dotted(root: &str, path: &[Step]) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !root.is_empty() {
            parts.push(root.to_owned());
        }
        for step in path {
            parts.push(match step {
                Step::Key(k) => k.clone(),
                Step::Index(i) => i.to_string(),
            });
        }
        parts.join(".")
    }

    #[derive(Clone)]
    struct Ctl {
        kept: Rc<RefCell<Kept>>,
        bump: State<u64>,
        on_copy: Option<i3tui_kernel::Callback<String>>,
        page: usize,
    }

    impl Ctl {
        fn redraw(&self) {
            self.bump.set(self.bump.get().wrapping_add(1));
        }

        fn rebuilt(kept: &mut Kept) {
            kept.stale = true;
            let cells = kept.made_for;
            kept.rebuild(cells);
        }

        fn open(&self) {
            let mut kept = self.kept.borrow_mut();
            let Some(line) = kept.line().cloned() else {
                return;
            };
            match line.container {
                Some(false) => {
                    kept.open.insert(line.path.clone());
                }
                Some(true) => {
                    let at = kept.at();
                    kept.go(at + 1);
                    drop(kept);
                    self.redraw();
                    return;
                }
                None => {
                    if matches!(
                        inspect::value_at(&kept.value, &line.path),
                        Some(Value::String(_))
                    ) && !kept.unfolded.remove(&line.path)
                    {
                        kept.unfolded.insert(line.path.clone());
                    }
                }
            }
            Self::rebuilt(&mut kept);
            drop(kept);
            self.redraw();
        }

        fn close(&self) {
            let mut kept = self.kept.borrow_mut();
            let Some(line) = kept.line().cloned() else {
                return;
            };
            if line.container == Some(true) && !line.path.is_empty()
                || kept.unfolded.contains(&line.path)
            {
                kept.open.remove(&line.path);
                kept.unfolded.remove(&line.path);
                Self::rebuilt(&mut kept);
            } else if let Some((_, parent)) = line.path.split_last()
                && let Some(place) = kept.places.get(&key_of(parent)).copied()
            {
                kept.go(place);
            }
            drop(kept);
            self.redraw();
        }

        fn fold(&self, c: char) {
            let mut kept = self.kept.borrow_mut();
            let line = kept.line().cloned();
            match (c, line) {
                ('a', Some(l)) if l.container.is_some() => {
                    if !kept.open.remove(&l.path) {
                        kept.open.insert(l.path);
                    }
                }
                ('o', Some(l)) if l.container.is_some() => {
                    kept.open.insert(l.path);
                }
                ('c', Some(l)) => {
                    kept.open.remove(&l.path);
                }
                ('R', _) => {
                    let all = inspect::containers(&kept.value, usize::MAX);
                    kept.open.extend(all);
                }
                ('M', l) => {
                    kept.open.retain(Vec::is_empty);
                    let top = l.and_then(|l| l.path.first().cloned());
                    Self::rebuilt(&mut kept);
                    if let Some(top) = top
                        && let Some(place) = kept.places.get(&key_of(&[top])).copied()
                    {
                        kept.go(place);
                    }
                }
                _ => return,
            }
            Self::rebuilt(&mut kept);
            drop(kept);
            self.redraw();
        }

        fn copy(&self, path: bool) {
            let text = {
                let kept = self.kept.borrow();
                let Some(line) = kept.line() else {
                    return;
                };
                if path {
                    // The root has no path, so nothing is copied.
                    if line.path.is_empty() {
                        return;
                    }
                    inspect::path_text(&line.path)
                } else {
                    match inspect::value_at(&kept.value, &line.path) {
                        Some(v @ (Value::Object(_) | Value::Array(_))) => {
                            serde_json::to_string_pretty(v).unwrap_or_default()
                        }
                        Some(v) => v.to_string(),
                        None => return,
                    }
                }
            };
            fire(self.on_copy.as_ref(), text);
        }

        fn find(&self, forward: bool, from_here: bool) {
            let mut kept = self.kept.borrow_mut();
            let query = kept.search.query().to_lowercase();
            if query.is_empty() {
                return;
            }
            let every = inspect::every(&kept.value);
            let here = kept.line().map(|l| l.path.clone()).unwrap_or_default();
            let at = every.iter().position(|(p, _)| *p == here).unwrap_or(0);
            let n = every.len();
            let found = (0..n)
                .map(|step| {
                    if forward {
                        (at + step + usize::from(!from_here)) % n
                    } else {
                        (at + n - 1 - step % n) % n
                    }
                })
                .find(|i| every[*i].1.to_lowercase().contains(&query));
            if let Some(i) = found {
                let path = every[i].0.clone();
                kept.reveal(&path);
            }
            drop(kept);
            self.redraw();
        }

        /// `z z`, `z t` and `z b`.
        fn scroll_row(&self, c: char) {
            {
                let mut kept = self.kept.borrow_mut();
                let Kept {
                    win, keys, places, ..
                } = &mut *kept;
                win.scroll_row(&Rows { keys, places }, c);
            }
            self.redraw();
        }

        fn key(&self, key: &KeyEvent) -> Handled {
            if self.kept.borrow().search.typing {
                let typed = self.kept.borrow_mut().search.key(key);
                match typed {
                    Typed::Changed => {
                        // Drawn even when the line is left empty and nothing's found.
                        self.find(true, true);
                        self.redraw();
                    }
                    Typed::Done | Typed::Cancelled => self.redraw(),
                    Typed::Ignored => return self.moves(key),
                }
                return Handled::Yes;
            }
            if self.kept.borrow().z {
                self.kept.borrow_mut().z = false;
                let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
                match key.code {
                    KeyCode::Char(c @ ('a' | 'o' | 'c' | 'R' | 'M')) if plain => {
                        self.fold(c);
                        return Handled::stay();
                    }
                    KeyCode::Char(c @ ('z' | 't' | 'b')) if plain => {
                        self.scroll_row(c);
                        return Handled::stay();
                    }
                    _ => {}
                }
            }
            let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
            let searching = !self.kept.borrow().search.query().is_empty();
            match key.code {
                KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter if plain => {
                    self.open();
                    return Handled::stay();
                }
                KeyCode::Char('h') | KeyCode::Left if plain => {
                    self.close();
                    return Handled::stay();
                }
                KeyCode::Char('z') if plain => self.kept.borrow_mut().z = true,
                KeyCode::Char('y') if key.mods.is_empty() => self.copy(false),
                KeyCode::Char('Y') if plain => self.copy(true),
                KeyCode::Char('/') if plain => {
                    self.kept.borrow_mut().search.start();
                    self.redraw();
                }
                KeyCode::Char('n') if plain && searching => self.find(true, false),
                KeyCode::Char('N') if plain && searching => self.find(false, false),
                KeyCode::Esc if searching => {
                    self.kept.borrow_mut().search.clear();
                    self.redraw();
                }
                _ => return self.moves(key),
            }
            Handled::Yes
        }

        fn moves(&self, key: &KeyEvent) -> Handled {
            let mut kept = self.kept.borrow_mut();
            let (at, len) = (kept.at(), kept.rows.len());
            let Some(to) = motion(key, &mut kept.pending, at, len, self.page) else {
                return Handled::No;
            };
            kept.go(to);
            drop(kept);
            self.redraw();
            Handled::Yes
        }

        fn mouse(&self, mouse: &MouseEvent) -> Handled {
            if let Some(by) = wheel(mouse) {
                let mut kept = self.kept.borrow_mut();
                let at = kept.at();
                kept.go(at.saturating_add_signed(by));
                drop(kept);
                self.redraw();
                return Handled::Yes;
            }
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let double = {
                let mut kept = self.kept.borrow_mut();
                let drawn = kept.drawn;
                let y = mouse.y.saturating_sub(mouse.area.y);
                if y < drawn.y || y >= drawn.bottom() {
                    return Handled::No;
                }
                let place = kept.top + usize::from(y - drawn.y);
                if place >= kept.rows.len() {
                    return Handled::No;
                }
                kept.go(place);
                kept.clicks.double(mouse.x, mouse.y)
            };
            if double {
                self.open();
            } else {
                self.redraw();
            }
            Handled::Yes
        }
    }

    impl Component for Inspector {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Inspector::KEYS;

        #[allow(clippy::too_many_lines, clippy::many_single_char_names)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
            let bump = cx.use_state(|| 0u64);
            let _ = bump.get();
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::default())))
                .borrow()
                .clone();
            let (_, heard) = use_channel(cx);

            let mut k = kept.borrow_mut();
            if k.given.as_ref().is_none_or(|g| !Rc::ptr_eq(g, &p.value)) {
                k.given = Some(Rc::clone(&p.value));
                k.show(Rc::clone(&p.value), p.open_depth);
            }
            if p.listen
                && let Some(heard) = heard
            {
                k.show(Rc::new(heard.into_json()), p.open_depth);
            }

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let md = skin.bp >= Breakpoint::Md;
            let lg = skin.bp >= Breakpoint::Lg;
            let searching = k.search.typing || !k.search.query().is_empty();
            let bar = u16::from(md || searching);
            // The bar sits a row below the last line.
            let rows_h = if bar > 0 {
                inner.height.saturating_sub(2)
            } else {
                inner.height
            };
            k.rebuild(inner.width);
            let total = k.rows.len();
            let scroll = total > usize::from(rows_h);
            let row_w = inner.width.saturating_sub(u16::from(scroll));
            let view = {
                let Kept {
                    win, keys, places, ..
                } = &mut *k;
                win.settle(&Rows { keys, places }, usize::from(rows_h), 0)
            };
            let top = usize::try_from(view.top.max(0)).unwrap_or(0);
            k.top = top;
            k.drawn = Rect::new(inner.x, inner.y, row_w, rows_h);

            let guide = skin.ink(skin.role(Role::Unfocused));
            let muted = skin.muted();
            let hit = hit_style(&skin);
            let query = k.search.query().to_lowercase();
            let root = p.title.clone().unwrap_or_default();
            // The type and size columns, from the right.
            let size_w: u16 = if lg { 14 } else { 0 };
            let type_w: u16 = if md { 10 } else { 0 };
            let text_end = row_w.saturating_sub(type_w + size_w);
            for (n, y) in (top..total).zip(inner.y..inner.y + rows_h) {
                let row = k.rows[n].clone();
                let line = &k.lines[row.line];
                let value = inspect::value_at(&k.value, &line.path);
                let cursor = n == view.cursor;
                let rect = Rect::new(inner.x, y, row_w, 1);
                if cursor && focused {
                    buf.set_style(rect, skin.cursor());
                }
                let mut x = inner.x + 1;
                for _ in 0..line.depth {
                    x += put(buf, rect, x, y, "│ ", 2, guide);
                }
                if let Some(piece) = &row.wrapped {
                    x += put(buf, rect, x, y, "  ", 2, guide);
                    put(
                        buf,
                        rect,
                        x,
                        y,
                        piece,
                        text_end.saturating_sub(x - inner.x),
                        skin.ink(skin.role(Role::Ok)),
                    );
                    continue;
                }
                if cursor {
                    let mark = if skin.look.plain { ">" } else { "▌" };
                    put(buf, rect, inner.x, y, mark, 1, skin.ink(skin.glow()));
                }
                let name = if line.path.is_empty() {
                    root.clone()
                } else {
                    line.name.clone()
                };
                let name_style = if !query.is_empty() && name.to_lowercase().contains(&query) {
                    hit
                } else {
                    skin.text()
                };
                let left = |x: u16| (inner.x + text_end).saturating_sub(x);
                match (line.container, value) {
                    (Some(open), Some(v)) => {
                        x += put(buf, rect, x, y, if open { "▾ " } else { "▸ " }, 2, muted);
                        let brace = if v.is_array() { "[] " } else { "{} " };
                        x += put(buf, rect, x, y, brace, 3, muted);
                        x += put_fit(buf, rect, (x, y), &name, left(x), Shrink::End, name_style);
                        if let Value::Array(items) = v {
                            let count = format!(" ({})", items.len());
                            put(buf, rect, x, y, &count, left(x), muted);
                        }
                    }
                    (_, Some(v)) => {
                        x += put(buf, rect, x, y, "  ", 2, muted);
                        x += put_fit(buf, rect, (x, y), &name, left(x), Shrink::End, name_style);
                        x += put(buf, rect, x, y, ": ", left(x), muted);
                        let style = match v {
                            Value::String(_) => skin.ink(skin.role(Role::Ok)),
                            Value::Number(_) | Value::Bool(_) => skin.ink(skin.role(Role::Info)),
                            _ => muted,
                        };
                        let unfolded = k.unfolded.contains(&line.path);
                        let text = if unfolded {
                            "opened".to_owned()
                        } else {
                            inspect::scalar_text(v)
                        };
                        let style = if !query.is_empty() && text.to_lowercase().contains(&query) {
                            hit
                        } else if unfolded {
                            muted
                        } else {
                            style
                        };
                        let r = left(x).saturating_sub(1);
                        if v.is_string() && !unfolded && width(&text).get() > r && r > 3 {
                            // Cut inside its quotes, so it still reads as a string.
                            let inside = i3tui_text::cells::CellStr::new(&text).cut(r - 2).as_str();
                            let shown = format!("{inside}…\"");
                            put(buf, rect, x, y, &shown, r, style);
                        } else {
                            put_fit(buf, rect, (x, y), &text, r, Shrink::End, style);
                        }
                    }
                    _ => {}
                }
                if let Some(v) = value {
                    if md {
                        let tx = inner.x + text_end + 1;
                        put(buf, rect, tx, y, type_of(v), type_w, muted);
                    }
                    if lg {
                        let sx = inner.x + text_end + type_w + 1;
                        put(buf, rect, sx, y, &size_of(v), size_w, muted);
                    }
                }
            }
            if scroll {
                scrollbar(
                    buf,
                    Rect::new(inner.x, inner.y, inner.width, rows_h),
                    (total, top),
                    &skin,
                );
            }
            if bar > 0 && inner.height > 1 {
                let y = inner.bottom() - 1;
                if searching {
                    k.search.draw(buf, inner, (inner.x + 1, y), "/ ", &skin);
                } else if let Some(line) = k.line() {
                    let text = dotted(&root, &line.path);
                    let keys = "hjkl ⏎ y Y z Z";
                    let kx = inner.right().saturating_sub(width(keys).get() + 3);
                    put_fit(
                        buf,
                        inner,
                        (inner.x + 1, y),
                        &text,
                        kx.saturating_sub(inner.x + 2),
                        Shrink::End,
                        muted,
                    );
                    keys_line(buf, inner, (kx, y), keys, &skin);
                }
            }
            let typing = k.search.typing;
            drop(k);
            let ctl = Ctl {
                kept,
                bump,
                on_copy: p.on_copy.clone(),
                page: usize::from(rows_h),
            };
            let keys = ctl.clone();
            leaf(painted)
                .focusable(true)
                .typing(typing)
                .on_key(move |key: &KeyEvent| keys.key(key))
                .on_mouse(move |mouse: &MouseEvent| ctl.mouse(mouse))
        }
    }
}
