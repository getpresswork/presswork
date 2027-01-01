//! A new project has no typesetting problem, also with a long title.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use presswork_project::{Template, TypesetSettings, template_files};
use presswork_typst::{Datetime, Fonts, Output, World, analyze};
use typst::layout::{Frame, FrameItem};

const TITLES: [&str; 6] = [
    "Ink",
    "Candle making",
    "The Chemical History of a Candle",
    "A Description of the Art of Making Paper",
    "Mechanick Exercises on the Whole Art of Printing",
    "The Printer's Grammar and a Short History of the Craft",
];

fn typeset(files: Vec<(PathBuf, String)>) -> Output {
    let today = Datetime::from_ymd(2027, 1, 1);
    let mut world = World::new(Arc::new(Fonts::embedded()), today);
    let mut main = String::new();
    for (path, text) in files {
        if path == Path::new("main.typ") {
            main = text;
        } else {
            world.set_text(&path, &text);
        }
    }
    analyze(&Mutex::new(world), &main)
}

/// The errors and the typesetting problems, in words.
fn problems(output: &Output) -> Vec<String> {
    let errors = output.diagnostics.iter().map(|error| format!("{error:?}"));
    let faults = output
        .analysis
        .iter()
        .flat_map(|analysis| analysis.quality(&TypesetSettings::default()))
        .map(|problem| format!("page {:?}: {:?}", problem.page, problem.kind));
    errors.chain(faults).collect()
}

fn has_in_one_line(frame: &Frame, words: &str) -> bool {
    frame.items().any(|(_, item)| match item {
        FrameItem::Group(group) => has_in_one_line(&group.frame, words),
        FrameItem::Text(text) => text.text.contains(words),
        _ => false,
    })
}

#[test]
fn a_new_project_has_no_typesetting_problem() {
    for template in Template::ALL {
        for title in TITLES {
            let output = typeset(template_files(template, title));

            assert_eq!(
                problems(&output),
                Vec::<String>::new(),
                "{template:?}, {title}"
            );
        }
    }
}

#[test]
fn a_word_in_a_chapter_title_stays_in_one_line() {
    let mut files = template_files(Template::Book, "Ink");
    for (_, text) in &mut files {
        *text = text.replace(
            "The first chapter",
            "A Short Introduction to Understanding Papermaking",
        );
    }

    let output = typeset(files);

    let analysis = output.analysis.as_ref().unwrap();
    let document = analysis.shared_document().unwrap();
    let title = |page: usize| has_in_one_line(&document.pages()[page].frame, "Understanding");
    assert!(title(4), "the title of the chapter");
}
