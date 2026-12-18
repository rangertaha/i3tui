//! Context: a value given to every container below a provider, without
//! passing it through props. See docs/kernel/context.md.

use std::any::TypeId;
use std::rc::Rc;

use crate::element::{AnyProps, Element, ElementKind};
use crate::layout::LayoutRef;
use crate::tree::{NodeId, Tree};
use crate::wrappers::guard;

/// Gives `value` to everything below it, read with [`Cx::use_context`].
/// Its children stack, each in its full area.
///
/// [`Cx::use_context`]: crate::Cx::use_context
pub struct Provider<T> {
    value: T,
    children: Vec<Element>,
}

impl<T: Clone + PartialEq + 'static> Provider<T> {
    /// A provider of `value` with no children yet.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self {
            value,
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

impl<T: Clone + PartialEq + 'static> From<Provider<T>> for Element {
    fn from(provider: Provider<T>) -> Self {
        Self::new(ElementKind::Container {
            name: "Provider",
            layout: LayoutRef::stack(),
            provides: Some(Rc::new(provider.value)),
            children: provider.children,
        })
    }
}

/// A provided value as a render sees it: its type, the node that gives it
/// and the value.
pub(crate) struct Provided {
    pub(crate) ty: TypeId,
    pub(crate) by: NodeId,
    pub(crate) value: Rc<dyn AnyProps>,
}

/// The value type of what a provider gives, to tell two providers apart.
pub(crate) fn type_of(value: &Rc<dyn AnyProps>) -> TypeId {
    (**value).as_any().type_id()
}

/// Reads `T` from what's provided to a render, nearest first. Gives the
/// value and the node that provides it.
pub(crate) fn find<T: Clone + 'static>(provided: &[Provided]) -> Option<(NodeId, T)> {
    let found = provided.iter().find(|p| p.ty == TypeId::of::<T>())?;
    let value = (*found.value).as_any().downcast_ref::<T>()?;
    Some((found.by, value.clone()))
}

impl Tree {
    /// What's provided to node `id`: each provider from it up to the
    /// root, nearest first. A type given twice is found at the nearest.
    pub(crate) fn provided(&self, id: NodeId) -> Vec<Provided> {
        let mut provided = Vec::new();
        let mut at = Some(id);
        while let Some(id) = at {
            let node = self.node(id);
            if let Some(value) = node.provides() {
                provided.push(Provided {
                    ty: type_of(value),
                    by: id,
                    value: Rc::clone(value),
                });
            }
            at = node.parent;
        }
        provided
    }

    /// Sets what node `id` provides. A value not equal to the old one
    /// queues every container that read the old one to render.
    pub(crate) fn provide(&mut self, id: NodeId, value: Rc<dyn AnyProps>) {
        let node = self.node_mut(id);
        // A `==` that panics counts as changed, and the provider shows it.
        let same = node.provides().map(|old| guard(|| old.eq_dyn(&*value)));
        if same == Some(Ok(true)) {
            return;
        }
        node.ctx_mut().provides = Some(value);
        if let Some(Err(message)) = same {
            self.failures.get_mut().push((id, message));
        }
        let node = self.node_mut(id);
        // They read it again as they render, and say so again then.
        let readers = node
            .ctx
            .as_mut()
            .map(|ctx| std::mem::take(&mut ctx.readers))
            .unwrap_or_default();
        for reader in readers {
            self.mark_dirty(reader, crate::Why::Context);
        }
    }

    /// Records the providers node `id` read in its last render, so it
    /// renders again when one of them changes, and not for the others.
    pub(crate) fn set_reads(&mut self, id: NodeId, reads: Vec<NodeId>) {
        for provider in &reads {
            if let Some(node) = self.get_mut(*provider) {
                let readers = &mut node.ctx_mut().readers;
                if !readers.contains(&id) {
                    readers.push(id);
                }
            }
        }
        let node = self.node_mut(id);
        // Most components read nothing, and get no context for it.
        if reads.is_empty() && node.ctx.is_none() {
            return;
        }
        let old = std::mem::replace(&mut node.ctx_mut().reads, reads);
        for provider in old {
            let still = self
                .node(id)
                .ctx
                .as_ref()
                .is_some_and(|ctx| ctx.reads.contains(&provider));
            if !still {
                self.forget_reader(provider, id);
            }
        }
    }

    /// Takes `reader` off the readers of `provider`, if it's still there.
    pub(crate) fn forget_reader(&mut self, provider: NodeId, reader: NodeId) {
        if let Some(ctx) = self.get_mut(provider).and_then(|node| node.ctx.as_mut()) {
            ctx.readers.retain(|id| *id != reader);
        }
    }
}
