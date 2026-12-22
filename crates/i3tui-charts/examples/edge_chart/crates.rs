//! i3tui's crates and the crates they use, each edge as heavy as the
//! times the one names the other in its source.
//! `make crates`; `j` `k` and `h` `l` move, the mouse lights a name's
//! edges, `q` quits.
//!
//! shot: 80x24

use i3tui_app::App;
use i3tui_charts::EdgeChart;

/// Uses, user and used, counted in `src/` on 2026-12-22.
const USES: &[(&str, &str, f64)] = &[
    ("components", "kernel", 321.0),
    ("components", "theme", 118.0),
    ("components", "text", 90.0),
    ("components", "rows", 85.0),
    ("components", "layout", 43.0),
    ("components", "content", 38.0),
    ("components", "fdc3", 25.0),
    ("components", "link", 20.0),
    ("components", "runtime", 14.0),
    ("tiles", "core", 70.0),
    ("tiles", "text", 53.0),
    ("tiles", "kernel", 45.0),
    ("tiles", "theme", 45.0),
    ("tiles", "components", 16.0),
    ("tiles", "runtime", 4.0),
    ("tiles", "content", 3.0),
    ("app", "kernel", 27.0),
    ("app", "tiles", 26.0),
    ("app", "theme", 13.0),
    ("app", "link", 10.0),
    ("app", "runtime", 4.0),
    ("app", "config", 4.0),
    ("charts", "components", 19.0),
    ("charts", "rows", 9.0),
    ("charts", "kernel", 8.0),
    ("charts", "theme", 7.0),
    ("charts", "text", 5.0),
    ("menu", "tiles", 8.0),
    ("menu", "runtime", 7.0),
    ("menu", "components", 5.0),
    ("menu", "theme", 5.0),
    ("menu", "text", 4.0),
    ("menu", "kernel", 3.0),
    ("status", "num", 11.0),
    ("status", "runtime", 4.0),
    ("status", "theme", 4.0),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let chart = USES
        .iter()
        .fold(
            EdgeChart::new().title("i3tui's crates and what they use"),
            |chart, (user, used, times)| chart.edge(*user, *used, *times),
        )
        .autofocus(true);
    App::builder().root(chart).run()?;
    Ok(())
}
