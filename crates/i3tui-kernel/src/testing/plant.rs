//! Kernel faults planted on purpose, so the kit's own tests can show
//! each of its checks catches the bug it's there for. Only in this
//! crate's unit tests, a switch per thread.

use std::cell::Cell;

/// A bug the kernel can be made to have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// The first Tab from no focus skips the first focusable.
    FirstTabSkips,
    /// Tab goes out of a focus scope.
    ScopeLeaks,
    /// Shift+Tab goes forward.
    BackTabForward,
    /// A click outside an open modal reaches what's behind it.
    ClickThroughModal,
    /// The wheel outside an open modal scrolls what's behind it.
    WheelThroughModal,
    /// A keyed child that moved mounts fresh.
    KeysIgnored,
    /// Tab from inside a shared container entered at a placement other
    /// than the one it counts at leaves it before its last focusable.
    SharedLeftEarly,
    /// Tab out of a shared container entered at a placement other than
    /// the one it counts at goes on from the one it counts at.
    SharedLeftByCounted,
    /// Tab in a shared container entered at a placement other than the
    /// one it counts at goes through the innermost container only, not
    /// on through the ones around it.
    SharedOneLevel,
    /// Tab from the last focusable goes to the second, not the first, so
    /// the second is a stop twice before the first comes round.
    TabRepeats,
    /// The cursor shows through an overlay drawn over its cell.
    CursorThroughOverlay,
}

thread_local! {
    static PLANTED: Cell<Option<Fault>> = const { Cell::new(None) };
}

/// Whether `fault` is planted on this thread.
pub(crate) fn planted(fault: Fault) -> bool {
    PLANTED.with(Cell::get) == Some(fault)
}

/// Runs `f` with `fault` planted.
#[cfg(feature = "testing")]
fn with<R>(fault: Fault, f: impl FnOnce() -> R) -> R {
    struct Unplant;
    impl Drop for Unplant {
        fn drop(&mut self) {
            PLANTED.with(|planted| planted.set(None));
        }
    }
    PLANTED.with(|planted| planted.set(Some(fault)));
    let _unplant = Unplant;
    f()
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::{Fault, with};
    use crate::testing::Step;
    use crate::testing::compose::{self, Catalog, Violation, check};
    use crate::{Element, FocusScope, KeyCode, Mods, Stack, Text, VirtualList};

    /// A focusable line.
    fn button(name: &str) -> Element {
        Element::from(Text::new(name)).focusable(true)
    }

    /// Three buttons one under another.
    fn three() -> Element {
        Stack::new()
            .child(button("a"))
            .child(button("b"))
            .child(button("c"))
            .into()
    }

    /// What `check` says of `root` at 40x12 after `steps`, with `fault`
    /// planted, and with nothing planted.
    fn checked(
        root: &Element,
        steps: &[Step],
        fault: Fault,
    ) -> (Result<(), Violation>, Result<(), Violation>) {
        let run = || {
            let mut t = compose::app(root.clone(), 40, 12);
            for step in steps {
                t.apply(step.clone());
            }
            check(&mut t)
        };
        (with(fault, run), run())
    }

    #[test]
    fn a_first_tab_past_the_first_focusable_is_caught() {
        let (planted, clean) = checked(&split(three()), &[], Fault::FirstTabSkips);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(&planted, Err(Violation::TabOrder { problem, .. }) if problem.contains("first Tab")),
            "{planted:?}"
        );
    }

    #[test]
    fn a_first_tab_past_the_first_row_is_caught_when_rows_mount_again() {
        // Tab mounts rows and scrolls past them, so the first round is
        // judged again, and the first stop is checked then too.
        let rows: Element = VirtualList::new(100, |i| button(&format!("row {i}")))
            .focusable_rows(|_| true)
            .into();
        let (planted, clean) = checked(&rows, &[], Fault::FirstTabSkips);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(&planted, Err(Violation::TabOrder { problem, .. }) if problem.contains("first Tab")),
            "{planted:?}"
        );
    }

    #[test]
    fn tab_out_of_a_focus_scope_is_caught() {
        // Last, so the scope gets the rows for both its buttons.
        let root = split(
            Stack::new()
                .child(button("c"))
                .child(FocusScope::new(split(
                    Stack::new().child(button("a")).child(button("b")).into(),
                )))
                .into(),
        );
        // Past c and into the scope.
        let tab = [
            Step::Key(KeyCode::Tab, Mods::NONE),
            Step::Key(KeyCode::Tab, Mods::NONE),
        ];
        let (planted, clean) = checked(&root, &tab, Fault::ScopeLeaks);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(&planted, Err(Violation::TabOrder { problem, .. }) if problem.contains("isn't a stop")),
            "{planted:?}"
        );
    }

    #[test]
    fn shift_tab_that_goes_forward_is_caught() {
        let (planted, clean) = checked(&split(three()), &[], Fault::BackTabForward);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(planted, Err(Violation::BackTab { .. })),
            "{planted:?}"
        );
    }

    #[test]
    fn shift_tab_that_goes_forward_is_caught_in_rows_that_all_show() {
        // Every row mounted the whole time: a round over the same rows
        // is held to the mirror however it's scrolled.
        let rows: Element = VirtualList::new(5, |i| button(&format!("row {i}")))
            .focusable_rows(|_| true)
            .into();
        let (planted, clean) = checked(&rows, &[], Fault::BackTabForward);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(planted, Err(Violation::BackTab { .. })),
            "{planted:?}"
        );
    }

    #[test]
    fn shift_tab_that_goes_forward_is_caught_while_rows_come_and_go() {
        // Tab mounts rows as it goes round a long list, so no round is
        // over one set of rows; a Shift+Tab that moves no rows still has
        // to go back.
        let rows: Element = VirtualList::new(100, |i| button(&format!("row {i}")))
            .focusable_rows(|_| true)
            .into();
        let (planted, clean) = checked(&rows, &[], Fault::BackTabForward);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(planted, Err(Violation::BackTab { .. })),
            "{planted:?}"
        );
    }

    /// A kernel with a shared container holding two buttons, one under
    /// the other.
    fn with_shared() -> crate::Kernel {
        let mut kernel = crate::Kernel::new();
        kernel.spawn(split(
            Stack::new().child(button("f1")).child(button("f2")).into(),
        ));
        kernel
    }

    #[test]
    fn tab_leaving_a_shared_container_entered_at_another_placement_is_caught() {
        // Spawned the same way each time, so it gets the same id.
        let id = with_shared().tree.holders.values().next().copied();
        let Some(id) = id else {
            panic!("the kernel holds the shared container");
        };
        let root = Element::from(
            Stack::new()
                .child(crate::Mount::of(id))
                .child(crate::Mount::of(id))
                .child(button("after")),
        )
        .layout(Pairs);
        let run = || {
            let mut t = crate::testing::TestApp::from_maker(with_shared, root.clone()).size(40, 12);
            check(&mut t)
        };
        let (planted, clean) = (with(Fault::SharedLeftEarly, run), run());
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(&planted, Err(Violation::TabOrder { problem, .. }) if problem.contains("entered at")),
            "{planted:?}"
        );
    }

    /// What `check` says of the kit's shared sample made with `seed`,
    /// under a button, at 40x12, with `fault` planted and with nothing.
    fn shared_sample_checked(
        seed: u64,
        fault: Fault,
    ) -> (Result<(), Violation>, Result<(), Violation>) {
        let catalog = Catalog::kernel();
        let Some(shared) = catalog.components().find(|s| s.name() == "Shared") else {
            panic!("the kernel's catalog has a shared sample");
        };
        let root = split(
            Stack::new()
                .child(button("before"))
                .child(shared.sample(seed))
                .into(),
        );
        checked(&root, &[], fault)
    }

    #[test]
    fn tab_out_of_a_shared_sample_from_where_it_counts_is_caught() {
        // Seed 1 places the pair, seed 2 the pair inside another.
        for seed in [1, 2] {
            let (planted, clean) = shared_sample_checked(seed, Fault::SharedLeftByCounted);
            assert_eq!(clean, Ok(()));
            assert!(
                matches!(&planted, Err(Violation::TabOrder { problem, .. }) if problem.contains("out of a shared container")),
                "{planted:?}"
            );
        }
    }

    #[test]
    fn tab_through_one_level_of_nested_shared_samples_is_caught() {
        let (planted, clean) = shared_sample_checked(2, Fault::SharedOneLevel);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(&planted, Err(Violation::TabOrder { problem, .. }) if problem.contains("entered at")),
            "{planted:?}"
        );
    }

    #[test]
    fn a_stop_twice_in_a_round_over_the_same_rows_is_caught() {
        let (planted, clean) = checked(&split(three()), &[], Fault::TabRepeats);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(&planted, Err(Violation::TabOrder { .. })),
            "{planted:?}"
        );
    }

    /// A button over an open modal holding another.
    fn behind_a_modal(behind: Element) -> Element {
        split(
            Stack::new()
                .child(behind)
                .child(Element::from(Stack::new().child(button("in"))).modal(true))
                .into(),
        )
    }

    /// The kit's button, which counts its clicks.
    fn counting() -> Element {
        let catalog = Catalog::kernel();
        let Some(button) = catalog.components().find(|s| s.name() == "Button") else {
            panic!("the kernel's catalog has a button");
        };
        button.sample(1)
    }

    #[test]
    fn a_click_through_an_open_modal_is_caught() {
        // Focus can't stay behind the modal, so the click shows by what
        // it counts.
        let root = behind_a_modal(counting());
        let (planted, clean) = checked(&root, &[], Fault::ClickThroughModal);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(&planted, Err(Violation::Modal { problem, .. }) if problem.contains("Click")),
            "{planted:?}"
        );
    }

    #[test]
    fn the_wheel_through_an_open_modal_is_caught() {
        let list = VirtualList::new(40, |i| Text::new(format!("line {i}")).into()).into();
        let root = behind_a_modal(list);
        let (planted, clean) = checked(&root, &[], Fault::WheelThroughModal);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(&planted, Err(Violation::Modal { problem, .. }) if problem.contains("Wheel")),
            "{planted:?}"
        );
    }

    #[test]
    fn a_keyed_child_that_loses_its_state_when_moved_is_caught() {
        let catalog = Catalog::kernel();
        let Some(keyed) = catalog.components().find(|s| s.name() == "KeyedList") else {
            panic!("the kernel's catalog has a keyed list");
        };
        let (planted, clean) = checked(&keyed.sample(1), &[], Fault::KeysIgnored);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(planted, Err(Violation::KeyedState { .. })),
            "{planted:?}"
        );
    }

    /// A focusable leaf that asks for the cursor on its first cell.
    #[derive(Clone, PartialEq)]
    struct Typing;

    impl crate::Draw for Typing {
        fn draw(&self, c: &mut crate::Canvas<'_>, _cx: &crate::DrawCx) {
            c.cursor_at((0, 0), crate::CursorShape::Bar);
        }
    }

    #[test]
    fn a_cursor_through_an_overlay_is_caught() {
        let root: Element = Stack::new()
            .child(crate::leaf(Typing).focusable(true))
            .child(Element::from(Stack::new().child(Text::new("over"))).overlay(0))
            .into();
        let steps = [Step::Key(KeyCode::Tab, Mods::NONE)];
        let (planted, clean) = checked(&root, &steps, Fault::CursorThroughOverlay);
        assert_eq!(clean, Ok(()));
        assert!(
            matches!(&planted, Err(Violation::Cursor { problem, .. }) if problem.contains("on top")),
            "{planted:?}"
        );
    }

    /// `el`'s children one under another.
    fn split(el: Element) -> Element {
        el.layout(Split)
    }

    /// Children one under another, a row each, the rest to the last.
    struct Split;

    impl crate::Layout for Split {
        fn measure(
            &self,
            limits: crate::Limits,
            _children: &mut crate::Children<'_>,
        ) -> crate::Size {
            limits.max
        }

        fn arrange(
            &self,
            area: ratatui_core::layout::Rect,
            children: &mut crate::Children<'_>,
            out: &mut Vec<ratatui_core::layout::Rect>,
        ) {
            let n = u16::try_from(children.len()).unwrap_or(u16::MAX);
            for i in 0..n {
                let last = i + 1 == n;
                let height = if last {
                    area.height.saturating_sub(i)
                } else {
                    1
                };
                out.push(ratatui_core::layout::Rect::new(
                    area.x,
                    area.y + i,
                    area.width,
                    height,
                ));
            }
        }
    }

    /// Children one under another, two rows each.
    struct Pairs;

    impl crate::Layout for Pairs {
        fn measure(
            &self,
            limits: crate::Limits,
            _children: &mut crate::Children<'_>,
        ) -> crate::Size {
            limits.max
        }

        fn arrange(
            &self,
            area: ratatui_core::layout::Rect,
            children: &mut crate::Children<'_>,
            out: &mut Vec<ratatui_core::layout::Rect>,
        ) {
            let n = u16::try_from(children.len()).unwrap_or(u16::MAX);
            for i in 0..n {
                let rect = ratatui_core::layout::Rect::new(area.x, area.y + 2 * i, area.width, 2);
                out.push(rect.intersection(area));
            }
        }
    }
}
