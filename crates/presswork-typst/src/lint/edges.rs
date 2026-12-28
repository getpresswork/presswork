use std::collections::HashMap;
use std::ops::Range;

use typst::syntax::{LinkedNode, SyntaxKind};

use super::layout::{called, is_inline};
use super::{Found, SourceCheck};

/// The content of a name that starts or ends with a line break. Typst makes a
/// space of the line break.
struct Definition {
    file: usize,
    name: String,
    first: Option<Range<usize>>,
    last: Option<Range<usize>>,
}

/// The names that stand directly at a word of a text.
#[derive(Debug, Clone, Copy, Default)]
struct Touches {
    before: bool,
    after: bool,
}

#[derive(Default)]
pub(super) struct Edges {
    definitions: Vec<Definition>,
    uses: HashMap<String, Touches>,
}

impl Edges {
    /// `block` is the content in square brackets that the name stands for.
    pub(super) fn see_definition(&mut self, file: usize, name: &str, block: &LinkedNode<'_>) {
        let nodes: Vec<LinkedNode<'_>> = block
            .children()
            .find(|child| child.kind() == SyntaxKind::Markup)
            .map_or_else(Vec::new, |markup| markup.children().collect());
        let edge = |node: Option<&LinkedNode<'_>>| {
            node.filter(|node| node.kind() == SyntaxKind::Space && node.leaf_text().contains('\n'))
                .map(LinkedNode::range)
        };
        let is_after_comment = nodes
            .iter()
            .rev()
            .nth(1)
            .is_some_and(|node| node.kind() == SyntaxKind::LineComment);
        let (first, last) = if nodes.len() > 1 && is_inline(&nodes) {
            let last = edge(nodes.last()).filter(|_| !is_after_comment);
            (edge(nodes.first()), last)
        } else {
            (None, None)
        };
        self.definitions.push(Definition {
            file,
            name: name.to_owned(),
            first,
            last,
        });
    }

    pub(super) fn see_uses(&mut self, nodes: &[LinkedNode<'_>]) {
        for (index, node) in nodes.iter().enumerate() {
            if index == 0 || nodes[index - 1].kind() != SyntaxKind::Hash {
                continue;
            }
            let name = match node.kind() {
                SyntaxKind::Ident => node.leaf_text().as_str(),
                _ => called(node).unwrap_or_default(),
            };
            if name.is_empty() {
                continue;
            }
            let is_word = |node: Option<&LinkedNode<'_>>| {
                node.is_some_and(|node| {
                    !node.kind().is_trivia()
                        && !matches!(node.kind(), SyntaxKind::Semicolon | SyntaxKind::Linebreak)
                })
            };
            let touches = self.uses.entry(name.to_owned()).or_default();
            touches.before |= is_word(index.checked_sub(2).and_then(|at| nodes.get(at)));
            touches.after |= is_word(nodes.get(index + 1));
        }
    }

    /// The line breaks that put a space next to a word, with the file of each.
    pub(super) fn problems(self) -> Vec<(usize, Found)> {
        let mut places: HashMap<&str, usize> = HashMap::new();
        for definition in &self.definitions {
            *places.entry(&definition.name).or_default() += 1;
        }
        let mut found = Vec::new();
        for definition in &self.definitions {
            let Some(touches) = self.uses.get(&definition.name) else {
                continue;
            };
            if places.get(definition.name.as_str()) != Some(&1) {
                continue;
            }
            let first = definition.first.as_ref().filter(|_| touches.before);
            let last = definition.last.as_ref().filter(|_| touches.after);
            found.extend(first.into_iter().chain(last).map(|range| {
                let problem = Found {
                    check: SourceCheck::SpaceFromFunction,
                    name: definition.name.clone(),
                    range: range.clone(),
                    correction: Some(String::new()),
                };
                (definition.file, problem)
            }));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::super::SourceCheck::SpaceFromFunction;
    use super::super::tests::{corrected, places};

    const NONE: [&str; 0] = [];

    #[test]
    fn a_line_break_at_the_edge_of_a_function_goes_away() {
        assert_eq!(
            corrected(
                SpaceFromFunction,
                "#let term(x) = [\n  *#x*\n]\nWe use #term[ink], not (#term[paint])."
            ),
            "#let term(x) = [*#x*]\nWe use #term[ink], not (#term[paint])."
        );
        assert_eq!(
            corrected(SpaceFromFunction, "#let name = [\n  Ink\n]\nWe use #name."),
            "#let name = [\n  Ink]\nWe use #name."
        );
    }

    #[test]
    fn a_line_break_that_shows_no_space_is_correct() {
        for text in [
            "#let term(x) = [\n  *#x*\n]\nWe use #term[ink] here.",
            "#let note(x) = [\n  #block[#x]\n]\nWe#note[ink], not.",
            "#let two = [\n  One.\n\n  Two.\n]\n#two.",
            "#let term(x) = [*#x*]\nWe use #term[ink], not.",
        ] {
            assert_eq!(places(SpaceFromFunction, text), NONE, "{text}");
        }
    }
}
