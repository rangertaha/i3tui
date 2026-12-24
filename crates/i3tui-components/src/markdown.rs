//! Markdown reader: `CommonMark` laid out for the terminal, with search.
//! See docs/components/markdown.md.

use std::rc::Rc;

use i3tui_content::doc::{Document, Line, Role};
use i3tui_kernel::{Element, KeyAction, element};

use ratatui_core::style::{Color, Modifier, Style};

use crate::base::{Common, Skin, bold, common_options};
use crate::card::Border;

/// The widest a line of text gets, so a wide pane keeps a readable width.
pub(crate) const MEASURE: u16 = 80;

/// `CommonMark` text, wrapped to the width, scrolled and searched.
#[derive(Clone)]
pub struct Markdown {
    props: Props,
    common: Common,
}

#[derive(Clone)]
struct Props {
    doc: Rc<Document>,
    source: Rc<str>,
    /// Read as plain text, not Markdown.
    plain: bool,
    title: Option<String>,
    border: Border,
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        (Rc::ptr_eq(&self.source, &other.source) || self.source == other.source)
            && self.plain == other.plain
            && self.title == other.title
            && self.border == other.border
    }
}

impl Markdown {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("down", &["j", "Down"], "a line down"),
        KeyAction::new("up", &["k", "Up"], "a line up"),
        KeyAction::new("half-down", &["Ctrl-d"], "half a page down"),
        KeyAction::new("half-up", &["Ctrl-u"], "half a page up"),
        KeyAction::new("page-down", &["PageDown", "Ctrl-f"], "a page down"),
        KeyAction::new("page-up", &["PageUp", "Ctrl-b"], "a page up"),
        KeyAction::new("first", &["Home", "g g"], "the top"),
        KeyAction::new("last", &["G", "End"], "the end"),
        KeyAction::new("search", &["/"], "search"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("clear", &["Esc"], "clear the search"),
    ];

    /// `text`, read as `CommonMark`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let text: String = text.into();
        Self::of(laid_out(&Document::markdown(&text)), &text, false)
    }

    /// `text` as it is, no Markdown read in it: wrapped, scrolled and
    /// searched the same way.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        let text: String = text.into();
        Self::of(Document::plain(&text), &text, true)
    }

    fn of(doc: Document, text: &str, plain: bool) -> Self {
        Self {
            props: Props {
                doc: Rc::new(doc),
                source: Rc::from(text),
                plain,
                title: None,
                border: Border::Auto,
            },
            common: Common::default(),
        }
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

    common_options!();
}

impl From<Markdown> for Element {
    fn from(md: Markdown) -> Self {
        md.common.apply(element(imp::Markdown, md.props))
    }
}

/// `doc` as the reader shows it: a heading with its `#`s, a code block's
/// lines set in two cells.
fn laid_out(doc: &Document) -> Document {
    let lines = doc
        .lines
        .iter()
        .map(|line| {
            let heading = line.spans.iter().find_map(|(_, role)| match role {
                Role::Heading(n) => Some(*n),
                _ => None,
            });
            let code = !line.spans.is_empty() && line.spans.iter().all(|(_, r)| *r == Role::Code);
            let mut out = Line::default();
            if let Some(n) = heading {
                out.push(
                    &format!("{} ", "#".repeat(usize::from(n))),
                    Role::Heading(n),
                );
            } else if code {
                out.push("  ", Role::Plain);
            }
            for (text, role) in &line.spans {
                out.push(text, *role);
            }
            out
        })
        .collect();
    Document { lines }
}

/// A span's style by its role.
pub(crate) fn style_of(skin: &Skin, role: Role) -> Style {
    use i3tui_theme::Role as R;
    match role {
        Role::Plain => skin.text(),
        Role::Heading(_) => skin.ink(skin.role(R::Title)).patch(bold()),
        Role::Emphasis => skin.text().add_modifier(Modifier::ITALIC),
        Role::Strong => skin.text().patch(bold()),
        Role::Code => skin.ink(skin.role(R::Info)),
        Role::Quote => skin.muted().add_modifier(Modifier::ITALIC),
        Role::Link => skin
            .ink(skin.role(R::Info))
            .add_modifier(Modifier::UNDERLINED),
        Role::Muted => skin.muted(),
        Role::Colour(r, g, b) => skin.ink(Color::Rgb(r, g, b)),
    }
}

mod imp {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{MEASURE, Props, style_of};
    use crate::base::{Skin, put};
    use crate::plot::{Boxed, Painted, keys_line};
    use crate::reading::{
        Pending, Search, Typed, hit_style, mark, motion, put_marked, scrollbar, wheel,
    };
    use i3tui_content::doc::{Line, Role, found_in};
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseEvent, State, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_text::cells::width;

    pub(super) struct Markdown;

    /// What a reader keeps between frames.
    #[derive(Default)]
    struct Kept {
        /// The rows wrapped for a width: each the line it's of and its
        /// spans.
        rows: Vec<(usize, Line)>,
        made_for: Option<(u16, usize)>,
        top: usize,
        pending: Pending,
        search: Search,
        /// The matches: each its row and byte range, and the one you're on.
        hits: Vec<(usize, (usize, usize))>,
        hit: usize,
        page: usize,
    }

    impl Kept {
        /// Finds what's searched for, and stays on the match `keep` names,
        /// else goes to the first in view or after it.
        fn find(&mut self, keep: Option<(usize, usize)>) {
            let query = self.search.query();
            self.hits = self
                .rows
                .iter()
                .enumerate()
                .flat_map(|(r, (_, line))| {
                    found_in(&query, &line.text())
                        .into_iter()
                        .map(move |range| (r, range))
                })
                .collect();
            // The match kept is left where you scrolled it, in view or not.
            if let Some(at) = keep.and_then(|keep| self.hit_at(keep)) {
                self.hit = at;
                return;
            }
            self.hit = self
                .hits
                .iter()
                .position(|(r, _)| *r >= self.top.min(self.last_top()))
                .unwrap_or(0);
            self.show_hit();
        }

        /// The match you're on as the doc's line it's in and which of that
        /// line's matches it is, which a width doesn't change.
        fn on_hit(&self) -> Option<(usize, usize)> {
            let line = |r: usize| self.rows.get(r).map(|(l, _)| *l);
            let (r, _) = self.hits.get(self.hit)?;
            let of = line(*r)?;
            let nth = self.hits[..self.hit]
                .iter()
                .filter(|(r, _)| line(*r) == Some(of))
                .count();
            Some((of, nth))
        }

        /// Where the match `on_hit` gave is in the hits now.
        fn hit_at(&self, (of, nth): (usize, usize)) -> Option<usize> {
            self.hits
                .iter()
                .enumerate()
                .filter(|(_, (r, _))| self.rows.get(*r).map(|(l, _)| *l) == Some(of))
                .nth(nth)
                .map(|(i, _)| i)
        }

        fn show_hit(&mut self) {
            let top = self.top.min(self.last_top());
            if let Some((r, _)) = self.hits.get(self.hit)
                && (*r < top || *r >= top + self.page.max(1))
            {
                self.top = r.saturating_sub(self.page / 3);
            }
        }

        fn last_top(&self) -> usize {
            self.rows.len().saturating_sub(self.page.max(1))
        }
    }

    #[derive(Clone)]
    struct Ctl {
        kept: Rc<RefCell<Kept>>,
        bump: State<u64>,
    }

    impl Ctl {
        fn redraw(&self) {
            self.bump.set(self.bump.get().wrapping_add(1));
        }

        fn key(&self, key: &KeyEvent) -> Handled {
            let mut k = self.kept.borrow_mut();
            if k.search.typing {
                match k.search.key(key) {
                    Typed::Changed => k.find(None),
                    Typed::Done => {}
                    Typed::Cancelled => k.hits.clear(),
                    Typed::Ignored => return Handled::No,
                }
                drop(k);
                self.redraw();
                return Handled::Yes;
            }
            let plain = key.mods.is_empty() || key.mods == Mods::SHIFT;
            let searching = !k.hits.is_empty();
            match key.code {
                KeyCode::Char('/') if plain => k.search.start(),
                KeyCode::Char('n') if plain && searching => {
                    k.hit = (k.hit + 1) % k.hits.len();
                    k.show_hit();
                }
                KeyCode::Char('N') if plain && searching => {
                    k.hit = (k.hit + k.hits.len() - 1) % k.hits.len();
                    k.show_hit();
                }
                KeyCode::Esc if searching || !k.search.query().is_empty() => {
                    k.search.clear();
                    k.hits.clear();
                }
                _ => {
                    // The view moves as a cursor on its top row would.
                    let (last, page) = (k.last_top(), k.page);
                    let top = k.top.min(last);
                    let Some(to) = motion(key, &mut k.pending, top, last + 1, page) else {
                        return Handled::No;
                    };
                    k.top = to;
                }
            }
            drop(k);
            self.redraw();
            Handled::Yes
        }

        fn mouse(&self, mouse: &MouseEvent) -> Handled {
            let Some(by) = wheel(mouse) else {
                return Handled::No;
            };
            let mut k = self.kept.borrow_mut();
            let last = k.last_top();
            k.top = k.top.min(last).saturating_add_signed(by).min(last);
            drop(k);
            self.redraw();
            Handled::Yes
        }
    }

    impl Component for Markdown {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = super::Markdown::KEYS;

        #[allow(clippy::too_many_lines)]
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

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let mut k = kept.borrow_mut();
            let searching = k.search.typing || !k.search.query().is_empty();
            let bar = u16::from(searching);
            let rows_h = inner.height.saturating_sub(bar);
            let text_w = inner.width.saturating_sub(2).min(MEASURE);
            let doc_id = Rc::as_ptr(&p.doc) as usize;
            if k.made_for != Some((text_w, doc_id)) {
                let same_doc = k.made_for.is_some_and(|(_, id)| id == doc_id);
                let on = k.on_hit().filter(|_| same_doc);
                {
                    let _wrap = cx.span("wrap");
                    k.rows = p.doc.wrapped(usize::from(text_w.max(1)));
                }
                cx.counter("wraps").add(1);
                cx.gauge("lines")
                    .set(f64::from(u32::try_from(k.rows.len()).unwrap_or(u32::MAX)));
                k.made_for = Some((text_w, doc_id));
                if searching {
                    // Wrapped again for a width, it stays on the match it
                    // was on, so a resize there and back doesn't move it.
                    k.find(on);
                }
            }
            k.page = usize::from(rows_h);
            // Not written back, so a pane made big enough for it all and
            // small again is where it was.
            let top = k.top.min(k.last_top());
            let total = k.rows.len();
            let hit = hit_style(&skin);
            let on_hit = if skin.look.plain {
                crate::base::focus_style()
            } else {
                skin.block(skin.role(i3tui_theme::Role::Indicator))
            };
            for (r, y) in (top..total).zip(inner.y..inner.y + rows_h) {
                let (_, line) = &k.rows[r];
                let mut x = inner.x + 1;
                let mut at = 0usize;
                let marks: Vec<(usize, (usize, usize))> = k
                    .hits
                    .iter()
                    .enumerate()
                    .filter(|(_, (row, _))| *row == r)
                    .map(|(i, (_, range))| (i, *range))
                    .collect();
                // Bytes: the marks are byte ranges of the line, each span's
                // place in it its bytes before.
                #[allow(clippy::disallowed_methods)]
                for (text, role) in &line.spans {
                    let room = (inner.x + 1 + text_w).saturating_sub(x);
                    let own: Vec<(usize, usize)> = marks
                        .iter()
                        .filter(|(i, _)| *i != k.hit)
                        .filter_map(|(_, (s, e))| clip(*s, *e, at, text.len()))
                        .collect();
                    let current: Vec<(usize, usize)> = marks
                        .iter()
                        .filter(|(i, _)| *i == k.hit)
                        .filter_map(|(_, (s, e))| clip(*s, *e, at, text.len()))
                        .collect();
                    let style = style_of(&skin, *role);
                    let used = put_marked(buf, inner, (x, y), text, room, style, &own, hit);
                    mark(buf, inner, (x, y), text, used, &current, on_hit);
                    x += width(text).get().min(room);
                    at += text.len();
                }
            }
            if total > usize::from(rows_h) {
                scrollbar(
                    buf,
                    ratatui_core::layout::Rect::new(inner.x, inner.y, inner.width, rows_h),
                    (total, top),
                    &skin,
                );
            }
            // The outline of the headings at the right, from `Lg`.
            let out_x = inner.x + 1 + text_w + 4;
            if skin.bp >= Breakpoint::Lg && inner.right() > out_x + 12 {
                let room = inner.right().saturating_sub(out_x + 2);
                put(buf, inner, out_x, inner.y, "Outline", room, skin.muted());
                let heads: Vec<(usize, u8, String)> = k
                    .rows
                    .iter()
                    .enumerate()
                    .filter_map(|(r, (_, line))| {
                        let level = line.spans.iter().find_map(|(_, role)| match role {
                            Role::Heading(n) => Some(*n),
                            _ => None,
                        })?;
                        let text = line.text();
                        let text = text.trim_start_matches('#').trim().to_owned();
                        Some((r, level, text))
                    })
                    .collect();
                let current = heads.iter().rposition(|(r, _, _)| *r <= top).unwrap_or(0);
                // Longer than the pane, it scrolls to the heading you're at.
                let lines = usize::from(rows_h.saturating_sub(2));
                let above = (current + 1).saturating_sub(lines);
                for ((i, (_, level, text)), y) in heads
                    .iter()
                    .enumerate()
                    .skip(above)
                    .zip(inner.y + 2..inner.y + rows_h)
                {
                    let indent = u16::from(level.saturating_sub(1)) * 2;
                    let style = if i == current {
                        skin.ink(skin.role(i3tui_theme::Role::Focused))
                    } else {
                        skin.muted()
                    };
                    put(
                        buf,
                        inner,
                        out_x + indent,
                        y,
                        text,
                        room.saturating_sub(indent),
                        style,
                    );
                }
            }
            if bar > 0 && inner.height > 0 {
                let y = inner.bottom() - 1;
                k.search.draw(buf, inner, (inner.x + 1, y), "/ ", &skin);
                if !k.hits.is_empty() || !k.search.query().is_empty() {
                    let count = if k.hits.is_empty() {
                        "no match".to_owned()
                    } else {
                        format!("{} of {}", k.hit + 1, k.hits.len())
                    };
                    let keys = "n N ⎋";
                    let kx = inner.right().saturating_sub(width(keys).get() + 2);
                    let cx_ = kx.saturating_sub(width(&count).get() + 2);
                    put(
                        buf,
                        inner,
                        cx_,
                        y,
                        &count,
                        width(&count).get(),
                        skin.muted(),
                    );
                    keys_line(buf, inner, (kx, y), keys, &skin);
                }
            }
            let typing = k.search.typing;
            drop(k);
            let ctl = Ctl { kept, bump };
            let keys = ctl.clone();
            leaf(painted)
                .focusable(true)
                .typing(typing)
                .on_key(move |key: &KeyEvent| keys.key(key))
                .on_mouse(move |mouse: &MouseEvent| ctl.mouse(mouse))
        }
    }

    /// The part of `start..end` (bytes of a row) inside a span at `at`
    /// of `len` bytes, as the span's own range.
    fn clip(start: usize, end: usize, at: usize, len: usize) -> Option<(usize, usize)> {
        let s = start.max(at);
        let e = end.min(at + len);
        (s < e).then(|| (s - at, e - at))
    }
}
