use std::sync::Arc;

use comemo::{Constraint, Track as _};
use typst::World as _;
use typst::diag::{SourceResult, Warned};
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{Content, Output as _, StyleChain, Target, TargetElem};
use typst::introspection::{self, EmptyIntrospector, Introspector, MAX_ITERS};
use typst::utils::Protected;
use typst_layout::{PagedDocument, PagedIntrospector};

use crate::world::World;

const ATTEMPTS: usize = 3;

type Compiled = Warned<SourceResult<PagedDocument>>;

struct Pass {
    document: PagedDocument,
    sink: Sink,
    settled: bool,
}

pub(crate) fn compile_from(
    world: &World,
    earlier: &PagedDocument,
    after_pass: impl Fn(),
) -> Option<(Compiled, usize)> {
    let (content, sink) = evaluate(world)?;
    let mut earlier = Arc::clone(earlier.introspector());
    for layouts in 1..=ATTEMPTS {
        let pass = lay_out(world, &content, &*earlier)?;
        if pass.settled {
            return Some((finished(pass, sink)?, layouts));
        }
        earlier = Arc::clone(pass.document.introspector());
        drop(pass);
        after_pass();
    }
    None
}

/// Does the passes of `typst::compile` and calls `after_pass` between them.
/// Gives `None` for a document with an error.
pub(crate) fn compile_new(world: &World, after_pass: impl Fn()) -> Option<Compiled> {
    let (content, mut sink) = evaluate(world)?;
    let mut earlier: Vec<Arc<PagedIntrospector>> = Vec::new();
    loop {
        let pass = match earlier.last() {
            Some(introspector) => lay_out(world, &content, &**introspector)?,
            None => lay_out(world, &content, &EmptyIntrospector)?,
        };
        if pass.settled {
            return finished(pass, sink);
        }
        earlier.push(Arc::clone(pass.document.introspector()));
        if earlier.len() == MAX_ITERS {
            let mut introspectors = [&EmptyIntrospector as &dyn Introspector; MAX_ITERS + 1];
            for (place, introspector) in introspectors.iter_mut().skip(1).zip(&earlier) {
                *place = &**introspector;
            }
            let world: &dyn typst::World = world;
            let warnings =
                introspection::analyze(world.track(), introspectors, pass.sink.introspections());
            let document = pass.document;
            sink.extend_from_sink(pass.sink);
            for warning in warnings {
                sink.warn(warning);
            }
            return finished_document(document, sink);
        }
        drop(pass);
        after_pass();
    }
}

fn evaluate(world: &World) -> Option<(Content, Sink)> {
    let world: &dyn typst::World = world;
    let world = world.track();
    let main = world.source(world.main()).ok()?;
    let mut sink = Sink::new();
    let module = typst_eval::eval(
        world,
        world.library(),
        Traced::default().track(),
        sink.track_mut(),
        Route::default().track(),
        &main,
    )
    .ok()?;
    Some((module.content(), sink))
}

fn lay_out(world: &World, content: &Content, introspector: &dyn Introspector) -> Option<Pass> {
    let world: &dyn typst::World = world;
    let world = world.track();
    let library = world.library();
    let traced = Traced::default();
    let base = StyleChain::new(&library.styles);
    let target = TargetElem::target.set(Target::Paged).wrap();
    let constraint = Constraint::new();
    let mut sink = Sink::new();
    let mut engine = Engine {
        library,
        world,
        introspector: Protected::new(introspector.track_with(&constraint)),
        traced: traced.track(),
        sink: sink.track_mut(),
        route: Route::default(),
    };
    let document = PagedDocument::create(&mut engine, content, base.chain(&target)).ok()?;
    let introspector: &dyn Introspector = &**document.introspector();
    let settled = constraint.validate(introspector);
    Some(Pass {
        document,
        sink,
        settled,
    })
}

fn finished(pass: Pass, mut sink: Sink) -> Option<Compiled> {
    sink.extend_from_sink(pass.sink);
    finished_document(pass.document, sink)
}

fn finished_document(document: PagedDocument, mut sink: Sink) -> Option<Compiled> {
    sink.delayed().is_empty().then(|| Warned {
        output: Ok(document),
        warnings: sink.warnings(),
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fmt::Write as _;
    use std::sync::{Arc, Mutex};

    use typst::foundations::Datetime;

    use super::compile_new;
    use crate::compile::{compile_after, compile_beside};
    use crate::export::{ExportSettings, Format};
    use crate::fonts::Fonts;
    use crate::ide::Analysis;
    use crate::job::{Output, analyze};
    use crate::world::World;

    const HEAD: &str = "#set page(width: 200pt, height: 160pt, numbering: \"1 of 1\")\n\
                        #set heading(numbering: \"1.1\")\n#outline()\n";
    const NEVER_ENDS: &str = "#let s = state(\"n\", 1)\n#context s.update(s.final() + 1)\n\
                              #context s.get()\n\n";

    fn world() -> World {
        let today = Datetime::from_ymd(2026, 11, 15);
        World::new(Arc::new(Fonts::embedded()), today)
    }

    fn book() -> String {
        let mut text = HEAD.to_owned();
        for chapter in 1..=6 {
            let _ = write!(
                text,
                "= Chapter {chapter} <c{chapter}>\nPaper and ink#footnote[Dry it.].\n\n\
                 #lorem(30)\n\n@c1 is on page #context counter(page).display().\n\n"
            );
        }
        text
    }

    fn pages(output: &Output) -> Vec<Vec<u8>> {
        let settings = ExportSettings {
            print_profile: None,
            format: Format::Svg,
            standards: Vec::new(),
            pixel_per_pt: 1.0,
            date: None,
            pages: None,
        };
        let analysis = output.analysis.as_ref().unwrap();
        analysis.export(&settings).unwrap()
    }

    fn compiled_by_typst(text: &str) -> Output {
        let mut world = world();
        world.set_main_text(text);
        let compilation = compile_beside(&world);
        Output {
            diagnostics: compilation.diagnostics,
            analysis: Some(Analysis::new(world, compilation.document)),
            ..Output::default()
        }
    }

    fn continued(output: &Output) -> bool {
        output.analysis.as_ref().unwrap().is_continued()
    }

    #[test]
    fn a_new_document_is_the_document_of_typst() {
        for text in [book(), format!("{NEVER_ENDS}Text.")] {
            let output = analyze(&Mutex::new(world()), &text);
            let expected = compiled_by_typst(&text);

            assert_eq!(output.diagnostics, expected.diagnostics);
            assert!(pages(&output) == pages(&expected), "{text} has other pages");
        }
    }

    #[test]
    fn a_new_document_with_an_error_has_the_error_of_typst() {
        for text in ["#panic(\"No\")", "= One\n@nothing", "#let"] {
            let output = analyze(&Mutex::new(world()), text);

            assert!(!output.has_pages());
            assert_ne!(output.diagnostics, []);
            assert_eq!(output.diagnostics, compiled_by_typst(text).diagnostics);
        }
    }

    #[test]
    fn old_results_can_go_away_between_two_layouts_but_not_after_the_last_one() {
        let calls = |text: &str| {
            let mut world = world();
            world.set_main_text(text);
            let calls = Cell::new(0);
            assert!(compile_new(&world, || calls.set(calls.get() + 1)).is_some());
            calls.get()
        };

        assert_eq!(calls("Only words."), 0);
        assert_eq!(calls("#context counter(page).final()"), 1);
        assert_eq!(calls(NEVER_ENDS), 4);
    }

    #[test]
    fn an_edit_gives_the_same_pages_as_a_new_compilation() {
        let live = Mutex::new(world());
        let mut text = book();
        assert!(!continued(&analyze(&live, &text)));
        let long = "More words for a longer page. ".repeat(12);
        let edits = [
            ("Paper and ink", "Paper, thread and ink"),
            ("= Chapter 2 <c2>\n", "= A new title <c2>\n"),
            ("= Chapter 3 <c3>\n", "= Chapter 3 <c3>\n== A new section\n"),
            ("@c1 is on", long.as_str()),
            ("= Chapter 5 <c5>\n", ""),
        ];

        for (old, new) in edits {
            text = text.replacen(old, new, 1);
            let output = analyze(&live, &text);
            let fresh = analyze(&Mutex::new(world()), &text);

            assert!(continued(&output), "{new} started again");
            assert_eq!(output.diagnostics, fresh.diagnostics);
            assert!(pages(&output) == pages(&fresh), "{new} has other pages");
        }
    }

    #[test]
    fn an_error_is_the_error_of_a_new_compilation_and_the_next_edit_continues() {
        let live = Mutex::new(world());
        let text = book();
        let _ = analyze(&live, &text);
        let wrong = text.replacen("@c1", "@c9", 1);

        let output = analyze(&live, &wrong);

        assert!(!output.has_pages());
        assert_eq!(
            output.diagnostics,
            analyze(&Mutex::new(world()), &wrong).diagnostics
        );
        assert!(continued(&analyze(&live, &text)));
    }

    #[test]
    fn a_document_that_does_not_settle_always_starts_again() {
        let live = Mutex::new(world());
        for word in ["One.", "Two.", "Three."] {
            let text = format!("{NEVER_ENDS}{word}");

            let output = analyze(&live, &text);

            assert!(!continued(&output));
            assert_eq!(
                output.diagnostics,
                compile_beside(&{
                    let mut fresh = world();
                    fresh.set_main_text(&text);
                    fresh
                })
                .diagnostics
            );
            assert_ne!(output.diagnostics, []);
        }
    }

    #[test]
    fn a_small_edit_needs_one_layout() {
        let mut world = world();
        let text = book();
        world.set_main_text(&text);
        let earlier = compile_beside(&world).document.unwrap();
        world.set_main_text(&text.replacen("Paper", "Thread", 1));

        let first = compile_after(&world, Some(&earlier));

        assert_eq!(first.layouts, Some(1));
    }
}
