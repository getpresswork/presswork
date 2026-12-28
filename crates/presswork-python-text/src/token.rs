use std::ops::Range;

use ruff_python_ast::token::{Token as Part, TokenKind as Kind};

use crate::{is_blank, range};

/// What a part of the text is. The editor has a color for each kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    Comment,
    Keyword,
    /// The name of a function or a class, where the text defines or calls it.
    Function,
    /// The sign and the name of a decorator.
    Decorator,
    Text,
    Number,
    Mark,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub range: Range<usize>,
    pub kind: TokenKind,
}

pub(crate) fn tokens(text: &str, parts: &[Part]) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut is_decorator = false;
    for (index, part) in parts.iter().enumerate() {
        let starts_line = parts[..index]
            .iter()
            .rev()
            .find(|part| part.kind() != Kind::Indent && part.kind() != Kind::Dedent)
            .is_none_or(|part| matches!(part.kind(), Kind::Newline | Kind::NonLogicalNewline));
        if starts_line {
            is_decorator = part.kind() == Kind::At;
        }
        is_decorator &= matches!(part.kind(), Kind::At | Kind::Identifier | Kind::Dot);
        let kind = if is_decorator {
            Some(TokenKind::Decorator)
        } else {
            kind(parts, index)
        };
        let range = range(part);
        if let Some(kind) = kind
            && text.get(range.clone()).is_some_and(|text| !text.is_empty())
            && tokens
                .last()
                .is_none_or(|last| last.range.end <= range.start)
        {
            tokens.push(Token { range, kind });
        }
    }
    tokens
}

fn kind(parts: &[Part], index: usize) -> Option<TokenKind> {
    let kind = parts[index].kind();
    if is_blank(kind) {
        return None;
    }
    Some(match kind {
        Kind::Identifier => return name_kind(parts, index),
        Kind::Comment => TokenKind::Comment,
        Kind::Int | Kind::Float | Kind::Complex => TokenKind::Number,
        Kind::String
        | Kind::FStringStart
        | Kind::FStringMiddle
        | Kind::FStringEnd
        | Kind::TStringStart
        | Kind::TStringMiddle
        | Kind::TStringEnd => TokenKind::Text,
        Kind::Unknown | Kind::Question | Kind::IpyEscapeCommand => TokenKind::Error,
        kind if kind.is_keyword() => TokenKind::Keyword,
        _ => TokenKind::Mark,
    })
}

/// A variable has no color, as in Typst.
fn name_kind(parts: &[Part], index: usize) -> Option<TokenKind> {
    let before = index.checked_sub(1).map(|index| parts[index].kind());
    let after = parts.get(index + 1).map(Part::kind);
    let is_defined = matches!(before, Some(Kind::Def | Kind::Class));
    (is_defined || after == Some(Kind::Lpar)).then_some(TokenKind::Function)
}

#[cfg(test)]
mod tests {
    use super::TokenKind::{
        self, Comment, Decorator, Error, Function, Keyword, Mark, Number, Text,
    };
    use crate::Python;

    fn kinds(text: &str) -> Vec<(&str, TokenKind)> {
        let tokens = Python::new(text).tokens;
        tokens
            .into_iter()
            .map(|token| (&text[token.range], token.kind))
            .collect()
    }

    #[test]
    fn a_function_has_the_colors_of_its_parts() {
        assert_eq!(
            kinds("def area(r):  # A circle\n    return 3.14 * r\n"),
            [
                ("def", Keyword),
                ("area", Function),
                ("(", Mark),
                (")", Mark),
                (":", Mark),
                ("# A circle", Comment),
                ("return", Keyword),
                ("3.14", Number),
                ("*", Mark),
            ]
        );
    }

    #[test]
    fn a_decorator_has_one_color_up_to_its_arguments() {
        assert_eq!(
            kinds("@pytest.mark.slow(1)\ndef f(): ...\nm = a @ b"),
            [
                ("@", Decorator),
                ("pytest", Decorator),
                (".", Decorator),
                ("mark", Decorator),
                (".", Decorator),
                ("slow", Decorator),
                ("(", Mark),
                ("1", Number),
                (")", Mark),
                ("def", Keyword),
                ("f", Function),
                ("(", Mark),
                (")", Mark),
                (":", Mark),
                ("...", Mark),
                ("=", Mark),
                ("@", Mark),
            ]
        );
    }

    #[test]
    fn a_value_in_a_formatted_string_is_not_text() {
        assert_eq!(
            kinds("f\"{size:.1f} mm\""),
            [
                ("f\"", Text),
                ("{", Mark),
                (":", Mark),
                (".1f", Text),
                ("}", Mark),
                (" mm", Text),
                ("\"", Text),
            ]
        );
    }

    #[test]
    fn a_name_that_is_a_keyword_in_other_places_stays_a_name() {
        assert_eq!(kinds("match = type"), [("=", Mark)]);
        assert_eq!(kinds("match x:\n    case 1: ...")[0], ("match", Keyword));
    }

    #[test]
    fn a_text_with_errors_keeps_its_colors() {
        assert_eq!(kinds("print(\"open")[0], ("print", Function));
        assert_eq!(kinds("a = $")[1], ("$", Error));
    }

    #[test]
    fn many_open_brackets_do_not_stop_the_program() {
        let text = "(".repeat(100_000);

        assert_eq!(Python::new(&text).tokens.len(), 100_000);
    }
}
