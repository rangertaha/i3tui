//! Buffers that can't grow without end. Anything fed from outside, a
//! source, a program, a log, a paste, the undo of an edit, keeps what it
//! holds in one of these, and the type says what happens at the cap.
//!
//! - [`Ring`] keeps the newest: past its cap the oldest go, and it counts
//!   them.
//! - [`Queue`] keeps the oldest: past its cap a push is refused.
//! - [`ByteBudget`] is a count of bytes you charge and refund.
//! - [`BoundedMap`] caps its entries, with an [`Evict`] policy you name.
//!
//! A [`Ring`] and a [`BoundedMap`] can cap bytes as well as items, by a
//! weight you give for each. None of them has a `Default`, so whoever
//! makes one picks its cap.
//!
//! [`crate::line`] reads lines the same way, never more than a cap held.
//!
//! ```
//! use i3tui_text::bounded::Ring;
//!
//! let mut log = Ring::new(2);
//! log.push("a");
//! log.push("b");
//! log.push("c");
//! assert_eq!(log.iter().copied().collect::<Vec<_>>(), ["b", "c"]);
//! assert_eq!(log.dropped(), 1);
//! ```

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::hash::Hash;

/// How much an item weighs, in bytes.
pub type Weigh<T> = fn(&T) -> usize;

/// A count of bytes held, never charged past what's allowed without you
/// knowing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteBudget {
    used: usize,
    most: usize,
}

/// A charge refused: it would take a [`ByteBudget`] past its cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Over {
    /// The bytes asked for.
    pub asked: usize,
    /// The bytes left.
    pub left: usize,
}

impl std::fmt::Display for Over {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} bytes asked with {} left", self.asked, self.left)
    }
}

impl std::error::Error for Over {}

impl ByteBudget {
    /// A budget of `most` bytes, none used.
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self { used: 0, most }
    }

    /// Takes `bytes`, or refuses when they'd go past the cap.
    ///
    /// # Errors
    ///
    /// [`Over`] when fewer than `bytes` are left. Nothing is taken then.
    pub fn try_charge(&mut self, bytes: usize) -> Result<(), Over> {
        if bytes > self.left() {
            return Err(Over {
                asked: bytes,
                left: self.left(),
            });
        }
        self.used += bytes;
        Ok(())
    }

    /// Takes `bytes` even past the cap. Whoever does this frees bytes
    /// until [`ByteBudget::is_over`] is false.
    pub fn charge(&mut self, bytes: usize) {
        self.used = self.used.saturating_add(bytes);
    }

    /// Gives `bytes` back. Never below none.
    pub fn refund(&mut self, bytes: usize) {
        self.used = self.used.saturating_sub(bytes);
    }

    /// Gives every byte back.
    pub fn clear(&mut self) {
        self.used = 0;
    }

    /// The bytes taken.
    #[must_use]
    pub const fn used(&self) -> usize {
        self.used
    }

    /// The bytes still free.
    #[must_use]
    pub const fn left(&self) -> usize {
        self.most.saturating_sub(self.used)
    }

    /// The cap.
    #[must_use]
    pub const fn most(&self) -> usize {
        self.most
    }

    /// Whether more is taken than the cap allows.
    #[must_use]
    pub const fn is_over(&self) -> bool {
        self.used > self.most
    }
}

/// The newest items, at most a fixed count of them and, when made
/// [`Ring::with_bytes`], at most so many bytes. A push past the cap drops
/// the oldest and counts it. The newest item always stays, even one
/// heavier than the byte cap, so the latest line is never lost.
#[derive(Debug, Clone)]
pub struct Ring<T> {
    items: VecDeque<T>,
    most: usize,
    bytes: Option<(ByteBudget, Weigh<T>)>,
    dropped: u64,
}

impl<T> Ring<T> {
    /// A ring of at most `most` items, at least one.
    #[must_use]
    pub fn new(most: usize) -> Self {
        Self {
            items: VecDeque::new(),
            most: most.max(1),
            bytes: None,
            dropped: 0,
        }
    }

    /// A ring of at most `most` items and `bytes` bytes, each item
    /// weighed by `weigh`.
    #[must_use]
    pub fn with_bytes(most: usize, bytes: usize, weigh: Weigh<T>) -> Self {
        Self {
            bytes: Some((ByteBudget::new(bytes), weigh)),
            ..Self::new(most)
        }
    }

    /// Adds `item` at the back, dropping from the front to stay in the
    /// caps. Gives how many went.
    pub fn push(&mut self, item: T) -> usize {
        if let Some((budget, weigh)) = &mut self.bytes {
            budget.charge(weigh(&item));
        }
        self.items.push_back(item);
        self.trim()
    }

    /// Adds `item` at the back as [`Ring::push`] does, and gives back
    /// what went to make room, the oldest first, for whoever has to tell
    /// someone it went.
    pub fn push_out(&mut self, item: T) -> Vec<T> {
        if let Some((budget, weigh)) = &mut self.bytes {
            budget.charge(weigh(&item));
        }
        self.items.push_back(item);
        let mut gone = Vec::new();
        while self.over() {
            gone.extend(self.pop_front());
        }
        self.dropped += gone.len() as u64;
        gone
    }

    /// Whether it's past a cap with more than the newest left.
    fn over(&self) -> bool {
        self.items.len() > self.most
            || (self.items.len() > 1 && self.bytes.as_ref().is_some_and(|(b, _)| b.is_over()))
    }

    /// Drops from the front until it's in its caps, the newest kept.
    fn trim(&mut self) -> usize {
        let mut gone = 0;
        while self.over() {
            if self.pop_front().is_some() {
                gone += 1;
            }
        }
        self.dropped += gone as u64;
        gone
    }

    /// Takes the oldest item out. Not counted as dropped.
    pub fn pop_front(&mut self) -> Option<T> {
        let item = self.items.pop_front()?;
        self.refund(&item);
        Some(item)
    }

    /// Takes the newest item out. Not counted as dropped.
    pub fn pop_back(&mut self) -> Option<T> {
        let item = self.items.pop_back()?;
        self.refund(&item);
        Some(item)
    }

    fn refund(&mut self, item: &T) {
        if let Some((budget, weigh)) = &mut self.bytes {
            budget.refund(weigh(item));
        }
    }

    /// Changes the item cap, dropping the oldest to meet it. Gives how
    /// many went.
    pub fn set_most(&mut self, most: usize) -> usize {
        self.most = most.max(1);
        self.trim()
    }

    /// Empties it. The count of dropped items stays.
    pub fn clear(&mut self) {
        self.items.clear();
        if let Some((budget, _)) = &mut self.bytes {
            budget.clear();
        }
    }

    /// Keeps only the items `keep` says yes to. Those that go aren't
    /// counted as dropped.
    pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        let weigh = self.bytes.as_ref().map(|(_, w)| *w);
        let mut freed = 0;
        self.items.retain(|item| {
            let kept = keep(item);
            if !kept {
                freed += weigh.map_or(0, |w| w(item));
            }
            kept
        });
        if let Some((budget, _)) = &mut self.bytes {
            budget.refund(freed);
        }
    }

    /// Changes every item `f` is handed, their weights taken again
    /// after, and the oldest dropped when they grew past the byte cap.
    pub fn update(&mut self, mut f: impl FnMut(&mut T)) {
        let weigh = self.bytes.as_ref().map(|(_, w)| *w);
        let mut bytes = 0;
        for item in &mut self.items {
            f(item);
            bytes += weigh.map_or(0, |w| w(item));
        }
        if let Some((budget, _)) = &mut self.bytes {
            budget.clear();
            budget.charge(bytes);
        }
        self.trim();
    }

    /// Takes every item out, the oldest first. Not counted as dropped.
    pub fn take_all(&mut self) -> Vec<T> {
        if let Some((budget, _)) = &mut self.bytes {
            budget.clear();
        }
        self.items.drain(..).collect()
    }

    /// How many items were dropped at the cap, in all.
    #[must_use]
    pub const fn dropped(&self) -> u64 {
        self.dropped
    }

    /// How many items were dropped since this was last asked, and starts
    /// counting again.
    pub fn take_dropped(&mut self) -> u64 {
        std::mem::take(&mut self.dropped)
    }

    /// The item cap.
    #[must_use]
    pub const fn most(&self) -> usize {
        self.most
    }

    /// The bytes held, none for a ring with no byte cap.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes.as_ref().map_or(0, |(b, _)| b.used())
    }

    /// How many items it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The item `at` places from the oldest.
    #[must_use]
    pub fn get(&self, at: usize) -> Option<&T> {
        self.items.get(at)
    }

    /// The oldest item.
    #[must_use]
    pub fn front(&self) -> Option<&T> {
        self.items.front()
    }

    /// The newest item.
    #[must_use]
    pub fn back(&self) -> Option<&T> {
        self.items.back()
    }

    /// The items, oldest first.
    #[must_use]
    pub fn iter(&self) -> std::collections::vec_deque::Iter<'_, T> {
        self.items.iter()
    }

    /// The newest item to change in place. Its weight is taken again
    /// after, and the oldest dropped when it grew past the byte cap.
    pub fn with_back<R>(&mut self, change: impl FnOnce(&mut T) -> R) -> Option<R> {
        let weigh = self.bytes.as_ref().map(|(_, w)| *w);
        let back = self.items.back_mut()?;
        let before = weigh.map_or(0, |w| w(back));
        let out = change(back);
        let after = weigh.map_or(0, |w| w(back));
        if let Some((budget, _)) = &mut self.bytes {
            budget.refund(before);
            budget.charge(after);
        }
        self.trim();
        Some(out)
    }
}

/// Two rings are equal when they hold equal items, in the same order,
/// with the same caps.
impl<T: PartialEq> PartialEq for Ring<T> {
    fn eq(&self, other: &Self) -> bool {
        self.most == other.most
            && self.bytes.as_ref().map(|(b, _)| b.most())
                == other.bytes.as_ref().map(|(b, _)| b.most())
            && self.items == other.items
    }
}

impl<T: Eq> Eq for Ring<T> {}

impl<T> std::ops::Index<usize> for Ring<T> {
    type Output = T;

    /// The item `at` places from the oldest.
    fn index(&self, at: usize) -> &T {
        &self.items[at]
    }
}

impl<T> IntoIterator for Ring<T> {
    type Item = T;
    type IntoIter = std::collections::vec_deque::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Ring<T> {
    type Item = &'a T;
    type IntoIter = std::collections::vec_deque::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

/// Items waiting their turn, at most a fixed count. A push past it is
/// refused and the item handed back, so the one sending knows.
#[derive(Debug, Clone)]
pub struct Queue<T> {
    items: VecDeque<T>,
    most: usize,
}

impl<T> Queue<T> {
    /// A queue of at most `most` items, at least one.
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self {
            items: VecDeque::new(),
            most: if most == 0 { 1 } else { most },
        }
    }

    /// The newest item, to change in place: two events merged, say.
    pub fn back_mut(&mut self) -> Option<&mut T> {
        self.items.back_mut()
    }

    /// Takes every item out, the oldest first.
    pub fn take_all(&mut self) -> Vec<T> {
        self.items.drain(..).collect()
    }

    /// Adds `item` at the back.
    ///
    /// # Errors
    ///
    /// The queue is full. `item` comes back.
    pub fn push(&mut self, item: T) -> Result<(), T> {
        if self.items.len() >= self.most {
            return Err(item);
        }
        self.items.push_back(item);
        Ok(())
    }

    /// Takes the oldest item out.
    pub fn pop(&mut self) -> Option<T> {
        self.items.pop_front()
    }

    /// Empties it.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// How many items wait.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether none wait.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Whether a push would be refused.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.items.len() >= self.most
    }

    /// The cap.
    #[must_use]
    pub const fn most(&self) -> usize {
        self.most
    }
}

/// What a [`BoundedMap`] does with a new key when it's full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evict {
    /// Drops the entry put in or replaced longest ago.
    Oldest,
    /// Drops the entry put in, replaced or used ([`BoundedMap::get_mut`],
    /// [`BoundedMap::touch`]) longest ago.
    LeastRecent,
    /// Refuses the new key, and keeps what it has.
    Refuse,
}

/// What [`BoundedMap::insert`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inserted<K, V> {
    /// The key is new, and there was room.
    New,
    /// The key was there: this is the value it had.
    Replaced(V),
    /// The key is new, and this entry went to make room.
    Evicted(K, V),
    /// The map is full and refuses new keys: the entry comes back.
    Refused(K, V),
}

/// A map with at most a fixed count of entries and, when made
/// [`BoundedMap::with_bytes`], at most so many bytes of values. What
/// goes at the cap is its [`Evict`] policy.
#[derive(Debug, Clone)]
pub struct BoundedMap<K, V> {
    entries: HashMap<K, (V, u64)>,
    order: BTreeMap<u64, K>,
    next: u64,
    most: usize,
    evict: Evict,
    bytes: Option<(ByteBudget, Weigh<V>)>,
    dropped: u64,
}

impl<K: Hash + Eq + Clone, V> BoundedMap<K, V> {
    /// A map of at most `most` entries, at least one, that makes room by
    /// `evict`.
    #[must_use]
    pub fn new(most: usize, evict: Evict) -> Self {
        Self {
            entries: HashMap::new(),
            order: BTreeMap::new(),
            next: 0,
            most: most.max(1),
            evict,
            bytes: None,
            dropped: 0,
        }
    }

    /// A map of at most `most` entries and `bytes` bytes of values, each
    /// weighed by `weigh`. Past the bytes it evicts by `evict` too, the
    /// newest entry always kept. A [`Evict::Refuse`] map refuses a value
    /// that doesn't fit.
    #[must_use]
    pub fn with_bytes(most: usize, evict: Evict, bytes: usize, weigh: Weigh<V>) -> Self {
        Self {
            bytes: Some((ByteBudget::new(bytes), weigh)),
            ..Self::new(most, evict)
        }
    }

    fn weight(&self, value: &V) -> usize {
        self.bytes.as_ref().map_or(0, |(_, w)| w(value))
    }

    fn stamp(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Puts `value` in at `key`.
    pub fn insert(&mut self, key: K, value: V) -> Inserted<K, V> {
        let weight = self.weight(&value);
        if self.evict == Evict::Refuse {
            let had = self.entries.get(&key).map(|(v, _)| self.weight(v));
            let full = had.is_none() && self.entries.len() >= self.most;
            let heavy = self
                .bytes
                .as_ref()
                .is_some_and(|(b, _)| weight > b.left() + had.unwrap_or(0));
            if full || heavy {
                return Inserted::Refused(key, value);
            }
        }
        let stamp = self.stamp();
        if let Some((budget, _)) = &mut self.bytes {
            budget.charge(weight);
        }
        match self.entries.entry(key.clone()) {
            Entry::Occupied(mut at) => {
                let (old, was) = std::mem::replace(at.get_mut(), (value, stamp));
                self.order.remove(&was);
                self.order.insert(stamp, key);
                let freed = self.weight(&old);
                if let Some((budget, _)) = &mut self.bytes {
                    budget.refund(freed);
                }
                self.trim(stamp);
                Inserted::Replaced(old)
            }
            Entry::Vacant(at) => {
                at.insert((value, stamp));
                self.order.insert(stamp, key);
                match self.trim(stamp).pop() {
                    Some((k, v)) => Inserted::Evicted(k, v),
                    None => Inserted::New,
                }
            }
        }
    }

    /// Drops the oldest entries until it's in its caps, never `keep`.
    fn trim(&mut self, keep: u64) -> Vec<(K, V)> {
        let mut gone = Vec::new();
        loop {
            let over = self.entries.len() > self.most
                || self.bytes.as_ref().is_some_and(|(b, _)| b.is_over());
            if !over || self.entries.len() <= 1 {
                break;
            }
            let Some((&stamp, _)) = self.order.iter().find(|(s, _)| **s != keep) else {
                break;
            };
            if let Some(key) = self.order.remove(&stamp)
                && let Some((value, _)) = self.entries.remove(&key)
            {
                let freed = self.weight(&value);
                if let Some((budget, _)) = &mut self.bytes {
                    budget.refund(freed);
                }
                gone.push((key, value));
            }
        }
        self.dropped += gone.len() as u64;
        gone
    }

    /// The value at `key`. Doesn't count as a use.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|(v, _)| v)
    }

    /// The value at `key` to change, a use for [`Evict::LeastRecent`].
    /// Its weight isn't taken again: change it through
    /// [`BoundedMap::insert`] when that can change.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.touch(key);
        self.entries.get_mut(key).map(|(v, _)| v)
    }

    /// Counts `key` as used just now, for [`Evict::LeastRecent`].
    pub fn touch(&mut self, key: &K) {
        if self.evict != Evict::LeastRecent || !self.entries.contains_key(key) {
            return;
        }
        let stamp = self.stamp();
        if let Some((_, was)) = self.entries.get_mut(key) {
            let was = std::mem::replace(was, stamp);
            if let Some(k) = self.order.remove(&was) {
                self.order.insert(stamp, k);
            }
        }
    }

    /// Takes the entry at `key` out.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let (value, stamp) = self.entries.remove(key)?;
        self.order.remove(&stamp);
        let freed = self.weight(&value);
        if let Some((budget, _)) = &mut self.bytes {
            budget.refund(freed);
        }
        Some(value)
    }

    /// Keeps only the entries `keep` says yes to.
    pub fn retain(&mut self, mut keep: impl FnMut(&K, &V) -> bool) {
        let gone: Vec<K> = self
            .order
            .values()
            .filter(|k| self.entries.get(*k).is_some_and(|(v, _)| !keep(k, v)))
            .cloned()
            .collect();
        for key in gone {
            self.remove(&key);
        }
    }

    /// Empties it. The count of evicted entries stays.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        if let Some((budget, _)) = &mut self.bytes {
            budget.clear();
        }
    }

    /// Whether `key` is in it.
    #[must_use]
    pub fn contains_key(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }

    /// How many entries it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entry cap.
    #[must_use]
    pub const fn most(&self) -> usize {
        self.most
    }

    /// The bytes of values held, none for a map with no byte cap.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes.as_ref().map_or(0, |(b, _)| b.used())
    }

    /// How many entries were evicted at the cap, in all.
    #[must_use]
    pub const fn dropped(&self) -> u64 {
        self.dropped
    }

    /// The entries, put in (or for [`Evict::LeastRecent`] used) longest
    /// ago first.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.order
            .values()
            .filter_map(|k| self.entries.get_key_value(k).map(|(k, (v, _))| (k, v)))
    }

    /// The values, in the order of [`BoundedMap::iter`].
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, v)| v)
    }
}

#[cfg(test)]
mod tests {
    use super::{BoundedMap, ByteBudget, Evict, Inserted, Queue, Ring};
    use proptest::prelude::*;

    #[allow(clippy::ptr_arg)] // a `Weigh<String>` takes `&String`
    fn len(s: &String) -> usize {
        s.len()
    }

    #[test]
    fn a_ring_keeps_the_newest_line_heavier_than_its_bytes() {
        let mut ring = Ring::with_bytes(10, 4, len);
        ring.push("ab".to_owned());
        assert_eq!(ring.push("abcdefgh".to_owned()), 1);
        assert_eq!(ring.len(), 1);
        assert_eq!(ring.bytes(), 8);
        assert_eq!(ring.dropped(), 1);
        assert_eq!(ring.take_dropped(), 1);
        assert_eq!(ring.dropped(), 0);
    }

    #[test]
    fn a_ring_takes_a_grown_back_again() {
        let mut ring = Ring::with_bytes(10, 6, len);
        ring.push("aaa".to_owned());
        ring.push("b".to_owned());
        ring.with_back(|s| s.push_str("bbbb"));
        assert_eq!(ring.iter().cloned().collect::<Vec<_>>(), ["bbbbb"]);
        assert_eq!(ring.bytes(), 5);
    }

    #[test]
    fn a_queue_refuses_past_its_cap() {
        let mut queue = Queue::new(2);
        assert_eq!(queue.push(1), Ok(()));
        assert_eq!(queue.push(2), Ok(()));
        assert_eq!(queue.push(3), Err(3));
        assert_eq!(queue.pop(), Some(1));
        assert_eq!(queue.push(3), Ok(()));
    }

    #[test]
    fn a_budget_refuses_and_refunds() {
        let mut budget = ByteBudget::new(10);
        assert!(budget.try_charge(8).is_ok());
        assert!(budget.try_charge(3).is_err());
        assert_eq!(budget.used(), 8);
        budget.refund(5);
        assert!(budget.try_charge(7).is_ok());
        budget.charge(5);
        assert!(budget.is_over());
        budget.refund(100);
        assert_eq!(budget.used(), 0);
    }

    #[test]
    fn a_map_evicts_by_its_policy() {
        let mut oldest = BoundedMap::new(2, Evict::Oldest);
        oldest.insert("a", 1);
        oldest.insert("b", 2);
        oldest.get_mut(&"a");
        assert_eq!(oldest.insert("c", 3), Inserted::Evicted("a", 1));

        let mut lru = BoundedMap::new(2, Evict::LeastRecent);
        lru.insert("a", 1);
        lru.insert("b", 2);
        lru.get_mut(&"a");
        assert_eq!(lru.insert("c", 3), Inserted::Evicted("b", 2));

        let mut refuse = BoundedMap::new(2, Evict::Refuse);
        refuse.insert("a", 1);
        refuse.insert("b", 2);
        assert_eq!(refuse.insert("c", 3), Inserted::Refused("c", 3));
        assert_eq!(refuse.insert("a", 9), Inserted::Replaced(1));
        assert_eq!(refuse.dropped(), 0);
    }

    #[derive(Debug, Clone)]
    enum Op {
        Push(String),
        PopFront,
        PopBack,
        Grow(String),
        Most(usize),
        Clear,
        Update(String),
        TakeAll,
        PushOut(String),
    }

    fn ops() -> impl Strategy<Value = Vec<Op>> {
        prop::collection::vec(
            prop_oneof![
                6 => "[a-z]{0,12}".prop_map(Op::Push),
                1 => Just(Op::PopFront),
                1 => Just(Op::PopBack),
                1 => "[a-z]{0,6}".prop_map(Op::Grow),
                1 => (1usize..8).prop_map(Op::Most),
                1 => Just(Op::Clear),
                1 => "[a-z]{0,3}".prop_map(Op::Update),
                1 => Just(Op::TakeAll),
                2 => "[a-z]{0,12}".prop_map(Op::PushOut),
            ],
            0..200,
        )
    }

    proptest! {
        /// Whatever is done to it, a ring holds at most its cap, its
        /// bytes are what its items weigh, it's over the byte cap only
        /// with one item left, and the newest pushed is the back.
        #[test]
        fn a_ring_stays_in_its_caps(ops in ops(), most in 1usize..10, bytes in 0usize..40) {
            let mut ring = Ring::with_bytes(most, bytes, len);
            let mut pushed = 0u64;
            let mut taken = 0u64;
            for op in ops {
                match op {
                    Op::Push(s) => {
                        pushed += 1;
                        ring.push(s.clone());
                        prop_assert_eq!(ring.back(), Some(&s));
                    }
                    Op::PopFront => taken += u64::from(ring.pop_front().is_some()),
                    Op::PopBack => taken += u64::from(ring.pop_back().is_some()),
                    Op::Grow(s) => { ring.with_back(|b| b.push_str(&s)); }
                    Op::Most(n) => { ring.set_most(n); }
                    Op::Clear => { taken += ring.len() as u64; ring.clear(); }
                    Op::Update(s) => {
                        let before = ring.len() as u64;
                        ring.update(|b| b.push_str(&s));
                        // Grown items push the oldest out, counted.
                        prop_assert!(ring.len() as u64 <= before);
                    }
                    Op::TakeAll => taken += ring.take_all().len() as u64,
                    Op::PushOut(s) => {
                        pushed += 1;
                        let before = ring.dropped();
                        let gone = ring.push_out(s.clone());
                        prop_assert_eq!(gone.len() as u64, ring.dropped() - before);
                        prop_assert_eq!(ring.back(), Some(&s));
                    }
                }
                prop_assert!(ring.len() <= ring.most());
                prop_assert_eq!(ring.bytes(), ring.iter().map(String::len).sum::<usize>());
                prop_assert!(ring.bytes() <= bytes || ring.len() == 1);
                prop_assert_eq!(pushed, ring.len() as u64 + ring.dropped() + taken);
            }
        }

        /// A queue never holds past its cap, and hands items back in the
        /// order they went in.
        #[test]
        fn a_queue_stays_in_its_cap(items in prop::collection::vec(any::<u8>(), 0..100), most in 1usize..20) {
            let mut queue = Queue::new(most);
            let mut kept = Vec::new();
            for item in items {
                if queue.push(item).is_ok() {
                    kept.push(item);
                }
                prop_assert!(queue.len() <= most);
            }
            let out: Vec<u8> = std::iter::from_fn(|| queue.pop()).collect();
            prop_assert_eq!(out, kept);
        }

        /// A budget's use is the charges less the refunds, never below
        /// none, and a refused charge takes nothing.
        #[test]
        fn a_budget_counts_what_it_holds(
            steps in prop::collection::vec((any::<bool>(), 0usize..50), 0..100),
            most in 0usize..200,
        ) {
            let mut budget = ByteBudget::new(most);
            let mut held = 0usize;
            for (charge, n) in steps {
                if charge {
                    if budget.try_charge(n).is_ok() {
                        held += n;
                    }
                } else {
                    budget.refund(n);
                    held = held.saturating_sub(n);
                }
                prop_assert_eq!(budget.used(), held);
                prop_assert!(!budget.is_over());
            }
        }

        /// A map holds at most its cap, in its bytes but for one entry,
        /// keeps what it was last given at a key, and a refusing map
        /// never evicts.
        #[test]
        fn a_map_stays_in_its_caps(
            steps in prop::collection::vec((0u8..12, "[a-z]{0,10}", 0u8..4), 0..200),
            most in 1usize..8,
            bytes in 0usize..40,
            policy in 0u8..3,
        ) {
            let evict = [Evict::Oldest, Evict::LeastRecent, Evict::Refuse][usize::from(policy)];
            let mut map = BoundedMap::with_bytes(most, evict, bytes, len);
            for (key, value, op) in steps {
                match op {
                    0 => { map.remove(&key); }
                    1 => { map.get_mut(&key); }
                    _ => {
                        if let Inserted::Refused(..) = map.insert(key, value.clone()) {
                            prop_assert_eq!(evict, Evict::Refuse);
                        } else {
                            prop_assert_eq!(map.get(&key), Some(&value));
                        }
                    }
                }
                prop_assert!(map.len() <= most);
                prop_assert_eq!(map.bytes(), map.values().map(String::len).sum::<usize>());
                prop_assert!(map.bytes() <= bytes || map.len() == 1);
                prop_assert_eq!(map.iter().count(), map.len());
                if evict == Evict::Refuse {
                    prop_assert_eq!(map.dropped(), 0);
                }
            }
        }
    }
}
