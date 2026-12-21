//! Chrome drawn as kernel components: a kernel of its own, one view over
//! the area the chrome takes, its tree built from a model the chrome
//! hands it. Only what the tree draws is copied onto the screen, so what
//! tiling drew under it shows where it draws nothing, as a Slider slides.
//!
//! Like [`crate::ComponentPane`], it draws in the theme tiling draws in,
//! and with tiling's `smooth` off, nothing in it moves.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use i3tui_components::Look;
use i3tui_kernel::{Cx, Element, Kernel, Provider, Sender, ViewId, Viewport, component};
use i3tui_theme::ThemeProvider;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;

use crate::component_pane::kernel_theme;
use crate::theme::Theme;

/// A tree of components drawn over part of the screen, from a model `M`.
pub(crate) struct Hosted<M: Clone + PartialEq + 'static> {
    kernel: Kernel,
    view: ViewId,
    viewport: Viewport,
    screen: Buffer,
    slot: Rc<Slot<M>>,
    started: Instant,
}

/// The model, the look and the theme, and the root's sender, posted to
/// when any changes so the root renders again.
struct Slot<M> {
    model: RefCell<M>,
    theme: RefCell<i3tui_theme::Theme>,
    look: RefCell<Look>,
    root: RefCell<Option<Sender>>,
}

impl<M> Slot<M> {
    fn changed(&self) {
        if let Some(root) = self.root.borrow().as_ref() {
            root.post(Box::new(Changed));
        }
    }
}

/// Posted to the root when the model, the look or the theme changed.
struct Changed;

struct Root<M> {
    slot: Rc<Slot<M>>,
    build: fn(&M) -> Element,
}

impl<M> Clone for Root<M> {
    fn clone(&self) -> Self {
        Self {
            slot: Rc::clone(&self.slot),
            build: self.build,
        }
    }
}

impl<M> PartialEq for Root<M> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.slot, &other.slot)
    }
}

fn root<M: Clone + 'static>(cx: &mut Cx, props: &Root<M>) -> Element {
    let _ = cx.use_posted::<Changed>();
    if props.slot.root.borrow().is_none() {
        *props.slot.root.borrow_mut() = Some(cx.sender());
    }
    let tree = (props.build)(&props.slot.model.borrow());
    let look = *props.slot.look.borrow();
    let theme = props.slot.theme.borrow().clone();
    Element::from(ThemeProvider::new(theme).child(Provider::new(look).child(tree))).transparent()
}

impl<M: Clone + PartialEq + 'static> Hosted<M> {
    /// The tree `build` makes of `model`, its clock started now.
    pub(crate) fn new(build: fn(&M) -> Element, model: M) -> Self {
        let slot = Rc::new(Slot {
            model: RefCell::new(model),
            theme: RefCell::new(i3tui_theme::Theme::default()),
            look: RefCell::new(Look::default()),
            root: RefCell::new(None),
        });
        let mut kernel = Kernel::new();
        let viewport = Viewport::new(1, 1);
        let view = kernel.add_view(
            component(
                root::<M>,
                Root {
                    slot: Rc::clone(&slot),
                    build,
                },
            ),
            viewport,
        );
        Self {
            kernel,
            view,
            viewport,
            screen: Buffer::empty(Rect::new(0, 0, 1, 1)),
            slot,
            started: Instant::now(),
        }
    }

    /// The model the tree is built from now.
    pub(crate) fn set(&mut self, model: M) {
        if *self.slot.model.borrow() != model {
            *self.slot.model.borrow_mut() = model;
            self.slot.changed();
        }
    }

    /// Draws the tree over `area` of `buf`, in `theme`, moving only when
    /// `smooth`: each cell it drew copied in, the rest left as they were.
    pub(crate) fn draw(&mut self, area: Rect, theme: &Theme, smooth: bool, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let look = Look {
            plain: theme.no_colour,
            still: !smooth,
        };
        let kernel_theme = kernel_theme(theme);
        let changed = *self.slot.look.borrow() != look || *self.slot.theme.borrow() != kernel_theme;
        if changed {
            *self.slot.look.borrow_mut() = look;
            *self.slot.theme.borrow_mut() = kernel_theme;
            self.slot.changed();
        }
        let viewport = Viewport::new(area.width, area.height);
        if viewport != self.viewport {
            self.viewport = viewport;
            self.kernel.resize(self.view, viewport);
            self.screen = Buffer::empty(Rect::new(0, 0, area.width, area.height));
        }
        self.kernel.advance(self.started.elapsed());
        // Cleared first, so a cell the tree no longer draws in, as a
        // Slider slides away, lets what's under it show.
        self.screen.reset();
        self.kernel.frame(self.view, &mut self.screen);
        for y in 0..area.height.min(self.screen.area.height) {
            for x in 0..area.width.min(self.screen.area.width) {
                let cell = &self.screen[(x, y)];
                if is_blank(cell) {
                    continue;
                }
                buf[(area.x + x, area.y + y)] = cell.clone();
            }
        }
    }
}

/// A cell the tree drew nothing in: what's under it shows.
fn is_blank(cell: &Cell) -> bool {
    *cell == Cell::default()
}

#[cfg(test)]
mod tests {
    use i3tui_kernel::Text;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    use super::Hosted;
    use crate::theme::Theme;

    fn words(word: &&'static str) -> i3tui_kernel::Element {
        Text::new(*word).into()
    }

    #[test]
    fn it_draws_its_tree_and_leaves_the_rest_as_it_was() {
        let mut hosted = Hosted::new(words, "hi");
        let mut buf = Buffer::with_lines(["..........", ".........."]);
        hosted.draw(Rect::new(2, 1, 6, 1), &Theme::default(), false, &mut buf);
        assert_eq!(buf, Buffer::with_lines(["..........", "..hi......"]));
    }

    #[test]
    fn a_new_model_is_drawn() {
        let mut hosted = Hosted::new(words, "hi");
        let mut buf = Buffer::with_lines(["......"]);
        let area = Rect::new(0, 0, 6, 1);
        hosted.draw(area, &Theme::default(), false, &mut buf);
        hosted.set("yo");
        let mut buf = Buffer::with_lines(["......"]);
        hosted.draw(area, &Theme::default(), false, &mut buf);
        assert_eq!(buf, Buffer::with_lines(["yo...."]));
    }
}
