//! [`ConfigProvider`]: the config in a store, for everything below it.

use std::rc::Rc;

use i3tui_kernel::{Cx, Element, Provider, Setter, StoreProvider, component};
use i3tui_theme::ThemeSwitch;
use serde::Serialize;
use toml::{Table, Value};

use crate::config::Config;
use crate::lookup::Lookup;

/// Send it on the bus to read the config file again, as `:reload` does:
/// `cx.use_bus().send(ReloadConfig)`. Every [`ConfigProvider`] that's
/// mounted reloads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReloadConfig;

/// What a [`Setter<Config>`] can do besides `set` and `update`.
pub trait ConfigSetter {
    /// Reads the file again. Only the components whose section changed
    /// render again.
    fn reload(&self);

    /// Saves `key = value` in `id`'s saved state, over the file, and
    /// writes the state file. The config file is never written. Save
    /// when a drag ends, not on every step of it.
    fn save(&self, id: &str, key: &str, value: impl Serialize);

    /// Drops what's saved for `id`, so it reads as the file writes it.
    fn forget(&self, id: &str);

    /// Keeps the issues `owner` found reading a top table, like the
    /// runtime reading `[services]`, in place of the ones it found before.
    /// Each is a full dotted key, like `services.market.args`, and why.
    fn note(&self, owner: &str, problems: Vec<(String, String)>);
}

impl ConfigSetter for Setter<Config> {
    fn reload(&self) {
        self.update(|config| *config = config.reloaded());
    }

    fn save(&self, id: &str, key: &str, value: impl Serialize) {
        // A value TOML can't hold, like a bare `None`, saves nothing.
        if let Ok(value) = Value::try_from(value) {
            self.update(|config| config.save(id, key, value));
        }
    }

    fn forget(&self, id: &str) {
        self.update(|config| config.forget(id));
    }

    fn note(&self, owner: &str, problems: Vec<(String, String)>) {
        let owner = owner.to_owned();
        self.update(move |config| config.note_keys(&owner, &problems));
    }
}

/// Section overrides from the [`Section`]s above, outermost first.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Overrides(Rc<Vec<(String, Table)>>);

impl Overrides {
    /// The overrides of `id`, outermost first.
    pub(crate) fn of(&self, id: &str) -> Vec<Table> {
        self.0
            .iter()
            .filter(|(of, _)| of == id)
            .map(|(_, table)| table.clone())
            .collect()
    }
}

/// Gives an app's [`Config`] to everything below it, in a store, so
/// components read their section with `cx.use_config`.
///
/// - `theme = "…"` in the file goes to the [`ThemeProvider`] above it,
///   when it mounts and whenever it changes.
/// - [`ReloadConfig`] on the bus, or [`ConfigSetter::reload`], reads the
///   file again.
///
/// Its children stack, each in its full area, and it adds nothing to
/// paths.
///
/// [`ThemeProvider`]: i3tui_theme::ThemeProvider
pub struct ConfigProvider {
    config: Config,
    keep_theme: bool,
    children: Vec<Element>,
}

impl ConfigProvider {
    /// A provider of `config` with no children yet.
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self {
            config,
            keep_theme: false,
            children: Vec::new(),
        }
    }

    /// A provider of the file `lookup` finds.
    #[must_use]
    pub fn load(lookup: impl Into<Lookup>) -> Self {
        Self::new(Config::load(lookup.into()))
    }

    /// Overrides the section `id` for everything below it and inherits
    /// every other section. Sections nest, the nearest winning.
    #[must_use]
    pub fn section(id: impl Into<String>) -> Section {
        Section {
            id: id.into(),
            values: Table::new(),
            children: Vec::new(),
        }
    }

    /// Leaves the theme alone, as when the app picked one in code.
    #[must_use]
    pub const fn keep_theme(mut self) -> Self {
        self.keep_theme = true;
        self
    }

    /// Adds a child.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }
}

/// Children compared by the list they're in, as elements can't be.
#[derive(Clone)]
struct Children(Rc<Vec<Element>>);

impl PartialEq for Children {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, PartialEq)]
struct RootProps {
    keep_theme: bool,
    children: Children,
}

impl From<ConfigProvider> for Element {
    fn from(provider: ConfigProvider) -> Self {
        let root = component(
            root,
            RootProps {
                keep_theme: provider.keep_theme,
                children: Children(Rc::new(provider.children)),
            },
        )
        .transparent();
        StoreProvider::new(provider.config).child(root).into()
    }
}

/// Under the store: reloads on the bus, hands the theme on, and starts
/// the section overrides empty.
fn root(cx: &mut Cx, props: &RootProps) -> Element {
    let set = cx.use_setter::<Config>();
    cx.use_subscribe(move |_: &ReloadConfig| set.reload());
    let theme = cx.use_context_select(|config: &Config| config.theme().cloned());
    let switch = cx.use_context::<ThemeSwitch>();
    let keep = props.keep_theme;
    cx.use_effect((theme, keep), move |(theme, keep)| {
        if let (Some(theme), Some(switch), false) = (theme, switch, *keep) {
            switch.set_theme(theme.clone());
        }
    });
    let provider = props
        .children
        .0
        .iter()
        .cloned()
        .fold(Provider::new(Overrides::default()), Provider::child);
    Element::from(provider).transparent()
}

/// Overrides one section for everything below it, from
/// [`ConfigProvider::section`].
pub struct Section {
    id: String,
    values: Table,
    children: Vec<Element>,
}

impl Section {
    /// Sets `key` in the section, over what the file and the sections
    /// above say.
    #[must_use]
    pub fn set(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.values.insert(key.into(), value.into());
        self
    }

    /// Sets every key of `values`, as [`Section::set`] does.
    #[must_use]
    pub fn values(mut self, values: Table) -> Self {
        self.values.extend(values);
        self
    }

    /// Adds a child.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }
}

#[derive(Clone, PartialEq)]
struct SectionProps {
    id: String,
    values: Table,
    children: Children,
}

impl From<Section> for Element {
    fn from(section: Section) -> Self {
        component(
            section_of,
            SectionProps {
                id: section.id,
                values: section.values,
                children: Children(Rc::new(section.children)),
            },
        )
        .transparent()
    }
}

/// The overrides above, with this one inside them.
fn section_of(cx: &mut Cx, props: &SectionProps) -> Element {
    let above = cx.use_context::<Overrides>().unwrap_or_default();
    let mut layers = Vec::clone(&above.0);
    layers.push((props.id.clone(), props.values.clone()));
    let provider = props
        .children
        .0
        .iter()
        .cloned()
        .fold(Provider::new(Overrides(Rc::new(layers))), Provider::child);
    Element::from(provider).transparent()
}
