use std::fs;
use std::path::Path;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use crate::error::ProjectError;
use crate::manifest::{MANIFEST, Manifest, editable, set_value};

const TABLE: &str = "publication";
const ISBN_DIGITS: usize = 13;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Publication {
    pub publisher: String,
    #[serde(deserialize_with = "text_of_value")]
    pub isbn: String,
    #[serde(deserialize_with = "text_of_value")]
    pub ebook_isbn: String,
    #[serde(deserialize_with = "text_of_value")]
    pub published: String,
    pub subjects: Vec<String>,
    pub description: String,
    pub rights: String,
    /// The kind of the printed copy, for its price.
    pub binding: String,
    pub ink: String,
    pub currency: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PublicationProblem {
    Isbn,
    EbookIsbn,
    SameIsbn,
    Published,
}

impl Publication {
    #[must_use]
    pub fn of_folder(root: &Path) -> Self {
        fs::read_to_string(root.join(MANIFEST))
            .ok()
            .and_then(|text| Manifest::parse(&text).ok())
            .map_or_else(Self::default, |manifest| manifest.publication)
    }

    #[must_use]
    pub fn problems(&self) -> Vec<PublicationProblem> {
        let mut problems = Vec::new();
        let is_wrong = |isbn: &str| !isbn.trim().is_empty() && !is_isbn(isbn);
        if is_wrong(&self.isbn) {
            problems.push(PublicationProblem::Isbn);
        }
        if is_wrong(&self.ebook_isbn) {
            problems.push(PublicationProblem::EbookIsbn);
        } else if is_isbn(&self.ebook_isbn) && digits(&self.isbn) == digits(&self.ebook_isbn) {
            problems.push(PublicationProblem::SameIsbn);
        }
        let published = self.published.trim();
        if !published.is_empty() && !is_date(published) {
            problems.push(PublicationProblem::Published);
        }
        problems
    }
}

fn text_of_value<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    match toml::Value::deserialize(deserializer)? {
        toml::Value::String(text) => Ok(text),
        toml::Value::Integer(number) => Ok(number.to_string()),
        toml::Value::Datetime(date) => Ok(date.to_string()),
        other => Err(D::Error::custom(format!(
            "expected a text, found {}",
            other.type_str()
        ))),
    }
}

pub(crate) fn with_publication(
    text: &str,
    publication: &Publication,
) -> Result<String, ProjectError> {
    let mut document = editable(text)?;
    let string = |text: &str| {
        let text = text.trim();
        (!text.is_empty()).then(|| toml_edit::Value::from(text))
    };
    let subjects: toml_edit::Array = publication
        .subjects
        .iter()
        .map(|subject| subject.trim())
        .filter(|subject| !subject.is_empty())
        .collect();
    let values = [
        ("publisher", string(&publication.publisher)),
        ("isbn", string(&publication.isbn)),
        ("ebook-isbn", string(&publication.ebook_isbn)),
        ("published", string(&publication.published)),
        (
            "subjects",
            (!subjects.is_empty()).then(|| toml_edit::Value::from(subjects)),
        ),
        ("description", string(&publication.description)),
        ("rights", string(&publication.rights)),
        ("binding", string(&publication.binding)),
        ("ink", string(&publication.ink)),
        ("currency", string(&publication.currency)),
    ];
    if document.get(TABLE).is_none() {
        if values.iter().all(|(_, value)| value.is_none()) {
            return Ok(text.to_owned());
        }
        document.insert(TABLE, toml_edit::table());
    }
    let table = document
        .get_mut(TABLE)
        .and_then(toml_edit::Item::as_table_like_mut)
        .ok_or_else(|| ProjectError::InvalidManifest("[publication] must be a table".to_owned()))?;
    for (key, value) in values {
        match value {
            Some(value) => set_value(table, key, value),
            None => {
                table.remove(key);
            }
        }
    }
    Ok(document.to_string())
}

fn digits(text: &str) -> Vec<u32> {
    text.chars()
        .filter_map(|character| character.to_digit(10))
        .collect()
}

#[must_use]
pub fn is_isbn(text: &str) -> bool {
    let is_written = text
        .trim()
        .chars()
        .all(|character| character.is_ascii_digit() || matches!(character, '-' | ' '));
    let digits = digits(text);
    let sum: u32 = digits
        .iter()
        .zip([1, 3].into_iter().cycle())
        .map(|(digit, weight)| digit * weight)
        .sum();
    is_written
        && digits.len() == ISBN_DIGITS
        && matches!(digits[..3], [9, 7, 8 | 9])
        && sum.is_multiple_of(10)
}

fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let number = |part: &str, digits: usize, limit: u32| {
        part.len() == digits
            && part
                .parse::<u32>()
                .is_ok_and(|number| (1..=limit).contains(&number))
    };
    match parts[..] {
        [year] => number(year, 4, 9999),
        [year, month] => number(year, 4, 9999) && number(month, 2, 12),
        [year, month, day] => number(year, 4, 9999) && number(month, 2, 12) && number(day, 2, 31),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Publication {
        Publication {
            publisher: "Field Press".to_owned(),
            isbn: "978-0-306-40615-7".to_owned(),
            ebook_isbn: "978-3-16-148410-0".to_owned(),
            published: "2026-12-22".to_owned(),
            subjects: vec!["Printing".to_owned(), "Paper".to_owned()],
            description: "A \"small\" handbook.".to_owned(),
            rights: "© 2026 Ann Field".to_owned(),
            binding: "hardcover".to_owned(),
            ink: "standard-color".to_owned(),
            currency: "EUR".to_owned(),
        }
    }

    #[test]
    fn the_details_go_into_the_manifest_and_back() {
        let text = "[project]\nname = \"Notes\"  # short\n\n[[export]]\nname = \"print\"\n";

        let changed = with_publication(text, &book()).unwrap();

        assert!(changed.starts_with(text));
        let manifest = Manifest::parse(&changed).unwrap();
        assert_eq!(manifest.publication, book());
        assert_eq!(manifest.exports.len(), 1);
    }

    #[test]
    fn a_change_keeps_the_comments_and_removes_empty_values() {
        let text = "[project]\nname = \"Notes\"\n\n[publication]\npublisher = \"Old\"  # the press\nrights = \"All\"\nseries = 3\n";
        let next = Publication {
            publisher: " Field Press ".to_owned(),
            subjects: vec![" ".to_owned()],
            ..Publication::default()
        };

        let changed = with_publication(text, &next).unwrap();

        assert_eq!(
            changed,
            "[project]\nname = \"Notes\"\n\n[publication]\npublisher = \"Field Press\"  # the press\nseries = 3\n"
        );
    }

    #[test]
    fn a_book_without_details_gets_no_table() {
        let text = "[project]\nname = \"Notes\"\n";

        let changed = with_publication(text, &Publication::default()).unwrap();

        assert_eq!(changed, text);
        assert!(with_publication("publication = 3\n", &book()).is_err());
    }

    #[test]
    fn a_number_and_a_date_can_have_no_quotation_marks() {
        let text = "[project]\nname = \"Notes\"\n\n[publication]\nisbn = 9780306406157\npublished = 2027-03-01\n";

        let publication = Manifest::parse(text).unwrap().publication;

        assert_eq!(publication.isbn, "9780306406157");
        assert_eq!(publication.published, "2027-03-01");
        assert_eq!(publication.problems(), []);
        assert!(Manifest::parse(&text.replace("9780306406157", "true")).is_err());
    }

    #[test]
    fn a_folder_gives_its_details() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(
            Publication::of_folder(folder.path()),
            Publication::default()
        );
        let text = with_publication("[project]\nname = \"Notes\"\n", &book()).unwrap();
        fs::write(folder.path().join(MANIFEST), text).unwrap();

        assert_eq!(Publication::of_folder(folder.path()), book());
    }

    #[test]
    fn wrong_numbers_and_dates_are_problems() {
        assert_eq!(book().problems(), []);
        assert_eq!(Publication::default().problems(), []);
        let wrong = Publication {
            isbn: "978-0-306-40615-8".to_owned(),
            ebook_isbn: "12".to_owned(),
            published: "December".to_owned(),
            ..book()
        };
        assert_eq!(
            wrong.problems(),
            [
                PublicationProblem::Isbn,
                PublicationProblem::EbookIsbn,
                PublicationProblem::Published
            ]
        );
        let same = Publication {
            ebook_isbn: "9780306406157".to_owned(),
            ..book()
        };
        assert_eq!(same.problems(), [PublicationProblem::SameIsbn]);
    }

    #[test]
    fn a_date_can_be_a_year_a_month_or_a_day() {
        for date in ["2026", "2026-12", "2026-12-22"] {
            assert!(is_date(date), "{date}");
        }
        for date in [
            "26",
            "2026-13",
            "2026-1",
            "2026-12-32",
            "2026-12-22-1",
            "22 December",
        ] {
            assert!(!is_date(date), "{date}");
        }
    }

    #[test]
    fn an_isbn_has_a_correct_check_digit() {
        assert!(is_isbn("978-3-16-148410-0"));
        assert!(is_isbn(" 9791034304257 "));
        assert!(!is_isbn("978-3-16-148410-1"));
        assert!(!is_isbn("5901234123457"));
        assert!(!is_isbn("0-306-40615-2"));
        assert!(!is_isbn("ISBN 978-3-16-148410-0"));
    }
}
