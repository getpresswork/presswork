use std::ops::Range;
use std::time::{Duration, Instant};

use typst::diag::{self, SourceDiagnostic, SourceResult, Warned};
use typst::syntax::DiagSpan;
use typst::{World as _, WorldExt as _};
use typst_layout::PagedDocument;

use crate::continued::{compile_from, compile_new};
use crate::lint::{hidden_at, is_in_price};
use crate::outline::{SourceRange, source_range};
use crate::stack::with_stack;
use crate::world::World;

const NOT_SETTLED: &str = "did not converge";
const KEPT_LAYOUTS: usize = 3;
const KEPT_LAYOUTS_OF_A_NEW_DOCUMENT: usize = 1;
const KEPT_LAYOUTS_WITH_ERRORS: usize = 10;
const KEPT_LAYOUTS_BESIDE_NOTES: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub source: Option<SourceRange>,
    pub line: Option<usize>,
    pub message: String,
    pub hints: Vec<String>,
}

impl Diagnostic {
    #[must_use]
    pub fn main_range(&self) -> Option<&Range<usize>> {
        match &self.source {
            Some(SourceRange::Main(range)) => Some(range),
            Some(SourceRange::File(..)) | None => None,
        }
    }
}

#[derive(Debug)]
pub struct Compilation {
    pub document: Option<PagedDocument>,
    pub diagnostics: Vec<Diagnostic>,
    pub duration: Duration,
    pub(crate) layouts: Option<usize>,
    pub(crate) settled: bool,
}

#[must_use]
pub fn compile(world: &World) -> Compilation {
    let mut world = world.clone();
    world.read_files_again();
    let compilation = compile_current(&world);
    clean_cache(compilation.document.is_some());
    compilation
}

pub(crate) fn compile_current(world: &World) -> Compilation {
    compile_after(world, world.earlier())
}

pub(crate) fn compile_after(world: &World, earlier: Option<&PagedDocument>) -> Compilation {
    let start = Instant::now();
    with_stack(|| {
        if let Some((compiled, layouts)) =
            earlier.and_then(|earlier| compile_from(world, earlier, || comemo::evict(KEPT_LAYOUTS)))
        {
            return finish(world, start, compiled, Some(layouts));
        }
        let compiled = compile_new(world, || comemo::evict(KEPT_LAYOUTS_OF_A_NEW_DOCUMENT))
            .unwrap_or_else(|| typst::compile(world));
        finish(world, start, compiled, None)
    })
}

/// Keeps the cache of the open document as it is.
pub(crate) fn compile_beside(world: &World) -> Compilation {
    let start = Instant::now();
    let compiled = with_stack(|| typst::compile(world));
    finish(world, start, compiled, None)
}

/// A note compiles after each change, so its old layouts cannot stay. The cache of the open
/// document stays much longer than after its own changes.
pub(crate) fn compile_note(world: &World) -> Compilation {
    let compilation = compile_beside(world);
    with_stack(|| comemo::evict(KEPT_LAYOUTS_BESIDE_NOTES));
    compilation
}

/// Starts from the pages of the open document and keeps its cache as it is.
pub(crate) fn compile_trial(world: &World, earlier: &PagedDocument) -> Compilation {
    let start = Instant::now();
    match with_stack(|| compile_from(world, earlier, || ())) {
        Some((compiled, layouts)) => finish(world, start, compiled, Some(layouts)),
        None => compile_beside(world),
    }
}

pub(crate) fn clean_cache(has_document: bool) {
    let kept = if has_document {
        KEPT_LAYOUTS
    } else {
        KEPT_LAYOUTS_WITH_ERRORS
    };
    with_stack(|| comemo::evict(kept));
}

fn finish(
    world: &World,
    start: Instant,
    compiled: Warned<SourceResult<PagedDocument>>,
    layouts: Option<usize>,
) -> Compilation {
    let Warned { output, warnings } = compiled;
    let settled = warnings
        .iter()
        .all(|warning| !warning.message.contains(NOT_SETTLED));
    let (document, errors) = match output {
        Ok(document) => (Some(document), Vec::new()),
        Err(errors) => (None, errors.to_vec()),
    };
    let diagnostics = errors
        .iter()
        .chain(&warnings)
        .map(|diagnostic| convert(world, diagnostic))
        .collect();
    Compilation {
        document,
        diagnostics,
        duration: start.elapsed(),
        layouts,
        settled,
    }
}

fn convert(world: &World, diagnostic: &SourceDiagnostic) -> Diagnostic {
    let mut hints: Vec<String> = diagnostic
        .hints
        .iter()
        .map(|hint| hint.v.to_string())
        .collect();
    if diagnostic.message.starts_with("expected function") {
        hints.extend(hidden_function(world, diagnostic.span));
    }
    if diagnostic.message.starts_with("unknown variable") && is_price(world, diagnostic.span) {
        hints = vec!["`$` starts a formula; write `\\$` for a price".to_owned()];
    }
    Diagnostic {
        severity: match diagnostic.severity {
            diag::Severity::Error => Severity::Error,
            diag::Severity::Warning => Severity::Warning,
        },
        source: source_range(world, diagnostic.span),
        line: line(world, diagnostic.span),
        message: diagnostic.message.to_string(),
        hints,
    }
}

/// Reports which line gives the name of a function to a different value.
fn hidden_function(world: &World, span: DiagSpan) -> Option<String> {
    let source = world.source(span.id()?).ok()?;
    let place = world.range(span)?;
    let name = hidden_at(world, &source, &place)?;
    let line = source.lines().byte_to_line(name)? + 1;
    Some(format!(
        "line {line} gives the name `{}` to a different value",
        source.text().get(place)?
    ))
}

fn is_price(world: &World, span: DiagSpan) -> bool {
    let source = span.id().and_then(|file| world.source(file).ok());
    source
        .zip(world.range(span))
        .is_some_and(|(source, place)| is_in_price(&source, &place))
}

fn line(world: &World, span: DiagSpan) -> Option<usize> {
    let source = world.source(span.id()?).ok()?;
    source.lines().byte_to_line(world.range(span)?.start)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typst::foundations::Datetime;

    use super::*;
    use crate::fonts::Fonts;

    fn world(text: &str) -> World {
        let today = Datetime::from_ymd(2026, 11, 15).unwrap();
        let mut world = World::new(Arc::new(Fonts::embedded()), Some(today));
        world.set_main_text(text);
        world
    }

    fn errors(compilation: &Compilation) -> Vec<&Diagnostic> {
        compilation
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .collect()
    }

    #[test]
    fn a_document_compiles_to_pages() {
        let compilation = compile(&world("= Hello\n\nThe first page."));

        assert!(compilation.diagnostics.is_empty(), "{compilation:?}");
        assert_eq!(
            compilation.document.map(|document| document.pages().len()),
            Some(1)
        );
    }

    #[test]
    fn an_error_has_a_message_and_a_range_in_the_text() {
        let text = "Text before.\n#unknown-name";
        let compilation = compile(&world(text));

        let errors = errors(&compilation);
        assert!(compilation.document.is_none());
        assert_eq!(errors.len(), 1);
        assert_ne!(errors[0].message, "");
        assert_eq!(
            errors[0].main_range().map(|range| &text[range.clone()]),
            Some("unknown-name")
        );
    }

    #[test]
    fn an_error_from_a_hidden_function_names_the_line_of_the_name() {
        for text in [
            "Ink\n#let text = 1\n\n#set text(red)",
            "Ink\n#let text = 1\n#text(red)[A]",
            "Ink\n#let note(text) = {\n  set text(red)\n}\n#note[A]",
        ] {
            let compilation = compile(&world(text));

            let hints = &errors(&compilation)[0].hints;
            let expected = "line 2 gives the name `text` to a different value".to_owned();
            assert!(hints.contains(&expected), "{text}: {hints:?}");
        }
    }

    #[test]
    fn an_error_between_two_prices_tells_about_the_sign() {
        let hints = |text: &str| errors(&compile(&world(text)))[0].hints.clone();

        assert_eq!(
            hints("It was $5 to $10 a year."),
            ["`$` starts a formula; write `\\$` for a price"]
        );
        assert!(!hints("It was $5 to 10$ a year.")[0].contains("price"));
    }

    #[test]
    fn an_error_from_a_value_that_hides_nothing_has_no_such_line() {
        let compilation = compile(&world("#let ink = 1\n#ink(red)"));
        assert_eq!(errors(&compilation)[0].hints, [""; 0]);
    }

    #[test]
    fn an_error_in_another_file_names_the_file() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("chapter.typ"), "#unknown-name").unwrap();
        let today = Datetime::from_ymd(2026, 11, 20);
        let mut world = World::open(
            Arc::new(Fonts::embedded()),
            today,
            folder.path().to_path_buf(),
            std::path::Path::new("main.typ"),
        );
        world.set_main_text("#include \"chapter.typ\"");

        let compilation = compile(&world);

        assert_eq!(
            errors(&compilation)[0].source,
            Some(SourceRange::File(
                std::path::PathBuf::from("chapter.typ"),
                1..13
            ))
        );
    }

    #[test]
    fn an_error_has_the_line_of_its_file() {
        let compilation = compile(&world("One.\n\n#unknown"));

        assert_eq!(errors(&compilation)[0].line, Some(2));
    }

    #[test]
    fn a_warning_does_not_stop_the_document() {
        let compilation = compile(&world("#set text(font: \"No Such Font\")\nText."));

        assert!(compilation.document.is_some());
        assert!(
            compilation
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.severity == Severity::Warning)
        );
    }

    #[test]
    fn the_world_gives_the_supplied_date() {
        let text = "#assert.eq(datetime.today(), datetime(year: 2026, month: 11, day: 15))";

        assert_eq!(compile(&world(text)).diagnostics, []);
    }

    #[test]
    fn a_world_without_a_date_gives_an_error_for_today() {
        let mut world = World::new(Arc::new(Fonts::embedded()), None);
        world.set_main_text("#datetime.today()");

        assert_eq!(errors(&compile(&world)).len(), 1);
    }

    #[test]
    fn new_main_text_replaces_the_old_text() {
        let mut world = world("#panic()");
        assert_eq!(errors(&compile(&world)).len(), 1);

        world.set_main_text("No problem.");

        assert_eq!(compile(&world).diagnostics, []);
        assert_eq!(world.main_text(), "No problem.");
    }
}
