use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use presswork_editor::Editor;
use presswork_project::write_whole;
use presswork_text::Suggestion;
use serde::{Deserialize, Serialize};

use crate::sidecar::Sidecar;

const FILE: &str = ".presswork/recovery.json";
pub(crate) const PAUSE: Duration = Duration::from_secs(3);
const QUICK: Duration = Duration::from_millis(5);

#[derive(Debug, Default)]
pub(crate) struct Recovery {
    kept: Vec<(PathBuf, u64, u64)>,
    problem: Option<io::ErrorKind>,
    spent: Duration,
    edit: (u64, u64),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unsaved {
    pub(crate) file: PathBuf,
    pub(crate) text: String,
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

    pub(crate) fn is_quick(&self) -> bool {
        self.spent <= QUICK
    }

    pub(crate) fn keep(&mut self, root: &Path, files: &[(&Path, &Editor)]) -> bool {
        let marks: Vec<_> = files
            .iter()
            .map(|(file, editor)| (file.to_path_buf(), editor.id(), editor.revision()))
            .collect();
        if self.kept == marks && self.problem.is_none() {
            return true;
        }
        self.kept = marks;
        let start = Instant::now();
        let written = if files.is_empty() {
            remove(root)
        } else {
            write(root, files)
        };
        if let Err(error) = &written {
            tracing::warn!(%error, "The unsaved text was not kept for a recovery");
        }
        self.spent = start.elapsed();
        self.problem = written.err().map(|error| error.kind());
        self.problem.is_none()
    }

    pub(crate) fn problem(&self) -> Option<io::Error> {
        self.problem.map(io::Error::from)
    }

    pub(crate) fn forget(&mut self, root: &Path) {
        self.kept.clear();
        if let Err(error) = remove(root) {
            tracing::warn!(%error, "The recovery file was not deleted");
        }
    }
}

pub(crate) fn load(root: &Path) -> Vec<Unsaved> {
    let Ok(data) = fs::read_to_string(root.join(FILE)) else {
        return Vec::new();
    };
    let records: Vec<Record> = match serde_json::from_str(&data) {
        Ok(records) => records,
        Err(error) => {
            tracing::warn!(%error, "The recovery file was not read");
            return Vec::new();
        }
    };
    records
        .into_iter()
        .filter(|record| is_inside(&record.file))
        .filter_map(|record| {
            let (text, suggestions) = record.content.open()?;
            Some(Unsaved {
                file: record.file,
                text,
                suggestions,
            })
        })
        .collect()
}

fn is_inside(file: &Path) -> bool {
    file.components()
        .all(|part| matches!(part, Component::Normal(_)))
}

fn write(root: &Path, files: &[(&Path, &Editor)]) -> io::Result<()> {
    let records: Vec<Record> = files
        .iter()
        .map(|(file, editor)| {
            let document = editor.document();
            Record {
                file: file.to_path_buf(),
                content: Sidecar::new(&document.buffer().to_string(), document.suggestions()),
            }
        })
        .collect();
    let path = root.join(FILE);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    write_whole(&path, serde_json::to_string(&records)?)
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
            text: text.to_owned(),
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

    #[test]
    fn a_slow_disk_gets_the_text_only_at_the_ticks() {
        let recovery = |milliseconds| Recovery {
            spent: Duration::from_millis(milliseconds),
            ..Recovery::default()
        };

        assert!(recovery(1).is_quick());
        assert!(!recovery(40).is_quick());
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
