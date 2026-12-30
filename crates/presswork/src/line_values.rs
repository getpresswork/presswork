//! The values that the lines of a test file measured in the last run.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use presswork_editor::LineNote;
use presswork_python::{LineValue, Measured};
use presswork_text::line_replacements;

use crate::finding;
use crate::i18n::Localizer;

/// More words at the end of a line do not help.
const MOST_WORDS: usize = 3;

#[derive(Debug, Default)]
pub(crate) struct LineValues {
    files: HashMap<PathBuf, FileValues>,
    /// Each run and each new value has a number of its own.
    version: u64,
    shown: RefCell<Option<Shown>>,
}

#[derive(Debug)]
struct FileValues {
    /// The text that the tests used.
    text: String,
    values: BTreeMap<usize, Measured>,
}

/// The notes for a file and a revision of its text.
#[derive(Debug)]
struct Shown {
    key: (PathBuf, u64, u64),
    notes: Vec<LineNote>,
}

impl LineValues {
    /// Forgets the values of a file, because its tests run again.
    pub(crate) fn start(&mut self, file: &Path, text: String) {
        self.version += 1;
        let values = BTreeMap::new();
        self.files
            .insert(file.to_path_buf(), FileValues { text, values });
    }

    /// Adds the values of one test. A test can run with different arguments, and its lines
    /// then have values from each run.
    pub(crate) fn add(&mut self, file: &Path, found: Vec<LineValue>) {
        let Some(file) = self.files.get_mut(file) else {
            return;
        };
        self.version += 1;
        for LineValue { line, value } in found {
            let known = file.values.remove(&line);
            let value = match known {
                Some(known) => together(known, value),
                None => value,
            };
            file.values.insert(line, value);
        }
    }

    /// The notes for the text as it is now. A changed line has no value.
    pub(crate) fn notes(
        &self,
        file: &Path,
        revision: u64,
        text: impl FnOnce() -> String,
        localizer: &Localizer,
    ) -> Vec<LineNote> {
        let Some(known) = self.files.get(file) else {
            return Vec::new();
        };
        let key = (file.to_path_buf(), revision, self.version);
        let mut shown = self.shown.borrow_mut();
        if let Some(shown) = shown.as_ref().filter(|shown| shown.key == key) {
            return shown.notes.clone();
        }
        let notes = known.notes(&text(), localizer);
        *shown = Some(Shown {
            key,
            notes: notes.clone(),
        });
        notes
    }
}

impl FileValues {
    fn notes(&self, now: &str, localizer: &Localizer) -> Vec<LineNote> {
        let changes = line_replacements(&self.text, now);
        let mut starts = vec![0];
        starts.extend(self.text.match_indices('\n').map(|(end, _)| end + 1));
        let note = |(line, value): (&usize, &Measured)| {
            let start = *starts.get(line.checked_sub(1)?)?;
            let mut moved = start;
            for (range, text) in &changes {
                if range.end <= start {
                    moved = moved + text.len() - range.len();
                } else if range.start <= start {
                    return None;
                }
            }
            let line = now.get(..moved)?.matches('\n').count();
            let words = words(value, localizer)?;
            Some(LineNote { line, words })
        };
        self.values.iter().filter_map(note).collect()
    }
}

fn together(first: Measured, second: Measured) -> Measured {
    match (first, second) {
        (
            Measured::Number {
                least,
                most,
                digits,
                unit,
            },
            Measured::Number {
                least: other_least,
                most: other_most,
                ..
            },
        ) => Measured::Number {
            least: least.min(other_least),
            most: most.max(other_most),
            digits,
            unit,
        },
        (Measured::Words { words }, Measured::Words { words: more }) => Measured::Words {
            words: all(words, more),
        },
        (Measured::Page { words }, Measured::Page { words: more }) => Measured::Page {
            words: all(words, more),
        },
        (_, second) => second,
    }
}

fn all(mut words: Vec<String>, more: Vec<String>) -> Vec<String> {
    for word in more {
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

fn words(value: &Measured, localizer: &Localizer) -> Option<String> {
    match value {
        Measured::Number {
            least,
            most,
            digits,
            unit,
        } => Some(finding::numbers(*least, *most, *digits, *unit, localizer)),
        Measured::Words { words } => (words.len() <= MOST_WORDS).then(|| localizer.list(words)),
        Measured::Page { words } => (words.len() <= MOST_WORDS)
            .then(|| finding::page_number(&localizer.list(words), localizer)),
    }
}

#[cfg(test)]
mod tests {
    use presswork_python::Unit;

    use super::*;

    const FILE: &str = "tests/test_book.py";
    const TEXT: &str = "def test_a(book):\n    ink = 1\n    assert ink > 0\n";

    fn number(line: usize, least: f64, most: f64) -> LineValue {
        LineValue {
            line,
            value: Measured::Number {
                least,
                most,
                digits: 1,
                unit: Some(Unit::Mm),
            },
        }
    }

    fn page(line: usize, label: &str) -> LineValue {
        LineValue {
            line,
            value: Measured::Page {
                words: vec![label.to_owned()],
            },
        }
    }

    fn notes(values: &LineValues, text: &str, revision: u64) -> Vec<(usize, String)> {
        let localizer = Localizer::english();
        let notes = values.notes(Path::new(FILE), revision, || text.to_owned(), &localizer);
        notes
            .into_iter()
            .map(|note| (note.line, note.words.replace('\u{a0}', " ")))
            .collect()
    }

    fn values() -> LineValues {
        let mut values = LineValues::default();
        values.start(Path::new(FILE), TEXT.to_owned());
        values.add(Path::new(FILE), vec![page(2, "29"), number(3, 28.9, 28.9)]);
        values
    }

    #[test]
    fn each_line_has_the_value_of_the_last_run() {
        assert_eq!(
            notes(&values(), TEXT, 1),
            [(1, "page 29".to_owned()), (2, "28.9 mm".to_owned())]
        );
    }

    #[test]
    fn a_value_stays_with_its_line_and_a_changed_line_loses_it() {
        let values = values();
        assert_eq!(notes(&values, TEXT, 1).len(), 2);

        let moved = TEXT.replace("def", "import a\n\n\ndef");
        assert_eq!(notes(&values, &moved, 2)[1], (5, "28.9 mm".to_owned()));
        let changed = TEXT.replace("ink > 0", "ink > 5");
        assert_eq!(notes(&values, &changed, 3), [(1, "page 29".to_owned())]);
    }

    #[test]
    fn a_test_with_different_arguments_has_the_smallest_and_the_largest_value() {
        let mut values = values();

        values.add(Path::new(FILE), vec![number(3, 12.0, 30.4), page(2, "31")]);

        assert_eq!(
            notes(&values, TEXT, 1),
            [
                (1, "page 29 and 31".to_owned()),
                (2, "12.0\u{2013}30.4 mm".to_owned())
            ]
        );
    }

    #[test]
    fn a_new_run_starts_without_values() {
        let mut values = values();

        values.start(Path::new(FILE), TEXT.to_owned());

        assert_eq!(notes(&values, TEXT, 1), []);
    }
}
