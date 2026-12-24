// SPDX-License-Identifier: GPL-3.0-or-later
//! Moving round the component tree by keys, the same way at every level:
//! Neovim's keys inside a component, i3's between them.
//!
//! The kernel hears these only when nothing on the focus's way, and no
//! module's keymap (the tiling module's), took the key, so a table's own
//! `h` or a field's typing always come first:
//!
//! - `h/j/k/l` or the arrows, alone or with Alt, and `Ctrl-w h/j/k/l`:
//!   the focus that way through the tree, as i3 does, see `walk.rs`.
//! - `Alt-a`, `Alt-Shift-a`: the focus up to the container it's in, or
//!   down to what's inside, where it last was there.
//! - `Ctrl-o`, `Ctrl-i`: back and on through where the focus has been.
//! - `Ctrl-w w`, `Ctrl-w W`, `Ctrl-w p`: the next, the one before, the
//!   last place.
//! - `Alt-r`: resize mode, see [`Resize`].
//! - A count, `5` then `j`: the key comes as if pressed five times.
//! - `gt`, `gT`, `[`, `]`: the innermost tabs' next or previous, see
//!   [`crate::TabMove`].
//! - `.`, `m` and `'`: see `repeat.rs`.
//!
//! See docs/kernel/keys.md.

use std::any::TypeId;

use crate::Kernel;
use crate::event::{Handled, KeyCode, KeyEvent, Mods};
use crate::tree::NodeId;
use crate::view::ViewId;

/// What keys mean now, as Neovim's modes. Resize mode, the view's mode
/// `resize`, comes first ([`Resize`]); then the outermost container on
/// the focus's way that says, with [`crate::Element::key_mode`];
/// [`crate::Element::typing`] says [`KeyMode::Input`]; then the view's
/// mode by its name ([`Kernel::set_mode`]): `visual`, `insert` or
/// `input`, `command`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyMode {
    /// Keys move and act.
    #[default]
    Normal,
    /// Moving chooses, from where it started to the cursor.
    Visual,
    /// Keys type.
    Input,
    /// Keys type a command.
    Command,
    /// `h j k l` make what has the focus smaller or bigger.
    Resize,
}

impl KeyMode {
    /// One letter for it, as a badge shows: `N`, `V`, `I`, `C`, `R`.
    #[must_use]
    pub const fn badge(self) -> &'static str {
        match self {
            Self::Normal => "N",
            Self::Visual => "V",
            Self::Input => "I",
            Self::Command => "C",
            Self::Resize => "R",
        }
    }

    /// Its name: `normal`, `visual`, `input`, `command`, `resize`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Visual => "visual",
            Self::Input => "input",
            Self::Command => "command",
            Self::Resize => "resize",
        }
    }
}

/// A way on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    /// `h`.
    Left,
    /// `j`.
    Down,
    /// `k`.
    Up,
    /// `l`.
    Right,
}

impl Dir {
    /// The way `h j k l` or an arrow says, none for another key.
    #[must_use]
    pub const fn of(code: KeyCode) -> Option<Self> {
        match code {
            KeyCode::Char('h') | KeyCode::Left => Some(Self::Left),
            KeyCode::Char('j') | KeyCode::Down => Some(Self::Down),
            KeyCode::Char('k') | KeyCode::Up => Some(Self::Up),
            KeyCode::Char('l') | KeyCode::Right => Some(Self::Right),
            _ => None,
        }
    }

    /// Its keys, as a component names them.
    const fn names(self) -> [&'static str; 2] {
        match self {
            Self::Left => ["h", "Left"],
            Self::Down => ["j", "Down"],
            Self::Up => ["k", "Up"],
            Self::Right => ["l", "Right"],
        }
    }
}

/// In resize mode (`Alt-r`), `h j k l` are told as this to the focus and
/// up through the containers it's in, until one takes it with
/// [`crate::Element::on`]: narrower, shorter, taller, wider. `Esc` or
/// `Enter` leave the mode; other keys go nowhere while in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resize(pub Dir);

/// The most containers remembered as having had the focus.
const RECENT: usize = 256;

/// The most places the jump list keeps.
const JUMPS: usize = 100;

/// A view's keys in flight: a pending `Ctrl-w` or count, resize mode,
/// and where the focus has been.
#[derive(Debug, Default)]
pub(crate) struct Nav {
    window: bool,
    count: u32,
    prefix: crate::prefix::Prefix,
    back: Vec<String>,
    ahead: Vec<String>,
    jumping: bool,
    /// The container `Alt-a` went up to and what it came up from, where
    /// `Alt-Shift-a` goes back down to.
    came_up: Option<(NodeId, NodeId)>,
    /// What had the focus, each once, the latest last: where a move into
    /// a container goes back to.
    pub(crate) recent: Vec<NodeId>,
}

impl Kernel {
    /// Whether the kernel's own keys for moving round the tree are on:
    /// `h/j/k/l` alone and with Alt, `Ctrl-w`, `Alt-a`, `Alt-r`, `Ctrl-o`, counts, `gt`,
    /// `gT`, `[`, `]`, `.`, `m` and `'`. On by default. A host that has
    /// its own use for the keys no component took turns them off; moving
    /// from code still works. Off, a count, `g`, `Ctrl-w` or resize mode
    /// begun is dropped.
    pub fn set_tree_keys(&mut self, on: bool) {
        self.tree_keys = on;
        if on {
            return;
        }
        for v in self.views.values_mut() {
            v.nav.window = false;
            v.nav.count = 0;
            v.nav.prefix.drop_all();
            v.repeat.drop_keys();
            if v.mode == "resize" {
                "normal".clone_into(&mut v.mode);
            }
        }
    }

    /// What keys mean in `view` now.
    #[must_use]
    pub fn key_mode(&self, view: ViewId) -> KeyMode {
        let Some(v) = self.views.get(view) else {
            return KeyMode::Normal;
        };
        let named = match v.mode.as_str() {
            "resize" => return KeyMode::Resize,
            "visual" => Some(KeyMode::Visual),
            "insert" | "input" => Some(KeyMode::Input),
            "command" => Some(KeyMode::Command),
            _ => None,
        };
        // Outermost first: a command line made of a text field is Command.
        v.focus
            .trail
            .iter()
            .rev()
            .filter_map(|id| self.tree.get(*id))
            .find_map(|node| node.key_mode.or(node.typing.then_some(KeyMode::Input)))
            .or(named)
            .unwrap_or_default()
    }

    /// The count typed so far in `view`, `0` when none.
    #[must_use]
    pub fn pending_count(&self, view: ViewId) -> u32 {
        self.views.get(view).map_or(0, |v| v.nav.count)
    }

    /// Moves the focus in `view` up to the nearest container round it
    /// that takes it. Whether it moved.
    pub fn focus_parent(&mut self, view: ViewId) -> bool {
        let Some(root) = self.views.get(view).map(|v| v.root) else {
            return false;
        };
        let trail = &self.views[view].focus.trail;
        let from = trail.first().copied();
        let up = trail
            .iter()
            .skip(1)
            .copied()
            .find(|id| self.tree.can_focus(root, *id));
        let moved = self.land(view, up);
        if moved && let (Some(up), Some(from)) = (up, from) {
            self.views[view].nav.came_up = Some((up, from));
        }
        moved
    }

    /// Moves the focus in `view` down into the container it's on: where
    /// it last was in there, else the first thing inside that takes it.
    /// Whether it moved.
    pub fn focus_child(&mut self, view: ViewId) -> bool {
        let Some(root) = self.views.get(view).map(|v| v.root) else {
            return false;
        };
        let Some(at) = self.views[view].focus.node else {
            return false;
        };
        let came_up = self.views[view].nav.came_up;
        let down = came_up
            .filter(|(up, _)| *up == at)
            .map(|(_, from)| from)
            .or_else(|| self.tree.get(at).and_then(|node| node.remembered))
            .filter(|id| self.tree.can_focus(root, *id))
            .or_else(|| {
                self.tree
                    .focusables(root, at)
                    .into_iter()
                    .map(|(id, _)| id)
                    .find(|id| *id != at && self.tree.can_focus(root, *id))
            });
        self.land(view, down)
    }

    /// Moves the focus in `view` back to where it was before, as
    /// Neovim's `Ctrl-o`. Whether it moved.
    pub fn jump_back(&mut self, view: ViewId) -> bool {
        self.jump(view, true)
    }

    /// Moves the focus in `view` on again after [`Kernel::jump_back`], as
    /// Neovim's `Ctrl-i`. Whether it moved.
    pub fn jump_ahead(&mut self, view: ViewId) -> bool {
        self.jump(view, false)
    }

    fn jump(&mut self, view: ViewId, back: bool) -> bool {
        // Places behind an open modal are gone to once it closes.
        let mut behind = Vec::new();
        let moved = self.jump_on(view, back, &mut behind);
        if let Some(v) = self.views.get_mut(view) {
            let list = if back {
                &mut v.nav.back
            } else {
                &mut v.nav.ahead
            };
            list.extend(behind.into_iter().rev());
        }
        moved
    }

    fn jump_on(&mut self, view: ViewId, back: bool, behind: &mut Vec<String>) -> bool {
        let here = self.focused(view).map(str::to_owned);
        loop {
            let Some(v) = self.views.get_mut(view) else {
                return false;
            };
            let Some(to) = (if back {
                v.nav.back.pop()
            } else {
                v.nav.ahead.pop()
            }) else {
                return false;
            };
            if Some(&to) == here.as_ref() {
                continue;
            }
            if self.behind_modal(view, &to) {
                behind.push(to);
                continue;
            }
            self.views[view].nav.jumping = true;
            let moved = self.focus_path(view, &to);
            let v = &mut self.views[view];
            v.nav.jumping = false;
            if moved {
                if let Some(here) = here {
                    if back {
                        v.nav.ahead.push(here);
                    } else {
                        v.nav.back.push(here);
                    }
                }
                return true;
            }
            // Gone: tried no more.
        }
    }

    pub(crate) fn land(&mut self, view: ViewId, to: Option<NodeId>) -> bool {
        let Some(to) = to else {
            return false;
        };
        self.set_focus(view, Some(to), true);
        true
    }

    /// Notes that `node` has the focus in `view` now, for a move back into
    /// what it's in.
    pub(crate) fn note_recent(&mut self, view: ViewId, node: NodeId) {
        let Some(v) = self.views.get_mut(view) else {
            return;
        };
        let recent = &mut v.nav.recent;
        recent.retain(|id| *id != node);
        recent.push(node);
        if recent.len() > RECENT {
            recent.remove(0);
        }
    }

    /// Notes that the person moved the focus in `view` from `was`, for the
    /// jump list.
    pub(crate) fn note_jump(&mut self, view: ViewId, was: Option<String>) {
        let Some(v) = self.views.get_mut(view) else {
            return;
        };
        let Some(was) = was else {
            return;
        };
        if v.nav.jumping || v.nav.back.last() == Some(&was) {
            return;
        }
        v.nav.back.push(was);
        v.nav.ahead.clear();
        if v.nav.back.len() > JUMPS {
            v.nav.back.remove(0);
        }
    }

    /// The key after `Ctrl-w`, which goes nowhere else: a direction moves
    /// the focus that way out of any component, `w` and `W` go on and
    /// back, `p` where it was. Any other but Tab does nothing.
    fn window_key(&mut self, view: ViewId, key: &KeyEvent) -> bool {
        let Some(v) = self.views.get_mut(view) else {
            return false;
        };
        if !std::mem::take(&mut v.nav.window) {
            return false;
        }
        // Tab goes on as ever, `Ctrl-w` forgotten.
        if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
            return false;
        }
        match key.code {
            KeyCode::Char('w') if key.mods.is_empty() => {
                self.tab(view, true);
            }
            KeyCode::Char('W') => {
                self.tab(view, false);
            }
            KeyCode::Char('p') if key.mods.is_empty() => {
                let _ = self.jump_back(view);
            }
            code => {
                if let Some(dir) = Dir::of(code) {
                    let _ = self.focus_toward(view, dir);
                }
            }
        }
        true
    }

    /// Before a key goes anywhere: a count typed before it, it comes as
    /// pressed that many times; in resize mode the kernel has it.
    pub(crate) fn before_key(&mut self, view: ViewId, key: &mut KeyEvent) -> Handled {
        if !self.tree_keys {
            return Handled::No;
        }
        if self.mark_letter(view, key) == Handled::Yes {
            return Handled::Yes;
        }
        if self.window_key(view, key) {
            return Handled::Yes;
        }
        let mode = self.key_mode(view);
        let Some(v) = self.views.get_mut(view) else {
            return Handled::No;
        };
        if crate::prefix::read_in(mode) {
            v.nav.prefix.hear(key);
        } else {
            v.nav.prefix.drop_all();
        }
        let tab = matches!(key.code, KeyCode::Tab | KeyCode::BackTab);
        if v.mode == "resize" && !tab {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => "normal".clone_into(&mut v.mode),
                code => {
                    if let Some(dir) = Dir::of(code) {
                        self.tell_focus(view, &Resize(dir));
                    }
                }
            }
            return Handled::Yes;
        }
        let digit = matches!(key.code, KeyCode::Char('0'..='9')) && key.mods.is_empty();
        if v.nav.count > 0 && !(digit && mode == KeyMode::Normal) {
            // Tab and Shift-Tab undo each other, so they take no count.
            if key.code != KeyCode::Esc && !tab {
                let times = u16::try_from(v.nav.count).unwrap_or(u16::MAX);
                key.repeat = key.repeat.max(1).saturating_mul(times);
            }
            v.nav.count = 0;
        }
        Handled::No
    }

    /// Tells `what` to the focus in `view` and up through what it's in,
    /// until one takes it.
    fn tell_focus<E: 'static>(&mut self, view: ViewId, what: &E) {
        let trail = self.views[view].focus.trail.clone();
        let handlers =
            self.tree
                .handlers(&trail, None, crate::emit::handler_for(TypeId::of::<E>()));
        let _ = self.bubble_through(&handlers, what);
    }

    /// The kernel's own keys, for what nothing on the focus's way took.
    pub(crate) fn nav_key(&mut self, view: ViewId, key: &KeyEvent) -> Handled {
        if !self.tree_keys {
            return Handled::No;
        }
        let mode = self.key_mode(view);
        let Some(v) = self.views.get_mut(view) else {
            return Handled::No;
        };
        let none = key.mods.is_empty();
        let alt = key.mods == Mods::ALT;
        if let Some(to) = v.nav.prefix.tab_move(key) {
            self.switch_tab(view, key, to);
            return Handled::Yes;
        }
        match key.code {
            KeyCode::Char('w') if key.mods == Mods::CTRL => v.nav.window = true,
            KeyCode::Char(c @ '1'..='9') if none => {
                let digit = u32::from(c) - u32::from('0');
                v.nav.count = v.nav.count.saturating_mul(10).saturating_add(digit);
            }
            KeyCode::Char('0') if none && v.nav.count > 0 => {
                v.nav.count = v.nav.count.saturating_mul(10);
            }
            KeyCode::Char('o') if key.mods == Mods::CTRL => {
                let _ = self.jump_back(view);
            }
            KeyCode::Char('i') if key.mods == Mods::CTRL => {
                let _ = self.jump_ahead(view);
            }
            KeyCode::Char('a') if alt => {
                let _ = self.focus_parent(view);
            }
            // Terminals send it as `Alt-A`, or `a` with Alt and Shift.
            KeyCode::Char(c @ ('a' | 'A'))
                if key.mods.contains(Mods::ALT) && (c == 'A' || key.mods.contains(Mods::SHIFT)) =>
            {
                let _ = self.focus_child(view);
            }
            KeyCode::Char('r') if alt => "resize".clone_into(&mut v.mode),
            code if alt => {
                let Some(dir) = Dir::of(code) else {
                    return Handled::No;
                };
                let _ = self.focus_toward(view, dir);
            }
            // Nothing has a use for it here: at a list's last row, say, or
            // on a row of tabs. Elsewhere than Normal mode it's no move.
            code if none
                && mode == KeyMode::Normal
                && Dir::of(code).is_some_and(|dir| self.focus_toward(view, dir)) => {}
            _ => return self.repeat_key(view, key),
        }
        Handled::Yes
    }

    /// Goes on through the tree that way from a component at its edge.
    pub(crate) fn leave_edge(&mut self, view: ViewId, key: &KeyEvent) {
        if let Some(dir) = Dir::of(key.code)
            && self.tree_keys
            && key.mods.is_empty()
        {
            let _ = self.focus_toward(view, dir);
        }
    }

    /// Whether the component round `node` names `key` for a move, the
    /// letter and its arrow both. A letter without its arrow means
    /// something else there, `l` for a limit order say.
    pub(crate) fn names_move(&self, node: NodeId, key: &KeyEvent) -> bool {
        let Some(dir) = Dir::of(key.code) else {
            return false;
        };
        let (_, keys) = self.keys_round(node);
        keys.iter().any(|action| {
            action.moved != Some(false) && dir.names().iter().all(|name| action.keys.contains(name))
        })
    }

    /// Renders again what reads the key mode, when a view's changed.
    pub(crate) fn share_mode(&mut self) {
        self.share_tab_keys();
        // A shared container shows one: the input view's, else the first.
        let mode = self
            .input_view
            .or_else(|| self.views.keys().next())
            .map(|view| self.key_mode(view))
            .unwrap_or_default();
        let changed = crate::hooks::with_store(self.store, |store| {
            std::mem::replace(&mut store.key_mode, mode) != mode
        })
        .unwrap_or(false);
        // Only on a change, so a steady frame allocates nothing.
        if changed {
            let watching: Vec<NodeId> = self
                .tree
                .nodes()
                .filter(|(_, node)| node.watches_mode)
                .map(|(id, _)| id)
                .collect();
            for id in watching {
                self.tree.mark_dirty(id, crate::Why::Context);
            }
        }
    }
}
