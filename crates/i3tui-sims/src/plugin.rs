//! The market and the broker as plug-ins, for `rust:market` and
//! `rust:broker` sources.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use i3tui_runtime::{Plugin, PluginCx};

use crate::Config;
use crate::broker::Broker;
use crate::market::Market;

/// The longest a thread waits before it looks at its stop flag again.
const GLANCE: Duration = Duration::from_millis(50);

/// The real time each step is due at: the virtual milliseconds so far
/// over the speed, from when it started.
struct Pace {
    start: Instant,
    virtual_ms: f64,
    speed: f64,
    fast: bool,
}

impl Pace {
    fn new(config: &Config) -> Self {
        Self {
            start: Instant::now(),
            virtual_ms: 0.0,
            speed: config.speed(),
            fast: config.fast,
        }
    }

    /// When the step just run, `dt` milliseconds long, is over.
    #[allow(clippy::cast_precision_loss, reason = "a step is under a second")]
    fn after(&mut self, dt: i64) -> Instant {
        self.virtual_ms += dt as f64;
        if self.fast {
            return Instant::now();
        }
        self.start + Duration::from_secs_f64(self.virtual_ms / self.speed / 1000.0)
    }
}

/// A thread a plug-in runs, and the flag that stops it.
struct Running {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Running {
    fn start(f: impl FnOnce(&AtomicBool) + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("i3tui-sim".to_owned())
            .spawn(move || f(&flag))
            .unwrap_or_else(|_| std::thread::spawn(|| {}));
        Self { stop, thread }
    }

    fn end(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

/// Whether `config` says it's run all its steps.
const fn done(config: &Config, steps: u64) -> bool {
    config.steps != 0 && steps >= config.steps
}

/// The market, as a plug-in. Its lines go to every component its source
/// feeds, and it ignores what they send back.
pub struct MarketPlugin {
    config: Config,
    running: Option<Running>,
}

impl MarketPlugin {
    /// The market `config` sets up.
    #[must_use]
    pub const fn new(config: Config) -> Self {
        Self {
            config,
            running: None,
        }
    }
}

impl Plugin for MarketPlugin {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        let (cx, config) = (cx.clone(), self.config.clone());
        self.running = Some(Running::start(move |stop| {
            let mut market = Market::open(&config);
            for line in market.snapshot() {
                cx.emit(&line);
            }
            let mut pace = Pace::new(&config);
            while !stop.load(Ordering::Relaxed) && !done(&config, market.steps()) {
                let (lines, dt) = market.step();
                for line in &lines {
                    cx.emit(line);
                }
                let due = pace.after(dt);
                while !stop.load(Ordering::Relaxed) {
                    let left = due.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    std::thread::sleep(left.min(GLANCE));
                }
            }
        }));
        Ok(())
    }

    fn unload(&mut self) {
        if let Some(running) = self.running.take() {
            running.end();
        }
    }
}

/// The broker, as a plug-in. It reads orders, amends and cancels from the
/// components its source feeds, and sends them its answers.
pub struct BrokerPlugin {
    config: Config,
    running: Option<Running>,
}

impl BrokerPlugin {
    /// The broker on the market `config` sets up.
    #[must_use]
    pub const fn new(config: Config) -> Self {
        Self {
            config,
            running: None,
        }
    }
}

impl Plugin for BrokerPlugin {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        let (cx, config) = (cx.clone(), self.config.clone());
        self.running = Some(Running::start(move |stop| {
            let mut broker = Broker::new(&config);
            for line in broker.snapshot() {
                cx.emit(&line);
            }
            let mut pace = Pace::new(&config);
            while !stop.load(Ordering::Relaxed) && !done(&config, broker.market().steps()) {
                let (lines, dt) = broker.step();
                for line in &lines {
                    cx.emit(line);
                }
                let due = pace.after(dt);
                // Events that come while it waits go at the next step.
                loop {
                    let left = due.saturating_duration_since(Instant::now());
                    match cx.next_event(left.min(GLANCE)) {
                        Some(event) => broker.receive(event),
                        None if left.is_zero() => break,
                        None => {}
                    }
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                }
            }
        }));
        Ok(())
    }

    fn unload(&mut self) {
        if let Some(running) = self.running.take() {
            running.end();
        }
    }
}
