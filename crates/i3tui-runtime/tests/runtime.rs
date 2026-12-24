//! The runtime against real programs. Tiny `sh -c` lines stand in for
//! services and scripts here, and only here: the runtime itself never
//! hands a line to a shell.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use i3tui_runtime::{
    Kind, Plugin, PluginCx, Program, Restart, Runtime, Spec, State, Step, Stream, backoff,
};

fn sh(line: &str) -> Program {
    Program::new("sh").args(["-c", line])
}

/// Waits up to five seconds for `f`, and says whether it came true.
fn until(mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    f()
}

fn texts(rt: &Runtime, name: &str) -> Vec<String> {
    rt.unit(name)
        .logs()
        .into_iter()
        .filter(|line| line.stream != Stream::System)
        .map(|line| line.text)
        .collect()
}

#[test]
fn the_state_machine_moves_only_where_it_may() {
    use State::{Failed, Running, Starting, Stopped, Stopping};
    assert_eq!(Stopped.next(Step::Start), Some(Starting));
    assert_eq!(Failed.next(Step::Start), Some(Starting));
    assert_eq!(Starting.next(Step::Up), Some(Running));
    assert_eq!(Starting.next(Step::NoStart), Some(Failed));
    assert_eq!(Running.next(Step::Stop), Some(Stopping));
    assert_eq!(Stopping.next(Step::Ended { ok: false }), Some(Stopped));
    assert_eq!(Running.next(Step::Ended { ok: false }), Some(Failed));
    assert_eq!(Running.next(Step::Ended { ok: true }), Some(Stopped));
    // What doesn't apply leaves it where it is.
    assert_eq!(Running.next(Step::Start), None);
    assert_eq!(Stopped.next(Step::Stop), None);
    assert_eq!(Stopped.next(Step::Up), None);
    assert_eq!(Stopping.next(Step::Start), None);
}

#[test]
fn backoff_doubles_from_a_quarter_second_to_half_a_minute() {
    assert_eq!(backoff(0), Duration::from_millis(250));
    assert_eq!(backoff(1), Duration::from_millis(500));
    assert_eq!(backoff(3), Duration::from_secs(2));
    assert_eq!(backoff(7), Duration::from_secs(30));
    assert_eq!(backoff(u32::MAX), Duration::from_secs(30));
}

#[test]
fn a_failing_service_restarts_with_backoff_until_stopped() {
    let rt = Runtime::new();
    rt.add("flaky", Spec::service(sh("echo up; exit 1")));
    rt.unit("flaky").start();
    assert!(until(|| rt.unit("flaky").info().unwrap().restarts >= 2));
    let info = rt.unit("flaky").info().unwrap();
    assert_eq!(info.exit_code, Some(1));
    assert!(
        info.history
            .iter()
            .any(|e| e.what == "restarted after exit 1")
    );
    // Between starts it waits longer each time: three starts take at
    // least the first two waits.
    rt.unit("flaky").stop();
    assert!(until(|| rt.unit("flaky").state() == State::Stopped));
    let restarts = rt.unit("flaky").info().unwrap().restarts;
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(rt.unit("flaky").info().unwrap().restarts, restarts);
}

#[test]
fn a_service_that_never_restarts_stays_failed() {
    let rt = Runtime::new();
    rt.add("once", Spec::service(sh("exit 2")).restart(Restart::Never));
    rt.unit("once").start();
    assert!(until(|| rt.unit("once").state() == State::Failed));
    std::thread::sleep(Duration::from_millis(400));
    let info = rt.unit("once").info().unwrap();
    assert_eq!((info.restarts, info.retrying), (0, false));
}

#[test]
fn a_script_gives_its_exit_code_output_and_progress() {
    let rt = Runtime::new();
    rt.add(
        "build",
        Spec::script(sh(
            "echo '{\"progress\": 0.4, \"message\": \"compiling\"}'; echo built; exit 3",
        )),
    );
    let id = rt.unit("build").run(&[]).unwrap();
    assert!(until(|| rt
        .unit("build")
        .run_info(id)
        .is_some_and(|r| r.done)));
    let run = rt.unit("build").run_info(id).unwrap();
    assert_eq!(run.code, Some(3));
    assert!(!run.ok());
    assert_eq!(run.progress.map(f64::from), Some(0.4));
    assert_eq!(run.message.as_deref(), Some("compiling"));
    assert!(texts(&rt, "build").contains(&"built".to_owned()));
    assert!(until(|| rt.unit("build").state() == State::Failed));

    rt.add("ok", Spec::script(sh("echo '{\"progress\": 0.5}'")));
    let id = rt.unit("ok").run(&[]).unwrap();
    assert!(until(|| rt.unit("ok").run_info(id).is_some_and(|r| r.done)));
    let run = rt.unit("ok").run_info(id).unwrap();
    assert!(run.ok());
    assert_eq!(run.progress.map(f64::from), Some(1.0));
    assert!(until(|| rt.unit("ok").state() == State::Stopped));
}

#[test]
fn an_argument_reaches_the_program_as_written() {
    let rt = Runtime::new();
    rt.add("say", Spec::script(Program::new("printf").args(["%s\\n"])));
    let hostile = [
        "a; echo pwned",
        "$(id)",
        "`id`",
        "x | cat",
        "'quoted' \"too\"",
    ];
    let id = rt.unit("say").run(&hostile).unwrap();
    assert!(until(|| rt
        .unit("say")
        .run_info(id)
        .is_some_and(|r| r.done)));
    assert_eq!(texts(&rt, "say"), hostile.map(str::to_owned));
}

#[test]
fn a_command_with_spaces_is_one_program_not_a_shell_line() {
    let rt = Runtime::new();
    rt.add("bad", Spec::script(Program::new("echo hi; true")));
    let id = rt.unit("bad").run(&[]).unwrap();
    assert!(until(|| rt
        .unit("bad")
        .run_info(id)
        .is_some_and(|r| r.done)));
    let run = rt.unit("bad").run_info(id).unwrap();
    assert!(run.exit.unwrap().starts_with("didn't start"));
    assert_eq!(texts(&rt, "bad"), Vec::<String>::new());
}

#[test]
fn the_log_keeps_its_last_lines_only() {
    let rt = Runtime::new();
    rt.add(
        "chatty",
        Spec::script(sh(
            "i=0; while [ $i -lt 500 ]; do echo line $i; i=$((i+1)); done",
        ))
        .log_lines(50),
    );
    let id = rt.unit("chatty").run(&[]).unwrap();
    assert!(until(|| rt
        .unit("chatty")
        .run_info(id)
        .is_some_and(|r| r.done)));
    assert!(until(|| texts(&rt, "chatty")
        .last()
        .is_some_and(|l| l == "line 499")));
    assert_eq!(rt.unit("chatty").log_len(), 50);
    assert!(rt.unit("chatty").dropped() >= 450);
}

#[cfg(target_os = "linux")]
#[test]
fn every_unit_stops_when_the_app_quits_even_one_that_ignores_term() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = |name: &str| dir.path().join(name);
    let rt = Runtime::new();
    let stubborn = format!(
        "trap '' TERM; echo $$ > {}; while true; do sleep 1; done",
        pid_file("stubborn").display()
    );
    rt.add("stubborn", Spec::service(sh(&stubborn)));
    let plain = format!("echo $$ > {}; exec sleep 30", pid_file("plain").display());
    rt.add("plain", Spec::service(sh(&plain)));
    let job = format!("echo $$ > {}; exec sleep 30", pid_file("job").display());
    rt.add("job", Spec::script(sh(&job)));
    rt.unit("stubborn").start();
    rt.unit("plain").start();
    let _ = rt.unit("job").run(&[]);
    let pids: Vec<String> = ["stubborn", "plain", "job"]
        .iter()
        .map(|name| {
            assert!(until(
                || std::fs::read_to_string(pid_file(name)).is_ok_and(|t| !t.trim().is_empty())
            ));
            std::fs::read_to_string(pid_file(name))
                .unwrap()
                .trim()
                .to_owned()
        })
        .collect();
    let began = Instant::now();
    rt.stop_all();
    assert!(began.elapsed() < Duration::from_secs(4));
    assert!(!rt.any_running());
    for pid in &pids {
        assert!(
            until(|| !std::path::Path::new(&format!("/proc/{pid}")).exists()),
            "process {pid} still runs"
        );
    }
    for info in rt.units() {
        assert_eq!(info.state, State::Stopped, "{}", info.name);
    }
    // Nothing starts once the app quits.
    rt.unit("plain").start();
    assert_eq!(rt.unit("plain").state(), State::Stopped);
}

#[test]
fn a_reload_restarts_only_the_units_whose_config_changed() {
    let rt = Runtime::new();
    let specs = |b_arg: &str| {
        BTreeMap::from([
            (
                "a".to_owned(),
                Spec::service(sh("exec sleep 30")).start(true),
            ),
            (
                "b".to_owned(),
                Spec::service(sh("exec sleep 30").args([b_arg])).start(true),
            ),
            ("c".to_owned(), Spec::service(sh("exec sleep 30"))),
        ])
    };
    let started = rt.apply(&specs("one"));
    assert_eq!(started, ["a", "b"]);
    assert!(until(
        || rt.unit("a").state() == State::Running && rt.unit("b").state() == State::Running
    ));
    let starts = |name: &str| {
        rt.unit(name)
            .info()
            .unwrap()
            .history
            .iter()
            .filter(|e| e.what.starts_with("started"))
            .count()
    };
    assert_eq!(rt.apply(&specs("one")), Vec::<String>::new());
    assert_eq!(rt.apply(&specs("two")), ["b"]);
    assert!(until(
        || starts("b") == 2 && rt.unit("b").state() == State::Running
    ));
    assert_eq!(starts("a"), 1);
    assert_eq!(rt.unit("c").state(), State::Stopped);
    // A unit taken out of the config stops and goes once it has.
    let mut fewer = specs("two");
    fewer.remove("a");
    let _ = rt.apply(&fewer);
    assert!(until(|| rt.unit("a").info().is_none()));
    rt.stop_all();
}

#[derive(Default)]
struct Counts {
    loads: u32,
    unloads: u32,
}

struct Counter(Arc<Mutex<Counts>>);

impl Plugin for Counter {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        self.0.lock().unwrap().loads += 1;
        cx.log("hello");
        Ok(())
    }

    fn unload(&mut self) {
        self.0.lock().unwrap().unloads += 1;
    }
}

struct Broken;

impl Plugin for Broken {
    fn load(&mut self, _: &PluginCx) -> Result<(), String> {
        panic!("boom")
    }
}

#[test]
fn a_plugin_loads_unloads_and_reloads() {
    let counts = Arc::new(Mutex::new(Counts::default()));
    let rt = Runtime::new();
    rt.plugin("counter", Counter(Arc::clone(&counts)));
    assert_eq!(
        rt.unit("counter").info().unwrap().kind,
        Kind::Plugin {
            lang: i3tui_runtime::Lang::Rust
        }
    );
    rt.launch();
    assert_eq!(rt.unit("counter").state(), State::Running);
    rt.unit("counter").reload();
    assert_eq!(rt.unit("counter").state(), State::Running);
    rt.unit("counter").stop();
    assert_eq!(rt.unit("counter").state(), State::Stopped);
    let counts = counts.lock().unwrap();
    assert_eq!((counts.loads, counts.unloads), (2, 2));
    assert_eq!(texts(&rt, "counter"), ["hello", "hello"]);

    rt.plugin("broken", Broken);
    rt.unit("broken").start();
    assert_eq!(rt.unit("broken").state(), State::Failed);
}

#[test]
fn only_work_in_flight_is_active() {
    let rt = Runtime::new();
    rt.add("idle", Spec::service(sh("exec sleep 30")));
    rt.add(
        "strict",
        Spec::service(sh("exec sleep 30")).idle_safe(false),
    );
    rt.add(
        "busy",
        Spec::service(sh(
            "echo '{\"busy\": true, \"progress\": 0.25}'; exec sleep 30",
        )),
    );
    for name in ["idle", "strict", "busy"] {
        rt.unit(name).start();
    }
    assert!(until(|| rt.active().len() == 2));
    let names: Vec<String> = rt.active().into_iter().map(|a| a.name).collect();
    assert_eq!(names, ["busy", "strict"]);
    assert_eq!(rt.active()[0].progress.map(f64::from), Some(0.25));
    {
        let work = rt.begin("report.pdf", "transfer");
        work.progress(0.5);
        let last = rt.active().pop().unwrap();
        assert_eq!(
            (last.name.as_str(), last.kind.as_str()),
            ("report.pdf", "transfer")
        );
        assert_eq!(last.progress.map(f64::from), Some(0.5));
    }
    assert_eq!(rt.active().len(), 2);
    rt.stop_all();
}

#[test]
fn quitting_asks_only_with_work_in_flight_and_a_dialog_to_ask() {
    let rt = Runtime::new();
    rt.add_asker();
    assert!(!rt.ask_quit(), "nothing active quits at once");
    let work = rt.begin("upload", "transfer");
    assert!(rt.ask_quit());
    assert!(rt.asking());
    assert!(!rt.ask_quit(), "a second quit while asking quits");
    rt.stay();
    assert!(!rt.asking() && !rt.quit_confirmed());
    assert!(rt.ask_quit());
    rt.quit_anyway();
    assert!(rt.quit_confirmed());
    drop(work);
    let lone = Runtime::new();
    let _work = lone.begin("upload", "transfer");
    assert!(!lone.ask_quit(), "with no dialog to ask it quits");
}

/// Reads the pid a program wrote to `path`, once it's there.
fn pid_in(path: &std::path::Path) -> String {
    assert!(until(
        || std::fs::read_to_string(path).is_ok_and(|t| t.trim().parse::<u32>().is_ok())
    ));
    std::fs::read_to_string(path).unwrap().trim().to_owned()
}

fn gone(pid: &str) -> bool {
    until(|| ended(pid))
}

fn ended(pid: &str) -> bool {
    // A zombie has ended too: its parent just hasn't waited yet.
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .map_or(true, |stat| stat.split_whitespace().nth(2) == Some("Z"))
}

/// Stops everything as the test ends, failed too, so no script that
/// ignores TERM is left running.
struct Stops(Runtime);

impl Drop for Stops {
    fn drop(&mut self) {
        self.0.stop_all();
    }
}

#[test]
fn a_stop_kills_what_the_program_started_even_after_the_program_ends() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("grandchild");
    // The program ends on TERM. What it started ignores TERM.
    let line = format!(
        "sh -c 'trap \"\" TERM; echo $$ > {}; while true; do sleep 1; done' & wait",
        file.display()
    );
    let rt = Runtime::new();
    rt.add("svc", Spec::service(sh(&line)));
    rt.unit("svc").start();
    let pid = pid_in(&file);
    rt.unit("svc").stop();
    assert!(until(|| rt.unit("svc").state() == State::Stopped));
    assert!(gone(&pid), "process {pid} still runs after a stop");
    rt.stop_all();
}

#[test]
fn what_a_program_leaves_behind_as_it_ends_goes_too() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("left");
    // It starts something and ends, like a program that forks.
    let line = format!(
        "sh -c 'trap \"\" TERM; echo $$ > {0}; while true; do sleep 1; done' > /dev/null 2>&1 & \
         while [ ! -s {0} ]; do sleep 0.05; done",
        file.display()
    );
    let rt = Runtime::new();
    rt.add("forks", Spec::service(sh(&line)).restart(Restart::Never));
    rt.unit("forks").start();
    let pid = pid_in(&file);
    assert!(until(|| rt.unit("forks").state() == State::Stopped));
    rt.stop_all();
    assert!(gone(&pid), "process {pid} outlived the app");
}

#[test]
fn an_offered_module_is_no_unit_until_a_source_names_it() {
    let counts = Arc::new(Mutex::new(Counts::default()));
    let rt = Runtime::new();
    rt.offer("feed", Counter(Arc::clone(&counts)));
    rt.launch();
    assert!(rt.has_module("feed"));
    assert!(rt.units().is_empty(), "an offered module made a unit");
    assert_eq!(counts.lock().unwrap().loads, 0);
    rt.add_source("feed", "rust:feed").unwrap();
    rt.unit("feed").start();
    assert!(until(|| rt.unit("feed").state() == State::Running));
    assert_eq!(counts.lock().unwrap().loads, 1);
    rt.stop_all();
}

#[test]
fn a_reload_from_plugin_to_service_unloads_it_and_starts_the_service() {
    let counts = Arc::new(Mutex::new(Counts::default()));
    let rt = Runtime::new();
    rt.plugin("feed", Counter(Arc::clone(&counts)));
    rt.launch();
    assert_eq!(rt.unit("feed").state(), State::Running);
    rt.add(
        "feed",
        Spec::service(sh("echo up; exec sleep 30")).start(true),
    );
    assert_eq!(
        counts.lock().unwrap().unloads,
        1,
        "the plug-in wasn't unloaded"
    );
    assert!(until(|| texts(&rt, "feed").contains(&"up".to_owned())));
    assert_eq!(rt.unit("feed").state(), State::Running);
    // And back: the service stops and the plug-in loads.
    rt.add("feed", Spec::plugin("feed").start(true));
    assert!(until(|| rt.unit("feed").state() == State::Running));
    assert_eq!(counts.lock().unwrap().loads, 2);
    assert!(until(|| !rt.any_running()), "the service still runs");
    rt.stop_all();
}

#[test]
fn a_reload_to_another_module_unloads_the_one_that_was_loaded() {
    let a = Arc::new(Mutex::new(Counts::default()));
    let b = Arc::new(Mutex::new(Counts::default()));
    let rt = Runtime::new();
    rt.plugin("a", Counter(Arc::clone(&a)));
    rt.plugin("b", Counter(Arc::clone(&b)));
    let one = |module: &str| BTreeMap::from([("p".to_owned(), Spec::plugin(module).start(true))]);
    let _ = rt.apply(&one("a"));
    assert_eq!(rt.unit("p").state(), State::Running);
    let _ = rt.apply(&one("b"));
    assert_eq!(rt.unit("p").state(), State::Running);
    let (a, b) = (a.lock().unwrap(), b.lock().unwrap());
    assert_eq!((a.loads, a.unloads), (1, 1), "module a");
    assert_eq!((b.loads, b.unloads), (1, 0), "module b");
}

#[test]
fn a_user_registered_twice_stays_until_both_go() {
    // One container reading two topics of a source registers twice.
    let rt = Runtime::new();
    rt.add("feed", Spec::service(sh("exec sleep 30")));
    rt.register_user("feed", "root/Ladder");
    rt.register_user("feed", "root/Ladder");
    rt.unregister_user("feed", "root/Ladder");
    assert_eq!(rt.unit("feed").info().unwrap().users, ["root/Ladder"]);
    rt.unregister_user("feed", "root/Ladder");
    assert_eq!(rt.unit("feed").info().unwrap().users, Vec::<String>::new());
}

#[test]
fn a_unit_a_reload_took_out_is_still_waited_for_as_the_app_quits() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pid");
    let line = format!(
        "trap '' TERM; echo $$ > {}; while true; do sleep 1; done",
        file.display()
    );
    let rt = Runtime::new();
    let one = BTreeMap::from([("svc".to_owned(), Spec::service(sh(&line)).start(true))]);
    let _ = rt.apply(&one);
    let pid = pid_in(&file);
    let _ = rt.apply(&BTreeMap::new());
    rt.stop_all();
    // The app ends right after: nothing may be left to end later.
    assert!(ended(&pid), "process {pid} outlived stop_all");
}

#[test]
fn a_unit_put_back_while_it_still_ends_runs_one_copy() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("count");
    // Each copy adds a line as it starts, its pid and whether the one
    // before still runs, and ignores TERM.
    let line = format!(
        "trap '' TERM; f={}; was=$(tail -n 1 $f 2>/dev/null | cut -d' ' -f1); \
         if [ -n \"$was\" ] && kill -0 $was 2>/dev/null; then how=beside; else how=alone; fi; \
         echo $$ $how >> $f; while true; do sleep 1; done",
        file.display()
    );
    let copies = || -> Vec<String> {
        std::fs::read_to_string(&file)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    };
    let rt = Runtime::new();
    let _stops = Stops(rt.clone());
    let one = BTreeMap::from([("svc".to_owned(), Spec::service(sh(&line)).start(true))]);
    let _ = rt.apply(&one);
    assert!(until(|| copies().len() == 1));
    let _ = rt.apply(&BTreeMap::new());
    let _ = rt.apply(&one);
    // The new copy waits for the old to be killed, never runs beside it.
    assert!(until(
        || copies().len() == 2 && rt.unit("svc").state() == State::Running
    ));
    let copies = copies();
    assert!(
        copies.iter().all(|copy| copy.ends_with(" alone")),
        "two copies ran at once: {copies:?}"
    );
    rt.stop_all();
}

/// A quit in the moment between a run asked for and its program started
/// missed it: the program started as the app went, and ran on.
#[test]
fn a_script_run_as_the_app_quits_does_not_outlive_it() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..40 {
        let file = dir.path().join(format!("ran-{i}"));
        let rt = Runtime::new();
        let line = format!("sleep 0.2; echo ran > {}", file.display());
        rt.add("job", Spec::script(sh(&line)));
        let id = rt.unit("job").run(&[]).unwrap();
        std::thread::sleep(Duration::from_micros(50 * (i % 8)));
        rt.stop_all();
        assert!(!rt.any_running());
        assert!(until(|| {
            rt.unit("job").run_info(id).is_none_or(|run| run.done)
        }));
    }
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
