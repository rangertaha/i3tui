//! Headless tests: a kernel, one view and a buffer to read the screen from.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use unicode_width::UnicodeWidthStr;

use crate::element::Element;
use crate::event::{Event, KeyCode, KeyEvent, Mods, MouseEvent, MouseKind};
use crate::kernel::{Kernel, ViewId, Viewport};

/// How many frames [`TestApp::settle`] draws before it gives up.
const SETTLE_ROUNDS: u32 = 100;

/// One view drawn into a buffer of its own, a frame drawn on every change
/// of size.
pub struct TestApp {
    kernel: Kernel,
    view: ViewId,
    buf: Buffer,
}

impl TestApp {
    /// `root` at 80×24, its first frame drawn.
    #[must_use]
    pub fn new(root: Element) -> Self {
        Self::from_kernel(Kernel::new(), root)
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
        };
        app.frame();
        app
    }

    /// The same app at `width`×`height`, a frame drawn.
    #[must_use]
    pub fn size(mut self, width: u16, height: u16) -> Self {
        self.kernel.resize(self.view, Viewport { width, height });
        self.buf = Buffer::empty(Rect::new(0, 0, width, height));
        self.frame();
        self
    }

    /// Draws a frame.
    pub fn frame(&mut self) {
        self.kernel.frame(self.view, &mut self.buf);
    }

    /// Moves the clock on by `by` and draws a frame, so ticks that came
    /// due fire.
    pub fn advance(&mut self, by: Duration) {
        let now = self.kernel.now() + by;
        self.kernel.advance(now);
        self.frame();
    }

    /// Draws frames until nothing is left to do: posts delivered, effects
    /// run, what they changed rendered.
    ///
    /// # Panics
    ///
    /// When it's still busy after 100 frames, likely an effect that sets
    /// state every time it runs.
    pub fn settle(&mut self) {
        for _ in 0..SETTLE_ROUNDS {
            if !self.kernel.needs_frame() {
                return;
            }
            self.frame();
        }
        assert!(
            !self.kernel.needs_frame(),
            "did not settle in {SETTLE_ROUNDS} rounds"
        );
    }

    /// Presses `code` and draws a frame.
    pub fn press(&mut self, code: KeyCode) {
        self.press_with(code, Mods::NONE);
    }

    /// Presses `code` with `mods` held and draws a frame.
    pub fn press_with(&mut self, code: KeyCode, mods: Mods) {
        self.send(Event::Key(KeyEvent::new(code, mods)));
    }

    /// Types `text` a character at a time, no modifiers, then draws a
    /// frame. Each is its own event, none merge.
    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            let key = KeyEvent::new(KeyCode::Char(c), Mods::NONE);
            self.kernel.event(self.view, Event::Key(key));
        }
        self.frame();
    }

    /// Clicks at `(x, y)`, a button down then up, and draws a frame.
    pub fn click(&mut self, x: u16, y: u16) {
        for kind in [MouseKind::Down, MouseKind::Up] {
            let mouse = MouseEvent::new(kind, x, y);
            self.kernel.event(self.view, Event::Mouse(mouse));
        }
        self.frame();
    }

    /// Rolls the wheel one step at `(x, y)`, down or up, and draws a frame.
    pub fn scroll(&mut self, x: u16, y: u16, down: bool) {
        let kind = if down {
            MouseKind::ScrollDown
        } else {
            MouseKind::ScrollUp
        };
        self.send(Event::Mouse(MouseEvent::new(kind, x, y)));
    }

    /// The path of the focused container, `None` when nothing has focus.
    #[must_use]
    pub fn focused(&self) -> Option<String> {
        self.kernel.focused(self.view).map(str::to_owned)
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
        self.frame();
    }

    /// The view this app draws, for events sent through [`TestApp::with`].
    #[must_use]
    pub fn view(&self) -> ViewId {
        self.view
    }

    /// Runs `f` on the kernel, for what `TestApp` doesn't wrap.
    pub fn with<R>(&mut self, f: impl FnOnce(&mut Kernel) -> R) -> R {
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
                hidden = cell.symbol().width().saturating_sub(1);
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
    use super::TestApp;
    use crate::Text;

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
