//! Offcanvas: a panel that slides over the screen from an edge. See
//! docs/components/offcanvas.md.

use i3tui_kernel::{Callback, Element, element};

use crate::base::{Common, Slot, common_options};
use crate::layer::Edge;

/// A panel over the screen along one edge, for navigation or details you
/// open and close. Focus stays in it while it's open.
#[derive(Clone)]
pub struct Offcanvas {
    props: Props,
    common: Common,
}

#[derive(Clone, PartialEq)]
struct Props {
    body: Slot,
    title: Option<String>,
    edge: Edge,
    width: u16,
    height: u16,
    open: bool,
    backdrop: bool,
    on_close: Option<Callback<()>>,
}

impl Offcanvas {
    /// A closed panel holding `body`.
    #[must_use]
    pub fn new(body: impl Into<Element>) -> Self {
        Self {
            props: Props {
                body: Slot::new(vec![body.into()]),
                title: None,
                edge: Edge::Left,
                width: 30,
                height: 10,
                open: false,
                backdrop: true,
                on_close: None,
            },
            common: Common::default(),
        }
    }

    /// The first row, bold.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.props.title = Some(title.into());
        self
    }

    /// The edge it's on. `Left` by default.
    #[must_use]
    pub fn edge(mut self, edge: Edge) -> Self {
        self.props.edge = edge;
        self
    }

    /// Its width on the left or right, in cells, at most 90 % of the
    /// screen. 30 by default.
    #[must_use]
    pub fn width(mut self, cells: u16) -> Self {
        self.props.width = cells;
        self
    }

    /// Its height at the top or bottom, in cells, at most 90 % of the
    /// screen. 10 by default.
    #[must_use]
    pub fn height(mut self, cells: u16) -> Self {
        self.props.height = cells;
        self
    }

    /// Shown or not. Closed by default.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.props.open = open;
        self
    }

    /// Dims what's under it and closes on a click there. On by default.
    #[must_use]
    pub fn backdrop(mut self, backdrop: bool) -> Self {
        self.props.backdrop = backdrop;
        self
    }

    /// Called on `Esc` or a click on the backdrop. Close it here.
    #[must_use]
    pub fn on_close(mut self, f: impl Fn() + 'static) -> Self {
        self.props.on_close = Some(Callback::new(move |()| f()));
        self
    }

    common_options!();
}

impl From<Offcanvas> for Element {
    fn from(offcanvas: Offcanvas) -> Self {
        offcanvas
            .common
            .apply(element(imp::Offcanvas, offcanvas.props))
    }
}

mod imp {
    use std::rc::Rc;

    use i3tui_kernel::{Component, Cx, Element, Handled, KeyCode, KeyEvent};
    use i3tui_layout::Breakpoint;

    use super::Props;
    use crate::base::{Column, Grow, Skin, Strip, bold, fire};
    use crate::layer::{Anchor, Edge, Floating, Place, Want, Z, panel, use_layer};

    pub(super) struct Offcanvas;

    impl Component for Offcanvas {
        type Props = Props;

        fn render(&self, cx: &mut Cx, p: &Props) -> Element {
            let skin = Skin::of(cx);
            let layer = use_layer(cx);
            if !p.open {
                return layer.hide();
            }
            // Below `Sm` it covers the screen.
            let small = skin.bp < Breakpoint::Sm;
            let across = matches!(p.edge, Edge::Left | Edge::Right);
            let size = |cells: u16| {
                if small {
                    Want::Fill
                } else {
                    Want::Share(cells, 90)
                }
            };
            let (width, height) = if across {
                (size(p.width), Want::Fill)
            } else {
                (Want::Fill, size(p.height))
            };
            let mut rows: Vec<Element> = Vec::new();
            if let Some(title) = &p.title {
                let style = skin.ink(skin.glow()).patch(bold());
                rows.push(Strip::new().fit(title.clone(), style).into());
            }
            rows.extend(p.body.iter().map(|el| el.hint(Grow)));
            let place = Place {
                anchor: Anchor::Edge(p.edge),
                width,
                height,
            };
            let mut floating = Floating::new(panel(&skin, skin.glow(), Column::of(rows)), place);
            floating.backdrop = p.backdrop;
            floating.on_backdrop.clone_from(&p.on_close);
            floating.modal = true;
            let on = p.on_close.clone();
            floating.on_key = Some(Rc::new(move |key: &KeyEvent| {
                if key.code == KeyCode::Esc && on.is_some() {
                    fire(on.as_ref(), ());
                    Handled::Yes
                } else {
                    Handled::No
                }
            }));
            layer.show(Z::Panel, floating)
        }
    }
}
