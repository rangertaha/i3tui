// SPDX-License-Identifier: GPL-3.0-or-later
//! `.`, the last action again, and marks: `m` and a letter, `'` and the
//! letter.
//!
//! An action is a key a component took that isn't a move. A move is one
//! of the keys that move, choose or search in every component (`j`, `gg`,
//! `v`, `n`, see [`moves`]), so a component says nothing for `.` to work.
//! One whose key means something else says so on its [`KeyAction`], with
//! [`KeyAction::acts`] or [`KeyAction::moves`].
//!
//! See docs/kernel/keys.md.

use std::rc::Rc;

use crate::Kernel;
use crate::component::AnyComponent;
use crate::event::{Handled, KeyCode, KeyEvent, Mods};
use crate::keymap::{KeyAction, component_keys};
use crate::nav::KeyMode;
use crate::tree::{NodeId, NodeKind, Tree};
use crate::view::ViewId;

/// What a mark key waits for a letter to do.
#[derive(Clone, Copy, Debug)]
enum Mark {
    Set,
    Go,
}

/// An action done, to do again.
#[derive(Clone)]
struct Act {
    /// The first key of a sequence, the `d` of `d d`.
    lead: Option<KeyEvent>,
    key: KeyEvent,
    /// The component that took it, none for a container in no component.
    by: Option<Rc<dyn AnyComponent>>,
}

/// A view's last action, and its marks.
#[derive(Default)]
pub(crate) struct Repeat {
    last: Option<Act>,
    /// The first key of a sequence, and the component that waits for more.
    lead: Option<(KeyEvent, NodeId)>,
    /// A count typed into a component that keeps its own.
    count: u16,
    mark: Option<Mark>,
    marks: Vec<(char, String)>,
}

impl Repeat {
    /// Forgets the keys in flight. The last action and the marks stay.
    pub(crate) fn drop_keys(&mut self) {
        self.mark = None;
        self.count = 0;
    }
}

/// Where a key goes, as it was before it went there.
#[derive(Clone, Copy)]
pub(crate) struct Before {
    /// It's typed, or answers a modal, so it's no action.
    apart: bool,
    /// The count typed before it.
    count: u16,
}

impl Kernel {
    /// Does the last action in `view` again where the focus is now, as
    /// `.` does: `times` times, or with `0` as it was done. Whether a
    /// component took it. It goes only to a component of the kind that
    /// took it the first time. It stops where one asks in a modal, and
    /// does nothing while a modal is open or a field is typed in.
    pub fn repeat_last(&mut self, view: ViewId, times: u16) -> bool {
        let Some(mut act) = self.views.get(view).and_then(|v| v.repeat.last.clone()) else {
            return false;
        };
        if times > 0 {
            act.key.repeat = 1;
        }
        // A focus request from a handler is this view's.
        let input = self.input_view.replace(view);
        let mut did = false;
        for _ in 0..times.max(1) {
            // Each goes by what the one before changed.
            if self.has_changes() {
                self.render();
            }
            if self.apart(view) || self.do_again(view, &act) == Handled::No {
                break;
            }
            did = true;
            self.take_focus_requests();
            self.deliver_raised();
            self.take_focus_requests();
        }
        self.take_failures();
        self.input_view = input;
        did
    }

    /// Marks where the focus in `view` is with `letter`, as `m` and the
    /// letter do. Whether it did: not with no focus, or with no letter.
    pub fn set_mark(&mut self, view: ViewId, letter: char) -> bool {
        if !letter.is_alphabetic() {
            return false;
        }
        let Some(here) = self.focused(view).map(str::to_owned) else {
            return false;
        };
        let marks = &mut self.views[view].repeat.marks;
        match marks.iter_mut().find(|(l, _)| *l == letter) {
            Some((_, at)) => *at = here,
            None => marks.push((letter, here)),
        }
        true
    }

    /// Moves the focus in `view` to the mark `letter`, as `'` and the
    /// letter do. [`Kernel::jump_back`] goes back from there. Whether the
    /// focus is there now: not when the place is gone, or is behind an
    /// open modal.
    pub fn jump_to_mark(&mut self, view: ViewId, letter: char) -> bool {
        let Some(v) = self.views.get(view) else {
            return false;
        };
        let marks = &v.repeat.marks;
        let Some(to) = marks.iter().find(|(l, _)| *l == letter) else {
            return false;
        };
        let to = to.1.clone();
        !self.behind_modal(view, &to) && self.focus_path(view, &to)
    }

    /// Whether `path` is there, but behind the open modal in `view`.
    pub(crate) fn behind_modal(&self, view: ViewId, path: &str) -> bool {
        let (Some(v), Some(modal), Some(node)) = (
            self.views.get(view),
            self.top_modal(view),
            self.tree.find(path),
        ) else {
            return false;
        };
        !self.tree.trail(Some(v.root), node).contains(&modal)
    }

    /// The letter after `m` or `'`, which goes nowhere else. `Esc`
    /// or another character drops the mark. Any other key drops it and
    /// still goes where it would: Tab, one with Ctrl or Alt held, or one
    /// typed in a field that has focus by then.
    pub(crate) fn mark_letter(&mut self, view: ViewId, key: &KeyEvent) -> Handled {
        let typing = matches!(self.key_mode(view), KeyMode::Input | KeyMode::Command);
        let mark = self.views.get_mut(view).and_then(|v| v.repeat.mark.take());
        let its = plain(key) && matches!(key.code, KeyCode::Char(_) | KeyCode::Esc);
        let Some(mark) = mark.filter(|_| its && !typing) else {
            return Handled::No;
        };
        if let KeyCode::Char(letter) = key.code {
            let _ = match mark {
                Mark::Set => self.set_mark(view, letter),
                Mark::Go => self.jump_to_mark(view, letter),
            };
        }
        Handled::Yes
    }

    /// `.`, `m` and `'`, when nothing on the focus's way took them.
    pub(crate) fn repeat_key(&mut self, view: ViewId, key: &KeyEvent) -> Handled {
        let typing = matches!(self.key_mode(view), KeyMode::Input | KeyMode::Command);
        let Some(v) = self.views.get_mut(view).filter(|_| plain(key) && !typing) else {
            return Handled::No;
        };
        match key.code {
            KeyCode::Char('.') => {
                // A count comes as the key's repeat, or was typed into a
                // component that keeps its own.
                let own = std::mem::take(&mut v.repeat.count);
                let times = if key.repeat > 1 { key.repeat } else { own };
                let _ = self.repeat_last(view, times);
            }
            KeyCode::Char('m') => v.repeat.mark = Some(Mark::Set),
            KeyCode::Char('\'') => v.repeat.mark = Some(Mark::Go),
            _ => return Handled::No,
        }
        Handled::Yes
    }

    /// What [`Kernel::note_action`] needs from before `key` goes to the
    /// components. `pressed` is its repeat before a count.
    pub(crate) fn before_action(&self, view: ViewId, key: &KeyEvent, pressed: u16) -> Before {
        Before {
            apart: self.apart(view),
            count: key.repeat.max(1) / pressed.max(1),
        }
    }

    /// Notes the key a component took, for `.`: `took` has the node and
    /// the key as it heard it, none when nothing on the way did.
    pub(crate) fn note_action(
        &mut self,
        view: ViewId,
        key: &KeyEvent,
        before: Before,
        took: Option<(NodeId, KeyEvent)>,
    ) {
        let Some(v) = self.views.get_mut(view) else {
            return;
        };
        let repeat = &mut v.repeat;
        let lead = repeat.lead.take();
        let count = repeat.count;
        // `.` still needs it.
        if key.code != KeyCode::Char('.') {
            repeat.count = 0;
        }
        let Some((node, mut key)) = took.filter(|_| !before.apart) else {
            return;
        };
        let (at, keys) = self.keys_round(node);
        if let KeyCode::Char(d @ '0'..='9') = key.code
            && key.mods.is_empty()
        {
            if keys.iter().any(|a| a.action == "count") {
                let digit = u16::try_from(u32::from(d) - u32::from('0')).unwrap_or(0);
                self.views[view].repeat.count = count.saturating_mul(10).saturating_add(digit);
            }
            return;
        }
        // Keys held down merge by how fast frames are drawn, a count is
        // what was asked for.
        key.repeat = before.count;
        let lead = lead.filter(|(_, by)| *by == at).map(|(key, _)| key);
        let named = named(keys, lead.as_ref(), &key);
        if named.is_none() {
            if leads(keys, &key) {
                self.views[view].repeat.lead = Some((key, at));
                return;
            }
            // It broke a sequence off, and did nothing else.
            if lead.is_some() {
                return;
            }
        }
        let sequence = lead.filter(|_| named.is_some_and(|(_, sequence)| sequence));
        if sequence.is_none() && leads(keys, &key) {
            self.views[view].repeat.lead = Some((key, at));
        }
        let moved = named
            .and_then(|(action, _)| action.moved)
            .unwrap_or_else(|| moves(sequence.as_ref(), &key));
        if !moved {
            self.views[view].repeat.last = Some(Act {
                lead: sequence,
                key,
                by: self.tree.component_of(node).cloned(),
            });
        }
    }

    /// Whether keys in `view` are typed, or stay in an open modal. A key
    /// there answers what the modal asks, so `.` never does it again.
    fn apart(&self, view: ViewId) -> bool {
        self.top_modal(view).is_some()
            || matches!(self.key_mode(view), KeyMode::Input | KeyMode::Command)
    }

    /// Gives `act`'s keys to the containers on the focus's way that are
    /// of the component that took them, after the captures round them.
    fn do_again(&mut self, view: ViewId, act: &Act) -> Handled {
        let Some((trail, _)) = self.typing_target(view) else {
            return Handled::No;
        };
        let mut handlers = self.tree.handlers(&trail, None, |node| node.on_key());
        handlers.retain(|(id, _)| same_kind(self.tree.component_of(*id), act.by.as_ref()));
        // A disabled component takes its keys in a capture.
        let mut captures = self
            .tree
            .handlers(&trail, None, |node| node.on_key_capture());
        captures.reverse();
        for key in act.lead.iter().chain([&act.key]) {
            if self.bubble_through(&captures, key) == Handled::Yes
                || self.bubble_through(&handlers, key) == Handled::No
            {
                return Handled::No;
            }
        }
        Handled::Yes
    }

    /// The nearest component from `node` up that names its keys, and the
    /// keys, else `node` and none.
    pub(crate) fn keys_round(&self, node: NodeId) -> (NodeId, &'static [KeyAction]) {
        let mut at = Some(node);
        while let Some((id, here)) = at.and_then(|id| Some((id, self.tree.get(id)?))) {
            if let Some((_, keys)) = component_keys(here) {
                return (id, keys);
            }
            at = here.parent;
        }
        (node, &[])
    }
}

impl Tree {
    /// The component whose render made `id`.
    fn component_of(&self, id: NodeId) -> Option<&Rc<dyn AnyComponent>> {
        match &self.get(self.owner(id))?.kind {
            NodeKind::Component { component, .. } => Some(component),
            _ => None,
        }
    }
}

fn same_kind(a: Option<&Rc<dyn AnyComponent>>, b: Option<&Rc<dyn AnyComponent>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.identity() == b.identity() && a.same_function(&**b),
        _ => false,
    }
}

/// A key with nothing held, Shift aside: it's in the character.
fn plain(key: &KeyEvent) -> bool {
    key.mods.is_empty() || key.mods == Mods::SHIFT
}

fn is(name: &str, key: &KeyEvent) -> bool {
    KeyEvent::parse(name).is_ok_and(|k| k.same_key(key))
}

/// The action of `keys` that `key` does, and whether it's by a sequence
/// `lead` began, which comes first.
fn named(
    keys: &'static [KeyAction],
    lead: Option<&KeyEvent>,
    key: &KeyEvent,
) -> Option<(&'static KeyAction, bool)> {
    let find = |does: &dyn Fn(&str) -> bool| {
        keys.iter()
            .find(|action| action.keys.iter().any(|name| does(name)))
    };
    lead.and_then(|lead| {
        find(&|name| {
            name.split_once(' ')
                .is_some_and(|(head, tail)| is(head, lead) && is(tail, key))
        })
    })
    .map(|action| (action, true))
    .or_else(|| find(&|name| is(name, key)).map(|action| (action, false)))
}

/// Whether `key` begins a sequence of `keys`, the `g` of `g g`.
fn leads(keys: &[KeyAction], key: &KeyEvent) -> bool {
    keys.iter()
        .flat_map(|action| action.keys)
        .filter_map(|name| name.split_once(' '))
        .any(|(head, _)| is(head, key))
}

/// Whether `key`, after `lead` in a sequence, is a move: one of the keys
/// that move, choose, search, fold or scroll in docs/kernel/keys.md. A
/// copy, undo and redo count as moves too, as in Neovim, where `.` does
/// the last change again: after `u` it does what was undone, and a `y`
/// that answers "delete?" isn't what's done again.
fn moves(lead: Option<&KeyEvent>, key: &KeyEvent) -> bool {
    let c = match key.code {
        KeyCode::Char(c) => c,
        KeyCode::Enter | KeyCode::Delete | KeyCode::Insert | KeyCode::F(_) => return false,
        // The arrows, Home, Tab, Esc, Backspace, which goes back.
        _ => return true,
    };
    match lead.map(|lead| lead.code) {
        Some(KeyCode::Char('g')) => return c != 'x',
        Some(KeyCode::Char('z' | '[' | ']' | 'y')) => return true,
        Some(_) => return false,
        None => {}
    }
    if key.mods.contains(Mods::CTRL) {
        return matches!(
            c,
            'd' | 'u' | 'f' | 'b' | 'e' | 'n' | 'p' | 'o' | 'i' | 'v' | 'c' | 'r' | 'y' | 'z'
        );
    }
    matches!(
        c,
        'h' | 'j' | 'k' | 'l' | 'w' | 'b' | 'W' | 'B' | 'g' | 'G' | 'H' | 'M' | 'L' | 'z'
    ) || matches!(
        c,
        '0'..='9' | '^' | '$' | '{' | '}' | '[' | ']' | '(' | ')' | '%'
    ) || matches!(c, 'v' | 'V' | '/' | '?' | 'n' | 'N' | '*' | '#' | ':')
        || matches!(c, 'y' | 'Y' | 'u' | 'm' | '\'' | '.')
}
