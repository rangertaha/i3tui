//! What every component fed by a source shares: the source named in code
//! or in its config section, its badge, and where its events go back to.

use std::future::poll_fn;
use std::pin::Pin;
use std::task::Poll;

use chrono::NaiveDateTime;
use futures_core::Stream as _;
use i3tui_config::{Config, UseConfig};
use i3tui_kernel::{Children, Cx, Element, Layout, Limits, Size, Stack, Stream};
use i3tui_rows::Row;
use i3tui_runtime::{Runtime, SourceRef, Subscription, unit_of};
use ratatui_core::layout::Rect;
use serde_json::{Value, json};

use crate::SourceBadge;
use crate::card::Border;
use crate::rows::{Feed, Taps, use_feed};

/// The feed a component reads: a source given in code wins, then
/// `source = "…"` in its config section `[components.<id>]`, then the
/// rows or reader the code gave. The config's source is only taken when
/// the code gave no data of its own, so data set in code still works. A
/// source is registered as `id`'s when there's one. It's a hook, call it
/// at the top of a render.
pub(crate) fn use_source(cx: &mut Cx, feed: &Feed, id: Option<&str>) -> Feed {
    let from_config = match id {
        // The provider above never comes or goes, so the select is
        // always there or always not.
        Some(id) if cx.use_config_setter().is_some() => {
            let id = id.to_owned();
            cx.use_context_select(move |config: &Config| {
                config
                    .setting::<String>(&id, "source")
                    .and_then(Result::ok)
                    .filter(|name| !name.trim().is_empty())
            })
        }
        _ => None,
    };
    match feed {
        Feed::Source(source) => Feed::Source(source.clone().user(id)),
        Feed::Rows(rows) if rows.is_empty() => match from_config {
            Some(name) => match Feed::source(name) {
                Feed::Source(source) => Feed::Source(source.user(id)),
                other => other,
            },
            None => feed.clone(),
        },
        _ => feed.clone(),
    }
}

/// The source events go back to: `to` when it's given, else the source
/// the component is fed by. `None` with neither, or no runtime above.
pub(crate) fn events_to(cx: &mut Cx, feed: &Feed, to: Option<&str>) -> Option<SourceRef> {
    let runtime = cx.use_context::<Runtime>()?;
    let name = to.or_else(|| feed.source_name())?;
    Some(runtime.source(name))
}

/// The lines of the runtime's sources `names` that came since the last
/// frame, each with the place in `names` of the one it came on, as JSON
/// with its topic taken out. For a component that reads a source's own
/// lines, not rows: an event, an answer. Nothing with no runtime above.
/// It's registered as `user`'s, else its path's, use of each unit. It's
/// a hook, call it at the top of a render.
pub(crate) fn use_source_lines(
    cx: &mut Cx,
    names: &[String],
    user: Option<&str>,
) -> Vec<(usize, Value)> {
    let runtime = cx.use_context::<Runtime>();
    let (sender, batch) = cx.use_stream::<(usize, Value)>(Stream::default());
    let user = user.map_or_else(|| cx.path().to_owned(), str::to_owned);
    let units: Vec<String> = names.iter().map(|n| unit_of(n).to_owned()).collect();
    // The units panel says who uses each unit.
    cx.use_effect((runtime.clone(), units, user), |(runtime, units, user)| {
        let registered = runtime.clone().map(|rt| {
            let mut units = units.clone();
            units.sort();
            units.dedup();
            for unit in &units {
                rt.register_user(unit, user);
            }
            (rt, units, user.clone())
        });
        move || {
            if let Some((rt, units, user)) = registered {
                for unit in &units {
                    rt.unregister_user(unit, &user);
                }
            }
        }
    });
    let _ = cx.use_task((names.to_vec(), runtime), move |(names, runtime)| {
        let mut subs: Vec<Subscription> = runtime
            .iter()
            .flat_map(|rt| names.iter().map(|name| rt.source(name).subscribe()))
            .collect();
        async move {
            if subs.is_empty() {
                return;
            }
            loop {
                let next = poll_fn(|cx| {
                    for (at, sub) in subs.iter_mut().enumerate() {
                        if let Poll::Ready(item) = Pin::new(sub).poll_next(cx) {
                            return Poll::Ready(item.map(|item| (at, item)));
                        }
                    }
                    Poll::Pending
                })
                .await;
                let Some((at, item)) = next else {
                    break;
                };
                let Some(Ok(line)) = subs[at].read(item) else {
                    continue;
                };
                if sender.send((at, line)).is_err() {
                    break;
                }
            }
        }
    });
    batch
}

/// `body` with a [`SourceBadge`] when it's fed by a source, as it is
/// when it isn't. `border` is the component's own, `None` when it never
/// draws lines. The badge never covers what the body draws:
/// - on the body's own lines, in the top right corner
/// - inside a card that draws the lines, on the card's bottom line
/// - with no lines at all, on a line of its own above the body, or
///   beside a body one line high
///
/// It's a hook, call it once each render.
pub fn with_badge(cx: &mut Cx, body: Element, feed: &Feed, border: Option<Border>) -> Element {
    let in_card = crate::card::in_card(cx);
    let (framed, card) = (in_card.framed, in_card.badge);
    let lined = match border {
        Some(Border::Auto) if framed => false,
        Some(b) => b.glyphs().is_some(),
        None => false,
    };
    let unit = feed.source_name().map(|name| unit_of(name).to_owned());
    let card = card.filter(|_| !lined);
    let handed = card.as_ref().and(unit.clone());
    cx.use_effect((card.clone(), handed), |(card, unit)| {
        let handed = card.clone().zip(unit.clone());
        if let Some((card, unit)) = &handed {
            card.call((unit.clone(), true));
        }
        move || {
            if let Some((card, unit)) = handed {
                card.call((unit, false));
            }
        }
    });
    let Some(unit) = unit else {
        return body;
    };
    if card.is_some() {
        return body;
    }
    Element::from(Stack::new().child(body).child(SourceBadge::new(unit))).layout(Corner { lined })
}

/// Where a chart's data comes from when it isn't given in code: a feed,
/// a source, or its config section's `source`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sourcing {
    /// The feed given in code.
    pub feed: Option<Feed>,
    /// Its id, whose config section may name a source.
    pub id: Option<String>,
}

impl Sourcing {
    /// Whether it reads rows at all.
    #[must_use]
    pub const fn on(&self) -> bool {
        self.feed.is_some() || self.id.is_some()
    }
}

/// Feeds a chart from `sourcing` and hands its rows, in the order they
/// came, to `f`. Gives the feed it read, for the badge. It's a hook, call
/// it at the top of a render.
pub fn use_fed_rows<T>(
    cx: &mut Cx,
    sourcing: &Sourcing,
    f: impl FnOnce(&[&Row]) -> T,
) -> (Feed, T) {
    let given = sourcing.feed.clone().unwrap_or_else(|| Feed::rows([]));
    let resolved = use_source(cx, &given, sourcing.id.as_deref());
    // Any row reads: its cells are kept whatever the columns say.
    let shared = use_feed(
        cx,
        &resolved,
        Some(&json!({"columns": []})),
        Stream::default(),
        &Taps::default(),
    );
    let mut state = shared.borrow_mut();
    let _ = state.model.take_touched();
    let len = state.model.len();
    let rows = state.model.rows(0, len);
    let out = f(&rows);
    drop(state);
    (resolved, out)
}

/// A cell as a number, as the row parser reads it: a JSON number, or
/// text that reads as one.
#[must_use]
pub fn number(cell: Option<&Value>) -> Option<i3tui_rows::num::Finite> {
    cell.and_then(i3tui_rows::number_of)
}

/// A cell as a time on the clock in `zone`: `2026-12-19T14:30:05`, with
/// a space in place of the `T` if you like, taken as it is; one with its
/// offset (`…Z`, `…+02:00`), or seconds since 1970, as the clock reads it
/// in `zone`.
#[must_use]
pub fn time(cell: Option<&Value>, zone: i3tui_theme::Zone) -> Option<NaiveDateTime> {
    match cell? {
        Value::String(text) => {
            let text = text.trim();
            ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f"]
                .iter()
                .find_map(|format| NaiveDateTime::parse_from_str(text, format).ok())
                .or_else(|| {
                    let millis = text
                        .contains(['T', 't', ' '])
                        .then(|| i3tui_rows::calendar::parse_instant(text))??;
                    zone.wall(millis)
                })
        }
        Value::Number(n) => {
            let secs = n.as_f64()?;
            #[allow(clippy::cast_possible_truncation)]
            let whole = secs.floor() as i64;
            zone.wall(whole.checked_mul(1000)?)
        }
        _ => None,
    }
}

/// Where the badge goes beside its body. On the body's own top line, a
/// cell in from the right, when the body draws lines. Else on a line of
/// its own above the body, or beside a body one line high.
struct Corner {
    lined: bool,
}

impl Corner {
    /// The badge's width in `width`, leaving a cell either side.
    fn badge(children: &mut Children<'_>, width: u16) -> u16 {
        let one = Size { width, height: 1 };
        let wanted = children.measure(
            1,
            Limits {
                min: Size::default(),
                max: one,
            },
        );
        wanted.width.min(width.saturating_sub(2))
    }
}

impl Layout for Corner {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        if children.is_empty() {
            return Size::default();
        }
        if self.lined || children.len() < 2 || limits.max.height <= 1 {
            return children.measure(0, limits);
        }
        let below = Limits {
            min: Size {
                width: limits.min.width,
                height: limits.min.height.saturating_sub(1),
            },
            max: Size {
                width: limits.max.width,
                height: limits.max.height - 1,
            },
        };
        let body = children.measure(0, below);
        let w = Self::badge(children, limits.max.width);
        limits.clamp(Size {
            width: body.width.max(w + 2),
            height: body.height.saturating_add(1),
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(area);
        if children.len() < 2 {
            return;
        }
        let w = Self::badge(children, area.width);
        let x = area.right().saturating_sub(w + 1);
        if area.height <= 1 {
            out[0].width = area.width.saturating_sub(w + 1);
        } else if !self.lined {
            out[0].y += 1;
            out[0].height -= 1;
        }
        out.push(Rect::new(x, area.y, w, area.height.min(1)));
        for _ in 2..children.len() {
            out.push(Rect::new(area.x, area.y, 0, 0));
        }
    }
}

#[cfg(test)]
pub(crate) use tests::{Ghost, hidden};

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use std::cell::Cell;
    use std::time::Duration;

    use i3tui_kernel::testing::TestApp;
    use i3tui_kernel::{Canvas, Draw, DrawCx, Element, KeyCode, Limits, Provider, Size, leaf};
    use i3tui_runtime::{Plugin, PluginCx, Runtime};
    use serde_json::{Value, json};

    use crate::{
        Border, Candles, Card, Chart, Column, Feed, Ladder, List, OrderTicket, Sparks, StreamTable,
    };

    thread_local! {
        static HIDDEN: Cell<bool> = const { Cell::new(false) };
    }

    /// Whether badges draw nothing in their place, for the guard below.
    pub(crate) fn hidden() -> bool {
        HIDDEN.with(Cell::get)
    }

    /// A badge's room with nothing drawn in it.
    #[derive(Clone, Copy, PartialEq)]
    pub(crate) struct Ghost(pub(crate) u16);

    impl Draw for Ghost {
        fn draw(&self, _c: &mut Canvas<'_>, _: &DrawCx) {}

        fn measure(&self, limits: Limits) -> Size {
            limits.clamp(Size {
                width: self.0,
                height: 1,
            })
        }
    }

    impl From<Ghost> for Element {
        fn from(ghost: Ghost) -> Self {
            // Focusable as the chip is, so Tab lands the same way.
            leaf(ghost).focusable(true)
        }
    }

    struct Book(Vec<Value>);

    impl Plugin for Book {
        fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
            for line in &self.0 {
                cx.emit(line);
            }
            Ok(())
        }
    }

    fn book() -> Vec<Value> {
        vec![json!({"rows": [
            {"key": "tick", "side": "tick", "price": 0.01},
            {"key": "b1", "side": "bid", "price": 120.62, "size": 300},
            {"key": "a1", "side": "ask", "price": 120.63, "size": 200},
            {"key": "q", "symbol": "NVDA", "bid": 120.62, "ask": 120.63, "last": 120.63, "value": 4.0},
            {"key": "c1", "time": "2026-12-19T14:30:00", "open": 120.0, "high": 121.0, "low": 119.5, "close": 120.6, "volume": 900, "value": 3.0},
            {"key": "c2", "time": "2026-12-19T14:30:05", "open": 120.6, "high": 120.9, "low": 120.1, "close": 120.2, "volume": 400, "value": 5.0},
        ]})]
    }

    /// Every fed component, with lines of its own or none.
    fn fed(source: &str, border: Border) -> Vec<(&'static str, Element)> {
        let columns = || vec![Column::new("Symbol"), Column::number("Last")];
        vec![
            (
                "table",
                StreamTable::new(columns())
                    .source(source)
                    .title("Quotes")
                    .border(border)
                    .into(),
            ),
            (
                "list",
                List::feed(Feed::source(source))
                    .show("key")
                    .title("Watch")
                    .border(border)
                    .into(),
            ),
            (
                "ladder",
                Ladder::new("NVDA").source(source).border(border).into(),
            ),
            (
                "ticket",
                OrderTicket::new("NVDA")
                    .source(source)
                    .border(border)
                    .into(),
            ),
            (
                "candles",
                Candles::new([])
                    .source(source)
                    .title("NVDA 5s")
                    .border(border)
                    .into(),
            ),
            ("chart", Chart::new().source(source).border(border).into()),
            (
                "sparks",
                Sparks::new([]).source(source).label("load").into(),
            ),
        ]
    }

    fn screen(rt: &Runtime, el: Element, (w, h): (u16, u16), focus: bool, hide: bool) -> String {
        HIDDEN.with(|c| c.set(hide));
        let root: Element = Provider::new(rt.clone()).child(el).into();
        let mut t = TestApp::new(root).size(w, h);
        for _ in 0..20 {
            t.frame();
            std::thread::sleep(Duration::from_millis(2));
        }
        if focus {
            t.press(KeyCode::Tab);
        }
        for _ in 0..5 {
            t.frame();
        }
        HIDDEN.with(|c| c.set(false));
        t.screen()
    }

    fn quiet(c: char) -> bool {
        c == ' ' || ('\u{2500}'..='\u{257f}').contains(&c)
    }

    /// The badge sits only where the body drew nothing but blanks or
    /// lines, with a blank or a line before it: it never covers a key
    /// hint, a title, a legend or a row.
    #[test]
    fn a_badge_never_covers_what_its_component_draws() {
        let rt = Runtime::new();
        rt.add_source("market", "rust:market").unwrap();
        rt.plugin("market", Book(book()));
        rt.launch();
        let mut bad = Vec::new();
        for source in ["market", "nowhere"] {
            for wrap in ["alone", "card", "bare"] {
                for size in [(24, 8), (40, 12), (80, 14), (160, 20), (40, 1), (40, 3)] {
                    for focus in [false, true] {
                        let border = if wrap == "bare" {
                            Border::None
                        } else {
                            Border::Auto
                        };
                        let make = |i: usize| {
                            let (name, el) = fed(source, border).swap_remove(i);
                            let el = if wrap == "card" {
                                Card::new().padding(0, 0).title(name).child(el).into()
                            } else {
                                el
                            };
                            (name, el)
                        };
                        for i in 0..7 {
                            let (name, el) = make(i);
                            let shown = screen(&rt, el, size, focus, false);
                            let (_, el) = make(i);
                            let blank = screen(&rt, el, size, focus, true);
                            let case = format!("{name} {source} {wrap} {size:?} focus {focus}");
                            if let Err(why) = check(&shown, &blank) {
                                bad.push(format!("{case}: {why}\n{shown}\n--- without\n{blank}"));
                            }
                        }
                    }
                }
            }
        }
        rt.stop_all();
        assert!(bad.is_empty(), "{} cases:\n{}", bad.len(), bad.join("\n\n"));
    }

    #[test]
    fn the_widest_badge_fits_the_room_titles_keep() {
        use i3tui_runtime::Link;
        for link in [Link::Live, Link::Restarting, Link::Disconnected] {
            assert!(i3tui_text::cells::width(link.word()).get() + 2 <= crate::units::BADGE_MOST);
        }
    }

    /// The cells `shown` changed from `blank` were quiet there, in one
    /// run on one line, with a quiet cell before it.
    fn check(shown: &str, blank: &str) -> Result<(), String> {
        let rows = |s: &str| -> Vec<Vec<char>> { s.lines().map(|l| l.chars().collect()).collect() };
        let (a, b) = (rows(shown), rows(blank));
        let at = |rows: &[Vec<char>], y: usize, x: usize| {
            rows.get(y).and_then(|r| r.get(x)).copied().unwrap_or(' ')
        };
        let height = a.len().max(b.len());
        let mut changed = Vec::new();
        for y in 0..height {
            let width = a
                .get(y)
                .map_or(0, Vec::len)
                .max(b.get(y).map_or(0, Vec::len));
            for x in 0..width {
                if at(&a, y, x) != at(&b, y, x) {
                    changed.push((y, x));
                }
            }
        }
        let Some(&(y, first)) = changed.first() else {
            return Ok(());
        };
        if changed.iter().any(|&(cy, _)| cy != y) {
            return Err(format!("changes on more than one line: {changed:?}"));
        }
        if let Some(&(_, x)) = changed.iter().find(|&&(_, x)| !quiet(at(&b, y, x))) {
            return Err(format!("covers {:?} at {x},{y}", at(&b, y, x)));
        }
        if first > 0 && !quiet(at(&b, y, first - 1)) {
            return Err(format!(
                "touches {:?} at {},{y}",
                at(&b, y, first - 1),
                first - 1
            ));
        }
        Ok(())
    }
}
