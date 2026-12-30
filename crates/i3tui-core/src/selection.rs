//! What a cursor is on, and where a view of items begins, held by the
//! item's key rather than its place.
//!
//! A place goes stale as soon as the items change: a row sent above the
//! cursor puts it on the row before, a removal on the row after. So a
//! [`Selection`] keeps the key of the item it is on and finds it again
//! after each change, and a [`Viewport`] keeps the key of the item drawn
//! first. Both keep the last place found too: what to land on when the
//! item is gone, and what a key or a click moves from.
//!
//! Neither allocates as it is drawn: a key is cloned only when the item
//! it names changes.
//!
//! ```
//! use i3tui_core::selection::Selection;
//!
//! let mut rows = vec!["a", "b", "c"];
//! let mut on = Selection::new();
//! on.select(1, rows.len(), |at| rows.get(at));
//! rows.insert(0, "new");
//! assert_eq!(on.resolve(rows.len(), |at| rows.get(at)), Some(2), "still on b");
//! rows.retain(|row| *row != "b");
//! assert_eq!(on.resolve(rows.len(), |at| rows.get(at)), Some(2), "on c, at b's place");
//! assert_eq!(on.key(), Some(&"c"));
//! ```

/// The item a cursor is on, by its key, and the place it was last
/// found at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection<K> {
    key: Option<K>,
    at: usize,
}

impl<K> Default for Selection<K> {
    fn default() -> Self {
        Self { key: None, at: 0 }
    }
}

impl<K: Clone + PartialEq> Selection<K> {
    /// On nothing yet: the first item to come is taken.
    #[must_use]
    pub const fn new() -> Self {
        Self { key: None, at: 0 }
    }

    /// The place it was last found at.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.at
    }

    /// The key of the item it is on, once it has been on one.
    #[must_use]
    pub const fn key(&self) -> Option<&K> {
        self.key.as_ref()
    }

    /// On nothing: the next resolve takes the item at the first place.
    pub fn clear(&mut self) {
        self.key = None;
        self.at = 0;
    }

    /// On the item at `at` among `len`, held to the last. `key_at` gives
    /// the key at a place.
    pub fn select<'k>(&mut self, at: usize, len: usize, key_at: impl Fn(usize) -> Option<&'k K>)
    where
        K: 'k,
    {
        self.at = at.min(len.saturating_sub(1));
        let key = key_at(self.at);
        if key.is_some() && self.key.as_ref() != key {
            self.key = key.cloned();
        }
    }

    /// On the item of key `key`, at `at`: for a holder that already
    /// knows both.
    pub fn select_key(&mut self, key: K, at: usize) {
        self.key = Some(key);
        self.at = at;
    }

    /// Found again among `len` items, looked for one by one, where it
    /// was first (another may have its key, as two names of one command
    /// do): its place, or the place of the item now where it was when it is gone (that
    /// item's key taken). None while there are no items; its key is kept
    /// then, so it comes back to its item if the item does.
    pub fn resolve<'k>(
        &mut self,
        len: usize,
        key_at: impl Fn(usize) -> Option<&'k K>,
    ) -> Option<usize>
    where
        K: 'k,
    {
        let was = self.at;
        self.resolve_found(
            len,
            |key| {
                std::iter::once(was)
                    .chain(0..len)
                    .find(|at| *at < len && key_at(*at) == Some(key))
            },
            &key_at,
        )
    }

    /// Found again among `len` items by `find`, which gives its place
    /// when it is there; gone, on the item now at its place.
    pub fn resolve_found<'k>(
        &mut self,
        len: usize,
        find: impl FnOnce(&K) -> Option<usize>,
        key_at: impl Fn(usize) -> Option<&'k K>,
    ) -> Option<usize>
    where
        K: 'k,
    {
        let was = self.at;
        self.resolve_by(len, |key| find(key).ok_or(was), key_at)
    }

    /// Found again by `find`, which gives its place when it is there:
    /// that place, or none when it is gone, left as it was for a holder
    /// that does not land on a neighbour.
    pub fn refind(&mut self, find: impl FnOnce(&K) -> Option<usize>) -> Option<usize> {
        let at = self.key.as_ref().and_then(find)?;
        self.at = at;
        Some(at)
    }

    /// Found again among `len` items by `find`: `Ok` with its place, or
    /// `Err` with its nearest neighbour's when it is gone (a sorted
    /// list's `binary_search` answers so). Gone, it lands on that
    /// neighbour, held to the last, and takes its key.
    pub fn resolve_by<'k>(
        &mut self,
        len: usize,
        find: impl FnOnce(&K) -> Result<usize, usize>,
        key_at: impl Fn(usize) -> Option<&'k K>,
    ) -> Option<usize>
    where
        K: 'k,
    {
        if len == 0 {
            self.at = 0;
            return None;
        }
        let near = match self.key.as_ref().map(find) {
            Some(Ok(at)) if at < len => {
                self.at = at;
                return Some(at);
            }
            Some(Ok(at) | Err(at)) => at,
            None => self.at,
        };
        self.select(near, len, key_at);
        Some(self.at)
    }
}

/// Where a view of items begins: the item drawn first, by its key, so
/// items coming and going above it leave what is shown where it was.
/// It moves only as far as keeps a cursor in sight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewport<K> {
    first: Selection<K>,
}

impl<K> Default for Viewport<K> {
    fn default() -> Self {
        Self {
            first: Selection { key: None, at: 0 },
        }
    }
}

impl<K: Clone + PartialEq> Viewport<K> {
    /// From the first item.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            first: Selection::new(),
        }
    }

    /// The place of the item drawn first.
    #[must_use]
    pub const fn top(&self) -> usize {
        self.first.at
    }

    /// From the first item again.
    pub fn reset(&mut self) {
        self.first.clear();
    }

    /// From the item at `at` among `len`.
    pub fn set_top<'k>(&mut self, at: usize, len: usize, key_at: impl Fn(usize) -> Option<&'k K>)
    where
        K: 'k,
    {
        self.first.select(at, len, key_at);
    }

    /// Its first item found again after the items changed, one by one
    /// ([`Selection::resolve`]): gone, the view begins at its place.
    pub fn resolve<'k>(&mut self, len: usize, key_at: impl Fn(usize) -> Option<&'k K>)
    where
        K: 'k,
    {
        self.first.resolve(len, key_at);
    }

    /// Its first item found again by `find`, which gives its place when
    /// it is there ([`Selection::resolve_found`]).
    pub fn resolve_found<'k>(
        &mut self,
        len: usize,
        find: impl FnOnce(&K) -> Option<usize>,
        key_at: impl Fn(usize) -> Option<&'k K>,
    ) where
        K: 'k,
    {
        self.first.resolve_found(len, find, key_at);
    }

    /// Its first item found again by `find` ([`Selection::resolve_by`]).
    pub fn resolve_by<'k>(
        &mut self,
        len: usize,
        find: impl FnOnce(&K) -> Result<usize, usize>,
        key_at: impl Fn(usize) -> Option<&'k K>,
    ) where
        K: 'k,
    {
        self.first.resolve_by(len, find, key_at);
    }

    /// The place drawn first in `rows` rows of `len` items, `cursor` in
    /// sight ([`in_sight`]); with no cursor, only held to the items.
    pub fn follow<'k>(
        &mut self,
        cursor: Option<usize>,
        len: usize,
        rows: usize,
        key_at: impl Fn(usize) -> Option<&'k K>,
    ) -> usize
    where
        K: 'k,
    {
        let was = self.first.at;
        let top = match cursor {
            Some(cursor) => in_sight(was, cursor, len, rows),
            None => was.min(len.saturating_sub(rows.max(1))),
        };
        self.first.select(top, len, key_at);
        top
    }
}

/// The first place in sight of `rows` rows from `top`: the cursor in
/// them, and no blank rows below while rows above are hidden (the items
/// shrunk). The top moves only when the cursor would leave the view.
#[must_use]
pub fn in_sight(top: usize, cursor: usize, len: usize, rows: usize) -> usize {
    let rows = rows.max(1);
    let top = if cursor < top {
        cursor
    } else if cursor >= top + rows {
        cursor + 1 - rows
    } else {
        top
    };
    top.min(len.saturating_sub(rows))
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Items inserted, removed and swapped around a cursor kept in a view
    /// of ten: the cursor stays on its item or lands at its place, stays
    /// in sight, and the top stays on its item unless the cursor would
    /// leave the view. What every widget's cursor and top lean on.
    #[test]
    fn a_row_is_kept_where_another_has_its_key() {
        let rows = ["noh", "noh", "nohl"];
        let mut on = Selection::new();
        on.select(1, rows.len(), |at| rows.get(at));
        assert_eq!(on.resolve(rows.len(), |at| rows.get(at)), Some(1));
        // Gone from there: found wherever it is.
        let rows = ["noh"];
        assert_eq!(on.resolve(rows.len(), |at| rows.get(at)), Some(0));
    }

    #[test]
    fn a_selection_and_a_viewport_hold_their_items_through_random_changes() {
        const ROWS: usize = 10;
        for seed in 1..200 {
            let mut rng = Rng::new(seed);
            let mut items: Vec<u32> = (0..40).collect();
            let mut next = 100;
            let mut on = Selection::new();
            let mut view = Viewport::new();
            on.select(rng.below(40), items.len(), |at| items.get(at));
            view.follow(Some(on.index()), items.len(), ROWS, |at| items.get(at));
            for _ in 0..60 {
                let (key, place) = (on.key().copied(), on.index());
                let top = items.get(view.top()).copied();
                let moved = match rng.below(4) {
                    0 => {
                        let at = rng.below(place + 1).min(items.len());
                        items.insert(at, next);
                        next += 1;
                        false
                    }
                    1 if items.len() > 1 => {
                        let at = rng.below(place + 2).min(items.len() - 1);
                        items.remove(at);
                        false
                    }
                    2 if items.len() > 1 => {
                        let (a, b) = (rng.below(items.len()), rng.below(items.len()));
                        items.swap(a, b);
                        false
                    }
                    _ => {
                        on.select(rng.below(items.len()), items.len(), |at| items.get(at));
                        true
                    }
                };
                let Some(at) = on.resolve(items.len(), |at| items.get(at)) else {
                    continue;
                };
                view.resolve(items.len(), |at| items.get(at));
                match key.and_then(|key| items.iter().position(|item| *item == key)) {
                    _ if moved => {}
                    Some(found) => assert_eq!(at, found, "seed {seed}: left its item"),
                    None => assert_eq!(at, place.min(items.len() - 1), "seed {seed}"),
                }
                assert_eq!(
                    on.key(),
                    items.get(at),
                    "seed {seed}: its key is its item's"
                );
                let first = view.follow(Some(at), items.len(), ROWS, |at| items.get(at));
                assert!(
                    (first..first + ROWS).contains(&at),
                    "seed {seed}: out of sight"
                );
                let was = top.and_then(|top| items.iter().position(|item| *item == top));
                if let Some(was) = was
                    && (was..was + ROWS).contains(&at)
                    && was + ROWS <= items.len()
                {
                    assert_eq!(first, was, "seed {seed}: the top jumped");
                }
            }
        }
    }

    #[test]
    fn a_selection_takes_the_first_item_to_come() {
        let mut on: Selection<u32> = Selection::new();
        assert_eq!(on.resolve(0, |_| None), None);
        let items = [7, 8];
        assert_eq!(on.resolve(2, |at| items.get(at)), Some(0));
        assert_eq!(on.key(), Some(&7));
    }

    #[test]
    fn a_selection_keeps_its_key_through_an_empty_spell() {
        let mut on = Selection::new();
        let items = [1, 2, 3];
        on.select(2, items.len(), |at| items.get(at));
        assert_eq!(on.resolve(0, |_| None), None);
        let items = [0, 1, 2, 3];
        assert_eq!(on.resolve(items.len(), |at| items.get(at)), Some(3));
    }

    #[test]
    fn a_selection_gone_lands_on_the_neighbour_its_finder_names() {
        let mut on = Selection::new();
        let ids = [1_u64, 4, 6, 9];
        on.select(2, ids.len(), |at| ids.get(at));
        let ids = [1_u64, 4, 9];
        let found = on.resolve_by(ids.len(), |key| ids.binary_search(key), |at| ids.get(at));
        assert_eq!(found, Some(2));
        assert_eq!(on.key(), Some(&9));
    }

    #[test]
    fn a_viewport_keeps_its_first_item_as_items_come_above() {
        let mut rows: Vec<u32> = (0..50).collect();
        let mut view = Viewport::new();
        assert_eq!(view.follow(Some(20), rows.len(), 10, |at| rows.get(at)), 11);
        rows.splice(0..0, 100..105);
        view.resolve(rows.len(), |at| rows.get(at));
        assert_eq!(view.top(), 16, "row 11 still drawn first");
        assert_eq!(view.follow(Some(25), rows.len(), 10, |at| rows.get(at)), 16);
    }

    #[test]
    fn in_sight_moves_only_when_the_cursor_would_leave() {
        assert_eq!(in_sight(5, 7, 100, 10), 5);
        assert_eq!(in_sight(5, 3, 100, 10), 3);
        assert_eq!(in_sight(5, 20, 100, 10), 11);
        assert_eq!(in_sight(50, 52, 55, 10), 45, "no blank rows below");
    }
}
