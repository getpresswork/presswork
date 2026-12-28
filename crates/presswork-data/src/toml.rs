use std::ops::Range;

use toml_parser::decoder::ScalarKind;
use toml_parser::parser::{Event, EventKind, RecursionGuard, parse_document};
use toml_parser::{Expected, ParseError, Source, Span};

use crate::outline::{Entry, Outline, Place, Token, TokenKind};
use crate::problem::{Problem, ProblemKind};
use crate::{is_blank, line_end, line_start};

/// A file with deeper tables gets no colors in them.
const DEEPEST: u32 = 128;

pub(crate) fn outline(text: &str) -> Outline {
    read(text).outline
}

/// What the author can write at the end of the text.
pub(crate) fn place(text: &str) -> Option<Place> {
    read(text).place
}

pub(crate) fn problems(text: &str) -> Vec<Problem> {
    read(text)
        .errors
        .iter()
        .map(|error| Problem {
            range: marked(text, error),
            kind: ProblemKind::Invalid(message(error)),
        })
        .collect()
}

pub(crate) fn folds(text: &str, outline: &Outline) -> Vec<(usize, usize)> {
    let starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let line_of = |offset: usize| starts.partition_point(|start| *start <= offset) - 1;
    let headers: Vec<usize> = outline
        .tokens
        .iter()
        .filter(|token| token.kind == TokenKind::Header)
        .map(|token| line_of(token.range.start))
        .collect();
    let is_space = |line: usize| {
        let rest = &text[starts[line]..line_end(text, starts[line])];
        rest.trim().is_empty() || rest.trim_start().starts_with('#')
    };
    let mut folds: Vec<(usize, usize)> = headers
        .iter()
        .enumerate()
        .map(|(index, header)| {
            // A comment above the next table is a part of that table.
            let mut last = headers.get(index + 1).map_or(starts.len(), |next| *next) - 1;
            while last > *header && is_space(last) {
                last -= 1;
            }
            (*header, last)
        })
        .chain(
            outline
                .entries
                .iter()
                .map(|entry| (line_of(entry.key.start), line_of(entry.value.end))),
        )
        .filter(|(first, last)| first < last)
        .collect();
    folds.sort_unstable();
    folds.dedup_by_key(|(first, _)| *first);
    folds
}

fn message(error: &ParseError) -> String {
    let expected: Vec<String> = error
        .expected()
        .unwrap_or_default()
        .iter()
        .filter_map(|expected| match expected {
            Expected::Literal(literal) => Some(format!("`{literal}`")),
            Expected::Description(description) => Some((*description).to_owned()),
            _ => None,
        })
        .collect();
    if expected.is_empty() {
        error.description().to_owned()
    } else {
        format!("{}, expected {}", error.description(), expected.join(", "))
    }
}

/// The text to underline. An error at the end of a line has no text of its own.
fn marked(text: &str, error: &ParseError) -> Range<usize> {
    let spans = [error.unexpected(), error.context()];
    let mut ranges = spans.into_iter().flatten().map(range_of);
    if let Some(range) = ranges.find(|range| !range.is_empty() && !is_blank(text, range.clone())) {
        return range;
    }
    let at = error
        .unexpected()
        .or(error.context())
        .map_or(0, |span| span.start())
        .min(text.len());
    let line = line_start(text, at)..line_end(text, at);
    let content = &text[line.clone()];
    let start = line.start + content.len() - content.trim_start().len();
    start..start.max(line.start + content.trim_end().len())
}

fn range_of(span: Span) -> Range<usize> {
    span.start()..span.end()
}

/// A list or a table in the value of a key.
enum Container {
    List,
    Table {
        path: Vec<String>,
        table: usize,
        entry: Option<usize>,
    },
}

struct Reader<'a> {
    text: &'a str,
    source: Source<'a>,
    outline: Outline,
    errors: Vec<ParseError>,
    /// The table of the last header.
    header: Vec<String>,
    table: usize,
    tables: usize,
    is_header: Option<usize>,
    /// The parts of the current key, for example two for `a.b`.
    names: Vec<(String, Range<usize>)>,
    /// The entry that gets the next value.
    entry: Option<usize>,
    containers: Vec<Container>,
    place: Option<Place>,
}

fn read(text: &str) -> Reader<'_> {
    let source = Source::new(text);
    let tokens = source.lex().into_vec();
    let mut events: Vec<Event> = Vec::new();
    let mut errors = Vec::new();
    let mut receiver = |event| events.push(event);
    parse_document(
        &tokens,
        &mut RecursionGuard::new(&mut receiver, DEEPEST),
        &mut errors,
    );
    let mut reader = Reader {
        text,
        source,
        outline: Outline::default(),
        errors,
        header: Vec::new(),
        table: 0,
        tables: 0,
        is_header: None,
        names: Vec::new(),
        entry: None,
        containers: Vec::new(),
        place: Some(Place::Key {
            path: Vec::new(),
            table: Some(0),
            from: 0,
            column: 0,
        }),
    };
    for event in &events {
        reader.event(event);
    }
    reader
}

impl Reader<'_> {
    fn event(&mut self, event: &Event) {
        let span = range_of(event.span());
        match event.kind() {
            EventKind::StdTableOpen | EventKind::ArrayTableOpen => {
                self.is_header = Some(span.start);
                self.names.clear();
                self.place = Some(Place::Header {
                    from: span.end,
                    is_list: event.kind() == EventKind::ArrayTableOpen,
                });
            }
            EventKind::StdTableClose | EventKind::ArrayTableClose => self.end_header(span.end),
            EventKind::SimpleKey => self.name(event, span),
            EventKind::KeySep => {
                self.token(span.clone(), TokenKind::Mark);
                self.place = self.key_place(span.end);
            }
            EventKind::KeyValSep if span.is_empty() => {}
            EventKind::KeyValSep => {
                self.token(span.clone(), TokenKind::Mark);
                self.start_entry(span.end);
            }
            EventKind::Scalar => self.scalar(event, span),
            EventKind::ArrayOpen => {
                self.open(&span);
                self.containers.push(Container::List);
                self.place = self.value_place(span.end);
            }
            EventKind::InlineTableOpen => {
                self.open(&span);
                self.tables += 1;
                self.containers.push(Container::Table {
                    path: self.entry_path(),
                    table: self.tables,
                    entry: self.entry.take(),
                });
                self.names.clear();
                self.place = self.key_place(span.end);
            }
            EventKind::ArrayClose | EventKind::InlineTableClose => self.close(span),
            EventKind::ValueSep => {
                self.token(span.clone(), TokenKind::Mark);
                self.next_value(span.end);
            }
            EventKind::Whitespace => self.space(&span),
            EventKind::Newline => self.next_value(span.end),
            EventKind::Comment => {
                self.token(span, TokenKind::Comment);
                self.place = None;
            }
            EventKind::Error => self.place = None,
        }
    }

    fn token(&mut self, range: Range<usize>, kind: TokenKind) {
        if self.is_header.is_none() && !range.is_empty() {
            self.outline.tokens.push(Token { range, kind });
        }
    }

    fn end_header(&mut self, end: usize) {
        if let Some(start) = self.is_header.take() {
            self.token(start..end, TokenKind::Header);
        }
        let names = std::mem::take(&mut self.names);
        self.header = names.iter().map(|(name, _)| name.clone()).collect();
        self.tables += 1;
        self.table = self.tables;
        if let (Some((_, first)), Some((_, last))) = (names.first(), names.last()) {
            self.outline.entries.push(Entry {
                path: self.header.clone(),
                table: 0,
                key: first.start..last.end,
                value: end..end,
            });
        }
        self.place = None;
    }

    fn name(&mut self, event: &Event, span: Range<usize>) {
        let mut name = String::new();
        if let Some(raw) = self.source.get(event) {
            let mut decoded = std::borrow::Cow::Borrowed("");
            raw.decode_key(&mut decoded, &mut self.errors);
            name = decoded.into_owned();
        }
        self.token(span.clone(), TokenKind::Key);
        if self.is_header.is_none() {
            self.place = self.key_place(span.start);
        } else if let Some(Place::Header { from, .. }) = &mut self.place
            && self.names.is_empty()
        {
            *from = span.start;
        }
        self.names.push((name, span));
    }

    /// The path and the number of the table that gets the next key.
    fn current_table(&self) -> (Vec<String>, usize) {
        let inline = self.containers.iter().rev().find_map(|container| {
            let Container::Table { path, table, .. } = container else {
                return None;
            };
            Some((path.clone(), *table))
        });
        inline.unwrap_or_else(|| (self.header.clone(), self.table))
    }

    fn key_place(&self, from: usize) -> Option<Place> {
        if self.is_header.is_some() {
            return self.place.clone();
        }
        let (mut path, table) = self.current_table();
        let table = self.names.is_empty().then_some(table);
        path.extend(self.names.iter().map(|(name, _)| name.clone()));
        Some(Place::Key {
            path,
            table,
            from,
            column: from - line_start(self.text, from),
        })
    }

    fn value_place(&self, from: usize) -> Option<Place> {
        self.entry.map(|_| Place::Value {
            path: self.entry_path(),
            from,
        })
    }

    fn entry_path(&self) -> Vec<String> {
        self.entry
            .and_then(|entry| self.outline.entries.get(entry))
            .map_or_else(Vec::new, |entry| entry.path.clone())
    }

    fn start_entry(&mut self, end: usize) {
        let (mut path, table) = self.current_table();
        let names = std::mem::take(&mut self.names);
        let (Some((_, first)), Some((_, last))) = (names.first(), names.last()) else {
            return;
        };
        let key = first.start..last.end;
        path.extend(names.iter().map(|(name, _)| name.clone()));
        self.entry = Some(self.outline.entries.len());
        self.outline.entries.push(Entry {
            path,
            table,
            key,
            value: end..end,
        });
        self.place = self.value_place(end);
    }

    /// The value of the current entry contains this range.
    fn grow(&mut self, range: &Range<usize>) {
        if let Some(entry) = self
            .entry
            .and_then(|entry| self.outline.entries.get_mut(entry))
        {
            if entry.value.is_empty() {
                entry.value = range.clone();
            }
            entry.value.end = entry.value.end.max(range.end);
        }
    }

    fn scalar(&mut self, event: &Event, span: Range<usize>) {
        if !self.names.is_empty() {
            return;
        }
        if span.is_empty() {
            self.errors.push(no_value(event.span()));
            return;
        }
        let kind = self.source.get(event).map(|raw| {
            let mut decoded = std::borrow::Cow::Borrowed("");
            raw.decode_scalar(&mut decoded, &mut self.errors)
        });
        self.token(
            span.clone(),
            match kind {
                Some(ScalarKind::Boolean(_)) => TokenKind::Constant,
                Some(ScalarKind::DateTime | ScalarKind::Float | ScalarKind::Integer(_)) => {
                    TokenKind::Number
                }
                _ => TokenKind::Text,
            },
        );
        self.grow(&span);
        self.place = self.value_place(span.start);
    }

    fn open(&mut self, span: &Range<usize>) {
        self.token(span.clone(), TokenKind::Mark);
        self.grow(span);
    }

    fn close(&mut self, span: Range<usize>) {
        if let Some(Container::Table { entry, .. }) = self.containers.pop() {
            self.entry = entry;
            self.names.clear();
        }
        self.grow(&span);
        if !span.is_empty() {
            self.token(span, TokenKind::Mark);
            self.place = None;
        }
    }

    /// After a comma or a line break, a list gets a value and a table gets a key.
    fn next_value(&mut self, from: usize) {
        if let Some(Container::List) = self.containers.last() {
            self.place = self.value_place(from);
            return;
        }
        self.names.clear();
        self.entry = None;
        self.is_header = None;
        self.place = self.key_place(from);
    }

    fn space(&mut self, span: &Range<usize>) {
        let start = match &mut self.place {
            Some(Place::Key { from, column, .. }) if *from == span.start => {
                *column += span.len();
                from
            }
            Some(Place::Header { from, .. } | Place::Value { from, .. }) if *from == span.start => {
                from
            }
            _ => {
                self.place = None;
                return;
            }
        };
        *start = span.end;
    }
}

fn no_value(span: Span) -> ParseError {
    ParseError::new("key with no value").with_unexpected(span)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK: &str = "\
# The book
[project]
name = \"Field Notes\" # ours
typst-corrections = false

[typeset]
widows = true
loose-spacing = 150

# For the printer
[[export]]
name = 'print'
standards = [\"a-2b\", \"ua-1\"]
size = { width = 1.5, unit = \"in\" }

[[export]]
name = \"\"\"
web\"\"\"
published = 2026-12-28
";

    fn colors(text: &str) -> Vec<(&str, TokenKind)> {
        outline(text)
            .tokens
            .into_iter()
            .map(|token| (&text[token.range], token.kind))
            .collect()
    }

    #[test]
    fn each_part_has_its_color() {
        use TokenKind::{Comment, Constant, Header, Key, Mark, Number, Text};

        assert_eq!(
            colors("[a.b] # c\nd = \"e\"\nf.g = [1, true, 2026-12-28]\n"),
            [
                ("[a.b]", Header),
                ("# c", Comment),
                ("d", Key),
                ("=", Mark),
                ("\"e\"", Text),
                ("f", Key),
                (".", Mark),
                ("g", Key),
                ("=", Mark),
                ("[", Mark),
                ("1", Number),
                (",", Mark),
                ("true", Constant),
                (",", Mark),
                ("2026-12-28", Number),
                ("]", Mark),
            ]
        );
    }

    #[test]
    fn each_key_has_its_table_and_its_value() {
        let outline = outline(BOOK);
        let found: Vec<(String, usize, &str)> = outline
            .entries
            .iter()
            .map(|entry| {
                (
                    entry.path.join("."),
                    entry.table,
                    &BOOK[entry.value.clone()],
                )
            })
            .collect();
        let found: Vec<(&str, usize, &str)> = found
            .iter()
            .map(|(path, table, value)| (path.as_str(), *table, *value))
            .collect();

        assert_eq!(
            found,
            [
                ("project", 0, ""),
                ("project.name", 1, "\"Field Notes\""),
                ("project.typst-corrections", 1, "false"),
                ("typeset", 0, ""),
                ("typeset.widows", 2, "true"),
                ("typeset.loose-spacing", 2, "150"),
                ("export", 0, ""),
                ("export.name", 3, "'print'"),
                ("export.standards", 3, "[\"a-2b\", \"ua-1\"]"),
                ("export.size", 3, "{ width = 1.5, unit = \"in\" }"),
                ("export.size.width", 4, "1.5"),
                ("export.size.unit", 4, "\"in\""),
                ("export", 0, ""),
                ("export.name", 5, "\"\"\"\nweb\"\"\""),
                ("export.published", 5, "2026-12-28"),
            ]
        );
    }

    #[test]
    fn a_table_and_a_long_value_fold() {
        let folds = |text| folds(text, &outline(text));

        assert_eq!(folds(BOOK), [(1, 3), (5, 7), (10, 13), (15, 18), (16, 17)]);
        assert_eq!(folds("a = [\n  1,\n]\nb = 2"), [(0, 2)]);
        assert_eq!(folds("[a]\n\n[b]"), []);
    }

    fn found(text: &str) -> Vec<(&str, String)> {
        problems(text)
            .into_iter()
            .map(|problem| {
                let ProblemKind::Invalid(message) = problem.kind else {
                    return ("", String::new());
                };
                (&text[problem.range], message)
            })
            .collect()
    }

    #[test]
    fn each_error_has_a_place_and_a_message() {
        assert_eq!(found(BOOK), []);
        assert_eq!(
            found("[a]\n  name \nb = \nc = [1, 2\n"),
            [
                ("name", "key with no value, expected `=`".to_owned()),
                ("[", "unclosed array, expected `]`".to_owned()),
                ("b =", "key with no value".to_owned()),
            ]
        );
    }

    #[test]
    fn a_word_without_quotes_is_an_error() {
        let errors = found("a = book\n");

        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].0, "book");
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "The tests compare it with an `Option`"
    )]
    fn key(path: &[&str], table: Option<usize>, from: usize, column: usize) -> Option<Place> {
        Some(Place::Key {
            path: path.iter().map(|name| (*name).to_owned()).collect(),
            table,
            from,
            column,
        })
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "The tests compare it with an `Option`"
    )]
    fn value(path: &[&str], from: usize) -> Option<Place> {
        Some(Place::Value {
            path: path.iter().map(|name| (*name).to_owned()).collect(),
            from,
        })
    }

    #[test]
    fn a_line_can_start_with_a_key() {
        assert_eq!(place(""), key(&[], Some(0), 0, 0));
        assert_eq!(place("[a]\n"), key(&["a"], Some(1), 4, 0));
        assert_eq!(place("[a]\n  na"), key(&["a"], Some(1), 6, 2));
        assert_eq!(place("[a]\nb.c"), key(&["a", "b"], None, 6, 2));
        assert_eq!(place("[a]\nb = { "), key(&["a", "b"], Some(2), 10, 6));
        assert_eq!(
            place("[a]\nb = { c = 1, d"),
            key(&["a", "b"], Some(2), 17, 13)
        );
        assert_eq!(place("[a]\nname "), None);
        assert_eq!(place("[a]\nb = 1\n"), key(&["a"], Some(1), 10, 0));
    }

    #[test]
    fn a_value_comes_after_the_equals_sign_and_in_a_list() {
        assert_eq!(place("[a]\nb = "), value(&["a", "b"], 8));
        assert_eq!(place("[a]\nb ="), value(&["a", "b"], 7));
        assert_eq!(place("[a]\nb = \"pd"), value(&["a", "b"], 8));
        assert_eq!(place("[a]\nb = [1, "), value(&["a", "b"], 12));
        assert_eq!(place("[a]\nb = [\n  1,\n  \"x"), value(&["a", "b"], 17));
        assert_eq!(place("[a]\nb = 1 "), None);
        assert_eq!(place("[a]\nb = [1]"), None);
        assert_eq!(place("[a]\nb = 1 # c"), None);
    }

    #[test]
    fn a_bracket_starts_the_name_of_a_table() {
        let header = |from, is_list| Some(Place::Header { from, is_list });

        assert_eq!(place("["), header(1, false));
        assert_eq!(place("[pro"), header(1, false));
        assert_eq!(place("[["), header(2, true));
        assert_eq!(place("a = 1\n[[ex"), header(8, true));
        assert_eq!(place("[a]"), None);
    }
}
