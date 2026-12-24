// SPDX-License-Identifier: GPL-3.0-or-later
//! The keys that switch tabs from inside them: `gt`, `gT`, `[` and `]`.
//!
//! A table takes `g`, waiting for `gg`, and the digits, as a count. So
//! the kernel notes them as they go by, whoever takes them, and acts on
//! the last key only when nothing took that one. See docs/kernel/keys.md.

use std::any::TypeId;

use crate::Kernel;
use crate::cx::Cx;
use crate::event::{KeyCode, KeyEvent, Mods};
use crate::hooks::with_store;
use crate::nav::KeyMode;
use crate::tree::{NodeId, NodeKind};
use crate::view::ViewId;

/// `gt`, `gT`, `[` and `]`, told to the focus and up through what it's
/// in, until one takes it with [`crate::Element::on`]: so the innermost
/// tabs round the focus switch. Behind an open modal none hear it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabMove {
    /// `gt` and `]`: this many tabs on, round from the last to the first.
    Next(u16),
    /// `gT` and `[`: this many back, round from the first to the last.
    Prev(u16),
    /// `3gt`: the tab at this place, the first at 0.
    To(usize),
}

impl TabMove {
    /// Where it goes from tab `at` of `n`, none when there's no such tab.
    #[must_use]
    pub fn from(self, at: usize, n: usize) -> Option<usize> {
        if n == 0 {
            return None;
        }
        match self {
            Self::Next(by) => Some((at + usize::from(by)) % n),
            Self::Prev(by) => Some((at % n + n - usize::from(by) % n) % n),
            Self::To(i) => (i < n).then_some(i),
        }
    }
}

/// What was typed before a key that switches tabs: a count and `g`.
#[derive(Debug, Default)]
pub(crate) struct Prefix {
    g: bool,
    count: u16,
    /// The `g` and the count the key now going round came after.
    before: (bool, u16),
}

impl Prefix {
    /// Notes `key` before it goes anywhere.
    pub(crate) fn hear(&mut self, key: &KeyEvent) {
        let (g, count) = (self.g, self.count);
        *self = Self {
            before: (g, count),
            ..Self::default()
        };
        if !key.mods.is_empty() {
            return;
        }
        match key.code {
            KeyCode::Char(c @ '0'..='9') => {
                let digit = u16::from(c as u8 - b'0');
                // The same digit twice may come as one key, as `gg` may.
                self.count = (0..key.repeat.clamp(1, 5)).fold(if g { 0 } else { count }, |n, _| {
                    n.saturating_mul(10).saturating_add(digit)
                });
            }
            KeyCode::Char('g') if g == key.repeat.max(1).is_multiple_of(2) => {
                self.g = true;
                self.count = count;
            }
            _ => {}
        }
    }

    /// Drops what was typed so far.
    pub(crate) fn drop_all(&mut self) {
        *self = Self::default();
    }

    /// What `key`, heard last and taken by nothing, does. The brackets
    /// come as often as `key` does, so a digit that did something of its
    /// own, picked a tab say, is no count for them.
    pub(crate) fn tab_move(&self, key: &KeyEvent) -> Option<TabMove> {
        // Shift is in the character.
        if !Mods(key.mods.0 & !Mods::SHIFT.0).is_empty() {
            return None;
        }
        let times = key.repeat.max(1);
        match (key.code, self.before) {
            (KeyCode::Char('t'), (true, 0)) => Some(TabMove::Next(1)),
            (KeyCode::Char('t'), (true, nth)) => Some(TabMove::To(usize::from(nth) - 1)),
            (KeyCode::Char('T'), (true, count)) => Some(TabMove::Prev(count.max(1))),
            (KeyCode::Char(']'), (false, _)) => Some(TabMove::Next(times)),
            (KeyCode::Char('['), (false, _)) => Some(TabMove::Prev(times)),
            _ => None,
        }
    }
}

/// Whether the prefixes are read in `mode`: not where keys type.
pub(crate) fn read_in(mode: KeyMode) -> bool {
    matches!(mode, KeyMode::Normal | KeyMode::Visual)
}

impl Cx {
    /// Whether `gt`, `gT`, `[` and `]` come to this component now
    /// ([`TabMove`]): it's the innermost round the focus that takes them,
    /// nothing is being typed, and the kernel's keys are on
    /// ([`Kernel::set_tree_keys`]). A change renders it again, so tabs
    /// can show the keys only while they work.
    #[must_use]
    pub fn use_tab_keys(&mut self) -> bool {
        let node = self.node;
        with_store(self.store, |store| store.tab_keys.contains(&node)).unwrap_or(false)
    }
}

impl Kernel {
    /// Tells `to`, what `key` does, to the innermost tabs round the focus
    /// in `view`. Tabs whose remap took `key` away don't hear it.
    pub(crate) fn switch_tab(&mut self, view: ViewId, key: &KeyEvent, to: TabMove) {
        let Some((trail, modal)) = self.typing_target(view) else {
            return;
        };
        let pick = crate::emit::handler_for(TypeId::of::<TabMove>());
        let mut handlers = self.tree.handlers(&trail, modal, pick);
        if let Some(heard) = self.heard_keys(&trail, key) {
            handlers.retain(|(id, _)| {
                let at = trail.iter().position(|t| t == id);
                at.and_then(|at| heard[at])
                    .is_some_and(|heard| heard.same_key(key))
            });
        }
        let _ = self.bubble_through(&handlers, &to);
    }

    /// The component in `view` that [`Kernel::switch_tab`] would reach.
    fn tabs_round_focus(&self, view: ViewId) -> Option<NodeId> {
        if !self.tree_keys || !read_in(self.key_mode(view)) {
            return None;
        }
        let trail = &self.views.get(view)?.focus.trail;
        let end = match self.top_modal(view) {
            Some(modal) => trail.iter().position(|id| *id == modal)? + 1,
            None => trail.len(),
        };
        let takes = crate::emit::handler_for(TypeId::of::<TabMove>());
        let at = trail[..end]
            .iter()
            .position(|id| self.tree.get(*id).is_some_and(|node| takes(node).is_some()))?;
        trail[at..].iter().copied().find(|id| {
            self.tree
                .get(*id)
                .is_some_and(|node| matches!(node.kind, NodeKind::Component { .. }))
        })
    }

    /// Renders again the tabs the keys came to and those they come to
    /// now, when that changed.
    pub(crate) fn share_tab_keys(&mut self) {
        let now = || {
            self.views
                .keys()
                .filter_map(|view| self.tabs_round_focus(view))
        };
        let same = with_store(self.store, |store| now().eq(store.tab_keys.iter().copied()));
        // Only on a change, so a steady frame allocates nothing.
        if same != Some(false) {
            return;
        }
        let now: Vec<NodeId> = now().collect();
        let was = with_store(self.store, |store| {
            std::mem::replace(&mut store.tab_keys, now.clone())
        })
        .unwrap_or_default();
        for id in was.iter().filter(|id| !now.contains(id)) {
            self.tree.mark_dirty(*id, crate::Why::Context);
        }
        for id in now.iter().filter(|id| !was.contains(id)) {
            self.tree.mark_dirty(*id, crate::Why::Context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Prefix, TabMove};
    use crate::event::{KeyCode, KeyEvent};

    /// What the last of `keys` does.
    fn after(keys: &[KeyEvent]) -> Option<TabMove> {
        let mut prefix = Prefix::default();
        for key in keys {
            prefix.hear(key);
        }
        prefix.tab_move(keys.last()?)
    }

    fn typed(keys: &str) -> Option<TabMove> {
        let keys: Vec<_> = keys
            .chars()
            .map(|c| KeyEvent::from(KeyCode::Char(c)))
            .collect();
        after(&keys)
    }

    #[test]
    fn the_prefix_and_the_count_say_which_tab() {
        assert_eq!(typed("gt"), Some(TabMove::Next(1)));
        assert_eq!(typed("gT"), Some(TabMove::Prev(1)));
        assert_eq!(typed("3gt"), Some(TabMove::To(2)));
        assert_eq!(typed("10gt"), Some(TabMove::To(9)));
        assert_eq!(typed("2gT"), Some(TabMove::Prev(2)));
        assert_eq!(typed("]"), Some(TabMove::Next(1)));
        assert_eq!(
            typed("2["),
            Some(TabMove::Prev(1)),
            "a count comes in repeat"
        );
        for none in ["t", "ggt", "gjt", "g", "g]", "3"] {
            assert_eq!(typed(none), None, "{none}");
        }
        assert_eq!(typed("3jgt"), Some(TabMove::Next(1)), "j had the count");
    }

    #[test]
    fn a_key_twice_in_one_batch_counts_twice() {
        let twice = |c| KeyEvent {
            repeat: 2,
            ..KeyEvent::from(KeyCode::Char(c))
        };
        let t = KeyEvent::from(KeyCode::Char('t'));
        assert_eq!(after(&[twice('g'), t]), None, "that was gg");
        assert_eq!(after(&[twice(']')]), Some(TabMove::Next(2)));
    }

    #[test]
    fn a_move_goes_round_and_never_past_the_last() {
        assert_eq!(TabMove::Next(1).from(2, 3), Some(0));
        assert_eq!(TabMove::Prev(1).from(0, 3), Some(2));
        assert_eq!(TabMove::Prev(7).from(0, 3), Some(2));
        assert_eq!(TabMove::To(2).from(0, 3), Some(2));
        assert_eq!(TabMove::To(3).from(0, 3), None);
        assert_eq!(TabMove::Next(1).from(0, 0), None);
    }
}
