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

fn after_scheme(text: &str, at: usize) -> bool {
    text[..at].ends_with("http:/") || text[..at].ends_with("https:/")
}

#[cfg(test)]
mod tests {
    use typst::syntax::{SyntaxKind, parse};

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
