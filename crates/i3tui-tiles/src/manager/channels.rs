//! Context channels (FDC3's user channels) as i3tui sees them: which a
//! pane is on, kept with the session, and each channel's colour, drawn
//! on its panes' idle borders. The channels themselves (names,
//! descriptions, what was broadcast) are the host's: it hands i3tui their
//! looks ([`Manager::set_channels`]) and takes what changed
//! ([`Manager::take_channel_changes`]).
//!
//! Nothing here runs while no pane is on a channel: the border pass
//! returns at its first look, and a pane's colour is one look in a short
//! list.

use crate::app::App;
use crate::config::Rgb;
use crate::tree::PaneId;

use super::Manager;

/// The most channels i3tui keeps the looks of: a list looked through per
/// pane drawn stays short.
pub const MOST_CHANNELS: usize = crate::config::MOST_CHANNELS;

/// The looks of the channels `config` starts a session with: its own,
/// else FDC3's eight.
pub(crate) fn looks_of(config: &crate::config::Config) -> Vec<ChannelLook> {
    config
        .starting_channels()
        .into_iter()
        .map(|def| ChannelLook {
            id: def.id,
            name: def.name,
            colour: def.colour,
        })
        .collect()
}

/// A context channel as it is drawn: its id, its name and its colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLook {
    /// Its id, as panes are on it (`red`, `fdc3.channel.1`).
    pub id: String,
    /// Its name, as shown (`Red`).
    pub name: String,
    /// Its colour: its panes' idle borders.
    pub colour: Rgb,
}

impl<A: App> Manager<A> {
    /// The context channels as the host defines them, in the order shown
    /// (at most [`MOST_CHANNELS`]). A pane on a channel no longer among
    /// them is drawn as on none, and kept on it: the host says when it
    /// leaves.
    pub fn set_channels(&mut self, mut channels: Vec<ChannelLook>) {
        channels.truncate(MOST_CHANNELS);
        self.channels = channels;
        self.channels_from_host = true;
    }

    /// The context channels' looks, as last set.
    #[must_use]
    pub fn channels(&self) -> &[ChannelLook] {
        &self.channels
    }

    /// The channel pane `id` is on, if it is on one.
    #[must_use]
    pub fn pane_channel(&self, id: PaneId) -> Option<&str> {
        self.panes.get(&id)?.channel.as_deref()
    }

    /// Puts pane `id` on `channel`, or on none: kept with the session,
    /// and said to the host ([`Self::take_channel_changes`]) when it
    /// changed. A place's id puts the pane it shows. Whether the pane is
    /// there.
    pub fn set_pane_channel(&mut self, id: PaneId, channel: Option<String>) -> bool {
        let Some(pane) = self.panes.get_mut(&id) else {
            return false;
        };
        if pane.channel != channel {
            pane.channel = channel;
            self.effects.push(super::Effect::Save);
        }
        true
    }

    /// The panes whose channel changed since last asked, each with the
    /// channel it is on now (none: it left, or ended), by the pane's own
    /// id, never a place's: the host's to tell the channel (the new
    /// member is sent what was broadcast there last). A pane ended and
    /// made again since (undo, restore) is a new member, said again.
    ///
    /// Worked out here, from what the host was last told and what the
    /// panes are on now: no path that makes, ends or restores a pane has
    /// to remember to say it.
    pub fn take_channel_changes(&mut self) -> Vec<(PaneId, Option<String>)> {
        let now = self.channels_now();
        let mut changes: Vec<(PaneId, Option<String>)> = self
            .told
            .keys()
            .filter(|id| !now.contains_key(id))
            .map(|id| (*id, None))
            .collect();
        changes.extend(
            now.iter()
                .filter(|(id, on)| self.told.get(id) != Some(on))
                .map(|(id, (_, channel))| (*id, Some(channel.clone()))),
        );
        changes.sort_by_key(|(id, _)| *id);
        self.told = now;
        changes
    }

    /// Each running pane on a channel: which making of it ([`super::Pane`]'s
    /// `serial`) and the channel.
    fn channels_now(&self) -> std::collections::BTreeMap<PaneId, (u64, String)> {
        self.panes
            .iter()
            .filter_map(|(id, pane)| Some((*id, (pane.serial, pane.channel.clone()?))))
            .collect()
    }

    /// The colour of the channel pane `id` is on, if it is on one i3tui
    /// has the look of: no allocation, one look in a short list.
    #[must_use]
    pub(crate) fn channel_colour(&self, id: PaneId) -> Option<Rgb> {
        if self.channels.is_empty() {
            return None;
        }
        let on = self.panes.get(&id)?.channel.as_deref()?;
        self.channels
            .iter()
            .find(|look| look.id == on)
            .map(|look| look.colour)
    }

    /// Whether any pane's border may be drawn in a channel's colour: the
    /// border pass's first look. A count kept as panes join and leave
    /// would save the walk, but the panes are few and the walk stops at
    /// the first on a channel; none on one costs a look at each.
    #[must_use]
    pub(crate) fn any_channel_drawn(&self) -> bool {
        !self.channels.is_empty() && self.panes.values().any(|pane| pane.channel.is_some())
    }

    /// Pane `child`, just made from pane `parent` (opened while it had
    /// the focus), takes what it was set to: its channel, its line
    /// numbers and status bar, its label and description. Restored,
    /// undone and laid-out panes keep their own: they never come here.
    pub(crate) fn inherit_into(&mut self, parent: PaneId, child: PaneId) {
        if parent == child {
            return;
        }
        let Some(from) = self.panes.get(&parent) else {
            return;
        };
        let channel = from.channel.clone();
        let (numbers, bar) = (from.numbers, from.bar);
        let (label, description) = (from.label.clone(), from.description.clone());
        let Some(to) = self.panes.get_mut(&child) else {
            return;
        };
        to.numbers = numbers;
        to.bar = bar;
        to.label = label;
        to.description = description;
        if channel.is_some() {
            to.channel = channel;
        }
    }
}
