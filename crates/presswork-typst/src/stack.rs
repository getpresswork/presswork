//! The stack of the threads that typeset.
//!
//! Typst goes through the levels of a document with recursion, and each `#set` or
//! `#show` rule adds a level. A text with thousands of rules needs more than the
//! 2 MB that a thread usually has, and an overflow ends the process.

use std::sync::Once;
use std::thread::Builder;

/// Typst accepts at most 5,000 rules at one place, and they fit into this stack.
/// The operating system gives memory only for the part that a thread uses.
const STACK_SIZE: usize = 64 * 1024 * 1024;

/// A thread that can typeset a document with many levels.
pub fn thread(name: &str) -> Builder {
    Builder::new().name(name.to_owned()).stack_size(STACK_SIZE)
}

/// Typesets with a large stack, also if the thread has a small one.
pub(crate) fn with_stack<R>(work: impl FnOnce() -> R) -> R {
    prepare_workers();
    stacker::maybe_grow(STACK_SIZE / 2, STACK_SIZE, work)
}

/// Typst lays out the parts of a document in the threads of `rayon`.
fn prepare_workers() {
    static WORKERS: Once = Once::new();
    WORKERS.call_once(|| {
        // If the threads run already, they keep their stack.
        let _ = rayon::ThreadPoolBuilder::new()
            .stack_size(STACK_SIZE)
            .build_global();
    });
}
