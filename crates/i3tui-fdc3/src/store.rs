//! The newest context of each type on each channel, as both agents keep
//! them: the in-process `Fdc3` module and the desktop-wide [`Agent`].
//!
//! [`Agent`]: crate::Agent

use std::collections::HashMap;
use std::hash::Hash;

use i3tui_text::bounded::{BoundedMap, Evict, Ring};

use crate::Context;

/// The most context types a channel keeps the newest of. A channel
/// flooded with made-up types forgets the oldest.
pub(crate) const MOST_TYPES: usize = 64;

/// The most app and private channels whose contexts are kept. Past it
/// the one broadcast on longest ago is forgotten, so channels made one a
/// raise can't add up for ever. The user channels are always kept.
pub(crate) const MOST_CHANNELS: usize = 256;

/// The contexts kept, by channel key `K`.
pub(crate) struct Contexts<K> {
    /// The user channels' newest contexts, the last [`MOST_TYPES`] types
    /// each. One per user channel, which the caller holds to a number.
    users: HashMap<K, Ring<Context>>,
    /// The app and private channels', the same. Past [`MOST_CHANNELS`]
    /// the one broadcast on longest ago is forgotten.
    others: BoundedMap<K, Ring<Context>>,
}

impl<K: Hash + Eq + Clone> Default for Contexts<K> {
    fn default() -> Self {
        Self {
            users: HashMap::new(),
            others: BoundedMap::new(MOST_CHANNELS, Evict::LeastRecent),
        }
    }
}

impl<K: Hash + Eq + Clone> Contexts<K> {
    /// Keeps `context` as the newest of its type on `channel`, a user
    /// channel when `user`.
    pub(crate) fn remember(&mut self, channel: &K, user: bool, context: &Context) {
        let keep = |kept: &mut Ring<Context>| {
            kept.retain(|old| old.kind() != context.kind());
            kept.push(context.clone());
        };
        if user {
            keep(
                self.users
                    .entry(channel.clone())
                    .or_insert_with(|| Ring::new(MOST_TYPES)),
            );
            return;
        }
        // A use, so a channel broadcast on stays.
        if let Some(kept) = self.others.get_mut(channel) {
            keep(kept);
        } else {
            let mut kept = Ring::new(MOST_TYPES);
            keep(&mut kept);
            self.others.insert(channel.clone(), kept);
        }
    }

    /// The newest context of `kind` (`*`: any) on `channel`.
    pub(crate) fn newest(&self, channel: &K, kind: &str) -> Option<Context> {
        let kept = self
            .users
            .get(channel)
            .or_else(|| self.others.get(channel))?;
        kept.iter().rev().find(|c| c.is(kind)).cloned()
    }

    /// Forgets `channel`'s contexts: a private channel let go.
    #[cfg_attr(not(feature = "kernel"), allow(dead_code))]
    pub(crate) fn forget(&mut self, channel: &K) {
        self.users.remove(channel);
        self.others.remove(channel);
    }

    /// Forgets the user channels' contexts that `keep` says no.
    pub(crate) fn keep_users(&mut self, keep: impl Fn(&K) -> bool) {
        self.users.retain(|channel, _| keep(channel));
    }

    /// How many app and private channels are kept.
    #[cfg(test)]
    pub(crate) fn others(&self) -> usize {
        self.others.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quote(ticker: &str) -> Context {
        Context::instrument().ticker(ticker).into()
    }

    #[test]
    fn the_newest_of_each_type_is_kept_and_app_channels_are_bounded() {
        let mut kept: Contexts<String> = Contexts::default();
        let red = "fdc3.channel.1".to_owned();
        kept.remember(&red, true, &quote("AAPL"));
        kept.remember(&red, true, &Context::contact().name("Ada").into());
        kept.remember(&red, true, &quote("MSFT"));
        assert_eq!(kept.newest(&red, "fdc3.instrument"), Some(quote("MSFT")));
        assert_eq!(kept.newest(&red, "*"), Some(quote("MSFT")), "the newest");
        assert!(kept.newest(&red, "fdc3.contact").is_some());
        for n in 0..1000 {
            kept.remember(&format!("app.{n}"), false, &quote("IBM"));
        }
        assert!(kept.others() <= MOST_CHANNELS);
        assert!(kept.newest(&red, "*").is_some(), "a user channel stays");
        kept.keep_users(|_| false);
        assert_eq!(kept.newest(&red, "*"), None);
    }
}
