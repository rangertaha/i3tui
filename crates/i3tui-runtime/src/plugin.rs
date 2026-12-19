//! Plug-ins: code in the app itself that the runtime loads, unloads and
//! reloads like any other unit.

use std::time::Duration;

use serde_json::Value;

use crate::runtime::Runtime;
use crate::unit::Stream;

/// A Rust module the app registers with [`Runtime::plugin`], loaded as a
/// unit. A `[plugins]` entry with `lang = "rust"` names it by `module`.
///
/// `load` runs on the thread that asked, the app's own, so keep it quick
/// and start a thread for long work.
pub trait Plugin: Send + 'static {
    /// Loads it. An error leaves the unit failed, with the error in its
    /// log.
    fn load(&mut self, cx: &PluginCx) -> Result<(), String>;

    /// Unloads it. A reload is an unload then a load.
    fn unload(&mut self) {}
}

/// What a plug-in gets as it loads: a way to write to its log, say when
/// it's busy, and, as a `rust:` source, send lines to the components it
/// feeds and read the events they send back. It's cheap to clone and can
/// go to another thread.
#[derive(Clone)]
pub struct PluginCx {
    pub(crate) runtime: Runtime,
    pub(crate) name: String,
}

impl PluginCx {
    /// The unit's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Writes `line` to its log.
    pub fn log(&self, line: impl Into<String>) {
        self.runtime.log(&self.name, Stream::Out, line.into());
    }

    /// Says it's doing work that quitting would cut short, with how far
    /// along it is when it knows. `busy(false, None)` when it's done.
    pub fn busy(&self, busy: bool, progress: Option<f64>) {
        self.runtime.set_busy(&self.name, busy, progress);
    }

    /// Sends `line` to every component its source feeds, as one JSON
    /// line. It never waits: each component's inbox is bounded, and drops
    /// its oldest lines when it falls behind.
    pub fn emit(&self, line: &Value) {
        self.runtime.wire(&self.name).line(&line.to_string());
    }

    /// The next event a component sent down to its source, waiting up to
    /// `wait`. `None` when none came, or once it's unloaded. A line that
    /// isn't JSON is skipped.
    #[must_use]
    pub fn next_event(&self, wait: Duration) -> Option<Value> {
        let line = self.runtime.wire(&self.name).next_within(wait)?;
        serde_json::from_str(&line).ok()
    }
}
