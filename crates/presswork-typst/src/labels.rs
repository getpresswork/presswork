use std::ops::Range;

use typst::syntax::{LinkedNode, SyntaxKind, parse};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelPlace {
    pub range: Range<usize>,
    pub name: String,
    pub defines: bool,
}

#[must_use]
pub fn label_places(text: &str) -> Vec<LabelPlace> {
    let root = parse(text);
    let mut places = Vec::new();
    collect(&LinkedNode::new(&root), &mut places);
    places
}

fn collect(node: &LinkedNode<'_>, places: &mut Vec<LabelPlace>) {
    for child in node.children() {
        let range = child.range();
        let (range, defines) = match child.kind() {
            SyntaxKind::Label => (
                range.start + 1..range.end - 1,
                node.kind() == SyntaxKind::Markup,
            ),
            SyntaxKind::RefMarker => (range.start + 1..range.end, false),
            _ => {
                collect(&child, places);
                continue;
            }
        };
        let name = child.leaf_text().trim_matches(['<', '>', '@']).to_owned();
        places.push(LabelPlace {
            range,
            name,
            defines,
        });
    }
}

#[must_use]
pub fn is_label_name(name: &str) -> bool {
    !name.is_empty()
        && !name.ends_with(['.', ':'])
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || "_-:.".contains(character))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_references_have_their_places() {
        let text = "= Paper <paper>\nSee @paper, @fig-press[p. 4] and #ref(<paper>).\n\
            #figure(rect()) <fig-press>\n// <no>\n`<no>` $x$ <eq:one.a>";

        let places: Vec<(String, bool)> = label_places(text)
            .into_iter()
            .map(|place| {
                assert_eq!(&text[place.range], place.name);
                (place.name, place.defines)
            })
            .collect();

        let place = |name: &str, defines| (name.to_owned(), defines);
        assert_eq!(
            places,
            [
                place("paper", true),
                place("paper", false),
                place("fig-press", false),
                place("paper", false),
                place("fig-press", true),
                place("eq:one.a", true),
            ]
        );
    }

    #[test]
    fn a_label_name_has_only_the_characters_of_typst() {
        for name in ["paper", "fig-press", "eq:one", "kapitel_2", "глава", "a.b"] {
            assert!(is_label_name(name), "{name}");
        }
        for name in ["", "two words", "end.", "end:", "a>b", "@a"] {
            assert!(!is_label_name(name), "{name}");
        }
    }
}
