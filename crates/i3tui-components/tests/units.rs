//! The runtime's components over staged units: nothing runs.
#![allow(clippy::unwrap_used, reason = "tests")]

use i3tui_components::{FailedUnits, SourceBadge, UnitsPanel, uptime};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Provider, Stack};
use i3tui_runtime::{Program, Runtime, Spec, State, UnitInfo};
use std::time::Duration;

fn staged() -> Runtime {
    let rt = Runtime::new();
    let mut market = UnitInfo::new("market", Spec::service(Program::new("market")));
    market.state = State::Running;
    market.uptime = Some(Duration::from_secs(192));
    rt.stage(&market, &[]);
    let mut broker = UnitInfo::new("broker", Spec::service(Program::new("broker")));
    broker.state = State::Failed;
    broker.retrying = true;
    rt.stage(&broker, &[]);
    let news = UnitInfo::new("news", Spec::service(Program::new("news")));
    rt.stage(&news, &[]);
    rt
}

fn screen(rt: &Runtime, root: impl Into<Element>, w: u16, h: u16) -> String {
    let root: Element = Provider::new(rt.clone()).child(root).into();
    let mut t = TestApp::new(root).size(w, h);
    t.frame();
    t.screen()
}

#[test]
fn up_times_read_short() {
    assert_eq!(uptime(Duration::from_secs(12)), "12s");
    assert_eq!(uptime(Duration::from_secs(192)), "3m 12s");
    assert_eq!(uptime(Duration::from_secs(7500)), "2h 05m");
    assert_eq!(uptime(Duration::from_secs(273_600)), "3d 4h");
}

#[test]
fn the_panel_lists_every_unit_with_its_state() {
    let rt = staged();
    let text = screen(&rt, UnitsPanel::new(), 90, 10);
    for word in [
        "market", "running", "3m 12s", "broker", "retrying", "news", "stopped",
    ] {
        assert!(text.contains(word), "{word} in\n{text}");
    }
}

#[test]
fn the_badge_says_how_its_unit_is() {
    let rt = staged();
    let row = |unit: &str| screen(&rt, SourceBadge::new(unit), 20, 1);
    assert!(row("market").contains("live"));
    assert!(row("broker").contains("restarting"));
    assert!(row("news").contains("disconnected"));
    assert!(row("ghost").contains("disconnected"));
}

#[test]
fn the_chip_counts_failed_units_and_hides_at_none() {
    let rt = staged();
    assert!(screen(&rt, FailedUnits::new(), 20, 1).contains("1 failed"));
    let fine = Runtime::new();
    assert_eq!(screen(&fine, FailedUnits::new(), 20, 1).trim(), "");
    let always = Stack::new().child(FailedUnits::new().always(true));
    assert!(screen(&fine, always, 20, 1).contains("0 failed"));
}

#[cfg(unix)]
#[test]
fn a_script_run_shows_progress_then_a_toast() {
    use i3tui_components::{ScriptRun, Toasts};
    use i3tui_kernel::KeyCode;
    let rt = Runtime::new();
    // A tiny `sh -c` stands in for a script, only here in the test.
    let line = "echo '{\"progress\": 0.5, \"message\": \"half\"}'; sleep 0.4";
    rt.add(
        "export",
        Spec::script(Program::new("sh").args(["-c", line])),
    );
    let root: Element = Provider::new(rt.clone())
        .child(Toasts::new(ScriptRun::new("export").label("Export")))
        .into();
    let mut t = TestApp::new(root).size(60, 8);
    t.frame();
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    let mut seen_progress = false;
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while std::time::Instant::now() < end {
        t.frame();
        let text = t.screen();
        seen_progress |= text.contains("half");
        if text.contains("export done") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(seen_progress, "{}", t.screen());
    assert!(t.screen().contains("export done"), "{}", t.screen());
    assert!(t.screen().contains("Export"));
}
