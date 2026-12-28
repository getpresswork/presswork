use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use presswork_project::write_whole;
use presswork_text::{Position, Suggestion, SuggestionKind};
use serde::{Deserialize, Serialize};

const FOLDER: &str = ".presswork/suggestions";
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Loaded {
    Nothing,
    Restored {
        text: String,
        suggestions: Vec<Suggestion>,
    },
    Moved(PathBuf),
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Sidecar {
    version: u32,
    text: String,
    suggestions: Vec<Record>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Insertion,
    Deletion,
}

#[derive(Serialize, Deserialize)]
struct Record {
    kind: Kind,
    start: usize,
    end: usize,
    author: String,
    time: i64,
}

impl Sidecar {
    pub(crate) fn new(text: &str, suggestions: &[Suggestion]) -> Self {
        Self {
            version: VERSION,
            text: text.to_owned(),
            suggestions: suggestions
                .iter()
                .map(|suggestion| Record {
                    kind: match suggestion.kind {
                        SuggestionKind::Insertion => Kind::Insertion,
                        SuggestionKind::Deletion => Kind::Deletion,
                    },
                    start: suggestion.range.start.offset(),
                    end: suggestion.range.end.offset(),
                    author: suggestion.author.clone(),
                    time: suggestion.time,
                })
                .collect(),
        }
    }

    pub(crate) fn open(self) -> Option<(String, Vec<Suggestion>)> {
        if self.version != VERSION {
            return None;
        }
        let text = self.text;
        let suggestions = self
            .suggestions
            .into_iter()
            .map(|record| {
                let valid = record.start < record.end
                    && text.is_char_boundary(record.start)
                    && text.is_char_boundary(record.end);
                valid.then(|| Suggestion {
                    kind: match record.kind {
                        Kind::Insertion => SuggestionKind::Insertion,
                        Kind::Deletion => SuggestionKind::Deletion,
                    },
                    range: Position::new(record.start)..Position::new(record.end),
                    author: record.author,
                    time: record.time,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some((text, suggestions))
    }
}

pub(crate) fn path(root: &Path, file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".json");
    root.join(FOLDER).join(name)
}

pub(crate) fn file_text(text: &str, suggestions: &[Suggestion]) -> String {
    without(text, suggestions, SuggestionKind::Insertion)
}

pub(crate) fn without(text: &str, suggestions: &[Suggestion], kind: SuggestionKind) -> String {
    let mut ranges: Vec<(usize, usize)> = suggestions
        .iter()
        .filter(|suggestion| suggestion.kind == kind)
        .map(|suggestion| {
            (
                suggestion.range.start.offset(),
                suggestion.range.end.offset(),
            )
        })
        .collect();
    ranges.sort_unstable();
    let mut result = String::with_capacity(text.len());
    let mut at = 0;
    for (start, end) in ranges {
        if start >= at {
            result.push_str(&text[at..start]);
        }
        at = at.max(end);
    }
    result.push_str(&text[at.min(text.len())..]);
    result
}

pub(crate) fn save(
    root: &Path,
    file: &Path,
    text: &str,
    suggestions: &[Suggestion],
) -> io::Result<()> {
    if suggestions.is_empty() {
        return remove(root, file);
    }
    let path = path(root, file);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    write_whole(
        &path,
        serde_json::to_string_pretty(&Sidecar::new(text, suggestions))?,
    )
}

pub(crate) fn rename(root: &Path, old: &Path, new: &Path) -> io::Result<()> {
    let from = path(root, old);
    if !from.is_file() {
        return Ok(());
    }
    let to = path(root, new);
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::rename(from, to)
}

pub(crate) fn remove(root: &Path, file: &Path) -> io::Result<()> {
    match fs::remove_file(path(root, file)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub(crate) fn load(root: &Path, file: &Path, file_text: &str) -> io::Result<Loaded> {
    let path = path(root, file);
    let data = match fs::read_to_string(&path) {
        Ok(data) => data,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Loaded::Nothing),
        Err(error) => return Err(error),
    };
    match restored(&data) {
        Some((text, suggestions)) if self::file_text(&text, &suggestions) == file_text => {
            Ok(Loaded::Restored { text, suggestions })
        }
        _ => {
            let mut moved = path.clone().into_os_string();
            moved.push(".old");
            let moved = PathBuf::from(moved);
            fs::rename(&path, &moved)?;
            Ok(Loaded::Moved(moved))
        }
    }
}

pub(crate) fn whole_text(root: &Path, file: &Path, file_text: String) -> String {
    fs::read_to_string(path(root, file))
        .ok()
        .and_then(|data| restored(&data))
        .filter(|(text, suggestions)| self::file_text(text, suggestions) == file_text)
        .map_or(file_text, |(text, _)| text)
}

fn restored(data: &str) -> Option<(String, Vec<Suggestion>)> {
    serde_json::from_str::<Sidecar>(data).ok()?.open()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use presswork_text::Position;

    use super::*;

    fn suggestion(kind: SuggestionKind, range: std::ops::Range<usize>) -> Suggestion {
        Suggestion {
            kind,
            range: Position::new(range.start)..Position::new(range.end),
            author: "Ann".to_owned(),
            time: 1_763_700_000,
        }
    }

    const TEXT: &str = "The catdog sat.";

    fn replaced() -> Vec<Suggestion> {
        vec![
            suggestion(SuggestionKind::Deletion, 4..7),
            suggestion(SuggestionKind::Insertion, 7..10),
        ]
    }

    #[test]
    fn the_file_text_has_no_open_insertions_and_keeps_the_deleted_text() {
        assert_eq!(file_text(TEXT, &replaced()), "The cat sat.");
        assert_eq!(file_text(TEXT, &[]), TEXT);
    }

    #[test]
    fn saved_suggestions_come_back_for_the_same_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = Path::new("chapters/one.typ");

        save(folder.path(), file, TEXT, &replaced()).unwrap();

        assert_eq!(
            path(folder.path(), file),
            folder
                .path()
                .join(".presswork/suggestions/chapters/one.typ.json")
        );
        assert_eq!(
            load(folder.path(), file, "The cat sat.").unwrap(),
            Loaded::Restored {
                text: TEXT.to_owned(),
                suggestions: replaced()
            }
        );
    }

    #[test]
    fn suggestions_for_a_changed_file_move_away() {
        let folder = tempfile::tempdir().unwrap();
        let file = Path::new("main.typ");
        save(folder.path(), file, TEXT, &replaced()).unwrap();

        let loaded = load(folder.path(), file, "A changed text.").unwrap();

        let moved = folder
            .path()
            .join(".presswork/suggestions/main.typ.json.old");
        assert_eq!(loaded, Loaded::Moved(moved.clone()));
        assert!(moved.is_file());
        assert!(!path(folder.path(), file).exists());
    }

    #[test]
    fn the_suggestions_move_with_a_renamed_file() {
        let folder = tempfile::tempdir().unwrap();
        let old = Path::new("one.typ");
        let new = Path::new("chapters/first.typ");
        save(folder.path(), old, TEXT, &replaced()).unwrap();

        rename(folder.path(), old, new).unwrap();

        assert!(!path(folder.path(), old).exists());
        assert_eq!(
            load(folder.path(), new, "The cat sat.").unwrap(),
            Loaded::Restored {
                text: TEXT.to_owned(),
                suggestions: replaced()
            }
        );
    }

    #[test]
    fn a_file_without_suggestions_renames_without_an_error() {
        let folder = tempfile::tempdir().unwrap();

        rename(folder.path(), Path::new("one.typ"), Path::new("two.typ")).unwrap();

        assert!(!path(folder.path(), Path::new("two.typ")).exists());
    }

    #[test]
    fn remove_takes_away_the_suggestions_of_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = Path::new("main.typ");
        save(folder.path(), file, TEXT, &replaced()).unwrap();

        remove(folder.path(), file).unwrap();

        assert!(!path(folder.path(), file).exists());
        remove(folder.path(), file).unwrap();
    }

    #[test]
    fn a_save_without_suggestions_removes_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = Path::new("main.typ");
        save(folder.path(), file, TEXT, &replaced()).unwrap();

        save(folder.path(), file, "The dog sat.", &[]).unwrap();

        assert!(!path(folder.path(), file).exists());
        assert_eq!(
            load(folder.path(), file, "The dog sat.").unwrap(),
            Loaded::Nothing
        );
        assert!(fs::read_dir(folder.path()).is_ok());
    }

    #[test]
    fn the_whole_text_has_the_suggestions_and_moves_no_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = Path::new("main.typ");
        let suggestions = replaced();
        let on_disk = file_text(TEXT, &suggestions);
        assert_eq!(whole_text(folder.path(), file, on_disk.clone()), on_disk);
        save(folder.path(), file, TEXT, &suggestions).unwrap();

        assert_eq!(whole_text(folder.path(), file, on_disk), TEXT);
        assert_eq!(
            whole_text(folder.path(), file, "Other.".to_owned()),
            "Other."
        );
        assert!(path(folder.path(), file).is_file());
    }
}
