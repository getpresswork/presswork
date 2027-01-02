use std::fs;
use std::path::Path;

use presswork_trade::onix::{Price, Role, is_bisac, is_thema};
use presswork_trade::{Isbn, is_isbn};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use crate::error::ProjectError;
use crate::manifest::{MANIFEST, Manifest, editable, set_value};

const TABLE: &str = "publication";
const CONTRIBUTORS: &str = "contributor";

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Publication {
    pub subtitle: String,
    pub publisher: String,
    #[serde(deserialize_with = "text_of_value")]
    pub isbn: String,
    #[serde(deserialize_with = "text_of_value")]
    pub ebook_isbn: String,
    #[serde(deserialize_with = "text_of_value")]
    pub published: String,
    pub subjects: Vec<String>,
    /// Codes of the two schemes for subjects that shops use.
    pub thema: Vec<String>,
    pub bisac: Vec<String>,
    pub description: String,
    pub rights: String,
    /// The kind of the printed copy, for its price.
    pub binding: String,
    pub ink: String,
    pub currency: String,
    /// The prices for the reader, for example `24.00 EUR`.
    pub prices: Vec<String>,
    pub ebook_prices: Vec<String>,
    /// If the list is empty, the persons are the authors of the document.
    #[serde(rename = "contributor")]
    pub contributors: Vec<Contributor>,
}

/// A person who has a part in the book.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Contributor {
    pub name: String,
    /// A word of [`Role`]. An empty word is an author.
    pub role: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PublicationProblem {
    Isbn,
    EbookIsbn,
    SameIsbn,
    Published,
    Thema,
    Bisac,
    Prices,
    EbookPrices,
    Role,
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
        } else if is_same(&self.isbn, &self.ebook_isbn) {
            problems.push(PublicationProblem::SameIsbn);
        }
        let published = self.published.trim();
        if !published.is_empty() && !is_date(published) {
            problems.push(PublicationProblem::Published);
        }
        let is_price = |text: &str| Price::parse(text).is_some();
        let is_role = |role: &str| role.trim().is_empty() || Role::of_word(role).is_some();
        let mut roles = self.contributors.iter();
        let lists = [
            (
                self.thema.iter().all(|code| is_thema(code)),
                PublicationProblem::Thema,
            ),
            (
                self.bisac.iter().all(|code| is_bisac(code)),
                PublicationProblem::Bisac,
            ),
            (
                self.prices.iter().all(|price| is_price(price)),
                PublicationProblem::Prices,
            ),
            (
                self.ebook_prices.iter().all(|price| is_price(price)),
                PublicationProblem::EbookPrices,
            ),
            (
                roles.all(|person| is_role(&person.role)),
                PublicationProblem::Role,
            ),
        ];
        problems.extend(
            lists
                .into_iter()
                .filter(|(is_correct, _)| !is_correct)
                .map(|(_, problem)| problem),
        );
        problems
    }
}

fn is_same(isbn: &str, other: &str) -> bool {
    match (Isbn::parse(isbn), Isbn::parse(other)) {
        (Some(isbn), Some(other)) => isbn.digits() == other.digits(),
        _ => false,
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
    let list = |texts: &[String]| {
        let texts: toml_edit::Array = texts
            .iter()
            .map(|text| text.trim())
            .filter(|text| !text.is_empty())
            .collect();
        (!texts.is_empty()).then(|| toml_edit::Value::from(texts))
    };
    let known = Manifest::parse(text).map(|manifest| manifest.publication.contributors);
    let has_new_persons = known.is_ok_and(|known| known != publication.contributors);
    let values = [
        ("subtitle", string(&publication.subtitle)),
        ("publisher", string(&publication.publisher)),
        ("isbn", string(&publication.isbn)),
        ("ebook-isbn", string(&publication.ebook_isbn)),
        ("published", string(&publication.published)),
        ("subjects", list(&publication.subjects)),
        ("thema", list(&publication.thema)),
        ("bisac", list(&publication.bisac)),
        ("description", string(&publication.description)),
        ("rights", string(&publication.rights)),
        ("binding", string(&publication.binding)),
        ("ink", string(&publication.ink)),
        ("currency", string(&publication.currency)),
        ("prices", list(&publication.prices)),
        ("ebook-prices", list(&publication.ebook_prices)),
    ];
    if document.get(TABLE).is_none() {
        if !has_new_persons && values.iter().all(|(_, value)| value.is_none()) {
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
    if has_new_persons {
        table.remove(CONTRIBUTORS);
        let persons = tables_of(&publication.contributors);
        if !persons.is_empty() {
            table.insert(CONTRIBUTORS, toml_edit::Item::ArrayOfTables(persons));
        }
    }
    Ok(document.to_string())
}

fn tables_of(contributors: &[Contributor]) -> toml_edit::ArrayOfTables {
    contributors
        .iter()
        .filter(|person| !person.name.trim().is_empty())
        .map(|person| {
            let mut table = toml_edit::Table::new();
            table.insert("name", toml_edit::value(person.name.trim()));
            if !person.role.trim().is_empty() {
                table.insert("role", toml_edit::value(person.role.trim()));
            }
            table
        })
        .collect()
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

    fn person(name: &str, role: &str) -> Contributor {
        Contributor {
            name: name.to_owned(),
            role: role.to_owned(),
        }
    }

    fn book() -> Publication {
        Publication {
            subtitle: "A handbook".to_owned(),
            publisher: "Field Press".to_owned(),
            isbn: "978-0-306-40615-7".to_owned(),
            ebook_isbn: "978-3-16-148410-0".to_owned(),
            published: "2026-12-22".to_owned(),
            subjects: vec!["Printing".to_owned(), "Paper".to_owned()],
            thema: vec!["TDPP".to_owned()],
            bisac: vec!["TEC014000".to_owned()],
            description: "A \"small\" handbook.".to_owned(),
            rights: "© 2026 Ann Field".to_owned(),
            binding: "hardcover".to_owned(),
            ink: "standard-color".to_owned(),
            currency: "EUR".to_owned(),
            prices: vec!["24.00 EUR".to_owned(), "26.00 USD".to_owned()],
            ebook_prices: vec!["12.00 EUR".to_owned()],
            contributors: vec![person("Ann Field", ""), person("Bob Miles", "editor")],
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
