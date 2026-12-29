use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

/// The "Packages" workflow writes this file. Refer to `docs/src/design/toolchains.md`.
const BUNDLED: &str = include_str!("../packages.json");

static TESTS: LazyLock<PackageTests> =
    LazyLock::new(|| PackageTests::parse(BUNDLED).unwrap_or_default());

/// How a package of Typst Universe works in the Typst of Presswork.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Compatibility {
    Works,
    /// It works, but some pages are not the same as with the official Typst.
    Pages,
    Fails,
}

/// The results of the tests of the packages of Typst Universe.
#[derive(Debug, Default, Deserialize)]
pub struct PackageTests {
    typst: String,
    packages: HashMap<String, (String, Compatibility)>,
}

impl PackageTests {
    #[must_use]
    pub fn bundled() -> &'static Self {
        &TESTS
    }

    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// The result for a version of a package, if the tests used the same version of Typst.
    #[must_use]
    pub fn result(&self, typst: &str, name: &str, version: &str) -> Option<Compatibility> {
        self.packages
            .get(name)
            .filter(|(tested, _)| self.typst == typst && tested == version)
            .map(|(_, result)| *result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PackageTests {
        PackageTests::parse(
            r#"{"typst": "0.15.1", "packages": {"arrows": ["0.5.7", "works"], "old": ["0.1.0", "fails"]}}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_tested_version_has_a_result() {
        assert_eq!(
            sample().result("0.15.1", "arrows", "0.5.7"),
            Some(Compatibility::Works)
        );
    }

    #[test]
    fn a_version_without_a_test_has_no_result() {
        assert_eq!(sample().result("0.15.1", "arrows", "0.5.8"), None);
    }

    #[test]
    fn the_results_of_an_older_typst_do_not_count() {
        assert_eq!(sample().result("0.16.0", "arrows", "0.5.7"), None);
    }

    #[test]
    fn the_bundled_file_has_the_results_of_all_packages() {
        let tests = PackageTests::parse(BUNDLED).unwrap();

        assert!(tests.packages.len() > 1000);
    }
}
