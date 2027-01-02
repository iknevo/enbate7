//! Keeps a panic inside the TinyASR library to the run it happened in, and
//! what it says out of the log: a message about a piece of text can quote that
//! text, which here is what somebody said.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, PanicHookInfo, catch_unwind};

/// The name the library gives its own threads (`vendor/tinyasr/src/par.rs`). A
/// panic on one is raised again, without its message, on the thread that asked.
const WORKER: &str = "tinyasr";

thread_local! {
    /// Whether this thread is inside [`guarded`].
    static GUARDED: Cell<bool> = const { Cell::new(false) };
}

/// The library panicked.
#[derive(Debug)]
pub(crate) struct Stopped;

impl std::fmt::Display for Stopped {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("TinyASR stopped unexpectedly")
    }
}

impl std::error::Error for Stopped {}

/// Runs `work`, which calls the library, and turns a panic into an error. What
/// `work` changes may be half done after one, so the caller must not go on
/// using it.
pub(crate) fn guarded<R>(work: impl FnOnce() -> R) -> Result<R, Stopped> {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            GUARDED.set(self.0);
        }
    }
    let _restore = Restore(GUARDED.replace(true));
    catch_unwind(AssertUnwindSafe(work)).map_err(|_| Stopped)
}

/// What the log says instead of the panic's own message, when it came from the
/// library: only where it happened. None for any other panic.
pub(crate) fn log_line(panic: &PanicHookInfo<'_>) -> Option<String> {
    let ours = GUARDED.get() || std::thread::current().name() == Some(WORKER);
    ours.then(|| match panic.location() {
        Some(at) => format!("TinyASR panicked at {}:{}", at.file(), at.line()),
        None => "TinyASR panicked".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_an_error_and_the_next_call_works() {
        let error = guarded(|| panic!("what somebody said")).unwrap_err();
        assert_eq!(error.to_string(), "TinyASR stopped unexpectedly");
        assert!(!GUARDED.get());
        assert_eq!(guarded(|| 7).unwrap(), 7);
        assert!(!GUARDED.get());
    }

    #[test]
    fn the_librarys_threads_have_the_name_the_log_looks_for() {
        let source = include_str!("../../../vendor/tinyasr/src/par.rs");
        assert!(source.contains(&format!(".name({WORKER:?}.into())")));
    }
}
