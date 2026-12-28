use std::ops::Range;

use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::outline::Outline;
use crate::schema::{ANY_NAME, Key, keys_in};
use crate::{Format, is_blank, line_end, line_start, toml};

const LONG_LIST: usize = 8;
/// The most different characters of a name that is probably a mistyped key.
const MOST_CHANGES: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub range: Range<usize>,
    pub kind: ProblemKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemKind {
    /// The message of the parser.
    Invalid(String),
    UnknownKey {
        name: String,
        /// A key with a similar name.
        similar: Option<&'static str>,
    },
}

/// The places where the text does not agree with its format.
#[must_use]
pub fn problems(format: Format, text: &str) -> Vec<Problem> {
    match format {
        Format::Toml => {
            let found = toml::problems(text);
            if found.is_empty() {
                return repeated_key(text).into_iter().collect();
            }
            found
        }
        Format::Yaml => yaml_problem(text).into_iter().collect(),
    }
}

/// A file with correct syntax can still give one key two values.
fn repeated_key(text: &str) -> Option<Problem> {
    let error = ::toml::from_str::<IgnoredAny>(text).err()?;
    Some(Problem::invalid(
        text,
        error.span().unwrap_or_default(),
        error.message(),
    ))
}

fn yaml_problem(text: &str) -> Option<Problem> {
    let error = serde_yaml::Deserializer::from_str(text)
        .find_map(|document| IgnoredAny::deserialize(document).err())?;
    let place = error.location().map_or(0, |place| place.index());
    Some(Problem::invalid(text, place..place, &error.to_string()))
}

impl Problem {
    /// A problem that a parser reports. If the range has no text, the problem is
    /// at the end of the text before it.
    #[must_use]
    pub fn invalid(text: &str, range: Range<usize>, message: &str) -> Self {
        let start = text.floor_char_boundary(range.start);
        let end = text.floor_char_boundary(range.end).max(start);
        let range = if is_blank(text, start..end) {
            marked(text, start)
        } else {
            start..end.min(line_end(text, start)).max(start)
        };
        Self {
            range,
            kind: ProblemKind::Invalid(short(message)),
        }
    }
}

/// The message without its list of the correct values, if the list is too long to
/// read. The list of the 30 types of works has each type two times.
#[must_use]
pub fn without_long_list(message: &str) -> String {
    const START: &str = ", expected one of `";
    if let Some(start) = message.find(START)
        && let Some(end) = message.rfind('`')
        && message[start..end].matches("`, `").count() >= LONG_LIST
    {
        return format!("{}{}", &message[..start], &message[end + 1..]);
    }
    message.to_owned()
}

/// The place is in the editor, so the message does not repeat it.
fn short(message: &str) -> String {
    let message = message.split(", while ").next().unwrap_or(message);
    let message = without_long_list(message);
    match message.rsplit_once(" at line ") {
        Some((text, place)) if place.starts_with(|first: char| first.is_ascii_digit()) => {
            text.to_owned()
        }
        _ => message,
    }
}

/// The text from the place to the end of its line, or the nearest line that has
/// text.
fn marked(text: &str, at: usize) -> Range<usize> {
    let content = |range: Range<usize>| {
        let line = &text[range.clone()];
        let start = range.start + line.len() - line.trim_start().len();
        start..start + line.trim().len()
    };
    let line = at..line_end(text, at);
    if !is_blank(text, line.clone()) {
        return content(line);
    }
    let above = text[..at].trim_end();
    if above.is_empty() {
        let below = text.len() - text.trim_start().len();
        return content(below..line_end(text, below));
    }
    content(line_start(above, above.len())..above.len())
}

/// Adds the unknown keys to the errors in the syntax. In YAML, the text after an
/// error can have a different meaning, so its keys do not count.
#[must_use]
pub fn with_unknown_keys(
    format: Format,
    syntax: Vec<Problem>,
    keys: &[Key],
    outline: &Outline,
) -> Vec<Problem> {
    let mut found: Vec<Problem> = unknown_keys(keys, outline)
        .into_iter()
        .filter(|unknown| {
            syntax.iter().all(|error| {
                unknown.range.end < error.range.start
                    || (format == Format::Toml && error.range.end < unknown.range.start)
            })
        })
        .collect();
    found.extend(syntax);
    found.sort_by_key(|problem| problem.range.start);
    found
}

/// The keys that are not in the list of known keys.
#[must_use]
pub fn unknown_keys(keys: &[Key], outline: &Outline) -> Vec<Problem> {
    outline
        .entries
        .iter()
        .filter_map(|entry| {
            let (name, table) = entry.path.split_last()?;
            let known = keys_in(keys, table);
            if known.is_empty()
                || known
                    .iter()
                    .any(|key| key.name == name || key.name == ANY_NAME)
            {
                return None;
            }
            Some(Problem {
                range: entry.key.clone(),
                kind: ProblemKind::UnknownKey {
                    name: name.clone(),
                    similar: similar(known, name),
                },
            })
        })
        .collect()
}

fn similar(known: &[Key], name: &str) -> Option<&'static str> {
    let written = name.to_lowercase().replace('_', "-");
    known
        .iter()
        .map(|key| (strsim::osa_distance(key.name, &written), key.name))
        .filter(|(changes, key)| *changes <= MOST_CHANGES && *changes < key.len())
        .min()
        .map(|(_, key)| key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::tests::{BOOK, WORKS};

    fn unknown<'a>(
        format: Format,
        keys: &[Key],
        text: &'a str,
    ) -> Vec<(&'a str, Option<&'static str>)> {
        unknown_keys(keys, &format.outline(text))
            .into_iter()
            .filter_map(|problem| match problem.kind {
                ProblemKind::UnknownKey { similar, .. } => Some((&text[problem.range], similar)),
                ProblemKind::Invalid(_) => None,
            })
            .collect()
    }

    #[test]
    fn a_mistyped_key_gets_the_name_of_a_similar_key() {
        let text = "[project]\nnmae = \"A\"\ntypst_corrections = true\n\n[[exprt]]\nname = \"b\"\n\n[[export]]\npaper = 1\n";

        assert_eq!(
            unknown(Format::Toml, &BOOK, text),
            [
                ("nmae", Some("name")),
                ("typst_corrections", Some("typst-corrections")),
                ("exprt", Some("export")),
                ("paper", None),
            ]
        );
    }

    #[test]
    fn a_table_can_permit_all_names() {
        let text = "knuth:\n  type: book\n  tilte: A\n  serial-number:\n    lccn: 1\n";

        assert_eq!(
            unknown(Format::Yaml, &WORKS, text),
            [("tilte", Some("title"))]
        );
    }

    fn invalid(text: &str) -> Option<(&str, String)> {
        let problem = yaml_problem(text)?;
        let ProblemKind::Invalid(message) = problem.kind else {
            return None;
        };
        Some((&text[problem.range], message))
    }

    #[test]
    fn an_error_in_yaml_has_a_place_and_a_message() {
        assert_eq!(invalid("a: 1\nb:\n  - c\n"), None);
        assert_eq!(invalid(""), None);
        assert_eq!(invalid("a: 1\n---\nb: 2\n"), None);
        assert_eq!(
            invalid("título: x\na: b: c\n"),
            Some((
                ": c",
                "mapping values are not allowed in this context".to_owned()
            ))
        );
        assert_eq!(
            invalid("a: [1, 2\n\n"),
            Some(("a: [1, 2", "did not find expected ',' or ']'".to_owned()))
        );
    }

    #[test]
    fn a_long_list_of_values_is_not_in_the_message() {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"].join("`, `");

        assert_eq!(
            without_long_list(&format!(
                "failed (unknown variant `x`, expected one of `{names}` at line 2)"
            )),
            "failed (unknown variant `x` at line 2)"
        );
        let short = "unknown variant `x`, expected one of `pdf`, `png`";
        assert_eq!(without_long_list(short), short);
        assert_eq!(without_long_list("a `b`"), "a `b`");
    }

    #[test]
    fn unknown_keys_stay_beside_an_error() {
        let found = |format: Format, keys: &[Key], text: &str| {
            let outline = format.outline(text);
            with_unknown_keys(format, problems(format, text), keys, &outline)
                .into_iter()
                .map(|problem| text[problem.range].to_owned())
                .collect::<Vec<_>>()
        };

        assert_eq!(
            found(
                Format::Toml,
                &BOOK,
                "[project]\nnaem = 1\nna\n[project.x]\n[exprt]\n"
            ),
            ["naem", "na", "project.x", "exprt"]
        );
        assert_eq!(
            found(
                Format::Yaml,
                &WORKS,
                "a:\n  tilte: b\nb: \"c\nd:\n  tilte: b\n"
            )
            .first(),
            Some(&"tilte".to_owned())
        );
    }

    #[test]
    fn a_repeated_key_is_a_problem() {
        let text = "a = 1\nb = 2\na = 3\n";
        let found = problems(Format::Toml, text);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].range, 12..13);
    }

    #[test]
    fn a_problem_in_a_table_marks_its_first_line() {
        let text = "[a]\nb = 1\nc = 2\n";
        let marked = |range| &text[Problem::invalid(text, range, "no").range];

        assert_eq!(marked(0..text.len()), "[a]");
        assert_eq!(marked(4..9), "b = 1");
        assert_eq!(marked(text.len()..text.len()), "c = 2");
    }
}
