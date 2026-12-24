//! Treemap: tiles sized by a weight and coloured by a signed change,
//! grouped, with drilling into a group. See docs/components/treemap.md.
//!
//! Tiles are rows in `StreamTable`'s change format, fed the same way, so a live
//! source upserts them by key. The layout is made again only when a
//! weight, a key or the size changes. A change that only moves a tile's
//! colour repaints it where it is.

use std::io::Read;
use std::rc::Rc;

use futures_core::Stream;
use i3tui_fdc3::{Channel, Context};
use i3tui_kernel::{Coalesce, Element, KeyAction, element};
use serde_json::{Value, json};

use i3tui_rows::num::Finite;

use crate::base::{Common, common_options};
use crate::card::Border;
use crate::plot::Broadcast;
use crate::rows::{Feed, on_channel};
use crate::table::Colours;

/// The change at each step of the colours, in percent: under `flat` is
/// the flat shade, then a step past each of `steps`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    flat: Finite,
    steps: [Finite; 3],
}

impl Scale {
    /// Flat under `flat`, then darkest to brightest past each of `steps`.
    /// A NaN is 0 and an infinity the largest finite number.
    #[must_use]
    pub const fn new(flat: f64, steps: [f64; 3]) -> Self {
        let [a, b, c] = steps;
        Self {
            flat: Finite::lossy(flat),
            steps: [Finite::lossy(a), Finite::lossy(b), Finite::lossy(c)],
        }
    }

    /// 0 for flat or none, else 1 to 4, darkest to brightest.
    fn step(&self, change: Option<Finite>) -> usize {
        let Some(size) = change.map(Finite::abs) else {
            return 0;
        };
        if size < self.flat {
            return 0;
        }
        1 + self.steps.iter().filter(|s| size >= **s).count()
    }
}

impl Default for Scale {
    fn default() -> Self {
        Self::new(0.25, [1.0, 2.0, 3.0])
    }
}

/// The cursor moved to a tile. One a frame, the latest.
#[derive(Clone, Debug, PartialEq)]
pub struct TileSelected {
    /// The tile's key.
    pub key: String,
    /// The context it goes out as.
    pub context: Option<Value>,
}

impl Coalesce for TileSelected {}

/// A tile was picked, with `Enter` or a click.
#[derive(Clone, Debug, PartialEq)]
pub struct TilePicked {
    /// The tile's key.
    pub key: String,
    /// The context it goes out as.
    pub context: Option<Value>,
}

/// You drilled into a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupOpened {
    /// The group.
    pub group: String,
    /// Where you are now, the treemap's name first.
    pub path: Vec<String>,
}

/// You went back up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupClosed {
    /// Where you are now.
    pub path: Vec<String>,
}

type Pick<T, R> = Option<Rc<dyn Fn(&T) -> R>>;

/// Tiles sized by a weight and coloured by a change, from items in code
/// or a live feed.
pub struct Treemap<T = Value> {
    items: Vec<T>,
    weight: Pick<T, f64>,
    change: Pick<T, f64>,
    label: Pick<T, String>,
    name: Pick<T, String>,
    group: Pick<T, String>,
    context: Pick<T, Context>,
    props: Props,
    channel: Option<Channel>,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    feed: Feed,
    title: Option<String>,
    scale: Scale,
    colours: Colours,
    min_tile: (u16, u16),
    broadcast: Broadcast,
    border: Border,
}

impl Treemap<Value> {
    /// What it does from the keyboard, and with which keys.
    pub const KEYS: &'static [KeyAction] = &[
        KeyAction::new("left", &["h", "Left"], "the tile to the left"),
        KeyAction::new("down", &["j", "Down"], "the tile below"),
        KeyAction::new("up", &["k", "Up"], "the tile above"),
        KeyAction::new("right", &["l", "Right"], "the tile to the right"),
        KeyAction::new("first", &["g g"], "the first tile"),
        KeyAction::new("smallest", &["G"], "the smallest tile"),
        KeyAction::new("pick", &["Enter"], "pick the tile"),
        KeyAction::new("drill", &["d"], "into the tile's group"),
        KeyAction::new("up-level", &["u", "Backspace"], "back out of the group"),
        KeyAction::new("search", &["/"], "search the tiles"),
        KeyAction::new("next-match", &["n"], "the next match"),
        KeyAction::new("prev-match", &["N"], "the match before"),
        KeyAction::new("clear", &["Esc"], "clear the search"),
    ];

    /// Tiles from a feed, in `StreamTable`'s change format: rows with a `key`, a
    /// `label`, a `name`, a `group`, a `weight` and a `change`.
    #[must_use]
    pub fn feed(feed: Feed) -> Self {
        let mut map = Self::new(Vec::new());
        map.props.feed = feed;
        map
    }

    /// Tiles from JSON lines, one change a line.
    #[must_use]
    pub fn json_lines(reader: impl Read + Send + 'static) -> Self {
        Self::feed(Feed::json_lines(reader))
    }

    /// Tiles from a stream of changes.
    #[must_use]
    pub fn stream(stream: impl Stream<Item = Value> + Send + 'static) -> Self {
        Self::feed(Feed::stream(stream))
    }
}

impl<T: 'static> Treemap<T> {
    /// A tile for each of `items`.
    #[must_use]
    pub fn new(items: impl IntoIterator<Item = T>) -> Self {
        Self {
            items: items.into_iter().collect(),
            weight: None,
            change: None,
            label: None,
            name: None,
            group: None,
            context: None,
            props: Props {
                feed: Feed::rows([]),
                title: None,
                scale: Scale::default(),
                colours: Colours::GreenUp,
                min_tile: (6, 2),
                broadcast: Broadcast::OnPick,
                border: Border::Auto,
            },
            channel: None,
            common: Common::default(),
        }
    }

    /// What sizes a tile.
    #[must_use]
    pub fn weight(mut self, f: impl Fn(&T) -> f64 + 'static) -> Self {
        self.weight = Some(Rc::new(f));
        self
    }

    /// The signed change that colours it, in percent.
    #[must_use]
    pub fn change(mut self, f: impl Fn(&T) -> f64 + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }

    /// The tile's short name, and its key. Its place by default.
    #[must_use]
    pub fn label(mut self, f: impl Fn(&T) -> String + 'static) -> Self {
        self.label = Some(Rc::new(f));
        self
    }

    /// The tile's full name, on wide tiles and in the bar.
    #[must_use]
    pub fn name(mut self, f: impl Fn(&T) -> String + 'static) -> Self {
        self.name = Some(Rc::new(f));
        self
    }

    /// Which group a tile is in.
    #[must_use]
    pub fn group(mut self, f: impl Fn(&T) -> String + 'static) -> Self {
        self.group = Some(Rc::new(f));
        self
    }

    /// The context a tile goes out as. An `fdc3.instrument` with the
    /// label as its ticker by default.
    #[must_use]
    pub fn context(mut self, f: impl Fn(&T) -> Context + 'static) -> Self {
        self.context = Some(Rc::new(f));
        self
    }

    /// Its name, first in the path when drilled in.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// The change at each step of the colours.
    #[must_use]
    pub fn scale(mut self, scale: Scale) -> Self {
        self.props.scale = scale;
        self
    }

    /// Which way up and down are drawn. `GreenUp` by default.
    #[must_use]
    pub fn colours(mut self, colours: Colours) -> Self {
        self.props.colours = colours;
        self
    }

    /// The smallest tile that shows its text. Smaller ones fold into
    /// `N more`. 6 by 2 by default.
    #[must_use]
    pub fn min_tile(mut self, width: u16, height: u16) -> Self {
        self.props.min_tile = (width.max(1), height.max(1));
        self
    }

    /// The FDC3 channel tiles go out and come in on.
    #[must_use]
    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = Some(channel);
        self
    }

    /// When a tile goes out on the channel. On pick by default.
    #[must_use]
    pub fn broadcast(mut self, broadcast: Broadcast) -> Self {
        self.props.broadcast = broadcast;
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

/// A tile's context when nobody said one: an instrument.
fn instrument(key: &str, name: &str) -> Value {
    let mut json = json!({"type": "fdc3.instrument", "id": {"ticker": key}});
    if !name.is_empty() {
        json["name"] = json!(name);
    }
    json
}

impl<T: 'static> From<Treemap<T>> for Element {
    fn from(map: Treemap<T>) -> Self {
        let Treemap {
            items,
            weight,
            change,
            label,
            name,
            group,
            context,
            mut props,
            channel,
            common,
        } = map;
        if !items.is_empty() {
            let rows = items.iter().enumerate().map(|(i, item)| {
                let key = label.as_ref().map_or_else(|| i.to_string(), |f| f(item));
                let name = name.as_ref().map(|f| f(item)).unwrap_or_default();
                let context = context
                    .as_ref()
                    .map_or_else(|| instrument(&key, &name), |f| f(item).into_json());
                json!({
                    "key": key,
                    "label": key,
                    "name": name,
                    "group": group.as_ref().map(|f| f(item)),
                    "weight": weight.as_ref().map_or(1.0, |f| f(item)),
                    "change": change.as_ref().map_or(0.0, |f| f(item)),
                    "context": context,
                })
            });
            props.feed = Feed::rows(rows);
        }
        common.apply(on_channel(element(imp::Treemap, props), channel))
    }
}

mod imp {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    use i3tui_fdc3::{Context, same_context};
    use i3tui_kernel::{
        Component, Cx, Element, Handled, KeyCode, KeyEvent, Mods, MouseButton, MouseEvent,
        MouseKind, Stream, leaf,
    };
    use i3tui_layout::Breakpoint;
    use i3tui_rows::num::{self, Finite};
    use i3tui_rows::{Model, Row, Touched};
    use i3tui_theme::{Role, Tone, mix, on};
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Color, Style};
    use serde_json::{Value, json};

    use super::{GroupClosed, GroupOpened, Props, TilePicked, TileSelected, instrument};
    use crate::base::{Skin, TabTo, bold, put};
    use crate::plot::{Boxed, Broadcast, Painted, use_channel};
    use crate::rows::{Taps, use_feed};
    use crate::table::Colours;
    use i3tui_text::cells::width;

    pub(super) struct Treemap;

    /// One tile's data.
    #[derive(Clone, Debug, PartialEq)]
    struct Tile {
        key: String,
        label: String,
        name: String,
        group: String,
        weight: Finite,
        /// None when its row has no number there.
        change: Option<Finite>,
        context: Option<Value>,
    }

    impl Tile {
        fn of(row: &Row) -> Self {
            let text = |k: &str| match row.cells.get(k) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Null) | None => String::new(),
                Some(v) => v.to_string(),
            };
            let number = |k: &str| row.cells.get(k).and_then(i3tui_rows::number_of);
            let label = text("label");
            Self {
                key: row.key.clone(),
                label: if label.is_empty() {
                    row.key.clone()
                } else {
                    label
                },
                name: text("name"),
                group: text("group"),
                weight: number("weight")
                    .filter(|w| *w > Finite::ZERO)
                    .unwrap_or_default(),
                change: number("change"),
                context: row.context.clone(),
            }
        }

        fn context(&self) -> Value {
            self.context
                .clone()
                .unwrap_or_else(|| instrument(&self.key, &self.name))
        }
    }

    /// A rect laid out: a tile by key, `N more` folded from a group, or a
    /// group's band.
    #[derive(Clone, Debug, PartialEq)]
    enum Placed {
        Tile(String, Rect),
        More {
            group: String,
            keys: Vec<String>,
            at: Rect,
        },
        Band(String, Rect),
    }

    /// What's kept between frames: the tiles, the layout and what it was
    /// made for.
    #[derive(Default)]
    struct Kept {
        tiles: HashMap<String, Tile>,
        layout: Vec<Placed>,
        made_for: Option<(Rect, Option<String>, (u16, u16))>,
        stale: bool,
    }

    /// The schema tiles are read with.
    fn schema() -> Value {
        json!({"columns": [
            {"key": "label"}, {"key": "name"}, {"key": "group"},
            {"key": "weight", "type": "number"}, {"key": "change", "type": "number"},
        ]})
    }

    /// Squarified: `weights` (biggest first) laid out in `area` with tiles
    /// as near square as they go. A cell is about twice as tall as wide,
    /// so widths count half.
    #[allow(clippy::many_single_char_names)]
    fn squarify(weights: &[Finite], area: Rect) -> Vec<Rect> {
        let total: Finite = weights.iter().copied().sum();
        if weights.is_empty() || total <= Finite::ZERO || area.is_empty() {
            return vec![Rect::default(); weights.len()];
        }
        let (mut x, mut y) = (f64::from(area.x), f64::from(area.y));
        let (mut w, mut h) = (f64::from(area.width), f64::from(area.height));
        // Shares first, so weights near f64::MAX never overflow.
        let areas: Vec<f64> = weights
            .iter()
            .map(|v| v.checked_div(total).map_or(0.0, Finite::get) * w * h)
            .collect();
        let mut out = Vec::with_capacity(weights.len());
        let mut i = 0;
        // The worst aspect of a row of `row` areas along a side `side` long,
        // a column when `down`.
        let worst = |row: &[f64], side: f64, down: bool| {
            let sum: f64 = row.iter().sum();
            let thick = sum / side;
            row.iter()
                .map(|a| {
                    let long = a / thick;
                    let (cw, ch) = if down { (thick, long) } else { (long, thick) };
                    let cw = cw / 2.0;
                    Finite::lossy(cw / ch).max(Finite::lossy(ch / cw))
                })
                .max()
                .map_or(0.0, Finite::get)
        };
        while i < areas.len() {
            // Lay the row along the longer side, in cells' true shape.
            let along_w = w / 2.0 >= h;
            let side = if along_w { h } else { w };
            let mut end = i + 1;
            while end < areas.len()
                && worst(&areas[i..=end], side, along_w) <= worst(&areas[i..end], side, along_w)
            {
                end += 1;
            }
            let row = &areas[i..end];
            let sum: f64 = row.iter().sum();
            let thick = if side > 0.0 { sum / side } else { 0.0 };
            let mut at = 0.0;
            for a in row {
                let long = if thick > 0.0 { a / thick } else { 0.0 };
                let r = if along_w {
                    (x, y + at, thick, long)
                } else {
                    (x + at, y, long, thick)
                };
                out.push(r);
                at += long;
            }
            if along_w {
                x += thick;
                w -= thick;
            } else {
                y += thick;
                h -= thick;
            }
            i = end;
        }
        // To whole cells, edges shared so nothing overlaps or gaps.
        // A negative or NaN edge is cell 0.
        let cell = |v: f64| num::to_usize(v.round());
        out.into_iter()
            .map(|(x, y, w, h)| {
                let (x0, y0) = (cell(x), cell(y));
                let (x1, y1) = (cell(x + w), cell(y + h));
                Rect::new(
                    u16::try_from(x0).unwrap_or(0),
                    u16::try_from(y0).unwrap_or(0),
                    u16::try_from(x1.saturating_sub(x0)).unwrap_or(0),
                    u16::try_from(y1.saturating_sub(y0)).unwrap_or(0),
                )
            })
            .collect()
    }

    /// Lays out `tiles` in `area`: groups first by their total weight, a
    /// band on each, and in each the tiles too small folded into one.
    fn lay_out(
        tiles: &HashMap<String, Tile>,
        area: Rect,
        drilled: Option<&str>,
        min: (u16, u16),
    ) -> Vec<Placed> {
        let mut groups: HashMap<&str, Vec<&Tile>> = HashMap::new();
        for tile in tiles.values().filter(|t| t.weight > Finite::ZERO) {
            if drilled.is_none_or(|g| g == tile.group) {
                groups.entry(tile.group.as_str()).or_default().push(tile);
            }
        }
        let mut groups: Vec<(&str, Vec<&Tile>, Finite)> = groups
            .into_iter()
            .map(|(g, mut ts)| {
                ts.sort_by(|a, b| b.weight.cmp(&a.weight).then_with(|| a.key.cmp(&b.key)));
                let total = ts.iter().map(|t| t.weight).sum();
                (g, ts, total)
            })
            .collect();
        groups.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(b.0)));
        let banded = groups.iter().any(|(g, _, _)| !g.is_empty());
        let rects = squarify(&groups.iter().map(|g| g.2).collect::<Vec<_>>(), area);
        let mut out = Vec::new();
        for ((group, ts, _), rect) in groups.into_iter().zip(rects) {
            let mut inside = rect;
            if banded && rect.height > 1 {
                out.push(Placed::Band(
                    group.to_owned(),
                    Rect::new(rect.x, rect.y, rect.width, 1),
                ));
                inside = Rect::new(rect.x, rect.y + 1, rect.width, rect.height - 1);
            }
            let weights: Vec<Finite> = ts.iter().map(|t| t.weight).collect();
            let mut placed = squarify(&weights, inside);
            let small = |r: &Rect| r.width < min.0 || r.height < min.1;
            let mut keep = if drilled.is_some() {
                ts.len()
            } else {
                placed.iter().position(small).unwrap_or(ts.len())
            };
            if keep < ts.len() {
                // The fold takes more tiles until it's big enough to say
                // what it holds, or holds them all.
                loop {
                    let mut weights: Vec<Finite> = weights[..keep].to_vec();
                    weights.push(ts[keep..].iter().map(|t| t.weight).sum());
                    placed = squarify(&weights, inside);
                    let fits = placed.iter().all(|r| !small(r));
                    if fits || keep == 0 {
                        break;
                    }
                    keep -= 1;
                }
                let keys = ts[keep..].iter().map(|t| t.key.clone()).collect();
                let at = placed.pop().unwrap_or_default();
                out.extend(
                    ts[..keep]
                        .iter()
                        .zip(&placed)
                        .map(|(t, r)| Placed::Tile(t.key.clone(), *r)),
                );
                out.push(Placed::More {
                    group: group.to_owned(),
                    keys,
                    at,
                });
            } else {
                out.extend(
                    ts.iter()
                        .zip(&placed)
                        .map(|(t, r)| Placed::Tile(t.key.clone(), *r)),
                );
            }
        }
        out
    }

    /// The change of `ts` together, each weighed by its weight: none when
    /// they weigh nothing. Shares first, so it never overflows.
    fn weighed(ts: &[&Tile]) -> Option<Finite> {
        let total: Finite = ts.iter().map(|t| t.weight).sum();
        if total <= Finite::ZERO {
            return None;
        }
        Some(
            ts.iter()
                .filter_map(|t| Some(t.weight.checked_div(total)? * t.change?))
                .sum(),
        )
    }

    /// A change as a tile says it: `▲ +0.27%`, tight on a narrow tile.
    fn change_text(change: Option<Finite>, tight: bool) -> String {
        let Some(change) = change else {
            return num::GAP.to_owned();
        };
        let arrow = if change >= Finite::ZERO { "▲" } else { "▼" };
        let places = if tight { 1 } else { 2 };
        let gap = if tight { "" } else { " " };
        format!("{arrow}{gap}{}%", num::signed(change, places))
    }

    /// What the person is doing to it.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct Looking {
        cursor: Option<String>,
        drilled: Option<String>,
        query: Option<String>,
        typing: bool,
        g: bool,
    }

    impl Component for Treemap {
        type Props = Props;

        const KEYS: &'static [i3tui_kernel::KeyAction] = <super::Treemap>::KEYS;

        #[allow(clippy::too_many_lines, clippy::many_single_char_names)]
        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let fed = use_feed(
                cx,
                &p.feed,
                Some(&schema()),
                Stream::default(),
                &Taps::default(),
            );
            let kept = cx
                .use_ref(|| Rc::new(RefCell::new(Kept::default())))
                .borrow()
                .clone();
            let area = cx.use_area();
            let focused = cx.use_focus().shown();
            let (desktop, heard) = use_channel(cx);
            let emit = cx.emitter();
            let looking = cx.use_state(Looking::default);
            let mut look = looking.get();
            let title = p.title.clone().unwrap_or_default();
            let path_title = match &look.drilled {
                Some(g) if title.is_empty() => g.clone(),
                Some(g) => format!("{title} › {g}"),
                None => title.clone(),
            };
            let boxed = Boxed::new(cx, &skin, p.border, Some(&path_title));

            // The tiles: only those touched are read again.
            let mut st = kept.borrow_mut();
            {
                let mut fed = fed.borrow_mut();
                let model: &mut Model = &mut fed.model;
                match model.take_touched() {
                    Touched::All => {
                        model.resort();
                        st.tiles = (0..model.len())
                            .filter_map(|n| model.sorted_row(n))
                            .map(|row| (row.key.clone(), Tile::of(row)))
                            .collect();
                        st.stale = true;
                    }
                    Touched::Rows(keys) => {
                        for key in keys {
                            let Some(row) = model.get(&key) else { continue };
                            let fresh = Tile::of(row);
                            let moved = st
                                .tiles
                                .get(&key)
                                .is_none_or(|t| t.weight != fresh.weight || t.group != fresh.group);
                            st.stale |= moved;
                            st.tiles.insert(key, fresh);
                        }
                    }
                }
            }
            // An instrument heard on the channel selects its tile, drilling
            // to show it, and isn't sent back.
            let mut sought = None;
            if let Some(heard) = heard.as_ref() {
                let found = st
                    .tiles
                    .values()
                    .find(|t| same_context(&t.context(), heard.as_json()))
                    .map(|t| (t.key.clone(), t.group.clone()));
                if let Some((key, group)) = found {
                    if look.drilled.as_ref().is_some_and(|g| *g != group) {
                        look.drilled = Some(group.clone());
                    }
                    look.cursor = Some(key.clone());
                    sought = Some((key, group));
                }
            }

            let mut painted = Painted::blank(area);
            let buf = &mut painted.cells;
            let whole = buf.area;
            let inner = boxed.draw(buf, whole, focused);
            let map = Rect::new(
                inner.x,
                inner.y,
                inner.width,
                inner.height.saturating_sub(1),
            );
            let made_for = (map, look.drilled.clone(), p.min_tile);
            if st.stale || st.made_for.as_ref() != Some(&made_for) {
                st.layout = lay_out(&st.tiles, map, look.drilled.as_deref(), p.min_tile);
                st.made_for = Some(made_for);
                st.stale = false;
            }
            // Folded into its group's `N more`, its group opens to show it.
            if let Some((key, group)) = sought
                && look.drilled.is_none()
                && !group.is_empty()
                && st.layout.iter().any(
                    |placed| matches!(placed, Placed::More { keys, .. } if keys.contains(&key)),
                )
            {
                look.drilled = Some(group);
                st.layout = lay_out(&st.tiles, map, look.drilled.as_deref(), p.min_tile);
                st.made_for = Some((map, look.drilled.clone(), p.min_tile));
            }
            // The cursor: on its tile, else the biggest.
            let first = st.layout.iter().find_map(|placed| match placed {
                Placed::Tile(k, _) => Some(k.clone()),
                _ => None,
            });
            let on_tile = look.cursor.as_ref().is_some_and(|k| {
                st.layout
                    .iter()
                    .any(|placed| matches!(placed, Placed::Tile(t, _) if t == k))
            });
            if !on_tile {
                look.cursor = first;
            }

            let red_up = p.colours == Colours::RedUp;
            let blue = p.colours == Colours::BlueOrange;
            let theme_skin = if blue {
                Skin::of(cx).blue_orange()
            } else {
                Skin::of(cx)
            };
            let ground = match skin.role(Role::Ground) {
                Color::Reset => Color::Rgb(0x05, 0x07, 0x0a),
                c => c,
            };
            let up = theme_skin.theme().tone(Tone::Up, red_up).text.colour();
            let down = theme_skin.theme().tone(Tone::Down, red_up).text.colour();
            let flat = mix(ground, skin.role(Role::Muted), 28);
            let shade = |change: Option<Finite>| -> (Color, usize) {
                let step = p.scale.step(change);
                if step == 0 {
                    return (flat, 0);
                }
                let colour = if change >= Some(Finite::ZERO) {
                    up
                } else {
                    down
                };
                (mix(ground, colour, [0, 28, 45, 65, 90][step]), step)
            };
            let fills = [" ", "░", "▒", "▓", "█"];
            let wide = skin.bp >= Breakpoint::Md;
            let cursor = look.cursor.clone();
            for placed in &st.layout {
                match placed {
                    Placed::Band(group, r) => {
                        let members: Vec<&Tile> = st
                            .tiles
                            .values()
                            .filter(|t| t.group == *group && t.weight > Finite::ZERO)
                            .collect();
                        let change = weighed(&members);
                        let band = if skin.look.plain {
                            Style::new()
                        } else {
                            skin.ground(skin.band())
                        };
                        buf.set_style(*r, band);
                        let name = group.to_uppercase();
                        let mut x = r.x + 1;
                        let room = r.width.saturating_sub(1);
                        x += crate::base::put_fit(
                            buf,
                            *r,
                            (x, r.y),
                            &name,
                            room,
                            crate::base::Shrink::End,
                            band.patch(skin.ink(skin.role(Role::Title))).patch(bold()),
                        );
                        let said = change_text(change, false);
                        if x + 2 + width(&said).get() <= r.right() {
                            put(
                                buf,
                                *r,
                                x + 2,
                                r.y,
                                &said,
                                width(&said).get(),
                                band.patch(skin.muted()),
                            );
                        }
                    }
                    Placed::Tile(key, r)
                    | Placed::More {
                        group: key, at: r, ..
                    } => {
                        let (label, change, weight, name, keys) = match placed {
                            Placed::Tile(..) => {
                                let Some(t) = st.tiles.get(key) else { continue };
                                (
                                    t.label.clone(),
                                    t.change,
                                    Some(t.weight),
                                    t.name.clone(),
                                    Vec::new(),
                                )
                            }
                            Placed::More { keys, .. } => {
                                let ts: Vec<&Tile> =
                                    keys.iter().filter_map(|k| st.tiles.get(k)).collect();
                                let change = weighed(&ts).or(Some(Finite::ZERO));
                                (
                                    format!("{} more", keys.len()),
                                    change,
                                    None,
                                    String::new(),
                                    keys.clone(),
                                )
                            }
                            Placed::Band(..) => continue,
                        };
                        let r = *r;
                        if r.is_empty() {
                            continue;
                        }
                        let (colour, step) = shade(change);
                        let (ground_style, text) = if skin.look.plain {
                            (Style::new(), Style::new())
                        } else {
                            let ink = on(colour);
                            (
                                Style::new().bg(colour).fg(ink),
                                Style::new().bg(colour).fg(ink),
                            )
                        };
                        buf.set_style(r, ground_style);
                        if skin.look.plain && step > 0 {
                            for y in r.y..r.bottom() {
                                for x in r.x..r.right() {
                                    put(buf, r, x, y, fills[step], 1, Style::new());
                                }
                            }
                        }
                        let selected = keys.is_empty() && cursor.as_deref() == Some(key.as_str());
                        let x = r.x + 1;
                        let room = r.width.saturating_sub(1);
                        if selected {
                            let lit = if skin.look.plain {
                                crate::base::focus_style()
                            } else {
                                skin.block(skin.glow())
                            };
                            buf.set_style(Rect::new(r.x, r.y, r.width, 1), lit);
                            put(buf, r, r.x, r.y, "▸", 1, lit);
                            crate::base::put_fit(
                                buf,
                                r,
                                (x, r.y),
                                &label,
                                room,
                                crate::base::Shrink::End,
                                lit.patch(bold()),
                            );
                        } else {
                            crate::base::put_fit(
                                buf,
                                r,
                                (x, r.y),
                                &label,
                                room,
                                crate::base::Shrink::End,
                                text.patch(bold()),
                            );
                        }
                        // Each line only where it fits whole, never a number
                        // cut to a wrong one.
                        let said = [change_text(change, false), change_text(change, true)]
                            .into_iter()
                            .find(|t| width(t).get() <= room);
                        if r.height > 1
                            && let Some(said) = said
                        {
                            put(buf, r, x, r.y + 1, &said, room, text);
                        }
                        if r.height > 2
                            && let Some(w) = weight.map(|w| num::short(w, 1))
                            && width(&w).get() <= room
                        {
                            put(buf, r, x, r.y + 2, &w, room, text);
                        }
                        if wide && r.height > 3 && !name.is_empty() && width(&name).get() < room {
                            put(buf, r, x, r.y + 3, &name, room, text);
                        }
                    }
                }
            }
            // The bar: the selected tile, and the scale from `Md` up.
            let y = inner.bottom().saturating_sub(1);
            if inner.height > 1 {
                let band = if skin.look.plain {
                    Style::new()
                } else {
                    skin.ground(skin.band())
                };
                buf.set_style(Rect::new(inner.x, y, inner.width, 1), band);
                let said = match (&look.query, look.typing) {
                    (Some(q), true) => format!("/ {q}▏"),
                    _ => cursor
                        .as_ref()
                        .and_then(|k| st.tiles.get(k))
                        .map(|t| {
                            let name = if t.name.is_empty() {
                                String::new()
                            } else {
                                format!("  {}", t.name)
                            };
                            format!(
                                "{}{name}  cap {}  {}",
                                t.label,
                                num::short(t.weight, 1),
                                change_text(t.change, false)
                            )
                        })
                        .unwrap_or_default(),
                };
                let w = put(
                    buf,
                    inner,
                    inner.x + 1,
                    y,
                    &said,
                    inner.width.saturating_sub(1),
                    band.patch(skin.text()),
                );
                if wide {
                    let steps = p.scale.steps[2];
                    let edge = format!("{}%", num::number(steps, 2));
                    let scale_w = width(&edge).get() * 2 + 4 + 16 + 5;
                    let mut x = inner.right().saturating_sub(scale_w + 1);
                    if x > inner.x + w + 3 {
                        x += put(
                            buf,
                            inner,
                            x,
                            y,
                            &format!("▼ {edge}  "),
                            scale_w,
                            band.patch(skin.muted()),
                        );
                        for (i, step) in [4usize, 3, 2, 1]
                            .into_iter()
                            .chain([1, 2, 3, 4])
                            .enumerate()
                        {
                            let colour = if i < 4 { down } else { up };
                            let c = mix(ground, colour, [0, 28, 45, 65, 90][step]);
                            let style = if skin.look.plain {
                                Style::new()
                            } else {
                                band.fg(c)
                            };
                            let glyph = if skin.look.plain { fills[step] } else { "■" };
                            x += put(buf, inner, x, y, glyph, 1, style);
                            x += put(buf, inner, x, y, " ", 1, band);
                            if i == 3 {
                                x += put(buf, inner, x, y, " 0  ", 4, band.patch(skin.muted()));
                            }
                        }
                        put(
                            buf,
                            inner,
                            x + 1,
                            y,
                            &format!("{edge} ▲"),
                            scale_w,
                            band.patch(skin.muted()),
                        );
                    }
                }
            }
            let layout = st.layout.clone();
            let tiles: HashMap<String, (String, Value)> = st
                .tiles
                .iter()
                .map(|(k, t)| (k.clone(), (t.group.clone(), t.context())))
                .collect();
            let words: HashMap<String, String> = st
                .tiles
                .iter()
                .map(|(k, t)| {
                    let said = format!("{k}\n{}\n{}", t.label, t.name);
                    (k.clone(), said.to_lowercase())
                })
                .collect();
            drop(st);
            if look != looking.get() {
                looking.set(look.clone());
            }

            let tiles = Rc::new(tiles);
            let layout = Rc::new(layout);
            let broadcast = p.broadcast;
            let title_path = title.clone();
            let send = {
                let tiles = Rc::clone(&tiles);
                move |key: &str| {
                    if let Some(context) = tiles
                        .get(key)
                        .and_then(|(_, c)| Context::try_from(c.clone()).ok())
                    {
                        desktop.broadcast(context);
                    }
                }
            };
            let select = {
                let tiles = Rc::clone(&tiles);
                let send = send.clone();
                move |key: &str| {
                    let context = tiles.get(key).map(|(_, c)| c.clone());
                    emit.emit_latest(TileSelected {
                        key: key.to_owned(),
                        context,
                    });
                    if broadcast == Broadcast::OnSelect {
                        send(key);
                    }
                }
            };
            let pick = {
                let tiles = Rc::clone(&tiles);
                move |key: &str| {
                    let context = tiles.get(key).map(|(_, c)| c.clone());
                    emit.emit(TilePicked {
                        key: key.to_owned(),
                        context,
                    });
                    if broadcast != Broadcast::Never {
                        send(key);
                    }
                }
            };
            let drill = {
                let title = title_path.clone();
                move |look: &mut Looking, group: Option<String>| {
                    let mut path: Vec<String> = Some(title.clone())
                        .filter(|t| !t.is_empty())
                        .into_iter()
                        .collect();
                    match group {
                        Some(g) if look.drilled.as_ref() != Some(&g) => {
                            path.push(g.clone());
                            look.drilled = Some(g.clone());
                            emit.emit(GroupOpened { group: g, path });
                        }
                        None if look.drilled.is_some() => {
                            look.drilled = None;
                            emit.emit(GroupClosed { path });
                        }
                        _ => {}
                    }
                }
            };
            let rect_of = {
                let layout = Rc::clone(&layout);
                move |key: &str| {
                    layout.iter().find_map(|p| match p {
                        Placed::Tile(k, r) if k == key => Some(*r),
                        _ => None,
                    })
                }
            };
            let tile_keys: Vec<(String, Rect)> = layout
                .iter()
                .filter_map(|p| match p {
                    Placed::Tile(k, r) => Some((k.clone(), *r)),
                    _ => None,
                })
                .collect();
            let tile_keys = Rc::new(tile_keys);
            // Those whose key, label or name has the text searched for.
            let has = move |key: &str, query: &str| {
                words.get(key).is_some_and(|said| said.contains(query))
            };
            let (select_k, pick_k, drill_k, keys_k, tiles_k) = (
                select.clone(),
                pick.clone(),
                drill.clone(),
                Rc::clone(&tile_keys),
                Rc::clone(&tiles),
            );
            let layout_k = Rc::clone(&layout);
            let typing = look.typing;
            let on_key = move |key: &KeyEvent| {
                let mut look = looking.get();
                let here = look.cursor.clone().unwrap_or_default();
                if look.typing {
                    let query = look.query.get_or_insert_with(String::new);
                    match key.code {
                        KeyCode::Esc => {
                            look.typing = false;
                            look.query = None;
                        }
                        KeyCode::Enter => look.typing = false,
                        KeyCode::Backspace => {
                            query.pop();
                        }
                        KeyCode::Char(c) if key.mods.is_empty() || key.mods == Mods::SHIFT => {
                            query.push(c);
                            let q = query.to_lowercase();
                            if let Some((k, _)) = keys_k.iter().find(|(k, _)| has(k, &q)) {
                                look.cursor = Some(k.clone());
                                select_k(k);
                            }
                        }
                        _ => return Handled::No,
                    }
                    looking.set(look);
                    return Handled::Yes;
                }
                let shift = key.mods == Mods::SHIFT;
                if !key.mods.is_empty() && !shift {
                    return Handled::No;
                }
                let g = key.code == KeyCode::Char('g');
                let mut to: Option<String> = None;
                let code = match key.code {
                    KeyCode::Left => KeyCode::Char('h'),
                    KeyCode::Down => KeyCode::Char('j'),
                    KeyCode::Up => KeyCode::Char('k'),
                    KeyCode::Right => KeyCode::Char('l'),
                    code => code,
                };
                match code {
                    KeyCode::Char(c @ ('h' | 'j' | 'k' | 'l')) => {
                        // The nearest tile that way, by centres.
                        if let Some(r) = rect_of(&here) {
                            let centre = |r: &Rect| {
                                (
                                    i32::from(r.x) * 2 + i32::from(r.width),
                                    (i32::from(r.y) * 2 + i32::from(r.height)) * 2,
                                )
                            };
                            let (cx0, cy0) = centre(&r);
                            to = keys_k
                                .iter()
                                .filter(|(k, _)| *k != here)
                                .filter_map(|(k, o)| {
                                    let (cx1, cy1) = centre(o);
                                    let (dx, dy) = (cx1 - cx0, cy1 - cy0);
                                    let ahead = match c {
                                        'h' => o.right() <= r.x,
                                        'l' => o.x >= r.right(),
                                        'k' => o.bottom() <= r.y,
                                        _ => o.y >= r.bottom(),
                                    };
                                    let (along, across) = if matches!(c, 'h' | 'l') {
                                        (dx.abs(), dy.abs())
                                    } else {
                                        (dy.abs(), dx.abs())
                                    };
                                    ahead.then_some((along + across * 2, k.clone()))
                                })
                                .min()
                                .map(|(_, k)| k);
                        }
                    }
                    KeyCode::Char('g') if look.g => to = keys_k.first().map(|(k, _)| k.clone()),
                    KeyCode::Char('g') => {}
                    KeyCode::Char('G') => {
                        to = keys_k
                            .iter()
                            .min_by_key(|(_, r)| u32::from(r.width) * u32::from(r.height))
                            .map(|(k, _)| k.clone());
                    }
                    KeyCode::Tab | KeyCode::BackTab => {
                        let groups: Vec<&String> = layout_k
                            .iter()
                            .filter_map(|p| match p {
                                Placed::Band(g, _) => Some(g),
                                _ => None,
                            })
                            .collect();
                        let mine = tiles_k
                            .get(&here)
                            .map(|(g, _)| g.clone())
                            .unwrap_or_default();
                        let at = groups.iter().position(|g| **g == mine).unwrap_or(0);
                        let TabTo::Stop(next) =
                            TabTo::from(at, groups.len(), key.code == KeyCode::Tab)
                        else {
                            return Handled::No;
                        };
                        if let Some(group) = groups.get(next) {
                            to = keys_k
                                .iter()
                                .find(|(k, _)| tiles_k.get(k).is_some_and(|(g, _)| g == *group))
                                .map(|(k, _)| k.clone());
                        }
                    }
                    KeyCode::Enter => {
                        pick_k(&here);
                        return Handled::Yes;
                    }
                    KeyCode::Char('d') => {
                        let group = tiles_k.get(&here).map(|(g, _)| g.clone());
                        drill_k(&mut look, group.filter(|g| !g.is_empty()));
                    }
                    KeyCode::Char('u') | KeyCode::Backspace => drill_k(&mut look, None),
                    KeyCode::Char('/') => {
                        look.typing = true;
                        look.query = Some(String::new());
                    }
                    KeyCode::Char('n' | 'N') if look.query.is_some() => {
                        let q = look.query.clone().unwrap_or_default().to_lowercase();
                        let found: Vec<&String> = keys_k
                            .iter()
                            .map(|(k, _)| k)
                            .filter(|k| has(k, &q))
                            .collect();
                        let at = found.iter().position(|k| **k == here);
                        let n = found.len();
                        if n > 0 {
                            let next = match (at, key.code == KeyCode::Char('n')) {
                                (Some(i), true) => (i + 1) % n,
                                (Some(i), false) => (i + n - 1) % n,
                                (None, _) => 0,
                            };
                            to = Some(found[next].clone());
                        }
                    }
                    KeyCode::Esc if look.query.is_some() => look.query = None,
                    _ => return Handled::No,
                }
                look.g = g && !look.g;
                if let Some(k) = to.filter(|k| *k != here) {
                    look.cursor = Some(k.clone());
                    select_k(&k);
                }
                looking.set(look);
                Handled::Yes
            };
            let at_mouse = {
                let layout = Rc::clone(&layout);
                move |mouse: &MouseEvent| -> Option<Placed> {
                    let (x, y) = (mouse.x.checked_sub(area.x)?, mouse.y.checked_sub(area.y)?);
                    layout
                        .iter()
                        .find(|p| {
                            let r = match p {
                                Placed::Tile(_, r)
                                | Placed::Band(_, r)
                                | Placed::More { at: r, .. } => r,
                            };
                            r.contains(ratatui_core::layout::Position::new(x, y))
                        })
                        .cloned()
                }
            };
            let on_mouse = move |mouse: &MouseEvent| {
                let mut look = looking.get();
                match (mouse.kind, mouse.button) {
                    (MouseKind::Down, MouseButton::Right) => drill(&mut look, None),
                    (MouseKind::Down, _) => match at_mouse(mouse) {
                        Some(Placed::Tile(k, _)) => {
                            look.cursor = Some(k.clone());
                            pick(&k);
                        }
                        Some(Placed::Band(g, _) | Placed::More { group: g, .. }) => {
                            drill(&mut look, Some(g).filter(|g| !g.is_empty()));
                        }
                        None => return Handled::No,
                    },
                    (MouseKind::Move, _) => match at_mouse(mouse) {
                        Some(Placed::Tile(k, _)) if look.cursor.as_ref() != Some(&k) => {
                            look.cursor = Some(k.clone());
                            select(&k);
                        }
                        _ => return Handled::No,
                    },
                    _ => return Handled::No,
                }
                looking.set(look);
                Handled::Yes
            };
            leaf(painted)
                .focusable(true)
                .on_key(on_key)
                .typing(typing)
                .on_mouse(on_mouse)
        }
    }
}
