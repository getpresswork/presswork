use std::path::Path;

use typst::World as _;
use typst::foundations::{Func, NativeParamInfo, Repr as _, Value};
use typst::syntax::ast::{self, AstNode as _};
use typst::syntax::{LinkedNode, Side, Span, SyntaxKind, SyntaxMode};
use typst_ide::{NamedItem, named_items};

use crate::docs::{cast_text, clean_docs, summary};
use crate::ide::Analysis;
use crate::world::World;

const LONGEST_DEFAULT: usize = 24;

/// The function whose arguments are at the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    /// The position of the parenthesis that starts the arguments.
    pub open: usize,
    /// The start of the argument at the cursor.
    pub argument: usize,
    pub params: Vec<SignatureParam>,
    pub current: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignatureParam {
    pub name: String,
    pub positional: bool,
    pub variadic: bool,
    pub types: Option<String>,
    pub default: Option<String>,
    pub docs: Option<String>,
    settable: bool,
}

struct Call<'a> {
    callee: LinkedNode<'a>,
    args: LinkedNode<'a>,
    is_set: bool,
}

enum Callee<'a> {
    Value(Value),
    /// A function of the same file, which has no value before a compilation.
    Closure(LinkedNode<'a>),
}

impl Analysis {
    /// This reads only the text and the library. A compilation takes too long for
    /// each key in a long book.
    #[must_use]
    pub fn signature(&self, file: Option<&Path>, text: &str, offset: usize) -> Option<Signature> {
        let (world, source) = self.source_with(file, text)?;
        let root = LinkedNode::new(source.root());
        let call = call_at(&root, source.text(), offset)?;
        let mut params = match find(&world, &call.callee)? {
            Callee::Value(Value::Func(func)) => params_of(&world, &func)?,
            Callee::Value(Value::Type(kind)) => params_of(&world, &kind.constructor().ok()?)?,
            Callee::Value(_) => return None,
            Callee::Closure(closure) => closure_params(&closure, source.text())?,
        };
        params.retain(|param| param.settable || !call.is_set);
        if params.is_empty() {
            return None;
        }
        let (current, argument) = read_arguments(&call.args, offset, &params);
        Some(Signature {
            name: call.callee.get().full_text().to_string(),
            open: call.args.range().start,
            argument,
            params,
            current,
        })
    }
}

/// The spaces after a call that has no last parenthesis are not a part of it in
/// the syntax tree.
fn call_at<'a>(root: &LinkedNode<'a>, text: &str, offset: usize) -> Option<Call<'a>> {
    let written = text.get(..offset)?.trim_end().len();
    let mut args = root.leaf_at(written, Side::Before)?;
    loop {
        match args.kind() {
            SyntaxKind::Args | SyntaxKind::MathArgs
                if holds(&args, SyntaxKind::RightParen, offset) =>
            {
                break;
            }
            // The text in an argument can be long. It is not about the call.
            SyntaxKind::ContentBlock if holds(&args, SyntaxKind::RightBracket, offset) => {
                return None;
            }
            SyntaxKind::CodeBlock if holds(&args, SyntaxKind::RightBrace, offset) => return None,
            _ => {}
        }
        args = args.parent()?.clone();
    }
    let parent = args.parent()?;
    let (callee, is_set) = match parent.cast::<ast::Expr<'_>>()? {
        ast::Expr::FuncCall(call) => (call.callee().span(), false),
        ast::Expr::MathCall(call) => (call.callee().to_untyped().span(), false),
        ast::Expr::SetRule(set) => (set.target().span(), true),
        _ => return None,
    };
    Some(Call {
        callee: parent.find(callee)?,
        args,
        is_set,
    })
}

/// The cursor is after the first sign of the node and before the sign that
/// closes it. The text of a call can go on after its parenthesis.
fn holds(node: &LinkedNode<'_>, close: SyntaxKind, offset: usize) -> bool {
    node.range().start < offset
        && node
            .children()
            .next()
            .is_some_and(|first| first.kind() != SyntaxKind::ContentBlock)
        && node
            .children()
            .find(|child| child.kind() == close)
            .is_none_or(|close| offset <= close.range().start)
}

fn find<'a>(world: &World, callee: &LinkedNode<'a>) -> Option<Callee<'a>> {
    let name = match callee.cast::<ast::Expr<'_>>()? {
        ast::Expr::Ident(name) => name.get(),
        ast::Expr::MathIdent(name) => name.get(),
        ast::Expr::FieldAccess(access) => {
            let target = callee.find(access.target().span())?;
            return field(world, &target, access.field().as_str());
        }
        ast::Expr::MathFieldAccess(access) => {
            let target = callee.find(access.target().to_untyped().span())?;
            return field(world, &target, access.field().as_str());
        }
        _ => return None,
    };
    let local = named_items(world, callee.clone(), |item| match item {
        NamedItem::Fn(ident) => (ident.get() == name).then(|| Some(Local::Closure(ident.span()))),
        NamedItem::Var(ident) => (ident.get() == name).then_some(None),
        NamedItem::Module(found, _, module) => (found == name).then(|| {
            module
                .cloned()
                .map(|module| Local::Value(Value::Module(module)))
        }),
        NamedItem::Import(found, _, value) => {
            (found == name).then(|| value.cloned().map(Local::Value))
        }
    });
    match local {
        Some(Some(Local::Value(value))) => Some(Callee::Value(value)),
        Some(Some(Local::Closure(span))) => {
            let mut root = callee.clone();
            while let Some(parent) = root.parent() {
                root = parent.clone();
            }
            Some(Callee::Closure(root.find(span)?.parent()?.clone()))
        }
        Some(None) => None,
        None => {
            let library = world.library();
            let scope = if callee.mode_after() == Some(SyntaxMode::Math) {
                library.math.scope()
            } else {
                library.global.scope()
            };
            Some(Callee::Value(scope.get(name)?.read().clone()))
        }
    }
}

enum Local {
    Value(Value),
    Closure(Span),
}

fn field<'a>(world: &World, target: &LinkedNode<'a>, name: &str) -> Option<Callee<'a>> {
    let Callee::Value(value) = find(world, target)? else {
        return None;
    };
    Some(Callee::Value(value.scope()?.get(name)?.read().clone()))
}

pub(crate) fn params_of(world: &World, func: &Func) -> Option<Vec<SignatureParam>> {
    let native: Vec<SignatureParam> = func
        .params()
        .filter_map(|param| param.to_native().map(native))
        .collect();
    if !native.is_empty() {
        return Some(native);
    }
    let source = world.source(func.span().id()?).ok()?;
    let params = LinkedNode::new(source.root()).find(func.span())?;
    closure_params(params.parent()?, source.text())
}

fn native(param: &'static NativeParamInfo) -> SignatureParam {
    SignatureParam {
        name: param.name.to_owned(),
        positional: param.positional,
        variadic: param.variadic,
        types: Some(cast_text(&param.input)).filter(|types| !types.is_empty()),
        default: param
            .default
            .map(|default| short(&default().repr()))
            .filter(|_| !param.positional),
        docs: Some(summary(&clean_docs(param.docs))).filter(|docs| !docs.is_empty()),
        settable: param.settable,
    }
}

fn closure_params(closure: &LinkedNode<'_>, text: &str) -> Option<Vec<SignatureParam>> {
    let params = closure.cast::<ast::Closure<'_>>()?.params();
    let comment = comment_before(text, closure.parent()?.range().start);
    Some(
        params
            .children()
            .map(|param| {
                let param = match param {
                    ast::Param::Pos(pattern) => SignatureParam {
                        name: pattern.to_untyped().full_text().to_string(),
                        positional: true,
                        ..SignatureParam::default()
                    },
                    ast::Param::Named(named) => SignatureParam {
                        name: named.name().get().to_string(),
                        default: Some(short(&named.expr().to_untyped().full_text())),
                        ..SignatureParam::default()
                    },
                    ast::Param::Spread(spread) => SignatureParam {
                        name: spread
                            .sink_ident()
                            .map_or_else(String::new, |name| name.get().to_string()),
                        positional: true,
                        variadic: true,
                        ..SignatureParam::default()
                    },
                };
                match about(&comment, &param.name) {
                    Some((types, docs)) => SignatureParam {
                        types,
                        docs,
                        ..param
                    },
                    None => param,
                }
            })
            .collect(),
    )
}

/// The lines of the comment directly above a definition.
fn comment_before(text: &str, start: usize) -> Vec<&str> {
    let above = text
        .get(..start)
        .and_then(|before| before.rfind('\n'))
        .map_or("", |end| &text[..end]);
    let mut lines: Vec<&str> = above
        .lines()
        .rev()
        .map_while(|line| line.trim_start().strip_prefix("//"))
        .map(|line| line.trim_start_matches('/').trim())
        .collect();
    lines.reverse();
    lines
}

/// Packages describe a parameter as `- body (content): The text.`
fn about(comment: &[&str], name: &str) -> Option<(Option<String>, Option<String>)> {
    comment.iter().find_map(|line| {
        let (head, docs) = line.strip_prefix("- ")?.split_once(':')?;
        let (found, types) = match head.split_once('(') {
            Some((found, types)) => (
                found,
                Some(types.trim_end_matches(')').replace(", ", " | ")),
            ),
            None => (head, None),
        };
        let docs = docs.trim();
        (found.trim().trim_start_matches('.') == name)
            .then(|| (types, (!docs.is_empty()).then(|| docs.to_owned())))
    })
}

fn short(value: &str) -> String {
    let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if value.chars().count() <= LONGEST_DEFAULT {
        return value;
    }
    let mut start: String = value.chars().take(LONGEST_DEFAULT - 1).collect();
    start.push('…');
    start
}

/// The parameter of the argument at the cursor, and the start of this argument.
/// An argument goes from one comma to the next.
fn read_arguments(
    args: &LinkedNode<'_>,
    offset: usize,
    params: &[SignatureParam],
) -> (Option<usize>, usize) {
    let mut start = args.range().start + 1;
    let mut positional = 0;
    let mut written = None;
    let mut given = Vec::new();
    let mut at_cursor = None;
    for child in args.children() {
        if child.kind() == SyntaxKind::Comma {
            if child.range().end <= offset {
                start = child.range().end;
                if let Some((slot, _)) = written.take() {
                    given.extend(slot);
                }
            } else if at_cursor.is_none() {
                at_cursor = Some((positional, written.take()));
            }
            continue;
        }
        let slot = match child.cast::<ast::Arg<'_>>() {
            Some(ast::Arg::Named(named)) => params
                .iter()
                .position(|param| param.name == named.name().as_str()),
            Some(ast::Arg::Spread(_)) => None,
            Some(ast::Arg::Pos(_)) if !child.kind().is_trivia() => {
                positional += 1;
                slot(params, positional - 1)
            }
            _ => continue,
        };
        if at_cursor.is_some() {
            given.extend(slot);
        } else {
            written = Some((slot, child.full_text()));
        }
    }
    let (before, argument) = at_cursor.unwrap_or((positional, written));
    let current = match argument {
        Some((Some(slot), _)) => Some(slot),
        Some((None, words)) => (0..params.len()).find(|index| {
            let param = &params[*index];
            !param.positional && !given.contains(index) && param.name.starts_with(words.as_str())
        }),
        None => slot(params, before),
    };
    let spaces = args
        .full_text()
        .get(start - args.range().start..)
        .map_or(0, |rest| rest.len() - rest.trim_start().len());
    (current, (start + spaces).min(offset))
}

fn slot(params: &[SignatureParam], number: usize) -> Option<usize> {
    let mut positional = params
        .iter()
        .enumerate()
        .filter(|(_, param)| param.positional);
    let mut left = number;
    positional
        .find(|(_, param)| {
            let found = left == 0 || param.variadic;
            left = left.saturating_sub(1);
            found
        })
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;

    /// The bar is the cursor.
    fn at_bar(text: &str) -> Option<Signature> {
        let offset = text.find('|').unwrap();
        let text = text.replace('|', "");
        let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), None));
        let analysis = analyze(&world, "").analysis.unwrap();
        analysis.signature(None, &text, offset)
    }

    fn current(text: &str) -> Option<String> {
        let signature = at_bar(text)?;
        let current = signature.current?;
        Some(signature.params[current].name.clone())
    }

    #[test]
    fn a_call_shows_the_function_and_the_first_parameter() {
        let signature = at_bar("Text. #figure(|)").unwrap();

        assert_eq!(signature.name, "figure");
        assert_eq!(signature.open, 13);
        assert_eq!(signature.argument, 14);
        assert_eq!(signature.current, Some(0));
        let body = &signature.params[0];
        assert_eq!((body.name.as_str(), body.positional), ("body", true));
        assert_eq!(body.types.as_deref(), Some("content"));
        let caption = signature
            .params
            .iter()
            .find(|param| param.name == "caption")
            .unwrap();
        assert_eq!(caption.default.as_deref(), Some("none"));
        assert_eq!(caption.docs.as_deref(), Some("The figure's caption."));
    }

    #[test]
    fn a_call_without_its_last_parenthesis_has_a_signature() {
        assert_eq!(current("#figure(|").as_deref(), Some("body"));
        assert_eq!(current("#rect(width: |").as_deref(), Some("width"));
    }

    #[test]
    fn the_current_parameter_is_the_argument_at_the_cursor() {
        for (text, name) in [
            ("#align(center, |)", "body"),
            ("#align(cen|ter)", "alignment"),
            ("#figure([A], caption: [|B])", ""),
            ("#figure([A], caption: |)", "caption"),
            ("#figure([A], cap|)", "caption"),
            ("#figure([A], caption: [B], sco|)", "scope"),
            ("#table(columns: (1fr, |), [A])", "columns"),
            ("#calc.max(1, 2, 3|)", "values"),
            ("$ frac(1, |2) $", "denom"),
        ] {
            assert_eq!(current(text).unwrap_or_default(), name, "{text}");
        }
    }

    #[test]
    fn a_nested_call_shows_the_inner_function_while_the_cursor_is_in_it() {
        let name = |text| at_bar(text).map(|signature| signature.name);

        assert_eq!(name("#figure(image(|))").as_deref(), Some("image"));
        assert_eq!(
            name("#figure(image(\"a.png\")|)").as_deref(),
            Some("figure")
        );
        assert_eq!(name("#table.cell(|)").as_deref(), Some("table.cell"));
    }

    #[test]
    fn text_outside_the_parentheses_has_no_signature() {
        for text in [
            "Text (|) text",
            "#figure|(1)",
            "#figure([A])|",
            "#align(center)[Text |]",
            "#align(center, [Text |])",
            "#let x = (1, |)",
            "#nothing(|)",
            "#pagebreak|()",
        ] {
            assert_eq!(at_bar(text), None, "{text}");
        }
    }

    #[test]
    fn a_set_rule_shows_only_the_parameters_that_it_can_set() {
        let signature = at_bar("#set figure(|)").unwrap();

        assert!(signature.params.iter().all(|param| param.name != "body"));
        assert_eq!(signature.current, None);
        assert_eq!(current("#set text(size: |)").as_deref(), Some("size"));
    }

    #[test]
    fn a_function_of_the_document_shows_its_own_parameters() {
        let text = "/// A note.\n///\n/// - body (content, str): The words.\n/// - tone: The color.\n\
                    #let note(body, tone: rgb(\"#aabbccddee\").lighten(20%), ..rest) = body\n\
                    #note([A], |)";
        let signature = at_bar(text).unwrap();

        let names: Vec<&str> = signature
            .params
            .iter()
            .map(|param| param.name.as_str())
            .collect();
        assert_eq!(names, ["body", "tone", "rest"]);
        assert_eq!(signature.current, Some(2));
        assert_eq!(signature.params[0].types.as_deref(), Some("content | str"));
        assert_eq!(signature.params[1].docs.as_deref(), Some("The color."));
        assert_eq!(
            signature.params[1].default.as_deref(),
            Some("rgb(\"#aabbccddee\").ligh…")
        );
    }

    #[test]
    fn a_name_of_the_document_hides_the_function_of_the_library() {
        assert_eq!(at_bar("#let figure = 1\n#figure(|)"), None);
    }

    #[test]
    fn a_function_from_a_different_file_shows_its_parameters() {
        let folder = tempfile::tempdir().unwrap();
        let main = "#import \"notes.typ\": note\n#import \"notes.typ\"\n#note()#notes.note()";
        std::fs::write(folder.path().join("main.typ"), main).unwrap();
        std::fs::write(
            folder.path().join("notes.typ"),
            "// - body: The words.\n#let note(body, size: 1em) = body\n",
        )
        .unwrap();
        let world = Mutex::new(World::open(
            Arc::new(Fonts::embedded()),
            None,
            folder.path().to_path_buf(),
            Path::new("main.typ"),
        ));
        let analysis = analyze(&world, "").analysis.unwrap();

        for call in ["#note(", "notes.note("] {
            let offset = main.find(call).unwrap() + call.len();
            let signature = analysis.signature(None, main, offset).unwrap();
            assert_eq!(signature.params.len(), 2, "{call}");
            assert_eq!(signature.params[0].docs.as_deref(), Some("The words."));
            assert_eq!(signature.params[1].default.as_deref(), Some("1em"));
        }
    }
    #[test]
    fn the_text_about_a_parameter_has_no_reference_marks() {
        let signature = at_bar("#table(|)").unwrap();

        for param in &signature.params {
            let docs = param.docs.as_deref().unwrap_or_default();
            assert!(!docs.contains('@'), "{}: {docs}", param.name);
        }
    }
}
