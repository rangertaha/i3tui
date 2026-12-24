//! [`App::builder`]: a kernel root run in the terminal.

use std::cell::Cell;
use std::fmt;
use std::io::{self, IsTerminal as _};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use i3tui_config::{Config, ConfigProvider, Lookup};
use i3tui_kernel::{Element, Kernel, Level, Module, ModuleError, Provider, Providers, Viewport};
use i3tui_layout::Breakpoints;
use i3tui_runtime::{Plugin, Runtime, RuntimeProvider};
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
    Value(Box<Theme>),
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
    metrics_file: Option<PathBuf>,
    intent: Option<crate::Intent>,
    tutor: Option<crate::Tutor>,
    provides: Providers,
    config: Option<Lookup>,
    runtime: Runtime,
    link: Option<i3tui_link::Address>,
    name: Option<String>,
    keymap: i3tui_kernel::Keymap,
}

impl fmt::Debug for Builder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Builder")
            .field("root", &self.root.is_some())
            .field("theme", &self.theme)
            .field("breakpoints", &self.breakpoints)
            .field("modules", &self.modules.len())
            .field("instrument", &self.instrument)
            .field("metrics_file", &self.metrics_file)
            .field("intent", &self.intent.is_some())
            .field("tutor", &self.tutor.is_some())
            .field("provides", &self.provides)
            .field("config", &self.config)
            .field("runtime", &self.runtime)
            .field("link", &self.link)
            .field("name", &self.name)
            .field("keymap", &self.keymap)
            .finish()
    }
}

impl Builder {
    /// Shown by another app, the host at `at`, as one of its own
    /// components: it joins the host, takes its colours and look, and
    /// sends every event of its components to it. Without it, `--link
    /// ADDRESS` on the command line or `I3TUI_LINK` does the same. See
    /// docs/extend/link.md.
    #[must_use]
    pub fn link(mut self, at: i3tui_link::Address) -> Self {
        self.link = Some(at);
        self
    }

    /// Its name, as a host it's linked to knows it: the program's file
    /// name by default.
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Keys the app gives its components in place of their own: a
    /// table's `/` taken away so the app's search line gets it, say. The
    /// config's `[keys]` go on top, as it loads and as it reloads.
    #[must_use]
    pub fn keymap(mut self, keymap: i3tui_kernel::Keymap) -> Self {
        self.keymap = keymap;
        self
    }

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

    /// `theme` itself: a built-in one with colours of your own, say, from
    /// [`Theme::with_role_colours`].
    #[must_use]
    pub fn theme_value(mut self, theme: Theme) -> Self {
        self.theme = Some(Pick::Value(Box::new(theme)));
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

    /// Reads the app's config file and puts it in a `ConfigProvider` at
    /// the root, so components read their section with `cx.use_config`.
    /// `--config path` on the command line wins, then
    /// `~/.config/i3tui/<app>.toml`, then `<app>.toml` beside the program
    /// (or in the folders an `i3tui_config::Lookup` gives). Its
    /// `theme = "…"` is the theme unless you pick one with
    /// [`Builder::theme`]. What doesn't read is in `cx.use_config_issues`,
    /// and the app starts anyway.
    #[must_use]
    pub fn config(mut self, lookup: impl Into<Lookup>) -> Self {
        self.config = Some(lookup.into());
        self
    }

    /// The runtime the app's units live in, in place of the empty one it
    /// gets. Give your own to add units in code or keep a handle to it.
    /// Its config units come from `[services]`, `[scripts]` and
    /// `[plugins]`, and every unit stops when the app ends, however it
    /// ends.
    #[must_use]
    pub fn runtime(mut self, runtime: Runtime) -> Self {
        self.runtime = runtime;
        self
    }

    /// Registers the Rust plug-in `name` with the app's runtime. A
    /// `[plugins]` entry names it with `module = "…"`. With no entry it's
    /// a unit by that name, loaded as the app starts.
    #[must_use]
    pub fn plugin(self, name: impl Into<String>, plugin: impl Plugin) -> Self {
        self.runtime.plugin(name, plugin);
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

    /// Writes what is recorded to the file at `path` as the app runs, a
    /// JSON object a line: the spans each second, every metric now and
    /// then and as it ends. Records at `Trace` unless
    /// [`Self::instrument`] says otherwise.
    #[must_use]
    pub fn metrics_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.metrics_file = Some(path.into());
        self
    }

    /// Learns where the focus goes, component by component, and guesses
    /// where it'll go next: see [`crate::Intent`].
    #[must_use]
    pub fn intent(mut self, intent: crate::Intent) -> Self {
        self.intent = Some(intent);
        self
    }

    /// Plays `tutor`, the game teaching the app's keys, once it's started.
    #[must_use]
    pub fn tutor(mut self, tutor: crate::Tutor) -> Self {
        self.tutor = Some(tutor);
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
        let mut hosted = self.host(None)?;
        crate::run::run_turned(&mut hosted)?;
        Ok(())
    }

    /// The app ready for the loop. `None` is the terminal: its size, and
    /// the command line's flags for the config. `Some` is a size for a
    /// test, with no terminal and no flags.
    pub(crate) fn host(self, size: Option<(u16, u16)>) -> Result<Hosted, Error> {
        let root = self.root.ok_or(Error::NoRoot)?;
        let config = self.config.map(|lookup| match size {
            None => Config::load(lookup.args(std::env::args_os().skip(1))),
            Some(_) => Config::load(lookup),
        });
        let theme = match self.theme.clone() {
            None => config
                .as_ref()
                .and_then(Config::theme)
                .cloned()
                .unwrap_or_default(),
            Some(Pick::Named(name)) => Theme::named(&name).ok_or(Error::NoTheme(name))?,
            Some(Pick::File(path)) => Theme::from_file(path)?,
            Some(Pick::Value(theme)) => *theme,
        };
        if size.is_none() && (!io::stdin().is_terminal() || !io::stdout().is_terminal()) {
            return Err(RunError::NotATerminal.into());
        }
        let mut kernel = Kernel::new();
        // The app's keys, the config's on top, and again as it reloads.
        kernel.set_keymap(match &config {
            Some(config) => self.keymap.clone().with(config.keymap()),
            None => self.keymap.clone(),
        });
        let keymap = KeymapSlot::default();
        if let Some(level) = self
            .instrument
            .or_else(|| self.metrics_file.is_some().then_some(Level::Trace))
        {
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
        kernel.module(Quit::new(Rc::clone(&quit), self.runtime.clone()))?;
        let code_theme = self.theme.is_some();
        // Shown by another app: given in code, or on the command line.
        let at = match (self.link, size) {
            (Some(at), _) => Some(at),
            (None, None) => {
                i3tui_link::address_from(std::env::args().skip(1)).map_err(Error::Link)?
            }
            (None, Some(_)) => None,
        };
        let (root, focus_to) = match at {
            Some(at) => {
                let (root, focus) =
                    crate::linked::linked(root, at, self.name.unwrap_or_else(app_name));
                (root, Some(focus))
            }
            None => (root, None),
        };
        // What the components copy, for the run loop to put on the
        // clipboard, and the links they follow, for it to open.
        let clipboard = i3tui_kernel::Clipboard::new();
        let browser = i3tui_kernel::Browser::new();
        let hand_over = i3tui_kernel::HandOver::new();
        let root: Element = Provider::new(clipboard.clone())
            .child(
                Provider::new(browser.clone()).child(Provider::new(hand_over.clone()).child(root)),
            )
            .into();
        let root = i3tui_kernel::component(
            keys_out,
            KeysOut {
                slot: keymap.clone(),
                child: Rc::new(root),
            },
        );
        let root = compose(
            root,
            Gives {
                provides: self.provides,
                runtime: self.runtime.clone(),
                config,
                code_theme,
                breakpoints: self.breakpoints,
            },
            theme,
        );
        let (width, height) =
            size.unwrap_or_else(|| ratatui::crossterm::terminal::size().unwrap_or((80, 24)));
        let viewport = Viewport::new(width, height);
        let view = kernel.add_view(root, viewport);
        Hosted::new(kernel, view, viewport, quit, self.runtime)
            .focus_to(focus_to)
            .keymap(keymap, self.keymap)
            .clipboard(clipboard)
            .browser(browser)
            .hand_over(hand_over)
            .intent(self.intent)
            .tutor(self.tutor)
            .export(self.metrics_file.as_deref())
            .map_err(Error::MetricsFile)
    }
}

/// The program's file name, for a host to know it by.
fn app_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "app".to_owned())
}

/// What the app gives its root besides the theme.
struct Gives {
    provides: Providers,
    runtime: Runtime,
    config: Option<Config>,
    code_theme: bool,
    breakpoints: Option<Breakpoints>,
}

/// The keymap the config has now, put here as it changes for the run
/// loop to give the kernel.
pub(crate) type KeymapSlot = Rc<std::cell::RefCell<Option<i3tui_kernel::Keymap>>>;

#[derive(Clone)]
struct KeysOut {
    slot: KeymapSlot,
    child: Rc<Element>,
}

impl PartialEq for KeysOut {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.slot, &other.slot) && Rc::ptr_eq(&self.child, &other.child)
    }
}

/// Its child, under the config, putting the config's keymap in the slot
/// each time it changes.
fn keys_out(cx: &mut i3tui_kernel::Cx, p: &KeysOut) -> Element {
    use i3tui_config::UseConfig as _;
    if cx.use_config_setter().is_some() {
        let keymap = cx.use_context_select(|config: &Config| config.keymap().clone());
        let seen = cx.use_ref(|| keymap.clone());
        if *seen.borrow() != keymap {
            seen.borrow_mut().clone_from(&keymap);
            *p.slot.borrow_mut() = Some(keymap);
        }
    }
    (*p.child).clone()
}

/// `root` under what the app gives it, the theme outermost.
fn compose(root: Element, gives: Gives, theme: Theme) -> Element {
    let Gives {
        provides,
        runtime,
        config,
        code_theme,
        breakpoints,
    } = gives;
    // Under the config, so the runtime reads its units from it.
    let root: Element = RuntimeProvider::new(runtime)
        .child(provides.child(root))
        .into();
    let root = match config {
        // A theme picked in code wins over the file's.
        Some(config) if code_theme => ConfigProvider::new(config).keep_theme().child(root).into(),
        Some(config) => ConfigProvider::new(config).child(root).into(),
        None => root,
    };
    let root = match breakpoints {
        Some(breakpoints) => Provider::new(breakpoints).child(root).into(),
        None => root,
    };
    ThemeProvider::new(theme).child(root).into()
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
    /// `--link` or `I3TUI_LINK` isn't an address.
    Link(String),
    /// The terminal couldn't be drawn on or read from.
    Terminal,
    /// [`Builder::metrics_file`] couldn't be opened.
    MetricsFile(std::io::Error),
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
            Self::Link(why) => write!(f, "the link to its host: {why}"),
            Self::Terminal => f.write_str("the terminal failed"),
            Self::MetricsFile(why) => write!(f, "the metrics file didn't open: {why}"),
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

#[cfg(test)]
mod tests {
    use super::compose;
    use i3tui_config::{Config, UseConfig};
    use i3tui_kernel::testing::TestApp;
    use i3tui_kernel::{Cx, Element, Providers, Text, component};
    use i3tui_theme::{Theme, use_theme};

    #[derive(Clone, Default, PartialEq, serde::Deserialize)]
    #[serde(default)]
    struct Pane {
        width: u32,
    }

    // A component gets its props by reference whatever their size.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn pane(cx: &mut Cx, _: &()) -> Element {
        let pane: Pane = cx.use_config("pane");
        Text::new(format!("{} {}", use_theme(cx).name(), pane.width)).into()
    }

    #[test]
    fn the_config_is_at_the_root_and_a_theme_in_code_wins() {
        let config = || {
            Some(Config::from_toml(
                "theme = \"amber\"\n[components.pane]\nwidth = 3\n",
            ))
        };
        let root = |config, code_theme| {
            let theme = Theme::default();
            compose(
                component(pane, ()),
                super::Gives {
                    provides: Providers::new(),
                    runtime: i3tui_runtime::Runtime::new(),
                    config,
                    code_theme,
                    breakpoints: None,
                },
                theme,
            )
        };
        let mut t = TestApp::new(root(config(), false)).size(20, 1);
        t.frame();
        assert_eq!(t.screen(), "amber 3");
        let mut t = TestApp::new(root(config(), true)).size(20, 1);
        t.frame();
        assert_eq!(t.screen(), format!("{} 3", Theme::default().name()));
        let t = TestApp::new(root(None, false)).size(20, 1);
        assert_eq!(t.screen(), format!("{} 0", Theme::default().name()));
    }
}
