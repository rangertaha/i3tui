//! Mode: i3's or sway's binding mode as a badge, nothing in the default
//! mode. With `$I3SOCK` set it reads the i3 running: enter a mode, like
//! resize, and it shows. Without it, only its source badge shows.
//! `make preview C=mode E=badge`; `q` quits.
//!
//! shot: 40x3

use i3tui_app::App;
use i3tui_components::Mode;
use i3tui_kernel::Text;
use i3tui_layout::{Col, Row};
use i3tui_runtime::Runtime;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rt = Runtime::new();
    if std::env::var_os("I3SOCK").is_some() {
        rt.add_source("i3", "i3:")?;
    }
    let root = Row::new()
        .child(Col::new(12).child(Text::new("i3's binding mode:")))
        .child(Col::new(12).child(Mode::new()));
    App::builder().runtime(rt).root(root).run()?;
    Ok(())
}
