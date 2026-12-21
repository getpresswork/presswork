use std::ops::Range;

use hayagriva::io::from_yaml_str;
use hayagriva::types::{
    Date, EntryType, FormatString, Person, PersonRole, PersonsWithRoles, Publisher,
};
use hayagriva::{Entry, Library};
use presswork_api::{NewWork, Work};

use crate::import::{read_entry, work_of};

#[derive(Debug, thiserror::Error)]
#[error("the bibliography cannot be written: {0}")]
pub struct BibliographyError(String);

#[derive(Debug, thiserror::Error)]
pub enum MergeError {
    #[error("the bibliography cannot be read: {0}")]
    Read(String),
    #[error(transparent)]
    Write(#[from] BibliographyError),
}

pub fn with_work(text: &str, work: &Work) -> Result<String, MergeError> {
    let written = bibliography(std::slice::from_ref(work))?;
    let own = read(&written)?;
    let Some(entry) = own.get(&work.key) else {
        return Err(MergeError::Read(work.key.clone()));
    };
    let has_entries = text.lines().any(|line| {
        let line = line.trim();
        !line.is_empty() && !line.starts_with('#')
    });
    let mut library = if has_entries {
        read(text)?
    } else {
        Library::new()
    };
    if library.get(&work.key) == Some(entry) {
        return Ok(text.to_owned());
    }
    library.push(entry);
    let mut merged = text.to_owned();
    if let Some(range) = entry_range(text, &work.key) {
        merged.replace_range(range, &written);
    } else {
        if !merged.is_empty() && !merged.ends_with('\n') {
            merged.push('\n');
        }
        merged.push_str(&written);
    }
    if from_yaml_str(&merged).is_ok_and(|read| read == library) {
        return Ok(merged);
    }
    hayagriva::io::to_yaml_str(&library)
        .map_err(|error| BibliographyError(error.to_string()).into())
}

fn read(text: &str) -> Result<Library, MergeError> {
    from_yaml_str(text).map_err(|error| MergeError::Read(error.to_string()))
}

fn entry_range(text: &str, key: &str) -> Option<Range<usize>> {
    let mut found: Option<Range<usize>> = None;
    let mut end = 0;
    for line in text.split_inclusive('\n') {
        let start = end;
        end += line.len();
        if line.trim().is_empty() {
            continue;
        }
        let indented = line.starts_with([' ', '\t']);
        if let Some(range) = &mut found {
            if !indented {
                break;
            }
            range.end = end;
        } else if !indented && has_key(line, key) {
            found = Some(start..end);
        }
    }
    found
}

fn has_key(line: &str, key: &str) -> bool {
    [key.to_owned(), format!("\"{key}\""), format!("'{key}'")]
        .iter()
        .filter_map(|name| line.strip_prefix(name.as_str()))
        .any(|rest| rest.trim_start().starts_with(':'))
}

pub fn bibliography(works: &[Work]) -> Result<String, BibliographyError> {
    let mut library = Library::new();
    for work in works {
        let stored = read_entry(&work.key, &work.entry);
        let known = stored.as_ref().map_or_else(NewWork::default, work_of);
        let mut entry = stored.unwrap_or_else(|| Entry::new(&work.key, EntryType::Book));
        if work.title != known.title {
            entry.set_title(FormatString::with_value(work.title.as_str()));
        }
        let authors = persons(&work.creators);
        if !authors.is_empty() && work.creators != known.creators {
            entry.set_authors(authors);
        }
        if let Some(edition) = work.standard_edition() {
            if let Some(year) = edition.year.filter(|_| edition.year != known.edition.year) {
                entry.set_date(Date::from_year(year));
            }
            if !edition.publisher.is_empty() && edition.publisher != known.edition.publisher {
                let name = FormatString::with_value(edition.publisher.as_str());
                entry.set_publisher(Publisher::new(Some(name), None));
            }
            let translators = persons(&edition.translators);
            if !translators.is_empty() && edition.translators != known.edition.translators {
                let translators = PersonsWithRoles::new(translators, PersonRole::Translator);
                entry.set_affiliated(vec![translators]);
            }
        }
        library.push(&entry);
    }
    hayagriva::io::to_yaml_str(&library).map_err(|error| BibliographyError(error.to_string()))
}

fn persons(names: &[String]) -> Vec<Person> {
    names.iter().filter_map(|name| name.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use presswork_api::Edition;
    use uuid::Uuid;

    use super::*;

    fn edition(year: Option<i32>, publisher: &str, standard: bool) -> Edition {
        Edition {
            id: Uuid::nil(),
            year,
            publisher: publisher.to_owned(),
            language: String::new(),
            translators: Vec::new(),
            standard,
            corrections: Vec::new(),
            file: None,
        }
    }

    fn work(key: &str, title: &str, creators: &[&str], year: Option<i32>) -> Work {
        Work {
            id: Uuid::nil(),
            organization_id: Uuid::nil(),
            key: key.to_owned(),
            title: title.to_owned(),
            creators: creators.iter().map(|name| (*name).to_owned()).collect(),
            entry: String::new(),
            editions: vec![edition(year, "", true)],
        }
    }

    #[test]
    fn the_standard_edition_gives_the_year_and_the_publisher() {
        let mut war = work("war-and-peace", "War and Peace", &["Tolstoy, Leo"], None);
        war.editions = vec![
            edition(Some(1869), "Russky Vestnik", false),
            edition(Some(1922), "Oxford University Press", true),
        ];

        let library = from_yaml_str(&bibliography(&[war]).unwrap()).unwrap();

        let entry = library.get("war-and-peace").unwrap();
        assert_eq!(entry.date().unwrap().year, 1922);
        assert_eq!(
            entry.publisher().unwrap().name().unwrap().to_string(),
            "Oxford University Press"
        );
    }

    #[test]
    fn an_imported_entry_keeps_its_fields_and_gets_the_changes() {
        let mut article = work("press", "On Presses", &["Plato"], Some(1984));
        article.entry = "  type: Article\n  title: On Presses\n  author: Plato\n  date: 1984-05\n  parent:\n    type: Periodical\n    title: The Journal\n    volume: 27\n".to_owned();

        let same = from_yaml_str(&bibliography(&[article.clone()]).unwrap()).unwrap();
        let entry = same.get("press").unwrap();
        assert_eq!(*entry.entry_type(), EntryType::Article);
        assert_eq!(entry.date().unwrap().month, Some(4));
        assert_eq!(entry.parents()[0].volume().unwrap().to_string(), "27");

        article.title = "On All Presses".to_owned();
        article.editions[0].year = Some(1990);
        let changed = from_yaml_str(&bibliography(&[article]).unwrap()).unwrap();
        let entry = changed.get("press").unwrap();
        assert_eq!(entry.title().unwrap().to_string(), "On All Presses");
        assert_eq!(entry.date().unwrap().year, 1990);
    }

    #[test]
    fn the_standard_edition_gives_the_translators() {
        let mut war = work("war-and-peace", "War and Peace", &["Tolstoy, Leo"], None);
        war.editions[0].translators = vec!["Maude, Louise".to_owned(), "Maude, Aylmer".to_owned()];

        let library = from_yaml_str(&bibliography(&[war]).unwrap()).unwrap();

        let affiliated = library.get("war-and-peace").unwrap().affiliated().unwrap();
        assert_eq!(affiliated.len(), 1);
        assert_eq!(affiliated[0].role, PersonRole::Translator);
        let names: Vec<&str> = affiliated[0]
            .names
            .iter()
            .filter_map(|person| person.given_name.as_deref())
            .collect();
        assert_eq!(names, ["Louise", "Aylmer"]);
    }

    const FILE: &str = "# My sources\nplato:\n  type: Book\n  title: Republic # the old one\n  author: Plato\n\natlas:\n  type: Book\n  title: Old Atlas\n  note: |\n    First line\n\n    Last line\n\n# The end\nzeno:\n  type: Misc\n  title: Letters\n";

    #[test]
    fn a_new_work_goes_to_the_end_of_the_file_and_the_file_stays_the_same() {
        let press = work("press", "On Presses", &["Plato"], Some(1984));

        let merged = with_work(FILE, &press).unwrap();

        assert!(merged.starts_with(FILE), "{merged}");
        let library = from_yaml_str(&merged).unwrap();
        assert_eq!(library.len(), 4);
        assert_eq!(library.get("press").unwrap().date().unwrap().year, 1984);
        assert_eq!(with_work(&merged, &press).unwrap(), merged);
    }

    #[test]
    fn the_entry_of_a_work_changes_in_its_place() {
        let atlas = work("atlas", "Atlas of Presses", &[], None);

        let merged = with_work(FILE, &atlas).unwrap();

        assert!(merged.starts_with("# My sources\nplato:\n  type: Book\n  title: Republic # the old one\n  author: Plato\n\natlas:\n"), "{merged}");
        assert!(
            merged.ends_with("\n\n# The end\nzeno:\n  type: Misc\n  title: Letters\n"),
            "{merged}"
        );
        let library = from_yaml_str(&merged).unwrap();
        assert_eq!(library.len(), 3);
        let entry = library.get("atlas").unwrap();
        assert_eq!(entry.title().unwrap().to_string(), "Atlas of Presses");
        assert!(entry.note().is_none());
    }

    #[test]
    fn a_file_without_entries_gets_the_work() {
        let atlas = work("atlas", "Atlas of Presses", &[], None);
        for text in ["", "\n", "# My sources", "{}\n"] {
            let merged = with_work(text, &atlas).unwrap();

            let library = from_yaml_str(&merged).unwrap();
            assert_eq!(library.len(), 1, "{merged}");
            assert!(library.get("atlas").is_some());
        }
    }

    #[test]
    fn a_file_in_a_different_form_keeps_its_entries() {
        let text = "{plato: {type: Book, title: Republic}, atlas: {type: Book, title: Old}}\n";
        let atlas = work("atlas", "Atlas of Presses", &[], None);

        let library = from_yaml_str(&with_work(text, &atlas).unwrap()).unwrap();

        assert_eq!(library.len(), 2);
        let title = |key: &str| library.get(key).unwrap().title().unwrap().to_string();
        assert_eq!(title("plato"), "Republic");
        assert_eq!(title("atlas"), "Atlas of Presses");
    }

    #[test]
    fn a_file_that_is_not_a_bibliography_is_an_error() {
        let atlas = work("atlas", "Atlas of Presses", &[], None);
        for text in ["- 1\n", "atlas: [\n", "atlas:\n  title: No type\n"] {
            assert!(
                matches!(with_work(text, &atlas), Err(MergeError::Read(_))),
                "{text}"
            );
        }
    }

    #[test]
    fn each_work_becomes_an_entry_with_its_key() {
        let yaml = bibliography(&[
            work(
                "field-notes",
                "Field Notes: A Handbook",
                &["Gutenberg, Johannes", "Plato"],
                Some(1455),
            ),
            work("atlas", "Atlas of Presses", &[], None),
        ])
        .unwrap();

        let library = from_yaml_str(&yaml).unwrap();
        let notes = library.get("field-notes").unwrap();
        assert_eq!(
            notes.title().unwrap().to_string(),
            "Field Notes: A Handbook"
        );
        let names: Vec<(&str, Option<&str>)> = notes
            .authors()
            .unwrap()
            .iter()
            .map(|person| (person.name.as_str(), person.given_name.as_deref()))
            .collect();
        assert_eq!(names, [("Gutenberg", Some("Johannes")), ("Plato", None)]);
        assert_eq!(notes.date().unwrap().year, 1455);
        let atlas = library.get("atlas").unwrap();
        assert_eq!(atlas.title().unwrap().to_string(), "Atlas of Presses");
        assert!(atlas.authors().is_none());
        assert!(atlas.date().is_none());
    }
}
