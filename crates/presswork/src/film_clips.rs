//! The short scenes of the fast part of the film. Each one shows one function.

use std::sync::Arc;

use iced::widget::text_editor;
use presswork_editor::{Action as EditorAction, CompletionEvent};
use presswork_language::{Dictionaries, Dictionary};
use presswork_preview::Action as PreviewAction;
use presswork_project::{ExportFormat, ExportProfile};
use presswork_toolchain::Version;
use presswork_typst::{CoverField, DesignField, PageLayout};

use crate::app::{App, Message, Pane};
use crate::appearance::Brightness;
use crate::cover_dialog::Message as CoverMessage;
use crate::design_dialog::Message as DesignMessage;
use crate::docs_view::Message as DocsMessage;
use crate::film::{Script, Stage, Target, film_folder, scenes};
use crate::film_proofs::PAGES;
use crate::film_scenes::{EDITOR, FIRST_LECTURE, go_to, window};
use crate::film_stages::{book_stage, book_text, changed_stage};
use crate::image_dialog::Message as ImageMessage;
use crate::math_builder::Message as MathMessage;
use crate::menu;
use crate::project_search::Message as SearchMessage;
use crate::proofreading::Message as ProofreadingMessage;
use crate::publish_view::Message as PublishMessage;
use crate::rename_dialog::Message as RenameMessage;
use crate::screens::sample_releases;
use crate::search_everywhere::Message as FindMessage;
use crate::table_builder::Message as TableMessage;
use crate::toolchain_panel::Message as ToolchainMessage;
use crate::workspace::Workspace;

const FOURTH_LECTURE: &str = "chapters/4-hydrogen.typ";
const FIFTH_LECTURE: &str = "chapters/5-the-air.typ";
const SIXTH_LECTURE: &str = "chapters/6-carbon.typ";
const AFTER_THE_TABLE: &str = "Such a thing would be absolutely impossible";
const STYLED: &str = "shewing you how flame";
/// The number that the standard for these numbers has as its example.
pub(crate) const ISBN: &str = "978-3-16-148410-0";
const LAST_ROW: &str = "    [Water], [9], [100.0],\n";

scenes! {
    tables: tables_stage, tables_script;
    equations: equations_stage, equations_script;
    images: images_stage, images_script;
    search: || first_lecture("There are now some other points"), search_script;
    replace: || first_lecture("shewn by Hooke"), replace_script;
    spelling: spelling_stage, spelling_script;
    formatter: formatter_stage, formatter_script;
    linter: linter_stage, linter_script;
    style: style_stage, style_script;
    hints: hints_stage, hints_script;
    cursors: cursors_stage, cursors_script;
    rename: rename_stage, rename_script;
    focus: || first_lecture("There are now some other points"), focus_script;
    guides: || first_lecture("There are now some other points"), guides_script;
    reference: || first_lecture("There are now some other points"), reference_script;
    heads: heads_stage, heads_script;
    preflight: preflight_stage, preflight_script;
    versions: || first_lecture("There are now some other points"), versions_script;
    profiles: || first_lecture("There are now some other points"), profiles_script;
    barcode: barcode_stage, barcode_script;
    thumbnails: || first_lecture("There are now some other points"), thumbnails_script;
    dark: || first_lecture("There are now some other points"), dark_script;
}

/// A file of the book with the cursor before a phrase.
fn stage_before(file: &str, text: &str, phrase: &str) -> Stage {
    book_stage(file, text, text.find(phrase).unwrap())
}

fn first_lecture(phrase: &str) -> Stage {
    stage_before(FIRST_LECTURE, &book_text(FIRST_LECTURE), phrase)
}

pub(crate) fn prepared(messages: impl IntoIterator<Item = Message>) -> Script {
    messages.into_iter().fold(Script::default(), Script::tell)
}

fn tables_stage() -> Stage {
    let text = book_text(FOURTH_LECTURE)
        .replacen(LAST_ROW, "", 1)
        .replace("    table.hline(stroke: 0.4pt),\n", "");
    stage_before(FOURTH_LECTURE, &text, "[Hydrogen]")
}

fn tables_script() -> Script {
    let cell =
        |column, words: &str| Message::Table(TableMessage::Cell(3, column, words.to_owned()));
    prepared([
        go_to(81),
        Message::MenuItem(menu::Item::Table),
        Message::Table(TableMessage::AddRow),
        cell(0, "Water"),
        cell(1, "9"),
    ])
    .films()
    .wait(150)
    .tell(cell(2, "1"))
    .wait(90)
    .tell(cell(2, "10"))
    .wait(90)
    .tell(cell(2, "100"))
    .wait(90)
    .tell(cell(2, "100.0"))
    .wait(330)
    .tell(Message::Table(TableMessage::Save))
}

fn equations_stage() -> Stage {
    let text = book_text(SIXTH_LECTURE).replacen(" = 22 \"carbonic acid\"", " =", 1);
    stage_before(SIXTH_LECTURE, &text, "\"carbon\"")
}

fn write_equation(words: &str) -> Message {
    let paste = text_editor::Edit::Paste(Arc::new(words.to_owned()));
    Message::Math(MathMessage::Edit(text_editor::Action::Edit(paste)))
}

fn equations_script() -> Script {
    let end = text_editor::Action::Move(text_editor::Motion::DocumentEnd);
    prepared([
        go_to(118),
        Message::MenuItem(menu::Item::Math),
        Message::Math(MathMessage::Edit(end)),
        write_equation(" "),
    ])
    .films()
    .wait(100)
    .tell(write_equation("22"))
    .wait(150)
    .tell(write_equation(" \"carbonic acid\""))
    .wait(250)
    .tell(Message::Math(MathMessage::Save))
}

fn images_stage() -> Stage {
    let text = book_text(FIRST_LECTURE).replacen("#plate(5)", "#plate(5) ", 1);
    let place = text.find("#plate(5) ").unwrap();
    let text = text.replacen("#plate(5) ", "", 1);
    book_stage(FIRST_LECTURE, &text, place)
}

fn images_script() -> Script {
    let plate = film_folder().join("book/figures/fig-05.png");
    let caption = "The flame goes down into the chimney";
    prepared([
        go_to(25),
        Message::Image(ImageMessage::Picked(Some(plate))),
        Message::Image(ImageMessage::Alt(caption.to_owned())),
        Message::Image(ImageMessage::Caption(caption.to_owned())),
    ])
    .films()
    .wait(500)
    .tell(Message::Image(ImageMessage::Insert))
}

fn search_script() -> Script {
    let query = |words: &str| Message::Search(FindMessage::Query(words.to_owned()));
    prepared([go_to(21), Message::MenuItem(menu::Item::Search)])
        .films()
        .wait(200)
        .tell(query("c"))
        .wait(110)
        .tell(query("ca"))
        .wait(110)
        .tell(query("car"))
        .wait(110)
        .tell(query("carb"))
        .wait(110)
        .tell(query("carbo"))
        .wait(110)
        .tell(query("carbon"))
}

fn replace_script() -> Script {
    prepared([
        go_to(24),
        Message::ProjectSearch(SearchMessage::Toggle),
        Message::ProjectSearch(SearchMessage::Query("shewn".to_owned())),
        Message::ProjectSearch(SearchMessage::Replacement("shown".to_owned())),
    ])
    .films()
    .wait(600)
    .tell(Message::ProjectSearch(SearchMessage::ReplaceAll))
}

const WRONG: &str = "candel";

fn spelling_stage() -> Stage {
    let text = book_text(FIRST_LECTURE);
    let sentence = "is not a candle flame";
    let wrong = sentence.replace("candle", WRONG);
    let text = text.replacen(sentence, &wrong, 1);
    stage_before(FIRST_LECTURE, &text, WRONG)
}

/// A dictionary with all words of the chapter except the wrong one.
fn dictionaries() -> Arc<Dictionaries> {
    let text = book_text(FIRST_LECTURE);
    let mut words: Vec<&str> = text
        .split(|letter: char| !letter.is_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    words.sort_unstable();
    words.dedup();
    let list = format!("{}\n{}\n", words.len(), words.join("\n"));
    let dictionary = Dictionary::new(b"SET UTF-8\nTRY candle\n", list.as_bytes()).unwrap();
    let mut dictionaries = Dictionaries::default();
    dictionaries.insert("en-GB", dictionary);
    Arc::new(dictionaries)
}

fn spelling_script() -> Script {
    prepared([
        go_to(25),
        Message::Proofreading(ProofreadingMessage::Loaded(dictionaries())),
    ])
    .works(App::proofread_now)
    .works(App::correct_now)
    .focus(EDITOR)
    .films()
    .wait(500)
    .tell(Message::Complete(CompletionEvent::Accept))
}

fn formatter_stage() -> Stage {
    let text = book_text(FOURTH_LECTURE);
    let start = text.find("#figure(\n  table(").unwrap();
    let end = text.find("<water>").unwrap();
    let table: Vec<&str> = text[start..end].lines().map(str::trim).collect();
    let table = table.join("\n").replace(", ", ",");
    let messy = format!("{}{table} {}", &text[..start], &text[end..]);
    stage_before(FOURTH_LECTURE, &messy, "#figure(\ntable(")
}

fn formatter_script() -> Script {
    prepared([go_to(81)])
        .moves(Target::Id(EDITOR), 0)
        .scrolls(280.0, 100)
        .leaves()
        .focus(EDITOR)
        .films()
        .wait(450)
        .tell(Message::MenuItem(menu::Item::Format))
}

fn linter_stage() -> Stage {
    let text = book_text(FIRST_LECTURE);
    let text = text.replacen(
        "another substance#footnote",
        "another substance #footnote",
        1,
    );
    let place = text.find("another substance #footnote").unwrap() + "another substance".len();
    book_stage(FIRST_LECTURE, &text, place)
}

fn linter_script() -> Script {
    prepared([go_to(25)])
        .works(App::proofread_now)
        .tell(Message::Complete(CompletionEvent::Correct))
        .focus(EDITOR)
        .films()
        .wait(500)
        .tell(Message::Complete(CompletionEvent::Accept))
}

fn guides_script() -> Script {
    prepared([
        go_to(21),
        Message::Preview(PreviewAction::Spreads),
        go_to(24),
    ])
    .films()
    .wait(500)
    .tell(Message::Preview(PreviewAction::Guides))
}

fn hints_stage() -> Stage {
    let text = book_text(FIRST_LECTURE);
    let call = text.find("image(\"../figures/fig-03.png\"").unwrap();
    let last = "a drawing by Hooke],";
    let place = call + text[call..].find(last).unwrap() + last.len();
    book_stage(FIRST_LECTURE, &text, place)
}

fn hints_script() -> Script {
    prepared([go_to(23)])
        .works(|app| app.help_now(false, true))
        .focus(EDITOR)
        .films()
        .wait(150)
        .types(" gap: ", 60)
        .tell(Message::Editor(EditorAction::Insert("1em".to_owned())))
}

fn reference_script() -> Script {
    prepared([
        go_to(24),
        Message::Pane(Pane::Docs),
        Message::Docs(DocsMessage::Contents),
    ])
    .films()
    .wait(250)
    .tell(Message::Docs(DocsMessage::Open("figure".to_owned())))
}

fn thumbnails_script() -> Script {
    prepared([go_to(24)])
        .moves(window(900.0, 420.0), 0)
        .films()
        .wait(300)
        .tell(Message::Preview(PreviewAction::Thumbnails))
        .moves(window(795.0, 430.0), 500)
        .click()
}

fn dark_script() -> Script {
    let dark = menu::Item::Brightness(Brightness::Dark);
    prepared([go_to(24)])
        .films()
        .wait(300)
        .tell(Message::MenuItem(dark))
}

/// The house style asks for the modern form of a word.
fn style_stage() -> Stage {
    let rules = "[[rule]]\ntext = \"shewing\"\nreplacement = \"showing\"\n\
                 message = \"Use the modern spelling.\"\n";
    let text = book_text(FIRST_LECTURE);
    let place = text.find(STYLED).unwrap() + 2;
    changed_stage(
        &[
            (FIRST_LECTURE, text),
            ("presswork-style.toml", rules.to_owned()),
        ],
        place,
        &[],
    )
}

fn style_script() -> Script {
    prepared([go_to(25)])
        .works(App::proofread_now)
        .tell(Message::Complete(CompletionEvent::Correct))
        .focus(EDITOR)
        .films()
        .wait(500)
        .tell(Message::Complete(CompletionEvent::Accept))
}

fn cursors_stage() -> Stage {
    let text = book_text(FIFTH_LECTURE);
    stage_before(FIFTH_LECTURE, &text, "grains], [1⁄12")
}

/// The word is in five lines of a table.
fn cursors_script() -> Script {
    let next = || Message::Editor(EditorAction::SelectNext);
    prepared([go_to(100), next()])
        .focus(EDITOR)
        .films()
        .wait(150)
        .tell(next())
        .wait(90)
        .tell(next())
        .wait(90)
        .tell(next())
        .wait(90)
        .tell(next())
        .wait(250)
        .types("gr", 90)
}

fn rename_stage() -> Stage {
    let text = book_text(FOURTH_LECTURE).replacen(
        AFTER_THE_TABLE,
        &format!("See @water. {AFTER_THE_TABLE}"),
        1,
    );
    stage_before(FOURTH_LECTURE, &text, "water>")
}

fn rename_script() -> Script {
    let name = |words: &str| Message::Rename(RenameMessage::Name(words.to_owned()));
    prepared([go_to(81), Message::MenuItem(menu::Item::RenameLabel)])
        .films()
        .wait(60)
        .tell(name("water-w"))
        .wait(50)
        .tell(name("water-wei"))
        .wait(50)
        .tell(name("water-weigh"))
        .wait(50)
        .tell(name("water-weights"))
        .wait(200)
        .tell(Message::Rename(RenameMessage::Save))
}

fn focus_script() -> Script {
    prepared([go_to(23)])
        .focus(EDITOR)
        .films()
        .wait(450)
        .tell(Message::MenuItem(menu::Item::Focus))
}

/// The book has its own running heads. This one starts without them.
fn heads_stage() -> Stage {
    let design = book_text("design.typ").replacen("header: running-head, ", "", 1);
    let main = book_text("main.typ");
    let cursor = main.find("\n#set page").unwrap() + 1;
    changed_stage(&[("main.typ", main), ("design.typ", design)], cursor, &[])
}

fn heads_script() -> Script {
    prepared([go_to(24), Message::MenuItem(menu::Item::Design)])
        .films()
        .wait(300)
        .tell(Message::Design(DesignMessage::Set(
            DesignField::RunningHead,
            "chapter".to_owned(),
        )))
        .wait(400)
        .tell(Message::Design(DesignMessage::Apply))
}

/// The printer asks for a finer picture than the old engravings give.
fn preflight_stage() -> Stage {
    let manifest = book_text("presswork.toml").replacen(
        "standards = [\"a-2b\"]",
        "standards = [\"a-2b\"]\nimage-ppi = 600",
        1,
    );
    let text = book_text(FIRST_LECTURE);
    let cursor = text.find("There are now some other points").unwrap();
    changed_stage(
        &[(FIRST_LECTURE, text), ("presswork.toml", manifest)],
        cursor,
        &[],
    )
}

/// The pointer is on the engraving, and the check starts. The words for a mark come
/// after a time of the real clock, so the recorder stops for this time.
fn preflight_script() -> Script {
    prepared([go_to(25), Message::Preview(PreviewAction::ProblemMarks)])
        .moves(window(960.0, 420.0), 0)
        .scrolls(150.0, 100)
        .moves(window(960.0, 300.0), 0)
        .wait(100)
        .films()
        .wait(400)
        .tell(Message::Preview(PreviewAction::ProblemMarks))
        .wait(200)
        .shows_tip()
}

fn versions_script() -> Script {
    let own = Version::new(0, 15, 1);
    prepared([
        go_to(23),
        Message::Toolchains(ToolchainMessage::Toggle),
        Message::Toolchains(ToolchainMessage::Loaded(Ok(sample_releases()))),
    ])
    .films()
    .wait(500)
    .tell(Message::Toolchains(ToolchainMessage::Use(
        own,
        PageLayout::Official,
    )))
}

fn profiles_script() -> Script {
    let screen = ExportProfile {
        standards: vec!["ua-1".to_owned()],
        output: Some("out/candle-screen.pdf".into()),
        ..ExportProfile::named("Screen", ExportFormat::Pdf)
    };
    prepared([Message::SelectWorkspace(Workspace::Publish)])
        .films()
        .wait(500)
        .tell(Message::Publish(PublishMessage::AddProfile(Box::new(
            screen,
        ))))
}

fn barcode_stage() -> Stage {
    Stage {
        cover_pages: PAGES,
        ..first_lecture("There are now some other points")
    }
}

fn barcode_script() -> Script {
    let isbn = Message::Cover(CoverMessage::Set(CoverField::Isbn, ISBN.to_owned()));
    prepared([Message::Publish(PublishMessage::Cover)])
        .films()
        .wait(450)
        .tell(isbn)
}
