//! Vim's keys on the shared editor's text area, for every component
//! that offers them: what a key does in normal mode and while typing.

use i3tui_kernel::{Handled, KeyCode, KeyEvent, Ref};
use i3tui_text::{Motion, TextArea};

use crate::base::is_char;
use crate::field::{is_ctrl, is_plain, press};

/// What a vim key is waiting for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pending {
    pub(crate) count: String,
    pub(crate) op: Option<char>,
    /// A search being typed after `/`.
    pub(crate) search: Option<String>,
}

impl Pending {
    pub(crate) fn times(&self) -> usize {
        self.count.parse().unwrap_or(1)
    }
}

/// A key while typing.
pub(crate) fn typing(area: &Ref<TextArea>, key: &KeyEvent, vim: bool) -> Handled {
    if is_plain(key, KeyCode::Esc) {
        if !vim {
            return Handled::No;
        }
        area.borrow_mut().normal();
        return Handled::Yes;
    }
    if is_plain(key, KeyCode::Enter) {
        area.borrow_mut().type_char('\n');
        return Handled::Yes;
    }
    let Some(p) = press(key) else {
        return Handled::No;
    };
    let typed = p.typed().is_some();
    if area.borrow_mut().editor_mut().press(p) || typed {
        Handled::Yes
    } else {
        Handled::No
    }
}

/// A key in vim's normal mode.
#[allow(clippy::too_many_lines)]
pub(crate) fn normal(area: &Ref<TextArea>, pending: &Ref<Pending>, key: &KeyEvent) -> Handled {
    let mut wait = pending.borrow_mut();
    if let Some(search) = &mut wait.search {
        match key.code {
            KeyCode::Esc => wait.search = None,
            KeyCode::Enter => {
                let pattern = wait.search.take().unwrap_or_default();
                area.borrow_mut().set_search(&pattern);
            }
            KeyCode::Backspace => {
                if search.pop().is_none() {
                    wait.search = None;
                }
            }
            KeyCode::Char(c) if !key.mods.contains(i3tui_kernel::Mods::CTRL) => {
                search.push(c);
            }
            _ => {}
        }
        return Handled::Yes;
    }
    if is_ctrl(key, 'r') {
        area.borrow_mut().redo();
        *wait = Pending::default();
        return Handled::Yes;
    }
    let motion = match key.code {
        KeyCode::Left => Some(Motion::Left),
        KeyCode::Right => Some(Motion::Right),
        KeyCode::Up => Some(Motion::Up),
        KeyCode::Down => Some(Motion::Down),
        KeyCode::Home => Some(Motion::LineStart),
        KeyCode::End => Some(Motion::LineEnd),
        _ => None,
    };
    let c = match key.code {
        KeyCode::Char(c) if !key.mods.contains(i3tui_kernel::Mods::CTRL) => c,
        _ => {
            let Some(m) = motion else {
                *wait = Pending::default();
                return Handled::No;
            };
            area.borrow_mut().motion(m, wait.times());
            *wait = Pending::default();
            return Handled::Yes;
        }
    };
    if c.is_ascii_digit() && (c != '0' || !wait.count.is_empty()) {
        wait.count.push(c);
        return Handled::Yes;
    }
    let times = wait.times();
    let counted = !wait.count.is_empty();
    let op = wait.op.take();
    let mut a = area.borrow_mut();
    let goto = |a: &mut TextArea, line: usize| {
        a.motion(Motion::Top, 1);
        if line > 1 {
            a.motion(Motion::Down, line - 1);
        }
    };
    match (op, c) {
        (Some('g'), 'g') => {
            if counted {
                goto(&mut a, times);
            } else {
                a.motion(Motion::Top, 1);
            }
        }
        (Some('d'), 'd') => a.delete_line(times),
        (Some('y'), 'y') => a.yank_line(times),
        (None, 'g' | 'd' | 'y') => {
            wait.op = Some(c);
            return Handled::Yes;
        }
        (None, 'G') => {
            if counted {
                goto(&mut a, times);
            } else {
                a.motion(Motion::Bottom, 1);
            }
        }
        (None, 'h') => a.motion(Motion::Left, times),
        (None, 'l') => a.motion(Motion::Right, times),
        (None, 'j') => a.motion(Motion::Down, times),
        (None, 'k') => a.motion(Motion::Up, times),
        (None, 'w') => a.motion(Motion::WordNext, times),
        (None, 'b') => a.motion(Motion::WordBack, times),
        (None, 'e') => a.motion(Motion::WordEnd, times),
        (None, '0') => a.motion(Motion::LineStart, 1),
        (None, '^') => a.motion(Motion::FirstChar, 1),
        (None, '$') => a.motion(Motion::LineEnd, 1),
        (None, 'i') => a.insert(),
        (None, 'a') => a.insert_after(),
        (None, 'I') => a.insert_at(false),
        (None, 'A') => a.insert_at(true),
        (None, 'o') => a.open_line(true),
        (None, 'O') => a.open_line(false),
        (None, 'x') => a.delete_char(times),
        (None, 'D') => a.delete_to_end(),
        (None, 'p') => a.put(true, times),
        (None, 'P') => a.put(false, times),
        (None, 'u') => {
            for _ in 0..times {
                a.undo();
            }
        }
        (None, 'n') => {
            a.next_match(true);
        }
        (None, 'N') => {
            a.next_match(false);
        }
        (None, '/') => {
            wait.search = Some(String::new());
        }
        _ => {
            *wait = Pending::default();
            // Letters aren't typed in normal mode, but they're still
            // keys for it.
            return if is_char(key, c) {
                Handled::Yes
            } else {
                Handled::No
            };
        }
    }
    wait.count.clear();
    Handled::Yes
}
