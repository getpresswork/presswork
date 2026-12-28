use std::collections::HashSet;
use std::ops::Range;

use typst::foundations::Value;
use typst::syntax::ast::{self, AstNode as _};
use typst::syntax::{LinkedNode, Source, SyntaxKind};

use super::layout::{called, target};
use super::{Found, SourceCheck};
use crate::world::World;

/// A name in a scope. A name that hides a function of Typst has the place that
/// gives it a different value.
struct Name {
    text: String,
    hides: Option<Range<usize>>,
    /// The value can be a function, because the caller gives it.
    is_parameter: bool,
}

/// Finds the names that hide a function of Typst and that the source then uses as
/// this function.
pub(super) struct Names<'a> {
    world: &'a World,
    scopes: Vec<Vec<Name>>,
    reported: HashSet<usize>,
    found: Vec<Found>,
    /// The places that use a hidden function, each with the place of the name.
    uses: Vec<(Range<usize>, Range<usize>)>,
}

impl<'a> Names<'a> {
    pub(super) fn in_source(world: &'a World, source: &Source) -> Vec<Found> {
        Self::see_source(world, source).found
    }

    fn see_source(world: &'a World, source: &Source) -> Self {
        let mut names = Self {
            world,
            scopes: vec![Vec::new()],
            reported: HashSet::new(),
            found: Vec::new(),
            uses: Vec::new(),
        };
        names.see(&LinkedNode::new(source.root()));
        names
    }

    fn see(&mut self, node: &LinkedNode<'_>) {
        let opens = matches!(
            node.kind(),
            SyntaxKind::CodeBlock | SyntaxKind::ContentBlock | SyntaxKind::Closure
        );
        if opens {
            self.scopes.push(Vec::new());
        }
        match node.kind() {
            SyntaxKind::Closure => self.parameters(node),
            SyntaxKind::FuncCall => self.used(node, called(node), true),
            SyntaxKind::SetRule => self.used(node, target(node), false),
            SyntaxKind::ShowRule => self.used(node, selector(node), false),
            _ => {}
        }
        for child in node.children() {
            self.see(&child);
        }
        if opens {
            self.scopes.pop();
        }
        // The value of a name cannot use the name.
        if node.kind() == SyntaxKind::LetBinding {
            self.binding(node);
        }
    }

    fn binding(&mut self, node: &LinkedNode<'_>) {
        let Some(binding) = node.cast::<ast::LetBinding<'_>>() else {
            return;
        };
        let is_function = match binding.init() {
            None => true,
            Some(value) => !matches!(
                value,
                ast::Expr::Str(_)
                    | ast::Expr::ContentBlock(_)
                    | ast::Expr::Array(_)
                    | ast::Expr::Dict(_)
                    | ast::Expr::Int(_)
                    | ast::Expr::Float(_)
                    | ast::Expr::Numeric(_)
                    | ast::Expr::Bool(_)
                    | ast::Expr::None(_)
                    | ast::Expr::Auto(_)
            ),
        };
        for name in binding.kind().bindings() {
            self.give(node, name, !is_function, false);
        }
    }

    fn parameters(&mut self, node: &LinkedNode<'_>) {
        let Some(closure) = node.cast::<ast::Closure<'_>>() else {
            return;
        };
        for parameter in closure.params().children() {
            let names = match parameter {
                ast::Param::Pos(pattern) => pattern.bindings(),
                ast::Param::Named(named) => vec![named.name()],
                ast::Param::Spread(rest) => rest.sink_ident().into_iter().collect(),
            };
            for name in names {
                self.give(node, name, true, true);
            }
        }
    }

    fn give(
        &mut self,
        node: &LinkedNode<'_>,
        name: ast::Ident<'_>,
        has_value: bool,
        is_parameter: bool,
    ) {
        let hides = (has_value && self.is_standard(name.as_str()))
            .then(|| node.find(name.span()).map(|place| place.range()))
            .flatten();
        if let Some(scope) = self.scopes.last_mut() {
            scope.push(Name {
                text: name.as_str().to_owned(),
                hides,
                is_parameter,
            });
        }
    }

    fn is_standard(&self, name: &str) -> bool {
        typst::World::library(self.world)
            .global
            .scope()
            .get(name)
            .is_some_and(|binding| matches!(binding.read(), Value::Func(_) | Value::Type(_)))
    }

    fn used(&mut self, node: &LinkedNode<'_>, name: Option<&str>, is_call: bool) {
        let Some(text) = name else {
            return;
        };
        let last = self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| scope.iter().rev().find(|name| name.text == text));
        // A call can use a function that the caller gives.
        let Some(range) = last
            .filter(|name| !(is_call && name.is_parameter))
            .and_then(|name| name.hides.clone())
        else {
            return;
        };
        if let Some(place) = node.children().find(|child| child.leaf_text() == text) {
            self.uses.push((place.range(), range.clone()));
        }
        if self.reported.insert(range.start) {
            self.found.push(Found {
                check: SourceCheck::HiddenName,
                name: text.to_owned(),
                range,
                correction: None,
            });
        }
    }
}

/// The place that gives a different value to the function at a place.
pub(crate) fn hidden_at(world: &World, source: &Source, place: &Range<usize>) -> Option<usize> {
    Names::see_source(world, source)
        .uses
        .into_iter()
        .find_map(|(used, name)| (used == *place).then_some(name.start))
}

fn selector<'a>(node: &LinkedNode<'a>) -> Option<&'a str> {
    match node.get().cast::<ast::ShowRule<'a>>()?.selector()? {
        ast::Expr::Ident(name) => Some(name.as_str()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::SourceCheck::HiddenName;
    use super::super::tests::places;

    const NONE: [&str; 0] = [];

    #[test]
    fn a_name_that_hides_a_function_with_a_use_is_a_problem() {
        assert_eq!(
            places(HiddenName, "#let text = \"abc\"\n#set text(red)\n#text"),
            ["text"]
        );
        assert_eq!(
            places(HiddenName, "#let table = 3\n#figure(table(columns: 2)[a])"),
            ["table"]
        );
        assert_eq!(
            places(
                HiddenName,
                "#let note(text) = {\n  set text(red)\n  text\n}"
            ),
            ["text"]
        );
    }

    #[test]
    fn a_name_without_such_a_use_is_correct() {
        for text in [
            "#let title = [Ink]\n#title",
            "#let text = text.with(red)\n#text[Ink]",
            "#let f(list) = list(1)\n#f(n => [#n])",
            "#[#let text = 1\n#text]\n#set text(red)\nInk",
            "#set text(red)\n#let text = 1\n#text",
        ] {
            assert_eq!(places(HiddenName, text), NONE, "{text}");
        }
    }
}
