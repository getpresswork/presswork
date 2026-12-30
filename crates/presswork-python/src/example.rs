use std::path::Path;

use crate::setup::PACKAGE;

const BOOK: &str = include_str!("../templates/examples_book.py");
const FOR_PACKAGE: &str = include_str!("../templates/examples_package.py");

/// A test that an author can add to a file and then change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    pub name: &'static str,
    /// The complete function.
    pub text: &'static str,
    /// The module and the name of each import that the function uses.
    pub imports: Vec<(&'static str, &'static str)>,
}

/// The examples for a book, or for a package if the project is one.
#[must_use]
pub fn examples(root: &Path) -> Vec<Example> {
    let is_package = root.join(PACKAGE).is_file();
    read(if is_package { FOR_PACKAGE } else { BOOK })
}

fn read(file: &'static str) -> Vec<Example> {
    let mut parts = file.split("\n\n\n");
    let head = parts.next().unwrap_or_default();
    let imports: Vec<_> = head.lines().filter_map(import).flatten().collect();
    parts
        .filter_map(|part| {
            let text = part.trim_end();
            let (name, _) = text.strip_prefix("def ")?.split_once('(')?;
            let is_used = |(_, name): &(_, &str)| has_word(text, name);
            Some(Example {
                name,
                text,
                imports: imports.iter().copied().filter(is_used).collect(),
            })
        })
        .collect()
}

/// The names of a line as `from presswork import Layout, about`.
fn import(line: &'static str) -> Option<impl Iterator<Item = (&'static str, &'static str)>> {
    let (module, names) = line.strip_prefix("from ")?.split_once(" import ")?;
    Some(names.split(", ").map(move |name| (module, name)))
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|sign: char| !sign.is_alphanumeric() && sign != '_')
        .any(|other| other == word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_example_is_a_test_with_its_imports() {
        for file in [BOOK, FOR_PACKAGE] {
            let found = read(file);

            assert_eq!(found.len(), file.matches("\ndef test_").count());
            for example in found {
                assert!(example.name.starts_with("test_the_") || example.name.starts_with("test_"));
                assert!(example.text.contains("assert "), "{}", example.name);
                assert_ne!(example.imports, []);
            }
        }
    }

    #[test]
    fn an_example_imports_only_what_it_uses() {
        let found = read(BOOK);
        let imports = |name: &str| {
            let example = found.iter().find(|example| example.name == name);
            example.unwrap().imports.clone()
        };

        assert_eq!(
            imports("test_the_pages_fill_complete_sheets"),
            [("presswork", "Layout")]
        );
        assert_eq!(
            imports("test_the_headings_have_the_same_space_above"),
            [
                ("presswork", "Layout"),
                ("presswork", "about"),
                ("presswork.typst", "mm")
            ]
        );
    }

    #[test]
    fn a_package_has_examples_of_its_own() {
        let folder = tempfile::tempdir().unwrap();
        let book = examples(folder.path());
        std::fs::write(folder.path().join(PACKAGE), "").unwrap();

        assert_ne!(examples(folder.path()), book);
    }
}
