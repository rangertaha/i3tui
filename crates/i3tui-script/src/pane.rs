//! A script as a component: drawn by its `render`, given its clicks and
//! keys.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use i3tui_kernel::{Component, Cx, Element, Handled};

use crate::node::Node;
use crate::{Script, element};

/// A pane a script draws. Its `render(w, h)` is called for its size,
/// again after each click or key it takes, and every so often if asked
/// ([`every`](Self::every)); a script that fails is shown as why.
///
/// ```no_run
/// use i3tui_script::{Script, ScriptPane};
///
/// let script = Script::new("hello.rn", r#"pub fn render(w, h) { ui::text("hi") }"#)?;
/// let pane = ScriptPane::new(script);
/// # Ok::<(), String>(())
/// ```
#[derive(Clone)]
pub struct ScriptPane {
    props: Props,
}

#[derive(Clone)]
struct Props {
    script: Rc<RefCell<Script>>,
    every: Option<Duration>,
}

impl PartialEq for Props {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.script, &other.script) && self.every == other.every
    }
}

impl ScriptPane {
    /// A pane `script` draws.
    #[must_use]
    pub fn new(script: Script) -> Self {
        Self::shared(Rc::new(RefCell::new(script)))
    }

    /// A pane drawn by a script the app keeps too, to call its other
    /// functions.
    #[must_use]
    pub const fn shared(script: Rc<RefCell<Script>>) -> Self {
        Self {
            props: Props {
                script,
                every: None,
            },
        }
    }

    /// Draws it again every `every` too, for a script showing what
    /// changes by itself (a clock, a reading).
    #[must_use]
    pub const fn every(mut self, every: Duration) -> Self {
        self.props.every = Some(every);
        self
    }
}

impl From<ScriptPane> for Element {
    fn from(pane: ScriptPane) -> Self {
        i3tui_kernel::element(Pane, pane.props)
    }
}

struct Pane;

impl Component for Pane {
    type Props = Props;

    fn render(&self, cx: &mut Cx, props: &Props) -> Element {
        let area = cx.use_area();
        let changed = cx.use_state(|| 0u64);
        // What its last click or key failed with, shown until the next.
        let failed = cx.use_state(|| None::<String>);
        // Its own `every` unless the app set one.
        let every = props.every.or_else(|| props.script.borrow().every());
        let _ = cx.use_tick_when(every.unwrap_or(Duration::MAX), every.is_some());
        let drawn = match failed.get() {
            Some(why) => Err(why),
            None => props.script.borrow_mut().render(area.width, area.height),
        };
        let node = drawn.unwrap_or_else(|why| Node::text(&why).tone("danger"));
        let script = Rc::clone(&props.script);
        let (clicked, click_failed) = (changed, failed);
        let shown = element(&node, move |hit| {
            click_failed.set(script.borrow_mut().click(&hit).err());
            clicked.update(|n| *n += 1);
        });
        let keys = props.script.borrow().takes_keys();
        // A script with keys has them as soon as it shows.
        let focus = cx.use_focus();
        cx.use_effect(keys, move |keys: &bool| {
            if *keys {
                focus.request();
            }
        });
        let script = Rc::clone(&props.script);
        shown
            .focusable(keys)
            .on_key(move |key| match script.borrow_mut().key(key) {
                Ok(taken) => {
                    failed.set(None);
                    changed.update(|n| *n += 1);
                    if taken { Handled::Yes } else { Handled::No }
                }
                Err(why) => {
                    failed.set(Some(why));
                    Handled::Yes
                }
            })
    }
}
