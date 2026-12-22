//! Tiling: the whole tiling, its workspaces, panes and chrome, as a
//! component to put anywhere in a tree: beside a sidebar, in a tab, in a
//! card. It draws in the area it is given, takes the keys while it has
//! the focus, and the mouse over it; what it asks of the application
//! comes out as [`Effect`]s, as from [`Manager::update`].
//!
//! ```no_run
//! # use std::{cell::RefCell, rc::Rc};
//! # use i3tui_tiles::{Manager, Tiling};
//! # fn tree(manager: Manager) -> i3tui_kernel::Element {
//! let manager = Rc::new(RefCell::new(manager));
//! Tiling::new(manager.clone())
//!     .on_effect(|effect| {
//!         let _ = effect;
//!     })
//!     .into()
//! # }
//! ```

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use i3tui_kernel::{
    Canvas, Cx, Draw, DrawCx, Element, Handled, KeyCode, KeyEvent, Limits, Mods, MouseButton,
    MouseEvent, MouseKind, Size, component, leaf,
};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event as term;
use ratatui::layout::Rect;

use crate::app::App;
use crate::manager::{Effect, Event, Manager};

/// What it does with what the manager asks of the application.
type OnEffect<A> = Rc<dyn Fn(Effect<A>)>;

/// The tiling as a component. The manager is shared: the application
/// keeps it, to save its session, set its theme, open panes.
pub struct Tiling<A: App> {
    manager: Rc<RefCell<Manager<A>>>,
    on_effect: Option<OnEffect<A>>,
    autofocus: bool,
}

impl<A: App> Clone for Tiling<A> {
    fn clone(&self) -> Self {
        Self {
            manager: Rc::clone(&self.manager),
            on_effect: self.on_effect.clone(),
            autofocus: self.autofocus,
        }
    }
}

impl<A: App> PartialEq for Tiling<A> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.manager, &other.manager)
            && self.autofocus == other.autofocus
            && match (&self.on_effect, &other.on_effect) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl<A: App> Tiling<A> {
    /// The tiling `manager` keeps.
    #[must_use]
    pub fn new(manager: Rc<RefCell<Manager<A>>>) -> Self {
        Self {
            manager,
            on_effect: None,
            autofocus: false,
        }
    }

    /// Takes the focus as it first shows, as the whole screen's tiling
    /// does.
    #[must_use]
    pub const fn autofocus(mut self, on: bool) -> Self {
        self.autofocus = on;
        self
    }

    /// Runs `f` on each thing the manager asks of the application: exit,
    /// a host command, text copied, a URL to open.
    #[must_use]
    pub fn on_effect(mut self, f: impl Fn(Effect<A>) + 'static) -> Self {
        self.on_effect = Some(Rc::new(f));
        self
    }
}

impl<A: App + 'static> From<Tiling<A>> for Element {
    fn from(tiling: Tiling<A>) -> Self {
        component(tiling_view::<A>, tiling)
    }
}

/// Hands the manager `event` and what it asks on to the application.
fn feed<A: App>(tiling: &Tiling<A>, event: Event) {
    let effects = match tiling.manager.try_borrow_mut() {
        Ok(mut manager) => manager.update(event),
        Err(_) => return,
    };
    send(tiling, effects);
}

fn send<A: App>(tiling: &Tiling<A>, effects: Vec<Effect<A>>) {
    if let Some(f) = &tiling.on_effect {
        for effect in effects {
            f(effect);
        }
    }
}

fn tiling_view<A: App + 'static>(cx: &mut Cx, tiling: &Tiling<A>) -> Element {
    // Fast while something moves, else a slow look for what panes did on
    // their own (output come, a timer due).
    let animating = tiling
        .manager
        .try_borrow()
        .is_ok_and(|manager| manager.animating());
    let fast = cx.use_tick_when(Duration::from_millis(16), animating);
    let slow = cx.use_tick_when(Duration::from_millis(100), !animating);
    let ticked = tiling
        .manager
        .try_borrow_mut()
        .map(|mut manager| manager.tick().1)
        .unwrap_or_default();
    send(tiling, ticked);
    let focus = cx.focus_asker();
    cx.use_effect(tiling.autofocus, move |on: &bool| {
        if *on {
            focus.request();
        }
    });
    let focused = cx.use_focus_holds();
    let (keys, mice, pastes) = (tiling.clone(), tiling.clone(), tiling.clone());
    leaf(Drawn {
        manager: Rc::clone(&tiling.manager),
        focused,
        frame: fast.max(slow),
    })
    .focusable(true)
    .on_key(move |key| {
        feed(&keys, Event::Key(crossterm_key(key)));
        Handled::Yes
    })
    .on_mouse(move |mouse| match crossterm_mouse(mouse, mouse.area) {
        Some(mouse) => {
            feed(&mice, Event::Mouse(mouse));
            Handled::Yes
        }
        None => Handled::No,
    })
    .on_paste(move |text| {
        feed(&pastes, Event::Paste(text.to_owned()));
        Handled::Yes
    })
}

/// The manager's drawing, copied in where the tree placed it.
struct Drawn<A: App> {
    manager: Rc<RefCell<Manager<A>>>,
    focused: bool,
    /// Changes each tick, so each draws again.
    frame: Duration,
}

impl<A: App> Clone for Drawn<A> {
    fn clone(&self) -> Self {
        Self {
            manager: Rc::clone(&self.manager),
            focused: self.focused,
            frame: self.frame,
        }
    }
}

impl<A: App> PartialEq for Drawn<A> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.manager, &other.manager)
            && self.focused == other.focused
            && self.frame == other.frame
    }
}

impl<A: App> Draw for Drawn<A> {
    fn draw(&self, c: &mut Canvas<'_>, _: &DrawCx) {
        let area = c.area();
        let Ok(mut manager) = self.manager.try_borrow_mut() else {
            return;
        };
        // Drawn from the origin: its hit areas and the mouse agree.
        let mut screen = Buffer::empty(Rect::new(0, 0, area.width, area.height));
        let cursor = manager.render(screen.area, &mut screen);
        let shape = manager.cursor_shape();
        drop(manager);
        c.copy((0, 0), &screen);
        if let (true, Some(cursor)) = (self.focused, cursor) {
            c.cursor_at((cursor.x, cursor.y), shape);
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(limits.max)
    }
}

/// The kernel's key as the terminal's, which the manager reads.
fn crossterm_key(key: &KeyEvent) -> term::KeyEvent {
    let code = match key.code {
        KeyCode::Char(c) => term::KeyCode::Char(c),
        KeyCode::Enter => term::KeyCode::Enter,
        KeyCode::Esc => term::KeyCode::Esc,
        KeyCode::Tab => term::KeyCode::Tab,
        KeyCode::BackTab => term::KeyCode::BackTab,
        KeyCode::Backspace => term::KeyCode::Backspace,
        KeyCode::Delete => term::KeyCode::Delete,
        KeyCode::Up => term::KeyCode::Up,
        KeyCode::Down => term::KeyCode::Down,
        KeyCode::Left => term::KeyCode::Left,
        KeyCode::Right => term::KeyCode::Right,
        KeyCode::Home => term::KeyCode::Home,
        KeyCode::End => term::KeyCode::End,
        KeyCode::PageUp => term::KeyCode::PageUp,
        KeyCode::PageDown => term::KeyCode::PageDown,
        KeyCode::Insert => term::KeyCode::Insert,
        KeyCode::F(n) => term::KeyCode::F(n),
    };
    term::KeyEvent::new(code, modifiers(key.mods))
}

fn modifiers(mods: Mods) -> term::KeyModifiers {
    let mut held = term::KeyModifiers::NONE;
    for (from, to) in [
        (Mods::SHIFT, term::KeyModifiers::SHIFT),
        (Mods::CTRL, term::KeyModifiers::CONTROL),
        (Mods::ALT, term::KeyModifiers::ALT),
        (Mods::SUPER, term::KeyModifiers::SUPER),
    ] {
        if mods.contains(from) {
            held |= to;
        }
    }
    held
}

/// The kernel's mouse event as the terminal's, from the corner of
/// `area`, the tiling's on screen; none off it.
fn crossterm_mouse(mouse: &MouseEvent, area: Rect) -> Option<term::MouseEvent> {
    if !area.contains(ratatui::layout::Position::new(mouse.x, mouse.y)) {
        return None;
    }
    let button = match mouse.button {
        MouseButton::Left => term::MouseButton::Left,
        MouseButton::Right => term::MouseButton::Right,
        MouseButton::Middle => term::MouseButton::Middle,
    };
    let kind = match mouse.kind {
        MouseKind::Down => term::MouseEventKind::Down(button),
        MouseKind::Up => term::MouseEventKind::Up(button),
        MouseKind::Drag => term::MouseEventKind::Drag(button),
        MouseKind::Move => term::MouseEventKind::Moved,
        MouseKind::ScrollUp => term::MouseEventKind::ScrollUp,
        MouseKind::ScrollDown => term::MouseEventKind::ScrollDown,
    };
    Some(term::MouseEvent {
        kind,
        column: mouse.x - area.x,
        row: mouse.y - area.y,
        modifiers: modifiers(mouse.mods),
    })
}
