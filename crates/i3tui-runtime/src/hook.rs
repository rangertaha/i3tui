//! `cx.use_runtime()`, and [`RuntimeProvider`], which puts a runtime in
//! place and fills it from the config.

use std::path::PathBuf;
use std::rc::Rc;

use i3tui_config::{Config, ConfigSetter, UseConfig};
use i3tui_kernel::{Cx, Element, Policy, Provider, Stream, component};
use toml::Table;

use crate::runtime::{Runtime, UnitRef};
use crate::unit::{Kind, Lang};

/// The runtime hook, on [`Cx`]: `use i3tui_runtime::UseRuntime;`.
pub trait UseRuntime {
    /// The runtime above, the app's own in an `App`. The container
    /// renders again whenever a unit changes, once a frame at most. With
    /// no runtime above it's an empty one, where nothing runs.
    fn use_runtime(&mut self) -> Runtime;

    /// The unit `name` of [`UseRuntime::use_runtime`], with this container
    /// registered as one of its users while it's mounted.
    fn use_unit(&mut self, name: &str) -> UnitRef;
}

impl UseRuntime for Cx {
    fn use_runtime(&mut self) -> Runtime {
        let found = self.use_context::<Runtime>();
        let runtime = self.use_memo(found.clone(), move || found.unwrap_or_default());
        let (tx, _) =
            self.use_stream::<()>(Stream::new().buffer(1).on_overflow(Policy::DropOldest));
        self.use_effect(runtime.clone(), move |runtime| {
            let id = runtime.watch(move || {
                let _ = tx.send(());
            });
            let runtime = runtime.clone();
            move || runtime.unwatch(id)
        });
        runtime
    }

    fn use_unit(&mut self, name: &str) -> UnitRef {
        let runtime = self.use_runtime();
        let user = self.path().to_owned();
        self.use_effect(
            (runtime.clone(), name.to_owned()),
            move |(runtime, name)| {
                runtime.register_user(name, &user);
                let (runtime, name) = (runtime.clone(), name.clone());
                move || runtime.unregister_user(&name, &user)
            },
        );
        runtime.unit(name)
    }
}

/// Gives a [`Runtime`] to everything below it, so they reach it with
/// `cx.use_runtime()`. Under a `ConfigProvider` it reads `[services]`,
/// `[scripts]` and `[plugins]`, starts what's set to start, notes what
/// doesn't read as config issues, and on a reload restarts only the units
/// whose entry changed. `App::builder()` puts one at the root for you.
///
/// It adds nothing to paths.
pub struct RuntimeProvider {
    runtime: Runtime,
    children: Vec<Element>,
}

impl RuntimeProvider {
    /// A provider of `runtime`.
    #[must_use]
    pub fn new(runtime: Runtime) -> Self {
        Self {
            runtime,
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

/// Children compared by the list they're in, as elements can't be.
#[derive(Clone)]
struct Children(Rc<Vec<Element>>);

impl PartialEq for Children {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, PartialEq)]
struct Props {
    children: Children,
}

impl From<RuntimeProvider> for Element {
    fn from(provider: RuntimeProvider) -> Self {
        let filler = component(
            fill,
            Props {
                children: Children(Rc::new(provider.children)),
            },
        )
        .transparent();
        Provider::new(provider.runtime).child(filler).into()
    }
}

/// The tables the runtime reads, and the folder their paths are from.
type Tables = (Option<Table>, Option<Table>, Option<Table>, PathBuf);

/// Under the provider: the config read into units, then the children.
fn fill(cx: &mut Cx, props: &Props) -> Element {
    let runtime = cx.use_context::<Runtime>().unwrap_or_default();
    let setter = cx.use_config_setter();
    let tables: Option<Tables> = if setter.is_some() {
        Some(cx.use_context_select(|config: &Config| {
            let folder = config
                .file()
                .and_then(std::path::Path::parent)
                .map(std::path::Path::to_path_buf)
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_default();
            (
                config.table("services").cloned(),
                config.table("scripts").cloned(),
                config.table("plugins").cloned(),
                folder,
            )
        }))
    } else {
        None
    };
    cx.use_effect((runtime.clone(), tables), move |(runtime, tables)| {
        if let Some((services, scripts, plugins, folder)) = tables {
            let (specs, mut problems) = crate::config::read(
                services.as_ref(),
                scripts.as_ref(),
                plugins.as_ref(),
                folder,
            );
            for (name, spec) in &specs {
                if let Kind::Plugin { lang: Lang::Rust } = spec.kind {
                    let module = spec.module.clone().unwrap_or_else(|| name.clone());
                    if !runtime.has_module(&module) {
                        let key = if spec.module.is_some() {
                            format!("plugins.{name}.module")
                        } else {
                            format!("plugins.{name}")
                        };
                        problems.push((key, format!("no plug-in module {module} is registered")));
                    }
                }
            }
            let _ = runtime.apply(&specs);
            if let Some(set) = setter {
                set.note("runtime", problems);
            }
        }
        runtime.launch();
    });
    let provider = props
        .children
        .0
        .iter()
        .cloned()
        .fold(Provider::new(()), Provider::child);
    Element::from(provider).transparent()
}
