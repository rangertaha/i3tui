//! The Desktop app's picture: its first workspace, the panes kernel
//! components, drawn with fixed content. The terminal reads fixed bytes
//! and the editor is the built-in one, so nothing runs.

#[path = "../desktop/apps.rs"]
mod apps;
#[path = "../desktop/desk.rs"]
mod desk;
#[path = "../desktop/pane.rs"]
mod pane;

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use i3tui_tiles::{Config, Manager};
use ratatui::backend::TestBackend;

use apps::Content;
use desk::{Desk, LAYOUT};

const WIDTH: u16 = 160;
const HEIGHT: u16 = 45;

/// Writes `app-desktop.svg` into `root`, the shots' folder.
pub fn write(root: &Path) {
    let now = Rc::new(Cell::new(Duration::ZERO));
    let read = Rc::clone(&now);
    let desk = Desk {
        content: Content::Fixed,
        clock: Rc::new(move || read.get()),
        wake: None,
    };
    let mut manager = Manager::new(Config::default(), Box::new(desk));
    for line in LAYOUT {
        if let Err(why) = manager.command(line) {
            eprintln!("app-desktop: `{line}`: {why}");
        }
    }
    manager.set_clock("14:32".to_owned());
    let Ok(mut terminal) = ratatui::Terminal::new(TestBackend::new(WIDTH, HEIGHT));
    let _ = terminal.draw(|frame| manager.view(frame));
    // Six minutes and 18 seconds into the focus timer.
    now.set(Duration::from_secs(378));
    let _ = terminal.draw(|frame| manager.view(frame));
    let _ = terminal.draw(|frame| manager.view(frame));
    let buffer = terminal.backend().buffer().clone();
    let path = root.join("app-desktop.svg");
    let title = "Desktop: files, an editor, a shell, a calendar and a timer, tiled";
    match std::fs::write(&path, super::svg(&buffer, title, false)) {
        Ok(()) => println!("docs/img/shots/app-desktop.svg"),
        Err(why) => eprintln!("{}: {why}", path.display()),
    }
}
