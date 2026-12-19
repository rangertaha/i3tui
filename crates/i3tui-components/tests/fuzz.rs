//! Every component built on rows, plots and text, at random sizes from
//! 0x0 up, given random data (NaN, empty, huge, emoji, CJK) and random
//! keys, clicks and wheel steps. After each script the kernel's checks
//! run, nothing drawn may be outside its rect, and no number may show as
//! NaN, inf or `-0`.

mod fuzzing;

use std::time::Duration;

use chrono::TimeDelta;
use fuzzing::{Allow, config, date, number, run, run_with, script, text, time};
use i3tui_components::{
    Calendar, Candles, Chart, Column, Feed, Graph, Heatmap, Inspector, Kanban, Kbd, Ladder,
    Markdown, Ohlc, OrderTicket, Qr, Series, Span, Sparks, Table, TickerTape, Timeline, Timer,
    Tree, Treemap,
};
use proptest::prelude::*;
use serde_json::{Value, json};

fn row() -> impl Strategy<Value = Value> {
    (text(), number(), number(), text()).prop_map(|(name, a, b, note)| {
        json!({"key": name.clone(), "name": name, "last": a, "change": b, "note": note})
    })
}

/// What a component with an open resize gap lets by: a resize there and
/// back may move its view.
const OPEN: Allow = Allow {
    reading: false,
    crossing: true,
};

proptest! {
    #![proptest_config(config())]

    #[test]
    fn table(rows in prop::collection::vec(row(), 0..30), s in script()) {
        let table = Table::new([
            Column::new("name"),
            Column::number("last"),
            Column::number("change").sign(true).trend(true),
            Column::new("note").fill(),
        ])
        .rows(rows);
        // Open: the columns' scroll is cut to the room and kept, so a resize
        // there and back can show other columns.
        run_with(table.into(), s, OPEN)?;
    }

    #[test]
    fn chart(points in prop::collection::vec((time(), number()), 0..40), more in prop::collection::vec((time(), number()), 0..10), bars in any::<bool>(), s in script()) {
        let mut chart = Chart::new()
            .series(Series::new("a", points))
            .series(Series::new("b", more));
        if bars {
            chart = chart.kind(i3tui_components::ChartKind::Bars);
        }
        run(chart.into(), s)?;
    }

    #[test]
    fn sparks(values in prop::collection::vec(number(), 0..80), label in text(), max in number(), s in script()) {
        run(Sparks::new(values).label(label).last_value(true).unit("%").max(max).into(), s)?;
    }

    #[test]
    fn candles(bars in prop::collection::vec((time(), number(), number(), number(), number(), number()), 0..60), s in script()) {
        let bars: Vec<Ohlc> = bars
            .into_iter()
            .map(|(t, o, h, l, c, v)| Ohlc::new(t, o, h, l, c).volume(v))
            .collect();
        run(Candles::new(bars).volume(true).title("x").into(), s)?;
    }

    #[test]
    fn timeline(spans in prop::collection::vec((text(), time(), time(), text(), any::<bool>()), 0..12), s in script()) {
        let spans = spans.into_iter().map(|(l, a, b, n, at)| {
            if at { Span::at(&l, a).note(n) } else { Span::new(&l, a, b).note(n) }
        });
        run(Timeline::new(spans).now(false).title("t").into(), s)?;
    }

    #[test]
    fn heatmap(days in prop::collection::vec((date(), any::<u64>()), 0..60), s in script()) {
        run(Heatmap::days(days).unit("x").into(), s)?;
    }

    #[test]
    fn treemap(items in prop::collection::vec((text(), text(), number(), number()), 0..25), s in script()) {
        let map = Treemap::new(items)
            .label(|i| i.0.clone())
            .group(|i| i.1.clone())
            .weight(|i| i.2)
            .change(|i| i.3);
        run(map.into(), s)?;
    }

    #[test]
    fn ticker_tape(rows in prop::collection::vec(row(), 0..10), headlines in any::<bool>(), s in script()) {
        let feed = Feed::rows(rows.into_iter().map(|mut r| {
            r["text"] = r["note"].clone();
            r
        }));
        let tape = if headlines { TickerTape::headlines(feed) } else { TickerTape::quotes(feed) };
        run(tape.into(), s)?;
    }

    #[test]
    fn tree(names in prop::collection::vec(text(), 0..12), s in script()) {
        let n = names.len();
        let tree = Tree::new(0usize)
            .children(move |i| if *i == 0 { (1..=n).collect() } else if *i <= n && n > 0 && *i % 3 == 0 { vec![*i + 1000] } else { vec![] })
            .label(move |i| names.get(i.wrapping_sub(1) % (n.max(1))).cloned().unwrap_or_default())
            .branch(|i| *i == 0 || *i % 3 == 0)
            .title("t");
        run(tree.into(), s)?;
    }

    #[test]
    fn inspector(rows in prop::collection::vec(row(), 0..8), s in script()) {
        // Open: at a width of one or two cells a resize there and back can
        // move the view.
        run_with(Inspector::new(json!({"rows": rows, "deep": {"a": {"b": [1, 2, {"c": null}]}}})).into(), s, OPEN)?;
    }

    #[test]
    fn markdown(parts in prop::collection::vec(text(), 0..8), s in script()) {
        let mut doc = String::from("# Head\n\n");
        for p in parts {
            doc += &["- ", &p, "\n\n> ", &p, "\n\n```\n", &p, "\n```\n\n| a | b |\n|---|---|\n| ", &p, " | x |\n\n"].concat();
        }
        // Open: a pane one cell wide can move its scrollbar's thumb after a
        // resize there and back.
        run_with(Markdown::new(doc).into(), s, OPEN)?;
    }

    #[test]
    fn graph(nodes in prop::collection::vec((text(), 0usize..6), 0..10), zoom in 0u8..4, s in script()) {
        use i3tui_components::graph::{State, Zoom};
        let mut g = Graph::new().title("g").zoom(match zoom {
            0 => Zoom::Auto, 1 => Zoom::Boxes, 2 => Zoom::Words, _ => Zoom::Map,
        });
        let keys: Vec<String> = (0..nodes.len()).map(|i| format!("n{i}")).collect();
        for (i, (label, to)) in nodes.iter().enumerate() {
            g = g.node(&keys[i], label, State::Run);
            if let Some(k) = keys.get(*to) {
                g = g.edge(&keys[i], k);
            }
        }
        run(g.into(), s)?;
    }

    #[test]
    fn kanban(cards in prop::collection::vec((text(), 0usize..4, text()), 0..15), s in script()) {
        use i3tui_components::kanban::{Card, Column as Lane};
        let cards = cards.into_iter().enumerate().map(|(i, (t, c, who))| {
            Card::new(format!("c{i}"), t).column(["a", "b", "c", "zz"][c]).who(who).done(i, i / 2)
        });
        let board = Kanban::new()
            .column(Lane::new("a", "TODO"))
            .column(Lane::new("b", "DOING").limit(1))
            .column(Lane::new("c", "DONE"))
            .cards(cards);
        // Open: a card's row in view can move after a resize there and back.
        run_with(board.into(), s, OPEN)?;
    }

    #[test]
    fn calendar(events in prop::collection::vec((text(), time(), 0i64..3000, any::<bool>()), 0..12), view in 0u8..3, day in date(), s in script()) {
        use i3tui_components::calendar::Event;
        let events = events.into_iter().enumerate().map(|(i, (t, at, mins, all))| {
            let e = Event::new(format!("e{i}"), t, "meeting");
            if all { e.all_day(at.date()) } else { e.at(at, at.checked_add_signed(TimeDelta::minutes(mins)).unwrap_or(at)) }
        });
        let cal = match view { 0 => Calendar::month(), 1 => Calendar::week(), _ => Calendar::agenda() };
        run(cal.date(day).today(day).events(events).into(), s)?;
    }

    #[test]
    fn kbd(keys in text(), seq in any::<bool>(), s in script()) {
        let k = if seq { Kbd::seq(keys) } else { Kbd::new(keys) };
        run(k.into(), s)?;
    }

    #[test]
    fn qr(data in text(), s in script()) {
        run(Qr::new(data).into(), s)?;
    }

    #[test]
    fn order_ticket(symbol in text(), tick in number(), band in number(), s in script()) {
        run(OrderTicket::new(&symbol).tick(tick).band(band).into(), s)?;
    }

    #[test]
    fn ladder(symbol in text(), tick in number(), s in script()) {
        run(Ladder::new(&symbol).tick(tick).into(), s)?;
    }

    #[test]
    fn timer(secs in prop_oneof![Just(0u64), 0u64..100_000, Just(u64::MAX / 4)], up in any::<bool>(), caption in text(), s in script()) {
        let t = if up { Timer::up() } else { Timer::down(Duration::from_secs(secs)) };
        run(t.caption(caption).marks([Duration::from_secs(10)]).into(), s)?;
    }
}

#[test]
fn bad_numbers_are_seen() {
    assert!(fuzzing::bad_number("x NaN y").is_some());
    assert!(fuzzing::bad_number("-0.00%").is_some());
    assert!(fuzzing::bad_number("inf").is_some());
    assert!(fuzzing::bad_number("-0.5 0.0 nano infos banana +0 -0 @@ -0,0 INF").is_none());
}
