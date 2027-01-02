use std::ops::Range;

use presswork_data::{
    Entry, Format, Outline, Problem, ProblemKind, problems, unknown_keys, with_unknown_keys,
};

use crate::error::ProfileProblem;
use crate::keys::MANIFEST_KEYS;
use crate::manifest::{Manifest, read_error};
use crate::publication::PublicationProblem;

/// A problem at a place in the text of `presswork.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestProblem {
    pub range: Range<usize>,
    pub kind: ManifestProblemKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestProblemKind {
    /// The text is not correct, or a key is not known.
    Data(ProblemKind),
    Profile(ProfileProblem),
    Publication(PublicationProblem),
}

impl From<Problem> for ManifestProblem {
    fn from(problem: Problem) -> Self {
        Self {
            range: problem.range,
            kind: ManifestProblemKind::Data(problem.kind),
        }
    }
}

#[must_use]
pub fn manifest_problems(text: &str, outline: &Outline) -> Vec<ManifestProblem> {
    let syntax = problems(Format::Toml, text);
    if !syntax.is_empty() {
        return with_unknown_keys(Format::Toml, syntax, &MANIFEST_KEYS, outline)
            .into_iter()
            .map(ManifestProblem::from)
            .collect();
    }
    let mut found: Vec<ManifestProblem> = unknown_keys(&MANIFEST_KEYS, outline)
        .into_iter()
        .map(ManifestProblem::from)
        .collect();
    if let Some(error) = read_error(text) {
        found.push(Problem::invalid(text, error.range, &error.message).into());
    }
    if let Ok(manifest) = Manifest::parse(text) {
        found.extend(profile_problems(&manifest, outline));
        found.extend(publication_problems(&manifest, outline));
    }
    found.sort_by_key(|problem| problem.range.start);
    found
}

fn profile_problems(manifest: &Manifest, outline: &Outline) -> Vec<ManifestProblem> {
    let mut found = Vec::new();
    for (index, profile) in manifest.exports.iter().enumerate() {
        let entries = outline.table("export", index);
        let others: Vec<_> = manifest
            .exports
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, profile)| profile.clone())
            .collect();
        for problem in profile.problems(&others, &manifest.main) {
            if let Some(range) = place(&entries, key_of(problem)) {
                found.push(ManifestProblem {
                    range,
                    kind: ManifestProblemKind::Profile(problem),
                });
            }
        }
    }
    found
}

/// The value of the key, or the first key of the table if the key is missing.
fn place(entries: &[&Entry], key: &str) -> Option<Range<usize>> {
    let entry = entries.iter().find(|entry| entry.name() == key);
    match entry {
        Some(entry) if !entry.value.is_empty() => Some(entry.value.clone()),
        _ => Some(entries.first()?.key.clone()),
    }
}

fn key_of(problem: ProfileProblem) -> &'static str {
    match problem {
        ProfileProblem::NoName | ProfileProblem::NameUsed => "name",
        ProfileProblem::OutputOutside
        | ProfileProblem::OutputName
        | ProfileProblem::OutputExtension => "output",
        ProfileProblem::MainOutside => "main",
        ProfileProblem::CoverOutside => "cover",
        ProfileProblem::IccOutside => "icc-profile",
        ProfileProblem::NoIccProfile | ProfileProblem::Standards => "standards",
        ProfileProblem::Ink => "max-ink",
        ProfileProblem::Ppi => "ppi",
        ProfileProblem::ImagePpi => "image-ppi",
    }
}

fn publication_problems(manifest: &Manifest, outline: &Outline) -> Vec<ManifestProblem> {
    manifest
        .publication
        .problems()
        .into_iter()
        .filter_map(|problem| {
            let key = match problem {
                PublicationProblem::Isbn => "isbn",
                PublicationProblem::EbookIsbn | PublicationProblem::SameIsbn => "ebook-isbn",
                PublicationProblem::Published => "published",
                PublicationProblem::Thema => "thema",
                PublicationProblem::Bisac => "bisac",
                PublicationProblem::Prices => "prices",
                PublicationProblem::EbookPrices => "ebook-prices",
                PublicationProblem::Role => "contributor",
            };
            Some(ManifestProblem {
                range: outline.entry(&["publication", key])?.value.clone(),
                kind: ManifestProblemKind::Publication(problem),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(&str, ManifestProblemKind)> {
        manifest_problems(text, &Format::Toml.outline(text))
            .into_iter()
            .map(|problem| (&text[problem.range], problem.kind))
            .collect()
    }

    fn invalid(message: &str) -> ManifestProblemKind {
        ManifestProblemKind::Data(ProblemKind::Invalid(message.to_owned()))
    }

    #[test]
    fn a_correct_manifest_has_no_problems() {
        assert_eq!(
            found("[project]\nname = \"A\"\n\n[[export]]\nname = \"print\"\n"),
            []
        );
    }

    #[test]
    fn a_text_that_is_not_toml_has_only_the_errors_of_its_syntax() {
        assert_eq!(
            found("[project]\nnaem = \n"),
            [("naem =", invalid("key with no value"))]
        );
    }

    #[test]
    fn a_wrong_value_has_its_place() {
        assert_eq!(
            found("[project]\nname = 1\n"),
            [("1", invalid("invalid type: integer `1`, expected a string"))]
        );
        assert_eq!(
            found("[project]\nname = \"A\"\n[typeset]\nloose-spacing = 90\n"),
            [(
                "90",
                invalid("the loose-spacing in [typeset] must be 100 or more")
            )]
        );
    }

    #[test]
    fn a_missing_table_is_a_problem_at_the_first_line() {
        assert_eq!(
            found("\n[typeset]\nwidows = true\n"),
            [("[typeset]", invalid("missing field `project`"))]
        );
    }

    #[test]
    fn an_unknown_key_is_a_problem() {
        assert_eq!(
            found("[project]\nname = \"A\"\nmian = \"b.typ\"\n"),
            [(
                "mian",
                ManifestProblemKind::Data(ProblemKind::UnknownKey {
                    name: "mian".to_owned(),
                    similar: Some("main"),
                })
            )]
        );
    }

    #[test]
    fn a_problem_of_a_profile_is_at_its_key() {
        let text = "[project]\nname = \"A\"\n\n[[export]]\nname = \"a\"\n\n[[export]]\nname = \"a\"\nmax-ink = 20\nstandards = [\"x-4\"]\n";

        assert_eq!(
            found(text),
            [
                (
                    "\"a\"",
                    ManifestProblemKind::Profile(ProfileProblem::NameUsed)
                ),
                (
                    "\"a\"",
                    ManifestProblemKind::Profile(ProfileProblem::NameUsed)
                ),
                ("20", ManifestProblemKind::Profile(ProfileProblem::Ink)),
                (
                    "[\"x-4\"]",
                    ManifestProblemKind::Profile(ProfileProblem::NoIccProfile)
                ),
            ]
        );
    }

    #[test]
    fn a_wrong_isbn_is_a_problem() {
        assert_eq!(
            found("[project]\nname = \"A\"\n[publication]\nisbn = \"978-1\"\n"),
            [(
                "\"978-1\"",
                ManifestProblemKind::Publication(PublicationProblem::Isbn)
            )]
        );
    }
}
