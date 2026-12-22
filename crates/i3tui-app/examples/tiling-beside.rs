//! The tiling as one component among others: a sidebar at the left, the
//! whole tiling (its bar, workspaces, panes and chrome) at the right.
//! Alt+Enter opens a pane, Alt+Shift+e or `:exit` quits.
//! `cargo run -p i3tui-app --example tiling-beside`

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use i3tui_app::App;
use i3tui_components::{Card, List, ListItem};
use i3tui_kernel::{Children, Cx, Element, Layout, Limits, Size, Stack, component};
use i3tui_runtime::Runtime;
use i3tui_tiles::{Component, Components, Config, Effect, Manager, PaneView, Tiling};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

/// A pane that says hello.
struct Hello;

impl Component for Hello {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("Hello")
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, _: &PaneView<'_>) {
        let room = usize::from(area.width.saturating_sub(1));
        buf.set_stringn(
            area.x + 1,
            area.y,
            "Hello from a pane.",
            room,
            Style::default(),
        );
    }
}

/// What panes can show: one kind.
struct Parts;

impl Components for Parts {
    fn names(&self) -> Vec<String> {
        vec!["hello".to_owned()]
    }

    fn default_name(&self) -> String {
        "hello".to_owned()
    }

    fn title(&self, _: &str) -> Option<String> {
        Some("Hello".to_owned())
    }

    fn create(&mut self, _: &str, _: Option<&serde_json::Value>) -> Option<Box<dyn Component>> {
        Some(Box::new(Hello))
    }
}

/// A sidebar 24 wide, the rest the tiling.
struct Side;

impl Layout for Side {
    fn measure(&self, limits: Limits, _: &mut Children<'_>) -> Size {
        limits.clamp(limits.max)
    }

    fn arrange(&self, area: Rect, _: &mut Children<'_>, out: &mut Vec<Rect>) {
        let side = area.width.min(24);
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

/// The screen, which takes nothing.
#[derive(Clone, PartialEq)]
struct Screen;

fn screen(cx: &mut Cx, _: &Screen) -> Element {
    let manager = cx
        .use_ref(|| {
            Rc::new(RefCell::new(Manager::new(
                Config::default(),
                Box::new(Parts),
            )))
        })
        .borrow()
        .clone();
    let runtime = cx.use_context::<Runtime>();
    let tiling = Tiling::new(manager)
        .autofocus(true)
        .on_effect(move |effect| {
            if let (Effect::Exit, Some(runtime)) = (effect, &runtime) {
                runtime.quit_anyway();
            }
        });
    let side = Card::new().title("Projects").child(List::new([
        ListItem::new("website"),
        ListItem::new("api"),
        ListItem::new("docs"),
    ]));
    Element::from(Stack::new().child(side).child(tiling)).layout(Side)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(screen, Screen)).run()?;
    Ok(())
}
