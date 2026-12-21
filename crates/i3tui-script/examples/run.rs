//! Runs a Rune script full screen: `cargo run -p i3tui-script --example
//! run -- examples/ui/gauge.rn`, or `make NAME` in this folder. Ctrl+C
//! quits; so does `q`, when the script doesn't take it.

use i3tui_app::App;
use i3tui_script::{Script, ScriptPane};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(path) = std::env::args().nth(1) else {
        return Err("give a script: run examples/ui/gauge.rn".into());
    };
    let source = std::fs::read_to_string(&path)?;
    let script = Script::new(&path, &source)?;
    App::builder().root(ScriptPane::new(script)).run()?;
    Ok(())
}
