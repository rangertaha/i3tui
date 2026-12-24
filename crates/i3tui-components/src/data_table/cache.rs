//! The pages of rows a data table holds: which it needs for the rows in
//! view and a little past them, which are on their way, and which go
//! when it holds too many. No threads here: the table asks it what to
//! fetch, fetches, and hands it what came back.

use std::collections::BTreeMap;

use serde_json::Value;

use super::source::{Page, Query};

/// One page's state.
#[derive(Clone, Debug, PartialEq)]
enum Slot {
    Loading,
    Loaded(Vec<Value>),
    /// Rows the source has since changed: shown as they were, not
    /// dimmed, until the page comes again. `true` once asked for.
    Old(Vec<Value>, bool),
    Failed(String),
}

/// What row `i` is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Row<'a> {
    /// Here.
    Loaded(&'a Value),
    /// The row there in the order asked for before, shown until the new
    /// order's first page is in.
    Stale(&'a Value),
    /// On its way, or not asked for yet.
    Loading,
    /// Its page failed, with why.
    Failed(&'a str),
    /// Past the last row.
    Past,
}

/// Why a run of rows can't be had whole now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Gap {
    /// It's longer than the pages held can be: the most rows it can be.
    TooMany(usize),
    /// A page of it failed, with why.
    Failed(String),
    /// This many of its rows aren't here.
    Missing(usize),
}

/// The pages held for one query.
#[derive(Clone, Debug)]
pub(crate) struct Cache {
    /// Rows a page holds.
    page: usize,
    /// The most pages held: those farthest from the view go first.
    keep: usize,
    /// Which query the pages are for: a result for an older one is
    /// dropped.
    generation: u64,
    /// The rows changed again while pages were on their way: they're
    /// fetched once more when those are in.
    again: bool,
    query: Query,
    pages: BTreeMap<usize, Slot>,
    total: Option<usize>,
    /// The last order's loaded pages and total, while the new one has no
    /// page in yet.
    stale: Option<(BTreeMap<usize, Slot>, Option<usize>)>,
    /// Pages fetched and kept wherever the view is, first to last.
    held: Option<(usize, usize)>,
}

impl Cache {
    pub(crate) fn new(page: usize, keep: usize, query: Query) -> Self {
        Self {
            page: page.max(1),
            keep: keep.max(2),
            generation: 0,
            again: false,
            query,
            pages: BTreeMap::new(),
            total: None,
            stale: None,
            held: None,
        }
    }

    /// Fetches the pages of rows `first` to `last` too, and keeps them
    /// wherever the view goes; none lets them go again. More than can be
    /// held aren't asked for.
    pub(crate) fn hold(&mut self, rows: Option<(usize, usize)>) {
        self.held = rows
            .map(|(first, last)| (first / self.page, last / self.page))
            .filter(|(first, last)| last - first < self.keep);
    }

    /// The pages [`Cache::hold`] keeps, up to the last there is.
    fn held_pages(&self) -> std::ops::Range<usize> {
        let end = self.total.map(|total| total.div_ceil(self.page));
        self.held.map_or(0..0, |(first, last)| {
            first..end.map_or(last + 1, |end| end.min(last + 1))
        })
    }

    /// Why rows `first` to `last` can't all be had now, if they can't.
    pub(crate) fn gap(&self, first: usize, last: usize) -> Option<Gap> {
        if last / self.page - first / self.page >= self.keep {
            // A run this long fits however it falls on the pages.
            return Some(Gap::TooMany((self.keep - 1) * self.page));
        }
        let mut missing = 0;
        for at in first..=last {
            match self.row(at) {
                Row::Loaded(_) => {}
                Row::Failed(why) => return Some(Gap::Failed(why.to_owned())),
                _ => missing += 1,
            }
        }
        (missing > 0).then_some(Gap::Missing(missing))
    }

    pub(crate) const fn generation(&self) -> u64 {
        self.generation
    }

    /// How many rows there are, or were in the last order while the new
    /// one's are on their way.
    pub(crate) fn total(&self) -> Option<usize> {
        self.total
            .or_else(|| self.stale.as_ref().and_then(|(_, total)| *total))
    }

    /// Whether the rows shown are the last order's, the new one's on
    /// their way.
    pub(crate) const fn is_stale(&self) -> bool {
        self.stale.is_some()
    }

    /// Asks for other rows: another sort, filter or search drops every
    /// page, as they hold rows in another order. Whether it did.
    pub(crate) fn set_query(&mut self, query: Query) -> bool {
        if query.same_rows(&self.query) {
            return false;
        }
        self.query = query;
        self.refresh();
        true
    }

    /// Fetches every page again, after rows were added or taken away:
    /// what's shown stays, dimmed, until the first page is in.
    pub(crate) fn refresh(&mut self) {
        // What's shown stays, dimmed, until the new order has a page in.
        let loaded: BTreeMap<usize, Slot> = std::mem::take(&mut self.pages)
            .into_iter()
            .filter(|(_, slot)| matches!(slot, Slot::Loaded(_)))
            .collect();
        let total = self.total();
        // Asked again before the last new order had a page in: the rows
        // shown are still the ones before that, and they stay.
        let shown = self.stale.take();
        self.forget();
        self.stale = if loaded.is_empty() {
            shown
        } else {
            Some((loaded, total))
        };
    }

    /// Fetches the pages held again, after the source said its rows
    /// changed by themselves: each page stays as it was, not dimmed,
    /// until its new rows are in, so a live feed doesn't flicker. While
    /// some are on their way it waits for those: rows that change faster
    /// than the source answers would never be in otherwise.
    pub(crate) fn renew(&mut self) {
        self.again = self.on_their_way();
        if self.again {
            return;
        }
        self.generation += 1;
        self.pages
            .retain(|_, slot| matches!(slot, Slot::Loaded(_) | Slot::Old(..)));
        for slot in self.pages.values_mut() {
            if let Slot::Loaded(rows) | Slot::Old(rows, _) = slot {
                *slot = Slot::Old(std::mem::take(rows), false);
            }
        }
    }

    fn on_their_way(&self) -> bool {
        self.pages
            .values()
            .any(|slot| matches!(slot, Slot::Loading | Slot::Old(_, true)))
    }

    /// Drops every page, to fetch them again: after the rows changed in
    /// the source.
    pub(crate) fn forget(&mut self) {
        self.again = false;
        self.generation += 1;
        self.pages.clear();
        self.total = None;
        self.stale = None;
    }

    /// The pages to fetch for `height` rows from `top`, half a page either
    /// side as well, and those of [`Cache::hold`], each marked on its way.
    /// Pages far from there go when more than `keep` are held.
    pub(crate) fn wanted(&mut self, top: usize, height: usize) -> Vec<usize> {
        if self.again {
            self.renew();
        }
        let from = top.saturating_sub(self.page / 2) / self.page;
        let mut last = (top + height + self.page / 2).saturating_sub(1) / self.page;
        if let Some(total) = self.total {
            // With no rows it's still page 0: rows may have come since.
            last = last.min(total.saturating_sub(1) / self.page);
        }
        let mut fetch = Vec::new();
        let held = self.held_pages();
        let rest = held.clone().filter(|index| !(from..=last).contains(index));
        for index in (from..=last).chain(rest) {
            match self.pages.entry(index) {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(Slot::Loading);
                    fetch.push(index);
                }
                std::collections::btree_map::Entry::Occupied(mut slot) => {
                    if let Slot::Old(_, asked @ false) = slot.get_mut() {
                        *asked = true;
                        fetch.push(index);
                    }
                }
            }
        }
        self.evict(from, last, &held);
        fetch
    }

    /// Drops the pages farthest from `from..=last` until `keep` are left,
    /// never one in that range or in `held`.
    fn evict(&mut self, from: usize, last: usize, held: &std::ops::Range<usize>) {
        while self.pages.len() > self.keep {
            let far = self
                .pages
                .keys()
                .copied()
                .filter(|i| (*i < from || *i > last) && !held.contains(i))
                .max_by_key(|i| if *i < from { from - i } else { i - last });
            match far {
                Some(i) => {
                    self.pages.remove(&i);
                }
                None => break,
            }
        }
    }

    /// The query that fetches page `index`.
    pub(crate) fn fetch(&self, index: usize) -> Query {
        self.query.window(index * self.page, self.page)
    }

    /// What came back for page `index` of query `generation`. A result
    /// for an older query, or a page dropped meanwhile, is thrown away.
    pub(crate) fn arrived(&mut self, generation: u64, index: usize, page: Result<Page, String>) {
        if generation != self.generation || !self.pages.contains_key(&index) {
            return;
        }
        let slot = match page {
            Ok(page) => {
                self.total = Some(page.total);
                self.stale = None;
                Slot::Loaded(page.rows)
            }
            Err(why) => Slot::Failed(why),
        };
        self.pages.insert(index, slot);
    }

    /// Row `i`.
    pub(crate) fn row(&self, i: usize) -> Row<'_> {
        if let Some((pages, total)) = &self.stale {
            if total.is_some_and(|total| i >= total) {
                return Row::Past;
            }
            return match pages.get(&(i / self.page)) {
                Some(Slot::Loaded(rows)) => {
                    rows.get(i % self.page).map_or(Row::Loading, Row::Stale)
                }
                _ => Row::Loading,
            };
        }
        if self.total.is_some_and(|total| i >= total) {
            return Row::Past;
        }
        match self.pages.get(&(i / self.page)) {
            None | Some(Slot::Loading) => Row::Loading,
            Some(Slot::Failed(why)) => Row::Failed(why),
            Some(Slot::Loaded(rows) | Slot::Old(rows, _)) => {
                rows.get(i % self.page).map_or(Row::Past, Row::Loaded)
            }
        }
    }

    /// Puts `row` in place of row `i` while it's here, a change saved or
    /// taken back: whether it was.
    pub(crate) fn set_row(&mut self, i: usize, row: Value) -> bool {
        let Some(Slot::Loaded(rows) | Slot::Old(rows, _)) = self.pages.get_mut(&(i / self.page))
        else {
            return false;
        };
        let Some(at) = rows.get_mut(i % self.page) else {
            return false;
        };
        *at = row;
        true
    }

    /// The places of the rows held.
    pub(crate) fn places(&self) -> impl Iterator<Item = usize> + '_ {
        self.pages.iter().flat_map(move |(index, slot)| {
            let n = match slot {
                Slot::Loaded(rows) | Slot::Old(rows, _) => rows.len(),
                _ => 0,
            };
            (0..n).map(move |i| index * self.page + i)
        })
    }

    /// How many pages are held, loading ones too.
    #[cfg(test)]
    pub(crate) fn held(&self) -> usize {
        self.pages.len()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Cache, Gap, Row};
    use crate::data_table::source::{DataSource, MemorySource, Page, Query};
    use crate::list::Dir;

    fn numbers(n: usize) -> MemorySource {
        MemorySource::new((0..n).map(|i| json!({"key": i.to_string(), "n": i})))
    }

    /// Fetches what the cache wants from `source` at once.
    fn fill(cache: &mut Cache, source: &MemorySource, top: usize, height: usize) -> Vec<usize> {
        let wanted = cache.wanted(top, height);
        for index in &wanted {
            let page = source.query(&cache.fetch(*index));
            cache.arrived(cache.generation(), *index, page);
        }
        wanted
    }

    /// Rows that changed faster than the source answered were never in:
    /// each change threw away the answer on its way.
    #[test]
    fn changes_while_a_page_is_on_its_way_wait_for_it() {
        let source = numbers(5);
        let mut cache = Cache::new(10, 5, Query::default());
        let wanted = cache.wanted(0, 5);
        let asked = cache.generation();
        cache.renew();
        cache.renew();
        assert_eq!(cache.wanted(0, 5), Vec::<usize>::new());
        for index in wanted {
            let page = source.query(&cache.fetch(index));
            cache.arrived(asked, index, page);
        }
        assert!(matches!(cache.row(0), Row::Loaded(_)));
        // Then once more, for what changed meanwhile, shown till it's in.
        assert_eq!(cache.wanted(0, 5), [0]);
        assert!(matches!(cache.row(0), Row::Loaded(_)));
        assert_eq!(cache.wanted(0, 5), Vec::<usize>::new());
    }

    #[test]
    fn it_fetches_the_pages_in_view_and_half_a_page_past_them() {
        let source = numbers(1000);
        let mut cache = Cache::new(100, 10, Query::default());
        // Nothing known yet: the first page, and the next as the view
        // reaches past half of it.
        assert_eq!(fill(&mut cache, &source, 0, 30), [0]);
        assert_eq!(cache.total(), Some(1000));
        assert_eq!(cache.row(42), Row::Loaded(&json!({"key": "42", "n": 42})));
        assert_eq!(fill(&mut cache, &source, 40, 30), [1]);
        // Already held or on the way: not asked again.
        assert_eq!(cache.wanted(40, 30), Vec::<usize>::new());
        // Past the end: nothing to fetch, rows past it are past.
        assert_eq!(fill(&mut cache, &source, 990, 30), [9]);
        assert_eq!(
            cache.row(999),
            Row::Loaded(&json!({"key": "999", "n": 999}))
        );
        assert_eq!(cache.row(1000), Row::Past);
    }

    #[test]
    fn rows_not_here_yet_are_loading_and_a_failed_page_says_why() {
        let mut cache = Cache::new(10, 10, Query::default());
        assert_eq!(cache.wanted(0, 5), [0]);
        assert_eq!(cache.row(3), Row::Loading);
        cache.arrived(cache.generation(), 0, Err("timed out".into()));
        assert_eq!(cache.row(3), Row::Failed("timed out"));
    }

    #[test]
    fn it_holds_no_more_than_keep_pages_dropping_the_farthest() {
        let source = numbers(100_000);
        let mut cache = Cache::new(100, 5, Query::default());
        for top in (0..50_000).step_by(1_000) {
            fill(&mut cache, &source, top, 40);
            assert!(cache.held() <= 5, "{} held at {top}", cache.held());
        }
        // The ones in view stay.
        assert!(matches!(cache.row(49_010), Row::Loaded(_)));
        assert_eq!(cache.row(0), Row::Loading);
    }

    #[test]
    fn a_new_order_drops_the_pages_and_late_results_for_the_old_one() {
        let source = numbers(500);
        let mut cache = Cache::new(100, 10, Query::default());
        let old = cache.generation();
        assert_eq!(cache.wanted(0, 20), [0]);
        let late = source.query(&cache.fetch(0));
        let sorted = Query {
            sort: Some(("n".into(), Dir::Desc)),
            ..Query::default()
        };
        assert!(cache.set_query(sorted.clone()));
        assert!(!cache.set_query(sorted.window(300, 9)), "the same rows");
        cache.arrived(old, 0, late);
        assert_eq!(
            cache.row(0),
            Row::Loading,
            "the old order's page was dropped"
        );
        fill(&mut cache, &source, 0, 20);
        assert_eq!(cache.row(0), Row::Loaded(&json!({"key": "499", "n": 499})));
    }

    #[test]
    fn an_empty_answer_wants_nothing_more() {
        let mut cache = Cache::new(10, 10, Query::default());
        assert_eq!(cache.wanted(0, 5), [0]);
        cache.arrived(cache.generation(), 0, Ok(Page::default()));
        assert_eq!(cache.row(0), Row::Past);
        assert_eq!(cache.wanted(0, 5), Vec::<usize>::new());
    }

    #[test]
    fn a_new_order_shows_the_old_rows_until_its_first_page_is_in() {
        let source = numbers(300);
        let mut cache = Cache::new(100, 10, Query::default());
        fill(&mut cache, &source, 0, 20);
        let sorted = Query {
            sort: Some(("n".into(), Dir::Desc)),
            ..Query::default()
        };
        assert!(cache.set_query(sorted));
        assert!(cache.is_stale());
        assert_eq!(cache.row(3), Row::Stale(&json!({"key": "3", "n": 3})));
        assert_eq!(cache.total(), Some(300));
        assert_eq!(cache.row(150), Row::Loading, "not held before either");
        fill(&mut cache, &source, 0, 20);
        assert!(!cache.is_stale());
        assert_eq!(cache.row(0), Row::Loaded(&json!({"key": "299", "n": 299})));
        // A new source shows nothing of the old one.
        cache.forget();
        assert_eq!(cache.row(0), Row::Loading);
    }

    /// Rows held are fetched though the view is elsewhere, and stay when
    /// others go; a run longer than the pages held is never asked for.
    #[test]
    fn rows_held_are_fetched_and_kept() {
        let source = numbers(1_000);
        let mut cache = Cache::new(10, 4, Query::default());
        fill(&mut cache, &source, 0, 5);
        assert_eq!(cache.gap(0, 24), Some(Gap::Missing(15)));
        cache.hold(Some((0, 24)));
        fill(&mut cache, &source, 500, 5);
        assert_eq!(cache.gap(0, 24), None);
        cache.hold(None);
        fill(&mut cache, &source, 900, 5);
        assert!(cache.gap(0, 24).is_some(), "let go, they went");
        // 31 rows fit four pages of ten however they fall on them.
        assert_eq!(cache.gap(5, 44), Some(Gap::TooMany(30)));
        cache.hold(Some((5, 44)));
        assert_eq!(fill(&mut cache, &source, 900, 5), [0usize; 0]);
    }
}
