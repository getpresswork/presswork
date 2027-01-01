//! The thread that writes unsaved texts to the disk.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

/// A copy of the texts. Without a text, it removes the file.
pub(crate) trait Kept: Send + 'static {
    fn write(&self) -> io::Result<()>;
}

/// One file, for the window and for the thread that writes after an edit.
///
/// Each copy of the texts has a number. A copy goes to the disk only while its number is the
/// newest one, so an old copy cannot replace a new one or come back after a save.
#[derive(Debug)]
pub(crate) struct Disk<C> {
    newest: AtomicU64,
    /// The number of the copy that is in the file. The lock lets only one copy go to the disk
    /// at a time.
    written: Mutex<u64>,
    waits: Mutex<Waits<C>>,
}

#[derive(Debug)]
struct Waits<C> {
    copy: Option<Numbered<C>>,
    has_writer: bool,
}

#[derive(Debug)]
pub(crate) struct Numbered<C> {
    number: u64,
    copy: C,
}

impl<C> Default for Disk<C> {
    fn default() -> Self {
        Self {
            newest: AtomicU64::default(),
            written: Mutex::default(),
            waits: Mutex::new(Waits {
                copy: None,
                has_writer: false,
            }),
        }
    }
}

impl<C: Kept> Disk<C> {
    pub(crate) fn number(&self, copy: C) -> Numbered<C> {
        Numbered {
            number: self.newest.fetch_add(1, Ordering::SeqCst) + 1,
            copy,
        }
    }

    pub(crate) fn is_written(&self) -> bool {
        *lock(&self.written) == self.newest.load(Ordering::SeqCst)
    }

    pub(crate) fn write(&self, numbered: &Numbered<C>) -> io::Result<()> {
        let mut written = lock(&self.written);
        if numbered.number != self.newest.load(Ordering::SeqCst) {
            return Ok(());
        }
        let result = numbered.copy.write();
        match &result {
            Ok(()) => *written = numbered.number,
            Err(error) => {
                tracing::warn!(%error, "The unsaved text was not kept for a recovery");
            }
        }
        result
    }

    /// Writes without a wait for the disk. If the disk is slower than the edits, it gets only
    /// the newest texts.
    pub(crate) fn write_soon(disk: &Arc<Self>, copy: C) {
        let copy = disk.number(copy);
        let mut waits = lock(&disk.waits);
        waits.copy = Some(copy);
        if waits.has_writer {
            return;
        }
        let writer = Arc::clone(disk);
        let started = thread::Builder::new()
            .name("recovery".to_owned())
            .spawn(move || {
                while let Some(copy) = writer.next_copy() {
                    // The next edit writes the text again after an error.
                    let _ = writer.write(&copy);
                }
            });
        match started {
            Ok(_) => waits.has_writer = true,
            Err(error) => tracing::error!(%error, "The thread for the recovery did not start"),
        }
    }

    fn next_copy(&self) -> Option<Numbered<C>> {
        let mut waits = lock(&self.waits);
        let copy = waits.copy.take();
        waits.has_writer = copy.is_some();
        copy
    }

    /// Waits for the thread that writes.
    #[cfg(test)]
    pub(crate) fn settle(&self) {
        while lock(&self.waits).has_writer {
            thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}
