//! Keys a person remaps: a component names what each of its keys does,
//! and a [`Keymap`] gives an action other keys, for every component of a
//! kind or for one by its id. A key is translated before the component's
//! handlers hear it, so they keep matching their own keys.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use crate::event::{KeyCode, KeyEvent, Mods};

/// A thing a component does from the keyboard, and the keys it does it
/// with unless a [`Keymap`] says others: `next` on `j` and Down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyAction {
    /// The name a config remaps it by: `next`, `open`.
    pub action: &'static str,
    /// Its keys, as a config writes them: `j`, `Down`, `Ctrl-d`.
    pub keys: &'static [&'static str],
    /// What it does, as help lists it.
    pub does: &'static str,
    /// Whether it's a move, which `.` doesn't do again, `None` to go by
    /// its key. See [`KeyAction::acts`], [`KeyAction::moves`] and
    /// [`KeyAction::once`].
    pub moved: Option<bool>,
}

impl KeyAction {
    /// `action` on `keys`, doing `does`.
    #[must_use]
    pub const fn new(
        action: &'static str,
        keys: &'static [&'static str],
        does: &'static str,
    ) -> Self {
        Self {
            action,
            keys,
            does,
            moved: None,
        }
    }

    /// The same, one `.` does again though its key is a move's in other
    /// components: `b` to buy.
    #[must_use]
    pub const fn acts(mut self) -> Self {
        self.moved = Some(false);
        self
    }

    /// The same, one that only moves or changes what's shown, so `.`
    /// does what was done before it: `t` to go to today.
    #[must_use]
    pub const fn moves(mut self) -> Self {
        self.moved = Some(true);
        self
    }

    /// The same, one `.` never does again, as a slip of the finger would
    /// cost: `b` to send an order. `.` does what was done before it.
    #[must_use]
    pub const fn once(self) -> Self {
        self.moves()
    }
}

/// A key a component takes now, as help lists it: its keys after any
/// remap, and what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyHint {
    /// The action's name.
    pub action: &'static str,
    /// Its keys now.
    pub keys: Vec<String>,
    /// What it does.
    pub does: &'static str,
}

/// A key name that didn't read as a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadKey(pub String);

impl fmt::Display for BadKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` isn't a key", self.0)
    }
}

impl std::error::Error for BadKey {}

impl KeyEvent {
    /// The key a name means: a character (`j`, `G`, `?`), a named key
    /// (`Enter`, `Esc`, `Tab`, `Space`, `Backspace`, `Delete`, `Up`,
    /// `Down`, `Left`, `Right`, `Home`, `End`, `PageUp`, `PageDown`,
    /// `Insert`, `F1`…`F12`), after any of `Ctrl-`, `Alt-`, `Shift-` and
    /// `Super-` (or `C-`, `A-`, `S-`, `M-`). Case doesn't matter in the
    /// names, only in a character.
    ///
    /// # Errors
    ///
    /// [`BadKey`] for a name that isn't a key.
    pub fn parse(name: &str) -> Result<Self, BadKey> {
        let bad = || BadKey(name.to_owned());
        let mut mods = Mods::NONE;
        let mut rest = name.trim();
        // `Ctrl--` is Ctrl and `-`: a dash split off only before more.
        while let Some((head, tail)) = rest.split_once('-')
            && !tail.is_empty()
        {
            let held = match head.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "c" => Mods::CTRL,
                "alt" | "a" | "m" | "meta" => Mods::ALT,
                "shift" | "s" => Mods::SHIFT,
                "super" | "cmd" => Mods::SUPER,
                _ => return Err(bad()),
            };
            mods = Mods(mods.0 | held.0);
            rest = tail;
        }
        let mut chars = rest.chars();
        let code = match (chars.next(), chars.next()) {
            (Some(c), None) => KeyCode::Char(c),
            _ => named(rest).ok_or_else(bad)?,
        };
        Ok(Self::new(code, mods))
    }

    /// Whether it's `other`, the press count aside. Shift with a
    /// character is in the character, so it's set aside there too.
    #[must_use]
    pub fn same_key(&self, other: &Self) -> bool {
        let bare = |k: &Self| match k.code {
            KeyCode::Char(_) => Mods(k.mods.0 & !Mods::SHIFT.0),
            _ => k.mods,
        };
        self.code == other.code && bare(self) == bare(other)
    }
}

fn named(name: &str) -> Option<KeyCode> {
    let lower = name.to_ascii_lowercase();
    Some(match lower.as_str() {
        "enter" | "return" | "ret" | "cr" => KeyCode::Enter,
        "esc" | "escape" => KeyCode::Esc,
        "tab" => KeyCode::Tab,
        "backtab" => KeyCode::BackTab,
        "space" | "spc" => KeyCode::Char(' '),
        "backspace" | "bs" => KeyCode::Backspace,
        "delete" | "del" => KeyCode::Delete,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" | "pgup" => KeyCode::PageUp,
        "pagedown" | "pgdn" => KeyCode::PageDown,
        "insert" | "ins" => KeyCode::Insert,
        "minus" | "dash" => KeyCode::Char('-'),
        f if f.starts_with('f') => {
            KeyCode::F(f[1..].parse().ok().filter(|n| (1..=24).contains(n))?)
        }
        _ => return None,
    })
}

/// Each action remapped, by its name, to the keys it takes instead.
type Actions = HashMap<String, Rc<[(String, KeyEvent)]>>;

/// The keys a person gave components' actions in place of theirs: for
/// every component of a kind (`List`), and for one by its id, which wins
/// over its kind's. Set on a [`crate::Kernel`] with `set_keymap`.
///
/// A remap replaces the action's keys: its own stop doing it, and go on
/// to whatever is around the component, as keys it doesn't take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keymap {
    kinds: HashMap<String, Actions>,
    ids: HashMap<String, Actions>,
}

impl Keymap {
    /// None remapped.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// This keymap with `over`'s remaps on top: an action both remap
    /// takes `over`'s keys. An app's own keymap under its config's, say.
    #[must_use]
    pub fn with(mut self, over: &Self) -> Self {
        for (mine, theirs) in [(&mut self.kinds, &over.kinds), (&mut self.ids, &over.ids)] {
            for (name, actions) in theirs {
                let into = mine.entry(name.clone()).or_default();
                for (action, keys) in actions {
                    into.insert(action.clone(), Rc::clone(keys));
                }
            }
        }
        self
    }

    /// Whether nothing is remapped.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty() && self.ids.is_empty()
    }

    /// `action` of every component of `kind` (as its type is named:
    /// `List`, `ButtonGroup`; case doesn't matter) takes `keys` in place
    /// of its own.
    ///
    /// # Errors
    ///
    /// [`BadKey`] for a key name that isn't a key; nothing is remapped.
    pub fn kind(
        &mut self,
        kind: &str,
        action: &str,
        keys: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Result<&mut Self, BadKey> {
        let keys = parsed(keys)?;
        self.kinds
            .entry(kind.to_ascii_lowercase())
            .or_default()
            .insert(action.to_owned(), keys);
        Ok(self)
    }

    /// `action` of the component with id `id` takes `keys` in place of
    /// its own, and of its kind's remap.
    ///
    /// # Errors
    ///
    /// [`BadKey`] for a key name that isn't a key; nothing is remapped.
    pub fn id(
        &mut self,
        id: &str,
        action: &str,
        keys: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Result<&mut Self, BadKey> {
        let keys = parsed(keys)?;
        self.ids
            .entry(id.to_owned())
            .or_default()
            .insert(action.to_owned(), keys);
        Ok(self)
    }

    /// The keys `action` of a component of `kind` with `id` takes
    /// instead of its own, when remapped.
    fn remapped(
        &self,
        kind: &str,
        id: Option<&str>,
        action: &str,
    ) -> Option<&[(String, KeyEvent)]> {
        let by_id = id.and_then(|id| self.ids.get(id)?.get(action));
        let by_kind = || self.kinds.get(&kind.to_ascii_lowercase())?.get(action);
        by_id.or_else(by_kind).map(|keys| &**keys)
    }

    /// The key a component of `kind` with `id` and `actions` hears for
    /// `key`: the action's own first key for one remapped to it, `None`
    /// for a key of its own that a remap took away, or `key` itself.
    #[must_use]
    pub fn translate(
        &self,
        kind: &str,
        id: Option<&str>,
        actions: &[KeyAction],
        key: &KeyEvent,
    ) -> Option<KeyEvent> {
        if self.is_empty() || actions.is_empty() {
            return Some(*key);
        }
        let mut freed = false;
        for action in actions {
            let Some(remap) = self.remapped(kind, id, action.action) else {
                continue;
            };
            if remap.iter().any(|(_, k)| k.same_key(key)) {
                let own = action
                    .keys
                    .first()
                    .and_then(|name| KeyEvent::parse(name).ok());
                return own.map(|own| KeyEvent {
                    repeat: key.repeat,
                    ..own
                });
            }
            freed |= action
                .keys
                .iter()
                .filter_map(|name| KeyEvent::parse(name).ok())
                .any(|own| own.same_key(key));
        }
        (!freed).then_some(*key)
    }

    /// The keys a component of `kind` with `id` and `actions` takes now,
    /// each action with its keys after any remap, as help lists them.
    #[must_use]
    pub fn hints(&self, kind: &str, id: Option<&str>, actions: &[KeyAction]) -> Vec<KeyHint> {
        actions
            .iter()
            .map(|action| KeyHint {
                action: action.action,
                keys: match self.remapped(kind, id, action.action) {
                    Some(remap) => remap.iter().map(|(name, _)| name.clone()).collect(),
                    None => action.keys.iter().map(|k| (*k).to_owned()).collect(),
                },
                does: action.does,
            })
            .collect()
    }
}

impl crate::Kernel {
    /// Gives components' actions the keys `keymap` says in place of
    /// their own, from the next key on.
    pub fn set_keymap(&mut self, keymap: Keymap) {
        self.keymap = keymap;
    }

    /// The keys components' actions were given, see
    /// [`Kernel::set_keymap`](crate::Kernel::set_keymap).
    #[must_use]
    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// The keys the focused component in `view` takes now, after any
    /// remap: the nearest one up from the focus that names its keys. None
    /// when it names none.
    #[must_use]
    pub fn focused_keys(&self, view: crate::view::ViewId) -> Vec<KeyHint> {
        let Some((trail, _)) = self.typing_target(view) else {
            return Vec::new();
        };
        trail
            .iter()
            .find_map(|id| {
                let node = self.tree.get(*id)?;
                let (name, keys) = component_keys(node)?;
                Some(self.keymap.hints(name, node.keys_id.as_deref(), keys))
            })
            .unwrap_or_default()
    }

    /// The keys the component at `path` takes, after any remap: it or
    /// the nearest one up from it that names its keys. What a hint shows
    /// for a component that doesn't have focus yet.
    #[must_use]
    pub fn keys_at(&self, path: &str) -> Vec<KeyHint> {
        let Some(mut at) = self.tree.find(path) else {
            return Vec::new();
        };
        loop {
            let Some(node) = self.tree.get(at) else {
                return Vec::new();
            };
            if let Some((name, keys)) = component_keys(node) {
                return self.keymap.hints(name, node.keys_id.as_deref(), keys);
            }
            match node.parent {
                Some(parent) => at = parent,
                None => return Vec::new(),
            }
        }
    }

    /// The key each node of `trail` (deepest first) hears for `key`: as
    /// the nearest component up from it that names its keys translates
    /// it, `None` where a remap took it away. `None` with nothing
    /// remapped, when every node hears `key` itself.
    pub(crate) fn heard_keys(
        &self,
        trail: &[crate::tree::NodeId],
        key: &KeyEvent,
    ) -> Option<Vec<Option<KeyEvent>>> {
        if self.keymap.is_empty() {
            return None;
        }
        let mut heard = vec![Some(*key); trail.len()];
        let mut now = Some(*key);
        // A character as typed: Shift is in the character.
        let typed = matches!(key.code, KeyCode::Char(_))
            && (key.mods.is_empty() || key.mods == Mods::SHIFT);
        for (at, id) in trail.iter().enumerate().rev() {
            let Some(node) = self.tree.get(*id) else {
                continue;
            };
            // A character typed into it is the character, here and below.
            if node.typing && typed {
                break;
            }
            // Out of reach of the components around: as pressed, until a
            // component inside names its own.
            if node.keys_apart {
                now = Some(*key);
            }
            if let Some((name, keys)) = component_keys(node) {
                // The second key of a sequence is the key pressed.
                now = if typed && self.lead.get() == Some(*id) {
                    Some(*key)
                } else {
                    self.keymap
                        .translate(name, node.keys_id.as_deref(), keys, key)
                };
            }
            heard[at] = now;
        }
        Some(heard)
    }
}

impl crate::Kernel {
    /// Notes whether `key`, heard as `heard` along `trail`, is the first
    /// key of a sequence of the nearest component that names its keys,
    /// so the next character it hears isn't remapped.
    pub(crate) fn note_lead(
        &self,
        trail: &[crate::tree::NodeId],
        heard: Option<&[Option<KeyEvent>]>,
        key: &KeyEvent,
    ) {
        let lead = trail.iter().enumerate().find_map(|(at, id)| {
            let node = self.tree.get(*id)?;
            let (_, keys) = component_keys(node)?;
            let heard = heard.map_or(Some(*key), |h| h[at])?;
            let leads = keys.iter().flat_map(|a| a.keys).any(|name| {
                name.split_once(' ').is_some_and(|(head, _)| {
                    KeyEvent::parse(head).is_ok_and(|head| head.same_key(&heard))
                })
            });
            Some(leads.then_some(*id))
        });
        self.lead.set(lead.flatten());
    }
}

/// A component node's name and the keys it names, when it names some.
pub(crate) fn component_keys(node: &crate::tree::Node) -> Option<(&str, &'static [KeyAction])> {
    let crate::tree::NodeKind::Component { component, .. } = &node.kind else {
        return None;
    };
    let keys = component.keys();
    (!keys.is_empty()).then(|| (component.name(), keys))
}

fn parsed(
    keys: impl IntoIterator<Item = impl AsRef<str>>,
) -> Result<Rc<[(String, KeyEvent)]>, BadKey> {
    keys.into_iter()
        .map(|name| {
            let name = name.as_ref().trim();
            KeyEvent::parse(name).map(|key| (name.to_owned(), key))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &[KeyAction] = &[
        KeyAction::new("next", &["j", "Down"], "the row below"),
        KeyAction::new("prev", &["k", "Up"], "the row above"),
    ];

    fn key(name: &str) -> Result<KeyEvent, BadKey> {
        KeyEvent::parse(name)
    }

    #[test]
    fn key_names_read_with_their_modifiers() -> Result<(), BadKey> {
        assert_eq!(key("j")?, KeyEvent::new(KeyCode::Char('j'), Mods::NONE));
        assert_eq!(
            key("Ctrl-d")?,
            KeyEvent::new(KeyCode::Char('d'), Mods::CTRL)
        );
        assert_eq!(key("C-A-x")?.mods, Mods(Mods::CTRL.0 | Mods::ALT.0));
        assert_eq!(key("pagedown")?.code, KeyCode::PageDown);
        assert_eq!(key("F5")?.code, KeyCode::F(5));
        assert_eq!(key("Space")?.code, KeyCode::Char(' '));
        assert_eq!(
            key("Ctrl--")?,
            KeyEvent::new(KeyCode::Char('-'), Mods::CTRL)
        );
        assert_eq!(key("-")?.code, KeyCode::Char('-'));
        assert!(KeyEvent::parse("Hyper-j").is_err());
        assert!(KeyEvent::parse("Nope").is_err());
        assert!(KeyEvent::parse("F99").is_err());
        Ok(())
    }

    #[test]
    fn a_remapped_key_is_heard_as_the_actions_own_and_its_old_keys_go_on() -> Result<(), BadKey> {
        let mut map = Keymap::new();
        map.kind("list", "next", ["n", "Ctrl-n"])?;
        let heard = |name| {
            let key = KeyEvent::parse(name).ok()?;
            map.translate("List", None, LIST, &key)
        };
        assert_eq!(heard("n"), Some(key("j")?));
        assert_eq!(heard("Ctrl-n"), Some(key("j")?));
        assert_eq!(heard("j"), None, "freed");
        assert_eq!(heard("Down"), None, "freed");
        assert_eq!(heard("k"), Some(key("k")?), "not remapped");
        assert_eq!(heard("x"), Some(key("x")?));
        Ok(())
    }

    #[test]
    fn a_keymap_with_another_takes_its_remaps_on_top() -> Result<(), BadKey> {
        let mut app = Keymap::new();
        // The app takes `next` away from every list, and `prev` to `p`.
        app.kind("List", "next", [] as [&str; 0])?;
        app.kind("List", "prev", ["p"])?;
        let mut config = Keymap::new();
        config.kind("list", "prev", ["Ctrl-p"])?;
        let map = app.with(&config);
        assert_eq!(
            map.translate("List", None, LIST, &key("j")?),
            None,
            "the app's, kept"
        );
        assert_eq!(
            map.translate("List", None, LIST, &key("p")?),
            Some(key("p")?),
            "the config's won"
        );
        assert_eq!(
            map.translate("List", None, LIST, &key("Ctrl-p")?),
            Some(key("k")?)
        );
        Ok(())
    }

    #[test]
    fn one_by_id_wins_over_its_kind() -> Result<(), BadKey> {
        let mut map = Keymap::new();
        map.kind("List", "next", ["n"])?;
        map.id("hosts", "next", ["Ctrl-j"])?;
        assert_eq!(
            map.translate("List", Some("hosts"), LIST, &key("Ctrl-j")?),
            Some(key("j")?)
        );
        assert_eq!(
            map.translate("List", Some("hosts"), LIST, &key("n")?),
            Some(key("n")?)
        );
        assert_eq!(
            map.translate("List", Some("other"), LIST, &key("n")?),
            Some(key("j")?)
        );
        let hints = map.hints("List", Some("hosts"), LIST);
        assert_eq!(hints[0].keys, ["Ctrl-j"]);
        assert_eq!(hints[1].keys, ["k", "Up"]);
        Ok(())
    }

    #[test]
    fn a_press_count_is_kept_through_a_remap() -> Result<(), BadKey> {
        let mut map = Keymap::new();
        map.kind("List", "next", ["n"])?;
        let held = KeyEvent {
            repeat: 3,
            ..key("n")?
        };
        assert_eq!(
            map.translate("List", None, LIST, &held).map(|k| k.repeat),
            Some(3)
        );
        Ok(())
    }

    #[test]
    fn a_bad_key_remaps_nothing() {
        let mut map = Keymap::new();
        assert!(map.kind("List", "next", ["n", "Hyper-q"]).is_err());
        assert!(map.is_empty());
    }
}
