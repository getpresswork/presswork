use typst::syntax::{SyntaxKind, SyntaxNode, parse};

const MARKS: &str = "\\#$*_`@<>[]~";

#[must_use]
pub fn markup_text(text: &str) -> String {
    let mut markup = String::with_capacity(text.len());
    let start = text.trim_start();
    let number = start.trim_start_matches(|character: char| character.is_ascii_digit());
    let is_item = number.len() < start.len() && number.starts_with(['.', ')']);
    let mark = if is_item {
        Some(text.len() - number.len())
    } else {
        start
            .starts_with(['=', '-', '+', '/'])
            .then(|| text.len() - start.len())
    };
    let mut before = ' ';
    for (at, character) in text.char_indices() {
        let is_comment = before == '/' && matches!(character, '/' | '*') && !after_scheme(text, at);
        if MARKS.contains(character) || mark == Some(at) || is_comment {
            markup.push('\\');
        }
        markup.push(character);
        before = character;
    }
    markup
}

/// The text has signs that are only in Typst markup, such as `*bold*` or `#image("a.png")`.
#[must_use]
pub fn has_markup(text: &str) -> bool {
    let root = parse(text);
    root.errors_and_warnings().0.is_empty() && is_markup(&root)
}

fn is_markup(node: &SyntaxNode) -> bool {
    match node.kind() {
        SyntaxKind::Strong | SyntaxKind::Emph => is_tight(node),
        SyntaxKind::Heading
        | SyntaxKind::FuncCall
        | SyntaxKind::SetRule
        | SyntaxKind::ShowRule
        | SyntaxKind::LetBinding
        | SyntaxKind::ModuleImport
        | SyntaxKind::ModuleInclude => true,
        SyntaxKind::Equation => false,
        _ => node.children().any(is_markup),
    }
}

/// There is no space between the signs and the words. Two asterisks of footnotes have a space.
fn is_tight(node: &SyntaxNode) -> bool {
    let text = node.full_text();
    let words = text.trim_matches(['*', '_']);
    !words.is_empty() && words.trim() == words
}

fn after_scheme(text: &str, at: usize) -> bool {
    text[..at].ends_with("http:/") || text[..at].ends_with("https:/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_plain(text: &str) -> bool {
        let root = parse(&markup_text(text));
        root.errors_and_warnings().0.is_empty()
            && root.children().all(|node| {
                matches!(
                    node.kind(),
                    SyntaxKind::Text
                        | SyntaxKind::Space
                        | SyntaxKind::Escape
                        | SyntaxKind::SmartQuote
                        | SyntaxKind::Shorthand
                )
            })
    }

    #[test]
    fn normal_text_stays_as_it_is() {
        for text in [
            "Good books start with \"good\" paper.",
            "It costs 12.50, or 3 - 4 = -1.",
            "See https://example.com/a/b for more.",
        ] {
            assert_eq!(markup_text(text), text);
        }
    }

    #[test]
    fn markup_differs_from_plain_text_with_signs() {
        for text in [
            "A *bold* word",
            "- a list with _one_ word",
            "#set text(size: 12pt)\nInk",
            "= On paper\nInk",
            "See #emph[this].",
        ] {
            assert!(has_markup(text), "{text}");
        }
        for text in [
            "It costs $5, and the other one $6.",
            "* See the letters. * See the books.",
            "Problem #5 of ann@example.com",
            "an open [bracket and a # sign",
            "a_name_with_lines and 5 * 3 * 2",
            "Good ink dries slowly.",
        ] {
            assert!(!has_markup(text), "{text}");
        }
    }

    #[test]
    fn the_marks_of_typst_become_letters() {
        for text in [
            "A #hash, a $5 price, *stars*, _lines_, and `ticks`",
            "ann@example.com <label> [brackets] and a back\\slash",
            "a // comment and a /* second one",
            "= Not a heading",
            "- not a list",
            "+ not a list",
            "/ Not: a term",
            "12. Not a list",
            "1) one",
        ] {
            assert!(is_plain(text), "{} from {text}", markup_text(text));
        }
        assert_eq!(markup_text("1984. A year"), "1984\\. A year");
        assert_eq!(markup_text("5 * 3"), "5 \\* 3");
    }
}
