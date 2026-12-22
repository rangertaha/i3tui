//! Text a component copied, for its host to put on the system clipboard.
//! A component can't reach the clipboard itself: the terminal's (OSC 52)
//! is written by whoever draws the screen. The host provides one
//! [`Clipboard`], and takes what was copied after each event.

use std::cell::RefCell;
use std::rc::Rc;

/// Where components put text for the clipboard. Clones share it: the host
/// keeps one, and provides another with [`crate::Provider`].
#[derive(Clone, Debug, Default)]
pub struct Clipboard(Rc<RefCell<Option<String>>>);

impl Clipboard {
    /// An empty one.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks for `text` on the clipboard. A copy the host hasn't taken yet
    /// is replaced.
    pub fn copy(&self, text: impl Into<String>) {
        *self.0.borrow_mut() = Some(text.into());
    }

    /// The text last copied, once: for the host.
    #[must_use]
    pub fn take(&self) -> Option<String> {
        self.0.borrow_mut().take()
    }
}

impl PartialEq for Clipboard {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Clipboard;

    #[test]
    fn a_copy_is_taken_once_and_clones_share_it() {
        let host = Clipboard::new();
        let given = host.clone();
        given.copy("one");
        given.copy("two");
        assert_eq!(host.take().as_deref(), Some("two"));
        assert_eq!(host.take(), None);
    }
}
