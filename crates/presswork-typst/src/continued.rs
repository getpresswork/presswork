use comemo::{Constraint, Track as _};
use typst::World as _;
use typst::diag::{SourceResult, Warned};
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{Output as _, StyleChain, Target, TargetElem};
use typst::introspection::Introspector;
use typst::utils::Protected;
use typst_layout::PagedDocument;

use crate::world::World;

const ATTEMPTS: usize = 3;

pub(crate) fn compile_from(
    world: &World,
    earlier: &PagedDocument,
) -> Option<(Warned<SourceResult<PagedDocument>>, usize)> {
    let world: &dyn typst::World = world;
    let world = world.track();
    let library = world.library();
    let traced = Traced::default();
    let base = StyleChain::new(&library.styles);
    let target = TargetElem::target.set(Target::Paged).wrap();
    let styles = base.chain(&target);
    let mut sink = Sink::new();
    let main = world.source(world.main()).ok()?;
    let content = typst_eval::eval(
        world,
        library,
        traced.track(),
        sink.track_mut(),
        Route::default().track(),
        &main,
    )
    .ok()?
    .content();

    let mut earlier = earlier.clone();
    for layouts in 1..=ATTEMPTS {
        let introspector: &dyn Introspector = &**earlier.introspector();
        let constraint = Constraint::new();
        let mut found = Sink::new();
        let mut engine = Engine {
            library,
            world,
            introspector: Protected::new(introspector.track_with(&constraint)),
            traced: traced.track(),
            sink: found.track_mut(),
            route: Route::default(),
        };
        let document = PagedDocument::create(&mut engine, &content, styles).ok()?;
        let introspector: &dyn Introspector = &**document.introspector();
        if constraint.validate(introspector) {
            sink.extend_from_sink(found);
            let delayed = sink.delayed();
            let compiled = Warned {
                output: Ok(document),
                warnings: sink.warnings(),
            };
            return delayed.is_empty().then_some((compiled, layouts));
        }
        earlier = document;
    }
    None
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::sync::{Arc, Mutex};

    use typst::foundations::Datetime;

    use crate::compile::{compile_after, compile_beside};
    use crate::export::{ExportSettings, Format};
    use crate::fonts::Fonts;
    use crate::job::{Output, analyze};
    use crate::world::World;

    const HEAD: &str = "#set page(width: 200pt, height: 160pt, numbering: \"1 of 1\")\n\
                        #set heading(numbering: \"1.1\")\n#outline()\n";
    const NEVER_ENDS: &str = "#let s = state(\"n\", 1)\n#context s.update(s.final() + 1)\n\
                              #context s.display()\n";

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
            format: Format::Svg,
            standards: Vec::new(),
            pixel_per_pt: 1.0,
            date: None,
        };
        let analysis = output.analysis.as_ref().unwrap();
        analysis.export(&settings).unwrap()
    }

    fn continued(output: &Output) -> bool {
        output.analysis.as_ref().unwrap().is_continued()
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
