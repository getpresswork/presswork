use std::ops::Range;

use crate::Format;
use crate::outline::{Outline, Place};
use crate::schema::{ANY_NAME, Key, Shape, find, keys_in};
use crate::{line_start, toml, yaml};

/// The number of spaces before the keys of a new table, if the file has none.
const INDENT: usize = 2;

/// What the author can write at the cursor.
#[derive(Debug, Clone)]
pub struct Suggestions {
    /// The start of the text that a suggestion replaces.
    pub from: usize,
    /// Whether the suggestions are the values of a key.
    pub is_value: bool,
    pub items: Vec<Suggestion>,
}

#[derive(Debug, Clone)]
pub struct Suggestion {
    pub label: &'static str,
    /// The identifier of the text that describes what a key does.
    pub text: Option<&'static str>,
    pub insert: String,
    /// The cursor after the insertion.
    pub cursor: usize,
}

/// The keys and the values that are possible at the offset.
#[must_use]
pub fn suggest(
    format: Format,
    keys: &'static [Key],
    text: &str,
    offset: usize,
) -> Option<Suggestions> {
    let before = text.get(..offset)?;
    let place = match format {
        Format::Toml => toml::place(before),
        Format::Yaml => yaml::place(before),
    }?;
    let line = &text[offset..crate::line_end(text, offset)];
    let mut suggestions = match place {
        Place::Key {
            path,
            table,
            from,
            column,
        } => {
            let writer = Writer {
                format,
                column,
                step: step(text),
                has_value: line.trim_start().starts_with(['=', ':']),
            };
            let known = keys_in(keys, &path);
            let is_top = format == Format::Toml && path.is_empty();
            let used = used(&format.outline(text), table, offset, from);
            let items = known
                .iter()
                .filter(|key| key.name != ANY_NAME && !used.iter().any(|name| name == key.name))
                .map(|key| {
                    if is_top && matches!(key.shape, Shape::Table | Shape::Tables) {
                        header(key, "", "")
                    } else {
                        writer.key(key)
                    }
                })
                .collect();
            Suggestions {
                from,
                is_value: false,
                items,
            }
        }
        Place::Header { from, is_list } => Suggestions {
            from,
            is_value: false,
            items: headers(keys, text, offset, is_list, line),
        },
        Place::Value { path, from } => values(format, find(keys, &path)?, before, from, line)?,
    };
    let typed = before[suggestions.from..].to_lowercase();
    let items: Vec<Suggestion> = std::mem::take(&mut suggestions.items)
        .into_iter()
        .filter(|item| {
            item.label
                .trim_start_matches('[')
                .to_lowercase()
                .starts_with(&typed)
        })
        .filter(|item| typed.is_empty() || item.insert != before[suggestions.from..])
        .collect();
    (!items.is_empty()).then_some(Suggestions {
        items,
        ..suggestions
    })
}

/// The key at the offset, with its place.
#[must_use]
pub fn describe<'a>(
    keys: &'a [Key],
    outline: &Outline,
    offset: usize,
) -> Option<(Range<usize>, &'a Key)> {
    let entry = outline
        .entries
        .iter()
        .find(|entry| entry.key.contains(&offset))?;
    Some((entry.key.clone(), find(keys, &entry.path)?))
}

/// The keys that the table already has.
fn used(outline: &Outline, table: Option<usize>, offset: usize, from: usize) -> Vec<String> {
    let Some(table) = table else {
        return Vec::new();
    };
    outline
        .entries
        .iter()
        .filter(|entry| entry.table == table && !(from..=offset).contains(&entry.key.start))
        .map(|entry| entry.name().to_owned())
        .collect()
}

/// The smallest indent of the lines of the file.
pub(crate) fn step(text: &str) -> usize {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start_matches(' ').len())
        .filter(|indent| *indent > 0)
        .min()
        .unwrap_or(INDENT)
}

struct Writer {
    format: Format,
    column: usize,
    step: usize,
    /// The name replaces a name that already has a value.
    has_value: bool,
}

impl Writer {
    fn key(&self, key: &Key) -> Suggestion {
        let name = key.name;
        let (insert, after) = match (self.format, key.shape) {
            _ if self.has_value => (name.to_owned(), 0),
            (Format::Toml, Shape::Text) => (format!("{name} = \"\""), 1),
            (Format::Toml, Shape::Plain) => (format!("{name} = "), 0),
            (Format::Toml, Shape::List | Shape::Tables) => (format!("{name} = []"), 1),
            (Format::Toml, Shape::Table) => (format!("{name} = {{  }}"), 2),
            (Format::Yaml, Shape::Table) => {
                let indent = " ".repeat(self.column + self.step);
                (format!("{name}:\n{indent}"), 0)
            }
            (Format::Yaml, _) => (format!("{name}: "), 0),
        };
        Suggestion {
            label: name,
            text: Some(key.text),
            cursor: insert.len() - after,
            insert,
        }
    }
}

fn header(key: &Key, open: &str, close: &str) -> Suggestion {
    let (start, end) = if key.shape == Shape::Tables {
        ("[[", "]]")
    } else {
        ("[", "]")
    };
    let start = &start[open.len().min(start.len())..];
    let end = &end[close.len().min(end.len())..];
    let insert = format!("{start}{}{end}", key.name);
    // The cursor goes after the brackets that are already there.
    Suggestion {
        label: key.name,
        text: Some(key.text),
        cursor: insert.len(),
        insert,
    }
}

fn headers(
    keys: &'static [Key],
    text: &str,
    offset: usize,
    is_list: bool,
    line: &str,
) -> Vec<Suggestion> {
    let open = if is_list { "[[" } else { "[" };
    let brackets = line.len() - line.trim_start_matches(']').len();
    let close = &line[..brackets];
    let there: Vec<String> = Format::Toml
        .outline(&text[..line_start(text, offset)])
        .entries
        .into_iter()
        .filter(|entry| entry.table == 0)
        .map(|entry| entry.path.join("."))
        .collect();
    keys.iter()
        .filter(|key| match key.shape {
            Shape::Tables => true,
            Shape::Table => !is_list && !there.iter().any(|name| name == key.name),
            _ => false,
        })
        .map(|key| header(key, open, close))
        .collect()
}

fn values(format: Format, key: &Key, before: &str, from: usize, line: &str) -> Option<Suggestions> {
    let typed = &before[from..];
    let quote = typed.chars().next().filter(|first| "\"'".contains(*first));
    let from = from + usize::from(quote.is_some());
    // The text already has its last quotation mark.
    if quote.is_some_and(|quote| typed[1..].contains(quote)) {
        return None;
    }
    let is_word = |value: &str| value == "true" || value == "false";
    let items = key
        .values
        .iter()
        .map(|value| {
            let insert = match quote {
                Some(quote) if line.starts_with(quote) => (*value).to_owned(),
                Some(quote) => format!("{value}{quote}"),
                None if format == Format::Toml && !is_word(value) => format!("\"{value}\""),
                None => (*value).to_owned(),
            };
            Suggestion {
                label: value,
                text: None,
                cursor: insert.len(),
                insert,
            }
        })
        .collect();
    Some(Suggestions {
        from,
        is_value: true,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::tests::{BOOK, WORKS};

    /// The labels, and the text after the first suggestion. In the text, `|` is
    /// the cursor.
    fn suggested(
        format: Format,
        keys: &'static [Key],
        text: &str,
    ) -> Option<(Vec<&'static str>, String)> {
        let (before, after) = text.split_once('|')?;
        let found = suggest(format, keys, &format!("{before}{after}"), before.len())?;
        let first = found.items.first()?;
        let (start, end) = first.insert.split_at(first.cursor);
        Some((
            found.items.iter().map(|item| item.label).collect(),
            format!("{}{start}|{end}{after}", &before[..found.from]),
        ))
    }

    fn toml(text: &str) -> Option<(Vec<&'static str>, String)> {
        suggested(Format::Toml, &BOOK, text)
    }

    fn yaml(text: &str) -> Option<(Vec<&'static str>, String)> {
        suggested(Format::Yaml, &WORKS, text)
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "The tests compare it with an `Option`"
    )]
    fn some(labels: &[&'static str], text: &str) -> Option<(Vec<&'static str>, String)> {
        Some((labels.to_vec(), text.to_owned()))
    }

    #[test]
    fn an_empty_file_gets_the_tables() {
        assert_eq!(
            toml("|"),
            some(&["project", "export", "author"], "[project]|")
        );
        assert_eq!(toml("exp|"), some(&["export"], "[[export]]|"));
    }

    #[test]
    fn a_bracket_gets_the_tables_that_are_not_there() {
        assert_eq!(
            toml("[project]\n[|"),
            some(&["export", "author"], "[project]\n[[export]]|")
        );
        assert_eq!(toml("[au|]"), some(&["author"], "[author|]"));
        assert_eq!(toml("[[|"), some(&["export"], "[[export]]|"));
    }

    #[test]
    fn a_line_gets_the_keys_that_the_table_does_not_have() {
        assert_eq!(
            toml("[[export]]\nname = \"a\"\n\n[[export]]\nformat = \"pdf\"\n|"),
            some(
                &["name", "standards"],
                "[[export]]\nname = \"a\"\n\n[[export]]\nformat = \"pdf\"\nname = \"|\""
            )
        );
        assert_eq!(
            toml("[export]\nsta|"),
            some(&["standards"], "[export]\nstandards = [|]")
        );
        assert_eq!(
            toml("[project]\nty|"),
            some(&["typst-corrections"], "[project]\ntypst-corrections = |")
        );
        assert_eq!(
            toml("[author]\na|"),
            some(&["address"], "[author]\naddress = { | }")
        );
    }

    #[test]
    fn a_new_name_keeps_its_value() {
        assert_eq!(
            toml("[export]\nfo| = \"pdf\""),
            some(&["format"], "[export]\nformat| = \"pdf\"")
        );
    }

    #[test]
    fn a_value_gets_its_quotation_marks() {
        let labels = ["pdf", "png", "epub"];
        assert_eq!(
            toml("[export]\nformat = |"),
            some(&labels, "[export]\nformat = \"pdf\"|")
        );
        assert_eq!(
            toml("[export]\nformat = \"p|\""),
            some(&labels[..2], "[export]\nformat = \"pdf|\"")
        );
        assert_eq!(
            toml("[export]\nformat = \"e|"),
            some(&labels[2..], "[export]\nformat = \"epub\"|")
        );
        assert_eq!(
            toml("[export]\nstandards = [\"a-2b\", |]"),
            some(
                &["a-2b", "ua-1"],
                "[export]\nstandards = [\"a-2b\", \"a-2b\"|]"
            )
        );
        assert_eq!(
            toml("[project]\ntypst-corrections = f|"),
            some(&["false"], "[project]\ntypst-corrections = false|")
        );
    }

    #[test]
    fn a_complete_value_gets_no_suggestions() {
        assert_eq!(toml("[export]\nformat = \"pdf\"|"), None);
        assert_eq!(toml("[export]\nformat = \"pdf|\""), None);
        assert_eq!(toml("[export]\nname = |"), None);
        assert_eq!(toml("# format|"), None);
        assert_eq!(toml("[other]\n|"), None);
    }

    #[test]
    fn a_work_gets_the_fields_that_it_does_not_have() {
        assert_eq!(
            yaml("knuth:\n    type: book\n    |"),
            some(
                &["title", "author", "serial-number", "parent"],
                "knuth:\n    type: book\n    title: |"
            )
        );
        assert_eq!(
            yaml("knuth:\n    ser|"),
            some(&["serial-number"], "knuth:\n    serial-number:\n        |")
        );
        assert_eq!(
            yaml("knuth:\n  serial-number:\n    |"),
            some(&["doi"], "knuth:\n  serial-number:\n    doi: |")
        );
        assert_eq!(yaml("|"), None);
    }

    #[test]
    fn an_item_of_a_list_and_a_table_in_brackets_get_their_fields() {
        assert_eq!(
            yaml("knuth:\n  author:\n  - name: A\n    |"),
            some(
                &["given-name"],
                "knuth:\n  author:\n  - name: A\n    given-name: |"
            )
        );
        assert_eq!(
            yaml("knuth:\n  author:\n  - |"),
            some(&["name", "given-name"], "knuth:\n  author:\n  - name: |")
        );
        assert_eq!(
            yaml("knuth:\n  author: { name: A, g|"),
            some(
                &["given-name"],
                "knuth:\n  author: { name: A, given-name: |"
            )
        );
    }

    #[test]
    fn a_type_gets_the_known_types() {
        assert_eq!(
            yaml("knuth:\n  type: |"),
            some(
                &["article", "book", "periodical"],
                "knuth:\n  type: article|"
            )
        );
        assert_eq!(
            yaml("knuth:\n  parent:\n    type: pe|"),
            some(&["periodical"], "knuth:\n  parent:\n    type: periodical|")
        );
    }

    #[test]
    fn a_key_under_the_mouse_has_a_text() {
        let text = "[project]\nname = \"name\"\nother = 1\n";
        let outline = Format::Toml.outline(text);
        let described =
            |offset| describe(&BOOK, &outline, offset).map(|(range, key)| (&text[range], key.text));

        assert_eq!(described(2), Some(("project", "project")));
        assert_eq!(described(11), Some(("name", "project-name")));
        assert_eq!(described(19), None);
        assert_eq!(described(25), None);
    }
}
