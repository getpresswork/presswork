use typst::syntax::ast;
use typst::syntax::{LinkedNode, SyntaxKind};

use super::{Found, SourceCheck};

/// Functions with content that cannot be in a line of a text.
const BLOCKS: [&str; 18] = [
    "align",
    "bibliography",
    "block",
    "colbreak",
    "columns",
    "enum",
    "figure",
    "grid",
    "heading",
    "include",
    "list",
    "outline",
    "pad",
    "pagebreak",
    "place",
    "stack",
    "table",
    "v",
];

/// Finds the rules in a text that have an effect that the writer does not see in
/// the source, and the space that a writer adds by hand.
pub(super) fn check(nodes: &[LinkedNode<'_>], found: &mut Vec<Found>) {
    for (index, node) in nodes.iter().enumerate() {
        let (before, after) = (&nodes[..index], &nodes[index + 1..]);
        match node.kind() {
            SyntaxKind::SetRule if target(node) == Some("page") => {
                if is_in_text(before, after) {
                    found.push(named(SourceCheck::PageRuleInText, "set page", node));
                }
            }
            SyntaxKind::ContentBlock => found.extend(paragraph_rule(before, node, after)),
            SyntaxKind::FuncCall | SyntaxKind::Linebreak if is_by_hand(before, node, after) => {
                let name = called(node).unwrap_or("\\");
                found.push(named(SourceCheck::ManualLayout, name, node));
            }
            _ => {}
        }
    }
}

/// A problem at the first words of a node.
fn named(check: SourceCheck, name: &str, node: &LinkedNode<'_>) -> Found {
    let range = node.range();
    let is_start = node.get().full_text().starts_with(name);
    let end = if is_start {
        range.start + name.len()
    } else {
        range.end
    };
    Found {
        check,
        name: name.to_owned(),
        range: range.start..end,
        correction: None,
    }
}

pub(super) fn target<'a>(node: &LinkedNode<'a>) -> Option<&'a str> {
    match node.get().cast::<ast::SetRule<'a>>()?.target() {
        ast::Expr::Ident(name) => Some(name.as_str()),
        _ => None,
    }
}

pub(super) fn called<'a>(node: &LinkedNode<'a>) -> Option<&'a str> {
    match node.get().cast::<ast::FuncCall<'a>>()?.callee() {
        ast::Expr::Ident(name) => Some(name.as_str()),
        _ => None,
    }
}

/// Whether all of this content can be in a line of a text.
pub(super) fn is_inline(nodes: &[LinkedNode<'_>]) -> bool {
    !nodes.iter().any(|node| match node.kind() {
        SyntaxKind::Parbreak
        | SyntaxKind::Heading
        | SyntaxKind::ListItem
        | SyntaxKind::EnumItem
        | SyntaxKind::TermItem
        | SyntaxKind::ModuleInclude => true,
        SyntaxKind::Equation => node
            .cast::<ast::Equation<'_>>()
            .is_some_and(ast::Equation::block),
        SyntaxKind::FuncCall => called(node).is_none_or(|name| BLOCKS.contains(&name)),
        SyntaxKind::SetRule => {
            target(node).is_none_or(|name| BLOCKS.contains(&name) || name == "page")
        }
        _ => false,
    })
}

/// Rules, names, and spaces show nothing.
fn shows_nothing(node: &LinkedNode<'_>) -> bool {
    node.kind().is_trivia()
        || matches!(
            node.kind(),
            SyntaxKind::Hash
                | SyntaxKind::Semicolon
                | SyntaxKind::SetRule
                | SyntaxKind::ShowRule
                | SyntaxKind::LetBinding
                | SyntaxKind::ModuleImport
        )
}

fn is_words(node: &LinkedNode<'_>) -> bool {
    matches!(
        node.kind(),
        SyntaxKind::Text
            | SyntaxKind::SmartQuote
            | SyntaxKind::Strong
            | SyntaxKind::Emph
            | SyntaxKind::Ref
            | SyntaxKind::Link
            | SyntaxKind::Escape
            | SyntaxKind::Shorthand
    )
}

/// Whether the text goes on at the two sides of a place.
fn is_in_text(before: &[LinkedNode<'_>], after: &[LinkedNode<'_>]) -> bool {
    let before = before.iter().rev().find(|node| !shows_nothing(node));
    let after = after.iter().find(|node| !shows_nothing(node));
    before.is_some_and(is_words) && after.is_some_and(is_words)
}

/// A rule for paragraphs in a part of a paragraph divides the paragraph.
fn paragraph_rule(
    before: &[LinkedNode<'_>],
    block: &LinkedNode<'_>,
    after: &[LinkedNode<'_>],
) -> Option<Found> {
    let markup = block
        .children()
        .find(|child| child.kind() == SyntaxKind::Markup)?;
    let nodes: Vec<LinkedNode<'_>> = markup.children().collect();
    let rule = nodes
        .iter()
        .find(|node| node.kind() == SyntaxKind::SetRule && target(node) == Some("par"))?;
    let is_near =
        |node: &&LinkedNode<'_>| !matches!(node.kind(), SyntaxKind::Hash | SyntaxKind::Space);
    let is_part = before.iter().rev().find(is_near).is_some_and(is_words)
        || after.iter().find(is_near).is_some_and(is_words);
    (is_part && is_inline(&nodes)).then(|| named(SourceCheck::ParagraphRuleInText, "set par", rule))
}

fn is_by_hand(before: &[LinkedNode<'_>], node: &LinkedNode<'_>, after: &[LinkedNode<'_>]) -> bool {
    let kind = |node: &LinkedNode<'_>| match called(node) {
        Some("v") => Some("v"),
        Some("linebreak") => Some("linebreak"),
        _ => (node.kind() == SyntaxKind::Linebreak).then_some("linebreak"),
    };
    match called(node) {
        Some("pagebreak") => {
            return after
                .iter()
                .find(|node| !shows_nothing(node))
                .is_some_and(is_words);
        }
        Some("v" | "h") if is_negative(node) => return true,
        _ => {}
    }
    let last = before
        .iter()
        .rev()
        .find(|node| !node.kind().is_trivia() && node.kind() != SyntaxKind::Hash);
    kind(node).is_some() && last.is_some_and(|last| kind(last) == kind(node))
}

fn is_negative(node: &LinkedNode<'_>) -> bool {
    node.cast::<ast::FuncCall<'_>>()
        .and_then(|call| call.args().items().next())
        .is_some_and(|first| {
            matches!(first, ast::Arg::Pos(ast::Expr::Unary(value)) if value.op() == ast::UnOp::Neg)
        })
}

#[cfg(test)]
mod tests {
    use super::super::SourceCheck::{ManualLayout, PageRuleInText, ParagraphRuleInText};
    use super::super::tests::places;

    const NONE: [&str; 0] = [];

    #[test]
    fn a_page_rule_between_two_paragraphs_starts_a_page() {
        let text = "One.\n\n#set page(numbering: \"1\")\nTwo.";
        assert_eq!(places(PageRuleInText, text), ["set page"]);
    }

    #[test]
    fn a_page_rule_at_a_new_page_or_before_a_chapter_is_correct() {
        for text in [
            "#let a = 1\n#set page(numbering: \"1\")\nOne.",
            "One.\n#pagebreak()\n#set page(numbering: \"1\")\nTwo.",
            "One.\n#set page(numbering: \"1\")\n#pagebreak()\nTwo.",
            "One.\n#set page(numbering: \"1\")\n= Two\nTwo.",
        ] {
            assert_eq!(places(PageRuleInText, text), NONE, "{text}");
        }
    }

    #[test]
    fn a_paragraph_rule_divides_the_paragraph() {
        let text = "One two #[#set par(leading: 2em); three four] five.";
        assert_eq!(places(ParagraphRuleInText, text), ["set par"]);
    }

    #[test]
    fn a_paragraph_rule_for_full_paragraphs_is_correct() {
        for text in [
            "One.\n\n#[#set par(leading: 2em)\nTwo.\n\nThree.]\n\nFour.",
            "One.\n\n#[\n#set par(leading: 2em)\nTwo.\n]\n\nThree.",
            "One #[#set text(red); two] three.",
        ] {
            assert_eq!(places(ParagraphRuleInText, text), NONE, "{text}");
        }
    }

    #[test]
    fn space_that_a_writer_adds_by_hand_is_a_problem() {
        let text = "One.\n#v(1em)\n#v(1em)\nTwo \\\n\\\nThree.\n#v(-1em)\n#pagebreak()\nFour.";
        assert_eq!(places(ManualLayout, text), ["v", "\\", "v", "pagebreak"]);
    }

    #[test]
    fn one_space_and_a_break_before_a_chapter_are_correct() {
        let text = "One.\n#v(1em)\nTwo \\\nThree.\n#pagebreak()\n= Four";
        assert_eq!(places(ManualLayout, text), NONE);
    }
}
