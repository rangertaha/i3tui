//! Chrome drawn as kernel components: a kernel of its own, one view over
//! the area the chrome takes, its tree built from a model the chrome
//! hands it. Only what the tree draws is copied onto the screen, so what
//! tiling drew under it shows where it draws nothing, as a Drawer slides.
//!
//! Like [`crate::ComponentPane`], it draws in the theme tiling draws in,
//! and with tiling's `smooth` off, nothing in it moves.
//!
//! Tiling hands it the keys the chrome takes, and the tree
//! answers through an [`Outbox`]: what the person chose, read back by the
//! chrome after each, which then acts on tiling as it always did.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use i3tui_components::Look;
use i3tui_kernel::{Cx, Element, Event, Kernel, Provider, Sender, ViewId, Viewport, component};
use i3tui_theme::ThemeProvider;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Position, Rect};
use ratatui::style::Color;

use crate::component_pane::{chrome_theme, key_event, mouse_event};
use crate::keys::Chord;
use crate::theme::Theme;

/// Where a hosted tree's answers go: the chrome reads them back after
/// each key it handed the tree. The same outbox is the same.
pub(crate) struct Outbox<O>(Rc<RefCell<Vec<O>>>);

impl<O> Outbox<O> {
    /// Posts `answer` for the chrome to read.
    pub(crate) fn send(&self, answer: O) {
        self.0.borrow_mut().push(answer);
    }
}

impl<O> Clone for Outbox<O> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<O> PartialEq for Outbox<O> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// How a hosted tree is built: from the model, posting answers to the
/// outbox.
pub(crate) type Build<M, O> = fn(&M, &Outbox<O>) -> Element;

/// A tree of components drawn over part of the screen, from a model `M`,
/// answering with `O`s.
pub(crate) struct Hosted<M: Clone + PartialEq + 'static, O: 'static = ()> {
    kernel: Kernel,
    view: ViewId,
    viewport: Viewport,
    screen: Buffer,
    slot: Rc<Slot<M>>,
    outbox: Outbox<O>,
    /// Whether every cell of its area is copied, a blank one too, so
    /// nothing under it shows: a finder's box. Off, what it leaves blank
    /// shows what's under it, as a Drawer slides.
    opaque: bool,
    /// Whether a cell the tree gives no background is on the theme's
    /// ground, not the terminal's.
    filled: bool,
    /// Where it was last drawn on the screen: its cursor and a click
    /// are placed from there.
    origin: Position,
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

struct Root<M, O> {
    slot: Rc<Slot<M>>,
    outbox: Outbox<O>,
    build: Build<M, O>,
}

impl<M, O> Clone for Root<M, O> {
    fn clone(&self) -> Self {
        Self {
            slot: Rc::clone(&self.slot),
            outbox: self.outbox.clone(),
            build: self.build,
        }
    }
}

impl<M, O> PartialEq for Root<M, O> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.slot, &other.slot)
    }
}

fn root<M: Clone + 'static, O: 'static>(cx: &mut Cx, props: &Root<M, O>) -> Element {
    let _ = cx.use_posted::<Changed>();
    if props.slot.root.borrow().is_none() {
        *props.slot.root.borrow_mut() = Some(cx.sender());
    }
    let tree = (props.build)(&props.slot.model.borrow(), &props.outbox);
    let look = *props.slot.look.borrow();
    let theme = props.slot.theme.borrow().clone();
    Element::from(ThemeProvider::new(theme).child(Provider::new(look).child(tree))).transparent()
}

impl<M: Clone + PartialEq + 'static, O: 'static> Hosted<M, O> {
    /// The tree `build` makes of `model`, its clock started now.
    pub(crate) fn new(build: Build<M, O>, model: M) -> Self {
        let slot = Rc::new(Slot {
            model: RefCell::new(model),
            theme: RefCell::new(i3tui_theme::Theme::default()),
            look: RefCell::new(Look::default()),
            root: RefCell::new(None),
        });
        let outbox = Outbox(Rc::new(RefCell::new(Vec::new())));
        let mut kernel = Kernel::new();
        let viewport = Viewport::new(1, 1);
        let view = kernel.add_view(
            component(
                root::<M, O>,
                Root {
                    slot: Rc::clone(&slot),
                    outbox: outbox.clone(),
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
            outbox,
            opaque: false,
            filled: false,
            origin: Position::new(0, 0),
            started: Instant::now(),
        }
    }

    /// Every cell of its area copied, a blank one too: nothing under it
    /// shows.
    pub(crate) const fn opaque(mut self) -> Self {
        self.opaque = true;
        self
    }

    /// [`Self::opaque`], on the ground of the theme it draws in.
    pub(crate) const fn filled(mut self) -> Self {
        self.filled = true;
        self.opaque()
    }

    /// Hands the tree `chord`, as the focused component there takes it,
    /// and gives what it answered.
    pub(crate) fn key(&mut self, chord: Chord) -> Vec<O> {
        self.kernel.advance(self.started.elapsed());
        self.kernel.event(self.view, Event::Key(key_event(chord)));
        self.answers()
    }

    /// Hands the tree a click, a wheel turn or a move at a place on the
    /// screen, and gives what it answered; none when it's off where the
    /// tree was last drawn.
    pub(crate) fn mouse(&mut self, mouse: ratatui::crossterm::event::MouseEvent) -> Option<Vec<O>> {
        let mut event = mouse_event(mouse)?;
        let x = event.x.checked_sub(self.origin.x)?;
        let y = event.y.checked_sub(self.origin.y)?;
        if x >= self.viewport.width || y >= self.viewport.height {
            return None;
        }
        (event.x, event.y) = (x, y);
        self.kernel.advance(self.started.elapsed());
        self.kernel.event(self.view, Event::Mouse(event));
        Some(self.answers())
    }

    /// Whether it has more to draw in time: a Drawer on its way. One no
    /// longer drawn (its client gone midway, another view shown) is not:
    /// what was due stays due then, and would be waited on for ever.
    pub(crate) fn moving(&self) -> bool {
        const LATE: std::time::Duration = std::time::Duration::from_millis(500);
        self.kernel
            .next_deadline()
            .is_some_and(|due| self.started.elapsed() < due + LATE)
    }

    /// Where the tree's cursor is on the screen, when it shows one.
    pub(crate) fn cursor(&self) -> Option<Position> {
        let at = self.kernel.cursor(self.view)?;
        Some(Position::new(self.origin.x + at.x, self.origin.y + at.y))
    }

    /// What the tree answered since last asked.
    fn answers(&mut self) -> Vec<O> {
        // The answers' effects (a focus moved, a state set) settle in a
        // frame of their own before the chrome reads them.
        self.kernel.frame(self.view, &mut self.screen);
        std::mem::take(&mut *self.outbox.0.borrow_mut())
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
        self.origin = area.as_position();
        let look = Look {
            plain: theme.no_colour,
            still: !smooth,
        };
        let kernel_theme = chrome_theme(theme);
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
        // Drawer slides away, lets what's under it show.
        self.screen.reset();
        self.kernel.frame(self.view, &mut self.screen);
        // What the first frame's effects asked for (the focus, a state
        // set) shows in the frames after it.
        for _ in 0..4 {
            if !self.kernel.needs_frame() {
                break;
            }
            self.screen.reset();
            self.kernel.frame(self.view, &mut self.screen);
        }
        for y in 0..area.height.min(self.screen.area.height) {
            for x in 0..area.width.min(self.screen.area.width) {
                let cell = &self.screen[(x, y)];
                if !self.opaque && is_blank(cell) {
                    continue;
                }
                let into = &mut buf[(area.x + x, area.y + y)];
                *into = cell.clone();
                if self.filled && cell.bg == Color::Reset {
                    into.set_bg(theme.ground.colour());
                }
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

    fn words(word: &&'static str, _: &super::Outbox<()>) -> i3tui_kernel::Element {
        Text::new(*word).into()
    }

    #[test]
    fn it_draws_its_tree_and_leaves_the_rest_as_it_was() {
        let mut hosted = Hosted::new(words, "hi");
        let mut buf = Buffer::with_lines(["..........", ".........."]);
        hosted.draw(Rect::new(2, 1, 6, 1), &Theme::default(), false, &mut buf);
        assert_eq!(buf, Buffer::with_lines(["..........", "..hi......"]));
    }

    fn pressed(_: &&'static str, out: &super::Outbox<&'static str>) -> i3tui_kernel::Element {
        let out = out.clone();
        i3tui_components::Button::new("go")
            .on_press(move || out.send("pressed"))
            .into()
    }

    #[test]
    fn a_click_on_what_it_drew_reaches_it_at_its_place() {
        use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
        let mut hosted = Hosted::new(pressed, "");
        let mut buf = Buffer::empty(Rect::new(0, 0, 20, 4));
        hosted.draw(Rect::new(5, 2, 10, 1), &Theme::default(), false, &mut buf);
        let click = |kind, column, row| MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        };
        assert_eq!(
            hosted.mouse(click(MouseEventKind::Down(MouseButton::Left), 1, 0)),
            None,
            "off it"
        );
        let mut heard = hosted
            .mouse(click(MouseEventKind::Down(MouseButton::Left), 7, 2))
            .unwrap_or_default();
        heard.extend(
            hosted
                .mouse(click(MouseEventKind::Up(MouseButton::Left), 7, 2))
                .unwrap_or_default(),
        );
        assert_eq!(heard, ["pressed"], "{buf:?}");
    }

    #[test]
    fn opaque_it_hides_what_is_under_where_it_draws_nothing() {
        let mut hosted = Hosted::new(words, "hi").opaque();
        let mut buf = Buffer::with_lines(["......"]);
        hosted.draw(Rect::new(0, 0, 4, 1), &Theme::default(), false, &mut buf);
        assert_eq!(buf, Buffer::with_lines(["hi  .."]));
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
