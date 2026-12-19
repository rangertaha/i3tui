//! The desk's runtime: the units panel behind `Alt+u`, and the alerts
//! plug-in the config loads.

use i3tui_components::{Edge, Offcanvas, UnitsPanel};
use i3tui_kernel::{Cx, Element, Handled, KeyCode, KeyEvent, Mods, Stack, component};
use i3tui_runtime::{Plugin, PluginCx};

/// `desk` with the units panel over it, opened and closed with `Alt+u`.
pub(crate) fn with_panel(desk: Element) -> Element {
    component(panel_view, Desk(std::rc::Rc::new(desk)))
}

#[derive(Clone)]
struct Desk(std::rc::Rc<Element>);

impl PartialEq for Desk {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}

fn panel_view(cx: &mut Cx, desk: &Desk) -> Element {
    let open = cx.use_state(|| false);
    let panel = Offcanvas::new(UnitsPanel::new())
        .title("Units")
        .edge(Edge::Right)
        .width(84)
        .open(open.get())
        .on_close(move || open.set(false));
    Element::from(Stack::new().child(Element::clone(&desk.0)).child(panel)).on_key(
        move |key: &KeyEvent| {
            if key.code == KeyCode::Char('u') && key.mods == Mods::ALT {
                open.set(!open.get());
                Handled::Yes
            } else {
                Handled::No
            }
        },
    )
}

/// A plug-in built into the desk: it only says it's watching, so the
/// units panel has one of each kind to show.
pub(crate) struct AlertsPlugin;

impl Plugin for AlertsPlugin {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        cx.log("watching prices for alerts");
        Ok(())
    }

    fn unload(&mut self) {}
}
