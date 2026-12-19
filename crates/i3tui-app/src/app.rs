//! [`App::builder`]: a kernel root run in the terminal.

use std::cell::Cell;
use std::fmt;
use std::io::{self, IsTerminal as _};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use i3tui_kernel::{Element, Kernel, Level, Module, ModuleError, Provider, Providers, Viewport};
use i3tui_layout::Breakpoints;
use i3tui_theme::{Theme, ThemeError, ThemeProvider};

use crate::hosted::{Hosted, Quit};
use crate::run::RunError;

/// A kernel app run in the terminal. Start with [`App::builder`].
#[derive(Debug, Clone, Copy)]
pub struct App;

impl App {
    /// An app with nothing in it yet: give it a [`Builder::root`], then
    /// [`Builder::run`] it.
    #[must_use]
    pub fn builder() -> Builder {
        Builder::default()
    }
}

/// Which theme the root gets.
#[derive(Debug, Clone)]
enum Pick {
    Named(String),
    File(PathBuf),
}

/// A module, added to the kernel when the app runs.
type AddModule = Box<dyn FnOnce(&mut Kernel) -> Result<(), ModuleError>>;

/// What [`App::builder`] gives: what to run, and how.
#[derive(Default)]
pub struct Builder {
    root: Option<Element>,
    theme: Option<Pick>,
    breakpoints: Option<Breakpoints>,
    modules: Vec<AddModule>,
    instrument: Option<Level>,
    provides: Providers,
}

impl fmt::Debug for Builder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Builder")
            .field("root", &self.root.is_some())
            .field("theme", &self.theme)
            .field("breakpoints", &self.breakpoints)
            .field("modules", &self.modules.len())
            .field("instrument", &self.instrument)
            .field("provides", &self.provides)
            .finish()
    }
}

impl Builder {
    /// What the app shows: one view, the whole terminal.
    #[must_use]
    pub fn root(mut self, root: impl Into<Element>) -> Self {
        self.root = Some(root.into());
        self
    }

    /// The built-in theme named `name` (`i3tui_theme::THEMES`), `i3tui`
    /// if you don't pick one. Components switch it at run time with the
    /// `ThemeSwitch` it comes with.
    #[must_use]
    pub fn theme(mut self, name: impl Into<String>) -> Self {
        self.theme = Some(Pick::Named(name.into()));
        self
    }

    /// The theme in the TOML file at `path`, read as the app starts. A
    /// leading `~/` is your home folder.
    #[must_use]
    pub fn theme_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.theme = Some(Pick::File(path.into()));
        self
    }

    /// The widths each breakpoint starts at, for everything that reads
    /// them.
    #[must_use]
    pub const fn breakpoints(mut self, breakpoints: Breakpoints) -> Self {
        self.breakpoints = Some(breakpoints);
        self
    }

    /// Gives `value` to everything in the app, as a store any container
    /// can change with `cx.use_store`. The first one given is outermost.
    #[must_use]
    pub fn provide<T: Clone + PartialEq + 'static>(mut self, value: T) -> Self {
        self.provides = self.provides.with(value);
        self
    }

    /// Adds a module. Modules load in the order you add them, before the
    /// root mounts.
    #[must_use]
    pub fn module(mut self, module: impl Module) -> Self {
        self.modules
            .push(Box::new(move |kernel: &mut Kernel| kernel.module(module)));
        self
    }

    /// Records every container at `level`. `I3TUI_INSTRUMENT` wins over it,
    /// so you can turn it up without a rebuild.
    #[must_use]
    pub const fn instrument(mut self, level: Level) -> Self {
        self.instrument = Some(level);
        self
    }

    /// Runs the app until `q` or `Ctrl+C` that nothing focused takes, or a
    /// signal to end. The terminal is put back however it ends, a panic
    /// included.
    ///
    /// # Errors
    ///
    /// There's no root, the theme can't be had, a module is refused,
    /// standard input or output isn't a terminal, or the terminal fails.
    pub fn run(self) -> Result<(), Error> {
        let root = self.root.ok_or(Error::NoRoot)?;
        let theme = match self.theme {
            None => Theme::default(),
            Some(Pick::Named(name)) => Theme::named(&name).ok_or(Error::NoTheme(name))?,
            Some(Pick::File(path)) => Theme::from_file(path)?,
        };
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(RunError::NotATerminal.into());
        }
        let mut kernel = Kernel::new();
        if let Some(level) = self.instrument {
            kernel.instrument(level);
        }
        kernel.instrument_from_env();
        let started = Instant::now();
        kernel.set_clock(Arc::new(move || started.elapsed()));
        for add in self.modules {
            add(&mut kernel)?;
        }
        // Last, so every other module's keymap gets a key first.
        let quit = Rc::new(Cell::new(false));
        kernel.module(Quit(Rc::clone(&quit)))?;
        let root = self.provides.child(root);
        let root = match self.breakpoints {
            Some(breakpoints) => Provider::new(breakpoints).child(root).into(),
            None => root,
        };
        let root = ThemeProvider::new(theme).child(root);
        let (width, height) = ratatui::crossterm::terminal::size().unwrap_or((80, 24));
        let viewport = Viewport::new(width, height);
        let view = kernel.add_view(root.into(), viewport);
        let mut hosted = Hosted::new(kernel, view, viewport, quit);
        crate::run::run_turned(&mut hosted)?;
        Ok(())
    }
}

/// Why an [`App`] didn't run, or stopped.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// [`Builder::run`] with no [`Builder::root`].
    NoRoot,
    /// [`Builder::theme`] names no built-in theme.
    NoTheme(String),
    /// [`Builder::theme_file`] didn't load.
    Theme(ThemeError),
    /// The kernel refused a module.
    Module(ModuleError),
    /// Standard input or output isn't a terminal.
    NotATerminal,
    /// The terminal couldn't be drawn on or read from.
    Terminal,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRoot => f.write_str("the app has no root"),
            Self::NoTheme(name) => write!(
                f,
                "no built-in theme {name}: {}",
                i3tui_theme::THEMES.join(", ")
            ),
            Self::Theme(why) => write!(f, "the theme file didn't load: {why}"),
            Self::Module(why) => why.fmt(f),
            Self::NotATerminal => f.write_str("standard input or output isn't a terminal"),
            Self::Terminal => f.write_str("the terminal failed"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Theme(why) => Some(why),
            Self::Module(why) => Some(why),
            _ => None,
        }
    }
}

impl From<RunError> for Error {
    fn from(why: RunError) -> Self {
        match why {
            RunError::NotATerminal => Self::NotATerminal,
            RunError::Terminal => Self::Terminal,
        }
    }
}

impl From<ThemeError> for Error {
    fn from(why: ThemeError) -> Self {
        Self::Theme(why)
    }
}

impl From<ModuleError> for Error {
    fn from(why: ModuleError) -> Self {
        Self::Module(why)
    }
}
