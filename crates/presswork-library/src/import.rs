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

pub fn import(text: &str, format: ImportFormat) -> Result<Vec<NewWork>, ImportError> {
    let library = match format {
        ImportFormat::BibLatex => from_biblatex_str(text).map_err(|errors| {
            let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();
            ImportError(lines.join("\n"))
        })?,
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
    Ok(works)
}

pub(crate) fn work_of(entry: &Entry) -> NewWork {
    let title = entry.title().map(ToString::to_string).unwrap_or_default();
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
        creators: creators.map(names).unwrap_or_default(),
        edition: NewEdition {
            year: entry
                .date_any()
                .map(|date| date.year)
                .filter(|year| YEARS.contains(year)),
            publisher: entry
                .publisher()
                .and_then(|publisher| publisher.name())
                .map(|name| name.to_string().chars().take(MAX_CHARACTERS).collect())
                .unwrap_or_default(),
            language: entry
                .language()
                .map(ToString::to_string)
                .unwrap_or_default(),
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
        let works = import(ARTICLE, ImportFormat::BibLatex).unwrap();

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
        let works = import(ARTICLE, ImportFormat::BibLatex).unwrap();

        let entry = read_entry("a-new-key", &works[0].entry).unwrap();

        let journal = &entry.parents()[0];
        assert_eq!(journal.title().unwrap().to_string(), "The Computer Journal");
        assert_eq!(journal.volume().unwrap().to_string(), "27");
        assert_eq!(entry.date_any().unwrap().month, Some(4));
    }

    #[test]
    fn equal_keys_get_a_number() {
        let text = "@book{A.b, title={One}}\n@book{a-b, title={Two}}\n";

        let works = import(text, ImportFormat::BibLatex).unwrap();

        assert_eq!(works[0].key, "a-b");
        assert_eq!(works[1].key, "a-b-2");
    }

    #[test]
    fn a_hayagriva_file_gives_works() {
        let text = "atlas:\n  type: Book\n  title: Atlas of Presses\n  editor: Plato\n";

        let works = import(text, ImportFormat::Hayagriva).unwrap();

        assert_eq!(works[0].key, "atlas");
        assert_eq!(works[0].creators, ["Plato"]);
    }

    #[test]
    fn a_broken_file_tells_the_problem() {
        let error = import("@book{a, title = {One}", ImportFormat::BibLatex).unwrap_err();
        assert!(!error.to_string().is_empty());
        assert!(import("- 1", ImportFormat::Hayagriva).is_err());
    }

    #[test]
    fn an_entry_has_only_the_fields_of_one_work() {
        assert!(read_entry("a", "  type: Book\n  title: One\n").is_some());
        assert!(read_entry("a", "  type: Book\nb:\n  type: Book\n").is_none());
        assert!(read_entry("a", "nothing").is_none());
    }
}
