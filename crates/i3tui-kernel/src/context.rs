//! Context: a value given to every container below a provider, without
//! passing it through props. See docs/kernel/context.md.

use std::any::{Any, TypeId};
use std::cell::RefCell;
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

/// What picks a part out of a provided `C`.
pub(crate) type Selector<C, T> = Rc<dyn Fn(&C) -> T>;

/// A provider and the part of its value a render picked.
pub(crate) type Picked = (NodeId, Rc<dyn Picks>);

/// What a [`Cx::use_context_select`] keeps: the newest selector and
/// the part it picked last.
///
/// [`Cx::use_context_select`]: crate::Cx::use_context_select
pub(crate) struct Selected<C, T> {
    pub(crate) f: RefCell<Selector<C, T>>,
    pub(crate) last: RefCell<Option<T>>,
}

/// A selected part, checked against a provider's new value.
pub(crate) trait Picks {
    /// Whether the part picked from `value` differs from the last one.
    fn changed(&self, value: &dyn Any) -> bool;
}

impl<C: 'static, T: PartialEq + 'static> Picks for Selected<C, T> {
    fn changed(&self, value: &dyn Any) -> bool {
        let Some(value) = value.downcast_ref::<C>() else {
            return true;
        };
        // Cloned out, so the selector runs with the cell free.
        let f = Rc::clone(&self.f.borrow());
        let part = f(value);
        self.last.borrow().as_ref() != Some(&part)
    }
}

/// A container that reads part of what a provider gives.
pub(crate) struct Select {
    pub(crate) reader: NodeId,
    pub(crate) picks: Rc<dyn Picks>,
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

    /// What's lent to component `id`: the values lent from it up to the
    /// component above it, that component's own left out, nearest first.
    /// So a lend reaches the first component below it and stops there.
    pub(crate) fn lent(&self, id: NodeId) -> Vec<Provided> {
        let mut lent = Vec::new();
        let mut at = Some(id);
        while let Some(on) = at {
            let node = self.node(on);
            if on != id && matches!(node.kind, crate::tree::NodeKind::Component { .. }) {
                break;
            }
            if let Some(value) = node.lends() {
                lent.push(Provided {
                    ty: type_of(value),
                    by: on,
                    value: Rc::clone(value),
                });
            }
            at = node.parent;
        }
        lent
    }

    /// Sets what node `id` lends. A value not equal to the old one, or
    /// none where there was one, renders the components that read it.
    pub(crate) fn lend(&mut self, id: NodeId, value: Option<Rc<dyn AnyProps>>) {
        let node = self.node_mut(id);
        let same = match (node.lends(), &value) {
            (None, None) => Ok(true),
            (Some(old), Some(new)) => guard(|| old.eq_dyn(&**new)),
            _ => Ok(false),
        };
        if same == Ok(true) {
            return;
        }
        if value.is_some() || node.ctx.is_some() {
            node.ctx_mut().lends = value;
        }
        if let Err(message) = same {
            self.failures.get_mut().push((id, message));
        }
        let readers = self
            .node_mut(id)
            .ctx
            .as_mut()
            .map(|ctx| std::mem::take(&mut ctx.readers))
            .unwrap_or_default();
        // And the components it reaches: one that read nothing there yet,
        // the lend being new, never subscribed to it.
        let mut reached = readers;
        reached.extend(self.lent_to(id));
        for reader in reached {
            if self.get(reader).is_some() {
                self.mark_dirty(reader, crate::Why::Context);
            }
        }
    }

    /// The components a lend on `id` reaches: `id` if it's one, else the
    /// first component down each branch below it, as [`Tree::lent`] walks.
    fn lent_to(&self, id: NodeId) -> Vec<NodeId> {
        let mut reached = Vec::new();
        let mut stack = vec![id];
        while let Some(on) = stack.pop() {
            let Some(node) = self.get(on) else {
                continue;
            };
            if matches!(node.kind, crate::tree::NodeKind::Component { .. }) {
                reached.push(on);
            } else {
                stack.extend(node.children.iter().copied());
            }
        }
        reached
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
        // Layouts that read it are laid out again.
        self.note_layout_reads();
        let arrangers = self
            .node(id)
            .ctx
            .as_ref()
            .map(|ctx| ctx.arrangers.clone())
            .unwrap_or_default();
        for reader in arrangers {
            if self.get(reader).is_some() {
                self.touch(reader);
            }
        }
        let node = self.node_mut(id);
        // They read it again as they render, and say so again then.
        let (readers, selects) = node
            .ctx
            .as_mut()
            .map(|ctx| {
                (
                    std::mem::take(&mut ctx.readers),
                    std::mem::take(&mut ctx.selects),
                )
            })
            .unwrap_or_default();
        for reader in readers {
            self.mark_dirty(reader, crate::Why::Context);
        }
        let Some(value) = self
            .node(id)
            .provides()
            .cloned()
            .filter(|_| !selects.is_empty())
        else {
            return;
        };
        // Those that read only part render when their part changed. A
        // selector that panics counts as changed, and its render shows it.
        let mut kept = Vec::new();
        for select in selects {
            let changed = guard(|| select.picks.changed((*value).as_any())).unwrap_or(true);
            if changed {
                self.mark_dirty(select.reader, crate::Why::Context);
            } else {
                kept.push(select);
            }
        }
        if let Some(ctx) = self.node_mut(id).ctx.as_mut() {
            ctx.selects.extend(kept);
        }
    }

    /// Records the providers node `id` read in its last render, so it
    /// renders again when one of them changes, and not for the others.
    /// Parts it picked with `use_context_select` are kept apart, so a
    /// change elsewhere in the value doesn't render it.
    pub(crate) fn set_reads(&mut self, id: NodeId, mut reads: Vec<NodeId>, selects: Vec<Picked>) {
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
        if reads.is_empty() && selects.is_empty() && node.ctx.is_none() {
            return;
        }
        // The parts it picked last time are picked again below.
        let old_reads = node
            .ctx
            .as_ref()
            .map(|ctx| ctx.reads.clone())
            .unwrap_or_default();
        for provider in old_reads {
            self.forget_select(provider, id);
        }
        for (provider, picks) in selects {
            if !reads.contains(&provider) {
                reads.push(provider);
            }
            if let Some(node) = self.get_mut(provider) {
                node.ctx_mut().selects.push(Select { reader: id, picks });
            }
        }
        let node = self.node_mut(id);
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
            ctx.selects.retain(|select| select.reader != reader);
        }
    }

    /// Takes the parts `reader` picked off `provider`.
    fn forget_select(&mut self, provider: NodeId, reader: NodeId) {
        if let Some(ctx) = self.get_mut(provider).and_then(|node| node.ctx.as_mut()) {
            ctx.selects.retain(|select| select.reader != reader);
        }
    }
}
