//! A build that runs no programs, or not on Unix, runs none as root:
//! [`Askpass::new`] says so, and the Terminal shows it.

use std::io;
use std::path::Path;

/// Never made.
pub(crate) struct Askpass;

#[allow(clippy::unused_self, reason = "the same methods as the real one")]
impl Askpass {
    /// Refused: this build runs no programs as root.
    pub(crate) fn new(_asked: impl Fn() + Send + 'static) -> io::Result<Self> {
        Err(io::Error::other("this build runs no programs as root"))
    }

    pub(crate) fn script(&self) -> &Path {
        Path::new("")
    }

    pub(crate) fn answer(&self, password: &mut String) {
        password.clear();
    }

    pub(crate) fn refuse(&self) {}
}
