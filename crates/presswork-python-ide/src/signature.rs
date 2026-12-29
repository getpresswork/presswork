use std::path::Path;

use ruff_python_ast::token::{Token, TokenKind};
use ruff_python_ast::{AnyNodeRef, Expr, ExprCall, PySourceType};
use ruff_python_parser::parse_unchecked_source;
use ruff_text_size::Ranged;
use ty_python_semantic::types::ide_support::{CallSignatureDetails, call_signature_details};

use crate::Engine;
use crate::docs;
use crate::name::{short_type, shown};

/// The function whose arguments are at the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    /// The position of the parenthesis that starts the arguments.
    pub open: usize,
    /// The start of the argument at the cursor.
    pub argument: usize,
    pub params: Vec<Param>,
    pub current: Option<usize>,
}

/// How a call gives a value to a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    Position,
    PositionOrName,
    Name,
    /// All other values without a name, as `*args`.
    Arguments,
    /// All other values with a name, as `**kwargs`.
    Keywords,
}

impl ParamKind {
    pub(crate) fn can_have_name(self) -> bool {
        matches!(self, Self::PositionOrName | Self::Name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    /// The name with the stars before it.
    pub name: String,
    pub types: Option<String>,
    pub default: Option<String>,
    pub docs: Option<String>,
    pub kind: ParamKind,
    /// Whether a complete argument already gives its value.
    pub is_given: bool,
}

/// The open parenthesis of a call and the argument at the cursor.
struct Open {
    start: usize,
    argument: usize,
    /// The number of arguments before the cursor.
    index: usize,
}

impl Engine {
    #[must_use]
    pub fn signature(&self, file: &Path, offset: usize) -> Option<Signature> {
        let text = self.text(file)?;
        let module = self.module(file)?;
        let (open, call) = opens(&text, offset).into_iter().find_map(|open| {
            let call = module
                .nodes(open.start)
                .into_iter()
                .find_map(|node| match node {
                    AnyNodeRef::ExprCall(call) => {
                        (call.arguments.start().to_usize() == open.start).then_some(call)
                    }
                    _ => None,
                })?;
            Some((open, call))
        })?;
        let found = call_signature_details(&module.model, call);
        let has_place = |details: &&CallSignatureDetails<'_>| open.index < details.parameters.len();
        let details = found.iter().find(has_place).or(found.first())?;
        // The type checker does not know the parameters of this function.
        if details.parameters.is_empty() && details.label.contains(['.', '*']) {
            return None;
        }
        let docs = details
            .definition
            .and_then(|definition| definition.docstring(&self.db))
            .or_else(|| self.docs_of_call(&module.model, call));
        let environment = module.model.program_environment();
        let mut has_keywords = false;
        let mut params: Vec<Param> = Vec::new();
        for (index, param) in details.parameters.iter().enumerate() {
            let is_given = details
                .argument_to_displayed_parameter_mapping
                .iter()
                .enumerate()
                .any(|(argument, place)| argument != open.index && *place == Some(index));
            has_keywords |= details.label.contains(&format!("*, {}", param.label));
            params.push(Param {
                name: stars(param.is_variadic, param.is_keyword_variadic) + bare(&param.name),
                types: short_type(&shown(&param.ty.display(&self.db, &environment))),
                default: param
                    .label
                    .rsplit_once(" = ")
                    .map(|(_, default)| default.to_owned()),
                docs: docs
                    .as_deref()
                    .and_then(|docs| docs::argument(docs, bare(&param.name))),
                kind: match param {
                    _ if param.is_variadic => ParamKind::Arguments,
                    _ if param.is_keyword_variadic => ParamKind::Keywords,
                    _ if param.is_positional_only => ParamKind::Position,
                    _ if has_keywords => ParamKind::Name,
                    _ => ParamKind::PositionOrName,
                },
                is_given,
            });
            has_keywords |= param.is_variadic;
        }
        let current = details
            .argument_to_displayed_parameter_mapping
            .get(open.index)
            .copied()
            .unwrap_or_else(|| next_param(&params));
        Some(Signature {
            name: name_of(call)?,
            open: open.start,
            argument: open.argument,
            params,
            current,
        })
    }
}

/// The parameter for an argument that is not in the text.
fn next_param(params: &[Param]) -> Option<usize> {
    let is_open = |param: &Param| match param.kind {
        ParamKind::Arguments => true,
        ParamKind::Position | ParamKind::PositionOrName => !param.is_given,
        ParamKind::Name | ParamKind::Keywords => false,
    };
    params.iter().position(is_open)
}

fn stars(is_variadic: bool, is_keyword_variadic: bool) -> String {
    let stars = match (is_variadic, is_keyword_variadic) {
        (_, true) => "**",
        (true, false) => "*",
        (false, false) => "",
    };
    stars.to_owned()
}

fn bare(name: &str) -> &str {
    name.trim_start_matches('*')
}

fn name_of(call: &ExprCall) -> Option<String> {
    match &*call.func {
        Expr::Name(name) => Some(name.id.to_string()),
        Expr::Attribute(attribute) => Some(attribute.attr.to_string()),
        _ => None,
    }
}

/// The parentheses of the statement that are open at the offset. The inner one is
/// first.
fn opens(text: &str, offset: usize) -> Vec<Open> {
    let parsed = parse_unchecked_source(text, PySourceType::Python);
    let before = |token: &&Token| token.start().to_usize() < offset;
    let mut brackets: Vec<Open> = Vec::new();
    for token in parsed.tokens().iter().take_while(before) {
        let start = token.start().to_usize();
        let end = token.end().to_usize();
        match token.kind() {
            TokenKind::Newline => brackets.clear(),
            TokenKind::Lpar | TokenKind::Lsqb | TokenKind::Lbrace => brackets.push(Open {
                start,
                argument: end,
                index: 0,
            }),
            TokenKind::Rpar | TokenKind::Rsqb | TokenKind::Rbrace => {
                brackets.pop();
            }
            TokenKind::Comma => {
                if let Some(open) = brackets.last_mut() {
                    open.index += 1;
                    open.argument = end;
                }
            }
            _ => {}
        }
    }
    for open in &mut brackets {
        let words = &text[open.argument..offset];
        open.argument += words.len() - words.trim_start().len();
    }
    brackets.reverse();
    brackets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Book;

    fn signature(text: &str) -> Option<Signature> {
        let open = Book::open(text);
        open.engine.signature(Book::file(), open.offset)
    }

    fn current(text: &str) -> Option<String> {
        let signature = signature(text)?;
        Some(signature.params[signature.current?].name.clone())
    }

    #[test]
    fn a_call_shows_its_parameters() {
        let text = "from sizes import area\narea(|)";

        let found = signature(text).unwrap();

        assert_eq!(found.name, "area");
        assert_eq!(found.open, text.find('(').unwrap());
        assert_eq!(found.argument, text.find('|').unwrap());
        assert_eq!(found.current, Some(0));
        assert_eq!(
            found.params,
            [
                Param {
                    name: "width".to_owned(),
                    types: Some("int".to_owned()),
                    default: None,
                    docs: Some("The size from left to right.".to_owned()),
                    kind: ParamKind::PositionOrName,
                    is_given: false,
                },
                Param {
                    name: "height".to_owned(),
                    types: Some("int".to_owned()),
                    default: Some("2".to_owned()),
                    docs: Some("The size from top to bottom.".to_owned()),
                    kind: ParamKind::PositionOrName,
                    is_given: false,
                },
            ]
        );
    }

    #[test]
    fn the_current_parameter_follows_the_cursor() {
        let call = |call: &str| current(&format!("from sizes import area\n{call}"));

        assert_eq!(call("area(1|, 2)").as_deref(), Some("width"));
        assert_eq!(call("area(1, |").as_deref(), Some("height"));
        assert_eq!(call("area(height=1|)").as_deref(), Some("height"));
        assert_eq!(call("area(height=1, |)").as_deref(), Some("width"));
        assert_eq!(call("area([1, 2|").as_deref(), Some("width"));
        assert_eq!(call("area(1, 2, |"), None);
    }

    #[test]
    fn an_element_of_typst_shows_the_documentation_of_typst() {
        let found = signature("from presswork import typst\n\ntypst.table(|)\n").unwrap();

        let columns = found.params.iter().find(|param| param.name == "columns");
        let docs = columns.unwrap().docs.as_deref().unwrap();
        assert_eq!(
            docs,
            "The column sizes. See the grid documentation for more information on track sizing. The default is ()."
        );
    }

    #[test]
    fn a_method_shows_no_value_for_its_object() {
        let text =
            "from presswork import Layout\n\ndef test(book: Layout) -> None:\n    book.line(|\n";

        let found = signature(text).unwrap();

        assert_eq!(found.name, "line");
        assert_eq!(found.params[0].name, "words");
    }

    #[test]
    fn a_parameter_after_a_star_needs_its_name() {
        let text = "def f(a, *, b=1): ...\nf(1, |)";

        let found = signature(text).unwrap();

        assert_eq!(found.current, None);
        assert_eq!(
            found
                .params
                .iter()
                .map(|param| param.kind)
                .collect::<Vec<_>>(),
            [ParamKind::PositionOrName, ParamKind::Name]
        );
        assert_eq!(
            current("def f(*a: int, **b: int): ...\nf(1, 2|)").as_deref(),
            Some("*a")
        );
    }

    #[test]
    fn a_place_outside_a_call_has_no_hint() {
        for text in [
            "def f(a|): ...",
            "a = (1, |)",
            "print(1)|",
            "print(\n1)\na|",
            "missing(|)",
        ] {
            assert_eq!(signature(text), None, "{text}");
        }
    }
}
