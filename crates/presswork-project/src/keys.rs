use presswork_data::{ANY_NAME, Key, Shape};

const CHOICE: &[&str] = &["true", "false"];

/// Each standard that `standards` accepts.
const STANDARDS: &[&str] = &[
    "a-1b", "a-1a", "a-2b", "a-2u", "a-2a", "a-3b", "a-3u", "a-3a", "a-4", "a-4f", "a-4e", "ua-1",
    "x-4", "1.4", "1.5", "1.6", "1.7", "2.0",
];

const SOURCE_CHECKS: [&str; 25] = [
    "unused-variable",
    "unused-import",
    "unused-figure",
    "repeated-label",
    "rule-without-effect",
    "heading-without-space",
    "space-before-footnote",
    "lost-character",
    "lost-label",
    "comment-in-text",
    "accidental-list",
    "quotes-in-string",
    "apostrophe-at-start",
    "space-from-function",
    "repeated-supplement",
    "typed-reference",
    "figure-without-caption",
    "typed-heading-number",
    "rule-without-number",
    "page-rule-in-text",
    "paragraph-rule-in-text",
    "hidden-name",
    "manual-layout",
    "hyphen-as-dash",
    "space-before-unit",
];
const OPTIONAL_CHECKS: [&str; 3] = ["manual-layout", "hyphen-as-dash", "space-before-unit"];

/// The keys of `presswork.toml`.
pub static MANIFEST_KEYS: [Key; 8] = [
    Key::new("project", "key-project", Shape::Table).with_keys(&[
        Key::new("name", "key-project-name", Shape::Text),
        Key::new("main", "key-project-main", Shape::Text),
        Key::new("typst", "key-project-typst", Shape::Text),
        Key::new(
            "typst-corrections",
            "key-project-typst-corrections",
            Shape::Plain,
        )
        .with_values(CHOICE),
    ]),
    Key::new("export", "key-export", Shape::Tables).with_keys(&[
        Key::new("name", "key-export-name", Shape::Text),
        Key::new("format", "key-export-format", Shape::Text)
            .with_values(&["pdf", "png", "svg", "epub"]),
        Key::new("main", "key-export-main", Shape::Text),
        Key::new("output", "key-export-output", Shape::Text),
        Key::new("standards", "key-export-standards", Shape::List).with_values(STANDARDS),
        Key::new("cover", "key-export-cover", Shape::Text),
        Key::new("icc-profile", "key-export-icc-profile", Shape::Text),
        Key::new("ppi", "key-export-ppi", Shape::Plain),
        Key::new("image-ppi", "key-export-image-ppi", Shape::Plain),
        Key::new("page-size", "key-export-page-size", Shape::Text),
        Key::new("colors", "key-export-colors", Shape::Text).with_values(&["cmyk", "gray"]),
        Key::new("bleed", "key-export-bleed", Shape::Text),
        Key::new("safe-margin", "key-export-safe-margin", Shape::Text),
        Key::new("max-ink", "key-export-max-ink", Shape::Plain),
    ]),
    Key::new("publication", "key-publication", Shape::Table).with_keys(&[
        Key::new("subtitle", "key-publication-subtitle", Shape::Text),
        Key::new("publisher", "key-publication-publisher", Shape::Text),
        Key::new("isbn", "key-publication-isbn", Shape::Text),
        Key::new("ebook-isbn", "key-publication-ebook-isbn", Shape::Text),
        Key::new("published", "key-publication-published", Shape::Text),
        Key::new("subjects", "key-publication-subjects", Shape::List),
        Key::new("thema", "key-publication-thema", Shape::List),
        Key::new("bisac", "key-publication-bisac", Shape::List),
        Key::new("description", "key-publication-description", Shape::Text),
        Key::new("rights", "key-publication-rights", Shape::Text),
        Key::new("binding", "key-publication-binding", Shape::Text)
            .with_values(&["paperback", "hardcover"]),
        Key::new("ink", "key-publication-ink", Shape::Text).with_values(&[
            "black",
            "standard-color",
            "premium-color",
        ]),
        Key::new("currency", "key-publication-currency", Shape::Text)
            .with_values(&["USD", "EUR", "GBP", "CAD", "AUD"]),
        Key::new("prices", "key-publication-prices", Shape::List),
        Key::new("ebook-prices", "key-publication-ebook-prices", Shape::List),
        Key::new("contributor", "key-publication-contributor", Shape::Tables).with_keys(&[
            Key::new("name", "key-publication-contributor-name", Shape::Text),
            Key::new("role", "key-publication-contributor-role", Shape::Text).with_values(&[
                "author",
                "editor",
                "translator",
                "illustrator",
                "photographer",
                "foreword",
                "introduction",
                "afterword",
            ]),
        ]),
    ]),
    Key::new("pages", "key-pages", Shape::Table).with_keys(&[Key::new(
        "room-after-italics",
        "key-pages-room-after-italics",
        Shape::Plain,
    )
    .with_values(CHOICE)]),
    Key::new("typeset", "key-typeset", Shape::Table).with_keys(&[
        Key::new("baseline-grid", "key-typeset-baseline-grid", Shape::Text),
        Key::new("baseline-start", "key-typeset-baseline-start", Shape::Text),
        Key::new("baseline-from", "key-typeset-baseline-from", Shape::Text)
            .with_values(&["page", "margin"]),
        Key::new("margins", "key-typeset-margins", Shape::Plain).with_values(CHOICE),
        Key::new("widows", "key-typeset-widows", Shape::Plain).with_values(CHOICE),
        Key::new("orphans", "key-typeset-orphans", Shape::Plain).with_values(CHOICE),
        Key::new(
            "stacked-hyphens",
            "key-typeset-stacked-hyphens",
            Shape::Plain,
        ),
        Key::new(
            "short-last-line",
            "key-typeset-short-last-line",
            Shape::Plain,
        ),
        Key::new("loose-spacing", "key-typeset-loose-spacing", Shape::Plain),
    ]),
    Key::new("source", "key-source", Shape::Table).with_keys(&[
        Key::new("ignore", "key-source-ignore", Shape::List).with_values(&SOURCE_CHECKS),
        Key::new("use", "key-source-use", Shape::List).with_values(&OPTIONAL_CHECKS),
    ]),
    Key::new("tests", "key-tests", Shape::Table).with_keys(&[Key::new(
        "before-export",
        "key-tests-before-export",
        Shape::Plain,
    )
    .with_values(CHOICE)]),
    Key::new("packages", "key-packages", Shape::Table).with_keys(&[Key::new(
        ANY_NAME,
        "key-packages-name",
        Shape::Table,
    )
    .with_keys(&[Key::new("git", "key-packages-git", Shape::Text)])]),
];

#[cfg(test)]
mod tests {
    use presswork_data::find;

    use super::*;
    use crate::manifest::{Manifest, PDF_ACCESSIBLE, PDF_ARCHIVES, PDF_PRINTER, PDF_VERSIONS};
    use crate::{PageSettings, Publication, TypesetSettings};

    fn names(path: &str) -> Vec<&'static str> {
        find(&MANIFEST_KEYS, &[path]).map_or_else(Vec::new, |key| {
            key.keys.iter().map(|key| key.name).collect()
        })
    }

    fn sorted(mut names: Vec<&'static str>) -> Vec<&'static str> {
        names.sort_unstable();
        names
    }

    #[test]
    fn each_field_of_the_manifest_is_a_key() {
        let fields = crate::manifest::tests::fields_of_tables();

        assert_eq!(
            sorted(MANIFEST_KEYS.iter().map(|key| key.name).collect()),
            sorted(fields.iter().map(|(table, _)| *table).collect())
        );
        for (table, fields) in fields {
            assert_eq!(sorted(names(table)), sorted(fields.to_vec()), "{table}");
        }
    }

    #[test]
    fn each_standard_is_a_value() {
        let expected: Vec<&str> = PDF_ARCHIVES
            .into_iter()
            .chain([PDF_ACCESSIBLE, PDF_PRINTER])
            .chain(PDF_VERSIONS)
            .collect();

        assert_eq!(STANDARDS, expected);
    }

    fn parsed(table: &str, key: &str, value: &str) -> Option<Manifest> {
        let brackets = if table == "export" {
            "[[export]]\nname = \"a\"".to_owned()
        } else {
            format!("[{table}]")
        };
        Manifest::parse(&format!(
            "[project]\nname = \"a\"\n\n{brackets}\n{key} = {value}\n"
        ))
        .ok()
    }

    #[test]
    fn the_project_reads_each_value() {
        let table = |name: &str| parsed(name, "other", "1");
        assert_eq!(
            table("typeset").map(|manifest| manifest.typeset),
            Some(TypesetSettings::default())
        );
        assert_eq!(
            table("pages").map(|manifest| manifest.pages),
            Some(PageSettings::default())
        );
        assert_eq!(
            table("publication").map(|manifest| manifest.publication),
            Some(Publication::default())
        );

        for (table, key, value) in [
            ("export", "format", "\"epub\""),
            ("export", "colors", "\"gray\""),
            ("typeset", "baseline-from", "\"margin\""),
        ] {
            let values = find(&MANIFEST_KEYS, &[table, key]).map(|key| key.values);
            assert!(
                values.is_some_and(|values| values.contains(&value.trim_matches('"'))),
                "{key}"
            );
            for value in values.unwrap_or_default() {
                assert!(
                    parsed(table, key, &format!("\"{value}\"")).is_some(),
                    "{key} = {value}"
                );
            }
        }
    }
}
