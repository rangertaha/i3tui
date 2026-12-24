//! Tree: nested rows you open and close, read as they open. See
//! docs/components/tree.md.

use std::rc::Rc;

use i3tui_fdc3::{Channel, Context};
use i3tui_kernel::{Element, KeyAction, element};
use i3tui_theme::Variant;

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::rows::on_channel;

type Pick<T, R> = Option<Rc<dyn Fn(&T) -> R>>;

/// A function of a node given to a builder.
type Of<T, R> = Rc<dyn Fn(&T) -> R>;

/// What hears of a node.
type Hears<T> = Option<Rc<dyn Fn(&T)>>;

/// Nested rows you open and close. A node's children are read the first
/// time it shows, and kept until `r` reads them again.
pub struct Tree<T: Clone + 'static> {
    props: Props<T>,
    channel: Option<Channel>,
    common: Common,
}

struct Props<T> {
    root: Rc<T>,
    children: Of<T, Vec<T>>,
    label: Of<T, String>,
    branch: Pick<T, bool>,
    variant: Pick<T, Option<Variant>>,
    note: Pick<T, Option<String>>,
    context: Pick<T, Option<Context>>,
    on_select: Hears<T>,
    on_activate: Hears<T>,
    guides: bool,
    title: Option<String>,
    border: Border,
}

impl<T> Clone for Props<T> {
    fn clone(&self) -> Self {
        Self {
            root: Rc::clone(&self.root),
            children: Rc::clone(&self.children),
            label: Rc::clone(&self.label),
            branch: self.branch.clone(),
            variant: self.variant.clone(),
            note: self.note.clone(),
            context: self.context.clone(),
            on_select: self.on_select.clone(),
            on_activate: self.on_activate.clone(),
            guides: self.guides,
            title: self.title.clone(),
            border: self.border,
        }
    }
}

/// Two functions given to a builder are the same only when they're one.
fn same<F: ?Sized>(a: Option<&Rc<F>>, b: Option<&Rc<F>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

impl<T> PartialEq for Props<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.root, &other.root)
            && Rc::ptr_eq(&self.children, &other.children)
            && Rc::ptr_eq(&self.label, &other.label)
            && same(self.branch.as_ref(), other.branch.as_ref())
            && same(self.variant.as_ref(), other.variant.as_ref())
            && same(self.note.as_ref(), other.note.as_ref())
            && same(self.context.as_ref(), other.context.as_ref())
            && same(self.on_select.as_ref(), other.on_select.as_ref())
            && same(self.on_activate.as_ref(), other.on_activate.as_ref())
            && self.guides == other.guides
            && self.title == other.title
            && self.border == other.border
    }
}

impl<T: Clone + 'static> Tree<T> {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("down", &["j", "Down"], "the row below"),
        KeyAction::new("up", &["k", "Up"], "the row above"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new("page-up", &["PageUp", "Ctrl-b"], "a page up"),
        KeyAction::new("first", &["Home", "g g"], "the first row"),
        KeyAction::new("last", &["G", "End"], "the last row"),
        KeyAction::new("centre", &["z z"], "scroll the row to the middle"),
        KeyAction::new("to-top", &["z t"], "scroll the row to the top"),
        KeyAction::new("to-bottom", &["z b"], "scroll the row to the bottom"),
        KeyAction::new("open", &["l", "Right"], "open it, or step in"),
        KeyAction::new("activate", &["Enter"], "open it and pick it"),
        KeyAction::new("close", &["h", "Left"], "close it, or go to its parent"),
        KeyAction::new(
            "fold",
            &["z", "z a", "z o", "z c", "z R", "z M"],
            "then a toggle, o open, c close, R open all read, M close all",
        ),
        KeyAction::new("reload", &["r"], "read its children again"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("clear", &["Esc"], "clear the search"),
    ];

    /// A tree under `root`. The root isn't shown: its children are the
    /// first level.
    #[must_use]
    pub fn new(root: T) -> Self {
        Self {
            props: Props {
                root: Rc::new(root),
                children: Rc::new(|_: &T| Vec::new()),
                label: Rc::new(|_: &T| String::new()),
                branch: None,
                variant: None,
                note: None,
                context: None,
                on_select: None,
                on_activate: None,
                guides: true,
                title: None,
                border: Border::Auto,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// A node's children, read the first time it shows.
    #[must_use]
    pub fn children(mut self, f: impl Fn(&T) -> Vec<T> + 'static) -> Self {
        self.props.children = Rc::new(f);
        self
    }

    /// A node's text. It's what holds the cursor on the node, too.
    #[must_use]
    pub fn label(mut self, f: impl Fn(&T) -> String + 'static) -> Self {
        self.props.label = Rc::new(f);
        self
    }

    /// Whether a node can open, said without reading its children. By
    /// default it's whether it has any, read a level ahead.
    #[must_use]
    pub fn branch(mut self, f: impl Fn(&T) -> bool + 'static) -> Self {
        self.props.branch = Some(Rc::new(f));
        self
    }

    /// A node's variant, which colours it.
    #[must_use]
    pub fn node_variant(mut self, f: impl Fn(&T) -> Option<Variant> + 'static) -> Self {
        self.props.variant = Some(Rc::new(f));
        self
    }

    /// A word after a node's name, like `passed`, so it reads without
    /// colour. It takes the node's variant's colour.
    #[must_use]
    pub fn note(mut self, f: impl Fn(&T) -> Option<String> + 'static) -> Self {
        self.props.note = Some(Rc::new(f));
        self
    }

    /// The FDC3 context `Enter` sends out for a node, and that finds it
    /// when one comes in on the channel.
    #[must_use]
    pub fn context(mut self, f: impl Fn(&T) -> Option<Context> + 'static) -> Self {
        self.props.context = Some(Rc::new(f));
        self
    }

    /// The `│` lines down each level. On by default.
    #[must_use]
    pub fn guides(mut self, guides: bool) -> Self {
        self.props.guides = guides;
        self
    }

    /// Its name, in its top line.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// Its lines, as a Card's.
    #[must_use]
    pub fn border(mut self, border: Border) -> Self {
        self.props.border = border;
        self
    }

    /// Called with the node the cursor moved to.
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(&T) + 'static) -> Self {
        self.props.on_select = Some(Rc::new(f));
        self
    }

    /// Called with a leaf opened with `l`, `Enter` or a double click.
    #[must_use]
    pub fn on_activate(mut self, f: impl Fn(&T) + 'static) -> Self {
        self.props.on_activate = Some(Rc::new(f));
        self
    }

    /// The FDC3 channel `Enter` sends a node's context out on, and a
    /// context on it opens the tree down to its node.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    common_options!();
}

impl<T: Clone + 'static> From<Tree<T>> for Element {
    fn from(tree: Tree<T>) -> Self {
        let el = element(imp::Tree::<T>::new(), tree.props);
        tree.common.apply(on_channel(el, tree.channel))
    }
}

mod imp {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::marker::PhantomData;
    use std::rc::Rc;

    use i3tui_content::tree::{Forest, Node, Shown};
    use i3tui_fdc3::{Desktop, same_context};
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind, State,
        leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_theme::{Role, Variant};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::Style;

    use super::Props;
    use crate::base::{Shrink, Skin, bold, put, put_fit};
    use crate::plot::{Boxed, Painted, keys_line, use_channel};
    use crate::reading::{Clicks, Pending, Search, Typed, hit_style, motion, scrollbar, wheel};
    use crate::rows::{Order, Window};
    use i3tui_text::cells::width;

    pub(super) struct Tree<T>(PhantomData<fn() -> T>);

    impl<T> Tree<T> {
        pub(super) fn new() -> Self {
            Self(PhantomData)
        }
    }

    /// What a tree keeps between frames.
    struct Kept<T> {
        forest: Forest<T>,
        /// Children read a level ahead to tell a branch, by path, taken
        /// when their node first opens.
        ahead: HashMap<Vec<String>, Vec<T>>,
        /// The lines showing, made again only when something opened,
        /// closed or was read again.
        lines: Vec<Shown<T>>,
        keys: Vec<String>,
        places: HashMap<String, usize>,
        stale: bool,
        win: Window,
        pending: Pending,
        /// `z` pressed, waiting for its second key.
        z: bool,
        search: Search,
        clicks: Clicks,
        /// The node `on_select` last heard of.
        told: Option<String>,
        /// Where the last frame drew the rows, and the first row's place.
        rows: Rect,
        top: usize,
    }

    impl<T> Default for Kept<T> {
        fn default() -> Self {
            Self {
                forest: Forest::default(),
                ahead: HashMap::new(),
                lines: Vec::new(),
                keys: Vec::new(),
                places: HashMap::new(),
                stale: true,
                win: Window::default(),
                pending: Pending::default(),
                z: false,
                search: Search::default(),
                clicks: Clicks::default(),
                told: None,
                rows: Rect::ZERO,
                top: 0,
            }
        }
    }

    /// A line's key for the cursor: its path, joined.
    fn key_of(path: &[String]) -> String {
        path.join("\u{1f}")
    }

    /// The lines in order, for the cursor and the view.
    struct Lines<'a> {
        keys: &'a [String],
        places: &'a HashMap<String, usize>,
    }

    impl Order for Lines<'_> {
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

    impl<T: Clone + 'static> Kept<T> {
        /// The lines made again, if something changed.
        fn rebuild(&mut self, p: &Props<T>) {
            if !self.stale {
                return;
            }
            let Self { forest, ahead, .. } = self;
            let mut reader = |path: &[String], item: Option<&T>| read(p, ahead, path, item);
            self.lines = forest.shown(&mut reader);
            self.keys = self.lines.iter().map(|l| key_of(&l.path)).collect();
            self.places = self
                .keys
                .iter()
                .enumerate()
                .map(|(at, key)| (key.clone(), at))
                .collect();
            self.stale = false;
        }

        fn at(&self) -> usize {
            self.win
                .cursor()
                .and_then(|key| self.places.get(key).copied())
                .unwrap_or_else(|| self.win.at().min(self.lines.len().saturating_sub(1)))
        }

        fn go(&mut self, place: usize) {
            let Self {
                win, keys, places, ..
            } = self;
            win.go(&Lines { keys, places }, place);
        }

        fn line(&self) -> Option<&Shown<T>> {
            self.lines.get(self.at())
        }

        /// Every path read so far, in the order they'd show with every
        /// node open.
        fn read_order(&self) -> Vec<(Vec<String>, String)> {
            let mut out = Vec::new();
            let mut stack: Vec<(Vec<String>, String)> = vec![(Vec::new(), String::new())];
            while let Some((path, label)) = stack.pop() {
                if let Some(children) = self.forest.read_of(&path) {
                    for node in children.iter().rev() {
                        let mut at = path.clone();
                        at.push(node.key.clone());
                        stack.push((at, node.label.clone()));
                    }
                }
                if !path.is_empty() {
                    out.push((path, label));
                }
            }
            out
        }

        /// Opens every node above `path` and puts the cursor on it.
        fn reveal(&mut self, p: &Props<T>, path: &[String]) {
            for end in 1..path.len() {
                self.forest.set_open(&path[..end], true);
            }
            self.stale = true;
            self.rebuild(p);
            if let Some(place) = self.places.get(&key_of(path)).copied() {
                self.go(place);
            }
        }
    }

    /// The children of `path` as nodes, keyed by label (the second of
    /// two the same gets `#1`). Each is a branch by `p.branch`, else by
    /// whether it has children, read a level ahead and kept.
    fn read<T: Clone>(
        p: &Props<T>,
        ahead: &mut HashMap<Vec<String>, Vec<T>>,
        path: &[String],
        item: Option<&T>,
    ) -> Vec<Node<T>> {
        let items = ahead
            .remove(path)
            .unwrap_or_else(|| (p.children)(item.unwrap_or(&p.root)));
        let mut seen: HashMap<String, usize> = HashMap::new();
        items
            .into_iter()
            .map(|t| {
                let label = (p.label)(&t);
                let n = seen.entry(label.clone()).or_insert(0);
                let key = if *n == 0 {
                    label.clone()
                } else {
                    format!("{label}#{n}")
                };
                *n += 1;
                let branch = if let Some(f) = &p.branch {
                    f(&t)
                } else {
                    let kids = (p.children)(&t);
                    let has = !kids.is_empty();
                    let mut at = path.to_vec();
                    at.push(key.clone());
                    ahead.insert(at, kids);
                    has
                };
                Node::with(&key, &label, branch, t)
            })
            .collect()
    }

    /// What handlers share.
    struct Ctl<T> {
        kept: Rc<RefCell<Kept<T>>>,
        props: Props<T>,
        bump: State<u64>,
        desktop: Desktop,
        page: usize,
    }

    impl<T> Clone for Ctl<T> {
        fn clone(&self) -> Self {
            Self {
                kept: Rc::clone(&self.kept),
                props: self.props.clone(),
                bump: self.bump,
                desktop: self.desktop.clone(),
                page: self.page,
            }
        }
    }

    impl<T: Clone + 'static> Ctl<T> {
        fn redraw(&self) {
            self.bump.set(self.bump.get().wrapping_add(1));
        }

        /// Tells `on_select` if the cursor is on another node now.
        fn told(&self) {
            let item = {
                let mut kept = self.kept.borrow_mut();
                let now = kept.win.cursor().map(ToOwned::to_owned);
                if now == kept.told {
                    return;
                }
                kept.told.clone_from(&now);
                kept.line().map(|l| l.node.item.clone())
            };
            if let (Some(f), Some(item)) = (&self.props.on_select, item) {
                f(&item);
            }
        }

        fn go(&self, place: usize) {
            self.kept.borrow_mut().go(place);
            self.told();
            self.redraw();
        }

        /// `l` or `Enter`: opens a branch or goes into it, opens a leaf.
        fn open(&self, send: bool) {
            let (item, leaf) = {
                let mut kept = self.kept.borrow_mut();
                let at = kept.at();
                let Some(line) = kept.lines.get(at).cloned() else {
                    return;
                };
                if line.node.branch {
                    if line.open {
                        let into = kept
                            .lines
                            .get(at + 1)
                            .is_some_and(|next| next.depth > line.depth);
                        if into && !send {
                            kept.go(at + 1);
                        }
                    } else {
                        kept.forest.set_open(&line.path, true);
                        kept.stale = true;
                        kept.rebuild(&self.props);
                    }
                }
                (line.node.item, !line.node.branch)
            };
            if send && let Some(context) = self.props.context.as_ref().and_then(|f| f(&item)) {
                self.desktop.broadcast(context);
            }
            if leaf && let Some(f) = &self.props.on_activate {
                f(&item);
            }
            self.told();
            self.redraw();
        }

        /// `h`: closes the node, or goes up to its parent.
        fn close(&self) {
            {
                let mut kept = self.kept.borrow_mut();
                let Some(line) = kept.line().cloned() else {
                    return;
                };
                if line.open {
                    kept.forest.set_open(&line.path, false);
                    kept.stale = true;
                    kept.rebuild(&self.props);
                } else if line.path.len() > 1 {
                    let parent = key_of(&line.path[..line.path.len() - 1]);
                    if let Some(place) = kept.places.get(&parent).copied() {
                        kept.go(place);
                    }
                }
            }
            self.told();
            self.redraw();
        }

        /// `za`, `zo`, `zc`, `zR`, `zM`.
        fn fold(&self, c: char) {
            {
                let mut kept = self.kept.borrow_mut();
                let line = kept.line().cloned();
                match (c, line) {
                    ('a', Some(line)) if line.node.branch => {
                        kept.forest.set_open(&line.path, !line.open);
                    }
                    ('o', Some(line)) if line.node.branch => {
                        kept.forest.set_open(&line.path, true);
                    }
                    ('c', Some(line)) => {
                        kept.forest.set_open(&line.path, false);
                    }
                    ('R', _) => kept.forest.open_read(),
                    ('M', line) => {
                        kept.forest.close_all(|_| false);
                        // The cursor to its top-level node.
                        if let Some(first) = line.and_then(|l| l.path.first().cloned()) {
                            kept.stale = true;
                            kept.rebuild(&self.props);
                            if let Some(place) = kept.places.get(&first).copied() {
                                kept.go(place);
                            }
                        }
                    }
                    _ => return,
                }
                kept.stale = true;
                kept.rebuild(&self.props);
            }
            self.told();
            self.redraw();
        }

        /// `r`: the node's children read again, or a leaf's siblings.
        fn reload(&self) {
            let mut kept = self.kept.borrow_mut();
            let Some(line) = kept.line().cloned() else {
                return;
            };
            let path = if line.node.branch {
                line.path.clone()
            } else {
                line.path[..line.path.len() - 1].to_vec()
            };
            kept.forest.forget(&path);
            kept.ahead.retain(|at, _| !at.starts_with(&path));
            kept.stale = true;
            kept.rebuild(&self.props);
            drop(kept);
            self.redraw();
        }

        /// The next match of the search after the cursor, or before it.
        fn find(&self, forward: bool, from_here: bool) {
            {
                let mut kept = self.kept.borrow_mut();
                let query = kept.search.query().to_lowercase();
                if query.is_empty() {
                    return;
                }
                let order = kept.read_order();
                let here = kept.line().map(|l| l.path.clone()).unwrap_or_default();
                let at = order.iter().position(|(p, _)| *p == here).unwrap_or(0);
                let hit =
                    |(_, label): &(Vec<String>, String)| label.to_lowercase().contains(&query);
                let n = order.len();
                let found = (0..n)
                    .map(|step| {
                        if forward {
                            (at + step + usize::from(!from_here)) % n
                        } else {
                            (at + n - 1 - step % n) % n
                        }
                    })
                    .find(|i| hit(&order[*i]));
                if let Some(i) = found {
                    let path = order[i].0.clone();
                    kept.reveal(&self.props, &path);
                }
            }
            self.told();
            self.redraw();
        }

        /// `z z`, `z t` and `z b`.
        fn scroll_row(&self, c: char) {
            {
                let mut kept = self.kept.borrow_mut();
                let Kept {
                    win, keys, places, ..
                } = &mut *kept;
                win.scroll_row(&Lines { keys, places }, c);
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
                KeyCode::Char('l') | KeyCode::Right if plain => {
                    self.open(false);
                    return Handled::stay();
                }
                KeyCode::Enter if plain => self.open(true),
                KeyCode::Char('h') | KeyCode::Left if plain => {
                    self.close();
                    return Handled::stay();
                }
                KeyCode::Char('z') if plain => self.kept.borrow_mut().z = true,
                KeyCode::Char('r') if plain => self.reload(),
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
            let to = {
                let mut kept = self.kept.borrow_mut();
                let (at, len) = (kept.at(), kept.lines.len());
                motion(key, &mut kept.pending, at, len, self.page)
            };
            match to {
                Some(place) => {
                    self.go(place);
                    Handled::Yes
                }
                None => Handled::No,
            }
        }

        fn mouse(&self, mouse: &MouseEvent) -> Handled {
            if let Some(by) = wheel(mouse) {
                let at = self.kept.borrow().at();
                self.go(at.saturating_add_signed(by));
                return Handled::Yes;
            }
            if mouse.kind != MouseKind::Down {
                return Handled::No;
            }
            let (place, double) = {
                let mut kept = self.kept.borrow_mut();
                let rows = kept.rows;
                let y = mouse.y.saturating_sub(mouse.area.y);
                if y < rows.y || y >= rows.bottom() {
                    return Handled::No;
                }
                let place = kept.top + usize::from(y - rows.y);
                if place >= kept.lines.len() {
                    return Handled::No;
                }
                (place, kept.clicks.double(mouse.x, mouse.y))
            };
            self.go(place);
            if double {
                self.open(false);
            }
            Handled::Yes
        }
    }

    /// One row as drawn: its pieces, the label last but for its note.
    struct Row {
        pieces: Vec<(String, Style)>,
        /// Which piece is the label, cut with `…` when it doesn't fit.
        label: usize,
    }

    /// `row`'s pieces from cell `skip` on, at `x` in `room` cells. A
    /// label cut at the left starts with `‹`.
    fn draw_row(
        buf: &mut ratatui_core::buffer::Buffer,
        area: Rect,
        (x, y): (u16, u16),
        row: &Row,
        skip: u16,
        room: u16,
    ) {
        let mut skip = skip;
        let mut at = x;
        let end = x.saturating_add(room);
        for (i, (text, style)) in row.pieces.iter().enumerate() {
            let wide = width(text).get();
            let shown: String = if skip >= wide {
                skip -= wide;
                continue;
            } else if skip > 0 {
                let rest = i3tui_text::cells::CellStr::new(text).last(wide - skip);
                skip = 0;
                if i == row.label {
                    let rest = rest.last(rest.width() - i3tui_text::cells::Cells::new(1));
                    format!("‹{rest}")
                } else {
                    String::from(rest)
                }
            } else {
                text.clone()
            };
            let left = end.saturating_sub(at);
            if left == 0 {
                break;
            }
            let shrink = if i == row.label {
                Shrink::End
            } else {
                Shrink::No
            };
            let need = width(&shown).get();
            // The label gives way to its note.
            let rest_w: u16 = if i == row.label {
                row.pieces[i + 1..]
                    .iter()
                    .map(|(t, _)| width(t).get())
                    .sum()
            } else {
                0
            };
            let fit = if i == row.label {
                need.min(left.saturating_sub(rest_w).max(1))
            } else {
                need.min(left)
            };
            at += put_fit(buf, area, (at, y), &shown, fit, shrink, *style);
        }
    }

    impl<T: Clone + 'static> Component for Tree<T> {
        type Props = Props<T>;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Tree::<T>::KEYS;

        #[allow(clippy::too_many_lines)]
        fn render(&self, cx: &mut Cx, p: &Props<T>) -> Element {
            let skin = Skin::of(cx);
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let boxed = Boxed::new(cx, &skin, p.border, p.title.as_deref());
            let bump = cx.use_state(|| 0u64);
            let _ = bump.get();
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::<T>::default())))
                .borrow()
                .clone();
            let (desktop, heard) = use_channel(cx);

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let bar = u16::from(
                skin.bp >= Breakpoint::Sm || {
                    let k = kept.borrow();
                    k.search.typing || !k.search.query().is_empty()
                },
            );
            let rows_h = inner.height.saturating_sub(bar);

            let mut k = kept.borrow_mut();
            k.rebuild(p);
            // A context heard on the channel: open down to its node.
            if let (Some(heard), Some(f)) = (heard, &p.context) {
                let heard = heard.into_json();
                let found = k
                    .forest
                    .every()
                    .find(|(_, node)| {
                        f(&node.item).is_some_and(|c| same_context(&c.into_json(), &heard))
                    })
                    .map(|(path, _)| path);
                if let Some(path) = found {
                    k.reveal(p, &path);
                }
            }
            let total = k.lines.len();
            let scroll = total > usize::from(rows_h);
            let row_w = inner.width.saturating_sub(u16::from(scroll));
            let view = {
                let Kept {
                    win, keys, places, ..
                } = &mut *k;
                win.settle(&Lines { keys, places }, usize::from(rows_h), 0)
            };
            let top = usize::try_from(view.top.max(0)).unwrap_or(0);
            k.top = top;
            k.rows = Rect::new(inner.x, inner.y, row_w, rows_h);

            let guide = skin.ink(skin.role(Role::Unfocused));
            let muted = skin.muted();
            let folder = skin.ink(skin.role(Role::Info));
            let hit = hit_style(&skin);
            let query = k.search.query().to_lowercase();
            let row_of = |line: &Shown<T>| -> Row {
                let mut pieces = Vec::new();
                for _ in 0..line.depth {
                    let g = if p.guides { "│ " } else { "  " };
                    pieces.push((g.to_owned(), guide));
                }
                let mark = match (line.node.branch, line.open) {
                    (false, _) => "  ",
                    (true, true) => "▾ ",
                    (true, false) => "▸ ",
                };
                pieces.push((mark.to_owned(), muted));
                let variant = p.variant.as_ref().and_then(|f| f(&line.node.item));
                let tone = variant.map(|v| {
                    let ink = skin.ink(skin.variant(v));
                    if v == Variant::Primary {
                        ink.patch(bold())
                    } else {
                        ink
                    }
                });
                let mut style = if line.node.branch {
                    folder
                } else {
                    tone.unwrap_or_else(|| skin.text())
                };
                if !query.is_empty() && line.node.label.to_lowercase().contains(&query) {
                    style = hit;
                }
                let label = pieces.len();
                pieces.push((line.node.label.clone(), style));
                if let Some(note) = p.note.as_ref().and_then(|f| f(&line.node.item)) {
                    pieces.push((format!("  {note}"), tone.unwrap_or(muted)));
                }
                Row { pieces, label }
            };
            // Deep rows shift left a level at a time so the cursor's name
            // shows whole.
            let room = row_w.saturating_sub(1);
            let shift = k.lines.get(view.cursor).map_or(0, |line| {
                let row = row_of(line);
                let need: u16 = row.pieces[..=row.label]
                    .iter()
                    .map(|(t, _)| width(t).get())
                    .sum();
                let over = need.saturating_sub(room);
                let levels = over.div_ceil(2);
                levels.min(u16::try_from(line.depth).unwrap_or(u16::MAX))
            });
            for (n, y) in (top..total).zip(inner.y..inner.y + rows_h) {
                let line = &k.lines[n];
                let cursor = n == view.cursor;
                let row_rect = Rect::new(inner.x, y, row_w, 1);
                if cursor && focused {
                    buf.set_style(row_rect, skin.cursor());
                }
                if cursor {
                    let mark = if skin.look.plain { ">" } else { "▌" };
                    put(buf, row_rect, inner.x, y, mark, 1, skin.ink(skin.glow()));
                }
                let row = row_of(line);
                draw_row(buf, row_rect, (inner.x + 1, y), &row, shift * 2, room);
            }
            if scroll {
                scrollbar(
                    buf,
                    Rect::new(inner.x, inner.y, inner.width, rows_h),
                    (total, top),
                    &skin,
                );
            }
            if bar > 0 && inner.height > 0 {
                let y = inner.bottom() - 1;
                let searching = k.search.typing || !k.search.query().is_empty();
                if searching {
                    k.search.draw(buf, inner, (inner.x + 1, y), "/ ", &skin);
                } else if total > 0 {
                    let text = format!("{} of {total}", view.cursor + 1);
                    put(buf, inner, inner.x + 1, y, &text, inner.width, muted);
                }
                let keys = "hjkl ⏎ z M r";
                if skin.bp >= Breakpoint::Md && !k.search.typing {
                    let x = inner.right().saturating_sub(width(keys).get() + 1);
                    keys_line(buf, inner, (x, y), keys, &skin);
                }
            }
            if total == 0 && inner.height > 0 {
                put(
                    buf,
                    inner,
                    inner.x + 1,
                    inner.y,
                    "nothing here",
                    inner.width,
                    muted,
                );
            }
            let typing = k.search.typing;
            drop(k);

            let ctl = Ctl {
                kept,
                props: p.clone(),
                bump,
                desktop,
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
