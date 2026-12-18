//! A log's filter opened again holds the text in force.
mod host;

use i3tui_tiles::{NoApp, Theme};
use i3tui_widgets::logview::{Level, Log, LogWidget};

#[test]
fn slash_again_edits_the_filter_in_force() {
    let mut log = Log::new(100);
    log.push(Level::Error, "error alpha");
    log.push(Level::Info, "info beta");
    log.push(Level::Error, "errand gamma");
    let widget: LogWidget<NoApp> = LogWidget::new(log, Theme::default());
    let mut manager = host::host(widget, None);
    host::press(&mut manager, "i slash");
    host::type_in(&mut manager, "err");
    host::press(&mut manager, "Return slash");
    let screen = host::screen(&mut manager, 60, 10).join("\n");
    assert!(
        screen.contains("/err"),
        "the filter shown as it is: {screen}"
    );
    host::type_in(&mut manager, "o");
    let screen = host::screen(&mut manager, 60, 10).join("\n");
    assert!(screen.contains("error alpha"), "{screen}");
    assert!(!screen.contains("errand gamma"), "{screen}");
}
