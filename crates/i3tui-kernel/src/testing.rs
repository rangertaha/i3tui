//! Headless tests: a kernel, one view and a buffer to read the screen from.
//!
//! With the `testing` feature, [`compose`] puts components inside each
//! other in many ways and checks what must hold whatever the nesting.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

use crate::element::Element;
use crate::event::{Event, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind};
use crate::kernel::{Kernel, ViewId, Viewport};

#[cfg(feature = "testing")]
pub mod compose;
#[cfg(feature = "testing")]
mod invariants;
mod model;
#[cfg(test)]
pub(crate) mod plant;

/// How many frames [`TestApp::settle`] draws before it gives up.
const SETTLE_ROUNDS: u32 = 100;

/// One thing a test does to an app. Scripts are lists of them, and an
/// app keeps the ones it got so it can be built again and replayed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// A key with modifiers held.
    Key(KeyCode, Mods),
    /// Text typed a character at a time, one frame after.
    Type(String),
    /// A click at a cell.
    Click(u16, u16),
    /// A click on the `n`th focusable container that can be clicked,
    /// counted round in tree order, at the middle of what shows of it.
    ClickFocusable(u16),
    /// A wheel notch at a cell, down or up.
    Wheel {
        /// Column.
        x: u16,
        /// Row.
        y: u16,
        /// Down, else up.
        down: bool,
    },
    /// A new size: width, then height.
    Resize(u16, u16),
    /// The clock moved on.
    Advance(Duration),
    /// The window gained the focus, or lost it.
    WindowFocus(bool),
    /// A message on the bus, what the test kit's samples listen for.
    Signal(Signal),
    /// A frame drawn.
    Frame,
    /// Frames drawn until nothing is left to do.
    Settle,
}

/// What the test kit's samples hear on the bus: data changing under
/// them while a script runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Signal {
    /// Keyed lists move their rows around.
    Reorder(u64),
    /// Components with state take a new value.
    Set(u64),
    /// Components with a sender post to themselves.
    Post(u64),
}

/// How an app was made and what it got since, to build it again.
#[derive(Clone)]
#[cfg_attr(not(feature = "testing"), allow(dead_code))]
struct Recipe {
    make: Rc<dyn Fn() -> Kernel>,
    root: Element,
    steps: Vec<Step>,
}

/// One view drawn into a buffer of its own, a frame drawn on every change
/// of size.
pub struct TestApp {
    kernel: Kernel,
    view: ViewId,
    buf: Buffer,
    /// `None` once something was done to it that can't be replayed.
    recipe: Option<Recipe>,
    /// Steps it got.
    steps: usize,
    /// The first panic [`TestApp::apply`] caught: the step and its message.
    escaped: Option<(usize, String)>,
}

impl TestApp {
    /// `root` at 80×24, its first frame drawn.
    #[must_use]
    pub fn new(root: Element) -> Self {
        Self::from_maker(Kernel::new, root)
    }

    /// `root` at 80×24 in a kernel `make` sets up, its modules added say,
    /// its first frame drawn. Unlike [`TestApp::from_kernel`] it can be
    /// built again, which the composition checks need.
    #[must_use]
    pub fn from_maker(make: impl Fn() -> Kernel + 'static, root: Element) -> Self {
        let mut app = Self::from_kernel(make(), root.clone());
        app.recipe = Some(Recipe {
            make: Rc::new(make),
            root,
            steps: Vec::new(),
        });
        app
    }

    /// `root` at 80×24 in a kernel you set up first, its modules added
    /// say, its first frame drawn. With no clock given, spans read a fake
    /// one that steps a microsecond each time it's read.
    #[must_use]
    pub fn from_kernel(mut kernel: Kernel, root: Element) -> Self {
        if !kernel.has_clock() {
            kernel.set_clock(fake_clock());
        }
        let viewport = Viewport {
            width: 80,
            height: 24,
        };
        let view = kernel.add_view(root, viewport);
        let mut app = Self {
            kernel,
            view,
            buf: Buffer::empty(Rect::new(0, 0, viewport.width, viewport.height)),
            recipe: None,
            steps: 0,
            escaped: None,
        };
        app.draw();
        app
    }

    /// The same app at `width`×`height`, a frame drawn.
    #[must_use]
    pub fn size(mut self, width: u16, height: u16) -> Self {
        self.run(Step::Resize(width, height));
        self
    }

    /// Draws a frame.
    pub fn frame(&mut self) {
        self.run(Step::Frame);
    }

    /// Moves the clock on by `by` and draws a frame, so ticks that came
    /// due fire.
    pub fn advance(&mut self, by: Duration) {
        self.run(Step::Advance(by));
    }

    /// Draws frames until nothing is left to do: posts delivered, effects
    /// run, what they changed rendered.
    ///
    /// # Panics
    ///
    /// When it's still busy after 100 frames, likely an effect that sets
    /// state every time it runs.
    pub fn settle(&mut self) {
        self.run(Step::Settle);
    }

    /// Presses `code` and draws a frame.
    pub fn press(&mut self, code: KeyCode) {
        self.press_with(code, Mods::NONE);
    }

    /// Presses `code` with `mods` held and draws a frame.
    pub fn press_with(&mut self, code: KeyCode, mods: Mods) {
        self.run(Step::Key(code, mods));
    }

    /// Types `text` a character at a time, no modifiers, then draws a
    /// frame. Each is its own event, none merge.
    pub fn type_text(&mut self, text: &str) {
        self.run(Step::Type(text.to_owned()));
    }

    /// Clicks at `(x, y)`, a button down then up, and draws a frame.
    pub fn click(&mut self, x: u16, y: u16) {
        self.run(Step::Click(x, y));
    }

    /// Rolls the wheel one step at `(x, y)`, down or up, and draws a frame.
    pub fn scroll(&mut self, x: u16, y: u16, down: bool) {
        self.run(Step::Wheel { x, y, down });
    }

    /// Does `step`. A panic that gets out of the kernel is caught and
    /// kept, for the composition checks to report, so a script goes on.
    pub fn apply(&mut self, step: Step) {
        let at = self.steps;
        let ran = catch_unwind(AssertUnwindSafe(|| self.run(step)));
        if let Err(payload) = ran
            && self.escaped.is_none()
        {
            self.escaped = Some((at, crate::wrappers::message(&*payload)));
        }
    }

    /// How many steps it got: keys, clicks, resizes and the rest.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// Does `step`, kept so the app can be replayed.
    fn run(&mut self, step: Step) {
        self.steps += 1;
        if let Some(recipe) = &mut self.recipe {
            recipe.steps.push(step.clone());
        }
        match step {
            Step::Key(code, mods) => {
                self.send(Event::Key(KeyEvent::new(code, mods)));
            }
            Step::Type(text) => {
                for c in text.chars() {
                    let key = KeyEvent::new(KeyCode::Char(c), Mods::NONE);
                    self.kernel.event(self.view, Event::Key(key));
                }
                self.draw();
            }
            Step::Click(x, y) => self.click_at(x, y),
            Step::ClickFocusable(n) => match model::Paint::new(self).clickable(self, n) {
                Some((x, y)) => self.click_at(x, y),
                None => self.draw(),
            },
            Step::Wheel { x, y, down } => {
                let kind = if down {
                    MouseKind::ScrollDown
                } else {
                    MouseKind::ScrollUp
                };
                self.send(Event::Mouse(MouseEvent::new(kind, x, y)));
            }
            Step::Resize(width, height) => {
                self.kernel.resize(self.view, Viewport { width, height });
                self.buf = Buffer::empty(Rect::new(0, 0, width, height));
                self.draw();
            }
            Step::Advance(by) => {
                let now = self.kernel.now() + by;
                self.kernel.advance(now);
                self.draw();
            }
            Step::Signal(signal) => {
                let value: Rc<dyn std::any::Any> = Rc::new(signal);
                crate::hooks::with_store(self.kernel.store, |store| {
                    store.send(std::any::TypeId::of::<Signal>(), value);
                });
                self.draw();
            }
            Step::WindowFocus(on) => {
                self.send(if on {
                    Event::FocusGained
                } else {
                    Event::FocusLost
                });
            }
            Step::Frame => self.draw(),
            Step::Settle => {
                for _ in 0..SETTLE_ROUNDS {
                    if !self.kernel.needs_frame() {
                        return;
                    }
                    self.draw();
                }
                assert!(
                    !self.kernel.needs_frame(),
                    "did not settle in {SETTLE_ROUNDS} rounds"
                );
            }
        }
    }

    fn draw(&mut self) {
        self.kernel.frame(self.view, &mut self.buf);
    }

    fn click_at(&mut self, x: u16, y: u16) {
        for kind in [MouseKind::Down, MouseKind::Up] {
            let mouse = MouseEvent::new(kind, x, y);
            self.kernel.event(self.view, Event::Mouse(mouse));
        }
        self.draw();
    }

    /// The same app built again and given the same steps, or `None` when
    /// it was made from a kernel or changed through [`TestApp::with`].
    #[cfg(feature = "testing")]
    fn replay(&self) -> Option<Self> {
        let recipe = self.recipe.as_ref()?;
        let make = Rc::clone(&recipe.make);
        let mut app = Self::from_kernel(make(), recipe.root.clone());
        app.recipe = Some(Recipe {
            make,
            root: recipe.root.clone(),
            steps: Vec::new(),
        });
        for step in &recipe.steps {
            app.apply(step.clone());
        }
        Some(app)
    }

    /// The path of the focused container, `None` when nothing has focus.
    #[must_use]
    pub fn focused(&self) -> Option<String> {
        self.kernel.focused(self.view).map(str::to_owned)
    }

    /// The kernel running the app, to read what tests ask it.
    #[must_use]
    pub fn kernel(&self) -> &Kernel {
        &self.kernel
    }

    /// The kernel running the app, to change it between frames.
    pub fn kernel_mut(&mut self) -> &mut Kernel {
        &mut self.kernel
    }

    /// Where the container at `path` was last laid out.
    ///
    /// # Panics
    ///
    /// When there's no container at `path`.
    #[must_use]
    pub fn rect(&self, path: &str) -> Rect {
        self.kernel
            .rect(path)
            .unwrap_or_else(|| panic!("no container at {path}"))
    }

    fn send(&mut self, event: Event) {
        self.kernel.event(self.view, event);
        self.draw();
    }

    /// The view this app draws, for events sent through [`TestApp::with`].
    #[must_use]
    pub fn view(&self) -> ViewId {
        self.view
    }

    /// Runs `f` on the kernel, for what `TestApp` doesn't wrap. What it
    /// does can't be replayed, so the composition checks that build the
    /// app again are skipped from then on.
    pub fn with<R>(&mut self, f: impl FnOnce(&mut Kernel) -> R) -> R {
        self.recipe = None;
        f(&mut self.kernel)
    }

    /// How many times the container at `path` rendered since it was mounted.
    ///
    /// # Panics
    ///
    /// When there's no container at `path`, so a typo fails the test.
    #[must_use]
    pub fn renders(&self, path: &str) -> usize {
        self.kernel
            .renders(path)
            .unwrap_or_else(|| panic!("no container at {path}"))
    }

    /// How many children the container at `path` has mounted. A
    /// scrolling container mounts only those near the viewport.
    ///
    /// # Panics
    ///
    /// When there's no container at `path`.
    #[must_use]
    pub fn children(&self, path: &str) -> usize {
        self.kernel
            .children(path)
            .unwrap_or_else(|| panic!("no container at {path}"))
    }

    /// Whether a container is mounted at `path`.
    #[must_use]
    pub fn mounted(&self, path: &str) -> bool {
        self.kernel.mounted(path)
    }

    /// The last frame's cells, to read their colours.
    #[must_use]
    pub fn buffer(&self) -> &Buffer {
        &self.buf
    }

    /// The screen as text: rows joined by `\n`, each without its trailing
    /// spaces.
    #[must_use]
    pub fn screen(&self) -> String {
        let width = usize::from(self.buf.area.width);
        let mut rows = Vec::with_capacity(usize::from(self.buf.area.height));
        for cells in self.buf.content().chunks(width.max(1)) {
            let mut row = String::with_capacity(width);
            let mut hidden = 0;
            for cell in cells {
                // A wide symbol covers the cells after it, which hold a
                // space the screen doesn't show.
                if hidden > 0 {
                    hidden -= 1;
                    continue;
                }
                row.push_str(cell.symbol());
                hidden = i3tui_text::cells::width(cell.symbol())
                    .count()
                    .saturating_sub(1);
            }
            rows.push(row.trim_end().to_owned());
        }
        rows.join("\n")
    }
}

/// A clock a microsecond later on each read, so spans in tests have a
/// length that depends only on what ran.
fn fake_clock() -> Arc<dyn Fn() -> Duration + Send + Sync> {
    let reads = AtomicU64::new(0);
    Arc::new(move || Duration::from_micros(reads.fetch_add(1, Ordering::Relaxed) + 1))
}

#[cfg(test)]
mod tests {
    use ratatui_core::style::Style;

    use super::TestApp;
    use crate::tree::Audit;
    use crate::{Canvas, Draw, DrawCx, KeyCode, Limits, Size, Text, VirtualList, leaf};

    /// Three lines, so a 4 line viewport cuts the second row.
    #[derive(Clone, PartialEq)]
    struct Tall(u64);

    impl Draw for Tall {
        fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
            for i in 0..3u16 {
                let line = format!("{} {i}", self.0);
                c.text(
                    (0, i),
                    &i3tui_text::cells::CellStr::new(&line),
                    Style::default(),
                );
            }
        }

        fn measure(&self, limits: Limits) -> Size {
            limits.clamp(Size {
                width: 5,
                height: 3,
            })
        }
    }

    #[test]
    fn the_audit_sees_a_focused_leaf_cut_by_a_scroll() {
        let list = VirtualList::new(10, |i| leaf(Tall(i)).focusable(true));
        let mut t = TestApp::new(list.into()).size(10, 4);
        t.press(KeyCode::Tab);
        t.press(KeyCode::Down);
        // Row 0 has focus and shows its last two lines, cut by the viewport.
        assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Tall#0"));
        assert_eq!(t.screen(), "0 1\n0 2\n1 0\n1 1");
        let focus = t.kernel.views[t.view].focus.node;
        t.kernel.tree.audit = Some(Audit::default());
        t.draw();
        let audit = t.kernel.tree.audit.take().unwrap_or_default();
        // The focus ring and drawing-inside checks only see what's here.
        assert!(
            audit.drawn.iter().any(|(id, _, _)| Some(*id) == focus),
            "the focused leaf drew and the audit has no record of it"
        );
    }

    #[test]
    fn wide_text_shows_once_on_the_screen() {
        let t = TestApp::new(Text::new("宽x").into()).size(4, 1);
        assert_eq!(t.screen(), "宽x");
    }

    #[test]
    fn a_frame_clears_what_was_drawn_before() {
        let mut t = TestApp::new(Text::new("abc").into()).size(4, 1);
        t.buf[(3, 0)].set_symbol("z");
        t.frame();
        assert_eq!(t.screen(), "abc");
        t = t.size(2, 1);
        assert_eq!(t.screen(), "a…");
    }
}
