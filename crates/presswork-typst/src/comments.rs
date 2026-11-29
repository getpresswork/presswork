use std::ops::Range;

use typst::syntax::{LinkedNode, SyntaxKind, parse};

#[must_use]
pub fn comment_ranges(text: &str) -> Vec<Range<usize>> {
    let root = parse(text);
    let mut found = Vec::new();
    let mut pending = vec![LinkedNode::new(&root)];
    while let Some(node) = pending.pop() {
        if matches!(
            node.kind(),
            SyntaxKind::LineComment | SyntaxKind::BlockComment
        ) {
            found.push(node.range());
        } else {
            pending.extend(node.children());
        }
    }
    found.sort_by_key(|range| range.start);
    found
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

        let ranges: Vec<&str> = comment_ranges(text)
            .into_iter()
            .map(|range| &text[range])
            .collect();

        assert_eq!(ranges, ["// #12 here", "/* #7 */"]);
    }

    #[test]
    fn text_in_a_string_is_not_a_comment() {
        assert_eq!(
            comment_ranges("#let x = \"// #3\""),
            Vec::<Range<usize>>::new()
        );
    }
}
