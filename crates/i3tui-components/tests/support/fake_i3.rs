//! A fake i3 source for the tests of the components that watch i3: a
//! `rust:` unit that says what i3's source says, answers the queries it
//! knows and keeps every command, so no test needs a real i3.
#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Provider};
use i3tui_runtime::{Plugin, PluginCx, Runtime};
use serde_json::{Value, json};

/// What the fake i3 holds: its tree and mode, what it was sent, and its
/// unit's handle once loaded, to say more.
#[derive(Clone, Default)]
pub(crate) struct I3 {
    pub(crate) tree: Arc<Mutex<Value>>,
    pub(crate) mode: Arc<Mutex<String>>,
    pub(crate) heard: Arc<Mutex<Vec<Value>>>,
    cx: Arc<Mutex<Option<PluginCx>>>,
}

struct Unit {
    i3: I3,
    first: Vec<Value>,
}

impl Plugin for Unit {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        *self.i3.cx.lock().unwrap() = Some(cx.clone());
        for line in &self.first {
            cx.emit(line);
        }
        let (cx, i3) = (cx.clone(), self.i3.clone());
        std::thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(20);
            while Instant::now() < end {
                let Some(asked) = cx.next_event(Duration::from_millis(10)) else {
                    continue;
                };
                i3.heard.lock().unwrap().push(asked.clone());
                match asked["get"].as_str() {
                    Some("tree") => {
                        let tree = i3.tree.lock().unwrap().clone();
                        cx.emit(&json!({"topic": "tree", "reply": tree}));
                    }
                    Some("binding_state") => {
                        let name = i3.mode.lock().unwrap().clone();
                        cx.emit(&json!({"topic": "binding_state", "reply": {"name": name}}));
                    }
                    _ => {}
                }
            }
        });
        Ok(())
    }
}

impl I3 {
    /// A runtime with the fake as its source `i3`, saying `first` as it
    /// loads, launched.
    pub(crate) fn launch(&self, first: Vec<Value>) -> Runtime {
        if self.mode.lock().unwrap().is_empty() {
            "default".clone_into(&mut self.mode.lock().unwrap());
        }
        let rt = Runtime::new();
        rt.add_source("i3", "rust:i3").unwrap();
        rt.plugin(
            "i3",
            Unit {
                i3: self.clone(),
                first,
            },
        );
        rt.launch();
        rt
    }

    /// Says `line`, as i3's source would.
    pub(crate) fn say(&self, line: &Value) {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            if let Some(cx) = self.cx.lock().unwrap().as_ref() {
                cx.emit(line);
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the fake i3 never loaded");
    }

    /// What it was sent, waiting up to five seconds for `n` lines that
    /// `keep` keeps.
    pub(crate) fn heard_until(&self, n: usize, keep: impl Fn(&Value) -> bool) -> Vec<Value> {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let heard: Vec<Value> = self
                .heard
                .lock()
                .unwrap()
                .iter()
                .filter(|v| keep(v))
                .cloned()
                .collect();
            if heard.len() >= n || Instant::now() > end {
                return heard;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The commands it was sent, waiting for `n` of them.
    pub(crate) fn commands(&self, n: usize) -> Vec<String> {
        self.heard_until(n, |v| v.get("command").is_some())
            .iter()
            .filter_map(|v| v["command"].as_str().map(str::to_owned))
            .collect()
    }
}

/// `root` under `rt`, themed and still, on a `width` × `height` screen.
pub(crate) fn app_on(rt: &Runtime, root: impl Into<Element>, width: u16, height: u16) -> TestApp {
    let root: Element = Provider::new(rt.clone()).child(root).into();
    let mut t = crate::support::app(root, width, height);
    t.frame();
    t
}

/// The workspaces as i3's source says them: `{"topic": "workspaces",
/// "rows": …}`, each `(name, num, output, x, focused, visible, urgent)`.
pub(crate) fn workspaces(spaces: &[(&str, i64, &str, i64, bool, bool, bool)]) -> Value {
    let rows: Vec<Value> = spaces
        .iter()
        .map(|&(name, num, output, x, focused, visible, urgent)| {
            json!({
                "key": name, "name": name, "num": num, "output": output,
                "focused": focused, "visible": visible, "urgent": urgent,
                "rect": {"x": x, "y": 0, "width": 800, "height": 600},
            })
        })
        .collect();
    json!({"topic": "workspaces", "rows": rows})
}
