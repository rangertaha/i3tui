//! The rules of i3's tree people notice, each against what i3 does (its
//! userguide, and `tree_move`, `tree_split` and `con_set_layout` in
//! i3's source).

use i3tui_core::ops::LayoutArg;
use i3tui_core::tree::{Direction, Layout, NodeId, PaneId, Tree};

/// The workspace showing, nested: `hsplit[1 vsplit[2 3]]`.
fn shape(tree: &Tree) -> String {
    fn node(tree: &Tree, id: NodeId, out: &mut String) {
        if let Some(pane) = tree.pane_at(id) {
            out.push_str(&pane.to_string());
            return;
        }
        let Some(con) = tree.container(id) else {
            return;
        };
        out.push_str(con.layout.long_name());
        out.push('[');
        for (at, child) in con.children.iter().enumerate() {
            if at > 0 {
                out.push(' ');
            }
            node(tree, *child, out);
        }
        out.push(']');
    }
    let mut out = String::new();
    if let Some(ws) = tree.current_workspace() {
        node(tree, ws.root, &mut out);
    }
    out
}

/// A pane opened where the focus is, as the manager opens one.
fn open(tree: &mut Tree) -> PaneId {
    let pane = tree.new_pane();
    tree.insert_pane(pane);
    tree.tidy();
    pane
}

/// `hsplit[1 vsplit[2 3]]`, the focus on 3.
fn nested() -> (Tree, [PaneId; 3]) {
    let mut tree = Tree::new();
    let first = open(&mut tree);
    let middle = open(&mut tree);
    tree.split(Layout::SplitV);
    let last = open(&mut tree);
    assert_eq!(shape(&tree), "hsplit[1 vsplit[2 3]]");
    assert_eq!(tree.focused(), Some(last));
    (tree, [first, middle, last])
}

fn sound(tree: &Tree) {
    assert_eq!(tree.check(), Ok(()), "{}", shape(tree));
}

#[test]
fn move_left_at_the_edge_of_a_nested_split_goes_out_of_it() {
    let (mut tree, [_, _, last]) = nested();
    tree.move_direction(Direction::Left);
    sound(&tree);
    // Out of the column, before it, beside 1: i3 keeps the column of one.
    assert_eq!(shape(&tree), "hsplit[1 3 vsplit[2]]");
    assert_eq!(tree.focused(), Some(last));
    // Once more, past 1: a swap.
    tree.move_direction(Direction::Left);
    assert_eq!(shape(&tree), "hsplit[3 1 vsplit[2]]");
}

#[test]
fn move_up_at_the_top_of_a_column_goes_out_and_the_workspace_turns() {
    let (mut tree, [_, middle, _]) = nested();
    tree.set_focus(middle);
    tree.move_direction(Direction::Up);
    sound(&tree);
    // No container above runs up and down: the workspace's children go
    // into one of their own and the workspace runs that way
    // (`ws_force_orientation`), the pane above it.
    assert_eq!(shape(&tree), "vsplit[2 hsplit[1 vsplit[3]]]");
    assert_eq!(tree.focused(), Some(middle));
}

#[test]
fn move_right_into_a_column_lands_after_its_focused_pane() {
    let (mut tree, [first, middle, _]) = nested();
    tree.set_focus(middle);
    tree.set_focus(first);
    tree.move_direction(Direction::Right);
    sound(&tree);
    // `con_descend_direction`: a column runs across the move, so its
    // focused child, and after it.
    assert_eq!(shape(&tree), "hsplit[vsplit[2 1 3]]");
    assert_eq!(tree.focused(), Some(first));
}

#[test]
fn move_left_from_the_only_pane_stays() {
    let mut tree = Tree::new();
    open(&mut tree);
    tree.move_direction(Direction::Left);
    assert_eq!(shape(&tree), "hsplit[1]");
}

#[test]
fn focus_parent_then_split_wraps_the_container() {
    let (mut tree, _) = nested();
    tree.focus_parent();
    tree.split(Layout::SplitH);
    sound(&tree);
    assert_eq!(shape(&tree), "hsplit[1 hsplit[vsplit[2 3]]]");
    // The next pane opens beside the column, in the new split.
    let fourth = open(&mut tree);
    sound(&tree);
    assert_eq!(shape(&tree), "hsplit[1 hsplit[vsplit[2 3] 4]]");
    assert_eq!(tree.focused(), Some(fourth));
}

#[test]
fn split_on_the_workspace_itself_holds_its_panes_in_one_container() {
    let (mut tree, _) = nested();
    tree.focus_parent();
    tree.focus_parent();
    // The workspace itself, two children: they go in a container of the
    // old split, the workspace takes the new one (`workspace_encapsulate`).
    tree.split(Layout::SplitV);
    sound(&tree);
    assert_eq!(shape(&tree), "vsplit[hsplit[1 vsplit[2 3]]]");
    open(&mut tree);
    sound(&tree);
    assert_eq!(shape(&tree), "vsplit[hsplit[1 vsplit[2 3]] 4]");
}

#[test]
fn split_of_a_pane_alone_in_its_split_turns_that_split() {
    let (mut tree, _) = nested();
    // 3 is in a column of two: a split wraps it.
    tree.split(Layout::SplitH);
    assert_eq!(shape(&tree), "hsplit[1 vsplit[2 hsplit[3]]]");
    // Alone in that one now: the split it is in turns, no new level.
    tree.split(Layout::SplitV);
    assert_eq!(shape(&tree), "hsplit[1 vsplit[2 vsplit[3]]]");
}

#[test]
fn layout_toggle_split_flips_the_split_and_goes_back_from_tabs() {
    let (mut tree, _) = nested();
    tree.set_layout(LayoutArg::ToggleSplit);
    assert_eq!(shape(&tree), "hsplit[1 hsplit[2 3]]");
    tree.set_layout(LayoutArg::ToggleSplit);
    assert_eq!(shape(&tree), "hsplit[1 vsplit[2 3]]");
    tree.set_layout(LayoutArg::Set(Layout::TabbedH));
    assert_eq!(shape(&tree), "hsplit[1 tabbed[2 3]]");
    // Tabs go back to the split they were.
    tree.set_layout(LayoutArg::ToggleSplit);
    assert_eq!(shape(&tree), "hsplit[1 vsplit[2 3]]");
    tree.set_layout(LayoutArg::Set(Layout::Stacking));
    tree.set_layout(LayoutArg::Default);
    assert_eq!(shape(&tree), "hsplit[1 vsplit[2 3]]");
    sound(&tree);
}

#[test]
fn layout_tabbed_on_the_workspace_s_panes_keeps_its_root_a_split() {
    let mut tree = Tree::new();
    open(&mut tree);
    open(&mut tree);
    tree.set_layout(LayoutArg::Set(Layout::TabbedH));
    sound(&tree);
    assert_eq!(shape(&tree), "hsplit[tabbed[1 2]]");
    // Back to the split the workspace had, a level kept as i3 keeps it
    // (`tree_flatten` leaves a split of two inside one alone).
    tree.set_layout(LayoutArg::ToggleSplit);
    tree.tidy();
    sound(&tree);
    assert_eq!(shape(&tree), "hsplit[hsplit[1 2]]");
}

/// `collapse` on the workspace's own panes folds them into tabs of
/// their own, as `layout tabbed` does: the root stays a split. It set
/// the root's own layout to tabs, a tree [`Tree::check`] refuses, until
/// the caller tidied.
#[test]
fn collapse_on_the_workspace_s_panes_leaves_its_root_a_split() {
    let mut tree = Tree::new();
    open(&mut tree);
    open(&mut tree);
    open(&mut tree);
    tree.collapse();
    sound(&tree);
    assert_eq!(shape(&tree), "hsplit[tabbed[1 2 3]]");
    tree.expand();
    tree.tidy();
    sound(&tree);
    assert_eq!(shape(&tree), "hsplit[1 2 3]");
}

#[test]
fn kill_gives_the_focus_to_the_pane_focused_before() {
    let mut tree = Tree::new();
    let first = open(&mut tree);
    let middle = open(&mut tree);
    let last = open(&mut tree);
    tree.set_focus(first);
    tree.set_focus(last);
    tree.set_focus(middle);
    tree.kill();
    sound(&tree);
    // i3's focus stack: 3 was focused after 1.
    assert_eq!(tree.focused(), Some(last));
    tree.kill();
    assert_eq!(tree.focused(), Some(first));
}

#[test]
fn focus_parent_then_a_direction_leaves_the_container() {
    let (mut tree, [first, middle, last]) = nested();
    tree.focus_parent();
    tree.focus_direction(Direction::Left);
    assert_eq!(tree.focused(), Some(first));
    // Back into the column: the pane last focused there.
    tree.focus_direction(Direction::Right);
    assert_eq!(tree.focused(), Some(last));
    tree.focus_direction(Direction::Up);
    assert_eq!(tree.focused(), Some(middle));
    // `focus child` from the workspace comes down one level at a time.
    tree.focus_parent();
    tree.focus_parent();
    tree.focus_child();
    tree.focus_child();
    assert_eq!(
        tree.scope(),
        tree.leaf(middle).map(i3tui_core::scope::Focus::Node)
    );
}

#[test]
fn floating_toggle_takes_a_pane_out_of_the_tiling_and_back_beside() {
    let (mut tree, [_, _, last]) = nested();
    tree.toggle_floating();
    tree.tidy();
    sound(&tree);
    assert!(tree.float(last).is_some());
    assert!(tree.leaf(last).is_none());
    tree.toggle_floating();
    tree.tidy();
    sound(&tree);
    assert_eq!(shape(&tree), "hsplit[1 vsplit[2 3]]");
}
