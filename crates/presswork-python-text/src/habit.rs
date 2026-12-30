//! Finds places where the author writes Typst in a Python file. The parser of Python also refuses
//! most of them, but its words do not help a person who knows only Typst.

use std::ops::Range;

use ruff_python_ast::PySourceType;
use ruff_python_ast::token::{Token as Part, TokenKind as Kind};
use ruff_python_parser::parse_unchecked_source;

use crate::{is_blank, range};

/// The units of Typst, and their functions in the Python package of Presswork.
const UNITS: [(&str, &str); 8] = [
    ("pt", "pt"),
    ("mm", "mm"),
    ("cm", "cm"),
    ("in", "inch"),
    ("em", "em"),
    ("fr", "fr"),
    ("deg", "deg"),
    ("%", "percent"),
];

/// A part of a Python file that has the form of Typst.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Habit {
    pub range: Range<usize>,
    pub kind: HabitKind,
    /// The text for the range in Python. Some parts need more than one change.
    pub text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HabitKind {
    /// `2cm`
    Unit,
    /// `width: 2`, `first-line-indent=2`
    Argument,
    /// `true`, `none`, `auto`
    Value,
    /// `(x: 2, y: 3)`
    Dictionary,
    /// `[Good ink]`
    Content,
    /// `let a = 2`
    Let,
    /// `// Good ink`
    Comment,
    /// `if a {`
    Block,
}

/// The places with the form of Typst, in the order of the text.
#[must_use]
pub fn habits(text: &str) -> Vec<Habit> {
    let parsed = parse_unchecked_source(text, PySourceType::Python);
    let parts: Vec<&Part> = parsed.tokens().iter().collect();
    let mut reader = Reader {
        text,
        parts: &parts,
        brackets: Vec::new(),
        lambdas: Vec::new(),
        found: Vec::new(),
    };
    let mut index = 0;
    while index < parts.len() {
        index = reader.read(index).max(index + 1);
    }
    reader.found
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bracket {
    /// The arguments of a call.
    Call,
    /// The parameters of a function, or a list.
    Other,
    /// Parentheses with a key at this number of a part.
    Dictionary(usize),
    /// Parentheses that do not have a key yet.
    Group(usize),
}

struct Reader<'a> {
    text: &'a str,
    parts: &'a [&'a Part],
    brackets: Vec<Bracket>,
    /// The number of open brackets at each `lambda` that has no colon yet.
    lambdas: Vec<usize>,
    found: Vec<Habit>,
}

impl Reader<'_> {
    /// Reads the part, and gives the number of the next one.
    fn read(&mut self, index: usize) -> usize {
        let next = self
            .unit(index)
            .or_else(|| self.content(index))
            .or_else(|| self.argument(index))
            .or_else(|| self.value(index))
            .or_else(|| self.assignment(index))
            .or_else(|| self.comment(index))
            .or_else(|| self.block(index));
        if let Some(next) = next {
            return next;
        }
        match self.kind(index) {
            Some(Kind::Lpar) => self.brackets.push(self.parentheses(index)),
            Some(Kind::Lsqb | Kind::Lbrace) => self.brackets.push(Bracket::Other),
            Some(Kind::Rpar | Kind::Rsqb | Kind::Rbrace) => {
                if let Some(Bracket::Dictionary(start)) = self.brackets.pop() {
                    self.dictionary(start, index);
                }
            }
            Some(Kind::Lambda) => self.lambdas.push(self.brackets.len()),
            Some(Kind::Colon) if self.is_in_lambda() => {
                self.lambdas.pop();
            }
            // A bracket without an end must not change the meaning of the next lines.
            Some(Kind::Newline) => {
                self.brackets.clear();
                self.lambdas.clear();
            }
            _ => {}
        }
        index + 1
    }

    fn unit(&mut self, index: usize) -> Option<usize> {
        if !matches!(self.kind(index)?, Kind::Int | Kind::Float) || !self.is_joined(index + 1) {
            return None;
        }
        let unit = self.word(index + 1);
        let (_, function) = UNITS.iter().find(|(name, _)| *name == unit)?;
        // `7%a` and `1in a` are correct Python.
        if matches!(unit, "%" | "in") && !self.ends_value(index + 2) {
            return None;
        }
        let text = format!("{}({})", self.name_of(function), self.word(index));
        Some(self.add(index, index + 1, HabitKind::Unit, Some(text)))
    }

    /// Text in square brackets. Two names without a sign between them are not Python.
    fn content(&mut self, index: usize) -> Option<usize> {
        let words = [self.kind(index + 1)?, self.kind(index + 2)?];
        // In `[Don't stop]`, the parser reads a text after the first letters.
        let has_apostrophe = self.is_joined(index + 2) && self.word(index + 2).starts_with('\'');
        let is_text = words[1] == Kind::Identifier || has_apostrophe;
        if self.kind(index)? != Kind::Lsqb || words[0] != Kind::Identifier || !is_text {
            return None;
        }
        let start = range(self.parts[index]).start;
        let line = self.text[start..].lines().next()?;
        let end = start + line.find(']')? + 1;
        let content = &self.text[start + 1..end - 1];
        let is_plain = !content.contains(['#', '*', '_', '$', '`', '"', '\\', '[', '@', '<']);
        let before = index.checked_sub(1).and_then(|before| self.kind(before));
        let text = match before {
            Some(Kind::Lpar | Kind::Comma | Kind::Equal) => Some(format!("\"{content}\"")),
            Some(Kind::Identifier) => Some(format!("(\"{content}\")")),
            // A text after the named arguments must go before them.
            _ => None,
        };
        self.found.push(Habit {
            range: start..end,
            kind: HabitKind::Content,
            text: text.filter(|_| is_plain),
        });
        let after = |part: &&Part| range(part).start >= end;
        Some(
            self.parts
                .iter()
                .position(after)
                .unwrap_or(self.parts.len()),
        )
    }

    /// The name of an argument with hyphens or with a colon, or the key of a dictionary.
    fn argument(&mut self, index: usize) -> Option<usize> {
        let end = self.name_end(index)?;
        let bracket = *self.brackets.last()?;
        let before = self.kind(index.checked_sub(1)?)?;
        if !matches!(before, Kind::Lpar | Kind::Comma) || self.is_in_lambda() {
            return None;
        }
        let words = range(self.parts[index]).start..range(self.parts[end - 1]).end;
        let name = self.text[words].replace('-', "_");
        match (bracket, self.kind(end)?) {
            (Bracket::Call, Kind::Colon) => {
                self.add(index, end, HabitKind::Argument, Some(format!("{name}=")));
                let after = self.next_part(end + 1);
                // `width: 2` has a space that Python does not write.
                if let Some(habit) = self.found.last_mut()
                    && let Some(after) = after
                {
                    habit.range.end = range(self.parts[after]).start;
                }
                Some(end + 1)
            }
            (Bracket::Call, Kind::Equal) if end > index + 1 => {
                Some(self.add(index, end - 1, HabitKind::Argument, Some(name)))
            }
            (Bracket::Group(start) | Bracket::Dictionary(start), Kind::Colon) => {
                *self.brackets.last_mut()? = Bracket::Dictionary(start);
                Some(end + 1)
            }
            _ => None,
        }
    }

    fn value(&mut self, index: usize) -> Option<usize> {
        let word = self.word(index);
        let text = match word {
            "true" => "True".to_owned(),
            "false" => "False".to_owned(),
            "none" => "None".to_owned(),
            "auto" => "typst.auto".to_owned(),
            _ => return None,
        };
        let before = index.checked_sub(1).and_then(|before| self.kind(before));
        let after = self.kind(index + 1);
        let is_name = before == Some(Kind::Dot) || after == Some(Kind::Equal);
        if self.kind(index)? != Kind::Identifier || is_name || self.is_defined(word) {
            return None;
        }
        Some(self.add(index, index, HabitKind::Value, Some(text)))
    }

    fn assignment(&mut self, index: usize) -> Option<usize> {
        let is_let = self.word(index) == "let" && self.starts_line(index);
        if !is_let || self.kind(index + 1)? != Kind::Identifier {
            return None;
        }
        let is_function = self.kind(index + 2) == Some(Kind::Lpar);
        let name = (!is_function).then(|| self.word(index + 1).to_owned());
        Some(self.add(index, index + 1, HabitKind::Let, name))
    }

    fn comment(&mut self, index: usize) -> Option<usize> {
        if self.kind(index)? != Kind::DoubleSlash {
            return None;
        }
        let words = [self.kind(index + 1), self.kind(index + 2)];
        if !self.starts_line(index) && words != [Some(Kind::Identifier); 2] {
            return None;
        }
        self.add(index, index, HabitKind::Comment, Some("#".to_owned()));
        let ends = |index: &usize| self.kind(*index).is_none_or(is_blank);
        (index + 1..=self.parts.len()).find(ends)
    }

    /// A brace after a value is not Python. After a sign, a brace starts a dictionary.
    fn block(&mut self, index: usize) -> Option<usize> {
        if self.kind(index)? != Kind::Lbrace || !self.brackets.is_empty() {
            return None;
        }
        let before = self.kind(index.checked_sub(1)?)?;
        let is_after_value = matches!(
            before,
            Kind::Identifier
                | Kind::Int
                | Kind::Float
                | Kind::String
                | Kind::True
                | Kind::False
                | Kind::None
                | Kind::Else
        );
        if !is_after_value && !is_close(before) {
            return None;
        }
        self.found.push(Habit {
            range: range(self.parts[index]),
            kind: HabitKind::Block,
            text: None,
        });
        // The lines of the block are inside the brace.
        None
    }

    /// Changes the parentheses, the keys, and all that is between them.
    fn dictionary(&mut self, start: usize, end: usize) {
        let whole = range(self.parts[start]).start..range(self.parts[end]).end;
        let first = self
            .found
            .iter()
            .position(|habit| habit.range.start > whole.start);
        let inner = self.found.split_off(first.unwrap_or(self.found.len()));
        let mut edits = vec![(range(self.parts[start]), Some("{".to_owned()))];
        let mut depth = 0;
        for index in start + 1..end {
            match self.kind(index) {
                Some(Kind::Lpar | Kind::Lsqb | Kind::Lbrace) => depth += 1,
                Some(Kind::Rpar | Kind::Rsqb | Kind::Rbrace) => depth -= 1,
                _ if depth == 0 => {
                    let is_key = matches!(self.kind(index - 1), Some(Kind::Lpar | Kind::Comma));
                    let key = self.name_end(index).filter(|_| is_key);
                    if let Some(end) = key.filter(|end| self.kind(*end) == Some(Kind::Colon)) {
                        let key = range(self.parts[index]).start..range(self.parts[end - 1]).end;
                        let text = format!("\"{}\"", &self.text[key.clone()]);
                        edits.push((key, Some(text)));
                    }
                }
                _ => {}
            }
        }
        edits.extend(inner.into_iter().map(|habit| (habit.range, habit.text)));
        edits.push((range(self.parts[end]), Some("}".to_owned())));
        edits.sort_by_key(|(range, _)| range.start);
        self.found.push(Habit {
            text: self.with_edits(whole.clone(), &edits),
            range: whole,
            kind: HabitKind::Dictionary,
        });
    }

    /// The text of the range after the changes, or nothing if one of them has no text.
    fn with_edits(
        &self,
        whole: Range<usize>,
        edits: &[(Range<usize>, Option<String>)],
    ) -> Option<String> {
        let mut text = String::new();
        let mut end = whole.start;
        for (range, new) in edits {
            text.push_str(self.text.get(end..range.start)?);
            text.push_str(new.as_deref()?);
            end = range.end;
        }
        text.push_str(self.text.get(end..whole.end)?);
        Some(text)
    }

    /// The names before the colon of a `lambda` are its parameters.
    fn is_in_lambda(&self) -> bool {
        self.lambdas.last() == Some(&self.brackets.len())
    }

    fn parentheses(&self, index: usize) -> Bracket {
        let kind = |back: usize| self.kind(index.checked_sub(back)?);
        match (kind(1), kind(2)) {
            (Some(Kind::Identifier), Some(Kind::Def | Kind::Class))
            | (Some(Kind::Rsqb | Kind::Lambda), _) => Bracket::Other,
            (Some(Kind::Identifier | Kind::Rpar), _) => Bracket::Call,
            _ => Bracket::Group(index),
        }
    }

    /// The end of a name that can have hyphens, as `first-line-indent`.
    fn name_end(&self, index: usize) -> Option<usize> {
        let is_name = |index| {
            let word: &str = self.word(index);
            word.starts_with(|sign: char| sign.is_alphabetic() || sign == '_')
        };
        if !is_name(index) {
            return None;
        }
        let mut end = index + 1;
        while self.kind(end) == Some(Kind::Minus)
            && self.is_joined(end)
            && self.is_joined(end + 1)
            && is_name(end + 1)
        {
            end += 2;
        }
        Some(end)
    }

    fn add(&mut self, first: usize, last: usize, kind: HabitKind, text: Option<String>) -> usize {
        self.found.push(Habit {
            range: range(self.parts[first]).start..range(self.parts[last]).end,
            kind,
            text,
        });
        last + 1
    }

    fn kind(&self, index: usize) -> Option<Kind> {
        Some(self.parts.get(index)?.kind())
    }

    fn word(&self, index: usize) -> &str {
        let part = self.parts.get(index);
        part.and_then(|part| self.text.get(range(part)))
            .unwrap_or_default()
    }

    /// Whether there is no space before the part.
    fn is_joined(&self, index: usize) -> bool {
        let parts = index
            .checked_sub(1)
            .and_then(|before| self.parts.get(before..=index));
        parts.is_some_and(|parts| range(parts[0]).end == range(parts[1]).start)
    }

    fn next_part(&self, index: usize) -> Option<usize> {
        self.kind(index)
            .filter(|kind| !is_blank(*kind))
            .map(|_| index)
    }

    fn starts_line(&self, index: usize) -> bool {
        index
            .checked_sub(1)
            .is_none_or(|before| is_blank(self.parts[before].kind()))
    }

    fn ends_value(&self, index: usize) -> bool {
        self.kind(index)
            .is_none_or(|kind| kind == Kind::Comma || is_blank(kind) || is_close(kind))
    }

    /// The function of the Python package, in the form that this file can use.
    fn name_of(&self, function: &str) -> String {
        if self.is_defined(function) {
            function.to_owned()
        } else {
            format!("typst.{function}")
        }
    }

    /// Whether the file imports the name or gives it a value.
    fn is_defined(&self, name: &str) -> bool {
        (0..self.parts.len()).any(|index| {
            self.kind(index) == Some(Kind::Identifier)
                && self.word(index) == name
                && (self.is_imported(index)
                    || (self.starts_line(index) && self.kind(index + 1) == Some(Kind::Equal)))
        })
    }

    fn is_imported(&self, index: usize) -> bool {
        self.parts[..index]
            .iter()
            .rev()
            .map(|part| part.kind())
            .take_while(|kind| *kind != Kind::Newline)
            .any(|kind| kind == Kind::Import)
    }
}

const fn is_close(kind: Kind) -> bool {
    matches!(kind, Kind::Rpar | Kind::Rsqb | Kind::Rbrace)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts with the form of Typst, and their text in Python.
    fn found(text: &str) -> Vec<(&str, HabitKind, Option<String>)> {
        habits(text)
            .into_iter()
            .map(|habit| (&text[habit.range], habit.kind, habit.text))
            .collect()
    }

    /// The text after all changes.
    fn changed(text: &str) -> String {
        let mut changed = text.to_owned();
        for habit in habits(text).into_iter().rev() {
            changed.replace_range(habit.range, &habit.text.unwrap());
        }
        changed
    }

    #[test]
    fn a_number_with_a_unit_becomes_a_call() {
        let text = "a = [2cm, 1.5em, -3pt, 50%, 1in, 1fr, 90deg]\n";

        assert_eq!(
            changed(text),
            "a = [typst.cm(2), typst.em(1.5), -typst.pt(3), typst.percent(50), \
             typst.inch(1), typst.fr(1), typst.deg(90)]\n"
        );
    }

    #[test]
    fn an_imported_unit_needs_no_module() {
        assert_eq!(
            changed("from presswork.typst import cm\nassert line.left > 6cm\n"),
            "from presswork.typst import cm\nassert line.left > cm(6)\n"
        );
    }

    #[test]
    fn a_named_argument_gets_its_sign_and_its_name() {
        assert_eq!(
            changed("typst.par(first-line-indent: 1em, justify: true)\n"),
            "typst.par(first_line_indent=typst.em(1), justify=True)\n"
        );
        assert_eq!(
            changed("typst.par(first-line-indent=2, top-edge=3)\n"),
            "typst.par(first_line_indent=2, top_edge=3)\n"
        );
    }

    #[test]
    fn a_dictionary_changes_as_a_whole() {
        assert_eq!(
            changed("typst.page(margin: (top-edge: 2cm, x: (left: 1pt)))\n"),
            "typst.page(margin={\"top-edge\": typst.cm(2), \"x\": {\"left\": typst.pt(1)}})\n"
        );
    }

    #[test]
    fn content_becomes_a_text() {
        assert_eq!(
            changed("typst.quote([Good ink dries.])\n"),
            "typst.quote(\"Good ink dries.\")\n"
        );
        assert_eq!(
            changed("quote[Don't stop now]\n"),
            "quote(\"Don't stop now\")\n"
        );
        assert_eq!(
            found("typst.quote(1)[Good ink]\n"),
            [("[Good ink]", HabitKind::Content, None)]
        );
        assert_eq!(
            found("typst.quote([Good ink *dries*.])\n"),
            [("[Good ink *dries*.]", HabitKind::Content, None)]
        );
    }

    #[test]
    fn let_goes_away() {
        assert_eq!(changed("let ink = 2\n"), "ink = 2\n");
        assert_eq!(
            found("let ink(a) = 2\n"),
            [("let ink", HabitKind::Let, None)]
        );
    }

    #[test]
    fn a_comment_gets_the_sign_of_python() {
        assert_eq!(
            changed("// 2cm of ink\na = 1 // good ink\n"),
            "# 2cm of ink\na = 1 # good ink\n"
        );
    }

    #[test]
    fn a_block_in_braces_has_only_words() {
        assert_eq!(
            found("if ink {\n  a = 1\n}\n"),
            [("{", HabitKind::Block, None)]
        );
    }

    #[test]
    fn correct_python_has_no_habits() {
        let text = r#"
from presswork import Layout, typst
from presswork.typst import auto, cm

none = 3


def test(book: Layout, size: int = 7) -> None:
    """Good ink // 2cm."""
    rest = size%3 + size // 2 // none
    names = {"a": 1, "b": [1, 2]}
    both = sorted(names, key=lambda a, b=2: a), (lambda x, y: x)(1, 2)
    part = names["b"][0:1]
    if {1} == {none}:
        typst.par("A", first_line_indent=cm(1), leading=auto)
    assert [line for line in book] == [x if x else 1 for x in (1, 2)]
    print(f"{size:03} {none}", size-1, end="")
"#;

        assert_eq!(found(text), []);
    }
}
