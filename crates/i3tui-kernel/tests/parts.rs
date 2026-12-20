//! Parts: a click says which named piece of a leaf it landed on, and a
//! component reads where a part was drawn.

use std::cell::Cell;
use std::rc::Rc;

use i3tui_kernel::testing::{Step, TestApp};
use i3tui_kernel::{
    Canvas, Children, Cx, Draw, DrawCx, Element, Handled, Hit, Layout, Limits, PartId, Size, Stack,
    Text, component, leaf,
};
use i3tui_text::cells::CellStr;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

/// A row of cells, each one wide, each its own part.
#[derive(Clone, PartialEq)]
struct Cells(u16);

impl Draw for Cells {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        for i in 0..self.0 {
            let mut cell = c.part(PartId::new("cell", u32::from(i)), Rect::new(i, 0, 1, 1));
            cell.text((0, 0), &CellStr::new("#"), Style::default());
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: self.0,
            height: 1,
        })
    }
}

/// A leaf whose two parts share a cell.
#[cfg_attr(not(feature = "testing"), allow(dead_code))]
#[derive(Clone, PartialEq)]
struct Crossed;

impl Draw for Crossed {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let _ = c.part(PartId::new("a", 0), Rect::new(0, 0, 3, 1));
        let _ = c.part(PartId::new("b", 0), Rect::new(2, 0, 3, 1));
    }
}

/// What the last click's handler got.
type Seen = Rc<Cell<Option<Hit>>>;

fn clicking(el: Element, seen: &Seen) -> Element {
    let seen = Rc::clone(seen);
    el.on_click(move |mouse| {
        seen.set(mouse.hit);
        Handled::Yes
    })
}

#[test]
fn a_click_says_which_part_it_landed_on_and_where_in_it() {
    let seen = Seen::default();
    let root = Stack::new().child(clicking(leaf(Cells(5)), &seen));
    let mut t = TestApp::new(root.into()).size(10, 2);
    t.frame();
    t.click(3, 0);
    let hit = seen.get().unwrap_or_else(|| panic!("a part was hit"));
    assert_eq!(hit.part, PartId::new("cell", 3));
    assert_eq!(hit.rect, Rect::new(3, 0, 1, 1));
    assert_eq!(hit.local, (0, 0));
    t.click(7, 0);
    assert_eq!(seen.get(), None, "past the cells, no part");
}

#[test]
fn a_container_part_is_hit_where_no_part_inside_it_is_on_top() {
    let seen = Seen::default();
    let inner = leaf(Cells(2));
    let boxed = Element::from(Stack::new().child(inner)).part(PartId::named("box"));
    let root = Stack::new().child(clicking(boxed, &seen));
    let mut t = TestApp::new(root.into()).size(6, 1);
    t.frame();
    t.click(1, 0);
    assert_eq!(seen.get().map(|hit| hit.part), Some(PartId::new("cell", 1)));
    t.click(4, 0);
    let hit = seen.get().unwrap_or_else(|| panic!("the box was hit"));
    assert_eq!((hit.part, hit.local), (PartId::named("box"), (4, 0)));
}

#[test]
fn an_overlay_s_part_is_hit_over_the_one_under_it() {
    let seen = Seen::default();
    let under = clicking(leaf(Cells(4)), &seen);
    let over = Element::from(Stack::new().child(clicking(
        Element::from(Stack::new().child(Text::new("xx"))).part(PartId::named("over")),
        &seen,
    )))
    .overlay(1);
    let root = Stack::new().child(under).child(over);
    let mut t = TestApp::new(root.into()).size(4, 1);
    t.frame();
    t.click(1, 0);
    assert_eq!(seen.get().map(|hit| hit.part), Some(PartId::named("over")));
}

/// Lays its one child out `left` cells in.
struct Inset(u16);

impl Layout for Inset {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let left = self.0.min(area.width);
        out.push(Rect::new(
            area.x + left,
            area.y,
            area.width - left,
            area.height,
        ));
    }
}

/// Shows where its part was drawn, half the screen in from the left and
/// as wide as the rest.
fn follower(cx: &mut Cx, renders: &Rc<Cell<u32>>) -> Element {
    renders.set(renders.get() + 1);
    let at = cx.use_part(PartId::named("cells"));
    let half = cx.use_area().width / 2;
    let line = Text::new(format!("at {},{}", at.x, at.width));
    let cells = leaf(Cells(3)).part(PartId::named("cells"));
    Element::from(
        Stack::new()
            .child(Element::from(Stack::new().child(cells)).layout(Inset(half)))
            .child(Element::from(Stack::new().child(line)).layout(Inset(0))),
    )
}

#[test]
fn use_part_reads_where_it_was_drawn_and_follows_it_in_the_same_frame() {
    let renders = Rc::new(Cell::new(0));
    let root = component(follower, Rc::clone(&renders));
    let mut t = TestApp::new(root).size(20, 2);
    t.frame();
    assert!(t.screen().starts_with("at 10,10"), "{}", t.screen());
    t.apply(Step::Resize(12, 2));
    assert!(t.screen().starts_with("at 6,6"), "{}", t.screen());
    let before = renders.get();
    t.frame();
    t.frame();
    assert_eq!(
        renders.get(),
        before,
        "a part that stays put renders nothing"
    );
}

#[cfg(feature = "testing")]
#[test]
fn check_says_when_two_parts_one_leaf_named_share_a_cell() {
    use i3tui_kernel::testing::compose::check;
    let mut t = TestApp::new(Stack::new().child(leaf(Crossed)).into()).size(8, 1);
    t.frame();
    let said = check(&mut t).err().map(|v| v.to_string());
    assert!(
        said.as_deref().is_some_and(|said| said.contains("share")),
        "{said:?}"
    );
}

#[cfg(feature = "testing")]
#[test]
fn parts_of_leaves_drawn_over_each_other_pass_the_check() {
    use i3tui_kernel::testing::compose::check;
    // A stack lays its children over each other, the later on top.
    let root = Stack::new().child(leaf(Cells(4))).child(leaf(Cells(2)));
    let mut t = TestApp::new(root.into()).size(8, 1);
    t.frame();
    assert_eq!(check(&mut t), Ok(()));
}
