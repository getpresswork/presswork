use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use typst::foundations::Value;
use typst::introspection::{Introspector as _, MetadataElem};
use typst::syntax::{LinkedNode, SyntaxKind, ast, parse};

use crate::ide::{Analysis, PagePoint};
use crate::outline::{SourceRange, point_of};
use crate::paths::{quoted, resolve, written};

pub const INDEX_FILE: &str = "index.typ";
pub const INDEX_SOURCE: &str = include_str!("index.typ");
const ENTRY: &str = "index-entry";
const MARK: &str = "index";
const PRINT: &str = "print-index";

#[derive(Debug, Clone, PartialEq)]
pub struct IndexPage {
    pub label: String,
    pub point: PagePoint,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IndexTerm {
    pub path: Vec<String>,
    pub pages: Vec<IndexPage>,
    pub see: Vec<String>,
    pub marks: Vec<SourceRange>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BookIndex {
    pub terms: Vec<IndexTerm>,
    pub is_printed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexMark {
    pub range: Range<usize>,
    pub path: Vec<String>,
    pub names: Vec<Range<usize>>,
}

impl Analysis {
    #[must_use]
    pub fn book_index(&self) -> BookIndex {
        let mut terms: BTreeMap<Vec<(String, String)>, IndexTerm> = BTreeMap::new();
        let mut is_printed = false;
        for prose in self.prose() {
            let root = LinkedNode::new(prose.source.root());
            is_printed |= calls(&root, PRINT).next().is_some();
            for mark in marks_in(&root) {
                if let Some(source) = prose.source_range(mark.range) {
                    term(&mut terms, &mark.path).marks.push(source);
                }
            }
        }
        for (path, see, page) in self.index_entries() {
            let term = term(&mut terms, &path);
            match see {
                Some(see) if !term.see.contains(&see) => term.see.push(see),
                None if term.pages.iter().all(|known| known.label != page.label) => {
                    term.pages.push(page);
                }
                _ => {}
            }
        }
        BookIndex {
            terms: terms.into_values().collect(),
            is_printed,
        }
    }

    fn index_entries(&self) -> Vec<(Vec<String>, Option<String>, IndexPage)> {
        let Some(document) = self.document() else {
            return Vec::new();
        };
        document
            .introspector()
            .query_labelled()
            .iter()
            .filter(|element| {
                element
                    .label()
                    .is_some_and(|label| label.resolve().as_str() == ENTRY)
            })
            .filter_map(|element| {
                let Value::Dict(entry) = &element.to_packed::<MetadataElem>()?.value else {
                    return None;
                };
                let Value::Array(terms) = entry.get("terms").ok()? else {
                    return None;
                };
                let path: Vec<String> = terms.iter().filter_map(text_of).collect();
                let point = point_of(document, element)?;
                let label = self.page_names().name(point.page);
                (!path.is_empty()).then(|| {
                    let see = entry.get("see").ok().and_then(text_of);
                    (path, see, IndexPage { label, point })
                })
            })
            .collect()
    }
}

fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::Str(text) => Some(text.to_string()),
        Value::Content(content) => Some(content.plain_text().to_string()),
        _ => None,
    }
}

fn term<'a>(
    terms: &'a mut BTreeMap<Vec<(String, String)>, IndexTerm>,
    path: &[String],
) -> &'a mut IndexTerm {
    let key = |path: &[String]| -> Vec<(String, String)> {
        path.iter()
            .map(|name| (name.to_lowercase(), name.clone()))
            .collect()
    };
    for length in 1..path.len() {
        let parent = &path[..length];
        terms.entry(key(parent)).or_insert_with(|| IndexTerm {
            path: parent.to_vec(),
            ..IndexTerm::default()
        });
    }
    terms.entry(key(path)).or_insert_with(|| IndexTerm {
        path: path.to_vec(),
        ..IndexTerm::default()
    })
}

/// A function in the file of the index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexFunction {
    Mark,
    Print,
}

impl IndexFunction {
    const fn name(self) -> &'static str {
        match self {
            Self::Mark => MARK,
            Self::Print => PRINT,
        }
    }
}

#[must_use]
pub fn index_marks(text: &str) -> Vec<IndexMark> {
    marks_in(&LinkedNode::new(&parse(text)))
}

#[must_use]
pub fn index_mark(path: &[&str], rest: &str) -> String {
    let names: Vec<String> = path.iter().map(|name| quoted(name)).collect();
    let goes_on = match rest.strip_prefix('.') {
        Some(field) => field.starts_with(|first: char| first.is_alphabetic() || first == '_'),
        None => rest.starts_with(['(', '[']),
    };
    let end = if goes_on { ";" } else { "" };
    format!("#{MARK}({}){end}", names.join(", "))
}

#[must_use]
pub fn renamed_index_terms(text: &str, path: &[String], name: &str) -> Vec<(Range<usize>, String)> {
    let Some(last) = path.len().checked_sub(1) else {
        return Vec::new();
    };
    index_marks(text)
        .into_iter()
        .filter(|mark| mark.path.starts_with(path))
        .map(|mark| (mark.names[last].clone(), quoted(name)))
        .collect()
}

/// The text that a file needs to use `function` from the file of the index, and
/// its place.
#[must_use]
pub fn index_import(
    text: &str,
    file: &Path,
    index: &Path,
    function: IndexFunction,
) -> Option<(usize, String)> {
    let name = function.name();
    let root = parse(text);
    let folder = file.parent().unwrap_or(Path::new(""));
    let import = LinkedNode::new(&root).children().find(|node| {
        node.cast::<ast::ModuleImport<'_>>().is_some_and(|import| {
            matches!(import.source(), ast::Expr::Str(source)
                if resolve(folder, &source.get()).as_deref() == Some(index))
        })
    });
    let Some(import) = import else {
        let path = written("", folder, index);
        return Some((0, format!("#import {}: {name}\n", quoted(&path))));
    };
    let Some(ast::Imports::Items(items)) = import.cast::<ast::ModuleImport<'_>>()?.imports() else {
        return None;
    };
    if items
        .iter()
        .any(|item| item.original_name().as_str() == name)
    {
        return None;
    }
    let items = import
        .children()
        .find(|node| node.kind() == SyntaxKind::ImportItems)?;
    let is_item = |node: &LinkedNode<'_>| {
        let kind = node.kind();
        kind == SyntaxKind::ImportItemPath || kind == SyntaxKind::RenamedImportItem
    };
    let last = items.children().rfind(is_item)?;
    Some((last.range().end, format!(", {name}")))
}

fn calls<'a>(node: &LinkedNode<'a>, name: &'static str) -> impl Iterator<Item = LinkedNode<'a>> {
    let mut pending = vec![node.clone()];
    std::iter::from_fn(move || {
        while let Some(node) = pending.pop() {
            let mut children: Vec<LinkedNode<'a>> = node.children().collect();
            children.reverse();
            pending.extend(children);
            let is_call = node.kind() == SyntaxKind::FuncCall
                && node.children().next().is_some_and(|callee| {
                    callee.kind() == SyntaxKind::Ident && callee.leaf_text() == name
                });
            if is_call {
                return Some(node);
            }
        }
        None
    })
}

fn marks_in(root: &LinkedNode<'_>) -> Vec<IndexMark> {
    calls(root, MARK)
        .filter_map(|call| {
            let arguments = call
                .children()
                .find(|child| child.kind() == SyntaxKind::Args)?;
            let (path, names): (Vec<String>, Vec<Range<usize>>) = arguments
                .children()
                .filter_map(|argument| {
                    let text = argument.cast::<ast::Str<'_>>()?.get().to_string();
                    Some((text, argument.range()))
                })
                .unzip();
            (!path.is_empty()).then(|| IndexMark {
                range: call.range(),
                path,
                names,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use typst::foundations::Datetime;

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;
    use crate::proof::proof_pages;
    use crate::world::World;

    const BOOK: &str = "#import \"index.typ\": index, print-index\n\
        #set page(width: 10cm, height: 10cm, numbering: \"1\")\n\
        Good paper#index(\"paper\") has a grain.#index(\"paper\", \"grain\")\n\
        #pagebreak()\n\
        Ink#index(\"Ink\") and paper#index(\"paper\").\n\
        #index(\"stock\", see: \"paper\")\n\
        #pagebreak()\n\
        More paper.#index(\"paper\")\n\
        #pagebreak()\n\
        #print-index()\n";

    fn analysis(text: &str) -> Analysis {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("main.typ"), text).unwrap();
        std::fs::write(folder.path().join(INDEX_FILE), INDEX_SOURCE).unwrap();
        let world = Mutex::new(World::open(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 20),
            folder.path().to_path_buf(),
            Path::new("main.typ"),
        ));
        let output = analyze(&world, text);
        assert_eq!(output.diagnostics.len(), 0, "{:?}", output.diagnostics);
        output.analysis.unwrap()
    }

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_index_has_each_term_with_its_pages_and_marks() {
        let index = analysis(BOOK).book_index();

        let terms: Vec<(String, Vec<&str>, usize)> = index
            .terms
            .iter()
            .map(|term| {
                (
                    term.path.join(" > "),
                    term.pages.iter().map(|page| page.label.as_str()).collect(),
                    term.marks.len(),
                )
            })
            .collect();
        assert_eq!(
            terms,
            [
                ("Ink".to_owned(), vec!["2"], 1),
                ("paper".to_owned(), vec!["1", "2", "3"], 3),
                ("paper > grain".to_owned(), vec!["1"], 1),
                ("stock".to_owned(), vec![], 1),
            ]
        );
        assert_eq!(index.terms[3].see, ["paper"]);
        assert_eq!(index.terms[1].pages[2].point.page, 2);
        assert!(index.is_printed);
        let Some(SourceRange::Main(range)) = index.terms[0].marks.first() else {
            panic!("the mark is in the main file");
        };
        assert_eq!(&BOOK[range.clone()], "index(\"Ink\")");
    }

    #[test]
    fn the_printed_index_sorts_the_terms_and_joins_the_pages() {
        let analysis = analysis(BOOK);

        let pages = proof_pages(analysis.document().unwrap()).unwrap();

        let words: Vec<&str> = pages[3].text.split_whitespace().collect();
        assert_eq!(
            words.join(" "),
            "Index Ink, 2 paper, 1–3 grain, 1 stock, see paper 4"
        );
        assert!(!pages[0].text.contains("index"));
    }

    #[test]
    fn a_subentry_gets_its_entry_also_without_a_mark() {
        let index =
            analysis("#import \"index.typ\": index, print-index\nText#index(\"press\", \"wood\")")
                .book_index();

        assert_eq!(index.terms.len(), 2);
        assert_eq!(index.terms[0].path, path(&["press"]));
        assert_eq!(index.terms[0].marks, []);
        assert!(!index.is_printed);
    }

    #[test]
    fn a_new_mark_is_safe_before_the_text_after_it() {
        for rest in ["", " and", ".\n", ". Then"] {
            assert_eq!(index_mark(&["paper"], rest), "#index(\"paper\")");
        }
        assert_eq!(index_mark(&["paper"], ".Then"), "#index(\"paper\");");
        assert_eq!(
            index_mark(&["the \"best\" paper", "grain"], "(or not)"),
            "#index(\"the \\\"best\\\" paper\", \"grain\");"
        );
    }

    #[test]
    fn a_new_name_changes_the_term_and_the_entries_below_it() {
        let text = "#index(\"papers\") #index(\"papers\", \"grain\") #index(\"grain\", \"papers\")";

        let mut changed = text.to_owned();
        for (range, words) in renamed_index_terms(text, &path(&["papers"]), "paper")
            .into_iter()
            .rev()
        {
            changed.replace_range(range, &words);
        }

        assert_eq!(
            changed,
            "#index(\"paper\") #index(\"paper\", \"grain\") #index(\"grain\", \"papers\")"
        );
        assert_eq!(renamed_index_terms(text, &[], "paper"), []);
    }

    fn import(text: &str, file: &str, function: IndexFunction) -> Option<(usize, String)> {
        index_import(text, Path::new(file), Path::new("index.typ"), function)
    }

    #[test]
    fn a_file_imports_only_the_function_that_it_uses() {
        assert_eq!(
            import("= Book", "main.typ", IndexFunction::Mark),
            Some((0, "#import \"index.typ\": index\n".to_owned()))
        );
        assert_eq!(
            import("= One", "chapters/one.typ", IndexFunction::Print),
            Some((0, "#import \"../index.typ\": print-index\n".to_owned()))
        );
    }

    #[test]
    fn an_import_of_the_index_gets_the_second_function() {
        for (text, end) in [
            ("= Book\n#import \"index.typ\": index\nText.", 33),
            ("#import \"/index.typ\": (index as i,)", 33),
        ] {
            assert_eq!(import(text, "main.typ", IndexFunction::Mark), None);
            assert_eq!(
                import(text, "main.typ", IndexFunction::Print),
                Some((end, ", print-index".to_owned())),
                "{text}"
            );
        }
        let all = "#import \"/index.typ\": *";
        assert_eq!(import(all, "chapters/one.typ", IndexFunction::Print), None);
    }
}
