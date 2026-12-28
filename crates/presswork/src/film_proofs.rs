//! The scenes of the main part that show how the pages of the book become correct.

use std::sync::Arc;

use iced::widget::text_editor::{Action, Edit};
use presswork_api::{Revision, RevisionText};
use presswork_preview::Action as PreviewAction;
use presswork_typst::CoverField;
use uuid::Uuid;

use crate::app::{Message, Pane};
use crate::cover_dialog::Message as CoverMessage;
use crate::film::{Script, Stage, Target, scenes};
use crate::film_colleague::COLLEAGUE_NAME;
use crate::film_scenes::{
    DRAWING_PAGE, EDITOR, FIRST_LECTURE, PAGE_EDGE, TYPE, go_to, lecture_at, window, words,
    wrong_word_stage,
};
use crate::film_stages::{BOOK, book_stage, book_text, document_of};
use crate::history_view::Message as HistoryMessage;
use crate::lock_dialog::Message as LockMessage;
use crate::menu;
use crate::publish_view::Message as PublishMessage;
use crate::typeset_view::Message as TypesetMessage;
use crate::workspace::Workspace;

const CORRECTION: &str = "#text(tracking: -0.005em)[You understand now";
/// The only problem in the layout of the book.
const LOOSE_LINE: usize = 0;
const GAP_PAGE: usize = 22;
/// The way from the empty part of a page to the edge of the next page.
const NEXT_EDGE: f32 = 439.0;
const SPREAD: f32 = 290.6;
const TURN: u64 = 1000;
const FIRST_TURN: u64 = 2600;
const SECOND_TURN: u64 = 4000;
const LOCKED: &str = "7-24";
const EDITED_AFTER: &str = "which you do not see";
const EDIT: &str = " (as you can observe in the drawing)";
pub(crate) const PAGES: usize = 158;
/// These words are from the first lecture.
const BLURB: &str = "There is no better, there is no more open door by which you can enter into the \
                     study of natural philosophy, than by considering the physical phenomena of a \
                     candle.";

scenes! {
    design: design_stage, design_script;
    repair: repair_stage, repair_script;
    space: || lecture_at("There are now some other points"), space_script;
    lock: || lecture_at(EDITED_AFTER), lock_script;
    compare: || lecture_at("There are now some other points"), compare_script;
    cover: cover_stage, cover_script;
    export: || lecture_at("There are now some other points"), export_script;
    changed: wrong_word_stage, changed_pages_script;
    book: facing_stage, facing_script;
}

fn design_stage() -> Stage {
    let text = book_text("main.typ");
    let cursor = text.find("\n#set page").unwrap() + 1;
    Stage {
        pages: 24..27,
        ..book_stage("main.typ", &text, cursor)
    }
}

fn design_script() -> Script {
    Script::default()
        .tell(Message::Preview(PreviewAction::ProblemMarks))
        .tell(go_to(24))
        .tell(Message::MenuItem(menu::Item::Design))
        .moves(window(420.0, 420.0), 0)
        .scrolls(60.0, 100)
        .films()
        .wait(200)
        .moves(Target::Id("design-field-MarginOutside"), 700)
        .click()
        .selects_all()
        .wait(250)
        .types("30mm", 110)
        .wait(150)
        .moves(Target::Id("design-field-TextSize"), 600)
        .click()
        .selects_all()
        .types("10pt", 100)
        .wait(150)
        .moves(words("design-apply"), 600)
        .click()
        .wait(400)
        .leaves()
}

/// The book has a correction for this paragraph. The repair starts without it.
fn text_before_the_repair() -> (String, usize) {
    let text = book_text(FIRST_LECTURE);
    let start = text.find(CORRECTION).unwrap();
    let words = start + CORRECTION.find('[').unwrap() + 1;
    let end = words + text[words..].find("]\n\n").unwrap();
    let before = format!(
        "{}{}{}",
        &text[..start],
        &text[words..end],
        &text[end + 1..]
    );
    (before, start)
}

fn repair_stage() -> Stage {
    let (text, cursor) = text_before_the_repair();
    book_stage(FIRST_LECTURE, &text, cursor)
}

fn repair_script() -> Script {
    Script::default()
        .tell(Message::SelectWorkspace(Workspace::Typeset))
        .wait(100)
        .tell(Message::Typeset(TypesetMessage::Show(LOOSE_LINE)))
        .moves(window(250.0, 300.0), 0)
        .films()
        .wait(300)
        .moves(Target::Id("qa-repair-0"), 700)
        .click()
        .at(3200)
        .moves(words("repair-use"), 700)
        .click()
        .wait(400)
        .leaves()
}

fn space_script() -> Script {
    Script::default()
        .moves(window(985.0, 280.0), 0)
        .tell(go_to(GAP_PAGE))
        .scrolls(130.0, 100)
        .films()
        .wait(200)
        .moves(window(940.0, 390.0), 700)
        .click()
        .at(3000)
        .scrolls(NEXT_EDGE, 1500)
        .leaves()
}

fn lock_script() -> Script {
    let lock = |message| Message::Lock(message);
    Script::default()
        .tell(Message::MenuItem(menu::Item::LockPages))
        .tell(lock(LockMessage::Pages(LOCKED.to_owned())))
        .tell(lock(LockMessage::Lock))
        .tell(lock(LockMessage::Close))
        .moves(window(950.0, 400.0), 0)
        .tell(go_to(DRAWING_PAGE))
        .scrolls(PAGE_EDGE, 100)
        .leaves()
        .focus(EDITOR)
        .films()
        .wait(2000)
        .holds_pages()
        .types(EDIT, 38)
        .wait(250)
        .shows_pages()
        .at(4300)
        .moves(window(800.0, 400.0), 0)
        .moves(words("lock-undo"), 700)
        .click()
        .wait(400)
        .leaves()
}

/// The book has two older revisions on the server. They do not have the repair.
fn compare_script() -> Script {
    let first = Uuid::from_u128(60);
    let revision = |id, message: &str, at: &str| Revision {
        id,
        project_id: BOOK,
        message: message.to_owned(),
        created_by: None,
        author_name: COLLEAGUE_NAME.to_owned(),
        created_at: at.parse().unwrap(),
    };
    let revisions = vec![
        revision(first, "Second proof", "2025-09-05T15:20:00Z"),
        revision(Uuid::from_u128(61), "First proof", "2025-08-22T10:05:00Z"),
    ];
    let old = RevisionText {
        revision_id: first,
        document_id: document_of(FIRST_LECTURE),
        text: text_before_the_repair().0,
    };
    Script::default()
        .tell(Message::Pane(Pane::History))
        .tell(Message::History(HistoryMessage::Loaded(Ok(revisions))))
        .moves(window(985.0, 330.0), 0)
        .films()
        .wait(200)
        .moves(Target::Words("Second proof".to_owned()), 700)
        .click()
        .wait(150)
        .tell(Message::History(HistoryMessage::TextLoaded(Ok(old))))
        .wait(700)
        .moves(words("history-show-pages"), 700)
        .click()
        .wait(400)
        .leaves()
}

fn cover_stage() -> Stage {
    Stage {
        cover_pages: PAGES,
        ..lecture_at("There are now some other points")
    }
}

fn cover_script() -> Script {
    let subtitle = CoverMessage::Set(CoverField::Subtitle, "A course of lectures".to_owned());
    let blurb = Action::Edit(Edit::Paste(Arc::new(BLURB.to_owned())));
    Script::default()
        .tell(Message::Publish(PublishMessage::Cover))
        .tell(Message::Cover(subtitle))
        .tell(Message::Cover(CoverMessage::Blurb(blurb)))
        .tell(Message::Cover(CoverMessage::Paper(0)))
        .tell(Message::Cover(CoverMessage::Colors(1)))
        .moves(window(420.0, 300.0), 0)
        .scrolls(600.0, 100)
        .films()
        .wait(200)
        .moves(window(421.0, 390.0), 700)
        .click()
        .wait(800)
        .moves(window(343.0, 314.0), 600)
        .click()
        .wait(400)
        .leaves()
}

fn export_script() -> Script {
    Script::default()
        .tell(Message::SelectWorkspace(Workspace::Publish))
        .moves(window(700.0, 420.0), 0)
        .films()
        .wait(200)
        .moves(words("publish-export-all"), 700)
        .click()
        .wait(400)
        .leaves()
        .at(1600)
        .works(|app| app.finish_export(0, 1, false))
        .at(2500)
        .works(|app| app.finish_export(1, 2, false))
        .at(3500)
        .works(|app| app.finish_export(2, 3, false))
}

/// The print file of the book is complete. Then the page has a wrong word.
fn changed_pages_script() -> Script {
    Script::default()
        .tell(go_to(DRAWING_PAGE))
        .works(|app| app.export_now(0))
        .moves(Target::Id(EDITOR), 0)
        .scrolls(200.0, 100)
        .moves(window(640.0, 300.0), 0)
        .leaves()
        .focus(EDITOR)
        .films()
        .wait(900)
        .types("a", TYPE)
        .wait(700)
        .moves(words("workspace-publish"), 700)
        .click()
        .wait(450)
        .moves(words("publish-export-changed"), 900)
        .click()
        .wait(300)
        .works(|app| app.finish_export(0, 2, true))
        .wait(200)
        .leaves()
}

fn facing_stage() -> Stage {
    Stage {
        pages: 22..28,
        ..lecture_at("There are now some other points")
    }
}

/// The preview goes to the next pages each time that a page turns in the film.
fn facing_script() -> Script {
    Script::default()
        .tell(Message::Preview(PreviewAction::ProblemMarks))
        .moves(window(950.0, 300.0), 0)
        .tell(go_to(DRAWING_PAGE))
        .scrolls(PAGE_EDGE, 100)
        .films()
        .moves(window(877.0, 87.0), 700)
        .click()
        .wait(100)
        .moves(window(950.0, 300.0), 400)
        .at(FIRST_TURN)
        .scrolls(SPREAD, TURN)
        .at(SECOND_TURN)
        .scrolls(SPREAD, TURN)
        .leaves()
}
