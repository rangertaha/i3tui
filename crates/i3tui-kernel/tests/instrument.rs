//! Instrumentation: spans and metrics per container, by level.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

#[cfg(feature = "instrument")]
use std::cell::Cell;
use std::time::Duration;

use i3tui_kernel::testing::TestApp;
#[cfg(feature = "instrument")]
use i3tui_kernel::{
    BusCx, Drained, Handled, KeyCode, MAX_SPANS, Module, Origin, Provider, Registry, Scroll,
    SpanKind, SpanRecord, State, Why,
};
use i3tui_kernel::{Cx, Element, Kernel, Level, Stack, Text, component};

fn leaf(_cx: &mut Cx, _: &()) -> Element {
    Text::new("leaf").into()
}

fn card(_cx: &mut Cx, _: &()) -> Element {
    Stack::new().child(component(leaf, ())).into()
}

fn tree(_cx: &mut Cx, _: &()) -> Element {
    Stack::new()
        .child(component(card, ()))
        .child(Text::new("side"))
        .into()
}

/// A kernel at `level`, with `root` drawn at 20×3.
fn app_at(level: Level, root: Element) -> TestApp {
    let mut kernel = Kernel::new();
    kernel.instrument(level);
    TestApp::from_kernel(kernel, root).size(20, 3)
}

#[cfg(feature = "instrument")]
fn drain(t: &mut TestApp) -> Drained {
    t.with(Kernel::drain)
}

#[cfg(feature = "instrument")]
fn span<'a>(d: &'a Drained, path: &str, kind: SpanKind) -> &'a SpanRecord {
    d.spans
        .iter()
        .find(|s| s.path == path && s.kind == kind)
        .unwrap_or_else(|| panic!("no {kind:?} span at {path}"))
}

#[cfg(feature = "instrument")]
#[test]
fn off_records_nothing() {
    let mut t = app_at(Level::Off, component(counted, ()));
    t.press(KeyCode::Char('x'));
    t.frame();
    let d = drain(&mut t);
    assert_eq!(d.spans.len(), 0);
    assert_eq!(d.dropped, 0);
    assert_eq!(d.failures.len(), 0);
    assert_eq!(d.metrics.containers.len(), 0);
    assert_eq!(d.metrics.app.frames, 0);
}

fn counted(cx: &mut Cx, _: &()) -> Element {
    cx.counter("rows").add(3);
    cx.gauge("queue").set(2.5);
    cx.histogram("fetch").record(Duration::from_millis(5));
    let _parse = cx.span("parse");
    let _inner = cx.span("inner");
    Element::from(Text::new("counted"))
        .on_key(|_| i3tui_kernel::Handled::Yes)
        .focusable(true)
}

#[cfg(feature = "instrument")]
#[test]
fn trace_names_spans_by_tree_path_and_links_parents() {
    let mut t = app_at(Level::Trace, component(tree, ()));
    // The first frame and the resize.
    let d = drain(&mut t);
    let app = span(&d, "root/tree", SpanKind::Render);
    let card = span(&d, "root/tree/Stack/card", SpanKind::Render);
    let leaf = span(&d, "root/tree/Stack/card/Stack/leaf", SpanKind::Render);
    assert_eq!(app.parent, None);
    assert_eq!(card.parent, Some(app.id));
    assert_eq!(leaf.parent, Some(card.id));
    // Layout and draw go down the tree, each inside its parent's.
    for kind in [SpanKind::Layout, SpanKind::Draw] {
        let card = span(&d, "root/tree/Stack/card", kind);
        let stack = span(&d, "root/tree/Stack/card/Stack", kind);
        let text = span(&d, "root/tree/Stack/card/Stack/leaf/Text", kind);
        let leaf = span(&d, "root/tree/Stack/card/Stack/leaf", kind);
        assert_eq!(stack.parent, Some(card.id));
        assert_eq!(leaf.parent, Some(stack.id));
        assert_eq!(text.parent, Some(leaf.id));
        assert!(card.start <= text.start && text.start + text.len <= card.start + card.len);
    }
    assert!(d.spans.iter().any(|s| s.path == "root/tree/Stack/Text"));
    // The test kit's clock steps a microsecond a read.
    assert!(app.len >= Duration::from_micros(1));
    let mut ids: Vec<u64> = d.spans.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), d.spans.len(), "ids are unique");
}

#[cfg(feature = "instrument")]
#[derive(Clone, Debug, PartialEq)]
struct Shade(u32);

#[cfg(feature = "instrument")]
thread_local! {
    static APP: Cell<Option<[State<u32>; 3]>> = const { Cell::new(None) };
    static OWN: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

/// The kid's props, the context, the kid's scroll and the kid's own state.
#[cfg(feature = "instrument")]
fn handles() -> [State<u32>; 4] {
    let [props, shade, scroll] = APP
        .with(Cell::get)
        .unwrap_or_else(|| panic!("never rendered"));
    let own = OWN
        .with(Cell::get)
        .unwrap_or_else(|| panic!("never rendered"));
    [props, shade, scroll, own]
}

#[cfg(feature = "instrument")]
fn why_app(cx: &mut Cx, _: &()) -> Element {
    let props = cx.use_state(|| 0u32);
    let shade = cx.use_state(|| 0u32);
    let scroll = cx.use_state(|| 0u32);
    let mut kid = component(why_kid, props.get());
    if scroll.get() > 0 {
        kid = kid.scroll(Scroll::Vertical);
    }
    APP.with(|a| a.set(Some([props, shade, scroll])));
    Provider::new(Shade(shade.get()))
        .child(Stack::new().child(kid).child(component(why_reader, ())))
        .into()
}

#[cfg(feature = "instrument")]
fn why_kid(cx: &mut Cx, n: &u32) -> Element {
    let own = cx.use_state(|| 0u32);
    OWN.with(|o| o.set(Some(own)));
    Text::new(format!("{n} {}", own.get())).into()
}

#[cfg(feature = "instrument")]
fn why_reader(cx: &mut Cx, _: &()) -> Element {
    let shade = cx.use_context::<Shade>().map_or(0, |s| s.0);
    Text::new(format!("shade {shade}")).into()
}

/// Why each render at `path` in `d` ran.
#[cfg(feature = "instrument")]
fn whys(d: &Drained, path: &str) -> Vec<Why> {
    d.spans
        .iter()
        .filter(|s| s.path == path && s.kind == SpanKind::Render)
        .filter_map(|s| s.why)
        .collect()
}

#[cfg(feature = "instrument")]
#[test]
fn a_render_span_says_why_it_ran() {
    let kid = "root/why_app/Provider/Stack/why_kid";
    let reader = "root/why_app/Provider/Stack/why_reader";
    let mut t = app_at(Level::Trace, component(why_app, ()));
    // A first render is for its props.
    assert_eq!(whys(&drain(&mut t), kid), [Why::Props]);
    let [props, shade, scroll, own] = handles();

    own.set(1);
    t.frame();
    assert_eq!(whys(&drain(&mut t), kid), [Why::State]);

    props.set(1);
    t.frame();
    let d = drain(&mut t);
    assert_eq!(whys(&d, "root/why_app"), [Why::State]);
    assert_eq!(whys(&d, kid), [Why::Props]);

    shade.set(1);
    t.frame();
    let d = drain(&mut t);
    assert_eq!(whys(&d, reader), [Why::Context]);
    assert_eq!(whys(&d, kid).len(), 0, "equal props skip it");

    // Its props are the same, its parent made it scroll, so it renders
    // its children through a window.
    scroll.set(1);
    t.frame();
    assert_eq!(whys(&drain(&mut t), kid), [Why::Parent]);
}

#[cfg(feature = "instrument")]
fn split(_cx: &mut Cx, _: &()) -> Element {
    Stack::new()
        .child(component(card, ()).key("plain"))
        .child(component(card, ()).key("slow").instrument(Level::Trace))
        .into()
}

#[cfg(feature = "instrument")]
#[test]
fn a_subtree_level_traces_only_that_subtree() {
    let mut t = app_at(Level::Off, component(split, ()));
    let d = drain(&mut t);
    let slow = "root/split/Stack/card#slow";
    assert_ne!(d.spans.len(), 0);
    for s in &d.spans {
        assert!(
            s.path.starts_with(slow),
            "{} is outside the subtree",
            s.path
        );
    }
    span(&d, slow, SpanKind::Render);
    span(&d, &format!("{slow}/Stack/leaf"), SpanKind::Render);
    span(&d, &format!("{slow}/Stack/leaf/Text"), SpanKind::Draw);
    assert!(d.metrics.containers.keys().all(|p| p.starts_with(slow)));
    assert_eq!(d.metrics.containers[slow].renders, 1);
}

#[cfg(feature = "instrument")]
fn hushed(_cx: &mut Cx, _: &()) -> Element {
    Stack::new()
        .child(component(card, ()).key("loud"))
        .child(component(card, ()).key("quiet").instrument(Level::Off))
        .into()
}

#[cfg(feature = "instrument")]
#[test]
fn off_inside_a_traced_subtree_turns_it_off_below() {
    let mut t = app_at(Level::Trace, component(hushed, ()));
    let d = drain(&mut t);
    let quiet = "root/hushed/Stack/card#quiet";
    assert!(d.spans.iter().all(|s| !s.path.starts_with(quiet)));
    assert!(d.metrics.containers.keys().all(|p| !p.starts_with(quiet)));
    span(
        &d,
        "root/hushed/Stack/card#loud/Stack/leaf",
        SpanKind::Render,
    );
}

#[cfg(feature = "instrument")]
#[test]
fn custom_spans_and_metrics_show_up_by_name() {
    let mut t = app_at(Level::Trace, component(counted, ()));
    let d = drain(&mut t);
    let render = span(&d, "root/counted", SpanKind::Render);
    let parse = span(&d, "root/counted", SpanKind::Custom("parse"));
    let inner = span(&d, "root/counted", SpanKind::Custom("inner"));
    assert_eq!(parse.parent, Some(render.id));
    assert_eq!(inner.parent, Some(parse.id));
    let m = &d.metrics.containers["root/counted"];
    assert_eq!(m.counters["rows"], 3);
    assert!((m.gauges["queue"] - 2.5).abs() < f64::EPSILON);
    assert_eq!(m.histograms["fetch"].count, 1);
    assert_eq!(m.histograms["fetch"].total, Duration::from_millis(5));
    assert_eq!(m.spans["parse"].count, 1);

    // Metrics only: the same numbers, no spans.
    let mut t = app_at(Level::Metrics, component(counted, ()));
    let d = drain(&mut t);
    assert_eq!(d.spans.len(), 0);
    let m = &d.metrics.containers["root/counted"];
    assert_eq!(m.counters["rows"], 3);
    assert_eq!(m.spans["parse"].count, 1);
}

#[cfg(feature = "instrument")]
#[test]
fn metrics_count_renders_state_updates_and_frames() {
    let kid = "root/why_app/Provider/Stack/why_kid";
    let mut t = app_at(Level::Metrics, component(why_app, ()));
    let [_, _, _, own] = handles();
    own.set(5);
    t.frame();
    own.set(6);
    t.frame();
    let d = drain(&mut t);
    let m = &d.metrics.containers[kid];
    assert_eq!(m.renders, 3);
    assert_eq!(m.render_time.count, 3);
    assert!(m.render_time.total >= Duration::from_micros(3));
    assert_eq!(m.state_updates, 2);
    assert!(m.layout_time.count >= 1);
    assert!(m.draw_time.count >= 1);
    // The first frame, the resize and one per write.
    assert_eq!(d.metrics.app.frames, 4);
    assert_eq!(d.metrics.app.frame_time.count, 4);
    assert_eq!(d.metrics.app.dirty_last, 1);
    assert_eq!(d.metrics.app.dirty_max, 3);
    assert!(d.metrics.app.live > 5);
    // Metrics add up, a second drain has the same numbers.
    let again = drain(&mut t);
    assert_eq!(again.metrics.app.frames, 4);
    assert_eq!(again.metrics.containers[kid].renders, 3);
}

#[cfg(feature = "instrument")]
#[test]
fn metrics_count_events_handled() {
    let mut t = app_at(Level::Metrics, component(counted, ()));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('x'));
    t.press(KeyCode::Char('y'));
    let d = drain(&mut t);
    assert_eq!(d.metrics.containers["root/counted/Text"].events, 2);
}

#[cfg(feature = "instrument")]
#[test]
fn drain_empties_and_counts_dropped_past_the_cap() {
    let mut t = app_at(Level::Trace, component(busy, ()));
    let d = drain(&mut t);
    assert_eq!(d.spans.len(), MAX_SPANS);
    assert!(d.dropped >= 10, "dropped {}", d.dropped);
    // The newest are kept: the frame's draws come after the busy render.
    assert_eq!(d.spans.last().map(|s| &s.kind), Some(&SpanKind::Draw));
    let again = drain(&mut t);
    assert_eq!(again.spans.len(), 0);
    assert_eq!(again.dropped, 0);
}

#[cfg(feature = "instrument")]
fn busy(cx: &mut Cx, _: &()) -> Element {
    // Only the first render, the resize renders nothing.
    let first = cx.use_ref(|| true);
    if std::mem::replace(&mut *first.borrow_mut(), false) {
        for _ in 0..MAX_SPANS + 10 {
            let _s = cx.span("tick");
        }
    }
    Text::new("busy").into()
}

#[cfg(feature = "instrument")]
struct Grumpy;

#[cfg(feature = "instrument")]
#[derive(Clone)]
struct Ping;

#[cfg(feature = "instrument")]
impl Module for Grumpy {
    fn name(&self) -> &'static str {
        "grumpy"
    }

    fn register(&self, reg: &mut Registry) {
        reg.fallback(|_key, _bus: &mut BusCx| panic!("bad keymap"));
        reg.subscribe(|_: &Ping, _bus: &mut BusCx| panic!("bad subscriber"));
    }
}

#[cfg(feature = "instrument")]
fn pinger(cx: &mut Cx, _: &()) -> Element {
    let bus = cx.use_bus();
    let n = cx.use_state(|| 0u32);
    assert!(n.get() != 1, "bad render");
    Element::from(Text::new("ping"))
        .focusable(true)
        .on_key(move |key| {
            if key.code == KeyCode::Char('p') {
                bus.send(Ping);
                n.set(1);
                return Handled::Yes;
            }
            Handled::No
        })
}

#[cfg(feature = "instrument")]
#[test]
fn failures_show_up_with_where_they_happened() {
    let mut kernel = Kernel::new();
    kernel.module(Grumpy).unwrap_or_else(|e| panic!("{e}"));
    kernel.instrument(Level::Metrics);
    let mut t = TestApp::from_kernel(kernel, component(pinger, ())).size(20, 1);
    t.press(KeyCode::Tab);
    // Nothing handles `z`, the module's keymap panics.
    t.press(KeyCode::Char('z'));
    t.press(KeyCode::Char('p'));
    let d = drain(&mut t);
    let at: Vec<(&Origin, &str)> = d
        .failures
        .iter()
        .map(|f| (&f.at, f.message.as_str()))
        .collect();
    assert!(
        at.contains(&(&Origin::Module("grumpy"), "bad keymap")),
        "{at:?}"
    );
    assert!(
        at.contains(&(&Origin::Module("grumpy"), "bad subscriber")),
        "{at:?}"
    );
    assert!(
        at.contains(&(&Origin::Container("root/pinger".to_owned()), "bad render")),
        "{at:?}"
    );
    assert_eq!(d.metrics.containers["root/pinger"].failures, 1);
    assert_eq!(drain(&mut t).failures.len(), 0, "drained");
}

#[cfg(not(feature = "instrument"))]
#[test]
fn without_the_feature_nothing_records() {
    let mut t = app_at(Level::Trace, component(counted, ()));
    t.frame();
    let d = t.with(Kernel::drain);
    assert_eq!(d.spans.len(), 0);
    assert_eq!(d.metrics.containers.len(), 0);
    assert_eq!(d.metrics.app.frames, 0);
}

#[test]
fn levels_parse_from_their_names() {
    assert_eq!("trace".parse(), Ok(Level::Trace));
    assert_eq!(" Metrics ".parse(), Ok(Level::Metrics));
    assert_eq!("off".parse(), Ok(Level::Off));
    assert!("loud".parse::<Level>().is_err());
    // Unused without the feature, keeps the helpers built either way.
    let _ = (leaf, card, tree);
}

#[cfg(feature = "instrument")]
#[test]
fn metrics_for_list_rows_stay_bounded_as_you_scroll() {
    let mut kernel = Kernel::new();
    kernel.instrument(Level::Metrics);
    let list = i3tui_kernel::VirtualList::new(10_000_000, |i| Text::new(format!("row {i}")).into());
    let mut t = TestApp::from_kernel(kernel, list.into());
    for _ in 0..500 {
        t.press(KeyCode::PageDown);
    }
    let kept = t.with(Kernel::drain).metrics.containers.len();
    // About 120 rows are mounted at a time.
    assert!(
        kept < 1_000,
        "{kept} containers' metrics kept after scrolling"
    );
}

#[cfg(feature = "instrument")]
fn comes_and_goes(cx: &mut Cx, _: &()) -> Element {
    let shown = cx.use_state(|| true);
    let list = i3tui_kernel::VirtualList::new(10_000_000, |i| Text::new(format!("row {i}")).into());
    let mut stack = Stack::new();
    if shown.get() {
        stack = stack.child(component(leaf, ()));
    }
    Element::from(stack.child(Element::from(list).focusable(true))).on_key(move |key| {
        if key.code == KeyCode::Char('t') {
            shown.update(|s| *s = !*s);
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[cfg(feature = "instrument")]
#[test]
fn a_container_mounted_again_keeps_its_metrics_however_many_go() {
    let mut kernel = Kernel::new();
    kernel.instrument(Level::Metrics);
    let mut t = TestApp::from_kernel(kernel, component(comes_and_goes, ()));
    let path = "root/comes_and_goes/Stack/leaf";
    let renders = |t: &mut TestApp| {
        t.with(Kernel::drain)
            .metrics
            .containers
            .get(path)
            .map(|m| m.renders)
    };
    assert_eq!(renders(&mut t), Some(1));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('t'));
    t.press(KeyCode::Char('t'));
    assert_eq!(renders(&mut t), Some(2));
    for _ in 0..500 {
        t.press(KeyCode::PageDown);
    }
    assert_eq!(
        renders(&mut t),
        Some(2),
        "a mounted container's metrics went"
    );
}

/// A row that counts its unmounts.
#[cfg(feature = "instrument")]
fn counts_unmounts(cx: &mut Cx, i: &u64) -> Element {
    let gone = cx.counter("unmounts");
    cx.use_effect((), move |()| move || gone.add(1));
    Text::new(format!("row {i}")).into()
}

#[cfg(feature = "instrument")]
#[test]
fn a_counter_in_a_cleanup_keeps_metrics_for_list_rows_bounded() {
    let mut kernel = Kernel::new();
    kernel.instrument(Level::Metrics);
    let list = i3tui_kernel::VirtualList::new(10_000_000, |i| component(counts_unmounts, i));
    let mut t = TestApp::from_kernel(kernel, list.into());
    for _ in 0..500 {
        t.press(KeyCode::PageDown);
    }
    let kept = t.with(Kernel::drain).metrics.containers.len();
    // About 120 rows are mounted at a time, and 512 that went are kept.
    assert!(
        kept < 1_000,
        "{kept} containers' metrics kept after scrolling"
    );
}
