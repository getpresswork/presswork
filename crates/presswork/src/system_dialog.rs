//! The dialogs of the operating system, which belong to a window of Presswork.

use std::future::Future;

use iced::{Task, window};
use rfd::AsyncFileDialog;

/// Shows a dialog above `window`. The dialog then cannot go behind the window.
pub(crate) fn above<T, F>(
    window: window::Id,
    dialog: AsyncFileDialog,
    answer: impl FnOnce(AsyncFileDialog) -> F + Send + 'static,
) -> Task<T>
where
    T: Send + 'static,
    F: Future<Output = T> + Send + 'static,
{
    window::run(window, move |parent| {
        // On macOS, a dialog with a parent slides out of its title bar, which our bar replaces.
        answer(if cfg!(target_os = "macos") {
            dialog
        } else {
            dialog.set_parent(&parent)
        })
    })
    .then(Task::future)
}
