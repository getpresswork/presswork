use hayagriva::io::{from_biblatex_str, from_yaml_str, to_yaml_str};
use hayagriva::types::{Person, PersonRole};
use hayagriva::{Entry, Library};
use presswork_api::{NewEdition, NewWork};

use crate::key::propose_key;

const MAX_NAMES: usize = 20;
const MAX_TITLE_CHARACTERS: usize = 500;
const MAX_CHARACTERS: usize = 200;
const YEARS: std::ops::RangeInclusive<i32> = -9999..=9999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFormat {
    BibLatex,
    Hayagriva,
}

impl ImportFormat {
    #[must_use]
    pub fn of(file_name: &str) -> Option<Self> {
        let (_, extension) = file_name.rsplit_once('.')?;
        match extension.to_ascii_lowercase().as_str() {
            "bib" => Some(Self::BibLatex),
            "yml" | "yaml" => Some(Self::Hayagriva),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ImportError(String);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Import {
    pub works: Vec<NewWork>,
    pub unread: Vec<String>,
}

pub fn import(text: &str, format: ImportFormat) -> Result<Import, ImportError> {
    let mut unread = Vec::new();
    let library = match format {
        ImportFormat::BibLatex => match from_biblatex_str(text) {
            Ok(library) => library,
            Err(errors) => {
                let (library, refused) = read_each_entry(text);
                if library.is_empty() {
                    let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();
                    return Err(ImportError(lines.join("\n")));
                }
                unread = refused;
                library
            }
        },
        ImportFormat::Hayagriva => {
            from_yaml_str(text).map_err(|error| ImportError(error.to_string()))?
        }
    };
    let mut works: Vec<NewWork> = Vec::new();
    for entry in library.iter() {
        let mut work = work_of(entry);
        let first = work.key.clone();
        let mut number = 2;
        while works.iter().any(|other| other.key == work.key) {
            work.key = propose_key(&format!("{first} {number}"));
            number += 1;
        }
        work.entry = write_entry(entry).map_err(|error| ImportError(error.to_string()))?;
        works.push(work);
    }
    Ok(Import { works, unread })
}

fn read_each_entry(text: &str) -> (Library, Vec<String>) {
    let mut starts: Vec<usize> = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with('@') {
            starts.push(offset);
        }
        offset += line.len();
    }
    starts.push(text.len());
    let mut strings = String::new();
    let mut library = Library::new();
    let mut unread = Vec::new();
    for bounds in starts.windows(2) {
        let source = &text[bounds[0]..bounds[1]];
        let (kind, rest) = source.split_once(['{', '(']).unwrap_or((source, ""));
        match kind.trim().to_ascii_lowercase().as_str() {
            "@string" => strings.push_str(source),
            "@comment" | "@preamble" => {}
            _ => match from_biblatex_str(&format!("{strings}{source}")) {
                Ok(read) => {
                    for entry in read.iter() {
                        library.push(entry);
                    }
                }
                Err(_) => {
                    let key = rest.split([',', '\n']).next().unwrap_or_default();
                    unread.push(key.trim().to_owned());
                }
            },
        }
    }
    (library, unread)
}

pub(crate) fn work_of(entry: &Entry) -> NewWork {
    let title = entry.title().map_or_default(ToString::to_string);
    let title = title.trim();
    let title = if title.is_empty() { entry.key() } else { title };
    let creators = entry.authors().or_else(|| entry.editors());
    let translators: Vec<String> = entry
        .affiliated()
        .unwrap_or_default()
        .iter()
        .filter(|group| group.role == PersonRole::Translator)
        .flat_map(|group| names(&group.names))
        .take(MAX_NAMES)
        .collect();
    NewWork {
        key: propose_key(entry.key()),
        title: title.chars().take(MAX_TITLE_CHARACTERS).collect(),
        creators: creators.map_or_default(names),
        edition: NewEdition {
            year: entry
                .date_any()
                .map(|date| date.year)
                .filter(|year| YEARS.contains(year)),
            publisher: entry
                .publisher()
                .and_then(|publisher| publisher.name())
                .map_or_default(|name| name.to_string().chars().take(MAX_CHARACTERS).collect()),
            language: entry.language().map_or_default(ToString::to_string),
            translators,
        },
        entry: String::new(),
    }
}

fn names(persons: &[Person]) -> Vec<String> {
    persons
        .iter()
        .map(|person| {
            let family = match &person.prefix {
                Some(prefix) => format!("{prefix} {}", person.name),
                None => person.name.clone(),
            };
            let parts = [
                Some(family.as_str()),
                person.suffix.as_deref(),
                person.given_name.as_deref(),
            ];
            let name: Vec<&str> = parts.into_iter().flatten().collect();
            name.join(", ").chars().take(MAX_CHARACTERS).collect()
        })
        .filter(|name: &String| !name.trim().is_empty())
        .take(MAX_NAMES)
        .collect()
}

fn write_entry(entry: &Entry) -> Result<String, impl std::error::Error> {
    let mut library = Library::new();
    library.push(entry);
    to_yaml_str(&library).map(|yaml| {
        yaml.split_once('\n')
            .map_or_else(String::new, |(_, fields)| fields.to_owned())
    })
}

#[must_use]
pub fn read_entry(key: &str, fields: &str) -> Option<Entry> {
    let library = from_yaml_str(&format!("{key}:\n{fields}")).ok()?;
    let mut entries = library.iter();
    let entry = entries.next()?.clone();
    (entries.next().is_none() && entry.key() == key).then_some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARTICLE: &str = "@article{Knuth:1984,
  author = {Knuth, Donald E. and van der Berg, Jan},
  title = {Literate Programming},
  journal = {The Computer Journal},
  volume = {27},
  number = {2},
  pages = {97--111},
  year = {1984},
  month = may,
}
@book{war,
  author = {Tolstoy, Leo},
  translator = {Maude, Louise and Maude, Aylmer},
  title = {War and Peace},
  publisher = {Oxford University Press},
  year = {1922},
}
";

    #[test]
    fn the_name_of_the_file_gives_the_format() {
        assert_eq!(ImportFormat::of("a.BIB"), Some(ImportFormat::BibLatex));
        assert_eq!(ImportFormat::of("a.yml"), Some(ImportFormat::Hayagriva));
        assert_eq!(ImportFormat::of("a.yaml"), Some(ImportFormat::Hayagriva));
        assert_eq!(ImportFormat::of("a.pdf"), None);
        assert_eq!(ImportFormat::of("bib"), None);
    }

    #[test]
    fn a_bibtex_file_gives_works_with_correct_keys() {
        let works = import(ARTICLE, ImportFormat::BibLatex).unwrap().works;

        let article = &works[0];
        assert_eq!(article.key, "knuth-1984");
        assert_eq!(article.title, "Literate Programming");
        assert_eq!(article.creators, ["Knuth, Donald E.", "van der Berg, Jan"]);
        assert_eq!(article.edition.year, Some(1984));
        let war = &works[1];
        assert_eq!(war.edition.publisher, "Oxford University Press");
        assert_eq!(war.edition.translators, ["Maude, Louise", "Maude, Aylmer"]);
    }

    #[test]
    fn the_entry_keeps_the_journal_and_the_volume() {
        let works = import(ARTICLE, ImportFormat::BibLatex).unwrap().works;

        let entry = read_entry("a-new-key", &works[0].entry).unwrap();

        let journal = &entry.parents()[0];
        assert_eq!(journal.title().unwrap().to_string(), "The Computer Journal");
        assert_eq!(journal.volume().unwrap().to_string(), "27");
        assert_eq!(entry.date_any().unwrap().month, Some(4));
    }

    #[test]
    fn equal_keys_get_a_number() {
        let text = "@book{A.b, title={One}}\n@book{a-b, title={Two}}\n";

        let works = import(text, ImportFormat::BibLatex).unwrap().works;

        assert_eq!(works[0].key, "a-b");
        assert_eq!(works[1].key, "a-b-2");
    }

    #[test]
    fn a_hayagriva_file_gives_works() {
        let text = "atlas:\n  type: Book\n  title: Atlas of Presses\n  editor: Plato\n";

        let works = import(text, ImportFormat::Hayagriva).unwrap().works;

        assert_eq!(works[0].key, "atlas");
        assert_eq!(works[0].creators, ["Plato"]);
    }

    #[test]
    fn a_malformed_entry_does_not_stop_the_other_entries() {
        let text = "@string{ox = {Oxford}}\n\
                    @book{one, title = {One}, publisher = ox}\n\
                    @book{bad key, title = {Bad}\n\
                    @comment{nothing}\n\
                    @book{two, title = {Two}}\n";

        let found = import(text, ImportFormat::BibLatex).unwrap();

        let titles: Vec<&str> = found.works.iter().map(|work| work.title.as_str()).collect();
        assert_eq!(titles, ["One", "Two"]);
        assert_eq!(found.works[0].edition.publisher, "Oxford");
        assert_eq!(found.unread, ["bad key"]);
    }

    #[test]
    fn a_broken_file_tells_the_problem() {
        let error = import("@book{a, title = {One}", ImportFormat::BibLatex).unwrap_err();
        assert_ne!(error.to_string(), "");
        assert!(import("- 1", ImportFormat::Hayagriva).is_err());
    }

    #[test]
    fn an_entry_has_only_the_fields_of_one_work() {
        assert!(read_entry("a", "  type: Book\n  title: One\n").is_some());
        assert!(read_entry("a", "  type: Book\nb:\n  type: Book\n").is_none());
        assert!(read_entry("a", "nothing").is_none());
    }
}
