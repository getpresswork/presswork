use hayagriva::types::{
    Date, EntryType, FormatString, Person, PersonRole, PersonsWithRoles, Publisher,
};
use hayagriva::{Entry, Library};
use presswork_api::{NewWork, Work};

use crate::import::{read_entry, work_of};

#[derive(Debug, thiserror::Error)]
#[error("the bibliography cannot be written: {0}")]
pub struct BibliographyError(String);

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
    use hayagriva::io::from_yaml_str;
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
