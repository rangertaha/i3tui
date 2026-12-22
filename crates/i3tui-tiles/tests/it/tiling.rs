//! The tiling as a component: drawn where a tree puts it, handed keys
//! while it has the focus and the mouse over it, its effects passed on.

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Children, Element, KeyCode, Layout, Limits, Mods, Size, Stack, Text};
use i3tui_tiles::{Effect, Manager, Tiling};
use ratatui::layout::Rect;

/// A sidebar 20 wide, the rest the second child.
struct Side;

impl Layout for Side {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.clamp(limits.max)
    }

    fn arrange(&self, area: Rect, _: &mut Children<'_>, out: &mut Vec<Rect>) {
        let side = area.width.min(20);
        out.push(Rect {
            width: side,
            ..area
        });
        out.push(Rect {
            x: area.x + side,
            width: area.width - side,
            ..area
        });
    }
}

/// What the tiling asked of the application.
type Asked = Rc<RefCell<Vec<Effect>>>;

/// A tiling beside a sidebar on an 80 × 20 screen, and what it asked of
/// the application.
fn beside(manager: Manager) -> (TestApp, Rc<RefCell<Manager>>, Asked) {
    let manager = Rc::new(RefCell::new(manager));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&asked);
    let tiling = Tiling::new(Rc::clone(&manager))
        .autofocus(true)
        .on_effect(move |effect| {
            kept.borrow_mut().push(effect);
        });
    let root: Element =
        Element::from(Stack::new().child(Text::new("SIDE")).child(tiling)).layout(Side);
    let mut t = TestApp::new(root).size(80, 20);
    t.frame();
    (t, manager, asked)
}

#[test]
fn it_draws_where_the_tree_puts_it_beside_what_else_is_there() {
    let (t, _, _) = beside(crate::support::manager());
    let top = t.screen().lines().next().unwrap_or_default().to_owned();
    assert!(top.starts_with("SIDE"), "{top}");
    assert_eq!(
        top.find("MENU"),
        Some(21),
        "the bar from the tiling's corner: {top}"
    );
}

#[test]
fn keys_reach_it_while_it_has_the_focus_and_effects_come_out() {
    let (mut t, manager, asked) = beside(crate::support::manager_with("bindsym $mod+x exit"));
    let before = manager.borrow().state().panes.len();
    t.press_with(KeyCode::Enter, Mods::ALT);
    t.frame();
    assert_eq!(
        manager.borrow().state().panes.len(),
        before + 1,
        "{}",
        t.screen()
    );
    t.press_with(KeyCode::Char('x'), Mods::ALT);
    t.frame();
    assert!(
        asked
            .borrow()
            .iter()
            .any(|effect| matches!(effect, Effect::Exit)),
        "exit passed on"
    );
}

#[test]
fn a_click_lands_where_it_is_on_the_tiling_not_on_the_screen() {
    let (mut t, manager, _) = beside(crate::support::manager());
    // The bar's MENU, 20 cells in.
    t.click(22, 0);
    t.frame();
    assert!(
        manager.borrow().overlay_open(),
        "the menu opened: {}",
        t.screen()
    );
    // A click on the sidebar is not the tiling's.
    let (mut t, manager, _) = beside(crate::support::manager());
    t.click(2, 0);
    t.frame();
    assert!(!manager.borrow().overlay_open(), "{}", t.screen());
}
