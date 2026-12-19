//! A setting that can change at each breakpoint, smallest first.

use crate::Breakpoint;

/// A value from `Xs` up, with overrides that hold from their breakpoint
/// up until a larger one overrides them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ByBreakpoint<T> {
    base: T,
    over: [Option<T>; 6],
}

impl<T: Copy> ByBreakpoint<T> {
    pub(crate) fn new(base: T) -> Self {
        Self {
            base,
            over: [None; 6],
        }
    }

    pub(crate) fn set(&mut self, bp: Breakpoint, value: T) {
        if bp == Breakpoint::Xs {
            self.base = value;
        }
        self.over[bp.index()] = Some(value);
    }

    pub(crate) fn at(&self, bp: Breakpoint) -> T {
        self.over[..=bp.index()]
            .iter()
            .rev()
            .find_map(|value| *value)
            .unwrap_or(self.base)
    }
}
