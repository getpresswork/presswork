mod edges;
mod layout;
mod names;
mod numbers;
mod text;

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use presswork_project::SourceChecks;
use typst::foundations::Label;
use typst::introspection::Introspector as _;
use typst::syntax::ast::{self, AstNode as _};
use typst::syntax::{LinkedNode, Source, Span, SyntaxKind};
use typst::utils::PicoStr;
use typst_layout::PagedDocument;

use self::edges::Edges;
use self::names::Names;
pub(crate) use self::names::hidden_at;
use self::numbers::Candidate;
pub(crate) use self::text::is_in_price;
use crate::ide::{Analysis, project_path};
use crate::labels::label_places;
use crate::outline::SourceRange;
use crate::paths::resolve;
use crate::world::{World, file_id};

/// The deepest heading level that the check of a heading without a space knows.
const DEEPEST_HEADING: usize = 6;

/// One check of the Typst source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceCheck {
    UnusedVariable,
    UnusedImport,
    UnusedFigure,
    RepeatedLabel,
    RuleWithoutEffect,
    HeadingWithoutSpace,
    SpaceBeforeFootnote,
    LostCharacter,
    LostLabel,
    CommentInText,
    AccidentalList,
    QuotesInString,
    ApostropheAtStart,
    SpaceFromFunction,
    RepeatedSupplement,
    TypedReference,
    FigureWithoutCaption,
    TypedHeadingNumber,
    RuleWithoutNumber,
    PageRuleInText,
    ParagraphRuleInText,
    HiddenName,
    ManualLayout,
    HyphenAsDash,
    SpaceBeforeUnit,
}

impl SourceCheck {
    pub const ALL: [Self; 25] = [
        Self::UnusedVariable,
        Self::UnusedImport,
        Self::UnusedFigure,
        Self::RepeatedLabel,
        Self::RuleWithoutEffect,
        Self::HeadingWithoutSpace,
        Self::SpaceBeforeFootnote,
        Self::LostCharacter,
        Self::LostLabel,
        Self::CommentInText,
        Self::AccidentalList,
        Self::QuotesInString,
        Self::ApostropheAtStart,
        Self::SpaceFromFunction,
        Self::RepeatedSupplement,
        Self::TypedReference,
        Self::FigureWithoutCaption,
        Self::TypedHeadingNumber,
        Self::RuleWithoutNumber,
        Self::PageRuleInText,
        Self::ParagraphRuleInText,
        Self::HiddenName,
        Self::ManualLayout,
        Self::HyphenAsDash,
        Self::SpaceBeforeUnit,
    ];

    /// The name in the project file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::UnusedVariable => "unused-variable",
            Self::UnusedImport => "unused-import",
            Self::UnusedFigure => "unused-figure",
            Self::RepeatedLabel => "repeated-label",
            Self::RuleWithoutEffect => "rule-without-effect",
            Self::HeadingWithoutSpace => "heading-without-space",
            Self::SpaceBeforeFootnote => "space-before-footnote",
            Self::LostCharacter => "lost-character",
            Self::LostLabel => "lost-label",
            Self::CommentInText => "comment-in-text",
            Self::AccidentalList => "accidental-list",
            Self::QuotesInString => "quotes-in-string",
            Self::ApostropheAtStart => "apostrophe-at-start",
            Self::SpaceFromFunction => "space-from-function",
            Self::RepeatedSupplement => "repeated-supplement",
            Self::TypedReference => "typed-reference",
            Self::FigureWithoutCaption => "figure-without-caption",
            Self::TypedHeadingNumber => "typed-heading-number",
            Self::RuleWithoutNumber => "rule-without-number",
            Self::PageRuleInText => "page-rule-in-text",
            Self::ParagraphRuleInText => "paragraph-rule-in-text",
            Self::HiddenName => "hidden-name",
            Self::ManualLayout => "manual-layout",
            Self::HyphenAsDash => "hyphen-as-dash",
            Self::SpaceBeforeUnit => "space-before-unit",
        }
    }

    /// Whether a project uses the check without a setting. The other checks find
    /// many places that are correct in some books.
    #[must_use]
    pub fn is_on_at_first(self) -> bool {
        !matches!(
            self,
            Self::ManualLayout | Self::HyphenAsDash | Self::SpaceBeforeUnit
        )
    }

    fn is_used(self, checks: &SourceChecks) -> bool {
        let is_in = |names: &[String]| names.iter().any(|name| name == self.name());
        !is_in(&checks.ignored) && (self.is_on_at_first() || is_in(&checks.used))
    }
}

/// A problem in one file.
struct Found {
    check: SourceCheck,
    name: String,
    range: Range<usize>,
    correction: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceProblem {
    pub check: SourceCheck,
    /// The text in the source that the problem is about.
    pub name: String,
    pub source: SourceRange,
    /// The text that corrects the problem in the place of the source.
    pub correction: Option<String>,
}

impl Analysis {
    /// Finds problems in the Typst source of the project that are not errors.
    #[must_use]
    pub fn source_problems(&self, checks: &SourceChecks) -> Vec<SourceProblem> {
        let files = files(self.world());
        let labels = LabelUse::of(&files);
        let mut found: Vec<(usize, Found)> = Vec::new();
        let mut edges = Edges::default();
        let mut candidates = Vec::new();
        for (index, file) in files.iter().enumerate() {
            let mut walk = Walk::new(index, file, &labels, &mut edges);
            walk.visit(&LinkedNode::new(file.source.root()));
            walk.finish();
            let hidden = Names::in_source(self.world(), &file.source);
            found.extend(walk.found.into_iter().chain(hidden).map(|one| (index, one)));
            candidates.extend(walk.candidates.into_iter().map(|one| (index, one)));
        }
        found.extend(edges.problems());
        if let Some(document) = self.document() {
            found.extend(labels.problems(document));
            found.extend(numbers::problems(&files, candidates, document, &labels));
        }
        found.retain(|(_, problem)| problem.check.is_used(checks));
        let mut problems: Vec<SourceProblem> = found
            .into_iter()
            .map(|(index, problem)| SourceProblem {
                check: problem.check,
                name: problem.name,
                source: files[index].place(problem.range),
                correction: problem.correction,
            })
            .collect();
        problems.sort_by_cached_key(|problem| {
            let (path, range) = match &problem.source {
                SourceRange::Main(range) => (None, range),
                SourceRange::File(path, range) => (Some(path), range),
            };
            let file = files.iter().position(|file| file.path.as_ref() == path);
            (file, range.start)
        });
        problems
    }
}

struct File {
    source: Source,
    /// The path in the project folder. The main file has none.
    path: Option<PathBuf>,
    imported: bool,
}

impl File {
    fn place(&self, range: Range<usize>) -> SourceRange {
        match &self.path {
            Some(path) => SourceRange::File(path.clone(), range),
            None => SourceRange::Main(range),
        }
    }
}

/// The main file and each file that it includes or imports, also through a
/// different file. A path that the source calculates is not known here.
fn files(world: &World) -> Vec<File> {
    let main = typst::World::main(world);
    let mut waiting = vec![main];
    let mut known = HashSet::from([main]);
    let mut imported = HashSet::new();
    let mut found = Vec::new();
    while let Some(id) = waiting.pop() {
        let Ok(source) = typst::World::source(world, id) else {
            continue;
        };
        let path = project_path(id);
        let folder = path
            .as_deref()
            .and_then(Path::parent)
            .unwrap_or(Path::new(""));
        let mut modules = Vec::new();
        collect_modules(&LinkedNode::new(source.root()), &mut modules);
        for (literal, is_import) in modules.into_iter().rev() {
            let Some(module) = resolve(folder, &literal).and_then(|path| file_id(&path)) else {
                continue;
            };
            if is_import {
                imported.insert(module);
            }
            if known.insert(module) {
                waiting.push(module);
            }
        }
        found.push((id, path, source));
    }
    found
        .into_iter()
        .map(|(id, path, source)| File {
            source,
            path: path.filter(|_| id != main),
            imported: imported.contains(&id),
        })
        .collect()
}

fn collect_modules(node: &LinkedNode<'_>, found: &mut Vec<(String, bool)>) {
    let module = if let Some(include) = node.cast::<ast::ModuleInclude<'_>>() {
        Some((include.source(), false))
    } else {
        node.cast::<ast::ModuleImport<'_>>()
            .map(|import| (import.source(), true))
    };
    if let Some((ast::Expr::Str(path), is_import)) = module
        && !path.get().starts_with('@')
    {
        found.push((path.get().to_string(), is_import));
    }
    for child in node.children() {
        collect_modules(&child, found);
    }
}

#[derive(Default)]
struct Scope {
    names: Vec<(SourceCheck, String, Range<usize>)>,
    used: HashSet<String>,
}

struct Walk<'a> {
    index: usize,
    file: &'a File,
    labels: &'a LabelUse,
    edges: &'a mut Edges,
    scopes: Vec<Scope>,
    /// The places that give a name and do not use it.
    names: HashSet<Span>,
    /// Whether the node is in the text of a citation.
    in_citation: bool,
    found: Vec<Found>,
    candidates: Vec<Candidate>,
}

impl<'a> Walk<'a> {
    fn new(index: usize, file: &'a File, labels: &'a LabelUse, edges: &'a mut Edges) -> Self {
        Self {
            index,
            file,
            labels,
            edges,
            scopes: vec![Scope::default()],
            names: HashSet::new(),
            in_citation: false,
            found: Vec::new(),
            candidates: Vec::new(),
        }
    }

    fn report(
        &mut self,
        check: SourceCheck,
        name: &str,
        range: Range<usize>,
        correction: Option<String>,
    ) {
        self.found.push(Found {
            check,
            name: name.to_owned(),
            range,
            correction,
        });
    }

    fn visit(&mut self, node: &LinkedNode<'_>) {
        let is_outside = !self.in_citation;
        self.in_citation |= node.kind() == SyntaxKind::Ref || layout::called(node) == Some("cite");
        self.see(node);
        self.in_citation &= !is_outside;
    }

    fn see(&mut self, node: &LinkedNode<'_>) {
        match node.kind() {
            SyntaxKind::CodeBlock | SyntaxKind::ContentBlock => {
                self.scopes.push(Scope::default());
                self.visit_children(node);
                self.close_scope(true);
                return;
            }
            SyntaxKind::Ident | SyntaxKind::MathIdent => self.see_name(node),
            SyntaxKind::LetBinding => self.see_let(node),
            SyntaxKind::ModuleImport => self.see_import(node),
            SyntaxKind::Closure => {
                if let Some(closure) = node.cast::<ast::Closure<'_>>() {
                    self.see_parameters(closure);
                }
            }
            SyntaxKind::ForLoop => {
                if let Some(repeat) = node.cast::<ast::ForLoop<'_>>() {
                    let names = repeat.pattern().bindings();
                    self.names.extend(names.into_iter().map(ast::Ident::span));
                }
            }
            SyntaxKind::SetRule | SyntaxKind::ShowRule => {
                self.candidates.extend(numbers::heading_rule(node));
                self.see_rule(node);
            }
            SyntaxKind::Text => self.see_text(node),
            SyntaxKind::FuncCall => {
                text::check_call(node, &mut self.found);
                self.see_call(node);
            }
            SyntaxKind::Label => self.see_label(node),
            SyntaxKind::Markup => self.see_markup(node),
            _ => {}
        }
        self.visit_children(node);
    }

    fn visit_children(&mut self, node: &LinkedNode<'_>) {
        for child in node.children() {
            self.visit(&child);
        }
    }

    fn finish(&mut self) {
        // The files that import this file can use its names.
        self.close_scope(!self.file.imported);
    }

    fn close_scope(&mut self, reports: bool) {
        let Some(scope) = self.scopes.pop() else {
            return;
        };
        if reports {
            for (check, name, range) in scope.names {
                if !scope.used.contains(&name) {
                    self.report(check, &name, range, None);
                }
            }
        }
        if let Some(outer) = self.scopes.last_mut() {
            outer.used.extend(scope.used);
        }
    }

    fn see_name(&mut self, node: &LinkedNode<'_>) {
        let is_first = node.prev_sibling().is_none();
        let is_use = match node.parent_kind() {
            Some(SyntaxKind::Named) => !is_first,
            Some(SyntaxKind::FieldAccess) => is_first,
            _ => !self.names.contains(&node.span()),
        };
        if is_use && let Some(scope) = self.scopes.last_mut() {
            scope.used.insert(node.leaf_text().to_string());
        }
    }

    fn give_name(&mut self, check: SourceCheck, node: &LinkedNode<'_>, name: ast::Ident<'_>) {
        self.names.insert(name.span());
        // A name that starts with an underscore tells that nothing uses it.
        if name.as_str().starts_with('_') {
            return;
        }
        if let Some(place) = node.find(name.span())
            && let Some(scope) = self.scopes.last_mut()
        {
            scope
                .names
                .push((check, name.as_str().to_owned(), place.range()));
        }
    }

    fn see_let(&mut self, node: &LinkedNode<'_>) {
        let Some(binding) = node.cast::<ast::LetBinding<'_>>() else {
            return;
        };
        let names = binding.kind().bindings();
        let content = match binding.init() {
            Some(ast::Expr::Closure(closure)) => Some(closure.body()),
            value => value,
        };
        if let ([name], Some(ast::Expr::ContentBlock(content))) = (names.as_slice(), content)
            && let Some(block) = node.find(content.span())
        {
            self.edges.see_definition(self.index, name.as_str(), &block);
        }
        for name in names {
            self.give_name(SourceCheck::UnusedVariable, node, name);
        }
    }

    fn see_markup(&mut self, node: &LinkedNode<'_>) {
        let nodes: Vec<LinkedNode<'_>> = node.children().collect();
        let in_item = matches!(
            node.parent_kind(),
            Some(SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem)
        );
        text::check(&nodes, in_item, &mut self.found);
        layout::check(&nodes, &mut self.found);
        self.edges.see_uses(&nodes);
        self.candidates
            .extend(numbers::candidates(&nodes, self.in_citation));
    }

    fn see_label(&mut self, node: &LinkedNode<'_>) {
        let name = node.leaf_text().trim_matches(['<', '>']);
        if self.labels.is_used(name) || !text::is_label_in_text(node) {
            return;
        }
        self.report(
            SourceCheck::LostLabel,
            name,
            node.range(),
            Some(format!("\\{}", node.leaf_text())),
        );
    }

    fn see_import(&mut self, node: &LinkedNode<'_>) {
        let Some(import) = node.cast::<ast::ModuleImport<'_>>() else {
            return;
        };
        if let Some(name) = import.new_name() {
            self.give_name(SourceCheck::UnusedImport, node, name);
        }
        let Some(ast::Imports::Items(items)) = import.imports() else {
            return;
        };
        for item in items.iter() {
            let path = match item {
                ast::ImportItem::Simple(path) => path,
                ast::ImportItem::Renamed(item) => item.path(),
            };
            self.names.extend(path.iter().map(ast::Ident::span));
            self.give_name(SourceCheck::UnusedImport, node, item.bound_name());
        }
    }

    fn see_parameters(&mut self, closure: ast::Closure<'_>) {
        self.names.extend(closure.name().map(ast::Ident::span));
        for parameter in closure.params().children() {
            match parameter {
                ast::Param::Pos(pattern) => {
                    let names = pattern.bindings();
                    self.names.extend(names.into_iter().map(ast::Ident::span));
                }
                ast::Param::Named(_) => {}
                ast::Param::Spread(rest) => {
                    self.names.extend(rest.sink_ident().map(ast::Ident::span));
                }
            }
        }
    }

    /// A set rule or a show rule changes only the content after it in its block
    /// or its file.
    fn see_rule(&mut self, node: &LinkedNode<'_>) {
        // These rules are for the page or for the full document.
        let target = node.cast::<ast::SetRule<'_>>().map(ast::SetRule::target);
        if let Some(ast::Expr::Ident(name)) = target
            && matches!(name.as_str(), "page" | "document")
        {
            return;
        }
        let Some(parent) = node.parent() else {
            return;
        };
        if parent.parent().is_none() && self.file.path.is_none() {
            return;
        }
        if !matches!(parent.kind(), SyntaxKind::Markup | SyntaxKind::Code) {
            return;
        }
        let gives_nothing = |kind: SyntaxKind| {
            kind.is_trivia()
                || matches!(
                    kind,
                    SyntaxKind::Parbreak
                        | SyntaxKind::Hash
                        | SyntaxKind::Semicolon
                        | SyntaxKind::SetRule
                        | SyntaxKind::ShowRule
                        | SyntaxKind::LetBinding
                        | SyntaxKind::ModuleImport
                )
        };
        let after = node.range().end;
        let has_content = parent
            .children()
            .skip_while(|sibling| sibling.range().start < after)
            .any(|sibling| !gives_nothing(sibling.kind()));
        if !has_content {
            let text = node.get().full_text().to_string();
            self.report(SourceCheck::RuleWithoutEffect, &text, node.range(), None);
        }
    }

    fn see_text(&mut self, node: &LinkedNode<'_>) {
        let text = node.leaf_text();
        let level = text.len() - text.trim_start_matches('=').len();
        if level == 0 || level > DEEPEST_HEADING || !starts_line(node) {
            return;
        }
        if text[level..].starts_with(char::is_alphabetic) {
            let start = node.range().start;
            let sign = &text[..level];
            self.report(
                SourceCheck::HeadingWithoutSpace,
                sign,
                start..start + level,
                Some(format!("{sign} ")),
            );
        }
    }

    fn see_call(&mut self, node: &LinkedNode<'_>) {
        let call = node.cast::<ast::FuncCall<'_>>();
        let is_footnote = call.is_some_and(
            |call| matches!(call.callee(), ast::Expr::Ident(name) if name.as_str() == "footnote"),
        );
        if !is_footnote || node.parent_kind() != Some(SyntaxKind::Markup) {
            return;
        }
        let Some(parent) = node.parent() else {
            return;
        };
        let before: Vec<LinkedNode<'_>> = parent
            .children()
            .take_while(|sibling| sibling.range().end <= node.range().start)
            .collect();
        let [.., word, space, hash] = before.as_slice() else {
            return;
        };
        if hash.kind() == SyntaxKind::Hash
            && space.kind() == SyntaxKind::Space
            && !word.kind().is_trivia()
            && word.kind() != SyntaxKind::Parbreak
        {
            self.report(
                SourceCheck::SpaceBeforeFootnote,
                "footnote",
                space.range(),
                Some(String::new()),
            );
        }
    }
}

fn starts_line(node: &LinkedNode<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return true;
    };
    let before = parent
        .children()
        .take_while(|sibling| sibling.range().end <= node.range().start)
        .last();
    before.is_none_or(|before| match before.kind() {
        SyntaxKind::Parbreak => true,
        SyntaxKind::Space => before.leaf_text().contains('\n'),
        _ => false,
    })
}

/// The places that give a label, and the names that the source uses.
struct LabelUse {
    defined: Vec<(usize, Range<usize>, String)>,
    used: HashSet<String>,
    /// Whether the source calculates the name of a label.
    calculated: bool,
}

impl LabelUse {
    fn of(files: &[File]) -> Self {
        let mut labels = Self {
            defined: Vec::new(),
            used: HashSet::new(),
            calculated: false,
        };
        for (index, file) in files.iter().enumerate() {
            for place in label_places(file.source.text()) {
                if place.defines {
                    labels.defined.push((index, place.range, place.name));
                } else {
                    labels.used.insert(place.name);
                }
            }
            labels.calculated |=
                label_calls(&LinkedNode::new(file.source.root()), &mut labels.used);
        }
        labels
    }

    fn is_used(&self, name: &str) -> bool {
        self.calculated || self.used.contains(name)
    }

    /// The document tells what each label is on.
    fn problems(&self, document: &PagedDocument) -> Vec<(usize, Found)> {
        let introspector = document.introspector();
        let mut seen: HashMap<&str, usize> = HashMap::new();
        let mut problems = Vec::new();
        for (file, range, name) in &self.defined {
            let Some(label) = Label::new(PicoStr::intern(name)) else {
                continue;
            };
            let places = seen.entry(name).or_default();
            *places += 1;
            let is_figure = || {
                introspector
                    .query_label(label)
                    .is_ok_and(|content| content.elem().name() == "figure")
            };
            let check = if *places > 1 && introspector.label_count(label) > 1 {
                SourceCheck::RepeatedLabel
            } else if *places == 1 && !self.is_used(name) && is_figure() {
                SourceCheck::UnusedFigure
            } else {
                continue;
            };
            let problem = Found {
                check,
                name: name.clone(),
                range: range.clone(),
                correction: None,
            };
            problems.push((*file, problem));
        }
        problems
    }
}

/// Adds the names in `label("…")`. Returns whether the source calculates the name
/// of a label.
fn label_calls(node: &LinkedNode<'_>, used: &mut HashSet<String>) -> bool {
    let mut calculated = false;
    if let Some(call) = node.cast::<ast::FuncCall<'_>>()
        && matches!(call.callee(), ast::Expr::Ident(name) if name.as_str() == "label")
    {
        match call.args().items().next() {
            Some(ast::Arg::Pos(ast::Expr::Str(name))) => {
                used.insert(name.get().to_string());
            }
            _ => calculated = true,
        }
    }
    for child in node.children() {
        calculated |= label_calls(&child, used);
    }
    calculated
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::job::analyze;
    use crate::{Fonts, World};

    pub(super) fn found_with(files: &[(&str, &str)], checks: &SourceChecks) -> Vec<SourceProblem> {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in files {
            fs::write(folder.path().join(name), text).unwrap();
        }
        let world = World::open(
            Arc::new(Fonts::embedded()),
            None,
            folder.path().to_path_buf(),
            Path::new("main.typ"),
        );
        let output = analyze(&Mutex::new(world), files[0].1);
        let analysis = output.analysis.expect("the document has no errors");
        analysis.source_problems(checks)
    }

    fn found(files: &[(&str, &str)]) -> Vec<SourceProblem> {
        found_with(files, &SourceChecks::default())
    }

    /// The places that one check finds in a file. The check can be off at first.
    pub(super) fn places(check: SourceCheck, text: &str) -> Vec<&str> {
        let checks = SourceChecks {
            used: vec![check.name().to_owned()],
            ..SourceChecks::default()
        };
        found_with(&[("main.typ", text)], &checks)
            .into_iter()
            .filter(|problem| problem.check == check)
            .map(|problem| match problem.source {
                SourceRange::Main(range) => &text[range],
                SourceRange::File(..) => "a different file",
            })
            .collect()
    }

    /// The text after all corrections of one check.
    pub(super) fn corrected(check: SourceCheck, text: &str) -> String {
        let checks = SourceChecks {
            used: vec![check.name().to_owned()],
            ..SourceChecks::default()
        };
        let mut result = text.to_owned();
        for problem in found_with(&[("main.typ", text)], &checks).into_iter().rev() {
            if let (SourceRange::Main(range), Some(new), true) =
                (problem.source, problem.correction, problem.check == check)
            {
                result.replace_range(range, &new);
            }
        }
        result
    }

    pub(super) fn problems(files: &[(&str, &str)]) -> Vec<String> {
        found(files)
            .into_iter()
            .map(|problem| {
                let (file, range) = match problem.source {
                    SourceRange::Main(range) => ("main.typ".to_owned(), range),
                    SourceRange::File(path, range) => (path.display().to_string(), range),
                };
                let (_, text) = files.iter().find(|(name, _)| *name == file).unwrap();
                format!("{file} {}: {}", problem.check.name(), &text[range])
            })
            .collect()
    }

    fn main(text: &str) -> Vec<String> {
        problems(&[("main.typ", text)])
    }

    #[test]
    fn a_variable_that_nothing_uses_is_a_problem() {
        assert_eq!(
            main("#let used = 1\n#let spare = 2\n#used"),
            ["main.typ unused-variable: spare"]
        );
    }

    #[test]
    fn each_type_of_use_counts() {
        let text = "#let size = 2pt\n#let sum = 3\n#let note(body) = body\n#let one = (a: 1)\n\
            #rect(width: size) $sum + 1$ #note[A] #one.a";
        assert_eq!(main(text), Vec::<String>::new());
    }

    #[test]
    fn a_name_of_an_argument_or_a_field_is_not_a_use() {
        assert_eq!(
            main("#let width = 2pt\n#let a = 1\n#let one = (a: 1)\n#rect(width: 1pt) #one.a"),
            [
                "main.typ unused-variable: width",
                "main.typ unused-variable: a"
            ]
        );
    }

    #[test]
    fn a_variable_counts_only_in_its_block() {
        assert_eq!(
            main("#let one() = {\n  let part = 1\n  [A]\n}\n#one()\n#[\n#let part = 2\n#part\n]"),
            ["main.typ unused-variable: part"]
        );
    }

    #[test]
    fn an_underscore_tells_that_nothing_uses_the_name() {
        assert_eq!(
            main("#let (_, _rest, b) = (1, 2, 3)\n#b"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_import_that_nothing_uses_is_a_problem() {
        assert_eq!(
            problems(&[
                (
                    "main.typ",
                    "#import \"tools.typ\": box as frame, one, two\n#import \"tools.typ\" as all\n#one"
                ),
                ("tools.typ", "#let one = 1\n#let two = 2\n#let box = 3"),
            ]),
            [
                "main.typ unused-import: frame",
                "main.typ unused-import: two",
                "main.typ unused-import: all",
            ]
        );
    }

    #[test]
    fn the_names_of_an_included_file_are_for_that_file() {
        assert_eq!(
            problems(&[
                ("main.typ", "#include \"one.typ\"\n#include \"one.typ\""),
                ("one.typ", "#let spare = 1\nText."),
            ]),
            ["one.typ unused-variable: spare"]
        );
    }

    #[test]
    fn a_figure_without_a_reference_is_a_problem() {
        assert_eq!(
            main(
                "= One <one>\n#figure([A], caption: [A]) <fig-a>\n#figure([B], caption: [B]) <fig-b>\nSee @fig-a."
            ),
            ["main.typ unused-figure: fig-b"]
        );
    }

    #[test]
    fn a_label_function_is_a_reference() {
        let figure = "#figure([B], caption: [B]) <fig-b>\n";
        assert_eq!(
            main(&format!("{figure}#link(label(\"fig-b\"))[B]")),
            Vec::<String>::new()
        );
        assert_eq!(
            main(&format!("{figure}#link(label(\"fig-\" + \"b\"))[B]")),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_second_place_of_a_label_is_a_problem() {
        assert_eq!(
            problems(&[
                ("main.typ", "= One <one>\n#include \"two.typ\""),
                ("two.typ", "= Two <one>"),
            ]),
            ["two.typ repeated-label: one"]
        );
    }

    #[test]
    fn a_label_that_the_document_has_one_time_is_correct() {
        assert_eq!(
            main("#if true [= One <one>] else [= Two <one>]"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_rule_at_the_end_of_a_block_has_no_effect() {
        assert_eq!(
            main("#if true [\n  #set text(red)\n]\n#[#set text(blue)\nBlue.]\nText."),
            ["main.typ rule-without-effect: set text(red)"]
        );
    }

    #[test]
    fn a_file_with_only_rules_has_no_effect() {
        assert_eq!(
            problems(&[
                ("main.typ", "#include \"setup.typ\"\nText.\n#set text(red)"),
                ("setup.typ", "// The design\n#set text(blue)\n#let _a = 1\n"),
            ]),
            ["setup.typ rule-without-effect: set text(blue)"]
        );
    }

    #[test]
    fn a_rule_in_a_function_has_effect_on_the_content_after_it() {
        assert_eq!(
            main("#let design(body) = {\n  set text(red)\n  body\n}\n#show: design\nText."),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_heading_sign_without_a_space_gets_one() {
        let text = "=One\n\nA =b and\n==Two\n= Three\n`=a`";
        let found = found(&[("main.typ", text)]);

        let places: Vec<(SourceRange, Option<&str>)> = found
            .iter()
            .map(|problem| (problem.source.clone(), problem.correction.as_deref()))
            .collect();
        let two = text.find("==Two").unwrap();
        assert_eq!(
            places,
            [
                (SourceRange::Main(0..1), Some("= ")),
                (SourceRange::Main(two..two + 2), Some("== ")),
            ]
        );
    }

    #[test]
    fn a_space_before_a_footnote_goes_away() {
        let text = "One #footnote[A] and two#footnote[B].\n\n#footnote[C] three";
        let found = found(&[("main.typ", text)]);

        assert_eq!(
            found,
            [SourceProblem {
                check: SourceCheck::SpaceBeforeFootnote,
                name: "footnote".to_owned(),
                source: SourceRange::Main(3..4),
                correction: Some(String::new()),
            }]
        );
    }

    #[test]
    fn a_project_can_ignore_a_check() {
        let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), None));
        let output = analyze(&world, "#let spare = 1\nOne #footnote[A]");
        let analysis = output.analysis.unwrap();

        let found = analysis.source_problems(&SourceChecks {
            ignored: vec!["unused-variable".to_owned()],
            ..SourceChecks::default()
        });

        let checks: Vec<SourceCheck> = found.iter().map(|problem| problem.check).collect();
        assert_eq!(checks, [SourceCheck::SpaceBeforeFootnote]);
    }

    #[test]
    fn the_names_of_the_checks_are_different() {
        let names: HashSet<&str> = SourceCheck::ALL.iter().map(|check| check.name()).collect();
        assert_eq!(names.len(), SourceCheck::ALL.len());
    }
}
