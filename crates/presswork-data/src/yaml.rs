use std::ops::Range;

use crate::outline::{Entry, Outline, Place, Token, TokenKind};
use crate::{is_blank, line_end, line_start};

pub(crate) fn outline(text: &str) -> Outline {
    let mut reader = Reader::new(text);
    reader.read();
    reader.outline
}

/// What the author can write at the end of the text.
pub(crate) fn place(text: &str) -> Option<Place> {
    let mut reader = Reader::new(text);
    reader.read();
    reader.place()
}

pub(crate) fn folds(text: &str, outline: &Outline) -> Vec<(usize, usize)> {
    let long_texts: Vec<Range<usize>> = outline
        .tokens
        .iter()
        .filter(|token| token.kind == TokenKind::Text)
        .map(|token| token.range.clone())
        .collect();
    let mut start = 0;
    let mut folds = Vec::new();
    let mut open: Vec<(usize, usize, bool)> = Vec::new();
    let mut last = 0;
    for (number, line) in text.split_inclusive('\n').enumerate() {
        let content = line.trim_start_matches(' ');
        let indent = line.len() - content.len();
        let at = start + indent;
        start += line.len();
        if content.trim().is_empty() || content.starts_with('#') {
            continue;
        }
        let index = long_texts.partition_point(|text| text.end <= at);
        if long_texts.get(index).is_some_and(|text| text.start <= at) {
            last = number;
            continue;
        }
        let is_item = starts_item(content);
        while let Some((first, column, item)) = open.last().copied() {
            // The items of a list can start in the column of their key.
            if indent > column || (indent == column && is_item && !item) {
                break;
            }
            open.pop();
            if last > first {
                folds.push((first, last));
            }
        }
        open.push((number, indent, is_item));
        last = number;
    }
    folds.extend(
        open.into_iter()
            .filter(|(first, ..)| last > *first)
            .map(|(first, ..)| (first, last)),
    );
    folds.sort_unstable();
    folds
}

fn starts_item(text: &str) -> bool {
    text.strip_prefix('-')
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\n', '\r', '\t']))
}

/// A table or a list that is not complete.
struct Frame {
    /// The number of characters before the keys or the items, or `None` between
    /// brackets.
    column: Option<usize>,
    is_list: bool,
    path: Vec<String>,
    table: usize,
    /// The key that gets the next value.
    entry: Option<usize>,
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    outline: Outline,
    frames: Vec<Frame>,
    tables: usize,
    /// The start of a plain text at the end of the file. It can become a key.
    plain: Option<(usize, bool)>,
    is_closed: bool,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            at: 0,
            outline: Outline::default(),
            frames: Vec::new(),
            tables: 0,
            plain: None,
            is_closed: false,
        }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn column(&self) -> usize {
        self.at - line_start(self.text, self.at)
    }

    fn token(&mut self, length: usize, kind: TokenKind) {
        self.token_to(self.at + length, kind);
    }

    fn token_to(&mut self, end: usize, kind: TokenKind) {
        if end > self.at {
            self.outline.tokens.push(Token {
                range: self.at..end,
                kind,
            });
        }
        self.at = end;
        self.plain = None;
        self.is_closed = false;
    }

    fn skip_space(&mut self) {
        let rest = self.rest();
        let length = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        if length > 0 {
            self.at += length;
            if self.plain.take().is_some() {
                self.is_closed = true;
            }
        }
    }

    fn at_line_end(&self) -> bool {
        let rest = self.rest();
        rest.is_empty() || rest.starts_with('\n') || rest.starts_with("\r\n")
    }

    /// Reads a comment, then the line break.
    fn end_line(&mut self) {
        self.skip_space();
        if self.rest().starts_with('#') {
            self.token_to(line_end(self.text, self.at), TokenKind::Comment);
            self.is_closed = true;
        }
        if self.at_line_end() {
            self.next_line();
        }
    }

    fn next_line(&mut self) {
        if let Some(end) = self.rest().find('\n') {
            self.at += end + 1;
            self.plain = None;
            self.is_closed = false;
        }
    }

    fn read(&mut self) {
        while self.at < self.text.len() {
            let before = self.at;
            self.line();
            if self.at == before {
                // No part of a line starts with this character.
                self.at += self.rest().chars().next().map_or(1, char::len_utf8);
            }
        }
    }

    fn line(&mut self) {
        self.skip_space();
        if self.at_line_end() {
            self.next_line();
            return;
        }
        if self.column() == 0 && self.rest().starts_with('%') {
            self.token_to(line_end(self.text, self.at), TokenKind::Link);
            self.next_line();
            return;
        }
        if self.column() == 0 && (self.rest().starts_with("---") || self.rest().starts_with("..."))
        {
            self.frames.clear();
            self.token(3, TokenKind::Mark);
            self.skip_space();
        }
        while starts_item(self.rest()) {
            self.start_item();
            self.token(1, TokenKind::Mark);
            self.skip_space();
        }
        if !self.rest().starts_with('#') && !self.at_line_end() {
            self.node();
        }
        self.end_line();
    }

    fn start_item(&mut self) {
        let column = self.column();
        while self.frames.last().is_some_and(|frame| {
            frame
                .column
                .is_none_or(|other| other > column || (other == column && frame.is_list))
        }) {
            self.frames.pop();
        }
        let path = self.path_of_value();
        self.push(Some(column), true, path);
    }

    fn push(&mut self, column: Option<usize>, is_list: bool, path: Vec<String>) {
        self.tables += 1;
        self.frames.push(Frame {
            column,
            is_list,
            path,
            table: self.tables,
            entry: None,
        });
    }

    /// The path of a value at the current place.
    fn path_of_value(&self) -> Vec<String> {
        let Some(frame) = self.frames.last() else {
            return Vec::new();
        };
        frame
            .entry
            .and_then(|entry| self.outline.entries.get(entry))
            .map_or_else(|| frame.path.clone(), |entry| entry.path.clone())
    }

    /// Reads a key with its value, or a value.
    fn node(&mut self) {
        let column = self.column();
        self.properties();
        if let Some((key, name)) = self.key(false) {
            self.leave_to(column);
            self.start_entry(key, name);
            self.skip_space();
            if self.at_line_end() || self.rest().starts_with('#') {
                return;
            }
            self.properties();
        }
        let indent = self.indent_of_value();
        self.value(indent, column);
    }

    /// The column that the next lines of a value must pass.
    fn indent_of_value(&self) -> Option<usize> {
        self.frames.iter().rev().find_map(|frame| frame.column)
    }

    fn leave_to(&mut self, column: usize) {
        while self.frames.last().is_some_and(|frame| {
            frame
                .column
                .is_none_or(|other| other > column || (other == column && frame.is_list))
        }) {
            self.frames.pop();
        }
        if self
            .frames
            .last()
            .is_none_or(|frame| frame.column != Some(column))
        {
            let path = self.path_of_value();
            self.push(Some(column), false, path);
        }
    }

    fn start_entry(&mut self, key: Range<usize>, name: String) {
        let end = key.end;
        self.at = key.start;
        self.token_to(end, TokenKind::Key);
        self.skip_space();
        self.token(1, TokenKind::Mark);
        let index = self.outline.entries.len();
        let value = self.at..self.at;
        if let Some(frame) = self.frames.last_mut() {
            frame.entry = Some(index);
            let mut path = frame.path.clone();
            path.push(name);
            self.outline.entries.push(Entry {
                path,
                table: frame.table,
                key,
                value,
            });
        }
    }

    /// The key at the current place. A colon and a space must follow it.
    fn key(&self, in_brackets: bool) -> Option<(Range<usize>, String)> {
        let rest = self.rest();
        let line = &rest[..line_end(self.text, self.at) - self.at];
        let is_colon = |text: &str| {
            text.trim_start_matches([' ', '\t'])
                .strip_prefix(':')
                .is_some_and(|after| {
                    after.is_empty()
                        || after.starts_with([' ', '\t'])
                        || (in_brackets && after.starts_with([',', '[', ']', '{', '}', '"', '\'']))
                })
        };
        if rest.starts_with(['"', '\'']) {
            let length = quoted(line)?;
            let name = line[1..length - 1].to_owned();
            let is_json = in_brackets && line[length..].trim_start().starts_with(':');
            return (is_colon(&line[length..]) || is_json)
                .then(|| (self.at..self.at + length, name));
        }
        if line.starts_with(['[', '{', '|', '>', '*', '&', '!', '#', ',', ']', '}']) {
            return None;
        }
        let plain = &line[..plain(line, in_brackets)];
        let name = plain.trim_end();
        (!name.is_empty() && is_colon(&line[name.len()..]))
            .then(|| (self.at..self.at + name.len(), name.to_owned()))
    }

    /// Reads the anchor and the tag before a key or a value.
    fn properties(&mut self) {
        while self.rest().starts_with(['&', '!']) {
            self.token(word(self.rest()), TokenKind::Link);
            self.skip_space();
        }
    }

    fn value(&mut self, indent: Option<usize>, column: usize) {
        let start = self.at;
        let rest = self.rest();
        let line = &rest[..line_end(self.text, self.at) - self.at];
        match rest.as_bytes().first() {
            Some(b'|' | b'>') => self.long_text(indent),
            Some(b'"' | b'\'') => self.quoted(indent),
            Some(b'[' | b'{') => self.brackets(indent),
            Some(b'*') => self.token(word(line), TokenKind::Link),
            _ => {
                let length = plain(line, false);
                let text = line[..length].trim_end();
                let starts_line = column == self.column();
                self.token(text.len(), scalar(text));
                self.plain = Some((start, starts_line));
            }
        }
        self.grow(start..self.at);
        self.skip_space();
        if !self.at_line_end() && !self.rest().starts_with('#') && self.at > start {
            // An error, for example text after a quoted text.
            self.at = line_end(self.text, self.at);
        }
    }

    fn grow(&mut self, range: Range<usize>) {
        let entry = self.frames.iter().rev().find_map(|frame| frame.entry);
        if let Some(entry) = entry.and_then(|entry| self.outline.entries.get_mut(entry)) {
            if entry.value.is_empty() {
                entry.value = range;
            } else {
                entry.value.start = entry.value.start.min(range.start);
                entry.value.end = entry.value.end.max(range.end);
            }
        }
    }

    /// Whether the line at this place is not a part of a value with this indent.
    fn leaves(&self, line: usize, indent: Option<usize>) -> bool {
        let end = line_end(self.text, line);
        if is_blank(self.text, line..end) {
            return false;
        }
        let content = self.text[line..end].trim_start_matches(' ');
        let column = end - line - content.len();
        indent.is_some_and(|indent| column <= indent) && !content.starts_with([']', '}'])
    }

    /// Reads a text after `|` or `>`.
    fn long_text(&mut self, indent: Option<usize>) {
        self.token(word(self.rest()), TokenKind::Mark);
        self.skip_space();
        if self.rest().starts_with('#') {
            self.token_to(line_end(self.text, self.at), TokenKind::Comment);
        }
        let mut line = match self.rest().find('\n') {
            Some(end) => self.at + end + 1,
            None => return,
        };
        self.at = line;
        let mut end = line;
        while line < self.text.len() {
            let last = line_end(self.text, line);
            let content = self.text[line..last].trim_start_matches(' ');
            let column = last - line - content.len();
            if !content.trim().is_empty() && indent.is_some_and(|indent| column <= indent) {
                break;
            }
            if !content.trim().is_empty() {
                end = last;
            }
            line = self.text[last..]
                .find('\n')
                .map_or(self.text.len(), |next| last + next + 1);
        }
        let content = &self.text[self.at..end];
        self.at += content.len() - content.trim_start().len();
        self.token_to(end, TokenKind::Text);
        self.is_closed = true;
    }

    fn quoted(&mut self, indent: Option<usize>) {
        let rest = self.rest();
        let end = quoted(rest).map_or(self.text.len(), |length| self.at + length);
        // A text without its last quotation mark ends before the next key.
        let mut line = self.at;
        while let Some(next) = self.text[line..end].find('\n') {
            line += next + 1;
            if self.leaves(line, indent) {
                self.token_to(
                    line_end(self.text, line_start(self.text, line - 1)),
                    TokenKind::Text,
                );
                return;
            }
        }
        let is_complete = quoted(rest).is_some();
        let start = self.at;
        self.token_to(end, TokenKind::Text);
        self.is_closed = is_complete;
        if !is_complete {
            self.plain = Some((start, false));
        }
    }

    fn brackets(&mut self, indent: Option<usize>) {
        let depth = self.frames.len();
        loop {
            self.skip_space();
            let rest = self.rest();
            let Some(first) = rest.chars().next() else {
                return;
            };
            match first {
                '\n' | '\r' => {
                    let next = self.at + rest.find('\n').map_or(rest.len(), |end| end + 1);
                    if next < self.text.len() && self.leaves(next, indent) {
                        self.frames.truncate(depth);
                        return;
                    }
                    self.at = next;
                    self.plain = None;
                    self.is_closed = false;
                }
                '#' => self.token_to(line_end(self.text, self.at), TokenKind::Comment),
                '[' | '{' => {
                    let path = self.path_of_value();
                    self.push(None, first == '[', path);
                    self.token(1, TokenKind::Mark);
                }
                ']' | '}' => {
                    self.token(1, TokenKind::Mark);
                    self.is_closed = true;
                    if self.frames.len() > depth {
                        self.frames.pop();
                    }
                    if self.frames.len() == depth {
                        return;
                    }
                }
                ',' => {
                    self.token(1, TokenKind::Mark);
                    if let Some(frame) = self.frames.last_mut() {
                        frame.entry = None;
                    }
                }
                _ => self.part(indent),
            }
        }
    }

    /// Reads a key or a value between brackets.
    fn part(&mut self, indent: Option<usize>) {
        self.properties();
        let is_list = self.frames.last().is_some_and(|frame| frame.is_list);
        if let Some((key, name)) = self.key(true)
            && !is_list
        {
            self.start_entry(key, name);
            return;
        }
        let start = self.at;
        let line = &self.rest()[..line_end(self.text, self.at) - self.at];
        match line.as_bytes().first() {
            None => return,
            Some(b'"' | b'\'') => self.quoted(indent),
            Some(b'*') => self.token(word(line), TokenKind::Link),
            _ => {
                let text = line[..plain(line, true)].trim_end();
                let is_key = !is_list && self.frames.last().is_some_and(|it| it.entry.is_none());
                self.token(text.len(), scalar(text));
                self.plain = Some((start, is_key));
            }
        }
        if self.at == start {
            self.at += self.rest().chars().next().map_or(0, char::len_utf8);
        }
        self.grow(start..self.at);
    }

    fn place(mut self) -> Option<Place> {
        if self.is_closed {
            return None;
        }
        let end = self.text.len();
        let start = line_start(self.text, end);
        let (from, can_be_key) = self.plain.unwrap_or((end, true));
        // A quoted text can start in a line above this one.
        let before = self.text.get(start..from)?;
        if let Some(frame) = self.frames.last().filter(|frame| frame.column.is_none()) {
            return Some(match frame.entry {
                None if !frame.is_list => Place::Key {
                    path: frame.path.clone(),
                    table: Some(frame.table),
                    from,
                    column: from - start,
                },
                _ => Place::Value {
                    path: self.path_of_value(),
                    from,
                },
            });
        }
        let marks = before.trim_start_matches([' ', '-']);
        if !marks.is_empty() || !can_be_key {
            return (!self.frames.is_empty()).then(|| Place::Value {
                path: self.path_of_value(),
                from,
            });
        }
        let column = from - start;
        if self.plain.is_none() && !before.contains('-') {
            while self.frames.last().is_some_and(|frame| {
                frame
                    .column
                    .is_none_or(|other| other > column || (other == column && frame.is_list))
            }) {
                self.frames.pop();
            }
        } else if !before.contains('-') {
            self.leave_to(column);
        }
        let frame = self.frames.last();
        let is_in = frame.is_some_and(|frame| frame.column == Some(column) && !frame.is_list);
        Some(Place::Key {
            path: if is_in {
                frame.map_or_else(Vec::new, |frame| frame.path.clone())
            } else {
                self.path_of_value()
            },
            table: frame.filter(|_| is_in).map(|frame| frame.table),
            from,
            column,
        })
    }
}

/// The length of the text up to the next space.
fn word(text: &str) -> usize {
    text.find([' ', '\t', '\n', '\r', ',', ']', '}'])
        .unwrap_or(text.len())
}

/// The length of a text with its quotation marks, or none if it has no end.
fn quoted(text: &str) -> Option<usize> {
    let mark = text.chars().next()?;
    let mut characters = text.char_indices().skip(1).peekable();
    while let Some((at, character)) = characters.next() {
        if character == '\\' && mark == '"' {
            characters.next();
        } else if character == mark {
            if mark == '\'' && characters.peek().is_some_and(|(_, next)| *next == mark) {
                characters.next();
            } else {
                return Some(at + 1);
            }
        }
    }
    None
}

/// The length of a text without quotation marks in its line.
fn plain(line: &str, in_brackets: bool) -> usize {
    let mut before = ' ';
    for (at, character) in line.char_indices() {
        let after = &line[at + character.len_utf8()..];
        let ends = match character {
            '#' => before == ' ' || before == '\t',
            ':' => {
                after.is_empty()
                    || after.starts_with([' ', '\t'])
                    || (in_brackets && after.starts_with([',', '[', ']', '{', '}']))
            }
            ',' | '[' | ']' | '{' | '}' => in_brackets,
            _ => false,
        };
        if ends {
            return at;
        }
        before = character;
    }
    line.len()
}

fn scalar(text: &str) -> TokenKind {
    if matches!(
        text,
        "~" | "null" | "Null" | "NULL" | "true" | "True" | "TRUE" | "false" | "False" | "FALSE"
    ) {
        return TokenKind::Constant;
    }
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let is_number = digits.starts_with(|first: char| first.is_ascii_digit())
        && digits
            .chars()
            .all(|other| other.is_ascii_digit() || ".,:-+eE".contains(other));
    if is_number {
        TokenKind::Number
    } else {
        TokenKind::Text
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_yaml::Value;

    use super::*;

    const WORKS: &str = "\
# Works of the book
netwok: &first
    type: article
    title: \"The Challenges of \\\"Netwok\\\"\"
    author: [\"Astley, Rick\", Foo # not a comment
    ]
    date: 2021-03
    page-range: 812-847
    affiliated:
    -   role: director
        names: Cameron, James
    -   role: cast-member
        names:
            - Hamilton, Linda
            - Patrick, Robert
    parent:
        - type: periodical
          url: { value: https://example.org/a#b, date: 2020-12-29 }
    note: |
        A text: with a colon
        - and a line

    'other key': *first
    checked: true

next: !tag ~
";

    fn paths(text: &str) -> Vec<(String, usize, &str)> {
        outline(text)
            .entries
            .into_iter()
            .map(|entry| (entry.path.join("."), entry.table, &text[entry.value]))
            .collect()
    }

    #[test]
    fn each_key_has_its_table_and_its_value() {
        let found = paths(WORKS);
        let found: Vec<(&str, &str)> = found
            .iter()
            .map(|(path, _, value)| (path.as_str(), *value))
            .collect();

        assert_eq!(
            found,
            [
                ("netwok", ""),
                ("netwok.type", "article"),
                ("netwok.title", "\"The Challenges of \\\"Netwok\\\"\""),
                (
                    "netwok.author",
                    "[\"Astley, Rick\", Foo # not a comment\n    ]"
                ),
                ("netwok.date", "2021-03"),
                ("netwok.page-range", "812-847"),
                ("netwok.affiliated", ""),
                ("netwok.affiliated.role", "director"),
                ("netwok.affiliated.names", "Cameron, James"),
                ("netwok.affiliated.role", "cast-member"),
                (
                    "netwok.affiliated.names",
                    "Hamilton, Linda\n            - Patrick, Robert"
                ),
                ("netwok.parent", ""),
                ("netwok.parent.type", "periodical"),
                (
                    "netwok.parent.url",
                    "{ value: https://example.org/a#b, date: 2020-12-29 }"
                ),
                ("netwok.parent.url.value", "https://example.org/a#b"),
                ("netwok.parent.url.date", "2020-12-29"),
                (
                    "netwok.note",
                    "|\n        A text: with a colon\n        - and a line"
                ),
                ("netwok.other key", "*first"),
                ("netwok.checked", "true"),
                ("next", "~"),
            ]
        );
    }

    #[test]
    fn two_items_of_a_list_are_two_tables() {
        let found = paths("a:\n- b: 1\n  c: 2\n- b: 3\n");
        let tables: Vec<usize> = found.iter().map(|(_, table, _)| *table).collect();

        assert_eq!(tables[1], tables[2]);
        assert_ne!(tables[1], tables[3]);
    }

    #[test]
    fn each_part_has_its_color() {
        use TokenKind::{Comment, Constant, Key, Link, Mark, Number, Text};

        let text = "--- # c\na: &x 12\nb: [true, 'it''s', \"q\"]\nc: >-\n  d: e\n  f\n";
        let found: Vec<(&str, TokenKind)> = outline(text)
            .tokens
            .into_iter()
            .map(|token| (&text[token.range], token.kind))
            .collect();

        assert_eq!(
            found,
            [
                ("---", Mark),
                ("# c", Comment),
                ("a", Key),
                (":", Mark),
                ("&x", Link),
                ("12", Number),
                ("b", Key),
                (":", Mark),
                ("[", Mark),
                ("true", Constant),
                (",", Mark),
                ("'it''s'", Text),
                (",", Mark),
                ("\"q\"", Text),
                ("]", Mark),
                ("c", Key),
                (":", Mark),
                (">-", Mark),
                ("d: e\n  f", Text),
            ]
        );
    }

    #[test]
    fn a_missing_mark_does_not_color_the_next_keys() {
        for text in ["a:\n  b: \"c\n  d: 1\n", "a:\n  b: [c, d\n  d: 1\n"] {
            let last = outline(text).entries.pop().map(|entry| entry.path);
            assert_eq!(last, Some(vec!["a".to_owned(), "d".to_owned()]), "{text}");
        }
    }

    #[test]
    fn json_has_the_same_structure() {
        let found = paths("{\n  \"a\": {\"b\":1, \"c\": [\"d\"]},\n  \"e\": null\n}\n");
        let found: Vec<&str> = found.iter().map(|(path, ..)| path.as_str()).collect();

        assert_eq!(found, ["a", "a.b", "a.c", "e"]);
    }

    #[test]
    fn a_work_a_list_and_a_long_text_fold() {
        let text = "a:\n  b: 1\n  c:\n  - 2\n  - 3\n\n# d\nd:\n  e: |\n    f\n      g\n\nh: 1\n";

        assert_eq!(
            folds(text, &outline(text)),
            [(0, 4), (2, 4), (7, 10), (8, 10)]
        );
    }

    fn path_and_table(text: &str) -> Option<(String, bool)> {
        match place(text)? {
            Place::Key { path, table, .. } => Some((path.join("."), table.is_some())),
            _ => None,
        }
    }

    #[test]
    fn the_column_gives_the_table_of_a_new_key() {
        let key = |path: &str, has_keys| Some((path.to_owned(), has_keys));

        assert_eq!(path_and_table(""), key("", false));
        assert_eq!(path_and_table("a:\n  b: 1\n"), key("", true));
        assert_eq!(path_and_table("a:\n  b: 1\n  "), key("a", true));
        assert_eq!(path_and_table("a:\n  b: 1\n  c"), key("a", true));
        assert_eq!(path_and_table("a:\n  b:\n    "), key("a.b", false));
        assert_eq!(path_and_table("a:\n  - b: 1\n    "), key("a", true));
        assert_eq!(path_and_table("a:\n  - b: 1\n  - "), key("a", false));
        assert_eq!(path_and_table("a: {b: 1, "), key("a", true));
    }

    fn value_path(text: &str) -> Option<(String, usize)> {
        match place(text)? {
            Place::Value { path, from } => Some((path.join("."), from)),
            _ => None,
        }
    }

    #[test]
    fn a_value_comes_after_the_colon() {
        let value = |path: &str, from| Some((path.to_owned(), from));

        assert_eq!(value_path("a: "), value("a", 3));
        assert_eq!(value_path("a: bo"), value("a", 3));
        assert_eq!(value_path("a: \"bo"), value("a", 3));
        assert_eq!(value_path("a:\n  b: [1, tw"), value("a.b", 12));
        assert_eq!(value_path("a: b "), None);
        assert_eq!(value_path("a: 'b'"), None);
        assert_eq!(value_path("a: b # c"), None);
        assert_eq!(value_path("a: |\n  text"), None);
    }

    /// The paths of all keys, as the YAML library finds them.
    fn collect(value: &Value, path: &str, found: &mut Vec<String>) {
        match value {
            Value::Mapping(entries) => {
                for (key, value) in entries {
                    let name = key.as_str().unwrap_or_default();
                    let path = format!("{path}/{name}");
                    found.push(path.clone());
                    collect(value, &path, found);
                }
            }
            Value::Sequence(items) => {
                for item in items {
                    collect(item, path, found);
                }
            }
            _ => {}
        }
    }

    fn agrees(text: &str) {
        let Ok(value) = serde_yaml::from_str::<Value>(text) else {
            return;
        };
        let mut expected = Vec::new();
        collect(&value, "", &mut expected);
        let found: Vec<String> = outline(text)
            .entries
            .iter()
            .map(|entry| format!("/{}", entry.path.join("/")))
            .collect();
        assert_eq!(found, expected, "{text}");
    }

    fn any_value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::from),
            any::<i32>().prop_map(Value::from),
            "[ -~é]{0,60}".prop_map(Value::from),
            "[a-z:#\\-]{0,9}\n[a-z ]{0,9}\n?".prop_map(Value::from),
        ];
        leaf.prop_recursive(4, 40, 5, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..5).prop_map(Value::from),
                prop::collection::vec(("[a-z][a-z-]{0,8}", inner), 0..5).prop_map(|entries| {
                    Value::Mapping(
                        entries
                            .into_iter()
                            .map(|(key, value)| (Value::from(key), value))
                            .collect(),
                    )
                }),
            ]
        })
    }

    proptest! {
        #[test]
        fn the_keys_agree_with_the_yaml_library(value in any_value()) {
            agrees(&serde_yaml::to_string(&value).unwrap());
        }

        #[test]
        fn any_text_has_parts_in_their_order(text in "[ab:#\\-\\[\\]{}|>'\"&*!, \n\t\ré]{0,60}") {
            let mut end = 0;
            for token in outline(&text).tokens {
                prop_assert!(token.range.start >= end && token.range.end > token.range.start);
                prop_assert!(text.get(token.range.clone()).is_some());
                end = token.range.end;
            }
            let _ = (place(&text), folds(&text, &outline(&text)));
        }
    }
}
