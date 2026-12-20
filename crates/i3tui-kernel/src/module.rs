//! Modules: what adds layouts, components, context, bus handlers and
//! keymaps to a kernel. See docs/kernel/modules-and-bus.md.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use serde_json::Value;

use crate::bus::{BusCx, Message};
use crate::component::AnyComponent;
use crate::cx::Cx;
use crate::draw::Text;
use crate::element::{AnyProps, Element, ElementKind};
use crate::event::{Handled, KeyEvent};
use crate::hooks::with_store;
use crate::kernel::Kernel;
use crate::layout::{Layout, LayoutRef};

/// Something that adds to the kernel. The built-in modules use it too.
pub trait Module: 'static {
    /// Its name, unique among the modules a kernel has.
    fn name(&self) -> &'static str;

    /// Adds what it brings to `reg`.
    fn register(&self, reg: &mut Registry);
}

/// Why [`Kernel::module`] refused a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleError {
    /// A module of that name was added already.
    DuplicateModule(&'static str),
    /// A view or a shared container exists, and modules wrap each as
    /// it's added.
    ModuleAfterView(&'static str),
}

impl fmt::Display for ModuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateModule(name) => {
                write!(f, "a module named \"{name}\" is already added")
            }
            Self::ModuleAfterView(name) => {
                write!(f, "module \"{name}\" was added after the first view")
            }
        }
    }
}

impl std::error::Error for ModuleError {}

/// Makes a layout from its config.
type LayoutFactory = fn(&Value) -> Box<dyn Layout>;

/// Makes a component's element from its props.
pub(crate) type ComponentFactory = fn(Value) -> Element;

/// A module bus handler, for one message type.
pub(crate) type Subscriber = Rc<dyn Fn(&dyn Any, &mut BusCx)>;

/// A module keymap, for keys nothing focused handled.
type Fallback = Rc<dyn Fn(&KeyEvent, &mut BusCx) -> Handled>;

/// What a module registers, handed to [`Module::register`]. Extension
/// crates add `theme`, `keymap` and the like as traits on it.
#[derive(Default)]
pub struct Registry {
    layouts: Vec<(&'static str, LayoutFactory)>,
    components: Vec<(&'static str, ComponentFactory)>,
    provides: Vec<Rc<dyn AnyProps>>,
    subscribers: Vec<(TypeId, Subscriber)>,
    fallbacks: Vec<Fallback>,
    wraps: Vec<fn(Element) -> Element>,
    migrations: Vec<Migration>,
}

/// Moves a module's saved data up to version `to`.
type Migration = (&'static str, u32, fn(Value) -> Value);

impl Registry {
    /// A layout by name, made from config with `factory`. A later one of
    /// the same name replaces it.
    pub fn layout(&mut self, name: &'static str, factory: fn(&Value) -> Box<dyn Layout>) {
        self.layouts.push((name, factory));
    }

    /// A component by name, for [`registered`]. A later one of the same
    /// name replaces it.
    pub fn component(&mut self, name: &'static str, factory: fn(Value) -> Element) {
        self.components.push((name, factory));
    }

    /// Gives `value` to every container of every view, as a provider
    /// around each root. A later module's value of the same type wins.
    pub fn provide<T: Clone + PartialEq + 'static>(&mut self, value: T) {
        self.provides.push(Rc::new(value));
    }

    /// Runs `handler` on every `M` sent on the bus, before the containers
    /// that subscribe to it hear it.
    pub fn subscribe<M: 'static>(&mut self, handler: impl Fn(&M, &mut BusCx) + 'static) {
        let handler: Subscriber = Rc::new(move |message, bus| {
            if let Some(message) = message.downcast_ref::<M>() {
                handler(message, bus);
            }
        });
        self.subscribers.push((TypeId::of::<M>(), handler));
    }

    /// Runs `handler` on keys no container handled, after the keymaps of
    /// earlier modules. `Handled::Yes` stops them there.
    pub fn fallback(&mut self, handler: impl Fn(&KeyEvent, &mut BusCx) -> Handled + 'static) {
        self.fallbacks.push(Rc::new(handler));
    }

    /// Wraps every view's root in what `f` makes of it, for chrome like a
    /// status bar. If `f` gives a `Stack`, `Provider` or `Fragment` it adds
    /// nothing to paths. A component it gives shows in them. A later
    /// module's wrap goes around an earlier one's.
    pub fn wrap_root(&mut self, f: fn(Element) -> Element) {
        self.wraps.push(f);
    }

    /// Moves `module`'s data in a restored snapshot from the version before
    /// `to` up to `to`. A restore runs the ones newer than the data, by
    /// `to`, oldest first. Data starts at version 1.
    pub fn migrate(&mut self, module: &'static str, to: u32, f: fn(Value) -> Value) {
        self.migrations.push((module, to, f));
    }
}

/// What the kernel keeps of its modules.
#[derive(Default)]
pub(crate) struct Modules {
    names: Vec<&'static str>,
    layouts: HashMap<&'static str, LayoutFactory>,
    /// Each with its type and its module's name.
    pub(crate) subscribers: Vec<(TypeId, &'static str, Subscriber)>,
    wraps: Vec<fn(Element) -> Element>,
    migrations: Vec<Migration>,
}

impl Modules {
    /// The migrations registered for `module`, each with the module's
    /// name and the version it goes to.
    pub(crate) fn migrations(
        &self,
        module: &str,
    ) -> impl Iterator<Item = (&'static str, u32, fn(Value) -> Value)> {
        self.migrations
            .iter()
            .filter(move |(name, _, _)| *name == module)
            .map(|(name, to, f)| (*name, *to, *f))
    }
}

impl Kernel {
    /// Adds a module. Modules go in before the first view or spawn, in the order
    /// added, and each name only once.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the kernel takes the module, it keeps nothing of it but what it registered"
    )]
    pub fn module(&mut self, m: impl Module) -> Result<(), ModuleError> {
        let name = m.name();
        if self.modules.names.contains(&name) {
            return Err(ModuleError::DuplicateModule(name));
        }
        // A shared container is wrapped in the providers as it's spawned,
        // so a later module's values would miss it.
        if !self.views.is_empty() || self.tree.next_shared > 0 {
            return Err(ModuleError::ModuleAfterView(name));
        }
        let mut reg = Registry::default();
        m.register(&mut reg);
        for (ty, _) in &reg.subscribers {
            self.tree.heard.bus(*ty, true);
        }
        let modules = &mut self.modules;
        modules.names.push(name);
        modules.layouts.extend(reg.layouts);
        modules
            .subscribers
            .extend(reg.subscribers.into_iter().map(|(ty, s)| (ty, name, s)));
        modules.wraps.extend(reg.wraps);
        modules.migrations.extend(reg.migrations);
        with_store(self.store, |store| {
            store.components.extend(reg.components);
            store.provides.extend(reg.provides);
        });
        for fallback in reg.fallbacks {
            let store = self.store;
            self.add_fallback(name, move |key| fallback(key, &mut BusCx::new(store)));
        }
        Ok(())
    }

    /// A layout a module registered under `name`, made from `config`.
    /// `None` when no module has one by that name.
    #[must_use]
    pub fn make_layout(&self, name: &str, config: &Value) -> Option<Box<dyn Layout>> {
        self.modules
            .layouts
            .get(name)
            .map(|factory| factory(config))
    }

    /// `root` inside what modules wrap it in: their `wrap_root`s in module
    /// order, each around the one before, so the last module's is
    /// outermost. Then their providers around that, the first module's
    /// outermost.
    pub(crate) fn wrap_root(&self, mut root: Element) -> Element {
        root.attrs.user_root = true;
        for wrap in &self.modules.wraps {
            root = wrap(root);
            // A wrap that gave the root back unchanged mustn't hide it.
            if !root.attrs.user_root
                && matches!(
                    root.kind,
                    ElementKind::Container {
                        name: "Stack" | "Provider",
                        ..
                    }
                )
            {
                root.attrs.transparent = true;
            }
        }
        self.wrap_provides(root)
    }

    /// `root` inside the modules' providers, the first module's outermost.
    pub(crate) fn wrap_provides(&self, mut root: Element) -> Element {
        let provides = with_store(self.store, |store| store.provides.clone()).unwrap_or_default();
        for value in provides.iter().rev() {
            let mut wrapper = Element::new(ElementKind::Container {
                name: "Provider",
                layout: LayoutRef::stack(),
                provides: Some(Rc::clone(value)),
                children: vec![root],
            });
            wrapper.attrs.transparent = true;
            root = wrapper;
        }
        root
    }

    /// Module subscribers for `message`, in module order, each with its
    /// module's name.
    pub(crate) fn module_subscribers(&self, message: &Message) -> Vec<(&'static str, Subscriber)> {
        self.modules
            .subscribers
            .iter()
            .filter(|(ty, _, _)| *ty == message.ty)
            .map(|(_, name, handler)| (*name, Rc::clone(handler)))
            .collect()
    }
}

/// A component a module registered under `name`, given `props`. Config
/// and the command line open components this way. An unknown name shows
/// `no component "name"`.
#[must_use]
pub fn registered(name: &str, props: Value) -> Element {
    Element::new(ElementKind::Component {
        component: Rc::new(Registered { name: name.into() }),
        props: Rc::new(props),
    })
}

/// The name and props of a [`registered`] element, `None` for any other.
pub(crate) fn registered_parts(el: &Element) -> Option<(String, Value)> {
    let ElementKind::Component { component, props } = &el.kind else {
        return None;
    };
    if component.identity() != TypeId::of::<Registered>() {
        return None;
    }
    let props = props.as_any().downcast_ref::<Value>()?;
    Some((component.name().to_owned(), props.clone()))
}

/// A component opened by name, found in the registry when it renders.
/// Its path segment is that name.
struct Registered {
    name: Box<str>,
}

impl AnyComponent for Registered {
    fn identity(&self) -> TypeId {
        TypeId::of::<Self>()
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn same(&self, other: &dyn AnyComponent) -> bool {
        other.identity() == self.identity() && other.name() == self.name()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn render(&self, cx: &mut Cx, props: &dyn Any) -> Element {
        let factory =
            with_store(cx.store, |store| store.components.get(&*self.name).copied()).flatten();
        match (factory, props.downcast_ref::<Value>()) {
            (Some(factory), Some(props)) => {
                let mut el = factory(props.clone());
                // A lend on this stand-in is for the component it opens:
                // passed on, unless that one lends something itself.
                if el.attrs.lent.is_none()
                    && let Some(own) = cx.lent.iter().find(|lent| lent.by == cx.node)
                {
                    el.attrs.lent = Some(Rc::clone(&own.value));
                }
                el
            }
            _ => Text::new(format!("no component \"{}\"", self.name)).into(),
        }
    }
}
