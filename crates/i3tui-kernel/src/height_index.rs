//! The height of every row of a scrolling container, and where each row
//! starts, in O(log n) whatever the number of rows.

use std::collections::HashMap;

/// How many places the tree has. Rows sit in a window of it that grows
/// both ways, so adding rows at the top never moves the others.
const SPACE: u64 = 1 << 40;

/// Where row 0 sits in a new index: half way, so there's as much room
/// above as below.
const MIDDLE: u64 = SPACE / 2;

/// Row heights in a Fenwick tree, so going from a row to its offset and
/// back is O(log n).
///
/// Rows start at the estimate and only rows of another height are
/// stored, so ten million rows of one line take no memory at all.
#[derive(Clone, Debug)]
pub struct HeightIndex {
    estimate: u16,
    len: u64,
    /// The place of row 0, counted from 1 as Fenwick trees are.
    base: u64,
    /// Each stored row's height, by place.
    heights: HashMap<u64, u16>,
    /// The Fenwick tree of each row's height less the estimate, by
    /// place. A place not in it holds 0.
    tree: HashMap<u64, i64>,
}

impl HeightIndex {
    /// `len` rows, each `estimate` tall until [`HeightIndex::set`] says.
    #[must_use]
    pub fn new(len: u64, estimate: u16) -> Self {
        Self {
            estimate,
            len: len.min(SPACE - MIDDLE),
            base: MIDDLE,
            heights: HashMap::new(),
            tree: HashMap::new(),
        }
    }

    /// How many rows there are.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.len
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The height rows start at.
    #[must_use]
    pub fn estimate(&self) -> u16 {
        self.estimate
    }

    /// Row `i`'s height. Past the end, 0.
    #[must_use]
    pub fn get(&self, i: u64) -> u16 {
        if i >= self.len {
            return 0;
        }
        self.heights
            .get(&(self.base + i))
            .copied()
            .unwrap_or(self.estimate)
    }

    /// Sets row `i`'s height. Past the end it does nothing.
    pub fn set(&mut self, i: u64, height: u16) {
        if i >= self.len {
            return;
        }
        let place = self.base + i;
        let old = self.get(i);
        if old == height {
            return;
        }
        if height == self.estimate {
            self.heights.remove(&place);
        } else {
            self.heights.insert(place, height);
        }
        self.add(place, i64::from(height) - i64::from(old));
    }

    /// Where row `i` starts, in rows from the top. Past the end, the total.
    #[must_use]
    pub fn offset_of(&self, i: u64) -> u64 {
        let i = i.min(self.len);
        // Places before row 0 count the estimate too, so take them off.
        self.prefix(self.base - 1 + i) - self.prefix(self.base - 1)
    }

    /// The row at `offset`, the one whose rows hold it. Past the end, the
    /// last row, and 0 with none.
    #[must_use]
    pub fn row_at(&self, offset: u64) -> u64 {
        if self.len == 0 {
            return 0;
        }
        // The last place whose prefix is at most the target is the last
        // row that starts at or before `offset`.
        let mut target = offset.saturating_add(self.prefix(self.base - 1));
        let mut place = 0u64;
        let mut step = SPACE;
        while step > 0 {
            let next = place + step;
            if next <= SPACE {
                let sum = self.node(next);
                if sum <= target {
                    place = next;
                    target -= sum;
                }
            }
            step /= 2;
        }
        let row = place.saturating_sub(self.base - 1);
        row.min(self.len - 1)
    }

    /// The height of every row together.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.offset_of(self.len)
    }

    /// Adds `n` rows of height `h` before row 0, so row `i` becomes row
    /// `i + n`. Each row not at the estimate costs O(log n).
    pub fn push_front(&mut self, n: u64, h: u16) {
        let n = n.min(self.base - 1);
        self.base -= n;
        self.len += n;
        if h != self.estimate {
            for i in 0..n {
                self.set(i, h);
            }
        }
    }

    /// Adds `n` rows of height `h` after the last. Each row not at the
    /// estimate costs O(log n).
    pub fn push_back(&mut self, n: u64, h: u16) {
        let room = SPACE - (self.base - 1) - self.len;
        let n = n.min(room);
        let from = self.len;
        self.len += n;
        if h != self.estimate {
            for i in from..from + n {
                self.set(i, h);
            }
        }
    }

    /// Drops the rows from `len` on. Each dropped row not at the estimate
    /// costs O(log n).
    pub fn truncate(&mut self, len: u64) {
        if len >= self.len {
            return;
        }
        let end = self.base + len;
        let mut cut: Vec<(u64, u16)> = self
            .heights
            .iter()
            .filter(|(place, _)| **place >= end)
            .map(|(place, height)| (*place, *height))
            .collect();
        cut.sort_unstable();
        for (place, height) in cut {
            self.heights.remove(&place);
            self.add(place, i64::from(self.estimate) - i64::from(height));
        }
        self.len = len;
    }

    /// The sum of the first `place` places' heights, the estimate for
    /// each place nothing was stored at.
    fn prefix(&self, mut place: u64) -> u64 {
        let mut delta = 0i64;
        let all = place;
        while place > 0 {
            delta += self.tree.get(&place).copied().unwrap_or(0);
            place &= place - 1;
        }
        // Heights are never negative, so neither is a sum of them.
        (u64::from(self.estimate) * all).saturating_add_signed(delta)
    }

    /// What tree node `place` sums: the heights of the `lowbit(place)`
    /// places ending at it.
    fn node(&self, place: u64) -> u64 {
        let span = place & place.wrapping_neg();
        let delta = self.tree.get(&place).copied().unwrap_or(0);
        (u64::from(self.estimate) * span).saturating_add_signed(delta)
    }

    fn add(&mut self, mut place: u64, delta: i64) {
        while place <= SPACE {
            let sum = self.tree.entry(place).or_insert(0);
            *sum += delta;
            if *sum == 0 {
                self.tree.remove(&place);
            }
            place += place & place.wrapping_neg();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HeightIndex;

    #[test]
    fn rows_at_the_estimate_need_nothing_stored() {
        let index = HeightIndex::new(10_000_000, 1);
        assert_eq!(index.total(), 10_000_000);
        assert_eq!(index.offset_of(9_999_999), 9_999_999);
        assert_eq!(index.row_at(5_000_000), 5_000_000);
        assert!(index.tree.is_empty());
    }

    #[test]
    fn rows_added_at_the_front_push_the_rest_down() {
        let mut index = HeightIndex::new(3, 2);
        index.set(0, 5);
        index.push_front(2, 1);
        assert_eq!(index.len(), 5);
        assert_eq!(index.get(2), 5);
        assert_eq!(index.offset_of(2), 2);
        assert_eq!(index.offset_of(3), 7);
        assert_eq!(index.total(), 11);
        assert_eq!(index.row_at(6), 2);
        assert_eq!(index.row_at(100), 4);
    }

    #[test]
    fn an_empty_index_has_nothing() {
        let index = HeightIndex::new(0, 1);
        assert_eq!(index.total(), 0);
        assert_eq!(index.row_at(4), 0);
        assert_eq!(index.get(0), 0);
    }
}
