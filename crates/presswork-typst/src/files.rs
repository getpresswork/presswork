use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use typst::diag::{FileError, FileResult};
use typst::foundations::Bytes;
use typst::syntax::{FileId, Source};

const MOST_UNUSED: usize = 10;

/// The files as one compilation and its analysis see them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Files(Arc<Snapshot>);

#[derive(Debug, Default)]
struct Snapshot {
    known: HashMap<FileId, Known>,
    slots: Mutex<HashMap<FileId, Arc<Slot>>>,
    states: Mutex<HashMap<PathBuf, State>>,
    missing: Mutex<Vec<PathBuf>>,
}

/// The length and the time of a file on the disk, or `None` if there is no file.
type State = Option<(u64, SystemTime)>;

fn state_of(path: &Path) -> State {
    let data = std::fs::metadata(path).ok()?;
    Some((data.len(), data.modified().ok()?))
}

#[derive(Debug, Clone)]
struct Known {
    bytes: Bytes,
    source: Option<Source>,
    unused: usize,
}

#[derive(Debug, Default)]
struct Slot {
    bytes: OnceLock<FileResult<Bytes>>,
    source: OnceLock<FileResult<Source>>,
}

impl Files {
    pub(crate) fn bytes(
        &self,
        id: FileId,
        read: impl FnOnce() -> FileResult<Vec<u8>>,
    ) -> FileResult<Bytes> {
        let slot = self.slot(id);
        slot.bytes
            .get_or_init(|| {
                let bytes = read()?;
                Ok(match self.0.known.get(&id) {
                    Some(known) if known.bytes.as_slice() == bytes => known.bytes.clone(),
                    _ => Bytes::new(bytes),
                })
            })
            .clone()
    }

    pub(crate) fn source(
        &self,
        id: FileId,
        read: impl FnOnce() -> FileResult<Vec<u8>>,
    ) -> FileResult<Source> {
        let slot = self.slot(id);
        slot.source
            .get_or_init(|| {
                let bytes = self.bytes(id, read)?;
                let known = self.0.known.get(&id);
                if let Some(source) = known.and_then(|known| known.source.as_ref())
                    && source.text().as_bytes() == bytes.as_slice()
                {
                    return Ok(source.clone());
                }
                let text = str::from_utf8(&bytes).map_err(|_| FileError::InvalidUtf8)?;
                Ok(Source::new(id, text.to_owned()))
            })
            .clone()
    }

    pub(crate) fn used(&self) -> Vec<FileId> {
        self.slots().keys().copied().collect()
    }

    pub(crate) fn has_read(&self, id: FileId, text: &str) -> bool {
        self.slots().get(&id).is_some_and(|slot| {
            matches!(slot.bytes.get(), Some(Ok(bytes)) if bytes.as_slice() == text.as_bytes())
        })
    }

    /// The files that the compilation did not get, because their package is not there.
    pub(crate) fn without_package(&self) -> Vec<FileId> {
        self.slots()
            .iter()
            .filter(|(_, slot)| matches!(slot.bytes.get(), Some(Err(FileError::Package(_)))))
            .map(|(&id, _)| id)
            .collect()
    }

    /// Keeps the state of a file directly before the compilation reads it.
    pub(crate) fn will_read(&self, path: &Path) {
        let mut states = self.0.states.lock().unwrap_or_else(PoisonError::into_inner);
        states
            .entry(path.to_path_buf())
            .or_insert_with(|| state_of(path));
    }

    /// Keeps that the compilation looked for a folder and did not find it.
    pub(crate) fn did_not_find(&self, folder: PathBuf) {
        let mut missing = self.missing();
        if !missing.contains(&folder) {
            missing.push(folder);
        }
    }

    /// Whether the compilation did not find a folder.
    pub(crate) fn has_missing_folders(&self) -> bool {
        !self.missing().is_empty()
    }

    fn missing(&self) -> std::sync::MutexGuard<'_, Vec<PathBuf>> {
        self.0
            .missing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a file that the compilation read is different on the disk now, or a
    /// folder that it did not find is there now.
    pub(crate) fn are_old(&self) -> bool {
        let states = self.0.states.lock().unwrap_or_else(PoisonError::into_inner);
        states.iter().any(|(path, state)| state_of(path) != *state)
            || self.missing().iter().any(|folder| folder.is_dir())
    }

    pub(crate) fn read_again(&self) -> Self {
        let mut known: HashMap<FileId, Known> = self
            .0
            .known
            .iter()
            .filter(|(_, known)| known.unused < MOST_UNUSED)
            .map(|(&id, known)| {
                let unused = known.unused + 1;
                (
                    id,
                    Known {
                        unused,
                        ..known.clone()
                    },
                )
            })
            .collect();
        for (&id, slot) in &*self.slots() {
            let Some(Ok(bytes)) = slot.bytes.get() else {
                continue;
            };
            let source = match slot.source.get() {
                Some(source) => source.clone().ok(),
                None => known.remove(&id).and_then(|known| known.source),
            };
            let bytes = bytes.clone();
            known.insert(
                id,
                Known {
                    bytes,
                    source,
                    unused: 0,
                },
            );
        }
        Self(Arc::new(Snapshot {
            known,
            slots: Mutex::default(),
            states: Mutex::default(),
            missing: Mutex::default(),
        }))
    }

    fn slot(&self, id: FileId) -> Arc<Slot> {
        Arc::clone(self.slots().entry(id).or_default())
    }

    fn slots(&self) -> std::sync::MutexGuard<'_, HashMap<FileId, Arc<Slot>>> {
        self.0.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::Path;

    use super::*;
    use crate::world::file_id;

    fn id() -> FileId {
        file_id(Path::new("chapter.typ")).unwrap()
    }

    fn text(files: &Files, text: &str) -> Source {
        files.source(id(), || Ok(text.into())).unwrap()
    }

    fn same(one: &Source, other: &Source) -> bool {
        std::ptr::eq(one.text(), other.text())
    }

    #[test]
    fn a_compilation_reads_a_file_one_time() {
        let files = Files::default();
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            Ok(b"Text.".to_vec())
        };

        let first = files.source(id(), read).unwrap();
        let second = files.clone().source(id(), read).unwrap();
        let bytes = files.bytes(id(), read).unwrap();

        assert_eq!(reads.get(), 1);
        assert!(same(&first, &second));
        assert_eq!(bytes.as_slice(), b"Text.");
    }

    #[test]
    fn a_file_without_a_change_keeps_its_parsed_text() {
        let files = Files::default();
        let first = text(&files, "Text.");

        let files = files.read_again();

        assert!(same(&first, &text(&files, "Text.")));
    }

    #[test]
    fn a_change_with_the_same_length_gives_the_new_text() {
        let files = Files::default();
        text(&files, "Old text.");
        let files = files.read_again();

        assert_eq!(text(&files, "New text.").text(), "New text.");
        assert_eq!(
            files.bytes(id(), || Ok(Vec::new())).unwrap().as_slice(),
            b"New text."
        );
    }

    #[test]
    fn a_file_that_was_missing_is_read_again_in_the_next_compilation() {
        let files = Files::default();
        let missing = || Err(FileError::NotFound("chapter.typ".into()));
        assert!(files.source(id(), missing).is_err());
        assert!(files.source(id(), || Ok(b"Text.".to_vec())).is_err());

        let files = files.read_again();

        assert_eq!(text(&files, "Text.").text(), "Text.");
    }

    #[test]
    fn a_file_with_wrong_characters_gives_bytes_but_no_text() {
        let files = Files::default();
        let read = || Ok(vec![0xff, 0xfe]);

        assert_eq!(files.source(id(), read).err(), Some(FileError::InvalidUtf8));
        assert_eq!(files.bytes(id(), read).unwrap().len(), 2);
    }

    #[test]
    fn a_file_that_no_compilation_uses_goes_away_after_some_time() {
        let mut files = Files::default();
        let first = text(&files, "Text.");
        for _ in 0..=MOST_UNUSED {
            files = files.read_again();
        }
        assert!(same(&first, &text(&files, "Text.")));

        for _ in 0..MOST_UNUSED + 2 {
            files = files.read_again();
        }

        assert!(!same(&first, &text(&files, "Text.")));
    }

    #[test]
    fn a_change_on_the_disk_makes_the_files_old() {
        let folder = tempfile::tempdir().unwrap();
        let picture = folder.path().join("picture.svg");
        std::fs::write(&picture, "one").unwrap();
        let files = Files::default();
        files.will_read(&picture);
        assert!(!files.are_old());

        std::fs::write(&picture, "three").unwrap();

        assert!(files.are_old());
        assert!(!files.read_again().are_old());
    }

    #[test]
    fn a_missing_file_that_comes_makes_the_files_old() {
        let folder = tempfile::tempdir().unwrap();
        let chapter = folder.path().join("chapter.typ");
        let files = Files::default();
        files.will_read(&chapter);
        assert!(!files.are_old());

        std::fs::write(&chapter, "Text.").unwrap();

        assert!(files.are_old());
    }

    #[test]
    fn a_text_that_only_its_bytes_need_keeps_its_parsed_text() {
        let files = Files::default();
        let first = text(&files, "Text.");
        let files = files.read_again();
        files.bytes(id(), || Ok(b"Text.".to_vec())).unwrap();

        let files = files.read_again();

        assert!(same(&first, &text(&files, "Text.")));
    }
}
