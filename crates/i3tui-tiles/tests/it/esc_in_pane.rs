//! A pane that binds Esc in its first mode gets Esc.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use i3tui_tiles::{
    Act, Bind, Component, Components, Keymaps, Manager, ModeMap, Outcome, PaneCtx, PaneView,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::support::press;

struct Clears(Rc<RefCell<Vec<String>>>);

impl Component for Clears {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("Clears")
    }
    fn render(&mut self, _: Rect, _: &mut Buffer, _: &PaneView<'_>) {}
    fn keymaps(&self) -> Keymaps {
        Keymaps {
            component: "clears".to_owned(),
            modes: vec![ModeMap::new("normal", "NORMAL").binds([
                Bind::act("Esc", "clear", "no filter"),
                Bind::act("F7", "down", "down"),
            ])],
        }
    }
    fn act(&mut self, act: &Act, _: &mut PaneCtx<'_>) -> Outcome {
        self.0.borrow_mut().push(act.action.clone());
        Outcome::Handled
    }
}

struct Parts(Rc<RefCell<Vec<String>>>);

impl Components for Parts {
    fn names(&self) -> Vec<String> {
        vec!["clears".to_owned()]
    }
    fn default_name(&self) -> String {
        "clears".to_owned()
    }
    fn title(&self, _: &str) -> Option<String> {
        Some("Clears".to_owned())
    }
    fn create(&mut self, _: &str, _: Option<&serde_json::Value>) -> Option<Box<dyn Component>> {
        Some(Box::new(Clears(Rc::clone(&self.0))))
    }
}

#[test]
fn esc_bound_in_a_pane_s_first_mode_reaches_the_pane() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let Ok(config) = crate::support::parse_i3("") else {
        panic!("reads");
    };
    let mut m = Manager::new(config, Box::new(Parts(Rc::clone(&seen))));
    press(&mut m, "Return Return");
    let before = m.tree().scoped_container();
    press(&mut m, "F7");
    press(&mut m, "Escape");
    assert_eq!(
        *seen.borrow(),
        ["down", "clear"],
        "Esc never reached the pane"
    );
    assert_eq!(
        m.tree().scoped_container(),
        before,
        "focus went up a level instead"
    );
}
