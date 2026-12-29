//! The packages that a project gets from Git repositories.

use std::collections::BTreeMap;

use presswork_git::Address;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};

use crate::error::ProjectError;
use crate::manifest::editable;

const TABLE: &str = "packages";
const GIT: &str = "git";

/// The repository of each package, with the name of the package.
pub type Repositories = BTreeMap<String, Address>;

#[derive(Deserialize)]
pub(crate) struct Place {
    #[serde(deserialize_with = "address")]
    git: Address,
}

/// The TOML reader adds the place of the error in the text.
fn address<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Address, D::Error> {
    let text = String::deserialize(deserializer)?;
    Address::parse(&text).map_err(D::Error::custom)
}

pub(crate) fn repositories(places: BTreeMap<String, Place>) -> Repositories {
    places
        .into_iter()
        .map(|(name, place)| (name, place.git))
        .collect()
}

/// Writes the repository of a package. Without an address, the text does not name the
/// package after this.
pub(crate) fn with_repository(
    text: &str,
    name: &str,
    address: Option<&Address>,
) -> Result<String, ProjectError> {
    let mut document = editable(text)?;
    let table = document
        .entry(TABLE)
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or_else(|| ProjectError::InvalidManifest(format!("[{TABLE}] must be a table")))?;
    match address {
        Some(address) => {
            let mut place = toml_edit::InlineTable::new();
            place.insert(GIT, address.as_str().into());
            table.insert(name, toml_edit::value(place));
        }
        None => {
            table.remove(name);
        }
    }
    if table.is_empty() {
        document.remove(TABLE);
    }
    Ok(document.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Manifest, read_error};

    const BOOK: &str = "[project]\nname = \"Paper\"\n";
    const ADDRESS: &str = "https://example.org/press/letterhead";

    fn address() -> Address {
        Address::parse(ADDRESS).unwrap()
    }

    #[test]
    fn a_project_names_the_repository_of_a_package() {
        let text = format!("{BOOK}\n[packages]\nletterhead = {{ git = \"{ADDRESS}\" }}\n");

        let manifest = Manifest::parse(&text).unwrap();

        assert_eq!(
            manifest.packages,
            Repositories::from([("letterhead".to_owned(), address())])
        );
        assert_eq!(Manifest::parse(BOOK).unwrap().packages, Repositories::new());
    }

    #[test]
    fn an_address_that_is_not_correct_is_an_error_at_its_place() {
        let text = format!("{BOOK}\n[packages]\nletterhead = {{ git = \"/home/ann/paper\" }}\n");

        let error = read_error(&text).unwrap();

        assert!(error.message.contains("https://"), "{}", error.message);
        assert_eq!(&text[error.range], "\"/home/ann/paper\"");
    }

    #[test]
    fn a_package_goes_into_the_text_and_out_of_it() {
        let commented = format!("# The book of the paper.\n{BOOK}");

        let with = with_repository(&commented, "letterhead", Some(&address())).unwrap();
        assert_eq!(
            with,
            format!("{commented}\n[packages]\nletterhead = {{ git = \"{ADDRESS}\" }}\n")
        );

        let without = with_repository(&with, "letterhead", None).unwrap();
        assert_eq!(without, commented);
    }

    #[test]
    fn a_second_package_and_a_new_address_leave_the_first_one() {
        let other = Address::parse("git@example.org:press/tables.git").unwrap();
        let one = with_repository(BOOK, "letterhead", Some(&address())).unwrap();
        let two = with_repository(&one, "tables", Some(&other)).unwrap();
        let moved = with_repository(&two, "tables", Some(&address())).unwrap();

        let packages = Manifest::parse(&moved).unwrap().packages;

        assert_eq!(packages.get("letterhead"), Some(&address()));
        assert_eq!(packages.get("tables"), Some(&address()));
    }
}
