//! A debug check that nothing reads a file, writes one or starts a
//! program while a frame is made. The kernel marks the thread around its
//! render and draw, and the one file reader, the one writer and the one
//! process starter ask [`check_no_io`] first. A frame that waits on a
//! disk or a program stalls every key, so in a debug build that's a
//! panic with the call's name. In a release build none of it exists.
//!
//! Do the work in a task or an effect, and keep what it gives in state.
//!
//! ```
//! use i3tui_text::render;
//!
//! assert!(!render::in_render());
//! let frame = render::Frame::enter();
//! assert_eq!(render::in_render(), cfg!(debug_assertions));
//! drop(frame);
//! assert!(!render::in_render());
//! ```

#[cfg(debug_assertions)]
thread_local! {
    static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// The first check that failed, kept for [`take_tripped`]: whoever
    /// made the frame may catch the panic and show it in place.
    static TRIPPED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The thread is making a frame while this lives. Frames nest, as a
/// kernel hosted in another's leaf does.
#[derive(Debug)]
#[must_use = "the mark goes when this is dropped"]
pub struct Frame(());

impl Frame {
    /// Marks this thread as making a frame, until the guard is dropped.
    pub fn enter() -> Self {
        #[cfg(debug_assertions)]
        DEPTH.with(|d| d.set(d.get() + 1));
        Self(())
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

/// Lifts the mark for a while: a test or a tool that means to read in a
/// frame, and knows the cost.
#[derive(Debug)]
#[must_use = "the mark comes back when this is dropped"]
pub struct Allow(#[cfg(debug_assertions)] u32);

impl Allow {
    /// Lifts the mark on this thread until the guard is dropped.
    pub fn enter() -> Self {
        #[cfg(debug_assertions)]
        return Self(DEPTH.with(|d| d.replace(0)));
        #[cfg(not(debug_assertions))]
        Self()
    }
}

impl Drop for Allow {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        DEPTH.with(|d| d.set(self.0));
    }
}

/// Whether this thread is making a frame. Always false in a release
/// build.
#[must_use]
#[inline]
pub fn in_render() -> bool {
    #[cfg(debug_assertions)]
    return DEPTH.with(|d| d.get() > 0);
    #[cfg(not(debug_assertions))]
    false
}

/// Checks this thread isn't making a frame. `what` is the call, as the
/// panic says it.
///
/// # Panics
///
/// In a debug build, when this thread is making a frame.
#[inline]
#[track_caller]
pub fn check_no_io(what: &str) {
    #[cfg(debug_assertions)]
    if in_render() {
        let message = format!(
            "{what} while a frame is made: do it in a task or an effect, not in render or draw"
        );
        TRIPPED.with(|t| {
            t.borrow_mut().get_or_insert_with(|| message.clone());
        });
        panic!("{message}");
    }
    #[cfg(not(debug_assertions))]
    let _ = what;
}

/// The message of a check that failed on this thread since this was last
/// asked, if one did. A frame that catches panics asks once it's done,
/// so a caught one still fails it. Always none in a release build.
#[must_use]
pub fn take_tripped() -> Option<String> {
    #[cfg(debug_assertions)]
    return TRIPPED.with(|t| t.borrow_mut().take());
    #[cfg(not(debug_assertions))]
    None
}

#[cfg(test)]
mod tests {
    use super::{Allow, Frame, check_no_io, in_render};

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a read while a frame is made")]
    fn io_in_a_frame_panics() {
        let _frame = Frame::enter();
        let caught = std::panic::catch_unwind(|| check_no_io("a read"));
        assert!(super::take_tripped().is_some());
        assert!(super::take_tripped().is_none());
        if let Err(panic) = caught {
            std::panic::resume_unwind(panic);
        }
    }

    #[test]
    fn frames_nest_and_allow_lifts_them() {
        let outer = Frame::enter();
        let inner = Frame::enter();
        drop(inner);
        assert_eq!(in_render(), cfg!(debug_assertions));
        {
            let _allow = Allow::enter();
            assert!(!in_render());
            check_no_io("a read");
        }
        assert_eq!(in_render(), cfg!(debug_assertions));
        drop(outer);
        assert!(!in_render());
    }
}
