//! Progress bars as drawn.
use std::time::Instant;

use i3tui_tiles::Theme;
use i3tui_widgets::progress::{Progress, ProgressBar};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

fn line(progress: &Progress, width: u16) -> String {
    let theme = Theme::default();
    let mut buf = Buffer::empty(Rect::new(0, 0, width, 1));
    ProgressBar::new(progress, &theme, Instant::now()).render(buf.area, &mut buf);
    (0..width).map(|x| buf[(x, 0)].symbol()).collect()
}

#[test]
fn the_percent_matches_the_count() {
    let start = Instant::now();
    for (done, total) in [(29, 100), (57, 100), (7, 25), (1, 3)] {
        let mut work = Progress::new("Copying", Some(total), start);
        work.set(done, start);
        let shown = line(&work, 80);
        let percent = done * 100 / total;
        assert!(
            shown.contains(&format!("{percent}% · {done} of {total}")),
            "{shown}"
        );
    }
}
