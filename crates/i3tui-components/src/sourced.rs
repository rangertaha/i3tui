//! What every component fed by a source shares: the source named in code
//! or in its config section, the badge in its top right corner, and
//! where its events go back to.

use chrono::NaiveDateTime;
use i3tui_config::{Config, UseConfig};
use i3tui_kernel::{Children, Cx, Element, Layout, Limits, Size, Stack, Stream};
use i3tui_rows::Row;
use i3tui_runtime::{Runtime, SourceRef, unit_of};
use ratatui_core::layout::Rect;
use serde_json::{Value, json};

use crate::SourceBadge;
use crate::card::Framed;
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

/// `body` with a [`SourceBadge`] when it's fed by a source, as it is
/// when it isn't. The badge goes in the top right corner, on its own
/// border. Inside a card, which draws the lines, it goes in the bottom
/// right corner, where the bars keep their keys short. It's a hook, call
/// it once each render.
pub(crate) fn with_badge(cx: &mut Cx, body: Element, feed: &Feed) -> Element {
    let framed = cx.use_context::<Framed>().is_some_and(|f| f.0);
    let Some(name) = feed.source_name() else {
        return body;
    };
    Element::from(
        Stack::new()
            .child(body)
            .child(SourceBadge::new(unit_of(name))),
    )
    .layout(Corner { bottom: framed })
}

/// Where a chart's data comes from when it isn't given in code: a feed,
/// a source, or its config section's `source`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Sourcing {
    pub(crate) feed: Option<Feed>,
    pub(crate) id: Option<String>,
}

impl Sourcing {
    /// Whether it reads rows at all.
    pub(crate) const fn on(&self) -> bool {
        self.feed.is_some() || self.id.is_some()
    }
}

/// Feeds a chart from `sourcing` and hands its rows, in the order they
/// came, to `f`. Gives the feed it read, for the badge. It's a hook, call
/// it at the top of a render.
pub(crate) fn use_fed_rows<T>(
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

/// A cell as a number: a JSON number, or text that reads as one.
pub(crate) fn number(cell: Option<&Value>) -> Option<f64> {
    let n = match cell? {
        Value::Number(n) => n.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    };
    n.filter(|n: &f64| n.is_finite())
}

/// A cell as a time: `2026-12-19T14:30:05`, with a space in place of the
/// `T` if you like, or seconds since 1970 in UTC.
pub(crate) fn time(cell: Option<&Value>) -> Option<NaiveDateTime> {
    match cell? {
        Value::String(text) => {
            let text = text.trim();
            ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f"]
                .iter()
                .find_map(|format| NaiveDateTime::parse_from_str(text, format).ok())
        }
        Value::Number(n) => {
            let secs = n.as_f64()?;
            #[allow(clippy::cast_possible_truncation)]
            let whole = secs.floor() as i64;
            chrono::DateTime::from_timestamp(whole, 0).map(|at| at.naive_utc())
        }
        _ => None,
    }
}

/// The body in the whole area, and the badge over its top line, a cell
/// in from the right. On a body one line high the badge goes beside it,
/// so it covers nothing.
struct Corner {
    /// In the bottom right corner, not the top.
    bottom: bool,
}

impl Layout for Corner {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        if children.is_empty() {
            return Size::default();
        }
        children.measure(0, limits)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(area);
        if children.len() < 2 {
            return;
        }
        let most = Size {
            width: area.width,
            height: 1,
        };
        let wanted = children.measure(
            1,
            Limits {
                min: Size::default(),
                max: most,
            },
        );
        let w = wanted.width.min(area.width.saturating_sub(2));
        let x = area.right().saturating_sub(w + 1);
        if area.height <= 1 {
            out[0].width = area.width.saturating_sub(w + 1);
        }
        let y = if self.bottom {
            area.bottom().saturating_sub(1)
        } else {
            area.y
        };
        out.push(Rect::new(x, y, w, area.height.min(1)));
        for _ in 2..children.len() {
            out.push(Rect::new(area.x, area.y, 0, 0));
        }
    }
}
