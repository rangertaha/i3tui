//! splitmix64, the one random number source every version draws from.

/// splitmix64, as `docs/extend/simulators.md` writes it out. Every sum
/// and product wraps at 2^64, so it's the same in every language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// A generator seeded with `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// The next 64 random bits.
    pub const fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// `next() mod n`, from 0 to `n - 1`. An `n` of 0 counts as 1.
    pub const fn below(&mut self, n: u64) -> u64 {
        let n = if n == 0 { 1 } else { n };
        self.next_u64() % n
    }

    /// From `lo` to `hi`, both of them. A `hi` under `lo` gives `lo`.
    pub fn between(&mut self, lo: i64, hi: i64) -> i64 {
        let span = u64::try_from(hi.saturating_sub(lo)).unwrap_or(0) + 1;
        let drawn = i64::try_from(self.below(span)).unwrap_or(0);
        lo + drawn
    }

    /// True `per_mille` times in a thousand.
    pub const fn chance(&mut self, per_mille: u64) -> bool {
        self.below(1000) < per_mille
    }
}
