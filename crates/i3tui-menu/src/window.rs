//! The window mode, rofi's `window`: the i3 or sway windows, the one
//! picked focused. Only the seam is here: [`Windows`] is what an i3 IPC
//! client gives it, and nothing implements it yet, so `-show window`
//! says so. Wiring one in is an `impl Windows` and a line in
//! `crate::window_mode`.

use crate::mode::{Choice, Mode, Picked};

/// A window, as the window manager's tree has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// The container's id, to focus it by (`[con_id=…] focus`).
    pub id: i64,
    /// Its title.
    pub title: String,
    /// Its class or app id, shown before the title.
    pub class: String,
    /// The workspace it's on.
    pub workspace: String,
}

impl Window {
    /// How its row reads: the workspace, the class, the title.
    #[must_use]
    pub fn row(&self) -> String {
        format!("{}  {}  {}", self.workspace, self.class, self.title)
    }
}

/// What the window mode needs of the window manager.
pub trait Windows {
    /// Every window, in the tree's order.
    ///
    /// # Errors
    ///
    /// The window manager couldn't be asked.
    fn list(&mut self) -> Result<Vec<Window>, String>;

    /// Focuses the window `id`.
    ///
    /// # Errors
    ///
    /// The window manager refused it, or couldn't be asked.
    fn focus(&mut self, id: i64) -> Result<(), String>;
}

/// The window mode over a window manager `W`.
#[derive(Debug)]
pub struct WindowMode<W> {
    windows: W,
    /// What [`Mode::items`] listed, so a pick knows its window by place,
    /// two with one title told apart.
    listed: Vec<Window>,
}

impl<W: Windows> WindowMode<W> {
    /// The windows `windows` gives.
    pub const fn new(windows: W) -> Self {
        Self {
            windows,
            listed: Vec::new(),
        }
    }
}

impl<W: Windows> Mode for WindowMode<W> {
    fn name(&self) -> &str {
        "window"
    }

    fn items(&mut self) -> Result<Vec<String>, String> {
        self.listed = self.windows.list()?;
        Ok(self.listed.iter().map(Window::row).collect())
    }

    /// A row focuses its window; what's typed focuses the first window
    /// whose row is it, and is refused when none is.
    fn pick(&mut self, choice: &Choice) -> Result<Picked, String> {
        let window = match choice {
            Choice::Row { index, .. } => self.listed.get(*index),
            Choice::Typed(text) => self.listed.iter().find(|w| w.row() == *text),
        };
        let window = window.ok_or_else(|| format!("no window {:?}", choice.text()))?;
        self.windows.focus(window.id)?;
        Ok(Picked::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        focused: Vec<i64>,
    }

    impl Windows for Fake {
        fn list(&mut self) -> Result<Vec<Window>, String> {
            Ok([(1, "term"), (2, "term")]
                .map(|(id, class)| Window {
                    id,
                    title: "~".into(),
                    class: class.into(),
                    workspace: "1".into(),
                })
                .to_vec())
        }

        fn focus(&mut self, id: i64) -> Result<(), String> {
            self.focused.push(id);
            Ok(())
        }
    }

    #[test]
    fn a_pick_focuses_its_own_window_of_two_alike() {
        let mut mode = WindowMode::new(Fake::default());
        assert_eq!(mode.items().map(|rows| rows.len()), Ok(2));
        let second = Choice::Row {
            index: 1,
            text: "1  term  ~".into(),
        };
        assert_eq!(mode.pick(&second), Ok(Picked::Done));
        assert_eq!(mode.windows.focused, [2]);
        assert!(mode.pick(&Choice::Typed("nope".into())).is_err());
    }
}
