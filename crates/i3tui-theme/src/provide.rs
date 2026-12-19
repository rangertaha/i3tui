//! Giving a theme to a subtree of containers, through the kernel's
//! context.

use std::rc::Rc;

use i3tui_kernel::{Callback, Cx, Element, Provider, Registry, component};

use crate::theme::Theme;

/// The theme the nearest provider above gives, `i3tui` if none does. The
/// container renders again when it changes.
pub fn use_theme(cx: &mut Cx) -> Theme {
    cx.use_context::<Theme>().unwrap_or_default()
}

/// Changes the theme of a [`ThemeProvider`]'s subtree at run time. Read it
/// with `cx.use_context::<ThemeSwitch>()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeSwitch(Callback<Theme>);

impl ThemeSwitch {
    /// Switches to the built-in theme named `name`. A name that's no
    /// built-in theme changes nothing.
    pub fn set(&self, name: &str) {
        if let Some(theme) = Theme::named(name) {
            self.0.call(theme);
        }
    }

    /// Switches to `theme`.
    pub fn set_theme(&self, theme: Theme) {
        self.0.call(theme);
    }
}

/// Gives a theme, and a [`ThemeSwitch`] to change it, to everything below
/// it. Its children stack, each in its full area. For a theme that never
/// changes, a plain [`Provider`] of a [`Theme`] does the same.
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

/// What the provider's container is given.
#[derive(Clone)]
struct Props {
    theme: Theme,
    children: Rc<Vec<Element>>,
}

impl PartialEq for Props {
    // Elements can't be compared, so the same children are the same list.
    fn eq(&self, other: &Self) -> bool {
        self.theme == other.theme && Rc::ptr_eq(&self.children, &other.children)
    }
}

/// The theme switched to wins over the one given, until the one given
/// changes.
fn themed(cx: &mut Cx, props: &Props) -> Element {
    let picked = cx.use_state(|| None::<(Theme, Theme)>);
    let given = props.theme.clone();
    let switch = cx.use_callback(move |theme: Theme| picked.set(Some((given.clone(), theme))));
    let theme = match picked.get() {
        Some((given, theme)) if given == props.theme => theme,
        _ => props.theme.clone(),
    };
    let inner = props
        .children
        .iter()
        .cloned()
        .fold(Provider::new(theme), Provider::child);
    Provider::new(ThemeSwitch(switch)).child(inner).into()
}

impl From<ThemeProvider> for Element {
    fn from(provider: ThemeProvider) -> Self {
        component(
            themed,
            Props {
                theme: provider.theme,
                children: Rc::new(provider.children),
            },
        )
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
