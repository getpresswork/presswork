use std::ops::Range;

use typst::syntax::{LinkedNode, SyntaxKind, SyntaxNode, parse, parse_code};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Equation {
    pub range: Range<usize>,
    pub math: String,
    pub block: bool,
}

#[must_use]
pub fn equation_at(text: &str, offset: usize) -> Option<Equation> {
    let root = parse(text);
    let range = innermost(&LinkedNode::new(&root), offset)?;
    let math = text[range.clone()]
        .strip_prefix('$')
        .and_then(|math| math.strip_suffix('$'))?;
    let block = math.starts_with(char::is_whitespace) && math.ends_with(char::is_whitespace);
    Some(Equation {
        math: math.trim().to_owned(),
        range,
        block,
    })
}

fn innermost(node: &LinkedNode<'_>, offset: usize) -> Option<Range<usize>> {
    node.children()
        .filter(|child| {
            let range = child.range();
            range.start <= offset && offset <= range.end
        })
        .find_map(|child| innermost(&child, offset))
        .or_else(|| (node.kind() == SyntaxKind::Equation).then(|| node.range()))
}

#[must_use]
pub fn equation(math: &str, block: bool) -> String {
    let math = math.trim();
    if block {
        format!("$ {math} $")
    } else {
        format!("${math}$")
    }
}

#[must_use]
pub fn is_math(math: &str) -> bool {
    !math.trim().is_empty()
        && [false, true].into_iter().all(|block| {
            let root = parse_code(&equation(math, block));
            let mut children = root.children();
            let first = children.next().map(SyntaxNode::kind);
            first == Some(SyntaxKind::Equation)
                && children.next().is_none()
                && root.errors_and_warnings().0.is_empty()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_finds_the_equation_around_it() {
        let text = "Text $x^2$ and\n$ sum_i a_i $\nEnd.";

        let inline = equation_at(text, 7).unwrap();
        let block = equation_at(text, text.find("sum").unwrap()).unwrap();

        assert_eq!((inline.math.as_str(), inline.block), ("x^2", false));
        assert_eq!(&text[inline.range], "$x^2$");
        assert_eq!((block.math.as_str(), block.block), ("sum_i a_i", true));
        assert_eq!(equation_at(text, 2), None);
        assert_eq!(equation_at(text, text.len()), None);
    }

    #[test]
    fn an_equation_in_text_has_no_spaces_and_a_block_has_them() {
        assert_eq!(equation(" x ", false), "$x$");
        assert_eq!(equation("x", true), "$ x $");
    }

    #[test]
    fn only_complete_math_is_correct() {
        for math in ["x", "frac(a, b)", "a \\ b", "\"text\" + x"] {
            assert!(is_math(math), "{math}");
        }
        for math in ["", "  ", "x $ y", "x $ + $ y", "\"open", "x\\"] {
            assert!(!is_math(math), "{math}");
        }
    }
}
