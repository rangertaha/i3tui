//! A URL a component asked to open, for its host to hand the system's
//! browser. A component can't start a browser itself: the host runs
//! the opener, and only for the URLs it lets through. The host provides
//! one [`Browser`], and takes what was asked for after each event.

use std::cell::RefCell;
use std::rc::Rc;

/// Where components put a URL for the system's browser. Clones share it:
/// the host keeps one, and provides another with [`crate::Provider`].
#[derive(Clone, Debug, Default)]
pub struct Browser(Rc<RefCell<Option<String>>>);

impl Browser {
    /// An empty one.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks for `url` in the system's browser. A URL the host hasn't
    /// taken yet is replaced.
    pub fn open(&self, url: impl Into<String>) {
        *self.0.borrow_mut() = Some(url.into());
    }

    /// The URL last asked for, once: for the host.
    #[must_use]
    pub fn take(&self) -> Option<String> {
        self.0.borrow_mut().take()
    }
}

impl PartialEq for Browser {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Browser;

    #[test]
    fn a_url_is_taken_once_and_clones_share_it() {
        let host = Browser::new();
        let given = host.clone();
        given.open("https://example.com/a");
        given.open("https://example.com/b");
        assert_eq!(host.take().as_deref(), Some("https://example.com/b"));
        assert_eq!(host.take(), None);
    }
}
