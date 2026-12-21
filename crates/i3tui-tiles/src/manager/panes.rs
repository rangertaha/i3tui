//! The manager's panes, and the places that show one of them again.
//!
//! A pane is a running component (a terminal, its program). The map's
//! put shows a pane yanked in another place too: a *place* is a leaf of
//! the tree with an id of its own that points at the pane it shows, as
//! a pointer does, never a copy. Every lookup by a place's id is the
//! pane's: keys typed there go to it, its name and state are its.
//! Closing a place closes only that place; the pane ends with the last
//! place that shows it (its own included).
//!
//! The pool changes only through the [`Manager`] methods at the end of
//! this file: [`Panes`] keeps its own changes to itself. Each of them
//! ends in [`Manager::pool_swept`], which lets go of what a view keeps
//! for a pane or place that is no more and closes an overlay left with
//! nothing to act on. A table kept by pane or place is swept there and
//! listed in [`Manager::check_consistent`], never cleaned up by hand on
//! each path that ends a pane.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::{Manager, Pane, Shown};
use crate::app::App;
use crate::tree::{PaneId, Tree};

/// The panes, by id, and the places that point at them.
pub(crate) struct Panes<A: App> {
    /// The running panes, by the id each was made with.
    own: BTreeMap<PaneId, Pane<A>>,
    /// Each place's pane: a place's id, the pane it shows.
    places: BTreeMap<PaneId, PaneId>,
    /// Panes whose own place closed while another place shows them:
    /// they run on, shown by their places alone.
    placeless: BTreeSet<PaneId>,
    /// The panes and places the other views show, as the host last
    /// said ([`Panes::set_elsewhere`]): a close here never ends what
    /// one of them still shows.
    elsewhere: BTreeSet<PaneId>,
}

/// Which panes ran and where each place pointed, kept before a command
/// to put back should it be refused ([`Panes::put_back`]).
#[derive(Debug, Clone)]
pub(crate) struct Kept {
    own: BTreeSet<PaneId>,
    places: BTreeMap<PaneId, PaneId>,
    placeless: BTreeSet<PaneId>,
}

impl<A: App> Default for Panes<A> {
    fn default() -> Self {
        Self {
            own: BTreeMap::new(),
            places: BTreeMap::new(),
            placeless: BTreeSet::new(),
            elsewhere: BTreeSet::new(),
        }
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the map's own signatures kept: every lookup reads as it did on the BTreeMap"
)]
impl<A: App> Panes<A> {
    /// Whether `id` is open: a pane of its own, or a place showing one.
    pub(crate) fn is_open(&self, id: PaneId) -> bool {
        self.contains_key(&id) || self.places.contains_key(&id)
    }

    /// The pane `id` shows: its own id, or a place's pane.
    pub(crate) fn pane_of(&self, id: PaneId) -> PaneId {
        self.places.get(&id).copied().unwrap_or(id)
    }

    /// The places showing pane `id`, besides its own.
    pub(crate) fn places_of(&self, id: PaneId) -> Vec<PaneId> {
        let id = self.pane_of(id);
        self.places
            .iter()
            .filter(|(_, pane)| **pane == id)
            .map(|(place, _)| *place)
            .collect()
    }

    /// Every place and the pane it shows.
    pub(crate) const fn places(&self) -> &BTreeMap<PaneId, PaneId> {
        &self.places
    }

    /// Place `place` shows pane `pane` (a place's pane, when `pane` is
    /// a place itself): whether that pane runs.
    fn place(&mut self, place: PaneId, pane: PaneId) -> bool {
        let pane = self.pane_of(pane);
        if !self.own.contains_key(&pane) || place == pane {
            return false;
        }
        self.places.insert(place, pane);
        true
    }

    /// Pane `id` runs with no place of its own: its places show it, and
    /// it ends with the last of them.
    fn set_placeless(&mut self, id: PaneId) {
        if self.own.contains_key(&id) {
            self.placeless.insert(id);
        }
    }

    /// Pane `id` has a place of its own again.
    fn set_placed(&mut self, id: PaneId) {
        self.placeless.remove(&id);
    }

    /// The pane `id` shows.
    pub(crate) fn get(&self, id: &PaneId) -> Option<&Pane<A>> {
        self.own.get(&self.pane_of(*id))
    }

    /// The pane `id` shows, to change.
    pub(crate) fn get_mut(&mut self, id: &PaneId) -> Option<&mut Pane<A>> {
        let id = self.pane_of(*id);
        self.own.get_mut(&id)
    }

    /// Whether `id` shows a running pane.
    pub(crate) fn contains_key(&self, id: &PaneId) -> bool {
        self.own.contains_key(&self.pane_of(*id))
    }

    /// Pane `id` running, by its own id.
    fn insert(&mut self, id: PaneId, pane: Pane<A>) -> Option<Pane<A>> {
        self.places.remove(&id);
        self.placeless.remove(&id);
        self.own.insert(id, pane)
    }

    /// Place `id` gone: a place's pane runs on while another place shows
    /// it, as a pane does whose own place goes while places show it.
    /// The pane given back (to end, dropped) only when no place is left.
    fn remove(&mut self, id: &PaneId) -> Option<Pane<A>> {
        if let Some(pane) = self.places.remove(id) {
            if self.placeless.contains(&pane) && self.places_of(pane).is_empty() {
                self.placeless.remove(&pane);
                return self.own.remove(&pane);
            }
            return None;
        }
        if self.own.contains_key(id) && !self.places_of(*id).is_empty() {
            self.placeless.insert(*id);
            return None;
        }
        self.placeless.remove(id);
        self.own.remove(id)
    }

    /// Whether another view shows `id`, as the host last said.
    pub(crate) fn shown_elsewhere(&self, id: PaneId) -> bool {
        self.elsewhere.contains(&id)
    }

    /// The panes and places the other views show, besides this one.
    pub(crate) fn set_elsewhere(&mut self, shown: BTreeSet<PaneId>) {
        self.elsewhere = shown;
    }

    /// Place `id` closed in this view, as `kill` closes it: as
    /// [`Panes::remove`], but what another view still shows lives on
    /// there. A place another view shows stays; a pane another view
    /// shows by its own id keeps that place, never placeless nor ended
    /// with the last place here. The pane given back (to end, dropped)
    /// only when nothing shows it anywhere.
    fn close(&mut self, id: &PaneId) -> Option<Pane<A>> {
        // Shown elsewhere by this id (a place, or a pane with places or
        // none): it lives on there.
        if self.elsewhere.contains(id) {
            return None;
        }
        if let Some(pane) = self.places.get(id).copied()
            && self.elsewhere.contains(&pane)
        {
            self.places.remove(id);
            self.placeless.remove(&pane);
            return None;
        }
        self.remove(id)
    }

    /// Pane `id` (or the pane place `id` shows) ended for good: every
    /// place showing it gone with it. The pane given back, to drop.
    fn end(&mut self, id: PaneId) -> Option<Pane<A>> {
        let id = self.pane_of(id);
        self.places.retain(|_, pane| *pane != id);
        self.placeless.remove(&id);
        self.own.remove(&id)
    }

    /// Which panes run and where each place points, to put back.
    pub(crate) fn keep(&self) -> Kept {
        Kept {
            own: self.own.keys().copied().collect(),
            places: self.places.clone(),
            placeless: self.placeless.clone(),
        }
    }

    /// The panes as `kept` holds them: a pane made since ends, a place
    /// made since goes and one gone since is back, as is whether a pane
    /// has a place of its own. A pane that ended since stays ended, and
    /// no place points at it.
    fn put_back(&mut self, kept: Kept) {
        self.own.retain(|id, _| kept.own.contains(id));
        let own = &self.own;
        self.places = kept
            .places
            .into_iter()
            .filter(|(_, pane)| own.contains_key(pane))
            .collect();
        self.placeless = kept
            .placeless
            .into_iter()
            .filter(|pane| own.contains_key(pane))
            .collect();
    }

    /// Place `id` forgotten, its pane running on: one no other place
    /// shows has a place of its own again, unshown (a pane deleted and
    /// never put), never ended with it.
    fn forget_place(&mut self, id: PaneId) {
        // Another view shows it: it is somewhere, kept.
        if self.elsewhere.contains(&id) {
            return;
        }
        if let Some(pane) = self.places.remove(&id)
            && self.places_of(pane).is_empty()
        {
            self.placeless.remove(&pane);
        }
    }

    /// The panes made anew (a session restored), no place yet.
    fn from_map(own: BTreeMap<PaneId, Pane<A>>) -> Self {
        Self {
            own,
            ..Self::default()
        }
    }

    /// The highest id a pane or a place holds: new ones are numbered
    /// past it.
    pub(crate) fn last_id(&self) -> Option<PaneId> {
        self.own.keys().chain(self.places.keys()).copied().max()
    }

    /// The running panes' ids.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &PaneId> {
        self.own.keys()
    }

    /// The running panes, by id.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&PaneId, &Pane<A>)> {
        self.own.iter()
    }

    /// The running panes.
    pub(crate) fn values(&self) -> impl Iterator<Item = &Pane<A>> {
        self.own.values()
    }

    /// The running panes, to change.
    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut Pane<A>> {
        self.own.values_mut()
    }

    /// Whether no pane runs.
    pub(crate) fn is_empty(&self) -> bool {
        self.own.is_empty()
    }

    /// The places as stored (`State::places`) read back: those whose
    /// pane runs; a pane no place of its own shows, placeless.
    fn restore_places(
        &mut self,
        places: &BTreeMap<PaneId, PaneId>,
        shown: &dyn Fn(PaneId) -> bool,
    ) {
        for (place, pane) in places {
            self.place(*place, *pane);
        }
        let placeless: Vec<PaneId> = self
            .places
            .values()
            .copied()
            .filter(|pane| !shown(*pane))
            .collect();
        self.placeless.extend(placeless);
    }
}

/// The keys likely next in each pane, and what they were worked out for.
type Hints = HashMap<PaneId, (super::HintsKey, Vec<(String, String)>)>;

/// What a view keeps by pane or place, borrowed to sweep: the
/// manager's own view or one swapped out.
struct Keyed<'a> {
    tree: &'a Tree,
    kept: &'a mut HashMap<PaneId, crate::render::Kept>,
    beside: &'a mut BTreeMap<PaneId, Vec<Shown>>,
    hints: &'a mut Hints,
    pans: &'a mut HashMap<PaneId, u16>,
    sized: &'a mut HashMap<PaneId, (u16, u16)>,
    cursors: &'a mut HashMap<PaneId, Option<ratatui::layout::Position>>,
    last_click: &'a mut Option<(std::time::Instant, PaneId, ratatui::layout::Position)>,
    walk: &'a mut Option<(bool, Vec<PaneId>, std::time::Instant)>,
    last_grip: &'a mut Option<(std::time::Instant, PaneId)>,
    lifted: &'a mut Option<PaneId>,
    edge_flash: &'a mut Option<(PaneId, crate::tree::Direction, std::time::Instant)>,
}

/// The tables of `$view` (a manager or a [`super::View`]: the same
/// fields), borrowed one by one so the pool can be read beside them.
macro_rules! keyed {
    ($view:expr) => {
        Keyed {
            tree: &$view.tree,
            kept: &mut $view.kept,
            beside: &mut $view.beside,
            hints: &mut $view.hints,
            pans: &mut $view.pans,
            sized: &mut $view.sized,
            cursors: &mut $view.cursors,
            last_click: &mut $view.last_click,
            walk: &mut $view.walk,
            last_grip: &mut $view.last_grip,
            lifted: &mut $view.lifted,
            edge_flash: &mut $view.edge_flash,
        }
    };
}

impl Keyed<'_> {
    /// Lets go of what is kept for a pane or place the pool no longer
    /// has. The cells kept and the groups opened beside a pane go too
    /// once this view no longer shows it (hidden, deleted): it would
    /// come back with a stale picture and a group it no longer heads.
    fn sweep<A: App>(self, panes: &Panes<A>) {
        let live = |id: &PaneId| panes.contains_key(id);
        let tree = self.tree;
        let shown = |id: &PaneId| tree.leaf(*id).is_some() || tree.float(*id).is_some();
        self.kept.retain(|id, _| live(id) && shown(id));
        self.beside.retain(|from, groups| {
            groups.retain(|group| live(&group.head));
            live(from) && shown(from) && !groups.is_empty()
        });
        self.hints.retain(|id, _| live(id));
        self.pans.retain(|id, _| live(id));
        self.sized.retain(|id, _| live(id));
        self.cursors.retain(|id, _| live(id));
        if self.last_click.is_some_and(|(_, id, _)| !live(&id)) {
            *self.last_click = None;
        }
        if self
            .walk
            .as_ref()
            .is_some_and(|(_, ranking, _)| !ranking.iter().all(live))
        {
            *self.walk = None;
        }
        if self.last_grip.is_some_and(|(_, id)| !live(&id)) {
            *self.last_grip = None;
        }
        if self.lifted.is_some_and(|id| !live(&id)) {
            *self.lifted = None;
        }
        if self.edge_flash.is_some_and(|(id, ..)| !live(&id)) {
            *self.edge_flash = None;
        }
    }
}

/// The one way the pool changes: each method here changes it and sweeps
/// what is kept beside it ([`Manager::pool_swept`]). Which channel a pane
/// is on needs no tracking here: the host is told by a diff when it asks
/// ([`Manager::take_channel_changes`]).
impl<A: App> Manager<A> {
    /// Pane `id` running, by its own id: made, restored or laid out.
    pub(crate) fn add_to_pool(&mut self, id: PaneId, pane: Pane<A>) {
        self.panes.insert(id, pane);
        self.pool_swept();
    }

    /// Place `place` shows pane `pane` (a place's pane, when `pane` is a
    /// place itself): whether that pane runs.
    pub(crate) fn add_place(&mut self, place: PaneId, pane: PaneId) -> bool {
        self.panes.place(place, pane)
    }

    /// Pane `id` runs with no place of its own: its places show it, and
    /// it ends with the last of them.
    pub(crate) fn set_placeless(&mut self, id: PaneId) {
        self.panes.set_placeless(id);
    }

    /// Pane `id` has a place of its own again.
    pub(crate) fn set_placed(&mut self, id: PaneId) {
        self.panes.set_placed(id);
    }

    /// Pane or place `id` gone from the pool ([`Panes::remove`]):
    /// whether that ended its pane.
    pub(crate) fn remove_pane(&mut self, id: PaneId) -> bool {
        let gone = self.panes.remove(&id).is_some();
        self.pool_swept();
        gone
    }

    /// Pane or place `id` closed here as `kill` closes it
    /// ([`Panes::close`]): whether that ended its pane.
    pub(crate) fn close_pane_here(&mut self, id: PaneId) -> bool {
        let gone = self.panes.close(&id).is_some();
        self.pool_swept();
        gone
    }

    /// Pane `id` (or the pane place `id` shows) ended for good, every
    /// place showing it with it: whether it ran.
    pub(crate) fn end_pane(&mut self, id: PaneId) -> bool {
        let gone = self.panes.end(id).is_some();
        self.pool_swept();
        gone
    }

    /// Place `id` forgotten, its pane running on ([`Panes::forget_place`]).
    pub(crate) fn forget_place(&mut self, id: PaneId) {
        self.panes.forget_place(id);
        self.pool_swept();
    }

    /// The pool as `kept` holds it ([`Panes::put_back`]).
    pub(crate) fn put_pool_back(&mut self, kept: Kept) {
        self.panes.put_back(kept);
        self.pool_swept();
    }

    /// The pool replaced by `own`, a stored session's panes made again,
    /// and its `places` whose pane came back; a pane no tree shows
    /// (`shown` says) is placeless.
    pub(crate) fn replace_pool(
        &mut self,
        own: BTreeMap<PaneId, Pane<A>>,
        places: &BTreeMap<PaneId, PaneId>,
        shown: &dyn Fn(PaneId) -> bool,
    ) {
        let elsewhere = std::mem::take(&mut self.panes.elsewhere);
        self.panes = Panes::from_map(own);
        self.panes.elsewhere = elsewhere;
        self.panes.restore_places(places, shown);
        self.pool_swept();
    }

    /// `ids` taken out of this view's tree, their panes running on (a
    /// hide, another arrangement taken): a place among them that nothing
    /// reaches now (no other view, nor the register) is forgotten. Kept,
    /// it would be stored and refused when read back.
    pub(crate) fn left_view(&mut self, ids: &[PaneId]) {
        for id in ids {
            if self.panes.places().contains_key(id) && !self.reaches(*id) {
                self.panes.forget_place(*id);
            }
        }
        self.pool_swept();
    }

    /// Whether place `id` is somewhere: this view shows it, another view
    /// does (as the host last said), or the register holds it deleted.
    pub(crate) fn reaches(&self, id: PaneId) -> bool {
        self.shows(id) || self.panes.shown_elsewhere(id) || self.held_deleted(id)
    }

    /// What is kept by pane or place made to match the pool: each table's
    /// entries for what is gone let go, and the overlay closed when what
    /// it belongs to went. Every change to the pool ends here, and so does
    /// every step ([`Manager::after`]), which may take a pane out of view.
    pub(crate) fn pool_swept(&mut self) {
        keyed!(self).sweep(&self.panes);
        if self.overlay_orphaned()
            && let Some(mut open) = self.overlay.take()
        {
            open.closed(self);
        }
    }

    /// Lets go of what swapped-out `view` keeps for panes and places the
    /// pool no longer has, as [`Self::pool_swept`] does for this one.
    pub(crate) fn sweep_view(&self, view: &mut super::View<A>) {
        keyed!(view).sweep(&self.panes);
    }

    /// Whether the open overlay belongs to what is gone: the pane it is
    /// drawn in ended or left this view (a pane's command box), or the
    /// pane it acts on ended (a pane's settings, the explorer's target).
    fn overlay_orphaned(&self) -> bool {
        let Some(open) = &self.overlay else {
            return false;
        };
        let live = |id: PaneId| self.panes.contains_key(&id);
        open.pane().is_some_and(|id| !live(id) || !self.shows(id))
            || open.closes_with().is_some_and(|id| !live(id))
    }

    /// Whether every table kept by pane or place names a pane or place
    /// the pool has, every place in the pool is somewhere
    /// ([`Self::reaches`]), and the overlay belongs to something there:
    /// what [`Self::pool_swept`] keeps so. For tests; the first thing
    /// wrong, said.
    ///
    /// # Errors
    ///
    /// The first table or place out of step with the pool.
    #[doc(hidden)]
    pub fn check_consistent(&self) -> Result<(), String> {
        let live = |id: PaneId| self.panes.contains_key(&id);
        let shown = |id: PaneId| self.shows(id);
        let mut keyed: Vec<(&str, PaneId, bool)> = Vec::new();
        keyed.extend(self.kept.keys().map(|id| ("kept", *id, shown(*id))));
        for (from, groups) in &self.beside {
            keyed.push(("beside", *from, shown(*from)));
            keyed.extend(
                groups
                    .iter()
                    .map(|group| ("beside's head", group.head, true)),
            );
        }
        keyed.extend(self.hints.keys().map(|id| ("hints", *id, true)));
        keyed.extend(self.pans.keys().map(|id| ("pans", *id, true)));
        keyed.extend(self.sized.keys().map(|id| ("sized", *id, true)));
        keyed.extend(self.cursors.keys().map(|id| ("cursors", *id, true)));
        keyed.extend(self.last_click.map(|(_, id, _)| ("last click", id, true)));
        keyed.extend(self.last_grip.map(|(_, id)| ("last grip", id, true)));
        keyed.extend(self.lifted.map(|id| ("lifted", id, true)));
        keyed.extend(self.edge_flash.map(|(id, ..)| ("edge flash", id, true)));
        if let Some((_, ranking, _)) = &self.walk {
            keyed.extend(ranking.iter().map(|id| ("walk", *id, true)));
        }
        if let Some(open) = &self.overlay {
            keyed.extend(open.pane().map(|id| ("overlay's pane", id, shown(id))));
            keyed.extend(open.closes_with().map(|id| ("overlay's target", id, true)));
        }
        if let Some((table, id, _)) = keyed.iter().find(|(_, id, _)| !live(*id)) {
            return Err(format!("{table} keeps {id}, which is gone"));
        }
        if let Some((table, id, _)) = keyed.iter().find(|(_, _, ok)| !*ok) {
            return Err(format!("{table} keeps {id}, which this view does not show"));
        }
        for (place, pane) in self.panes.places() {
            if !self.panes.own.contains_key(pane) {
                return Err(format!("place {place} shows {pane}, which is gone"));
            }
            if !self.reaches(*place) {
                return Err(format!("place {place} is nowhere"));
            }
        }
        for pane in &self.panes.placeless {
            if self.panes.places_of(*pane).is_empty() {
                return Err(format!("pane {pane} is placeless with no place"));
            }
        }
        Ok(())
    }
}
