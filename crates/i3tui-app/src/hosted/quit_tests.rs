//! Quitting with the runtime's work in flight, through the runner's own
//! keymap and exit: it asks first, Stay keeps it all running, Quit anyway
//! and a second quit end it, and every unit stops on the way out. A tiny
//! `sh -c` stands in for a script here, only in the test.
#![cfg(unix)]

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use i3tui_components::{Overlays, RuntimeUi};
use i3tui_kernel::{Kernel, Text, Viewport};
use i3tui_runtime::{Program, Runtime, RuntimeProvider, Spec, State};
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

use super::{Hosted, Quit};
use crate::turn::Turned;

struct Run {
    hosted: Hosted,
    runtime: Runtime,
    terminal: ratatui::Terminal<TestBackend>,
}

impl Run {
    fn new() -> Self {
        let runtime = Runtime::new();
        runtime.add(
            "build",
            Spec::script(
                Program::new("sh").args(["-c", "echo '{\"progress\": 0.4}'; exec sleep 30"]),
            ),
        );
        let mut kernel = Kernel::new();
        kernel.module(Overlays).unwrap_or_else(|e| panic!("{e}"));
        kernel.module(RuntimeUi).unwrap_or_else(|e| panic!("{e}"));
        let quit = Rc::new(Cell::new(false));
        kernel
            .module(Quit::new(Rc::clone(&quit), runtime.clone()))
            .unwrap_or_else(|e| panic!("{e}"));
        let root = RuntimeProvider::new(runtime.clone()).child(Text::new("the app"));
        let viewport = Viewport::new(80, 20);
        let view = kernel.add_view(root.into(), viewport);
        let terminal =
            ratatui::Terminal::new(TestBackend::new(80, 20)).unwrap_or_else(|e| panic!("{e}"));
        let mut run = Self {
            hosted: Hosted::new(kernel, view, viewport, quit, runtime.clone()),
            runtime,
            terminal,
        };
        run.draw();
        run
    }

    fn draw(&mut self) {
        let hosted = &mut self.hosted;
        self.terminal
            .draw(|frame| hosted.view(frame))
            .unwrap_or_else(|e| panic!("{e}"));
    }

    fn screen(&mut self) -> String {
        self.draw();
        let buffer = self.terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                text.push_str(buffer[(x, y)].symbol());
            }
            text.push('\n');
        }
        text
    }

    fn key(&mut self, code: KeyCode, mods: KeyModifiers) {
        self.hosted
            .hand(&Event::Key(KeyEvent::new(code, mods)), Instant::now());
        self.draw();
    }

    fn quit(&mut self) {
        self.key(KeyCode::Char('q'), KeyModifiers::NONE);
    }

    fn build_running(&mut self) {
        let _ = self.runtime.unit("build").run(&[]);
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end
            && !(self.runtime.unit("build").state() == State::Running
                && self
                    .runtime
                    .active()
                    .first()
                    .is_some_and(|a| a.progress.is_some()))
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.draw();
    }
}

#[test]
fn with_nothing_active_quit_quits_at_once() {
    let mut run = Run::new();
    run.quit();
    assert!(run.hosted.exiting());
    assert!(!run.runtime.asking());
}

#[test]
fn with_a_script_running_quit_lists_it_and_stay_keeps_it_running() {
    let mut run = Run::new();
    run.build_running();
    run.quit();
    assert!(!run.hosted.exiting());
    let screen = run.screen();
    assert!(screen.contains("Quit while work is running?"), "{screen}");
    assert!(screen.contains("build  script  40%"), "{screen}");
    assert!(screen.contains("Quit anyway"), "{screen}");
    run.key(KeyCode::Esc, KeyModifiers::NONE);
    assert!(!run.runtime.asking());
    assert!(!run.hosted.exiting());
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(run.runtime.unit("build").state(), State::Running);
    assert!(!run.screen().contains("Quit anyway"));
    run.runtime.stop_all();
}

#[test]
fn quit_anyway_quits_and_every_unit_stops_on_the_way_out() {
    let mut run = Run::new();
    run.build_running();
    // Ctrl+C from the terminal asks once too.
    run.key(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert!(run.runtime.asking());
    run.key(KeyCode::Char('y'), KeyModifiers::NONE);
    assert!(run.hosted.exiting());
    run.hosted.save();
    assert!(!run.runtime.any_running());
    assert_eq!(run.runtime.unit("build").state(), State::Stopped);
}

#[test]
fn a_second_quit_while_it_asks_quits() {
    let mut run = Run::new();
    run.build_running();
    run.quit();
    assert!(run.runtime.asking() && !run.hosted.exiting());
    run.quit();
    assert!(run.hosted.exiting());
    run.hosted.save();
    assert!(!run.runtime.any_running());
}

#[test]
fn a_signal_stops_every_unit_without_asking() {
    let mut run = Run::new();
    run.build_running();
    run.hosted.exit();
    run.hosted.save();
    assert!(!run.runtime.asking());
    assert!(!run.runtime.any_running());
}
