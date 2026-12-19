//! What a cursor is on, and where a view of items begins, held by the
//! item's key rather than its place: the core's model, which the chrome's
//! lists hold their cursors by too.

pub use i3tui_tiles::selection::{Selection, Viewport, in_sight};

/// A xorshift for the crate's property tests: the same cases every run,
/// and no crate for it.
#[cfg(test)]
pub(crate) struct Rng(u64);

#[cfg(test)]
impl Rng {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// A number below `n` (none for nought).
    pub(crate) fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        if n == 0 {
            return 0;
        }
        usize::try_from(self.0 % n as u64).unwrap_or(0)
    }
}
