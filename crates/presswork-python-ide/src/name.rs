use std::ops::Range;
use std::path::{Path, PathBuf};

use ruff_db::files::FileRange;
use ruff_db::parsed::parsed_module;
use ruff_python_ast::{
    Alias, AnyNodeRef, ExprAttribute, ExprCall, ExprName, Identifier, Keyword, Parameter,
    StmtClassDef, StmtFunctionDef, StmtImportFrom,
};
use ruff_text_size::{Ranged, TextRange};
use ty_python_core::definition::docstring_from_body;
use ty_python_semantic::types::Type;
use ty_python_semantic::types::ide_support::{
    ResolvedDefinition, definitions_for_attribute, definitions_for_imported_symbol,
    definitions_for_keyword_argument, definitions_for_name,
};
use ty_python_semantic::{Db as _, HasType, ImportAliasResolution, SemanticModel};

use crate::Engine;
use crate::docs;

const LONGEST_TYPE: usize = 72;

/// What a name is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tooltip {
    pub code: Option<String>,
    pub docs: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Definition {
    /// A file of the project and a range in it.
    File(PathBuf, Range<usize>),
    /// Python or an installed package defines this name.
    Outside(String),
}

enum Target<'a> {
    Name(&'a ExprName),
    Attribute(&'a ExprAttribute),
    Argument(&'a Keyword, &'a ExprCall),
    Imported(&'a Alias, &'a StmtImportFrom),
    Module(Option<&'a str>, u32),
    Function(&'a StmtFunctionDef),
    Class(&'a StmtClassDef),
    Parameter(&'a Parameter),
}

impl Engine {
    #[must_use]
    pub fn tooltip(&self, file: &Path, offset: usize) -> Option<Tooltip> {
        let module = self.module(file)?;
        let nodes = module.nodes(offset);
        let (target, name, _) = target(&nodes, offset)?;
        let kind = target.kind(&module.model);
        let environment = module.model.program_environment();
        let code = kind.and_then(|kind| code(&name, &shown(&kind.display(&self.db, &environment))));
        let docs = self
            .definitions(&module.model, &target)
            .into_iter()
            .find_map(|definition| self.docs(&definition));
        (code.is_some() || docs.is_some()).then_some(Tooltip { code, docs })
    }

    #[must_use]
    pub fn definition(&self, file: &Path, offset: usize) -> Option<Definition> {
        let module = self.module(file)?;
        let nodes = module.nodes(offset);
        let (target, name, range) = target(&nodes, offset)?;
        let definitions = self.definitions(&module.model, &target);
        let place = definitions.first()?.focus_range(&self.db);
        if place == FileRange::new(self.file(file)?, range) {
            return None;
        }
        let path = place.file().path(&self.db).as_system_path();
        let inside = path.and_then(|path| path.strip_prefix(&self.root).ok());
        let inside = inside.filter(|path| !path.as_str().starts_with(".venv"));
        Some(inside.map_or(Definition::Outside(name), |path| {
            let range = place.range();
            Definition::File(
                path.as_std_path().to_path_buf(),
                range.start().to_usize()..range.end().to_usize(),
            )
        }))
    }

    pub(crate) fn docs_of_call(
        &self,
        model: &SemanticModel<'_>,
        call: &ExprCall,
    ) -> Option<String> {
        let target = match &*call.func {
            ruff_python_ast::Expr::Name(name) => Target::Name(name),
            ruff_python_ast::Expr::Attribute(attribute) => Target::Attribute(attribute),
            _ => return None,
        };
        let definitions = self.definitions(model, &target).into_iter();
        definitions
            .filter_map(|definition| definition.definition())
            .find_map(|definition| definition.docstring(&self.db))
    }

    fn definitions<'db>(
        &'db self,
        model: &SemanticModel<'db>,
        target: &Target<'_>,
    ) -> Vec<ResolvedDefinition<'db>> {
        let aliases = ImportAliasResolution::ResolveAliases;
        match target {
            Target::Name(name) => {
                definitions_for_name(model, name.id.as_str(), (*name).into(), aliases)
            }
            Target::Attribute(attribute) => definitions_for_attribute(model, attribute),
            Target::Argument(keyword, call) => {
                definitions_for_keyword_argument(model, keyword, call)
            }
            Target::Imported(alias, import) => {
                definitions_for_imported_symbol(model, import, alias.name.as_str(), aliases)
            }
            Target::Module(module, level) => model
                .resolve_module(*module, *level)
                .and_then(|module| module.file(&self.db))
                .map(|file| ResolvedDefinition::Module(self.db.program_file(file)))
                .into_iter()
                .collect(),
            Target::Function(function) => {
                vec![ResolvedDefinition::Definition(
                    ty_python_semantic::HasDefinition::definition(*function, model),
                )]
            }
            Target::Class(class) => {
                vec![ResolvedDefinition::Definition(
                    ty_python_semantic::HasDefinition::definition(*class, model),
                )]
            }
            Target::Parameter(_) => Vec::new(),
        }
    }

    fn docs(&self, definition: &ResolvedDefinition<'_>) -> Option<String> {
        let text = match definition {
            ResolvedDefinition::Definition(definition) => definition.docstring(&self.db)?,
            ResolvedDefinition::Module(module) => {
                let parsed = parsed_module(&self.db, module.python_file(&self.db)).load(&self.db);
                docstring_from_body(&parsed.syntax().body)?
                    .value
                    .to_str()
                    .to_owned()
            }
            ResolvedDefinition::FileWithRange(_) => return None,
        };
        docs::summary(&text)
    }
}

impl Target<'_> {
    fn kind<'db>(&self, model: &SemanticModel<'db>) -> Option<Type<'db>> {
        match self {
            Target::Name(name) => name.inferred_type(model),
            Target::Attribute(attribute) => attribute.inferred_type(model),
            Target::Argument(keyword, _) => keyword.value.inferred_type(model),
            Target::Imported(alias, _) => alias.inferred_type(model),
            Target::Module(module, level) => model.resolve_module_type(*module, *level),
            Target::Function(function) => function.inferred_type(model),
            Target::Class(class) => class.inferred_type(model),
            Target::Parameter(parameter) => parameter.inferred_type(model),
        }
    }
}

/// The name at the offset, its text, and its range.
fn target<'a>(nodes: &[AnyNodeRef<'a>], offset: usize) -> Option<(Target<'a>, String, TextRange)> {
    let is_at =
        |range: TextRange| range.start().to_usize() <= offset && offset < range.end().to_usize();
    let named = |target, name: &Identifier| {
        is_at(name.range()).then(|| (target, name.to_string(), name.range()))
    };
    let call = nodes.iter().rev().find_map(|node| match node {
        AnyNodeRef::ExprCall(call) => Some(*call),
        _ => None,
    });
    let import = nodes.iter().find_map(|node| match node {
        AnyNodeRef::StmtImportFrom(import) => Some(*import),
        _ => None,
    });
    nodes.iter().rev().find_map(|node| match node {
        AnyNodeRef::ExprName(name) if is_at(name.range()) => {
            Some((Target::Name(name), name.id.to_string(), name.range()))
        }
        AnyNodeRef::ExprAttribute(attribute) => {
            named(Target::Attribute(attribute), &attribute.attr)
        }
        AnyNodeRef::Keyword(keyword) => {
            named(Target::Argument(keyword, call?), keyword.arg.as_ref()?)
        }
        AnyNodeRef::Alias(alias) => match import {
            Some(import) => named(Target::Imported(alias, import), &alias.name),
            None => named(Target::Module(Some(alias.name.as_str()), 0), &alias.name),
        },
        AnyNodeRef::StmtImportFrom(import) => {
            let module = import.module.as_ref()?;
            named(Target::Module(Some(module.as_str()), import.level), module)
        }
        AnyNodeRef::StmtFunctionDef(function) => named(Target::Function(function), &function.name),
        AnyNodeRef::StmtClassDef(class) => named(Target::Class(class), &class.name),
        AnyNodeRef::Parameter(parameter) => named(Target::Parameter(parameter), &parameter.name),
        _ => None,
    })
}

/// The name and its type in the words of Python.
fn code(name: &str, kind: &str) -> Option<String> {
    if let Some(class) = quoted(kind, "<class '") {
        return Some(format!("class {class}"));
    }
    if let Some(module) = quoted(kind, "<module '") {
        return Some(format!("module {module}"));
    }
    if let Some(parameters) = parameters(kind) {
        return Some(format!("def {name}{parameters}"));
    }
    (kind != "Unknown").then(|| format!("{name}: {kind}"))
}

/// The text of a type. ty counts the parts that a long type leaves out, and an ellipsis
/// is sufficient for the reader.
pub(crate) fn shown(kind: &impl std::fmt::Display) -> String {
    let text = kind.to_string();
    let mut parts = text.split("... omitted ");
    let mut shown = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = part.find([']', ')', ',']).unwrap_or(part.len());
        shown.push('…');
        shown.push_str(&part[end..]);
    }
    shown
}

/// The type for a narrow place.
pub(crate) fn short_type(kind: &str) -> Option<String> {
    if kind == "Unknown" {
        return None;
    }
    let text = if quoted(kind, "<class '").is_some() {
        "class"
    } else if quoted(kind, "<module '").is_some() {
        "module"
    } else {
        parameters(kind).unwrap_or(kind)
    };
    if text.chars().count() <= LONGEST_TYPE {
        return Some(text.to_owned());
    }
    let start: String = text.chars().take(LONGEST_TYPE - 1).collect();
    Some(format!("{start}…"))
}

fn quoted<'a>(kind: &'a str, start: &str) -> Option<&'a str> {
    kind.strip_prefix(start)?.strip_suffix("'>")
}

/// The part of a function type from its first parenthesis.
fn parameters(kind: &str) -> Option<&str> {
    let is_function = kind.starts_with("def ") || kind.starts_with("bound method ");
    is_function.then(|| kind.find('(').map(|start| &kind[start..]))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Book;

    /// The type and the summary. An empty text is for one that is not there.
    fn tooltip(text: &str) -> [String; 2] {
        let open = Book::open(text);
        let found = open.engine.tooltip(Book::file(), open.offset);
        let (code, docs) = found.map_or((None, None), |tooltip| (tooltip.code, tooltip.docs));
        [code.unwrap_or_default(), docs.unwrap_or_default()]
    }

    fn definition(text: &str) -> Option<Definition> {
        let open = Book::open(text);
        open.engine.definition(Book::file(), open.offset)
    }

    #[test]
    fn a_function_shows_its_parameters_and_its_summary() {
        let expected = [
            "def area(width: int, height: int = 2) -> int",
            "Give the area.",
        ];

        assert_eq!(tooltip("from sizes import area\na|rea(1)"), expected);
        assert_eq!(tooltip("import sizes\nsizes.ar|ea(1)"), expected);
        assert_eq!(tooltip("from sizes import a|rea"), expected);
    }

    #[test]
    fn a_value_shows_its_type() {
        assert_eq!(tooltip("a = [1]\nprint(|a)"), ["a: list[int]", ""]);
        assert_eq!(tooltip("def f(si|ze: int): ..."), ["size: int", ""]);
        assert_eq!(
            tooltip("import si|zes"),
            ["module sizes", "The sizes of the book."]
        );
        assert_eq!(
            tooltip("class Pa|per:\n    \"\"\"A paper.\"\"\""),
            ["class Paper", "A paper."]
        );
    }

    #[test]
    fn a_place_without_a_name_shows_nothing() {
        for text in ["a = |1", "# |a", "a = \"|b\"", "missing|"] {
            assert_eq!(tooltip(text), ["", ""], "{text}");
        }
    }

    #[test]
    fn a_definition_is_in_its_file() {
        let text =
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/testing.rs"));
        assert!(text.unwrap().contains("def area("));

        let found = definition("from sizes import area\nar|ea(1)").unwrap();
        let Definition::File(file, range) = found else {
            panic!("The definition is in a file of the project");
        };
        assert_eq!(file, Path::new("sizes.py"));
        assert_eq!(range.len(), "area".len());

        assert_eq!(
            definition("size = 1\nprint(si|ze)"),
            Some(Definition::File(Book::file().to_path_buf(), 0..4))
        );
        assert_eq!(
            definition("import si|zes"),
            Some(Definition::File(PathBuf::from("sizes.py"), 0..0))
        );
    }

    #[test]
    fn a_definition_of_python_is_outside() {
        assert_eq!(
            definition("pri|nt(1)"),
            Some(Definition::Outside("print".to_owned()))
        );
        assert_eq!(
            definition("from presswork import La|yout"),
            Some(Definition::Outside("Layout".to_owned()))
        );
    }

    #[test]
    fn a_definition_does_not_lead_to_itself() {
        assert_eq!(definition("def pa|per(): ..."), None);
        assert_eq!(definition("pa|per = 1"), None);
    }

    #[test]
    fn a_type_does_not_count_the_parts_that_it_leaves_out() {
        let kind = "list[int | str | ... omitted 5 union elements] | None";

        assert_eq!(shown(&kind), "list[int | str | …] | None");
        assert_eq!(shown(&"int | str"), "int | str");
    }

    #[test]
    fn a_long_type_has_a_short_form() {
        let kind = "a".repeat(200);

        assert_eq!(short_type(&kind).unwrap().chars().count(), LONGEST_TYPE);
        assert_eq!(short_type("Unknown"), None);
    }
}
