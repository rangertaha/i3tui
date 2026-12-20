//! Composition tests: components put inside each other in many ways,
//! and the checks that must hold whatever the nesting. See the
//! "Composition tests" part of docs/kernel/testing.md.
//!
//! A [`Catalog`] holds [`Sample`]s, each a component that can make a
//! sample of itself, and for containers, wrap another. [`tree`] and
//! [`script`] generate trees from a catalog and what to do to them, and
//! [`check`] says whether the app still keeps every invariant.
//!
//! ```
//! use i3tui_kernel::testing::compose::{self, Catalog};
//!
//! let catalog = Catalog::kernel();
//! let scroll = catalog.containers().find(|s| s.name() == "ScrollView").unwrap();
//! let button = catalog.components().find(|s| s.name() == "Button").unwrap();
//! let mut t = compose::app(scroll.wrap(button.sample(1), 1), 60, 12);
//! assert_eq!(compose::check(&mut t), Ok(()));
//! ```
//!
//! Another crate adds its components to [`Catalog::kernel`] with
//! [`Catalog::register`], and its own checks with [`check_with`].

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::fmt;
use std::rc::Rc;

use proptest::collection::vec;
use proptest::prelude::*;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Modifier, Style};

use super::{Signal, Step, TestApp};
use crate::canvas::Canvas;
use crate::draw::{Draw, DrawCx, Text, leaf};
use crate::element::{Element, Fragment, Stack};
use crate::event::{Handled, KeyCode, Mods};
use crate::layout::{Children, Layout, Limits, Size};
use crate::{
    Cx, ErrorBoundary, FocusScope, KeepAlive, Kernel, Mount, Provider, Scroll, SharedId, Viewport,
    VirtualList, component,
};

pub use super::invariants::{Check, Violation, check, check_with};

/// A component the composition tests can use: it makes a sample of
/// itself from a seed, and a container wraps another element too.
pub trait Sample {
    /// Its name, for failing cases.
    fn name(&self) -> &'static str;

    /// One of it, varied by `seed`.
    fn sample(&self, seed: u64) -> Element;

    /// Whether it holds other elements, so [`Sample::wrap`] means something.
    fn container(&self) -> bool {
        false
    }

    /// It holding `inner`, varied by `seed`. A component that holds
    /// nothing gives its sample.
    fn wrap(&self, inner: Element, seed: u64) -> Element {
        drop(inner);
        self.sample(seed)
    }
}

/// The samples trees are built from.
#[derive(Clone, Default)]
pub struct Catalog {
    samples: Vec<Rc<dyn Sample>>,
}

impl Catalog {
    /// An empty catalog.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The kernel's own: text, a focusable button, a counter, keyed and
    /// virtual lists, a reader of context, a component that panics on
    /// some seeds and a shared container placed twice; and the
    /// containers that hold them, a focusable pane and a modal among them.
    #[must_use]
    pub fn kernel() -> Self {
        let mut catalog = Self::new();
        for sample in kernel_samples() {
            catalog.register(Box::new(sample));
        }
        catalog
    }

    /// Adds `sample`.
    pub fn register(&mut self, sample: Box<dyn Sample>) {
        self.samples.push(Rc::from(sample));
    }

    /// Every sample, containers too.
    pub fn components(&self) -> impl Iterator<Item = &dyn Sample> {
        self.samples.iter().map(|sample| &**sample)
    }

    /// The samples that hold others.
    pub fn containers(&self) -> impl Iterator<Item = &dyn Sample> {
        self.components().filter(|sample| sample.container())
    }

    /// How many samples it has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether it has none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    fn indices(&self, containers: bool) -> Vec<usize> {
        (0..self.samples.len())
            .filter(|at| self.samples[*at].container() == containers)
            .collect()
    }
}

/// A kernel with what the samples need: the shared containers the
/// shared sample places.
#[must_use]
pub fn kernel() -> Kernel {
    let mut kernel = Kernel::new();
    let id = kernel.spawn(component(shared_content, ()));
    debug_assert_eq!(id, shared_id());
    let id = kernel.spawn(component(pair_content, ()));
    debug_assert_eq!(id, nth_shared_id(PAIR));
    let id = kernel.spawn(component(nested_content, ()));
    debug_assert_eq!(id, nth_shared_id(NESTED));
    kernel
}

/// `root` in an app made by [`kernel`], at `width`×`height`.
#[must_use]
pub fn app(root: Element, width: u16, height: u16) -> TestApp {
    TestApp::from_maker(kernel, root).size(width, height)
}

/// Keeps the panics the samples plant on purpose from printing; any
/// other panic prints as before. The panic hook is the whole process's,
/// so call it at the top of each test that uses the samples.
pub fn quiet_planted_panics() {
    static QUIET: std::sync::Once = std::sync::Once::new();
    QUIET.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let payload = info.payload();
            let text = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
            if !text.is_some_and(|text| text.starts_with(PLANTED)) {
                before(info);
            }
        }));
    });
}

/// How every panic the samples plant starts.
const PLANTED: &str = "compose: planted";

/// A generated tree: which sample at each place, with its seed.
#[derive(Clone)]
pub struct TreeSpec {
    catalog: Catalog,
    root: Shape,
}

/// One place in a generated tree.
#[derive(Clone, Debug)]
struct Shape {
    sample: usize,
    seed: u64,
    /// Empty for a sample that holds nothing.
    children: Vec<Shape>,
}

impl TreeSpec {
    /// The tree as an element.
    #[must_use]
    pub fn element(&self) -> Element {
        self.build(&self.root)
    }

    /// The tree in an app made by [`kernel`], at `width`×`height`.
    #[must_use]
    pub fn app(&self, width: u16, height: u16) -> TestApp {
        app(self.element(), width, height)
    }

    /// Whether a sample named `inner` sits anywhere under one named
    /// `outer`.
    #[must_use]
    pub fn nests(&self, outer: &str, inner: &str) -> bool {
        self.find(&self.root, outer, inner, false)
    }

    fn find(&self, shape: &Shape, outer: &str, inner: &str, under: bool) -> bool {
        let name = self.catalog.samples[shape.sample].name();
        if under && name == inner {
            return true;
        }
        let under = under || name == outer;
        shape
            .children
            .iter()
            .any(|child| self.find(child, outer, inner, under))
    }

    fn build(&self, shape: &Shape) -> Element {
        let sample = &self.catalog.samples[shape.sample];
        if !sample.container() {
            return sample.sample(shape.seed);
        }
        let inner = match shape.children.as_slice() {
            [one] => self.build(one),
            many => many
                .iter()
                .fold(Fragment::new(), |fragment, child| {
                    fragment.child(self.build(child))
                })
                .into(),
        };
        sample.wrap(inner, shape.seed)
    }

    fn show(&self, shape: &Shape, f: &mut fmt::Formatter<'_>, depth: usize) -> fmt::Result {
        let sample = &self.catalog.samples[shape.sample];
        writeln!(f, "{:depth$}{}({})", "", sample.name(), shape.seed)?; // ascii: an indent
        for child in &shape.children {
            self.show(child, f, depth + 2)?;
        }
        Ok(())
    }
}

impl fmt::Debug for TreeSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f)?;
        self.show(&self.root, f, 0)
    }
}

/// Trees from `catalog`, at most `depth` containers deep and `width`
/// children wide.
///
/// # Panics
///
/// When the catalog has no sample that holds nothing, as every branch
/// ends in one.
pub fn tree(catalog: &Catalog, depth: u8, width: u8) -> impl Strategy<Value = TreeSpec> + use<> {
    let leaves = catalog.indices(false);
    let containers = catalog.indices(true);
    assert!(
        !leaves.is_empty(),
        "a catalog needs a sample that holds nothing"
    );
    let seed = || 0..1000u64;
    let leaf = (proptest::sample::select(leaves), seed()).prop_map(|(sample, seed)| Shape {
        sample,
        seed,
        children: Vec::new(),
    });
    let width = usize::from(width);
    let shapes = if containers.is_empty() {
        leaf.boxed()
    } else {
        // Enough places to nest and fan out, few enough that a check
        // after every step stays quick.
        leaf.prop_recursive(
            u32::from(depth),
            40,
            u32::try_from(width).unwrap_or(1),
            move |inner| {
                (
                    proptest::sample::select(containers.clone()),
                    seed(),
                    vec(inner, 0..=width),
                )
                    .prop_map(|(sample, seed, children)| Shape {
                        sample,
                        seed,
                        children,
                    })
            },
        )
        .boxed()
    };
    let catalog = catalog.clone();
    shapes.prop_map(move |root| TreeSpec {
        catalog: catalog.clone(),
        root,
    })
}

/// What a script starts at and does.
#[derive(Clone, Debug)]
pub struct Script {
    /// Width it starts at.
    pub width: u16,
    /// Height it starts at.
    pub height: u16,
    /// What it does, in order.
    pub steps: Vec<Step>,
}

/// The widths scripts start at and resize across: either side of each
/// breakpoint.
pub const WIDTHS: [u16; 5] = [40, 60, 100, 140, 180];

/// Heights scripts use.
const HEIGHTS: [u16; 4] = [8, 12, 20, 30];

/// Scripts of `steps` steps: keys (Tab, Shift+Tab, arrows, pages,
/// Enter), clicks on focusables and anywhere, the wheel, resizes across
/// [`WIDTHS`], keyed reorders, state changes and posts.
pub fn script(steps: usize) -> impl Strategy<Value = Script> {
    let key = proptest::sample::select(vec![
        KeyCode::Tab,
        KeyCode::BackTab,
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::Enter,
    ])
    .prop_map(|code| Step::Key(code, Mods::NONE));
    let width = proptest::sample::select(WIDTHS.to_vec());
    let height = proptest::sample::select(HEIGHTS.to_vec());
    let step = prop_oneof![
        6 => key,
        3 => any::<u16>().prop_map(Step::ClickFocusable),
        1 => (0..180u16, 0..30u16).prop_map(|(x, y)| Step::Click(x, y)),
        2 => (0..180u16, 0..30u16, any::<bool>()).prop_map(|(x, y, down)| Step::Wheel { x, y, down }),
        1 => (width.clone(), height.clone()).prop_map(|(w, h)| Step::Resize(w, h)),
        1 => (0..1000u64).prop_map(|n| Step::Signal(Signal::Reorder(n))),
        1 => (0..1000u64).prop_map(|n| Step::Signal(Signal::Set(n))),
        1 => (0..1000u64).prop_map(|n| Step::Signal(Signal::Post(n))),
    ];
    (width, height, vec(step, steps)).prop_map(|(width, height, steps)| Script {
        width,
        height,
        steps,
    })
}

/// A sample made of a plain function.
enum Fns {
    /// One that holds nothing, made from a seed.
    Leaf(&'static str, fn(u64) -> Element),
    /// A container, made around what it holds.
    Holder(&'static str, fn(Element, u64) -> Element),
}

impl Sample for Fns {
    fn name(&self) -> &'static str {
        match self {
            Self::Leaf(name, _) | Self::Holder(name, _) => name,
        }
    }

    fn sample(&self, seed: u64) -> Element {
        match self {
            Self::Leaf(_, make) => make(seed),
            Self::Holder(_, wrap) => wrap(Text::new(words(seed)).into(), seed),
        }
    }

    fn container(&self) -> bool {
        matches!(self, Self::Holder(..))
    }

    fn wrap(&self, inner: Element, seed: u64) -> Element {
        match self {
            Self::Leaf(_, make) => make(seed),
            Self::Holder(_, wrap) => wrap(inner, seed),
        }
    }
}

fn kernel_samples() -> Vec<Fns> {
    let leaf = Fns::Leaf;
    let holder = Fns::Holder;
    vec![
        leaf("Text", |seed| Text::new(words(seed)).into()),
        leaf("Button", |seed| component(button, seed)),
        leaf("Counter", |seed| component(counter, seed)),
        leaf("KeyedList", |seed| component(keyed_list, seed)),
        leaf("Rows", rows_list),
        leaf("BigList", |_| big_list()),
        leaf("Reader", |_| component(reader, ())),
        leaf("Panicky", |seed| component(panicky, seed)),
        leaf("Shared", |seed| {
            // One button, two, or two around another shared container.
            let id = match seed % 10 {
                1 | 4 => nth_shared_id(PAIR),
                2 | 7 => nth_shared_id(NESTED),
                _ => shared_id(),
            };
            Element::from(Stack::new().child(Mount::of(id)).child(Mount::of(id))).layout(Halves)
        }),
        holder("Stack", |inner, seed| {
            let stack = Stack::new().child(inner);
            if seed % 3 == 0 {
                stack.child(Text::new("on top")).into()
            } else {
                stack.into()
            }
        }),
        holder("Columns", |inner, seed| {
            let stack = Stack::new().child(inner);
            let stack = if seed % 2 == 0 {
                stack.child(component(button, seed))
            } else {
                stack
            };
            Element::from(stack).layout(Columns)
        }),
        holder("RowsOf", |inner, seed| {
            let stack = Stack::new().child(Text::new(words(seed))).child(inner);
            Element::from(stack).layout(Split)
        }),
        holder("Fragment", |inner, seed| {
            let fragment = Fragment::new().child(inner);
            if seed % 2 == 0 {
                fragment.child(Text::new(words(seed))).into()
            } else {
                fragment.into()
            }
        }),
        holder("Provider", |inner, seed| {
            Provider::new(Shade(seed % 7)).child(inner).into()
        }),
        holder("Pane", |inner, seed| {
            // Focusable itself, with focusables inside, its title the
            // part a click focuses it by.
            let stack = Stack::new().child(Text::new(words(seed))).child(inner);
            Element::from(stack).layout(Split).focusable(true)
        }),
        holder("FocusScope", |inner, _| FocusScope::new(inner).into()),
        holder("ErrorBoundary", |inner, _| ErrorBoundary::new(inner).into()),
        holder("KeepAlive", |inner, seed| {
            component(keep_alive, (Slot(Rc::new(inner)), seed))
        }),
        holder("ScrollView", |inner, seed| {
            Element::from(Stack::new().child(inner).child(Text::new(words(seed))))
                .scroll(Scroll::Vertical)
        }),
        holder("ListOf", |inner, seed| {
            let inner = Rc::new(inner);
            VirtualList::new(1 + seed % 4, move |_| (*inner).clone()).into()
        }),
        holder("Modal", |inner, seed| {
            component(modal, (Slot(Rc::new(inner)), seed))
        }),
        holder("Responsive", |inner, _| {
            component(responsive, Slot(Rc::new(inner)))
        }),
    ]
}

/// The id [`kernel`]'s first shared container gets: the first a kernel
/// gives.
fn shared_id() -> SharedId {
    nth_shared_id(0)
}

/// Which of [`kernel`]'s shared containers holds two buttons.
const PAIR: u64 = 1;
/// Which of [`kernel`]'s shared containers holds the pair between two
/// buttons.
const NESTED: u64 = 2;

/// The id of the shared container [`kernel`] spawns `n`th, from 0.
fn nth_shared_id(n: u64) -> SharedId {
    serde_json::from_value(serde_json::Value::from(n))
        .unwrap_or_else(|_| unreachable!("a shared id reads from a number"))
}

/// A few words from `seed`, some long enough to be cut.
fn words(seed: u64) -> String {
    const WORDS: [&str; 6] = [
        "disk",
        "net",
        "a much longer line of text that gets cut",
        "cpu",
        "",
        "宽 text",
    ];
    let at = usize::try_from(seed % WORDS.len() as u64).unwrap_or(0);
    format!("{}{}", WORDS[at], seed % 10)
}

/// An element as props, equal only to itself, so a component holding
/// one renders again whenever its parent gives it a new one.
#[derive(Clone)]
struct Slot(Rc<Element>);

impl PartialEq for Slot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What a provider sample gives below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shade(u64);

/// One line the samples draw, and what they show in it: a count for
/// those that count, and whether it's state that must survive its
/// siblings moving. Drawn reversed when focused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Label {
    pub(crate) text: String,
    /// What Enter and a click add one to.
    pub(crate) count: Option<u64>,
    /// Shows a keyed row's own state.
    pub(crate) keyed: bool,
}

impl Label {
    fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            count: None,
            keyed: false,
        }
    }
}

impl Draw for Label {
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        let style = if cx.focused() {
            Style::default().add_modifier(Modifier::REVERSED)
        } else {
            Style::default()
        };
        // Named a part, so the click checks click it part by part too.
        let area = c.area();
        let mut c = c.part(crate::PartId::named("label"), area);
        c.text((0, 0), &i3tui_text::cells::CellStr::new(&self.text), style);
    }

    fn measure(&self, limits: Limits) -> Size {
        let width = i3tui_text::cells::width(&self.text).get();
        limits.clamp(Size { width, height: 1 })
    }
}

/// A focusable line with a count that Enter and a click both add one to.
fn button(cx: &mut Cx, seed: &u64) -> Element {
    let count = cx.use_state(|| seed % 10);
    cx.use_subscribe(move |signal: &Signal| {
        if let Signal::Set(n) = signal {
            count.set(*n);
        }
    });
    counting(
        Label {
            text: format!("btn {}", count.get()),
            count: Some(count.get()),
            keyed: false,
        },
        move || count.update(|n| *n += 1),
    )
}

/// `label` as a focusable leaf that runs `add` on Enter and on a click.
fn counting(label: Label, add: impl Fn() + Clone + 'static) -> Element {
    let on_click = add.clone();
    leaf(label)
        .focusable(true)
        .on_key(move |key| {
            if key.code == KeyCode::Enter {
                add();
                Handled::Yes
            } else {
                Handled::No
            }
        })
        .on_click(move |_| {
            on_click();
            Handled::Yes
        })
}

/// Posted by a counter to itself.
struct Bump;

/// A count that posts grow and set changes.
fn counter(cx: &mut Cx, seed: &u64) -> Element {
    let count = cx.use_state(|| *seed);
    let sender = cx.sender();
    cx.use_subscribe(move |signal: &Signal| match signal {
        Signal::Post(_) => sender.post(Box::new(Bump)),
        Signal::Set(n) => count.set(*n),
        Signal::Reorder(_) => {}
    });
    if cx.use_posted::<Bump>().is_some() {
        count.update(|n| *n += 1);
    }
    leaf(Label::new(format!("count {}", count.get())))
}

/// Keyed rows, each with state of its own, moved by reorders and grown
/// and shrunk by state changes.
fn keyed_list(cx: &mut Cx, seed: &u64) -> Element {
    let order = cx.use_state(|| (0..2 + seed % 4).collect::<Vec<u64>>());
    cx.use_subscribe(move |signal: &Signal| match signal {
        Signal::Reorder(n) => order.update(|order| shuffle(order, *n)),
        Signal::Set(n) if n % 5 == 0 => order.update(|order| {
            let len = 1 + n % 7;
            order.retain(|key| *key < len);
            for key in 0..len {
                if !order.contains(&key) {
                    order.push(key);
                }
            }
        }),
        _ => {}
    });
    let rows = order.get().into_iter().fold(Stack::new(), |stack, key| {
        stack.child(component(keyed_row, key).key(key))
    });
    Element::from(rows).layout(Split)
}

/// A keyed row, its count its own state.
fn keyed_row(cx: &mut Cx, key: &u64) -> Element {
    let count = cx.use_state(|| key * 10);
    let key10 = key * 10;
    cx.use_subscribe(move |signal: &Signal| {
        if let Signal::Set(n) = signal {
            count.set(key10 + n);
        }
    });
    counting(
        Label {
            text: format!("k{key}={}", count.get()),
            count: Some(count.get()),
            keyed: true,
        },
        move || count.update(|n| *n += 1),
    )
}

/// Moves `order` round by `n`, and swaps a pair, so the same `n` always
/// gives the same order.
pub(crate) fn shuffle(order: &mut [u64], n: u64) {
    if order.is_empty() {
        return;
    }
    let len = order.len() as u64;
    order.rotate_left(usize::try_from(n % len).unwrap_or(0));
    let (a, b) = (
        usize::try_from(n / 3 % len).unwrap_or(0),
        usize::try_from(n / 7 % len).unwrap_or(0),
    );
    order.swap(a, b);
}

/// A short list of focusable rows, Tab told which can take focus.
fn rows_list(seed: u64) -> Element {
    let len = [0, 1, 7, 15][usize::try_from(seed % 4).unwrap_or(0)];
    VirtualList::new(len, |i| {
        leaf(Label::new(format!("row {i}"))).focusable(true)
    })
    .focusable_rows(|_| true)
    .into()
}

/// Ten million rows nothing in can take focus. Without a hint Tab looks
/// at most three windows ahead a press, and a short overscan keeps those
/// small. With a hint it would ask about every row past the window on
/// each press, too slow for a check after every step.
fn big_list() -> Element {
    Element::from(VirtualList::new(10_000_000, |i| {
        Text::new(format!("line {i}")).into()
    }))
    .overscan(2)
}

/// Shows what the nearest provider sample gives.
fn reader(cx: &mut Cx, _: &()) -> Element {
    let text = match cx.use_context::<Shade>() {
        Some(Shade(n)) => format!("shade {n}"),
        None => "no shade".to_owned(),
    };
    leaf(Label::new(text))
}

/// Panics on purpose: in its first render on some seeds, in a leaf's
/// draw on others, and on the rest when set to an odd number.
fn panicky(cx: &mut Cx, seed: &u64) -> Element {
    let set = cx.use_state(|| 0_u64);
    cx.use_subscribe(move |signal: &Signal| {
        if let Signal::Set(n) = signal {
            set.set(*n);
        }
    });
    match seed % 3 {
        0 => panic!("compose: planted panic in render"),
        1 => leaf(Boom),
        _ if set.get() % 2 == 1 => panic!("compose: planted panic on {}", set.get()),
        _ => leaf(Label::new(format!("calm {}", set.get()))),
    }
}

/// A leaf whose draw panics.
#[derive(Clone, PartialEq)]
struct Boom;

impl Draw for Boom {
    fn draw(&self, _c: &mut Canvas<'_>, _cx: &DrawCx) {
        panic!("compose: planted panic in draw");
    }
}

/// What the shared container shows: a button and a line.
fn shared_content(_cx: &mut Cx, _: &()) -> Element {
    Element::from(
        Stack::new()
            .child(Text::new("shared"))
            .child(component(button, 3)),
    )
    .layout(Split)
}

/// A shared container with two buttons, one over the other.
fn pair_content(_cx: &mut Cx, _: &()) -> Element {
    Element::from(
        Stack::new()
            .child(component(button, 4))
            .child(component(button, 5)),
    )
    .layout(Split)
}

/// A shared container that places the pair between two buttons.
fn nested_content(_cx: &mut Cx, _: &()) -> Element {
    Element::from(
        Stack::new()
            .child(component(button, 6))
            .child(Mount::of(nth_shared_id(PAIR)))
            .child(component(button, 7)),
    )
    .layout(Split)
}

/// Keeps its child alive, hidden or not as state changes say.
fn keep_alive(cx: &mut Cx, props: &(Slot, u64)) -> Element {
    let (slot, seed) = props;
    let toggles = seed % 2 == 0;
    let hidden = cx.use_state(|| false);
    cx.use_subscribe(move |signal: &Signal| {
        if let Signal::Set(n) = signal
            && toggles
        {
            hidden.set(n % 2 == 1);
        }
    });
    KeepAlive::new((*slot.0).clone())
        .hidden(hidden.get())
        .into()
}

/// Its child as a modal, open or shut as state changes say.
fn modal(cx: &mut Cx, props: &(Slot, u64)) -> Element {
    let (slot, seed) = props;
    let open = cx.use_state(|| seed % 2 == 0);
    cx.use_subscribe(move |signal: &Signal| {
        if let Signal::Set(n) = signal {
            open.set(n % 2 == 0);
        }
    });
    Element::from(Stack::new().child((*slot.0).clone())).modal(open.get())
}

/// Its children side by side when wide, one under another when narrow.
fn responsive(cx: &mut Cx, slot: &Slot) -> Element {
    let wide = cx
        .use_context::<Viewport>()
        .is_some_and(|viewport| viewport.width >= 100);
    let stack = Element::from(Stack::new().child((*slot.0).clone()));
    if wide {
        stack.layout(Columns)
    } else {
        stack.layout(Split)
    }
}

/// Children side by side, the width shared out.
struct Columns;

impl Layout for Columns {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for (x, width) in share(area.x, area.width, children.len()) {
            out.push(Rect::new(x, area.y, width, area.height));
        }
    }
}

/// Children one under another, the height shared out.
struct Split;

impl Layout for Split {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for (y, height) in share(area.y, area.height, children.len()) {
            out.push(Rect::new(area.x, y, area.width, height));
        }
    }
}

/// Two children one over the other, the same size, the odd row left
/// empty: so both placements of a shared container are laid out alike.
struct Halves;

impl Layout for Halves {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let half = (area.height / 2).max(area.height.min(1));
        for at in 0..children.len() {
            let at = u16::try_from(at).unwrap_or(u16::MAX);
            let rect = if at < 2 {
                let y = (at * half).min(area.height.saturating_sub(half));
                Rect::new(area.x, area.y + y, area.width, half)
            } else {
                Rect::ZERO
            };
            out.push(rect);
        }
    }
}

/// `length` cells from `start` shared out among `n`, the first ones a
/// cell longer when it doesn't divide. With fewer cells than children
/// the last ones get nothing, which hides them.
fn share(start: u16, length: u16, n: usize) -> impl Iterator<Item = (u16, u16)> {
    let n16 = u16::try_from(n.max(1)).unwrap_or(u16::MAX);
    let (each, extra) = (length / n16, length % n16);
    let mut at = start;
    (0..n16).take(n).map(move |i| {
        let size = each + u16::from(i < extra);
        let here = at;
        at += size;
        (here, size)
    })
}
