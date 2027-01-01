//! The list of things to correct in the next edition of a book.

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value, value};

/// The file in the project folder that keeps the list.
pub const NEXT_EDITION: &str = "next-edition.toml";

const HEADER: &str = "# The corrections for the next edition. Presswork writes this file.\n";
const LIST: &str = "correction";
/// The characters around the words that help to find them again after an edit.
const AROUND: usize = 40;
/// The parts of the surrounding text that lead to a place, the longest first.
const PARTS: [usize; 3] = [AROUND, 20, 10];
const MOST_WORDS: usize = 300;

/// When a correction can go into the printed book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Scope {
    /// The pages stay the same, so the next printing can have it.
    #[default]
    Reprint,
    /// Text moves to different pages.
    NewEdition,
}

impl Scope {
    fn as_str(self) -> &'static str {
        match self {
            Self::Reprint => "reprint",
            Self::NewEdition => "new-edition",
        }
    }
}

/// The words of a correction in the text of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub file: PathBuf,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Correction {
    pub id: String,
    /// The page number in the printed book, for example `12` or `xii`.
    pub page: Option<String>,
    /// The words in the printed book.
    pub words: Option<String>,
    pub passage: Option<Passage>,
    pub text: String,
    pub scope: Scope,
    pub by: Option<String>,
    pub added: Option<Date>,
    pub done: Option<Date>,
}

impl Correction {
    /// A correction of the words at this place of a file.
    #[must_use]
    pub fn at(file: &Path, text: &str, range: Range<usize>) -> Self {
        let words: String = text[range.clone()].chars().take(MOST_WORDS).collect();
        let before = text[..range.start].char_indices().rev().take(AROUND).last();
        let start = before.map_or(range.start, |(at, _)| at);
        let end = range.start + words.len();
        Self {
            passage: Some(Passage {
                file: file.to_path_buf(),
                before: text[start..range.start].to_owned(),
                after: text[end..].chars().take(AROUND).collect(),
            }),
            words: Some(words).filter(|words| !words.is_empty()),
            ..Self::default()
        }
    }

    /// The words in this text. If somebody changed the words, this is the empty range at
    /// their place.
    #[must_use]
    pub fn place_in(&self, text: &str) -> Option<Range<usize>> {
        let (before, after) = self.passage.as_ref().map_or(("", ""), |passage| {
            (passage.before.as_str(), passage.after.as_str())
        });
        let words = self.words.as_deref().unwrap_or_default();
        if !words.is_empty() {
            let best = text
                .rmatch_indices(words)
                .map(|(start, _)| start..start + words.len())
                .max_by_key(|range| {
                    common_end(&text[..range.start], before)
                        + common_start(&text[range.end..], after)
                });
            if best.is_some() {
                return best;
            }
        }
        let place = PARTS.into_iter().find_map(|count| {
            let end = last_characters(before, count)?;
            Some(text.find(end)? + end.len())
        });
        let place = place.or_else(|| {
            PARTS
                .into_iter()
                .find_map(|count| text.find(first_characters(after, count)?))
        })?;
        Some(place..place)
    }

    fn read(table: &Table, number: usize, known: &mut HashSet<String>) -> Self {
        let words = |key: &str| {
            let words = table.get(key).and_then(Item::as_value).map(plain)?;
            (!words.trim().is_empty()).then_some(words)
        };
        let date = |key: &str| words(key)?.parse().ok();
        // A person can write or copy an entry in the file.
        let id = words("id")
            .filter(|id| !known.contains(id))
            .unwrap_or_else(|| format!("#{number}"));
        known.insert(id.clone());
        Self {
            id,
            page: words("page"),
            words: words("words"),
            passage: words("file").map(|file| Passage {
                file: file.split('/').collect(),
                before: words("before").unwrap_or_default(),
                after: words("after").unwrap_or_default(),
            }),
            text: words("text").unwrap_or_default(),
            scope: if words("for").as_deref() == Some(Scope::NewEdition.as_str()) {
                Scope::NewEdition
            } else {
                Scope::Reprint
            },
            by: words("by"),
            added: date("added"),
            done: date("done"),
        }
    }

    fn write(&self, table: &mut Table) {
        let passage = self.passage.as_ref();
        let file = passage.map(|passage| {
            let parts = passage.file.iter().map(|part| part.to_string_lossy());
            parts.collect::<Vec<_>>().join("/")
        });
        let around = |part: fn(&Passage) -> &String| {
            passage.map(part).filter(|part| !part.is_empty()).cloned()
        };
        let keys = [
            ("id", Some(self.id.clone())),
            ("page", self.page.clone()),
            ("words", self.words.clone()),
            ("text", Some(self.text.clone())),
            ("for", Some(self.scope.as_str().to_owned())),
            ("file", file),
            ("before", around(|passage| &passage.before)),
            ("after", around(|passage| &passage.after)),
            ("by", self.by.clone()),
        ];
        for (key, words) in keys {
            put(table, key, words.map(Value::from));
        }
        for (key, date) in [("added", self.added), ("done", self.done)] {
            let date = date.and_then(|date| date.to_string().parse::<Value>().ok());
            put(table, key, date);
        }
    }
}

/// The text of a value without its quotation marks. A page can be a number in the file.
fn plain(value: &Value) -> String {
    value.as_str().map_or_else(
        || value.clone().decorated("", "").to_string(),
        str::to_owned,
    )
}

/// A value that stays the same keeps its form in the file.
fn put(table: &mut Table, key: &str, new: Option<Value>) {
    let Some(new) = new else {
        table.remove(key);
        return;
    };
    let old = table.get(key).and_then(Item::as_value).map(plain);
    if old.as_deref() != Some(plain(&new).as_str()) {
        table.insert(key, value(new));
    }
}

fn first_characters(text: &str, count: usize) -> Option<&str> {
    let (last, _) = text.char_indices().nth(count - 1)?;
    let end = text[last..].chars().next().map_or(0, char::len_utf8);
    Some(&text[..last + end])
}

fn last_characters(text: &str, count: usize) -> Option<&str> {
    let (start, _) = text.char_indices().rev().nth(count - 1)?;
    Some(&text[start..])
}

fn common_start(one: &str, other: &str) -> usize {
    let pairs = one.chars().zip(other.chars());
    pairs.take_while(|(one, other)| one == other).count()
}

fn common_end(one: &str, other: &str) -> usize {
    let pairs = one.chars().rev().zip(other.chars().rev());
    pairs.take_while(|(one, other)| one == other).count()
}

/// The text of the list is not correct TOML.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("line {line} of the list is not correct")]
pub struct CorrectionsError {
    pub line: usize,
}

/// The list and the text of its file. An edit changes only its own lines.
#[derive(Debug, Clone, Default)]
pub struct Corrections {
    document: DocumentMut,
    entries: Vec<Correction>,
}

impl Corrections {
    /// # Errors
    ///
    /// Returns the line that is not correct TOML.
    pub fn parse(text: &str) -> Result<Self, CorrectionsError> {
        let document: DocumentMut = text.parse().map_err(|error: toml_edit::TomlError| {
            let start = error.span().map_or(0, |span| span.start);
            let line = text[..start.min(text.len())].matches('\n').count() + 1;
            CorrectionsError { line }
        })?;
        let mut known = HashSet::new();
        let entries = document
            .get(LIST)
            .and_then(Item::as_array_of_tables)
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(index, table)| Correction::read(table, index + 1, &mut known))
            .collect();
        Ok(Self { document, entries })
    }

    #[must_use]
    pub fn entries(&self) -> &[Correction] {
        &self.entries
    }

    #[must_use]
    pub fn into_entries(self) -> Vec<Correction> {
        self.entries
    }

    fn tables(&mut self) -> Option<&mut ArrayOfTables> {
        self.document
            .get_mut(LIST)
            .and_then(Item::as_array_of_tables_mut)
    }

    fn place_of(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    /// Adds an entry at the end, so two persons can do this at the same time.
    pub fn add(&mut self, entry: Correction) {
        let is_empty = self.document.is_empty();
        let mut table = Table::new();
        entry.write(&mut table);
        if is_empty && self.document.trailing().as_str().is_none_or(str::is_empty) {
            table.decor_mut().set_prefix(format!("{HEADER}\n"));
        } else {
            table.decor_mut().set_prefix("\n");
        }
        if self.tables().is_none() {
            let list = Item::ArrayOfTables(ArrayOfTables::new());
            self.document.insert(LIST, list);
        }
        if let Some(tables) = self.tables() {
            tables.push(table);
            self.entries.push(entry);
        }
    }

    /// Writes the new state of an entry. An entry that a different person deleted stays deleted.
    pub fn change(&mut self, entry: Correction) -> bool {
        let Some(place) = self.place_of(&entry.id) else {
            return false;
        };
        if let Some(table) = self.tables().and_then(|tables| tables.get_mut(place)) {
            entry.write(table);
        }
        self.entries[place] = entry;
        true
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let Some(place) = self.place_of(id) else {
            return false;
        };
        self.entries.remove(place);
        let Some(tables) = self.tables() else {
            return false;
        };
        // The comment at the start of the file belongs to the first entry.
        let start = (place == 0)
            .then(|| tables.get(0)?.decor().prefix()?.as_str().map(str::to_owned))
            .flatten();
        tables.remove(place);
        if let Some(start) = start {
            match tables.get_mut(0) {
                Some(next) => next.decor_mut().set_prefix(start),
                None => self
                    .document
                    .set_trailing(start.trim_end().to_owned() + "\n"),
            }
        }
        true
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.document.to_string()
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const TEXT: &str = "Hold the the wick.\nThen light the the candle.\n";

    fn entry(id: &str, page: &str, text: &str) -> Correction {
        Correction {
            id: id.to_owned(),
            page: Some(page.to_owned()),
            text: text.to_owned(),
            added: Some(date(2027, 1, 1)),
            ..Correction::default()
        }
    }

    fn list(entries: &[Correction]) -> Corrections {
        let mut list = Corrections::default();
        for entry in entries {
            list.add(entry.clone());
        }
        list
    }

    #[test]
    fn an_entry_survives_the_file() {
        let file = Path::new("chapters").join("one.typ");
        let full = Correction {
            id: "a".to_owned(),
            page: Some("xii".to_owned()),
            text: "Delete one \"the\".".to_owned(),
            scope: Scope::NewEdition,
            by: Some("Ann Lee".to_owned()),
            added: Some(date(2027, 1, 1)),
            done: Some(date(2027, 2, 3)),
            ..Correction::at(&file, TEXT, 30..37)
        };

        let text = list(std::slice::from_ref(&full)).text();

        assert!(text.contains("file = \"chapters/one.typ\""), "{text}");
        assert!(text.contains("added = 2027-01-01"), "{text}");
        assert_eq!(Corrections::parse(&text).unwrap().entries(), [full]);
    }

    #[test]
    fn the_first_entry_makes_a_file_with_a_comment() {
        let text = list(&[entry("a", "12", "A point is missing.")]).text();

        assert_eq!(
            text,
            "# The corrections for the next edition. Presswork writes this file.\n\n\
             [[correction]]\nid = \"a\"\npage = \"12\"\ntext = \"A point is missing.\"\n\
             for = \"reprint\"\nadded = 2027-01-01\n"
        );
    }

    #[test]
    fn a_new_entry_only_adds_lines_at_the_end() {
        let before = list(&[entry("a", "12", "One.")]).text();
        let mut read = Corrections::parse(&before).unwrap();

        read.add(entry("b", "13", "Two."));

        let after = read.text();
        let added = after.strip_prefix(&before).unwrap();
        assert!(added.starts_with("\n[[correction]]\nid = \"b\""), "{added}");
    }

    #[test]
    fn a_change_keeps_the_other_lines_and_the_keys_of_a_later_version() {
        let text = "# My note\n\n[[correction]]\nid = 'a' # mine\npage = 12\ntext = \"One.\"\n\
                    color = \"red\"\n";
        let mut read = Corrections::parse(text).unwrap();
        let mut entry = read.entries()[0].clone();
        entry.done = Some(date(2027, 2, 3));

        assert!(read.change(entry));

        let expected = text.to_owned() + "for = \"reprint\"\ndone = 2027-02-03\n";
        assert_eq!(read.text(), expected);
    }

    #[test]
    fn an_entry_that_opens_again_loses_its_date() {
        let mut done = entry("a", "12", "One.");
        done.done = Some(date(2027, 2, 3));
        let mut read = list(&[done]);

        read.change(entry("a", "12", "One."));

        assert!(!read.text().contains("done"));
    }

    #[test]
    fn a_deleted_entry_leaves_the_others_and_the_comment() {
        let mut read = list(&[entry("a", "1", "One."), entry("b", "2", "Two.")]);

        assert!(read.remove("a"));

        assert_eq!(read.text(), list(&[entry("b", "2", "Two.")]).text());
        assert_eq!(read.entries().len(), 1);
    }

    #[test]
    fn a_list_without_entries_takes_a_new_one() {
        let mut read = list(&[entry("a", "1", "One.")]);
        read.remove("a");
        let mut read = Corrections::parse(&read.text()).unwrap();

        read.add(entry("b", "2", "Two."));

        let text = read.text();
        assert_eq!(text.matches("# The corrections").count(), 1, "{text}");
        assert_eq!(Corrections::parse(&text).unwrap().entries().len(), 1);
    }

    #[test]
    fn a_change_of_a_deleted_entry_does_nothing() {
        let mut read = list(&[entry("a", "1", "One.")]);

        assert!(!read.change(entry("b", "2", "Two.")));
        assert!(!read.remove("b"));
        assert_eq!(read.entries().len(), 1);
    }

    #[test]
    fn entries_without_their_own_name_are_different() {
        let text = "[[correction]]\ntext = \"One.\"\n[[correction]]\nid = \"a\"\n\
                    [[correction]]\nid = \"a\"\n";

        let read = Corrections::parse(text).unwrap();

        let ids: Vec<&str> = read
            .entries()
            .iter()
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(ids, ["#1", "a", "#3"]);
    }

    #[test]
    fn a_wrong_file_gives_its_line() {
        let wrong = Corrections::parse("[[correction]]\npage = \"12\ntext = \"One.\"\n");

        assert_eq!(wrong.unwrap_err().line, 2);
    }

    #[test]
    fn the_surrounding_text_finds_the_correct_one_of_equal_words() {
        let second = TEXT.rfind("the the").unwrap();
        let entry = Correction::at(Path::new("main.typ"), TEXT, second..second + 7);

        let moved = format!("A new first line.\n{TEXT}");
        let found = entry.place_in(&moved).unwrap();

        assert_eq!(found.start, moved.rfind("the the").unwrap());
    }

    #[test]
    fn corrected_words_still_have_a_place() {
        let second = TEXT.rfind("the the").unwrap();
        let entry = Correction::at(Path::new("main.typ"), TEXT, second..second + 7);
        let corrected = "Hold the wick.\nThen light the candle.\n";

        let place = entry.place_in(corrected).unwrap();

        assert_eq!(place, 26..26);
        assert_eq!(&corrected[place.start..], "the candle.\n");
    }

    #[test]
    fn the_text_after_the_words_also_leads_to_their_place() {
        let entry = Correction::at(Path::new("main.typ"), TEXT, 0..8);

        let place = entry.place_in("Keep the wick.\nThen light").unwrap();

        assert_eq!(place, 4..4);
    }

    #[test]
    fn words_in_a_different_text_have_no_place() {
        let entry = Correction::at(Path::new("main.typ"), TEXT, 0..8);

        assert_eq!(entry.place_in("A lecture about paper."), None);
    }

    #[test]
    fn long_words_and_wide_characters_keep_their_borders() {
        let text = "é".repeat(400);

        let entry = Correction::at(Path::new("main.typ"), &text, 100..800);

        assert_eq!(entry.words.as_ref().unwrap().chars().count(), MOST_WORDS);
        let passage = entry.passage.unwrap();
        assert_eq!(passage.before.chars().count(), AROUND);
        assert_eq!(passage.after.chars().count(), AROUND);
    }
}
