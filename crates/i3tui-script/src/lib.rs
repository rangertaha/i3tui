//! Rune scripts for i3tui. A script draws a pane with the `ui` module and
//! answers its clicks and keys:
//!
//! ```rune
//! pub fn render(w, h) {
//!     ui::rows([
//!         ui::text("Deploy").tone("bold"),
//!         ui::gauge(72).label("disk").unit("%").warn(80),
//!         ui::buttons(["Run", "Stop"]).id("deploy"),
//!     ])
//! }
//!
//! pub fn click(id, what) {
//!     // "deploy", "Run"
//! }
//! ```
//!
//! What `render` gives is a [`Node`], a plain Rust value made by native
//! calls: nothing is written out as text and read back. [`element`]
//! turns it into i3tui components; [`Script`] compiles a source and calls
//! its functions, each within an instruction budget, so a script that
//! loops for ever stops instead of holding the screen. [`ScriptPane`] is
//! the two together: a component that draws a script and gives it its
//! clicks and keys.
//!
//! An app adds functions of its own with [`Script::with_modules`], made
//! with the Rune re-exported here as [`rune`], so it and i3tui always
//! use the same one.

mod draw;
mod node;
mod pane;

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

pub use draw::{Hit, Picked, element};
use i3tui_kernel::{KeyCode, KeyEvent, Mods};
pub use node::{Node, module};
pub use pane::ScriptPane;
/// The Rune scripts are written in, with i3tui's patches.
pub use rune;
use rune::runtime::budget;
use rune::runtime::{Function, GuardedArgs, Object};
use rune::termcolor::Buffer;
use rune::{Context, Diagnostics, Module, Source, Sources, Unit, Value, Vm};

/// The instructions one call of a script may take: plenty for drawing a
/// pane, and a script that loops for ever stops in well under a second.
pub const BUDGET: usize = 2_000_000;

/// A script compiled, ready to be called. It draws a pane one of two
/// ways: `main()` gives a pane, `#{ render, click, key, every }`, whose
/// closures share the state `main` set up; or it has top-level `render`,
/// `click` and `key` functions, for a pane that keeps nothing.
pub struct Script {
    /// Kept for what its functions call back into.
    _vm: Vm,
    render: Option<Function>,
    click: Option<Function>,
    key: Option<Function>,
    every: Option<Duration>,
}

impl Script {
    /// `source` compiled with the `ui` module. `name` is what its errors
    /// say it's called.
    ///
    /// # Errors
    ///
    /// What's wrong with it, as Rune says it, with line and column.
    pub fn new(name: &str, source: &str) -> Result<Self, String> {
        Self::with_modules(name, source, Vec::new())
    }

    /// `source` compiled with the `ui` module and `modules` of the app's
    /// own.
    ///
    /// # Errors
    ///
    /// What's wrong with it, as Rune says it, with line and column, or a
    /// module Rune refused.
    pub fn with_modules(name: &str, source: &str, modules: Vec<Module>) -> Result<Self, String> {
        let mut context = Context::with_default_modules().map_err(|e| e.to_string())?;
        context
            .install(module().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        for module in modules {
            context.install(module).map_err(|e| e.to_string())?;
        }
        let runtime = Arc::new(context.runtime().map_err(|e| e.to_string())?);
        let mut sources = Sources::new();
        sources
            .insert(Source::new(name, source).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let mut diagnostics = Diagnostics::new();
        let unit: Result<Unit, _> = rune::prepare(&mut sources)
            .with_context(&context)
            .with_diagnostics(&mut diagnostics)
            .build();
        let Ok(unit) = unit else {
            let mut out = Buffer::no_color();
            let _ = diagnostics.emit(&mut out, &sources);
            return Err(String::from_utf8_lossy(out.as_slice()).trim().to_owned());
        };
        let mut vm = Vm::new(runtime, Arc::new(unit));
        let top = |vm: &Vm, name: &str| vm.lookup_function([name]).ok();
        let Some(main) = top(&vm, "main") else {
            return Ok(Self {
                render: top(&vm, "render"),
                click: top(&vm, "click"),
                key: top(&vm, "key"),
                every: None,
                _vm: vm,
            });
        };
        drop(main);
        let pane = budget::with(BUDGET, || vm.call(["main"], ()))
            .call()
            .map_err(|e| format!("main: {e}"))?;
        let Ok(pane) = rune::from_value::<Object>(pane) else {
            return Err("main gave no pane: #{ render, click, key, every }".to_owned());
        };
        let function = |name: &str| -> Result<Option<Function>, String> {
            pane.get_value::<_, Function>(name)
                .into_result()
                .map_err(|e| format!("the pane's {name}: {e}"))
        };
        let every = pane
            .get_value::<_, i64>("every")
            .into_result()
            .map_err(|e| format!("the pane's every: {e}"))?
            .and_then(|ms| u64::try_from(ms).ok())
            .filter(|ms| *ms > 0)
            .map(Duration::from_millis);
        Ok(Self {
            render: function("render")?,
            click: function("click")?,
            key: function("key")?,
            every,
            _vm: vm,
        })
    }

    /// Whether it takes keys: it has a `key`.
    #[must_use]
    pub const fn takes_keys(&self) -> bool {
        self.key.is_some()
    }

    /// How often its pane asks to be drawn again, by itself: its `every`,
    /// in milliseconds.
    #[must_use]
    pub const fn every(&self) -> Option<Duration> {
        self.every
    }

    /// Calls `f`, called `name` in what it says when it fails, within
    /// [`BUDGET`].
    fn call(f: &Function, name: &str, args: impl GuardedArgs) -> Result<Value, String> {
        budget::with(BUDGET, || f.call::<Value>(args))
            .call()
            .into_result()
            .map_err(|e| format!("{name}: {e}"))
    }

    /// What its `render(w, h)` draws in `w` × `h` cells: a [`Node`], or
    /// text drawn as it is.
    ///
    /// # Errors
    ///
    /// When it has no `render`, it fails, or what it gives is neither.
    pub fn render(&mut self, w: u16, h: u16) -> Result<Node, String> {
        let Some(render) = &self.render else {
            return Err("the script has no render".to_owned());
        };
        node_of(&Self::call(render, "render", (i64::from(w), i64::from(h)))?)
    }

    /// Gives its `click(id, what)` a click: `what` a button's label or a
    /// list line's number. Nothing when it has no `click`.
    ///
    /// # Errors
    ///
    /// When its `click` fails.
    pub fn click(&mut self, hit: &Hit) -> Result<(), String> {
        let Some(click) = &self.click else {
            return Ok(());
        };
        let id = hit.id.clone();
        match &hit.picked {
            Picked::Label(label) => Self::call(click, "click", (id, label.clone())),
            Picked::Line(line) => {
                let line = i64::try_from(*line).unwrap_or(i64::MAX);
                Self::call(click, "click", (id, line))
            }
        }
        .map(drop)
    }

    /// Gives its `key(chord)` a key, as `Ctrl+s`, `Enter` or `j` say.
    /// False when it has no `key`, or its `key` gave `false`: the key is
    /// then for the app.
    ///
    /// # Errors
    ///
    /// When its `key` fails.
    pub fn key(&mut self, key: &KeyEvent) -> Result<bool, String> {
        let Some(f) = &self.key else {
            return Ok(false);
        };
        let taken = Self::call(f, "key", (chord(key),))?;
        Ok(taken.as_bool().unwrap_or(true))
    }
}

/// What a script's `render` gave as a [`Node`]: a node as it is, text
/// as lines of text.
fn node_of(value: &Value) -> Result<Node, String> {
    if let Ok(text) = value.borrow_string_ref() {
        return Ok(Node::text(&text));
    }
    node::borrowed(value).map_err(|e| format!("render gave no text nor ui part: {e}"))
}

/// A key as a script is given it: `Ctrl+`, `Alt+`, `Shift+` and `Super+`
/// before the key, a letter as itself, others by name (`Enter`, `F5`).
#[must_use]
pub fn chord(key: &KeyEvent) -> String {
    let mut out = String::new();
    for (mods, name) in [
        (Mods::SUPER, "Super+"),
        (Mods::CTRL, "Ctrl+"),
        (Mods::ALT, "Alt+"),
        (Mods::SHIFT, "Shift+"),
    ] {
        let shifted_letter = mods == Mods::SHIFT && matches!(key.code, KeyCode::Char(_));
        if key.mods.contains(mods) && !shifted_letter {
            out.push_str(name);
        }
    }
    match key.code {
        KeyCode::Char(' ') => out.push_str("Space"),
        KeyCode::Char(c) => out.push(c),
        KeyCode::F(n) => {
            let _ = write!(out, "F{n}");
        }
        code => {
            let _ = write!(out, "{code:?}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use i3tui_kernel::{KeyCode, KeyEvent, Mods};

    use super::{Script, chord};

    fn key(code: KeyCode, mods: Mods) -> KeyEvent {
        KeyEvent {
            code,
            mods,
            repeat: 1,
        }
    }

    #[test]
    fn chords_read_as_a_binding_does() {
        assert_eq!(chord(&key(KeyCode::Char('j'), Mods::NONE)), "j");
        assert_eq!(chord(&key(KeyCode::Char('J'), Mods::SHIFT)), "J");
        assert_eq!(chord(&key(KeyCode::Char('s'), Mods::CTRL)), "Ctrl+s");
        assert_eq!(chord(&key(KeyCode::Enter, Mods::ALT)), "Alt+Enter");
        assert_eq!(chord(&key(KeyCode::F(5), Mods::NONE)), "F5");
        assert_eq!(chord(&key(KeyCode::Char(' '), Mods::NONE)), "Space");
    }

    #[test]
    fn a_script_that_does_not_compile_says_where() {
        let Err(why) = Script::new("bad.rn", "pub fn render(w, h) { ui::text( }") else {
            panic!("compiled");
        };
        assert!(why.contains("bad.rn"), "{why}");
    }

    #[test]
    fn a_script_that_loops_for_ever_stops_within_its_budget() {
        let Ok(mut script) = Script::new("loop.rn", "pub fn render(w, h) { loop {} }") else {
            panic!("compiles");
        };
        assert!(script.render(10, 10).is_err());
    }

    #[test]
    fn render_may_give_text() {
        let Ok(mut script) = Script::new("t.rn", r"pub fn render(w, h) { `${w}x${h}` }") else {
            panic!("compiles");
        };
        assert_eq!(script.render(4, 2), Ok(super::Node::text("4x2")));
    }
}
