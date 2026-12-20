//! `cx.use_runtime()`, and [`RuntimeProvider`], which puts a runtime in
//! place and fills it from the config.

use std::collections::BTreeMap;
use std::future::poll_fn;
use std::pin::Pin;
use std::rc::Rc;

use futures_core::Stream as _;
use i3tui_config::{ConfigSetter, UseConfig};
use i3tui_kernel::{Cx, Element, Policy, Provider, Stream, component};
use serde_json::Value;

use crate::runtime::{Runtime, UnitRef};
use crate::source::{INBOX_LINES, unit_of};
use crate::unit::{Kind, Lang, Spec};

/// The runtime hook, on [`Cx`]: `use i3tui_runtime::UseRuntime;`.
pub trait UseRuntime {
    /// The runtime above, the app's own in an `App`. The container
    /// renders again whenever a unit changes, once a frame at most. With
    /// no runtime above it's an empty one, where nothing runs.
    fn use_runtime(&mut self) -> Runtime;

    /// The unit `name` of [`UseRuntime::use_runtime`], with this container
    /// registered as one of its users while it's mounted.
    fn use_unit(&mut self, name: &str) -> UnitRef;

    /// The lines of the source `name` that came since the last render,
    /// read as JSON, oldest first. `name` is a unit's, with `/topic`
    /// after it if you like. The lines are read on a thread of their own,
    /// and arriving renders this container once a frame. It's registered
    /// as a user of the unit while it's mounted. An empty name reads
    /// nothing.
    fn use_lines(&mut self, name: &str) -> Vec<Value>;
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

    fn use_lines(&mut self, name: &str) -> Vec<Value> {
        let found = self.use_context::<Runtime>();
        let runtime = self.use_memo(found.clone(), move || found.unwrap_or_default());
        let (tx, batch) = self.use_stream::<Value>(
            Stream::new()
                .buffer(INBOX_LINES)
                .on_overflow(Policy::DropOldest),
        );
        let user = self.path().to_owned();
        let deps = (runtime, name.to_owned());
        self.use_effect(deps.clone(), move |(runtime, name)| {
            let unit = unit_of(name).to_owned();
            if !unit.is_empty() {
                runtime.register_user(&unit, &user);
            }
            let runtime = runtime.clone();
            move || runtime.unregister_user(&unit, &user)
        });
        let _ = self.use_task(deps, move |(runtime, name)| {
            let lines = (!name.is_empty()).then(|| runtime.source(name).subscribe());
            async move {
                let Some(mut lines) = lines else {
                    return;
                };
                while let Some(item) = poll_fn(|cx| Pin::new(&mut lines).poll_next(cx)).await {
                    if let Some(Ok(line)) = lines.read(item)
                        && tx.send(line).is_err()
                    {
                        break;
                    }
                }
            }
        });
        batch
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
    /// As many as the code gives.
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

/// The units the config sets up, and what didn't read.
type Read = (BTreeMap<String, Spec>, Vec<(String, String)>);

/// Under the provider: the config read into units, then the children.
fn fill(cx: &mut Cx, props: &Props) -> Element {
    let runtime = cx.use_context::<Runtime>().unwrap_or_default();
    let setter = cx.use_config_setter();
    // Read in the select, so a change elsewhere in the config, like a
    // pane's size saved, reads the same and touches no unit.
    let read: Option<Read> = if setter.is_some() {
        Some(cx.use_context_select(crate::config::read))
    } else {
        None
    };
    cx.use_effect((runtime.clone(), read), move |(runtime, read)| {
        if let Some((specs, problems)) = read {
            let mut problems = problems.clone();
            for (name, spec) in specs {
                if let Kind::Plugin { lang: Lang::Rust } = spec.kind {
                    let module = spec.module.clone().unwrap_or_else(|| name.clone());
                    if !runtime.has_module(&module) {
                        let key = if spec.address.is_some() {
                            format!("sources.{name}")
                        } else if spec.module.is_some() {
                            format!("plugins.{name}.module")
                        } else {
                            format!("plugins.{name}")
                        };
                        problems.push((key, format!("no plug-in module {module} is registered")));
                    }
                }
            }
            let _ = runtime.apply(specs);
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
