//! Giving a theme to a subtree of containers, through the kernel's
//! context.

use std::rc::Rc;

use i3tui_kernel::{Cx, Element, Provider, Registry, Setter, StoreProvider, component};

use crate::theme::Theme;

/// The theme the nearest provider above gives, `i3tui` if none does. The
/// container renders again when it changes.
pub fn use_theme(cx: &mut Cx) -> Theme {
    cx.use_context::<Theme>().unwrap_or_default()
}

/// Changes the theme of a [`ThemeProvider`]'s subtree at run time. Read it
/// with `cx.use_context::<ThemeSwitch>()`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeSwitch(Setter<Theme>);

impl ThemeSwitch {
    /// Switches to the built-in theme named `name`. A name that's no
    /// built-in theme changes nothing.
    pub fn set(&self, name: &str) {
        if let Some(theme) = Theme::named(name) {
            self.0.set(theme);
        }
    }

    /// Switches to `theme`.
    pub fn set_theme(&self, theme: Theme) {
        self.0.set(theme);
    }
}

/// Gives a theme, and a [`ThemeSwitch`] to change it, to everything below
/// it. It's a store of the theme, so `cx.use_store::<Theme>()` changes it
/// too. The theme switched to wins over the one given, until the one
/// given changes. Its children stack, each in its full area, and it adds
/// nothing to paths.
pub struct ThemeProvider {
    theme: Theme,
    children: Vec<Element>,
}

impl ThemeProvider {
    /// A provider of `theme` with no children yet.
    #[must_use]
    pub const fn new(theme: Theme) -> Self {
        Self {
            theme,
            children: Vec::new(),
        }
    }

    /// Adds a child.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }
}

/// The children, under the store.
#[derive(Clone)]
struct Children(Rc<Vec<Element>>);

impl PartialEq for Children {
    // Elements can't be compared, so the same children are the same list.
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Gives the store's setter as a [`ThemeSwitch`].
fn switch(cx: &mut Cx, children: &Children) -> Element {
    let set = cx.use_setter::<Theme>();
    let provider = children
        .0
        .iter()
        .cloned()
        .fold(Provider::new(ThemeSwitch(set)), Provider::child);
    Element::from(provider).transparent()
}

impl From<ThemeProvider> for Element {
    fn from(provider: ThemeProvider) -> Self {
        let switch = component(switch, Children(Rc::new(provider.children))).transparent();
        StoreProvider::new(provider.theme).child(switch).into()
    }
}

/// Adds `reg.theme(theme)` to a module's registry.
pub trait RegistryTheme {
    /// Gives `theme` to every container of every view.
    fn theme(&mut self, theme: Theme);
}

impl RegistryTheme for Registry {
    fn theme(&mut self, theme: Theme) {
        self.provide(theme);
    }
}
