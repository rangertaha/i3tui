//! Random sequences of i3's tree commands, each checked as it lands: the
//! tree a command leaves is valid on its own, with no tidy run after it,
//! and minimal once tidied as the manager tidies after every key.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use i3tui_core::command::Sibling;
use i3tui_core::note::Note;
use i3tui_core::ops::{Dimension, LayoutArg};
use i3tui_core::tree::{Direction, Layout, PaneId, Tree};
use proptest::prelude::*;

#[derive(Debug, Clone, Copy)]
enum Op {
    Open,
    OpenToward(Direction),
    Focus(Direction),
    FocusStay(Direction),
    Cycle(bool),
    PaneCycle(bool),
    Parent,
    Child,
    Sibling(u8),
    ChildNumbered(u16),
    Move(Direction),
    Split(Layout),
    Layout(LayoutArg),
    Kill,
    Close(u8),
    FocusPane(u8),
    Float,
    TileBack(u8),
    ModeToggle,
    Fullscreen,
    Resize(Dimension, bool),
    Even,
    Collapse,
    Expand,
    Fold,
    Workspace(u16),
    Send(u16),
    BackAndForth,
    Step(bool),
}

fn direction() -> impl Strategy<Value = Direction> {
    prop::sample::select(Direction::ALL.to_vec())
}

fn op() -> impl Strategy<Value = Op> {
    let layouts = prop_oneof![
        Just(LayoutArg::Default),
        Just(LayoutArg::ToggleSplit),
        prop::sample::select(Layout::ALL.to_vec()).prop_map(LayoutArg::Set),
    ];
    let dimension = prop::sample::select(vec![Dimension::Width, Dimension::Height]);
    prop_oneof![
        5 => Just(Op::Open),
        1 => direction().prop_map(Op::OpenToward),
        4 => direction().prop_map(Op::Focus),
        1 => direction().prop_map(Op::FocusStay),
        1 => any::<bool>().prop_map(Op::Cycle),
        1 => any::<bool>().prop_map(Op::PaneCycle),
        3 => Just(Op::Parent),
        2 => Just(Op::Child),
        1 => (0..4u8).prop_map(Op::Sibling),
        1 => (1..4u16).prop_map(Op::ChildNumbered),
        6 => direction().prop_map(Op::Move),
        3 => prop::sample::select(vec![Layout::SplitH, Layout::SplitV]).prop_map(Op::Split),
        3 => layouts.prop_map(Op::Layout),
        2 => Just(Op::Kill),
        1 => any::<u8>().prop_map(Op::Close),
        1 => any::<u8>().prop_map(Op::FocusPane),
        2 => Just(Op::Float),
        1 => any::<u8>().prop_map(Op::TileBack),
        1 => Just(Op::ModeToggle),
        1 => Just(Op::Fullscreen),
        1 => (dimension, any::<bool>()).prop_map(|(d, grow)| Op::Resize(d, grow)),
        1 => Just(Op::Even),
        1 => Just(Op::Collapse),
        1 => Just(Op::Expand),
        1 => Just(Op::Fold),
        2 => (1..4u16).prop_map(Op::Workspace),
        2 => (1..4u16).prop_map(Op::Send),
        1 => Just(Op::BackAndForth),
        1 => any::<bool>().prop_map(Op::Step),
    ]
}

/// Pane `at` of the tree's panes, round the end.
fn nth(tree: &Tree, at: u8) -> Option<PaneId> {
    let panes = tree.panes();
    (!panes.is_empty()).then(|| panes[usize::from(at) % panes.len()])
}

/// Runs `op` on `tree`, keeping `panes` the panes that should be in it.
fn run(tree: &mut Tree, panes: &mut BTreeSet<PaneId>, op: Op) {
    let gone = |panes: &mut BTreeSet<PaneId>, note: Option<Note>| {
        if let Some(Note::Killed(gone, _)) = note {
            for pane in gone {
                panes.remove(&pane);
            }
        }
    };
    match op {
        Op::Open => {
            let pane = tree.new_pane();
            tree.insert_pane(pane);
            panes.insert(pane);
        }
        Op::OpenToward(dir) => {
            let pane = tree.new_pane();
            tree.insert_pane_toward(pane, dir);
            panes.insert(pane);
        }
        Op::Focus(dir) => drop(tree.focus_direction(dir)),
        Op::FocusStay(dir) => drop(tree.focus_toward(dir, false)),
        Op::Cycle(forward) => drop(tree.focus_cycle(forward, true)),
        Op::PaneCycle(forward) => drop(tree.focus_pane_cycle(forward)),
        Op::Parent => drop(tree.focus_parent()),
        Op::Child => drop(tree.focus_child()),
        Op::Sibling(which) => {
            let which = match which {
                0 => Sibling::Next,
                1 => Sibling::Prev,
                2 => Sibling::First,
                _ => Sibling::Last,
            };
            drop(tree.focus_sibling(which));
        }
        Op::ChildNumbered(n) => drop(tree.focus_child_numbered(n)),
        Op::Move(dir) => drop(tree.move_direction(dir)),
        Op::Split(layout) => drop(tree.split(layout)),
        Op::Layout(arg) => drop(tree.set_layout(arg)),
        Op::Kill => {
            let note = tree.kill();
            gone(panes, note);
        }
        Op::Close(at) => {
            if let Some(pane) = nth(tree, at) {
                let note = tree.close_pane(pane);
                gone(panes, note);
            }
        }
        Op::FocusPane(at) => {
            if let Some(pane) = nth(tree, at) {
                tree.set_focus(pane);
            }
        }
        Op::Float => drop(tree.toggle_floating()),
        Op::TileBack(at) => {
            if let Some(pane) = nth(tree, at) {
                drop(tree.tile_back(pane));
            }
        }
        Op::ModeToggle => drop(tree.focus_mode_toggle()),
        Op::Fullscreen => tree.fullscreen_toggle(),
        Op::Resize(dimension, grow) => drop(tree.resize(dimension, grow)),
        Op::Even => drop(tree.resize_even()),
        Op::Collapse => drop(tree.collapse()),
        Op::Expand => drop(tree.expand()),
        Op::Fold => drop(tree.fold_toggle()),
        Op::Workspace(n) => tree.goto_workspace(n),
        Op::Send(n) => drop(tree.move_to_workspace(n)),
        Op::BackAndForth => tree.back_and_forth(),
        Op::Step(forward) => tree.step_workspace(forward),
    }
}

/// What a tree must be after any command, as the command leaves it
/// ([`Tree::check`]), and once tidied as the manager tidies after every
/// key: minimal, and tidied again the same.
fn sound(tree: &Tree) -> Result<(), String> {
    tree.check().map_err(|why| format!("as left: {why}"))?;
    let mut tidied = tree.clone();
    tidied.tidy();
    tidied.check().map_err(|why| format!("tidied: {why}"))?;
    if !tidied.is_minimal() {
        return Err("tidied, not minimal".to_owned());
    }
    if let Some(pane) = tidied.focused()
        && tidied.focus_history().last() != Some(&pane)
    {
        return Err("the pane with the focus is not the last in the history".to_owned());
    }
    if tidied.focused() != tree.focused() {
        return Err("tidying moved the focus".to_owned());
    }
    let again = format!("{:?}", {
        let mut again = tidied.clone();
        again.tidy();
        again
    });
    if again != format!("{tidied:?}") {
        return Err("a second tidy changed it".to_owned());
    }
    Ok(())
}

/// The tree in short: each workspace's nodes nested, the focused child
/// of each container starred, the focus history after.
fn show(tree: &Tree) -> String {
    fn node(tree: &Tree, id: i3tui_core::tree::NodeId, out: &mut String) {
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
            if at == con.focus {
                out.push('*');
            }
            node(tree, *child, out);
        }
        out.push(']');
    }
    let mut out = String::new();
    for (n, ws) in tree.workspaces() {
        let _ = write!(out, "{n}: ");
        node(tree, ws.root, &mut out);
        let floats: Vec<String> = ws.floating.iter().map(|f| f.pane.to_string()).collect();
        let _ = writeln!(out, " floats {floats:?} scope {:?}", ws.scope);
    }
    let _ = write!(
        out,
        "focused {:?} history {:?}",
        tree.focused(),
        tree.focus_history()
    );
    out
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    #[test]
    fn every_tree_command_leaves_a_sound_tree(ops in prop::collection::vec(op(), 1..80)) {
        let mut tree = Tree::new();
        let mut panes = BTreeSet::new();
        for (at, op) in ops.iter().enumerate() {
            run(&mut tree, &mut panes, *op);
            let done = &ops[..=at];
            prop_assert_eq!(sound(&tree), Ok(()), "after {:?}\n{}", done, show(&tree));
            let found: BTreeSet<PaneId> = tree.panes().into_iter().collect();
            prop_assert_eq!(&found, &panes, "after {:?}", done);
        }
    }
}
