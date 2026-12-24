//! Moving round the component tree by keys: `Alt-h/j/k/l` and `Ctrl-w`
//! by where things are, `Alt-a`/`Alt-Shift-a` up and down the tree, the jump
//! list, counts, and the key modes.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ratatui_core::layout::Rect;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Children, Cx, Dir, Element, Handled, KeyCode, KeyMode, Layout, Limits, Mods, Resize, Size,
    Stack, TabMove, Text, component,
};

/// Four children, two over two.
struct Grid;

impl Layout for Grid {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let (w, h) = (area.width / 2, area.height / 2);
        for i in 0..children.len() {
            let (col, row) = (i % 2, i / 2);
            let (col, row) = (
                u16::try_from(col).unwrap_or(0),
                u16::try_from(row).unwrap_or(0),
            );
            out.push(Rect::new(area.x + col * w, area.y + row * h, w, h));
        }
    }
}

fn cell(name: &str) -> Element {
    Element::from(Text::new(name)).focusable(true).key(name)
}

fn grid() -> TestApp {
    let root = ["a", "b", "c", "d"]
        .into_iter()
        .fold(Stack::new(), |s, name| s.child(cell(name)));
    let mut t = TestApp::new(Element::from(root).layout(Grid)).size(20, 4);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    t
}

fn at(t: &TestApp) -> String {
    let path = t.focused().unwrap_or_default();
    path.rsplit('#').next().unwrap_or_default().to_owned()
}

#[test]
fn alt_and_the_arrow_keys_move_by_where_things_are() {
    let mut t = grid();
    assert_eq!(at(&t), "a");
    let go = |t: &mut TestApp, code, mods| {
        t.press_with(code, mods);
        t.frame();
        at(t)
    };
    assert_eq!(go(&mut t, KeyCode::Char('l'), Mods::ALT), "b");
    assert_eq!(go(&mut t, KeyCode::Char('j'), Mods::ALT), "d");
    assert_eq!(go(&mut t, KeyCode::Left, Mods::ALT), "c");
    assert_eq!(go(&mut t, KeyCode::Char('k'), Mods::ALT), "a");
    // Nothing that way: it stays.
    assert_eq!(go(&mut t, KeyCode::Char('h'), Mods::ALT), "a");
    // Neovim's way.
    t.press_with(KeyCode::Char('w'), Mods::CTRL);
    assert_eq!(go(&mut t, KeyCode::Char('l'), Mods::NONE), "b");
    t.press_with(KeyCode::Char('w'), Mods::CTRL);
    assert_eq!(go(&mut t, KeyCode::Char('j'), Mods::NONE), "d");
}

/// Side by side, each as wide as the next.
struct Across;

impl Layout for Across {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let n = u16::try_from(children.len().max(1)).unwrap_or(1);
        let w = area.width / n;
        out.extend((0..n).map(|i| Rect::new(area.x + i * w, area.y, w, area.height)));
    }
}

/// One over the other, each as tall as the next.
struct Over;

impl Layout for Over {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let n = u16::try_from(children.len().max(1)).unwrap_or(1);
        let h = area.height / n;
        out.extend((0..n).map(|i| Rect::new(area.x, area.y + i * h, area.width, h)));
    }
}

fn split(layout: impl Layout, children: impl IntoIterator<Item = Element>) -> Element {
    let stack = children.into_iter().fold(Stack::new(), Stack::child);
    Element::from(stack).layout(layout)
}

/// `root` with the focus on its first stop, and what `keys` go through.
fn walk(root: Element, keys: &str) -> Vec<String> {
    let mut t = TestApp::new(root).size(40, 12);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    keys.chars()
        .map(|c| {
            t.press(KeyCode::Char(c));
            t.frame();
            at(&t)
        })
        .collect()
}

/// `h j k l` that nothing takes walk the tree as in i3: into a column
/// where the focus last was in it, whatever is level with where it was.
#[test]
fn hjkl_go_back_into_a_container_where_the_focus_last_was() {
    let root = || {
        split(
            Across,
            [
                split(Over, ["a", "b", "c"].map(cell)),
                split(Over, ["x", "y", "z"].map(cell)),
            ],
        )
    };
    // Never in there: what's level. Then where it was last.
    assert_eq!(walk(root(), "jl"), ["b", "y"]);
    assert_eq!(walk(root(), "ljjhjl"), ["x", "y", "z", "a", "b", "z"]);
    // The outer edge: it stays.
    assert_eq!(walk(root(), "khjjj"), ["a", "a", "b", "c", "c"]);
}

/// Of what's side by side along the move, the nearest is entered, however
/// lately the focus was further in.
#[test]
fn a_move_enters_at_the_near_edge() {
    let root = split(Across, [cell("a"), split(Across, ["x", "y"].map(cell))]);
    assert_eq!(walk(root, "llhhl"), ["x", "y", "x", "a", "x"]);
}

/// Out of a container in a container, to what's beside the outer one.
#[test]
fn a_move_goes_up_as_far_as_it_must() {
    let inner = split(Over, [split(Across, ["a", "b"].map(cell)), cell("c")]);
    let root = split(Over, [split(Across, [inner, cell("side")]), cell("foot")]);
    assert_eq!(
        walk(root, "lljhjkkh"),
        ["b", "side", "foot", "foot", "foot", "side", "side", "b"]
    );
}

/// A row of tabs over its pane: down goes in, up goes to what's above,
/// and up from the pane comes back to the row.
#[test]
fn from_a_row_of_tabs_down_goes_in_and_up_goes_above() {
    let pane = split(Over, ["one", "two"].map(cell));
    let tabs = split(Over, [cell("row"), pane]);
    let root = split(Over, [cell("above"), tabs, cell("below")]);
    assert_eq!(
        walk(root, "jjjjkkkk"),
        ["row", "one", "two", "below", "two", "one", "row", "above"]
    );
}

/// The keys are a component's while it takes them, and typing is typing.
#[test]
fn hjkl_stay_where_they_mean_something() {
    let field = Element::from(Text::new("field"))
        .focusable(true)
        .typing(true)
        .key("field");
    assert_eq!(
        walk(split(Across, [field, cell("b")]), "lj"),
        ["field", "field"]
    );
    let choosing = cell("rows").key_mode(KeyMode::Visual);
    assert_eq!(walk(split(Across, [choosing, cell("b")]), "l"), ["rows"]);
}

#[test]
fn a_container_that_takes_the_key_comes_first() {
    let took = Rc::new(Cell::new(false));
    let heard = Rc::clone(&took);
    let a = cell("a").on_key(move |key| {
        if key.code == KeyCode::Char('l') && key.mods == Mods::ALT {
            heard.set(true);
            Handled::Yes
        } else {
            Handled::No
        }
    });
    let root = Stack::new()
        .child(a)
        .child(cell("b"))
        .child(cell("c"))
        .child(cell("d"));
    let mut t = TestApp::new(Element::from(root).layout(Grid)).size(20, 4);
    t.frame();
    t.press(KeyCode::Tab);
    t.press_with(KeyCode::Char('l'), Mods::ALT);
    t.frame();
    assert!(took.get());
    assert_eq!(at(&t), "a", "it stayed");
}

#[test]
fn alt_a_goes_up_the_tree_and_alt_shift_a_back_down() {
    let inner = Stack::new().child(cell("one")).child(cell("two"));
    let outer = Element::from(inner)
        .focusable(true)
        .focus_scope()
        .key("outer");
    let mut t = TestApp::new(Stack::new().child(outer).into()).size(10, 2);
    t.frame();
    for _ in 0..4 {
        if at(&t) == "two" {
            break;
        }
        t.press(KeyCode::Tab);
        t.frame();
    }
    assert_eq!(at(&t), "two");
    let start = at(&t);
    t.press_with(KeyCode::Char('a'), Mods::ALT);
    t.frame();
    assert_eq!(at(&t), "outer");
    t.press_with(KeyCode::Char('A'), Mods(Mods::ALT.0 | Mods::SHIFT.0));
    t.frame();
    assert_eq!(at(&t), start, "back where it was inside");
}

#[test]
fn ctrl_o_goes_back_where_the_focus_was_and_ctrl_i_on_again() {
    let mut t = grid();
    t.press_with(KeyCode::Char('l'), Mods::ALT);
    t.press_with(KeyCode::Char('j'), Mods::ALT);
    t.frame();
    assert_eq!(at(&t), "d");
    let press = |t: &mut TestApp, c| {
        t.press_with(KeyCode::Char(c), Mods::CTRL);
        t.frame();
        at(t)
    };
    assert_eq!(press(&mut t, 'o'), "b");
    assert_eq!(press(&mut t, 'o'), "a");
    assert_eq!(press(&mut t, 'i'), "b");
    assert_eq!(press(&mut t, 'i'), "d");
}

#[test]
fn a_count_comes_with_the_key_after_it() {
    let heard = Rc::new(Cell::new(0u16));
    let got = Rc::clone(&heard);
    let list = cell("list").on_key(move |key| {
        if key.code == KeyCode::Char('j') {
            got.set(key.repeat);
            return Handled::Yes;
        }
        Handled::No
    });
    let mut t = TestApp::new(Stack::new().child(list).into()).size(10, 2);
    t.frame();
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('1'));
    t.press(KeyCode::Char('2'));
    let view = t.view();
    assert_eq!(t.with(|k| k.pending_count(view)), 12);
    t.press(KeyCode::Char('j'));
    assert_eq!(heard.get(), 12);
    t.press(KeyCode::Char('j'));
    assert_eq!(heard.get(), 1, "used once");
}

#[test]
fn the_outermost_that_says_decides_the_mode() {
    let field = Element::from(Text::new("field"))
        .focusable(true)
        .typing(true)
        .key("field");
    let line = Element::from(Stack::new().child(field)).key_mode(KeyMode::Command);
    let rows = Element::from(Text::new("rows"))
        .focusable(true)
        .key_mode(KeyMode::Visual)
        .key("rows");
    let root = Stack::new().child(line).child(rows).child(cell("plain"));
    let mut t = TestApp::new(root.into()).size(10, 3);
    t.frame();
    let view = t.view();
    let mode = |t: &mut TestApp| t.with(|k| k.key_mode(view));
    assert_eq!(mode(&mut t), KeyMode::Normal, "nothing focused");
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(mode(&mut t), KeyMode::Command, "a field in a command line");
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(mode(&mut t), KeyMode::Visual);
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(mode(&mut t), KeyMode::Normal);
}

#[test]
fn resize_mode_tells_hjkl_to_what_takes_it_and_esc_leaves() {
    let told = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&told);
    let panel = Element::from(Stack::new().child(cell("inside"))).on(move |r: &Resize| {
        heard.borrow_mut().push(r.0);
        Handled::Yes
    });
    let mut t = TestApp::new(Stack::new().child(panel).into()).size(10, 2);
    t.frame();
    t.press(KeyCode::Tab);
    let view = t.view();
    t.press_with(KeyCode::Char('r'), Mods::ALT);
    assert_eq!(t.with(|k| k.key_mode(view)), KeyMode::Resize);
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Char('h'));
    t.press(KeyCode::Char('x'));
    t.press(KeyCode::Esc);
    assert_eq!(*told.borrow(), [Dir::Right, Dir::Left]);
    assert_eq!(t.with(|k| k.key_mode(view)), KeyMode::Normal);
}

/// One line each.
struct Lines;

impl Layout for Lines {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            let y = area.y + u16::try_from(i).unwrap_or(0);
            out.push(Rect::new(area.x, y, area.width, 1));
        }
    }
}

// A component's props come by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn badge(cx: &mut Cx, (): &()) -> Element {
    Text::new(cx.use_key_mode().badge()).into()
}

#[test]
fn use_key_mode_renders_again_when_the_mode_changes() {
    let rows = Element::from(Text::new("rows"))
        .focusable(true)
        .key_mode(KeyMode::Visual);
    let root = Element::from(
        Stack::new()
            .child(component(badge, ()))
            .child(Element::from(Text::new("")).focusable(true))
            .child(rows),
    );
    let mut t = TestApp::new(root.layout(Lines)).size(10, 3);
    t.frame();
    let first = |t: &TestApp| {
        t.screen()
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    assert_eq!(first(&t), "N");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(first(&t), "V", "{}", t.screen());
}

/// What tabs round a cell are told, the cell taking the keys `takes`.
fn told_after(takes: &'static str, tree_keys: bool, typed: &str) -> Vec<TabMove> {
    let told = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&told);
    let inside = cell("inside").on_key(move |key| match key.code {
        KeyCode::Char(c) if takes.contains(c) => Handled::Yes,
        _ => Handled::No,
    });
    let tabs = Element::from(Stack::new().child(inside)).on(move |to: &TabMove| {
        heard.borrow_mut().push(*to);
        Handled::Yes
    });
    // Tabs round those hear nothing: the innermost has them.
    let outer = Element::from(Stack::new().child(tabs)).on(|_: &TabMove| panic!("the outer"));
    let mut t = TestApp::new(Stack::new().child(outer).into()).size(10, 2);
    t.kernel_mut().set_tree_keys(tree_keys);
    t.frame();
    t.press(KeyCode::Tab);
    for c in typed.chars() {
        t.press(KeyCode::Char(c));
    }
    told.borrow().clone()
}

#[test]
fn gt_and_the_brackets_reach_the_innermost_tabs() {
    // Whether or not what has the focus takes `g` and the digits.
    for takes in ["", "g", "g0123456789"] {
        let told = |typed| told_after(takes, true, typed);
        assert_eq!(told("gt"), [TabMove::Next(1)], "{takes}");
        assert_eq!(told("gT"), [TabMove::Prev(1)], "{takes}");
        assert_eq!(told("3gt"), [TabMove::To(2)], "{takes}");
        assert_eq!(told("]["), [TabMove::Next(1), TabMove::Prev(1)]);
        assert_eq!(told("ggt"), [], "{takes}");
    }
    // A count nothing took is the brackets' too.
    assert_eq!(told_after("", true, "2]"), [TabMove::Next(2)]);
    // What takes the last key keeps it.
    assert_eq!(told_after("t[", true, "gt["), []);
}

#[test]
fn a_field_that_leaves_a_key_switches_no_tabs() {
    let field = Element::from(Text::new("0"))
        .focusable(true)
        .typing(true)
        .key("field");
    let tabs = Element::from(Stack::new().child(field)).on(|_: &TabMove| panic!("typed"));
    let mut t = TestApp::new(Stack::new().child(tabs).into()).size(10, 2);
    t.frame();
    t.press(KeyCode::Tab);
    t.type_text("gt[]3gT");
}

/// Every key the kernel takes, typed with its keys off: nothing moves,
/// nothing is told, no mode and no count.
#[test]
fn with_the_tree_s_keys_off_the_kernel_takes_none() {
    let moves = |on: bool, keys: &[(KeyCode, Mods)]| {
        let mut t = grid();
        // Somewhere to go back to.
        t.press(KeyCode::Tab);
        t.frame();
        t.kernel_mut().set_tree_keys(on);
        for (code, mods) in keys {
            t.press_with(*code, *mods);
        }
        t.frame();
        let view = t.view();
        let left = t.with(|k| (k.key_mode(view), k.pending_count(view)));
        at(&t) != "b" || left != (KeyMode::Normal, 0)
    };
    let c = KeyCode::Char;
    let window = (c('w'), Mods::CTRL);
    let keys: &[&[(KeyCode, Mods)]] = &[
        &[(c('h'), Mods::ALT)],
        &[(c('j'), Mods::ALT)],
        &[(KeyCode::Left, Mods::ALT)],
        &[(KeyCode::Down, Mods::ALT)],
        &[(c('r'), Mods::ALT)],
        &[(c('o'), Mods::CTRL)],
        &[
            (c('o'), Mods::CTRL),
            (c('i'), Mods::CTRL),
            (c('o'), Mods::CTRL),
        ],
        &[window, (c('h'), Mods::NONE)],
        &[window, (c('w'), Mods::NONE)],
        &[window, (c('W'), Mods::NONE)],
        &[window, (c('p'), Mods::NONE)],
        &[(c('4'), Mods::NONE)],
    ];
    for keys in keys {
        assert!(moves(true, keys), "on, {keys:?}");
        assert!(!moves(false, keys), "off, {keys:?}");
    }
    for typed in ["gt", "gT", "3gt", "[", "]"] {
        assert_eq!(told_after("", true, typed).len(), 1, "on, {typed}");
        assert_eq!(told_after("", false, typed), [], "off, {typed}");
    }
}

#[test]
fn with_the_tree_s_keys_off_alt_a_stays() {
    for on in [true, false] {
        let outer = Element::from(Stack::new().child(cell("in")))
            .focusable(true)
            .focus_scope()
            .key("outer");
        let mut t = TestApp::new(Stack::new().child(outer).into()).size(10, 2);
        t.frame();
        t.press(KeyCode::Tab);
        t.frame();
        if at(&t) != "in" {
            t.press(KeyCode::Tab);
            t.frame();
        }
        assert_eq!(at(&t), "in");
        t.kernel_mut().set_tree_keys(on);
        t.press_with(KeyCode::Char('a'), Mods::ALT);
        t.frame();
        assert_eq!(at(&t), if on { "outer" } else { "in" });
        t.press_with(KeyCode::Char('A'), Mods::ALT);
        t.frame();
        assert_eq!(at(&t), "in");
    }
}

/// Something that takes every plain key, as a table does its own.
fn greedy(name: &str) -> Element {
    cell(name).on_key(|key| {
        if key.mods.is_empty() {
            Handled::stay()
        } else {
            Handled::No
        }
    })
}

/// The key after `Ctrl-w` went to the component with the focus first: one
/// that takes `j` kept it, and `Ctrl-w` waited for a later key.
#[test]
fn ctrl_w_and_a_way_leaves_a_component_that_takes_the_key() {
    let root = split(Over, [greedy("a"), greedy("b")]);
    let mut t = TestApp::new(root).size(20, 4);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(at(&t), "a");
    t.press_with(KeyCode::Char('w'), Mods::CTRL);
    t.press(KeyCode::Char('j'));
    t.frame();
    assert_eq!(at(&t), "b");
    // It waits for one key only.
    t.press(KeyCode::Char('k'));
    t.frame();
    assert_eq!(at(&t), "b");
}

/// A count longer than fits stopped the app in a debug build.
#[test]
fn a_count_of_any_length_is_held_to_the_most() {
    let mut t = grid();
    t.type_text("99999999999999999999");
    t.press(KeyCode::Char('l'));
    t.frame();
    assert_eq!(at(&t), "b");
}

/// `rows` rows of a line each in a scrolling container three lines tall,
/// one cell over it and one under it.
fn scrolled(rows: usize) -> TestApp {
    let list = (0..rows).fold(Stack::new(), |s, i| s.child(cell(&format!("r{i}"))));
    let list = Element::from(list).key("list");
    let root = Stack::new()
        .child(cell("over"))
        .child(list.scroll(i3tui_kernel::Scroll::Vertical))
        .child(cell("under"));
    let mut t = TestApp::new(Element::from(root).layout(Around)).size(20, 5);
    t.frame();
    t
}

/// The first line, all between, and the last.
struct Around;

impl Layout for Around {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, a: Rect, _: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(a.x, a.y, a.width, 1));
        out.push(Rect::new(a.x, a.y + 1, a.width, a.height - 2));
        out.push(Rect::new(a.x, a.bottom() - 1, a.width, 1));
    }
}

/// A row out of view was taken to be at the container's corner, so `j` on
/// the last in view jumped past the rest to what's under the container.
#[test]
fn j_goes_on_through_the_rows_scrolled_out_of_view() {
    let mut t = scrolled(8);
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(at(&t), "over");
    let mut went = Vec::new();
    for _ in 0..9 {
        t.press(KeyCode::Char('j'));
        t.frame();
        went.push(at(&t));
    }
    assert_eq!(
        went,
        ["r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "under"]
    );
    let mut back = Vec::new();
    for _ in 0..9 {
        t.press(KeyCode::Char('k'));
        t.frame();
        back.push(at(&t));
    }
    assert_eq!(
        back,
        ["r7", "r6", "r5", "r4", "r3", "r2", "r1", "r0", "over"]
    );
}
