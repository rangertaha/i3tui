//! `Callback<T>`, a function a parent hands its child as a prop.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::hooks::{StoreId, with_store};
use crate::tree::NodeId;
use crate::wrappers::guard;

/// A function passed down as a prop. Cheap to clone.
///
/// Two callbacks are equal only when one is a clone of the other, so a
/// fresh one given to a child renders it again. [`Cx::use_callback`] keeps
/// one callback between renders instead.
///
/// [`Cx::use_callback`]: crate::Cx::use_callback
pub struct Callback<T> {
    f: Rc<dyn Fn(T)>,
}

impl<T: 'static> Callback<T> {
    /// A callback that runs `f`.
    pub fn new(f: impl Fn(T) + 'static) -> Self {
        Self { f: Rc::new(f) }
    }

    /// A callback that does nothing. Each call makes a new one, so two
    /// are never equal.
    #[must_use]
    pub fn noop() -> Self {
        Self::new(|_| {})
    }

    /// Runs the closure with `value`.
    pub fn call(&self, value: T) {
        crate::hooks::note_change();
        (self.f)(value);
    }
}

impl<T> Clone for Callback<T> {
    fn clone(&self) -> Self {
        Self {
            f: Rc::clone(&self.f),
        }
    }
}

impl<T> PartialEq for Callback<T> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(Rc::as_ptr(&self.f), Rc::as_ptr(&other.f))
    }
}

impl<T> fmt::Debug for Callback<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Callback")
    }
}

type Closure<T> = RefCell<Rc<dyn Fn(T)>>;

/// What `use_callback` keeps in its slot: the callback it hands out and
/// the closure that callback calls.
pub(crate) struct Stable<T> {
    now: Rc<Closure<T>>,
    pub(crate) callback: Callback<T>,
}

impl<T: 'static> Stable<T> {
    /// A callback made by container `node`, which a panic in it is
    /// charged to. The caller goes on as if it returned.
    pub(crate) fn new(f: Rc<dyn Fn(T)>, store: StoreId, node: NodeId) -> Self {
        let now = Rc::new(RefCell::new(f));
        let target = Rc::clone(&now);
        let callback = Callback::new(move |value| {
            // Cloned out so the closure may be replaced while it runs.
            let f = Rc::clone(&target.borrow());
            if let Err(message) = guard(|| f(value)) {
                with_store(store, |store| store.failures.push((node, message)));
            }
        });
        Self { now, callback }
    }

    /// Makes `f` the closure calls run, handing back the old one to drop
    /// outside any store borrow.
    pub(crate) fn set(&self, f: Rc<dyn Fn(T)>) -> Rc<dyn Fn(T)> {
        self.now.replace(f)
    }
}

impl<T> Clone for Stable<T> {
    fn clone(&self) -> Self {
        Self {
            now: Rc::clone(&self.now),
            callback: self.callback.clone(),
        }
    }
}
