//! Windows: i3's or sway's windows by workspace, the focused one marked.
//! With `$I3SOCK` set it reads the i3 running; without it, it shows its
//! empty state. Tab to the list, `j` and `k` move, `/` searches, Enter
//! focuses the window.
//! `make preview C=windows E=list`; `q` quits.
//!
//! shot: 80x12 keys: Tab

use i3tui_app::App;
use i3tui_components::Windows;
use i3tui_runtime::Runtime;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rt = Runtime::new();
    if std::env::var_os("I3SOCK").is_some() {
        rt.add_source("i3", "i3:")?;
    }
    App::builder().runtime(rt).root(Windows::new()).run()?;
    Ok(())
}
