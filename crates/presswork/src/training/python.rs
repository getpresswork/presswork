//! Python tests: the first tests of a book, a page that moved, and its new measurement.
//! The recorder does not run Python. The page of each heading comes from the real pages.

use std::path::Path;

use presswork_python::{Event, Outcome, Test, new_files};
use presswork_typst::{LayoutPage, Part};
use presswork_ui::split::{Change, Extent};

use super::Course;
use super::book::{CHAPTER, MAIN, lecture, started_book};
use crate::app::{App, BRAND, Message, send};
use crate::editor_tabs::Message as TabMessage;
use crate::file_panel::Message as FilesMessage;
use crate::film::{Stage, Target};
use crate::film_scenes::{EDITOR, go_to};
use crate::outline_panel::Message as OutlineMessage;
use crate::panes::{Edge, Message as PanesMessage};
use crate::test_panel::{ADD, Message as TestMessage, RUN, Step};

const TEST_FILE: &str = "tests/test_book.py";
const HEADINGS: &str = "The headings stay on their pages";
const NEXT_CHAPTER: &str = "The second chapter";
/// The page of the next chapter at the start of the video.
const PAGE: &str = "7";
const BEFORE: &str = "Chemical History of a Candle.";
const ADDED: &str = " Each lecture is one hour long.";
const PAUSE: u64 = 350;

pub(super) fn stage() -> Stage {
    // The text fills its last page.
    let text = lecture("I purpose, in return", "various kinds.");
    let last = lecture(
        "You see, then, in the first instance",
        "of the candle cool.",
    );
    let mut stage = started_book(&format!("{text}\n\n{last}\n"));
    for message in [
        Message::Files(FilesMessage::Open(CHAPTER.into())),
        Message::Files(FilesMessage::Toggle),
        Message::Outline(OutlineMessage::Toggle),
        Message::Tabs(TabMessage::Close(MAIN.into())),
    ] {
        send(&mut stage.app, message);
    }
    stage
}

fn step(app: &mut App, run: u64, step: Step) {
    send(app, Message::Tests(TestMessage::Step(run, step)));
}

fn write_tests(app: &mut App) {
    let root = app.project_root().to_path_buf();
    std::fs::create_dir_all(root.join(TEST_FILE).parent().unwrap()).unwrap();
    for (path, text) in new_files(&root) {
        std::fs::write(root.join(path), text).unwrap();
    }
    step(app, 1, Step::Written);
}

/// The tests in the file that Presswork writes for a new book.
fn tests(app: &App) -> Vec<Test> {
    let text = std::fs::read_to_string(app.project_root().join(TEST_FILE)).unwrap();
    let names = text.lines().zip(1..).filter_map(|(line, number)| {
        let (name, _) = line.strip_prefix("def ")?.split_once('(')?;
        Some((name, number))
    });
    names
        .map(|(name, line)| Test {
            id: format!("{TEST_FILE}::{name}"),
            file: TEST_FILE.into(),
            line,
        })
        .collect()
}

fn collect<const RUN: u64>(app: &mut App) {
    let tests = tests(app);
    let first = tests[0].id.clone();
    for event in [Event::Collected { tests }, Event::Started { id: first }] {
        step(app, RUN, Step::Event(event));
    }
}

/// The words of the test about a chapter that is on a different page.
fn change(app: &App) -> Option<String> {
    let layout = app.layout_of_the_pages().unwrap();
    let is_chapter = |page: &LayoutPage| {
        page.lines
            .iter()
            .any(|line| line.part == Part::Heading && line.text == NEXT_CHAPTER)
    };
    let now = &layout
        .pages
        .iter()
        .find(|page| is_chapter(page))
        .unwrap()
        .label;
    let words =
        || format!("These measurements changed:\nheadings, {NEXT_CHAPTER}: {PAGE} -> {now}");
    (now != PAGE).then(words)
}

fn finish<const RUN: u64, const TEST: usize>(app: &mut App) {
    let tests = tests(app);
    let is_last = TEST + 1 == tests.len();
    let message = change(app)
        .filter(|_| is_last && RUN < 3)
        .unwrap_or_default();
    let has_moved = !message.is_empty();
    assert!(!is_last || has_moved == (RUN == 2), "{message}");
    let finished = Event::Finished {
        id: tests[TEST].id.clone(),
        outcome: if has_moved {
            Outcome::Failed
        } else {
            Outcome::Passed
        },
        seconds: 0.2,
        message,
        line: None,
        differs: has_moved,
        finding: None,
        page: None,
        values: Vec::new(),
    };
    step(app, RUN, Step::Event(finished));
    let next = match tests.get(TEST + 1) {
        Some(next) => Step::Event(Event::Started {
            id: next.id.clone(),
        }),
        None => Step::Ended(Ok(())),
    };
    step(app, RUN, next);
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let headings = || Target::Words(HEADINGS.to_owned());
    let [title, menu] = ["tests-title", "menu-tests"].map(|id| course.words(id));
    let example = course.words("test-example-the-pages-fill-complete-sheets");
    let side = PanesMessage(Edge::Side, Change::Drag(Extent::Pixels(300.0)));
    course
        .starts_with(go_to(5))
        .with(|script| script.tell(Message::Panes(side)))
        .says("Click **{app-title}** at the top left, and then click **{menu-tests}**.")
        .clicks(Target::Id(BRAND))
        .clicks(menu)
        .says("Click **{tests-set-up}**. Presswork writes the first tests and runs them.")
        .near([title.clone(), Target::Id(EDITOR)])
        .clicks_on("tests-set-up")
        .waits(900)
        .with(|script| {
            let script = script.works(write_tests).wait(PAUSE);
            let script = script.works(collect::<1>).wait(PAUSE);
            let script = script.works(finish::<1, 0>).wait(PAUSE);
            let script = script.works(finish::<1, 1>).wait(PAUSE);
            let script = script.works(finish::<1, 2>).wait(PAUSE);
            script.works(finish::<1, 3>)
        })
        .says("The tests measure your pages. This one looks at the page of each heading.")
        .points_at(headings())
        .says("Now add a sentence to the first chapter.")
        .near_text_and_pages()
        .clicks(Target::AfterText(BEFORE.to_owned()))
        .writes(ADDED)
        .says("Click **{tests-run}** at the top of the panel.")
        .near([title, Target::Id(EDITOR)])
        .clicks_tool(RUN)
        .with(|script| {
            let script = script.wait(PAUSE).works(collect::<2>).wait(PAUSE);
            let script = script.works(finish::<2, 0>).wait(PAUSE);
            let script = script.works(finish::<2, 1>).wait(PAUSE);
            let script = script.works(finish::<2, 2>).wait(PAUSE);
            script.works(finish::<2, 3>)
        })
        .says("A test fails, because the next chapter moved to a different page.")
        .points_at(headings())
        .says("If the new page is correct, click **{tests-save}**.")
        .clicks_on("tests-save")
        .waits(PAUSE)
        .with(|script| script.works(finish::<3, 3>))
        .says("Click **{tests-add}** to see examples of other tests.")
        .clicks_tool(ADD)
        .sees(example)
        .waits(1500)
}
