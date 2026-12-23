//! A component on a test screen, themed and still, as the tests of more
//! than one file draw it.

use std::time::Duration;

use i3tui_components::Look;
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Provider};
use i3tui_theme::Theme;

/// `root` on a `width` × `height` screen, in the default theme, nothing
/// moving.
pub(crate) fn app(root: impl Into<Element>, width: u16, height: u16) -> TestApp {
    TestApp::new(themed(root)).size(width, height)
}

/// The same on a kernel recording at `level`, from the first frame.
#[allow(dead_code)]
pub(crate) fn app_at(
    level: i3tui_kernel::Level,
    root: impl Into<Element>,
    width: u16,
    height: u16,
) -> TestApp {
    let mut kernel = i3tui_kernel::Kernel::new();
    kernel.instrument(level);
    TestApp::from_kernel(kernel, themed(root)).size(width, height)
}

/// `root` under the default theme, still.
fn themed(root: impl Into<Element>) -> Element {
    let look = Look {
        plain: false,
        still: true,
    };
    Provider::new(Theme::default())
        .child(Provider::new(look).child(root.into()))
        .into()
}

/// Draws frames until the screen holds `text`, for what a feed's thread
/// brings. False when it never does.
// Not every file of tests waits on a feed.
#[allow(dead_code)]
pub(crate) fn frames_until(t: &mut TestApp, text: &str) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        t.frame();
        if t.screen().contains(text) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}
