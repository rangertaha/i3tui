//! The user channels: FDC3's eight, or a config's, until the host adds,
//! edits or deletes one; from then its own list.

use std::collections::HashSet;

use i3tui_core::config::{ChannelDef, MOST_CHANNELS, Rgb, STANDARD_CHANNELS};

use super::{Agent, Effect};
use crate::protocol::{ChannelInfo, DisplayMetadata};

/// The longest channel id and name, in characters.
const LONGEST_CHANNEL: usize = 64;

/// The longest channel description, in characters.
const LONGEST_DESCRIPTION: usize = 256;

/// A change to the user channels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelChange {
    /// A channel added, after the others. One with no name is named by
    /// its id.
    Add(ChannelDef),
    /// A channel's name, colour or description, those given.
    Edit {
        /// The channel, by id.
        id: String,
        /// Its name now.
        name: Option<String>,
        /// Its colour now.
        colour: Option<Rgb>,
        /// Its description now.
        description: Option<String>,
    },
    /// A channel deleted, with its contexts.
    Remove(String),
}

/// FDC3's eight user channels.
pub(super) fn standard() -> Vec<ChannelDef> {
    STANDARD_CHANNELS
        .iter()
        .map(|(id, name, colour)| ChannelDef {
            id: (*id).to_owned(),
            name: (*name).to_owned(),
            colour: *colour,
            description: String::new(),
        })
        .collect()
}

/// A user channel as the wire tells it.
pub(super) fn info(channel: &ChannelDef) -> ChannelInfo {
    let Rgb(red, green, blue) = channel.colour;
    ChannelInfo {
        id: channel.id.clone(),
        kind: "user".to_owned(),
        display_metadata: Some(DisplayMetadata {
            name: Some(channel.name.clone()),
            color: Some(format!("#{red:02x}{green:02x}{blue:02x}")),
        }),
    }
}

/// A channel's id or name, checked.
fn word(what: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("a channel's {what} is not empty"));
    }
    // not drawn: a length limit in characters, not a width.
    if text.chars().count() > LONGEST_CHANNEL {
        return Err(format!(
            "a channel's {what} is at most {LONGEST_CHANNEL} characters"
        ));
    }
    if text.chars().any(char::is_control) {
        return Err(format!("a channel's {what} has no control characters"));
    }
    Ok(())
}

/// A channel's description, checked as its name is, but that it may be
/// empty.
fn description(text: &str) -> Result<(), String> {
    // not drawn: a length limit in characters, not a width.
    if text.chars().count() > LONGEST_DESCRIPTION {
        return Err(format!(
            "a channel's description is at most {LONGEST_DESCRIPTION} characters"
        ));
    }
    if text.chars().any(char::is_control) {
        return Err("a channel's description has no control characters".to_owned());
    }
    Ok(())
}

/// `channels` changed by `change`.
fn changed(
    mut channels: Vec<ChannelDef>,
    change: ChannelChange,
) -> Result<Vec<ChannelDef>, String> {
    let found = |channels: &[ChannelDef], id: &str| {
        channels
            .iter()
            .position(|channel| channel.id == id)
            .ok_or_else(|| format!("no channel {id}"))
    };
    match change {
        ChannelChange::Add(mut channel) => {
            word("id", &channel.id)?;
            if channel.name.trim().is_empty() {
                channel.name.clone_from(&channel.id);
            }
            word("name", &channel.name)?;
            description(&channel.description)?;
            if channels.iter().any(|seen| seen.id == channel.id) {
                return Err(format!("there is a channel {} already", channel.id));
            }
            if channels.len() >= MOST_CHANNELS {
                return Err(format!("at most {MOST_CHANNELS} channels"));
            }
            channels.push(channel);
        }
        ChannelChange::Edit {
            id,
            name,
            colour,
            description: said,
        } => {
            let at = found(&channels, &id)?;
            if let Some(name) = &name {
                word("name", name)?;
            }
            if let Some(said) = &said {
                description(said)?;
            }
            let channel = &mut channels[at];
            if let Some(name) = name {
                channel.name = name;
            }
            if let Some(colour) = colour {
                channel.colour = colour;
            }
            if let Some(said) = said {
                channel.description = said;
            }
        }
        ChannelChange::Remove(id) => {
            let at = found(&channels, &id)?;
            channels.remove(at);
        }
    }
    Ok(channels)
}

impl Agent {
    /// The user channels, in order.
    #[must_use]
    pub fn user_channels(&self) -> &[ChannelDef] {
        &self.channels
    }

    /// The user channel `text` names, by its id or its name (any case).
    #[must_use]
    pub fn user_channel(&self, text: &str) -> Option<&ChannelDef> {
        self.channels
            .iter()
            .find(|c| c.id == text || c.name.eq_ignore_ascii_case(text))
    }

    /// Changes the user channels. A channel deleted takes its contexts,
    /// and the instances on it are put on none.
    pub fn change_channels(&mut self, change: ChannelChange) -> Result<Vec<Effect>, String> {
        self.channels = changed(self.channels.clone(), change)?;
        self.own_channels = true;
        self.settle_channels();
        Ok(self.drain())
    }

    /// Takes `kept` (a store's) as the user channels, those that read,
    /// when the host hasn't changed its own: whether they were taken.
    pub fn load_channels(&mut self, kept: Vec<ChannelDef>) -> (bool, Vec<Effect>) {
        if self.own_channels {
            return (false, Vec::new());
        }
        let mut channels = Vec::new();
        for channel in kept {
            // One that doesn't read is left out, the others kept.
            if let Ok(more) = changed(channels.clone(), ChannelChange::Add(channel)) {
                channels = more;
            }
        }
        if channels.is_empty() {
            return (false, Vec::new());
        }
        self.channels = channels;
        self.own_channels = true;
        self.settle_channels();
        (true, self.drain())
    }

    /// Starts over with `channels` (FDC3's eight when none), as a host
    /// does when its config is read again. Taken now unless the user
    /// channels are its own (changed, or loaded): those stay, and these
    /// are what [`Agent::reset_channels`] goes back to. A channel gone
    /// takes its contexts, and the instances on it are put on none.
    pub fn set_starting_channels(&mut self, channels: Vec<ChannelDef>) -> Vec<Effect> {
        self.starting_channels = if channels.is_empty() {
            standard()
        } else {
            channels
        };
        if self.own_channels {
            return Vec::new();
        }
        self.channels.clone_from(&self.starting_channels);
        self.settle_channels();
        self.drain()
    }

    /// The channels it started with again, its own forgotten.
    pub fn reset_channels(&mut self) -> Vec<Effect> {
        self.channels.clone_from(&self.starting_channels);
        self.own_channels = false;
        self.settle_channels();
        self.drain()
    }

    /// Whether the user channels are its own (changed, or loaded).
    #[must_use]
    pub const fn own_channels(&self) -> bool {
        self.own_channels
    }

    /// After a change: the contexts of channels gone forgotten, so one
    /// of that id made later starts with none, and the instances on
    /// them put on none.
    fn settle_channels(&mut self) {
        let defined: HashSet<String> = self.channels.iter().map(|c| c.id.clone()).collect();
        self.contexts.keep_users(|id| defined.contains(id));
        let mut off: Vec<u64> = self
            .instances
            .iter()
            .filter(|(_, i)| i.channel.as_ref().is_some_and(|c| !defined.contains(c)))
            .map(|(id, _)| *id)
            .collect();
        off.sort_unstable();
        for id in off {
            self.join(id, None);
        }
    }
}
