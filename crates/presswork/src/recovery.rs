use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use presswork_editor::Editor;
use presswork_project::{read_kept_list, write_kept};
use presswork_text::Suggestion;
use serde::{Deserialize, Serialize};

use crate::sidecar::Sidecar;

const FILE: &str = ".presswork/recovery.json";
pub(crate) const PAUSE: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub(crate) struct Recovery {
    kept: Vec<(PathBuf, u64, u64)>,
    problem: Option<io::ErrorKind>,
    edit: (u64, u64),
    disk: Arc<Disk>,
}

/// The recovery file, for the window and for the thread that writes after an edit.
///
/// Each copy of the texts has a number. A copy goes to the disk only while its number is the
/// newest one, so an old copy cannot replace a new one or come back after a save.
#[derive(Debug, Default)]
struct Disk {
    newest: AtomicU64,
    /// The number of the copy that is in the file. The lock lets only one copy go to the disk
    /// at a time.
    written: Mutex<u64>,
    waits: Mutex<Waits>,
}

#[derive(Debug, Default)]
struct Waits {
    copy: Option<Copy>,
    has_writer: bool,
}

#[derive(Debug)]
struct Copy {
    number: u64,
    root: PathBuf,
    files: Vec<Unsaved>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unsaved {
    pub(crate) file: PathBuf,
    pub(crate) text: Arc<str>,
    pub(crate) suggestions: Vec<Suggestion>,
}

#[derive(Serialize, Deserialize)]
struct Record {
    file: PathBuf,
    content: Sidecar,
}

impl Recovery {
    pub(crate) fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    pub(crate) fn sees_edit(&mut self, editor: &Editor) -> bool {
        let edit = (editor.id(), editor.revision());
        std::mem::replace(&mut self.edit, edit) != edit
    }

    /// Keeps the texts without a wait for the disk. If the disk is slower than the edits, it
    /// gets only the newest texts.
    pub(crate) fn keep_soon(&mut self, root: &Path, files: &[(&Path, &Editor)]) {
        self.kept = marks(files);
        self.problem = None;
        Disk::write_soon(
            &self.disk,
            Copy {
                number: self.disk.next(),
                root: root.to_path_buf(),
                files: unsaved(files),
            },
        );
    }

    /// Keeps the texts now. Gives `true` if they are on the disk.
    pub(crate) fn keep(&mut self, root: &Path, files: &[(&Path, &Editor)]) -> bool {
        let marks = marks(files);
        if self.kept == marks && self.problem.is_none() && self.disk.is_written() {
            return true;
        }
        self.kept = marks;
        let copy = Copy {
            number: self.disk.next(),
            root: root.to_path_buf(),
            files: unsaved(files),
        };
        let written = self.disk.write(&copy);
        self.problem = written.err().map(|error| error.kind());
        self.problem.is_none()
    }

    pub(crate) fn problem(&self) -> Option<io::Error> {
        self.problem.map(io::Error::from)
    }

    pub(crate) fn forget(&mut self, root: &Path) {
        self.keep(root, &[]);
    }
}

#[cfg(test)]
impl Recovery {
    /// Waits for the thread that writes.
    pub(crate) fn settle(&self) {
        while lock(&self.disk.waits).has_writer {
            thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Disk {
    fn next(&self) -> u64 {
        self.newest.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is_written(&self) -> bool {
        *lock(&self.written) == self.newest.load(Ordering::SeqCst)
    }

    fn write(&self, copy: &Copy) -> io::Result<()> {
        let mut written = lock(&self.written);
        if copy.number != self.newest.load(Ordering::SeqCst) {
            return Ok(());
        }
        let result = if copy.files.is_empty() {
            remove(&copy.root)
        } else {
            write(&copy.root, &copy.files)
        };
        match &result {
            Ok(()) => *written = copy.number,
            Err(error) => {
                tracing::warn!(%error, "The unsaved text was not kept for a recovery");
            }
        }
        result
    }

    fn write_soon(disk: &Arc<Self>, copy: Copy) {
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
                    // The next tick of the window writes the text again after an error.
                    let _ = writer.write(&copy);
                }
            });
        match started {
            Ok(_) => waits.has_writer = true,
            Err(error) => tracing::error!(%error, "The thread for the recovery did not start"),
        }
    }

    fn next_copy(&self) -> Option<Copy> {
        let mut waits = lock(&self.waits);
        let copy = waits.copy.take();
        waits.has_writer = copy.is_some();
        copy
    }
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn marks(files: &[(&Path, &Editor)]) -> Vec<(PathBuf, u64, u64)> {
    files
        .iter()
        .map(|(file, editor)| (file.to_path_buf(), editor.id(), editor.revision()))
        .collect()
}

fn unsaved(files: &[(&Path, &Editor)]) -> Vec<Unsaved> {
    files
        .iter()
        .map(|(file, editor)| Unsaved {
            file: file.to_path_buf(),
            text: editor.document().buffer().text(),
            suggestions: editor.document().suggestions().to_vec(),
        })
        .collect()
}

pub(crate) fn load(root: &Path) -> Vec<Unsaved> {
    read_kept_list::<Record>(&root.join(FILE))
        .into_iter()
        .filter(|record| is_inside(&record.file))
        .filter_map(|record| {
            let (text, suggestions) = record.content.open()?;
            Some(Unsaved {
                file: record.file,
                text: text.into(),
                suggestions,
            })
        })
        .collect()
}

fn is_inside(file: &Path) -> bool {
    file.components()
        .all(|part| matches!(part, Component::Normal(_)))
}

fn write(root: &Path, files: &[Unsaved]) -> io::Result<()> {
    let records: Vec<Record> = files
        .iter()
        .map(|unsaved| Record {
            file: unsaved.file.clone(),
            content: Sidecar::new(&unsaved.text, &unsaved.suggestions),
        })
        .collect();
    let file = root.join(FILE);
    // A copy that comes late must not make the folder of a deleted project again.
    if let Some(folder) = file.parent()
        && let Err(error) = fs::create_dir(folder)
        && error.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(error);
    }
    write_kept(&file, &records)
}

fn remove(root: &Path) -> io::Result<()> {
    match fs::remove_file(root.join(FILE)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use presswork_text::{Position, SuggestionKind};

    use super::*;

    fn unsaved(file: &str, text: &str) -> Unsaved {
        Unsaved {
            file: PathBuf::from(file),
            text: text.into(),
            suggestions: Vec::new(),
        }
    }

    #[test]
    fn the_unsaved_texts_come_back_with_their_suggestions() {
        let folder = tempfile::tempdir().unwrap();
        let suggestion = Suggestion {
            kind: SuggestionKind::Insertion,
            range: Position::new(0)..Position::new(5),
            author: "Ann".to_owned(),
            time: 1_763_700_000,
        };
        let main = Editor::with_suggestions("Late. = Book", vec![suggestion.clone()]);
        let chapter = Editor::new("= One");

        Recovery::default().keep(
            folder.path(),
            &[
                (Path::new("main.typ"), &main),
                (Path::new("chapters/one.typ"), &chapter),
            ],
        );

        assert_eq!(
            load(folder.path()),
            [
                Unsaved {
                    suggestions: vec![suggestion],
                    ..unsaved("main.typ", "Late. = Book")
                },
                unsaved("chapters/one.typ", "= One"),
            ]
        );
    }

    fn insert(editor: &mut Editor, text: &str) {
        editor
            .perform(
                presswork_editor::Action::Insert(text.to_owned()),
                std::time::Instant::now(),
            )
            .unwrap();
    }

    #[test]
    fn the_newest_text_of_quick_edits_goes_to_the_disk() {
        let folder = tempfile::tempdir().unwrap();
        let mut editor = Editor::new("");
        let mut recovery = Recovery::default();

        for _ in 0..50 {
            insert(&mut editor, "ink ");
            recovery.keep_soon(folder.path(), &[(Path::new("main.typ"), &editor)]);
        }

        recovery.settle();
        assert_eq!(
            load(folder.path()),
            [unsaved("main.typ", &"ink ".repeat(50))]
        );
    }

    #[test]
    fn a_copy_that_comes_late_does_not_come_back_after_a_save() {
        let folder = tempfile::tempdir().unwrap();
        let editor = Editor::new("= Book");
        let files = [(Path::new("main.typ"), &editor)];
        let mut recovery = Recovery::default();
        let late = Copy {
            number: recovery.disk.next(),
            root: folder.path().to_path_buf(),
            files: super::unsaved(&files),
        };
        recovery.forget(folder.path());

        recovery.disk.write(&late).unwrap();

        assert_eq!(load(folder.path()), []);
        assert!(recovery.is_empty());
    }

    #[test]
    fn a_save_waits_for_the_copy_that_the_disk_does_not_have() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(".presswork"), "").unwrap();
        let editor = Editor::new("= Book");
        let files = [(Path::new("main.typ"), &editor)];
        let mut recovery = Recovery::default();

        recovery.keep_soon(folder.path(), &files);

        assert!(!recovery.keep(folder.path(), &files));
        fs::remove_file(folder.path().join(".presswork")).unwrap();
        assert!(recovery.keep(folder.path(), &files));
        assert_eq!(load(folder.path()), [unsaved("main.typ", "= Book")]);
    }

    #[test]
    fn a_late_copy_does_not_make_the_folder_of_a_deleted_project_again() {
        let place = tempfile::tempdir().unwrap();
        let root = place.path().join("book");
        fs::create_dir(&root).unwrap();
        let mut editor = Editor::new("= Book");
        let mut recovery = Recovery::default();
        assert!(recovery.keep(&root, &[(Path::new("main.typ"), &editor)]));
        fs::remove_dir_all(&root).unwrap();
        insert(&mut editor, "Paper");

        assert!(!recovery.keep(&root, &[(Path::new("main.typ"), &editor)]));

        assert!(!root.exists());
    }

    #[test]
    fn the_file_is_written_only_after_a_change_and_goes_away_without_unsaved_text() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let editor = Editor::new("= Book");
        let files = [(Path::new("main.typ"), &editor)];
        let mut recovery = Recovery::default();
        recovery.keep(folder.path(), &files);
        fs::remove_file(&file).unwrap();

        recovery.keep(folder.path(), &files);
        assert!(!file.exists());

        recovery.forget(folder.path());
        recovery.keep(folder.path(), &files);
        assert!(file.exists());
        recovery.keep(folder.path(), &[]);
        assert!(!file.exists());
        assert!(recovery.is_empty());
    }

    #[test]
    fn a_copy_that_was_not_written_is_told() {
        let folder = tempfile::tempdir().unwrap();
        let editor = Editor::new("= Book");
        let files = [(Path::new("main.typ"), &editor)];
        assert!(Recovery::default().keep(folder.path(), &files));
        fs::remove_dir_all(folder.path().join(".presswork")).unwrap();
        fs::write(folder.path().join(".presswork"), "").unwrap();
        let mut recovery = Recovery::default();

        assert!(!recovery.keep(folder.path(), &files));
        assert!(!recovery.keep(folder.path(), &files));
        assert!(recovery.problem().is_some());
        fs::remove_file(folder.path().join(".presswork")).unwrap();
        assert!(recovery.keep(folder.path(), &files));
        assert!(recovery.problem().is_none());
    }

    #[test]
    fn a_damaged_file_and_a_path_out_of_the_project_give_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let editor = Editor::new("= Book");
        Recovery::default().keep(folder.path(), &[(Path::new("../main.typ"), &editor)]);
        assert_eq!(load(folder.path()), []);

        fs::write(folder.path().join(FILE), "{").unwrap();

        assert_eq!(load(folder.path()), []);
    }
}
