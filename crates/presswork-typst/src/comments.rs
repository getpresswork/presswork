use std::ops::Range;

use typst::syntax::{LinkedNode, Side, Source, SyntaxKind, parse};

/// Reports which places of a text are in a comment.
///
/// It keeps the text and parses only the part that an edit changed.
#[derive(Debug)]
pub struct Comments(Source);

impl Default for Comments {
    fn default() -> Self {
        Self(Source::detached(""))
    }
}

impl Comments {
    pub fn read(&mut self, text: &str) {
        self.0.replace(text);
    }

    #[must_use]
    pub fn contains(&self, offset: usize) -> bool {
        LinkedNode::new(self.0.root())
            .leaf_at(offset, Side::After)
            .is_some_and(|leaf| {
                matches!(
                    leaf.kind(),
                    SyntaxKind::LineComment | SyntaxKind::BlockComment
                )
            })
    }
}

#[must_use]
pub fn citation_keys(text: &str) -> Vec<(Range<usize>, String)> {
    let root = parse(text);
    let mut found = Vec::new();
    let mut pending = vec![LinkedNode::new(&root)];
    while let Some(node) = pending.pop() {
        if node.kind() == SyntaxKind::RefMarker {
            if let Some(key) = text[node.range()].strip_prefix('@')
                && !key.is_empty()
            {
                found.push((node.range(), key.to_owned()));
            }
        } else {
            pending.extend(node.children());
        }
    }
    found.sort_by_key(|(range, _)| range.start);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citations_are_the_references_in_markup() {
        let text = "As @gutenberg[p. 4] says, and @fig-press.\n// @not-this\n#let x = \"@nor-this\"\nann\\@example.com";

        let keys: Vec<(&str, String)> = citation_keys(text)
            .into_iter()
            .map(|(range, key)| (&text[range], key))
            .collect();

        assert_eq!(
            keys,
            [
                ("@gutenberg", "gutenberg".to_owned()),
                ("@fig-press", "fig-press".to_owned())
            ]
        );
    }

    #[test]
    fn line_and_block_comments_are_found_in_markup_and_code() {
        let text = "Text // #12 here\n#let x = 1 /* #7 */\nhttps://example.com\n";

        let mut comments = Comments::default();
        comments.read(text);

        let found: String = (0..text.len())
            .filter(|offset| comments.contains(*offset))
            .map(|offset| &text[offset..=offset])
            .collect();

        assert_eq!(found, "// #12 here/* #7 */");
    }

    #[test]
    fn text_in_a_string_is_not_a_comment() {
        let mut comments = Comments::default();
        comments.read("#let x = \"// #3\"");

        assert!((0..16).all(|offset| !comments.contains(offset)));
    }

    #[test]
    fn a_change_moves_the_comments() {
        let mut comments = Comments::default();
        comments.read("Text // one\n");

        comments.read("Text one\n/* two */");

        assert!(!comments.contains(5));
        assert!(comments.contains(9));
    }
}
