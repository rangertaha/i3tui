//! The chooser: a screen-wide searchable list whose rows a component's
//! source gives ([`ChooserSource`]), opened by
//! [`crate::Outcome::Choose`].
//!
//! Its keys are the same in every chooser: every printable key types
//! into its search; ↑ / ↓ (or Ctrl+p / Ctrl+n) move; Enter picks; Esc
//! leaves; Tab ticks a row where the source picks several; Alt+Enter is the
//! source's "add" (from the search), Ctrl+t its "more"; a source without
//! them ignores them. What a pick, an add or a more comes to is a
//! command: one of i3tui's, or the host's.

use super::Canvas;
use crate::manager::Spot;
use ratatui::layout::{Position, Rect};

use super::finder::{FinderRow, FinderView, Preview, Said};
use super::hosted::Hosted;
use super::list::{self, Row};
use super::telescope::{self, Listed, Order};
use super::{Flow, Overlay, Query};

use crate::app::App;
use crate::component::{Choice, ChooserSource, Outcome};
use crate::keys::{Chord, Key};
use crate::layout::Screen;
use crate::manager::Manager;
use crate::theme::Theme;
use i3tui_core::selection::Selection;
use i3tui_text::cells::CellStr;

/// A row of the chooser by what it is: a source's rows can come and go
/// while it is open (results that arrive), so the cursor holds this.
#[derive(Debug, Clone, PartialEq, Eq)]
enum On {
    /// A source's row, by its id.
    Id(String),
    /// The dropdown's `+ add …` row.
    Add,
}

/// The chooser over a source.
pub(crate) struct Chooser<A: App> {
    source: Box<dyn ChooserSource<A>>,
    query: Query,
    on: Selection<On>,
    /// What each row drawn is, in order: what a click picks.
    drawn: Vec<On>,
    /// The ids ticked, where the source picks several.
    ticked: Vec<String>,
    /// Where its rows were drawn, up from the prompt or down a
    /// dropdown: what a click picks, and which way a key moves.
    listed: Option<Listed>,
    /// How many rows its results showed when last drawn as a finder:
    /// what a page is there.
    page: usize,
    /// It drawn as components, as a finder, made at its first draw.
    hosted: Option<Hosted<FinderView, Said>>,
    /// The source's tab searched, of its tabs.
    tab: usize,
    /// How much each id was picked here before, read as it is drawn or
    /// takes a key: with nothing typed the most picked come first.
    boosts: std::collections::HashMap<String, f64>,
    /// How many rows there were as it opened: the `all` of `shown / all`
    /// when its source keeps no count.
    all: usize,
}

impl<A: App> Chooser<A> {
    /// How many rows the dropdown shows at most.
    const DROP: u16 = 8;

    /// The chooser over `source`, its ticks the source's current picks.
    pub(crate) fn new(mut source: Box<dyn ChooserSource<A>>) -> Self {
        let every = source.rows("");
        // Counted once, as it opens: `shown / all` for a source that
        // keeps no count of its own.
        let all = every.len();
        let ticked = every
            .into_iter()
            .filter(|choice| choice.ticked)
            .map(|choice| choice.id)
            .collect();
        let query = Query::new(&format!("choose:{}", source.key()));
        Self {
            source,
            query,
            on: Selection::new(),
            drawn: Vec::new(),
            ticked,
            listed: None,
            page: 1,
            hosted: None,
            tab: 0,
            boosts: std::collections::HashMap::new(),
            all,
        }
    }

    /// Reads again how much each row was picked here.
    fn read_boosts(&mut self, manager: &Manager<A>) {
        let now = i3tui_core::usage::now_ms();
        self.boosts = manager
            .model()
            .pick_use
            .get(self.query.what())
            .map(|book| {
                book.0
                    .iter()
                    .map(|(id, usage)| (id.clone(), super::fuzzy::boost_of(usage.score_at(now))))
                    .collect()
            })
            .unwrap_or_default();
    }

    /// `choices` as rows: ticked or not where it picks several, the
    /// letters the search matched coloured.
    fn labelled(&self, choices: &[Choice]) -> Vec<Row> {
        let several = self.source.several();
        let query = self.query.text().trim().to_owned();
        choices
            .iter()
            .map(|choice| {
                let tick = if !several {
                    ""
                } else if self.ticked.contains(&choice.id) {
                    "[x] "
                } else {
                    "[ ] "
                };
                let label = format!("{tick}{}", choice.label);
                let Row { label, hits, .. } = Row::matched(label, "", &query);
                Row {
                    label,
                    hits,
                    note: choice.note.clone(),
                    tone: choice.tone,
                    chip: choice.chip.clone(),
                }
            })
            .collect()
    }

    /// What each of `choices` is, and the `+ add …` row after them when
    /// it is offered.
    fn keys(&self, choices: &[Choice]) -> Vec<On> {
        let mut keys: Vec<On> = choices
            .iter()
            .map(|choice| On::Id(choice.id.clone()))
            .collect();
        if self.offers_add() {
            keys.push(On::Add);
        }
        keys
    }

    /// The row on among `choices`, found again by what it is.
    fn resolve(&mut self, choices: &[Choice]) -> Option<usize> {
        let keys = self.keys(choices);
        self.on.resolve(keys.len(), |at| keys.get(at))
    }

    /// Whether the row at `on` is a pane, shown as it draws.
    fn shows_pane(&mut self, choices: &[Choice], on: usize) -> bool {
        choices
            .get(on)
            .is_some_and(|choice| self.source.preview_pane(&choice.id).is_some())
    }

    /// The rows for what is typed now.
    /// The source matches; with nothing typed the most picked first, the
    /// rest in the source's own order, as every finder ranks. Picks are
    /// counted by a row's label, what it is: a finder whose ids are the
    /// rows' places, made anew each time it opens, ranks the same things.
    fn rows(&mut self) -> Vec<Choice> {
        let mut rows = self.source.rows(self.query.text());
        if self.query.is_empty() && !self.boosts.is_empty() {
            let boost = |choice: &Choice| self.boosts.get(&choice.label).copied().unwrap_or(0.0);
            rows.sort_by(|a, b| boost(b).total_cmp(&boost(a)));
        }
        rows
    }

    /// Whether the dropdown offers `+ add …` below its `count` rows.
    fn offers_add(&self) -> bool {
        self.source.anchor().is_some()
            && self.source.can_create()
            && !self.query.text().trim().is_empty()
    }

    /// Whether the selection is on the `+ add …` row.
    fn on_add(&self) -> bool {
        self.offers_add() && self.on.key() == Some(&On::Add)
    }

    /// The dropdown at `cell`: what is typed in the cell, the rows under
    /// it (above when there is no room below), as wide as the column
    /// within 24 to 40 cells, eight rows at most.
    fn draw_dropdown(
        &mut self,
        cell: Rect,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Position {
        let several = self.source.several();
        let choices = self.rows();
        let on = self.resolve(&choices).unwrap_or(0);
        self.drawn = self.keys(&choices);
        let mut rows: Vec<Row> = choices
            .into_iter()
            .map(|choice| {
                let tick = if several && self.ticked.contains(&choice.id) {
                    "✓ "
                } else if several {
                    "  "
                } else {
                    ""
                };
                Row {
                    tone: choice.tone,
                    chip: choice.chip,
                    ..Row::new(format!("{tick}{}", choice.label), choice.note)
                }
            })
            .collect();
        let count = rows.len();
        if self.offers_add() {
            rows.push(Row::new(
                format!("+ add “{}”", self.query.text().trim()),
                String::new(),
            ));
        }
        if rows.is_empty() {
            rows.push(Row::new("nothing matches", String::new()));
        }
        let tiling = screen.tiling;
        let width = cell.width.clamp(24, 40).min(tiling.width);
        let shown = u16::try_from(rows.len())
            .unwrap_or(u16::MAX)
            .min(Self::DROP);
        let height = shown + 2;
        let room_below = (tiling.y + tiling.height).saturating_sub(cell.y + 1);
        let y = if room_below >= height {
            cell.y + 1
        } else {
            cell.y.saturating_sub(height).max(tiling.y)
        };
        let x = cell.x.min((tiling.x + tiling.width).saturating_sub(width));
        let area = buf.place(Rect::new(x, y, width, height.min(tiling.height)));
        let cell = buf.place(cell);
        buf.typing(cell);
        crate::text::clear(buf, area);
        let block = ratatui::widgets::Block::bordered()
            .border_set(theme.lines())
            .border_style(Theme::coloured(theme.focused))
            .style(theme.plain());
        let inner = block.inner(area);
        ratatui::widgets::Widget::render(block, area, buf);
        // The rows in view, the selection kept in it.
        // As many as the box holds: on a short screen fewer than `shown`.
        let fits = usize::from(shown.min(inner.height)).max(1);
        let first = list::in_sight(
            self.listed.map_or(0, |listed| listed.start()),
            on,
            rows.len(),
            fits,
        );
        let view: Vec<Row> = rows.into_iter().skip(first).take(fits).collect();
        // Nothing matches: said once, dim, not a row to pick.
        if count == 0 && !self.offers_add() {
            list::line(" nothing matches", inner, theme.dim(), buf);
        } else {
            list::draw(&view, Some(on - first), 0, inner, theme, buf);
            buf.rows(inner, first, first + view.len(), Some(on));
        }
        self.listed = Some(Listed::new(inner, first, Order::Down));
        // What is typed, in the cell itself.
        crate::text::clear(buf, cell);
        buf.set_style(cell, theme.plain());
        let typed = CellStr::new(self.query.text()).fit(usize::from(cell.width));
        crate::text::put(
            buf,
            cell.x,
            cell.y,
            typed,
            usize::from(cell.width),
            theme.plain(),
        );
        let at = cell.x
            + i3tui_text::cells::width(self.query.split().0)
                .get()
                .min(cell.width.saturating_sub(1));
        Position::new(at, cell.y)
    }
}

impl<A: App> Chooser<A> {
    /// On the row drawn `row`th, whatever came or went since.
    fn click_row(&mut self, row: usize) {
        if let Some(key) = self.drawn.get(row) {
            self.on.select_key(key.clone(), row);
        }
    }
}

/// What a command a source gave comes to: one of i3tui's runs, any other
/// goes to the host.
fn run<A: App>(outcome: Outcome<A>, manager: &mut Manager<A>) -> Flow {
    match outcome {
        Outcome::Handled | Outcome::Ignored => Flow::Stay,
        Outcome::Run(command) => Flow::Run(command),
        other => {
            manager.follow_outcome(other);
            Flow::Close
        }
    }
}

impl<A: App> Overlay<A> for Chooser<A> {
    fn line_state(&self, manager: &Manager<A>) -> Option<super::typed::LineState> {
        Some(self.query.state(manager))
    }

    fn kind(&self) -> &'static str {
        "chooser"
    }

    fn chooses(&self) -> Option<String> {
        Some(self.source.key())
    }

    fn pane(&self) -> Option<crate::tree::PaneId> {
        None
    }

    /// It answers the pane that asked through the host, which is told
    /// either way: nothing here to close it with.
    fn closes_with(&self) -> Option<crate::tree::PaneId> {
        None
    }

    fn takes_paste(&self) -> bool {
        true
    }

    fn key(&mut self, chord: Chord, manager: &mut Manager<A>) -> Flow {
        self.read_boosts(manager);
        let rows = self.rows();
        let at = self.resolve(&rows);
        match (chord.key, chord.ctrl) {
            (Key::Esc, _) => return Flow::Close,
            // Alt+Enter, not Ctrl+a: that is the line's start, as in
            // every other line typed in.
            // `$mod` is Alt by default, read as `$mod+Return`.
            (Key::Enter, _) if chord.alt || chord.modifier => {
                self.query.remember(manager);
                let text = self.query.text().to_owned();
                let made = self.source.create(&text);
                return run(made, manager);
            }
            // The dropdown's last row: add one named by what is typed; or
            // nothing matches what is typed, in a list that makes one.
            (Key::Enter, _)
                if self.on_add()
                    || (rows.is_empty()
                        && self.ticked.is_empty()
                        && self.source.can_create()
                        && !self.query.text().trim().is_empty()) =>
            {
                self.query.remember(manager);
                let text = self.query.text().to_owned();
                let made = self.source.create(&text);
                return run(made, manager);
            }
            (Key::Enter, _) => {
                self.query.remember(manager);
                let picks = if self.source.several()
                    && !(self.ticked.is_empty() && self.source.row_when_none_ticked())
                {
                    self.ticked.clone()
                } else {
                    at.and_then(|at| rows.get(at))
                        .map(|choice| vec![choice.id.clone()])
                        .unwrap_or_default()
                };
                if picks.is_empty() && !self.source.several() {
                    return Flow::Close;
                }
                // A ticked row what is typed now hides is still picked.
                let hidden = if picks
                    .iter()
                    .any(|id| !rows.iter().any(|choice| &choice.id == id))
                {
                    self.source.rows("")
                } else {
                    Vec::new()
                };
                for id in &picks {
                    if let Some(choice) = rows.iter().chain(&hidden).find(|choice| &choice.id == id)
                    {
                        manager.picked(self.query.what(), &choice.label);
                    }
                }
                let picked = self.source.pick(picks);
                return match run(picked, manager) {
                    Flow::Stay => Flow::Close,
                    flow => flow,
                };
            }
            // Tab and Shift+Tab: the next tab, the one before.
            (Key::Tab, false) if !self.source.several() && !self.source.tabs().is_empty() => {
                let count = self.source.tabs().len();
                self.tab = if chord.shift {
                    (self.tab + count - 1) % count
                } else {
                    (self.tab + 1) % count
                };
                self.source.set_tab(self.tab);
                self.on.clear();
                return Flow::Stay;
            }
            (Key::Tab, false) if self.source.several() => {
                if let Some(choice) = at.and_then(|at| rows.get(at)) {
                    if let Some(at) = self.ticked.iter().position(|id| *id == choice.id) {
                        self.ticked.remove(at);
                    } else {
                        self.ticked.push(choice.id.clone());
                    }
                }
                return Flow::Stay;
            }
            (Key::Char('t'), true) => {
                let text = self.query.text().to_owned();
                let more = self.source.more(&text);
                return run(more, manager);
            }
            _ => {}
        }
        // Tab is a tick here, never a step. Drawn from the bottom up, up is
        // to the rows after this one.
        let order = self.listed.map_or(Order::Up, |listed| listed.order());
        let nav = telescope::nav(chord, order);
        let keys = self.keys(&rows);
        if chord.key != Key::Tab
            && let Some(on) = nav.and_then(|nav| {
                let page = self.listed.map_or(self.page, |listed| listed.page());
                nav.moved(at.unwrap_or(0), keys.len(), page)
            })
        {
            self.on.select(on, keys.len(), |at| keys.get(at));
        } else if self.query.edit(chord, manager) {
            self.on.clear();
        }
        Flow::Stay
    }

    fn draw(
        &mut self,
        manager: &Manager<A>,
        screen: &Screen,
        theme: &Theme,
        buf: &mut Canvas<'_>,
    ) -> Option<Position> {
        self.read_boosts(manager);
        if let Some(cell) = self.source.anchor() {
            return Some(self.draw_dropdown(cell, screen, theme, buf));
        }
        let several = self.source.several();
        let choices = self.rows();
        let rows = self.labelled(&choices);
        let on = self.resolve(&choices).unwrap_or(0);
        self.drawn = self.keys(&choices);
        let tabs = self.source.tabs();
        let lines = choices
            .get(on)
            .map(|choice| choice.id.clone())
            .map(|id| self.source.preview(&id))
            .unwrap_or_default();
        let preview_title = self.source.preview_title();
        let preview = match &manager.shot {
            Some(shot) if !lines.is_empty() && self.shows_pane(&choices, on) => {
                Some(Preview::Shot(preview_title, shot.clone()))
            }
            _ if lines.is_empty() => None,
            _ => Some(Preview::Lines(preview_title, lines)),
        };
        let title = tabs
            .get(self.tab)
            .cloned()
            .unwrap_or_else(|| self.source.title());
        // A list that makes one says how, while a name is typed.
        let typed = self.query.text().trim();
        let foot = (self.source.can_create() && !typed.is_empty()).then(|| {
            let key = manager.show_chord(Chord {
                modifier: true,
                ..Chord::plain(Key::Enter)
            });
            format!("{key} makes “{typed}”")
        });
        let total = self.source.total().unwrap_or(self.all.max(rows.len()));
        let rows: Vec<FinderRow> = rows
            .into_iter()
            .map(|row| FinderRow {
                text: row.label,
                hits: row.hits,
                detail: row.note,
                chip: (!row.chip.is_empty()).then(|| (row.chip, variant_of(row.tone))),
                variant: None,
            })
            .collect();
        let view = FinderView {
            title,
            hint: if several { "Tab ticks" } else { "" }.to_owned(),
            query: self.query.text().to_owned(),
            cursor: i3tui_text::cells::width(self.query.split().0).count(),
            rows,
            on,
            total,
            tabs,
            tab: self.tab,
            preview,
            order: Order::Up,
            foot,
        };
        let area = buf.place(crate::layout::floating(screen.whole()));
        // The results' rows: less the prompt, the tabs, the foot and the
        // frames.
        let below = if view.tabs.is_empty() { 0 } else { 2 } + u16::from(view.foot.is_some());
        self.page = usize::from(area.height.saturating_sub(3 + 2 + below)).max(1);
        let smooth = manager.smooth();
        let hosted = match &mut self.hosted {
            Some(hosted) => {
                hosted.set(view);
                hosted
            }
            None => self
                .hosted
                .insert(Hosted::new(FinderView::tree, view).opaque()),
        };
        hosted.draw(area, theme, smooth, buf);
        let cursor = hosted.cursor()?;
        buf.typing(Rect::new(area.x, cursor.y, area.width, 1));
        Some(cursor)
    }

    fn chip(&self) -> &'static str {
        "CHOOSE"
    }

    fn preview_pane(&mut self) -> Option<u32> {
        if self.source.anchor().is_some() {
            return None;
        }
        let choices = self.rows();
        let at = self.resolve(&choices)?;
        let id = choices.get(at)?.id.clone();
        self.source.preview_pane(&id)
    }

    fn stale(&self) -> bool {
        self.source.stale()
    }

    /// As a finder, the mouse goes to its components: a click on a row
    /// picks it, as Enter on it (ticks it, as Tab, where it picks
    /// several), the wheel moves the row on, a click on a tab shows it,
    /// a click off it closes it. The dropdown takes clicks as before.
    fn mouse(
        &mut self,
        mouse: ratatui::crossterm::event::MouseEvent,
        manager: &mut Manager<A>,
    ) -> Option<Flow> {
        use ratatui::crossterm::event::{MouseButton, MouseEventKind};
        if self.source.anchor().is_some() {
            return None;
        }
        let said = self.hosted.as_mut().and_then(|hosted| hosted.mouse(mouse));
        let Some(said) = said else {
            return Some(match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    self.key(Chord::plain(Key::Esc), manager)
                }
                _ => Flow::Stay,
            });
        };
        for said in said {
            match said {
                Said::Pick(row) => {
                    self.click_row(row);
                    let key = if self.source.several() {
                        Key::Tab
                    } else {
                        Key::Enter
                    };
                    return Some(self.key(Chord::plain(key), manager));
                }
                Said::On(row) => self.click_row(row),
                Said::Tab(at) => {
                    self.tab = at;
                    self.source.set_tab(at);
                    self.on.clear();
                }
            }
        }
        Some(Flow::Stay)
    }

    /// A click on a row picks it, as Enter on it; one outside closes.
    fn click(&mut self, spot: Option<Spot>, manager: &mut Manager<A>) -> Flow {
        match telescope::Click::of(spot) {
            // Where it picks several, a click ticks the row as Tab does.
            telescope::Click::Row(row) if self.source.several() => {
                self.click_row(row);
                self.key(Chord::plain(Key::Tab), manager)
            }
            telescope::Click::Row(row) => {
                self.click_row(row);
                self.key(Chord::plain(Key::Enter), manager)
            }
            telescope::Click::Inside => Flow::Stay,
            telescope::Click::Outside => self.key(Chord::plain(Key::Esc), manager),
        }
    }
}

/// A tone as a chip's variant.
const fn variant_of(tone: crate::component::Tone) -> i3tui_theme::Variant {
    use crate::component::Tone;
    use i3tui_theme::Variant;
    match tone {
        Tone::Plain => Variant::Secondary,
        Tone::Ok => Variant::Success,
        Tone::Warning => Variant::Warning,
        Tone::Danger => Variant::Danger,
    }
}
