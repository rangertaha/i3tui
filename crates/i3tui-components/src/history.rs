//! History: what was typed, run, pasted or done, found again. See
//! docs/components/history.md.

use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use i3tui_kernel::{Callback, Element, KeyAction, State, element};
use i3tui_text::bounded::ByteBudget;
use serde::{Deserialize, Serialize};

use crate::base::{Common, common_options};

/// What kind of thing an entry is. Each kind gets a tab.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// A command that was run, or typed to run.
    Command,
    /// A line typed at a prompt.
    Line,
    /// Something pasted.
    Paste,
    /// A snippet kept to use again.
    Snippet,
    /// Something your app did.
    Action,
    /// Something searched for.
    Search,
    /// A page visited.
    Page,
    /// A kind of your own, by name.
    Other(String),
}

impl Kind {
    /// Its word after an entry: `cmd`, `line`, `paste`.
    #[must_use]
    pub fn word(&self) -> &str {
        match self {
            Self::Command => "cmd",
            Self::Line => "line",
            Self::Paste => "paste",
            Self::Snippet => "snippet",
            Self::Action => "action",
            Self::Search => "search",
            Self::Page => "page",
            Self::Other(name) => name,
        }
    }

    /// Its tab: `COMMANDS`, `LINES`.
    #[must_use]
    pub fn tab(&self) -> String {
        let plural = match self {
            Self::Command => "commands",
            Self::Line => "lines",
            Self::Paste => "pastes",
            Self::Snippet => "snippets",
            Self::Action => "actions",
            Self::Search => "searches",
            Self::Page => "pages",
            Self::Other(name) => name,
        };
        plural.to_uppercase()
    }
}

/// Seconds since 1970, by the system clock.
fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// One thing kept: what it was, when and where, and how it ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// What kind of thing it is.
    pub kind: Kind,
    /// What was typed, run or pasted.
    pub text: String,
    /// When, in seconds since 1970.
    pub at: i64,
    /// Where it came from, like `pane 1`.
    pub place: Option<String>,
    /// Whether it ran. None for what doesn't run.
    pub ran: Option<bool>,
    /// How a command ended, when it ran.
    pub exit: Option<i32>,
    /// How many times it was kept, the same text once.
    pub uses: u32,
    #[serde(skip)]
    private: bool,
}

impl Entry {
    /// `text` of `kind`, now.
    #[must_use]
    pub fn new(kind: Kind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            at: now_secs(),
            place: None,
            ran: None,
            exit: None,
            uses: 1,
            private: false,
        }
    }

    /// When it was, in seconds since 1970.
    #[must_use]
    pub fn at(mut self, secs: i64) -> Self {
        self.at = secs;
        self
    }

    /// Where it came from, like `pane 1`.
    #[must_use]
    pub fn place(mut self, place: impl Into<String>) -> Self {
        self.place = Some(place.into());
        self
    }

    /// Whether it ran.
    #[must_use]
    pub fn ran(mut self, ran: bool) -> Self {
        self.ran = Some(ran);
        self
    }

    /// How a command ended: it ran, with this exit code.
    #[must_use]
    pub fn exit(mut self, code: i32) -> Self {
        self.ran = Some(true);
        self.exit = Some(code);
        self
    }

    /// Never kept: a [`History`] drops it.
    #[must_use]
    pub fn private(mut self) -> Self {
        self.private = true;
        self
    }
}

/// How a picked entry goes back to where it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum How {
    /// Pasted where you type, not run: `Enter`.
    Paste,
    /// Run: `Ctrl+o`, for commands.
    Run,
    /// Put in a search or command line: `Enter` on what isn't typed in
    /// a terminal.
    Insert,
}

/// An entry was handed back, with `Enter`, `Ctrl+o` or a double click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryPicked {
    /// The entry.
    pub entry: Entry,
    /// What to do with it.
    pub how: How,
}

/// An entry was forgotten with `Delete`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryForgot {
    /// The entry forgotten.
    pub entry: Option<Entry>,
    /// The kind forgotten, when it was a whole kind.
    pub kind: Option<Kind>,
}

/// The store, equal to any other: the entries it held are what's
/// compared.
#[derive(Clone, Copy)]
pub(crate) struct Store(pub(crate) State<Vec<Entry>>);

impl PartialEq for Store {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// What was typed, run, pasted or done, newest first, opened as a
/// finder: results over a search line, a preview beside them, and a tab
/// for each kind.
#[derive(Clone)]
pub struct History {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    pub(crate) store: Store,
    /// At most the limit and [`HISTORY_BYTES`], as `keep` holds them.
    pub(crate) entries: Rc<Vec<Entry>>,
    /// The tabs: as many as the code names.
    pub(crate) kinds: Option<Vec<Kind>>,
    pub(crate) limit: usize,
    pub(crate) keep_for: Option<Duration>,
    pub(crate) preview: bool,
    pub(crate) dedupe: bool,
    pub(crate) now: Option<i64>,
    pub(crate) on_close: Option<Callback<()>>,
}

impl History {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("older", &["Up", "Ctrl-p"], "the entry above, older"),
        KeyAction::new("newer", &["Down", "Ctrl-n"], "the entry below, newer"),
        KeyAction::new("pick", &["Enter"], "hand the entry back"),
        KeyAction::new("run", &["Ctrl-o", "Ctrl-Enter"], "run the command"),
        KeyAction::new("forget", &["Delete"], "forget the entry"),
        KeyAction::new("close", &["Esc"], "close it"),
    ];

    /// The entries kept in `store`, newest first. Use a persisted one,
    /// `cx.use_persisted("input-history", Vec::new)`, to keep them.
    #[must_use]
    pub fn of(store: &State<Vec<Entry>>) -> Self {
        Self {
            props: Props {
                store: Store(*store),
                entries: Rc::new(store.get()),
                kinds: None,
                limit: 10_000,
                keep_for: None,
                preview: true,
                dedupe: true,
                now: None,
                on_close: None,
            },
            common: Common::default(),
        }
    }

    /// The tabs, in order. The kinds found by default.
    #[must_use]
    pub fn kinds(mut self, kinds: impl IntoIterator<Item = Kind>) -> Self {
        self.props.kinds = Some(kinds.into_iter().collect());
        self
    }

    /// Entries kept. The oldest go first. 10,000 by default.
    #[must_use]
    pub fn limit(mut self, n: usize) -> Self {
        self.props.limit = n.max(1);
        self
    }

    /// Entries older than this go. Kept for ever by default.
    #[must_use]
    pub fn keep_for(mut self, age: Duration) -> Self {
        self.props.keep_for = Some(age);
        self
    }

    /// The preview beside the results. On by default.
    #[must_use]
    pub fn preview(mut self, preview: bool) -> Self {
        self.props.preview = preview;
        self
    }

    /// The same text kept once, at its newest. On by default.
    #[must_use]
    pub fn dedupe(mut self, dedupe: bool) -> Self {
        self.props.dedupe = dedupe;
        self
    }

    /// The time ages are told from, in seconds since 1970, in place of
    /// the clock's, for a replay.
    #[must_use]
    pub fn now_at(mut self, secs: i64) -> Self {
        self.props.now = Some(secs);
        self
    }

    /// Called on `Esc`, which closes it with nothing changed.
    #[must_use]
    pub fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.props.on_close = Some(Callback::new(move |()| f()));
        self
    }

    /// Keeps `entry`, unless it's private or starts with a space, the way
    /// shells' `ignorespace` works. The same text is kept once, at its
    /// newest, and past the limit or the age the oldest go.
    pub fn push(&self, entry: Entry) {
        let p = &self.props;
        if entry.private || entry.text.starts_with(' ') || entry.text.is_empty() {
            return;
        }
        let (limit, keep_for, dedupe) = (p.limit, p.keep_for, p.dedupe);
        let now = p.now.unwrap_or_else(now_secs);
        p.store
            .0
            .update(|entries| keep(entries, entry, limit, keep_for, dedupe, now));
    }

    common_options!();
}

/// `entry` put first in `entries`, kept to the rules.
fn keep(
    entries: &mut Vec<Entry>,
    mut entry: Entry,
    limit: usize,
    keep_for: Option<Duration>,
    dedupe: bool,
    now: i64,
) {
    if dedupe && let Some(at) = entries.iter().position(|e| e.text == entry.text) {
        let old = entries.remove(at);
        entry.uses = old.uses.saturating_add(1);
    }
    entries.insert(0, entry);
    if let Some(age) = keep_for {
        let oldest = now.saturating_sub(i64::try_from(age.as_secs()).unwrap_or(i64::MAX));
        entries.retain(|e| e.at >= oldest);
    }
    // In the limit and in [`HISTORY_BYTES`], the newest always kept.
    let mut budget = ByteBudget::new(HISTORY_BYTES);
    // Bytes: a budget of memory.
    #[allow(clippy::disallowed_methods)]
    let fit = entries
        .iter()
        .take(limit)
        .position(|e| budget.try_charge(e.text.len()).is_err())
        .unwrap_or(limit)
        .max(1);
    entries.truncate(fit);
}

/// The most bytes of text a history keeps, whatever its limit. Past it
/// the oldest go.
pub const HISTORY_BYTES: usize = 16 << 20;

impl From<History> for Element {
    fn from(history: History) -> Self {
        history.common.apply(element(imp::History, history.props))
    }
}

/// How long ago `secs` was, short: `8 s`, `2 min`, `1 h`, `yesterday`.
pub(crate) fn age(secs: i64) -> String {
    let secs = secs.max(0);
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min", secs / 60),
        3600..86_400 => format!("{} h", secs / 3600),
        86_400..172_800 => "yesterday".to_owned(),
        172_800..604_800 => format!("{} days", secs / 86_400),
        _ => format!("{} weeks", secs / 604_800),
    }
}

mod imp {
    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, State,
        leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::Role;
    use ratatui_core::layout::Rect;

    use super::{Entry, HistoryForgot, HistoryPicked, How, Kind, Props, age, now_secs};
    use crate::base::{Outline, Shrink, Skin, TabTo, bold, fire, put, put_fit};
    use crate::plot::Painted;
    use crate::reading::{Clicks, Search, Typed, hit_style};
    use crate::select::{Matcher, find};
    use i3tui_text::cells::{CellStr, width};

    pub(super) struct History;

    /// What a history keeps between frames.
    #[derive(Default)]
    struct Kept {
        search: Search,
        /// The tab shown: 0 for all, else a kind's place plus one.
        tab: usize,
        /// The entries shown, best first: each its place in the store
        /// and the characters the search matched.
        /// At most the store's entries.
        found: Vec<(usize, Vec<usize>)>,
        /// What `found` was made for: the query, the tab and the store.
        made_for: Option<(String, usize, usize)>,
        cursor: usize,
        top: crate::reading::Scroll,
        clicks: Clicks,
        /// Where the last frame drew the results and the tabs.
        results: Rect,
        /// One per tab.
        tabs: Vec<(Rect, usize)>,
    }

    /// The tabs: the kinds given, else those found in order.
    fn kinds_of(p: &Props) -> Vec<Kind> {
        p.kinds.clone().unwrap_or_else(|| {
            let mut kinds: Vec<Kind> = Vec::new();
            for e in p.entries.iter() {
                if !kinds.contains(&e.kind) {
                    kinds.push(e.kind.clone());
                }
            }
            kinds
        })
    }

    impl Kept {
        /// The entries that match, best first: a match at the start, then
        /// at a word, then anywhere, and the often used and the recent
        /// ahead of the rest.
        fn refind(&mut self, p: &Props, kinds: &[Kind]) {
            let query = self.search.query();
            let id = Rc::as_ptr(&p.entries) as usize;
            let key = (query.clone(), self.tab, id);
            if self.made_for.as_ref() == Some(&key) {
                return;
            }
            let kind = self.tab.checked_sub(1).and_then(|k| kinds.get(k));
            let mut found: Vec<(u8, u32, usize, Vec<usize>)> = p
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| kind.is_none_or(|k| e.kind == *k))
                .filter_map(|(at, e)| {
                    let (rank, hits) = find(Matcher::Fuzzy, &query, &e.text)?;
                    Some((rank, e.uses, at, hits))
                })
                .collect();
            found.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
            self.found = found
                .into_iter()
                .map(|(_, _, at, hits)| (at, hits))
                .collect();
            self.made_for = Some(key);
            self.cursor = self.cursor.min(self.found.len().saturating_sub(1));
        }

        fn entry<'a>(&self, p: &'a Props) -> Option<&'a Entry> {
            self.found
                .get(self.cursor)
                .and_then(|(at, _)| p.entries.get(*at))
        }
    }

    /// What `Enter` does with an entry, as the preview says it.
    fn enter_does(entry: &Entry) -> (&'static str, How) {
        match entry.kind {
            Kind::Command | Kind::Line | Kind::Paste | Kind::Snippet => {
                ("paste it in the terminal", How::Paste)
            }
            _ => ("put it back where you type", How::Insert),
        }
    }

    #[derive(Clone)]
    struct Ctl {
        kept: Rc<RefCell<Kept>>,
        props: Props,
        /// The tabs: as many as the code names.
        kinds: Rc<Vec<Kind>>,
        bump: State<u64>,
        emit: i3tui_kernel::Emitter,
    }

    impl Ctl {
        fn redraw(&self) {
            self.bump.set(self.bump.get().wrapping_add(1));
        }

        fn hand_back(&self, run: bool) {
            let entry = self.kept.borrow().entry(&self.props).cloned();
            let Some(entry) = entry else { return };
            let how = if run {
                if entry.kind != Kind::Command {
                    return;
                }
                How::Run
            } else {
                enter_does(&entry).1
            };
            self.emit.emit(HistoryPicked { entry, how });
        }

        fn forget(&self) {
            let entry = self.kept.borrow().entry(&self.props).cloned();
            let Some(entry) = entry else { return };
            let gone = entry.clone();
            self.props.store.0.update(|entries| {
                if let Some(at) = entries.iter().position(|e| *e == gone) {
                    entries.remove(at);
                }
            });
            self.emit.emit(HistoryForgot {
                entry: Some(entry),
                kind: None,
            });
        }

        fn tab(&self, forward: bool) -> Handled {
            let n = self.kinds.len() + 1;
            let mut kept = self.kept.borrow_mut();
            let (tab, out) = match TabTo::from(kept.tab, n, forward) {
                TabTo::Stop(tab) => (tab, false),
                TabTo::Out(tab) => (tab, true),
            };
            kept.tab = tab;
            kept.cursor = 0;
            drop(kept);
            self.redraw();
            if out { Handled::No } else { Handled::Yes }
        }

        fn step(&self, older: bool) {
            let mut kept = self.kept.borrow_mut();
            let last = kept.found.len().saturating_sub(1);
            kept.cursor = if older {
                (kept.cursor + 1).min(last)
            } else {
                kept.cursor.saturating_sub(1)
            };
            drop(kept);
            self.redraw();
        }

        fn key(&self, key: &KeyEvent) -> Handled {
            let ctrl = key.mods == Mods::CTRL;
            match key.code {
                KeyCode::Up => self.step(true),
                KeyCode::Down => self.step(false),
                KeyCode::Char('p') if ctrl => self.step(true),
                KeyCode::Char('n') if ctrl => self.step(false),
                KeyCode::Tab => return self.tab(true),
                KeyCode::BackTab => return self.tab(false),
                KeyCode::Enter if key.mods.is_empty() => self.hand_back(false),
                KeyCode::Enter | KeyCode::Char('o') if ctrl => self.hand_back(true),
                KeyCode::Delete if key.mods.is_empty() => self.forget(),
                KeyCode::Esc => fire(self.props.on_close.as_ref(), ()),
                _ => {
                    let mut kept = self.kept.borrow_mut();
                    let was = kept.search.typing;
                    kept.search.typing = true;
                    if kept.search.key(key) != Typed::Changed {
                        // Not taken, so nothing changes and nothing's drawn.
                        kept.search.typing = was;
                        return Handled::No;
                    }
                    kept.cursor = 0;
                    drop(kept);
                    self.redraw();
                }
            }
            Handled::Yes
        }

        fn mouse(&self, mouse: &MouseEvent) -> Handled {
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let (x, y) = (
                mouse.x.saturating_sub(mouse.area.x),
                mouse.y.saturating_sub(mouse.area.y),
            );
            let mut kept = self.kept.borrow_mut();
            let at = ratatui_core::layout::Position::new(x, y);
            if let Some((_, tab)) = kept.tabs.iter().find(|(r, _)| r.contains(at)) {
                kept.tab = *tab;
                kept.cursor = 0;
                drop(kept);
                self.redraw();
                return Handled::Yes;
            }
            let results = kept.results;
            if !results.contains(at) {
                return Handled::No;
            }
            // The best is at the bottom, next to the search line.
            let from_bottom = usize::from(results.bottom() - 1 - y);
            let place = kept.top.top() + from_bottom;
            if place >= kept.found.len() {
                return Handled::No;
            }
            kept.cursor = place;
            let double = kept.clicks.double(mouse.x, mouse.y);
            drop(kept);
            if double {
                self.hand_back(false);
            }
            self.redraw();
            Handled::Yes
        }
    }

    impl Component for History {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::History::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let bump = cx.use_state(|| 0u64);
            let _ = bump.get();
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::default())))
                .borrow()
                .clone();
            let kinds = Rc::new(kinds_of(p));
            let now = p.now.unwrap_or_else(now_secs);

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let mut k = kept.borrow_mut();
            k.refind(p, &kinds);
            let md = skin.bp >= Breakpoint::Md && p.preview;
            let sm = skin.bp >= Breakpoint::Sm;
            let edge = skin.ink(skin.glow());
            let lines = Outline::new(&skin, ["┌", "┐", "└", "┘", "─", "│"], edge);
            let head = skin.ink(skin.glow()).patch(bold());
            // The tabs at the bottom, the panels over them.
            let body = Rect::new(0, 0, whole.width, whole.height.saturating_sub(2));
            let left_w = if md { body.width * 11 / 20 } else { body.width };
            let results = Rect::new(0, 0, left_w, body.height);
            lines.draw(&mut i3tui_kernel::Canvas::over(buf, results));
            put(buf, results, 2, 0, " RESULTS ", 9, head);
            let inside = Rect::new(
                results.x + 1,
                results.y + 1,
                results.width.saturating_sub(2),
                results.height.saturating_sub(2),
            );
            // The search line at the bottom of the results, and below `Md`
            // the entry's first line under it.
            let extra = u16::from(!md && p.preview);
            let search_y = inside.bottom().saturating_sub(1 + extra);
            let list_h = search_y.saturating_sub(inside.y + 1);
            let rows = usize::from(list_h);
            let (cursor, found) = (k.cursor, k.found.len());
            let top = k.top.view(cursor, rows, found);
            k.results = Rect::new(inside.x, inside.y, inside.width, list_h);
            let hit = hit_style(&skin);
            let muted = skin.muted();
            for (i, y) in (top..k.found.len()).zip((inside.y..inside.y + list_h).rev()) {
                let (at, hits) = &k.found[i];
                let Some(e) = p.entries.get(*at) else {
                    continue;
                };
                let cursor = i == k.cursor;
                let row = Rect::new(inside.x, y, inside.width, 1);
                if cursor {
                    buf.set_style(row, skin.cursor());
                    let mark = if skin.look.plain { ">" } else { "▌" };
                    put(buf, row, inside.x, y, mark, 1, skin.ink(skin.glow()));
                }
                let when = age(now - e.at);
                let tail_w: u16 = if sm { 9 + 1 + 9 } else { 10 };
                let text_w = inside.width.saturating_sub(tail_w + 2 + 5);
                let x = inside.x + 1;
                let style = if cursor { skin.cursor() } else { skin.text() };
                let used = put_fit(buf, row, (x, y), &e.text, text_w, Shrink::End, style);
                // The matched letters, by their character's place.
                let marks: Vec<(usize, usize)> = e
                    .text
                    .char_indices()
                    .enumerate()
                    .filter(|(n, _)| hits.contains(n))
                    .map(|(_, (b, c))| (b, b + c.len_utf8()))
                    .collect();
                crate::reading::mark(
                    buf,
                    row,
                    (x, y),
                    &e.text,
                    used.saturating_sub(1),
                    &marks,
                    hit,
                );
                let end = inside.right();
                let age_x = end.saturating_sub(width(&when).get() + 1);
                put(buf, row, age_x, y, &when, width(&when).get(), muted);
                if sm {
                    let word = e.kind.word();
                    let kx = end.saturating_sub(10 + width(word).get() + 1);
                    put(buf, row, kx, y, word, width(word).get(), muted);
                    if let Some(code) = e.exit.filter(|c| *c != 0) {
                        let badge = format!("E:{code}");
                        let bx = kx.saturating_sub(width(&badge).get() + 2);
                        let style = skin.block(skin.role(Role::Danger));
                        put(buf, row, bx, y, &badge, width(&badge).get(), style);
                    }
                }
            }
            if inside.height > 0 {
                let used = k
                    .search
                    .draw(buf, inside, (inside.x + 1, search_y), "> ", &skin);
                let total = p
                    .entries
                    .iter()
                    .filter(|e| {
                        k.tab == 0 || kinds.get(k.tab - 1).is_some_and(|kind| e.kind == *kind)
                    })
                    .count();
                let count = format!("{} / {total}", k.found.len());
                let cx_ = (inside.x + 1 + used + 4)
                    .max(inside.right().saturating_sub(width(&count).get() + 2) / 2);
                put(
                    buf,
                    inside,
                    cx_,
                    search_y,
                    &count,
                    width(&count).get(),
                    muted,
                );
                if extra > 0
                    && let Some(e) = k.entry(p)
                {
                    let first = e.text.lines().next().unwrap_or_default();
                    put_fit(
                        buf,
                        inside,
                        (inside.x + 1, search_y + 1),
                        first,
                        inside.width.saturating_sub(2),
                        Shrink::End,
                        muted,
                    );
                }
            }
            if md {
                let preview = Rect::new(
                    left_w + 1,
                    0,
                    body.width.saturating_sub(left_w + 1),
                    body.height,
                );
                lines.draw(&mut i3tui_kernel::Canvas::over(buf, preview));
                put(buf, preview, preview.x + 2, 0, " PREVIEW ", 9, head);
                let x = preview.x + 2;
                let room = preview.width.saturating_sub(4);
                let mut y = preview.y + 1;
                if let Some(e) = k.entry(p) {
                    for line in CellStr::new(&e.text).wrap(room).take(4) {
                        put(buf, preview, x, y, &line, room, skin.text().patch(bold()));
                        y += 1;
                    }
                    y += 1;
                    let verb = match e.kind {
                        Kind::Command | Kind::Line => "typed",
                        Kind::Paste => "pasted",
                        Kind::Snippet => "kept",
                        Kind::Search => "searched",
                        Kind::Page => "visited",
                        _ => "done",
                    };
                    let place = e
                        .place
                        .as_deref()
                        .map(|p| format!(" in {p}"))
                        .unwrap_or_default();
                    let when = age(now - e.at);
                    let when = if when == "yesterday" {
                        when
                    } else {
                        format!("{when} ago")
                    };
                    let said = format!("{verb}{place}, {when}");
                    put(buf, preview, x, y, &said, room, muted);
                    y += 1;
                    let ended = match (e.ran, e.exit) {
                        (Some(true), Some(0)) => Some("ran, and ended well".to_owned()),
                        (Some(true), Some(code)) => {
                            Some(format!("ran, and failed with exit {code}"))
                        }
                        (Some(true), None) => Some("ran".to_owned()),
                        (Some(false), _) => Some("not run: Enter was never pressed".to_owned()),
                        (None, _) => None,
                    };
                    if let Some(ended) = ended {
                        put(buf, preview, x, y, &ended, room, muted);
                        y += 1;
                    }
                    y += 1;
                    let mut keys = vec![("Enter", enter_does(e).0)];
                    if e.kind == Kind::Command {
                        keys.push(("Ctrl+o", "run it there"));
                    }
                    keys.push(("Delete", "forget it"));
                    for (key, does) in keys {
                        if y >= preview.bottom().saturating_sub(1) {
                            break;
                        }
                        put(buf, preview, x, y, key, 9, skin.ink(skin.glow()));
                        put(
                            buf,
                            preview,
                            x + 9,
                            y,
                            does,
                            room.saturating_sub(9),
                            skin.text(),
                        );
                        y += 1;
                    }
                } else {
                    put(buf, preview, x, y, "nothing matches", room, muted);
                }
            }
            // The tabs: all, then a kind each.
            let ty = whole.height.saturating_sub(1);
            k.tabs.clear();
            if sm {
                let mut x = 1u16;
                let names = std::iter::once("ALL".to_owned()).chain(kinds.iter().map(Kind::tab));
                for (i, name) in names.enumerate() {
                    let w = width(&name).get() + 2;
                    let style = if i == k.tab { skin.chosen() } else { muted };
                    put(buf, whole, x, ty, &format!(" {name} "), w, style);
                    k.tabs.push((Rect::new(x, ty, w, 1), i));
                    x += w + 1;
                }
            } else {
                let name = k
                    .tab
                    .checked_sub(1)
                    .and_then(|t| kinds.get(t))
                    .map_or_else(|| "ALL".to_owned(), Kind::tab);
                let text = format!("‹ {name} ›");
                put(buf, whole, 1, ty, &text, whole.width, skin.chosen());
            }
            let _ = focused;
            drop(k);
            let ctl = Ctl {
                kept,
                props: p.clone(),
                kinds,
                bump,
                emit: cx.emitter(),
            };
            let keys = ctl.clone();
            leaf(painted)
                .focusable(true)
                .typing(true)
                .on_key(move |key: &KeyEvent| keys.key(key))
                .on_mouse(move |mouse: &MouseEvent| ctl.mouse(mouse))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Entry, HISTORY_BYTES, Kind, keep};

    /// Big pastes fill the history's bytes before its limit, and the
    /// newest always stays.
    #[test]
    fn a_flood_of_big_pastes_stays_in_its_bytes() {
        let mut entries = Vec::new();
        for n in 0..200 {
            let text = format!("{n}{}", "x".repeat(1 << 20));
            keep(
                &mut entries,
                Entry::new(Kind::Paste, text),
                10_000,
                None,
                true,
                0,
            );
            #[allow(clippy::disallowed_methods)]
            let bytes: usize = entries.iter().map(|e| e.text.len()).sum();
            assert!(bytes <= HISTORY_BYTES, "{bytes} bytes kept");
        }
        assert!(entries[0].text.starts_with("199"));
        let huge = "y".repeat(HISTORY_BYTES + 1);
        keep(
            &mut entries,
            Entry::new(Kind::Paste, huge),
            10_000,
            None,
            true,
            0,
        );
        assert_eq!(entries.len(), 1, "the newest stays, alone");
    }
}
