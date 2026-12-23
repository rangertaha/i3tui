//! A program a component asked to run on the terminal, such as an editor,
//! for its host to run. The host leaves the screen to it, waits for it to
//! end, takes the screen back, and says how it went. The host provides
//! one [`HandOver`], and takes what was asked for after each draw.

use std::cell::RefCell;
use std::rc::Rc;

use crate::Callback;

/// A program to run on the terminal, and who to tell once it ends.
#[derive(Clone, Debug)]
pub struct Asked {
    /// The program and its arguments.
    pub command: Vec<String>,
    /// Told once it has ended: `Err` with why, if it couldn't run or
    /// ended badly.
    pub done: Callback<Result<(), String>>,
}

/// Where components ask for a program on the terminal. Clones share it:
/// the host keeps one, and provides another with [`crate::Provider`].
#[derive(Clone, Debug, Default)]
pub struct HandOver(Rc<RefCell<Option<Asked>>>);

impl HandOver {
    /// An empty one.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks for `command` on the terminal, and `done` told how it went.
    /// One the host hasn't taken yet is replaced, and never told.
    pub fn run(&self, command: Vec<String>, done: impl Fn(Result<(), String>) + 'static) {
        *self.0.borrow_mut() = Some(Asked {
            command,
            done: Callback::new(done),
        });
    }

    /// The program last asked for, once: for the host.
    #[must_use]
    pub fn take(&self) -> Option<Asked> {
        self.0.borrow_mut().take()
    }
}

impl PartialEq for HandOver {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::HandOver;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn the_host_takes_it_once_and_tells_how_it_went() {
        let host = HandOver::new();
        let asking = host.clone();
        let told = Rc::new(RefCell::new(None));
        let seen = Rc::clone(&told);
        asking.run(vec!["nvim".into(), "/tmp/x".into()], move |r| {
            *seen.borrow_mut() = Some(r);
        });
        let Some(asked) = host.take() else {
            panic!("nothing asked for");
        };
        assert_eq!(asked.command, ["nvim", "/tmp/x"]);
        assert!(host.take().is_none());
        asked.done.call(Ok(()));
        assert_eq!(*told.borrow(), Some(Ok(())));
    }
}
