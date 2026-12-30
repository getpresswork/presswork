//! The parts of a Python file that the editor shows. The text can have errors, because an author
//! writes it at the moment.

use std::ops::Range;

use ruff_python_ast::PySourceType;
use ruff_python_ast::token::{Token as Part, TokenKind as Kind};
use ruff_python_parser::parse_unchecked_source;
use ruff_text_size::Ranged;

mod fold;
mod habit;
mod import;
mod indent;
mod search;
mod token;

pub use habit::{Habit, HabitKind, habits};
pub use import::{Import, import_of};
pub use search::{Search, SearchKind, search_at};
pub use token::{Token, TokenKind};

/// The parts of a Python file in the order of the text.
#[derive(Debug, Clone, Default)]
pub struct Python {
    pub tokens: Vec<Token>,
    /// The first and the last line of each part that the editor can fold.
    pub folds: Vec<(usize, usize)>,
}

impl Python {
    #[must_use]
    pub fn new(text: &str) -> Self {
        let parsed = parse_unchecked_source(text, PySourceType::Python);
        let parts = parsed.tokens();
        Self {
            tokens: token::tokens(text, parts),
            folds: fold::folds(text, parts),
        }
    }
}

/// The spaces before the line after the offset, if they are not the spaces of this line.
#[must_use]
pub fn indent_after(text: &str, offset: usize) -> Option<String> {
    let parsed = parse_unchecked_source(text, PySourceType::Python);
    indent::indent_after(text, parsed.tokens(), offset)
}

/// The number of spaces of one step in the file.
#[must_use]
pub fn step(text: &str) -> usize {
    let parsed = parse_unchecked_source(text, PySourceType::Python);
    indent::step(text, parsed.tokens()).len()
}

fn range(part: &Part) -> Range<usize> {
    part.range().start().to_usize()..part.range().end().to_usize()
}

/// Whether the part has no letters or signs.
fn is_blank(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Newline | Kind::NonLogicalNewline | Kind::Indent | Kind::Dedent | Kind::EndOfFile
    )
}

const fn is_open_bracket(kind: Kind) -> bool {
    matches!(kind, Kind::Lpar | Kind::Lsqb | Kind::Lbrace)
}

const fn is_close_bracket(kind: Kind) -> bool {
    matches!(kind, Kind::Rpar | Kind::Rsqb | Kind::Rbrace)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn the_first_block_gives_the_step_of_the_file() {
        assert_eq!(step("if a:\n  b\n"), 2);
        assert_eq!(step("a = 1\n"), 4);
    }

    proptest! {
        #[test]
        fn any_text_has_parts_in_their_order(
            words in prop::collection::vec("def |if |a|1|cm|true|let |//|=|-|,|:|\\(|\\)|\\[|\\]|\"|\"\"\"|f\"|\\{|\\}|#|@|\\\\|é| |    |\t|\n|\r\n", 0..40),
        ) {
            let text = words.concat();
            let python = Python::new(&text);

            let mut end = 0;
            for token in &python.tokens {
                prop_assert!(token.range.start >= end && token.range.end > token.range.start);
                prop_assert!(text.get(token.range.clone()).is_some());
                end = token.range.end;
            }
            let count = text.split('\n').count();
            for (first, last) in &python.folds {
                prop_assert!(first < last && *last < count);
            }
            let mut end = 0;
            for habit in habits(&text) {
                prop_assert!(habit.range.start >= end && !habit.range.is_empty());
                prop_assert!(text.get(habit.range.clone()).is_some());
                end = habit.range.end;
            }
            for offset in (0..=text.len()).filter(|offset| text.is_char_boundary(*offset)) {
                let _ = indent_after(&text, offset);
            }
        }
    }

    fn searched(text: &str) -> Option<(SearchKind, String, bool)> {
        let offset = text.find('|').unwrap();
        let text = text.replace('|', "");
        let found = search_at(&text, offset)?;
        Some((
            found.kind,
            text[found.from..offset].to_owned(),
            found.ends_call,
        ))
    }

    #[test]
    fn the_words_of_a_search_are_known() {
        let words = |typed: &str, ends| Some((SearchKind::Words, typed.to_owned(), ends));

        assert_eq!(
            searched("a = book.line(\"Good i|\")"),
            words("Good i", true)
        );
        assert_eq!(searched("book.line('|', part=\"note\")"), words("", false));
        assert_eq!(
            searched("book.line(\n    \"The \\\"Ink|"),
            words("The \\\"Ink", false)
        );
        assert_eq!(searched("book.lines_with(\"Ink|\")"), words("Ink", false));
        assert_eq!(
            searched("assert book.labels[\"pl|\"].page"),
            Some((SearchKind::Label, "pl".to_owned(), false))
        );
    }

    #[test]
    fn other_texts_do_not_search_the_book() {
        for text in [
            "book.line(\"Ink\")|",
            "book.line(\"Ink\", part=\"no|\")",
            "notebook.line(\"In|\")",
            "sample.line(\"In|\")",
            "# book.line(\"In|\")",
            "name = \"In|\"",
        ] {
            assert_eq!(searched(text), None, "{text}");
        }
    }
}
