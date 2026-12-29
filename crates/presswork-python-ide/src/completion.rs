use std::path::Path;

use ruff_python_ast::AnyNodeRef;
use ruff_python_ast::token::TokenKind;
use ruff_text_size::Ranged;
use ty_module_resolver::ModuleName;

use crate::Engine;
use crate::cursor::{Module, Word};
use crate::name::{short_type, shown};

const KEYWORDS: [&str; 36] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "case", "class",
    "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if",
    "import", "in", "is", "lambda", "match", "nonlocal", "not", "or", "pass", "raise", "return",
    "try", "while", "with",
];
/// The type checker knows the names of a place only at a name.
const PLACEHOLDER: &str = "_";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    /// The start of the word that a completion replaces.
    pub from: usize,
    pub items: Vec<Completion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub label: String,
    /// The type of the name.
    pub detail: Option<String>,
    pub text: String,
}

/// The order of the names in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Argument,
    Name,
    Builtin,
    Keyword,
}

type Found = Vec<(Group, Completion)>;

impl Engine {
    /// The names that can be at the offset. Without `is_explicit`, there are names only
    /// after the first letter or after a period.
    pub fn completions(
        &mut self,
        file: &Path,
        offset: usize,
        is_explicit: bool,
    ) -> Option<Completions> {
        let text = self.text(file)?;
        let word = Word::at(&text, offset)?;
        let previous = word.previous();
        let starts_name = matches!(
            previous,
            Some(TokenKind::Def | TokenKind::Class | TokenKind::As)
        );
        let is_member = previous == Some(TokenKind::Dot);
        let is_quiet = !is_explicit
            && ((word.typed.is_empty() && !is_member) || previous == Some(TokenKind::For));
        if starts_name || is_quiet {
            return None;
        }
        let found = match word.before.first() {
            Some((TokenKind::Import, _)) => self.modules(file, &text, &word)?,
            Some((TokenKind::From, start)) => {
                if word
                    .before
                    .iter()
                    .any(|(kind, _)| *kind == TokenKind::Import)
                {
                    self.imported_names(file, *start)?
                } else {
                    self.modules(file, &text, &word)?
                }
            }
            _ if is_member => self.members(file, offset)?,
            _ if word.typed.is_empty() || word.is_keyword => {
                let path = self.path(file)?;
                let mut with_name = text.clone();
                with_name.insert_str(offset, PLACEHOLDER);
                self.set_text(&path, Some(&with_name));
                let found = self.names(file, &word, offset + PLACEHOLDER.len());
                self.set_text(&path, Some(&text));
                found?
            }
            _ => self.names(file, &word, offset)?,
        };
        let items = sorted(found, word.typed);
        let is_complete = items.iter().any(|item| item.text == word.typed);
        (!items.is_empty() && (is_explicit || !is_complete)).then_some(Completions {
            from: word.start,
            items,
        })
    }

    fn members(&self, file: &Path, offset: usize) -> Option<Found> {
        let module = self.module(file)?;
        let nodes = module.nodes(offset);
        let attribute = nodes.iter().rev().find_map(|node| match node {
            AnyNodeRef::ExprAttribute(attribute) => Some(*attribute),
            _ => None,
        })?;
        let members = module.model.attribute_completions(attribute);
        Some(self.items(&module, members))
    }

    /// The modules after `import`, or after `from`.
    fn modules(&self, file: &Path, text: &str, word: &Word<'_>) -> Option<Found> {
        let module = self.module(file)?;
        let is_dot = |kind: TokenKind| matches!(kind, TokenKind::Dot | TokenKind::Identifier);
        let first = word
            .before
            .iter()
            .rev()
            .take_while(|(kind, _)| is_dot(*kind));
        let found = match first.last() {
            Some((_, start)) => {
                let name = text[*start..word.start].trim_end_matches('.');
                ModuleName::new(name).map_or_else(Vec::new, |name| {
                    module.model.import_submodule_completions_for_name(&name)
                })
            }
            None => module.model.import_completions(),
        };
        Some(self.items(&module, found))
    }

    fn imported_names(&self, file: &Path, start: usize) -> Option<Found> {
        let module = self.module(file)?;
        let nodes = module.nodes(start);
        let import = nodes.iter().find_map(|node| match node {
            AnyNodeRef::StmtImportFrom(import) if import.start().to_usize() == start => {
                Some(*import)
            }
            _ => None,
        })?;
        Some(self.items(&module, module.model.from_import_completions(import)))
    }

    fn names(&self, file: &Path, word: &Word<'_>, offset: usize) -> Option<Found> {
        let module = self.module(file)?;
        let nodes = module.nodes(offset);
        // A parameter has a new name.
        if let Some(AnyNodeRef::Parameter(parameter)) = nodes.last()
            && parameter.name.start().to_usize() == word.start
        {
            return None;
        }
        let node = nodes
            .iter()
            .rev()
            .find(|node| matches!(node, AnyNodeRef::ExprName(_)))?;
        let mut found = self.items(&module, module.model.scoped_completions(*node));
        if matches!(word.previous(), Some(TokenKind::Lpar | TokenKind::Comma))
            && let Some(signature) = self.signature(file, offset)
        {
            let arguments = signature
                .params
                .into_iter()
                .filter(|param| param.kind.can_have_name() && !param.is_given);
            found.extend(arguments.map(|param| {
                let name = format!("{}=", param.name);
                let item = Completion {
                    label: name.clone(),
                    detail: param.types,
                    text: name,
                };
                (Group::Argument, item)
            }));
        }
        if !word.typed.is_empty() {
            found.extend(KEYWORDS.iter().map(|name| {
                let item = Completion {
                    label: (*name).to_owned(),
                    detail: None,
                    text: (*name).to_owned(),
                };
                (Group::Keyword, item)
            }));
        }
        Some(found)
    }

    fn items(&self, module: &Module<'_>, names: Vec<ty_python_semantic::Completion<'_>>) -> Found {
        let environment = module.model.program_environment();
        names
            .into_iter()
            .filter(|name| !name.is_type_check_only && name.name != PLACEHOLDER)
            .map(|name| {
                let group = if name.builtin {
                    Group::Builtin
                } else {
                    Group::Name
                };
                let kind = name
                    .ty
                    .map(|kind| shown(&kind.display(&self.db, &environment)));
                let item = Completion {
                    label: name.name.to_string(),
                    detail: kind.and_then(|kind| short_type(&kind)),
                    text: name.name.to_string(),
                };
                (group, item)
            })
            .collect()
    }
}

/// The names that start with the word. A name for internal use is in the list only
/// after its first `_`.
fn sorted(mut found: Found, typed: &str) -> Vec<Completion> {
    let start = typed.to_lowercase();
    found.retain(|(_, item)| {
        item.label.to_lowercase().starts_with(&start)
            && (typed.starts_with('_') || !item.label.starts_with('_'))
    });
    found.sort_by_cached_key(|(group, item)| (*group, item.label.to_lowercase()));
    let mut items: Vec<Completion> = Vec::new();
    for (_, item) in found {
        if !items.iter().any(|other| other.label == item.label) {
            items.push(item);
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Book;

    fn found(text: &str, is_explicit: bool) -> Option<Completions> {
        let mut open = Book::open(text);
        open.engine
            .completions(Book::file(), open.offset, is_explicit)
    }

    fn labels(text: &str) -> Vec<String> {
        let found = found(text, false).map_or_else(Vec::new, |found| found.items);
        found.into_iter().map(|item| item.label).collect()
    }

    fn detail(text: &str, label: &str) -> Option<String> {
        let items = found(text, true).unwrap().items;
        items.into_iter().find(|item| item.label == label)?.detail
    }

    #[test]
    fn a_period_shows_the_parts_of_a_value() {
        let text =
            "from presswork import Layout\n\ndef test(book: Layout) -> None:\n    book.par|\n";

        assert_eq!(labels(text), ["paragraph", "paragraphs"]);
        assert_eq!(
            detail(&text.replace("par|", "|"), "line").as_deref(),
            Some("(words: str, part: str | None = None) -> Line")
        );
    }

    #[test]
    fn the_elements_of_typst_show_their_names_and_their_parameters() {
        assert_eq!(
            labels("from presswork import typst\n\ntypst.tabl|\n"),
            ["table"]
        );
        let names = labels("from presswork import typst\n\ntypst.table(\"Ink\", col|)\n");
        assert!(names.contains(&"columns=".to_owned()), "{names:?}");
    }

    #[test]
    fn a_period_at_the_end_of_a_line_shows_parts() {
        let text = "import sizes\nsizes.|\nb = 1\n";

        assert_eq!(labels(text), ["area", "WIDTH"]);
    }

    #[test]
    fn the_names_of_a_function_are_only_in_the_function() {
        let text = "def test() -> None:\n    paper = 1\n    pap|\n";
        assert_eq!(labels(text), ["paper"]);

        let text = "def test() -> None:\n    paper = 1\n\npap|\n";
        assert_eq!(labels(text), <[&str; 0]>::default());
    }

    #[test]
    fn a_name_is_before_the_names_of_python() {
        assert_eq!(labels("pristine = 1\npri|")[..2], ["pristine", "print"]);
        assert_eq!(labels("ret|"), ["return"]);
    }

    #[test]
    fn a_word_that_is_also_a_keyword_shows_longer_names() {
        assert_eq!(labels("island = 1\nis|"), [""; 0]);
        let items = found("island = 1\nis|", true).unwrap().items;

        assert_eq!(items[0].label, "island");
    }

    #[test]
    fn a_call_shows_the_names_of_its_arguments() {
        let text = "from sizes import area\narea(1, he|)";

        assert_eq!(labels(text)[0], "height=");
        let text = "from sizes import area\narea(width=1, wi|)";
        assert!(!labels(text).contains(&"width=".to_owned()));
    }

    #[test]
    fn an_import_shows_modules_and_their_names() {
        assert_eq!(labels("import siz|"), ["sizes"]);
        assert_eq!(labels("from siz| import area"), ["sizes"]);
        assert_eq!(labels("from sizes import a|"), ["area"]);
        assert_eq!(labels("import os.pa|"), ["path"]);
        assert_eq!(found("from sizes import |", true).unwrap().items.len(), 2);
    }

    #[test]
    fn text_and_new_names_show_no_list() {
        for text in [
            "a = \"pri|nt\"",
            "# pri|",
            "a = 12|",
            "def pri|",
            "class pri|",
            "def f(pri|): ...",
            "import sizes as pri|",
            "for pri|",
            "pri |",
            "print|",
        ] {
            assert_eq!(found(text, false), None, "{text}");
        }
    }

    #[test]
    fn the_shortcut_shows_all_names_and_keeps_the_text() {
        let text = "def test() -> None:\n    paper = 1\n    |\n";
        let mut open = Book::open(text);

        let found = open
            .engine
            .completions(Book::file(), open.offset, true)
            .unwrap();

        assert_eq!(found.from, open.offset);
        assert_eq!(found.items[0].label, "paper");
        assert_eq!(open.engine.text(Book::file()), Some(text.replace('|', "")));
    }

    #[test]
    fn a_name_for_internal_use_needs_its_first_sign() {
        let text = "_paper = 1\npap|";
        assert_eq!(labels(text), <[&str; 0]>::default());
        assert_eq!(labels("_paper = 1\n_pap|"), ["_paper"]);
    }
}
