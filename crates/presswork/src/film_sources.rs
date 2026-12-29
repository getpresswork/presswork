//! The scenes about the library and the sources of the book.

use presswork_api::{
    Annotation, Edition, LabelStyle, NewEdition, NewWork, PageArea, QuotationCheck, QuotationState,
    SearchHit, Work,
};
use uuid::Uuid;

use crate::app::{App, Message, send};
use crate::film::{Script, Stage, scenes};
use crate::film_scenes::{DRAWING_PAGE, FIRST_LECTURE, go_to, lecture_at, window, words};
use crate::film_stages::{
    EDITION, TEAM, USER, USER_NAME, book_stage, book_text, open_source, source_messages,
    source_page, works,
};
use crate::library_forms::LOOKUP_INPUT;
use crate::library_view::{Imported, Message as LibraryMessage, Part, SEARCH_INPUT};
use crate::pdf_notes::{Message as NotesMessage, NOTE_FIELD};
use crate::pdf_view::Message as ReaderMessage;
use crate::quotation_view::Message as QuotationMessage;
use crate::workspace::Workspace;

const PLACE: &str = "There are now some other points";
const MICROGRAPHIA: Uuid = Uuid::from_u128(21);
const DAVY: Uuid = Uuid::from_u128(22);
const LAVOISIER: Uuid = Uuid::from_u128(24);
const NOTE: Uuid = Uuid::from_u128(70);
/// The work of this number is in the public domain, and doi.org gives these data.
const DOI: &str = "10.1098/rstl.1817.0009";
const DAVY_TITLE: &str =
    "Some new experiments and observations on the combustion of gaseous mixtures";
const QUOTED_AFTER: &str = "Hooke, when he made his investigations";
/// The first quotation has different words, and the second one has a wrong page.
const QUOTATIONS: [(&str, &str); 3] = [
    (
        "nothing else but a mixture of Air, and sulphureous parts of combustible bodies",
        "p. 105",
    ),
    ("in the middle of the flame of the Candle", "p. 128"),
    ("that shining transient body which we call Flame", "p. 105"),
];
const MARKED: &str = "nothing else but a mixture of Air";
const REMARK: &str = "For the first lecture";
const FLAME: &str = "nothing else but a mixture of Air, and volatil sulphureous parts of dissoluble \
                     or combustible bodies";

scenes! {
    find: find_stage, find_script;
    check: check_stage, check_script;
    doi: || lecture_at(PLACE), doi_script;
    import: || lecture_at(PLACE), import_script;
    highlight: reader_stage, highlight_script;
    numbers: || lecture_at(PLACE), numbers_script;
    transcribe: transcribe_stage, transcribe_script;
    infile: reader_stage, infile_script;
}

fn library(message: LibraryMessage) -> Message {
    Message::Library(message)
}

/// The library of the team is open in the Research workspace.
fn research() -> Script {
    Script::default()
        .tell(library(LibraryMessage::Loaded(Ok(works()))))
        .tell(Message::SelectWorkspace(Workspace::Research))
}

/// The citation goes after a space, and the sentence ends after it.
fn find_stage() -> Stage {
    let before = format!("{QUOTED_AFTER} ");
    let text = book_text(FIRST_LECTURE).replacen(QUOTED_AFTER, &before, 1);
    let place = text.find(&before).unwrap() + before.len();
    book_stage(FIRST_LECTURE, &text, place)
}

fn found(work: &Work, page: u32, snippet: &str) -> SearchHit {
    SearchHit {
        work_id: work.id,
        edition_id: work.editions[0].id,
        key: work.key.clone(),
        title: work.title.clone(),
        page,
        label: page.to_string(),
        snippet: snippet.to_owned(),
        standard: true,
    }
}

fn find_script() -> Script {
    let mut library_works = works();
    library_works.push(work(
        LAVOISIER,
        "lavoisier-1790",
        "Elements of Chemistry",
        "Lavoisier, Antoine",
        1790,
    ));
    let (hooke, lavoisier) = (&library_works[0], &library_works[1]);
    let hits = vec![
        found(
            hooke,
            105,
            "that shining transient body which we call Flame, is nothing else but a mixture of Air",
        ),
        found(
            lavoisier,
            58,
            "The combustion was extremely rapid, accompanied with a bright flame, and much heat",
        ),
        found(
            hooke,
            129,
            "in the middle of the flame of the Candle, neer the top of the snuff, the fire or \
             dissolving principle is nothing neer so strong",
        ),
    ];
    Script::default()
        .tell(go_to(DRAWING_PAGE))
        .wait(100)
        .tell(library(LibraryMessage::Loaded(Ok(library_works))))
        .tell(Message::SelectWorkspace(Workspace::Research))
        .tell(library(LibraryMessage::Select(MICROGRAPHIA)))
        .tell(library(LibraryMessage::Show(Part::Pages)))
        .focus(SEARCH_INPUT)
        .films()
        .wait(900)
        .types("flame", 110)
        .wait(150)
        .tell(library(LibraryMessage::Search))
        .wait(150)
        .tell(library(LibraryMessage::Found(Ok(hits))))
        .moves(window(330.0, 330.0), 0)
        .wait(500)
        .moves(words("library-cite"), 800)
        .wait(150)
        .holds_pages()
        .click()
        .leaves()
        .at(4500)
        .shows_pages()
}

fn check_stage() -> Stage {
    let notes: Vec<_> = QUOTATIONS
        .iter()
        .map(|(words, page)| format!("#footnote[#quote(\"{words}\") @micrographia[{page}].]"))
        .collect();
    let quoted = format!("{QUOTED_AFTER}{}", notes.join(""));
    let text = book_text(FIRST_LECTURE).replacen(QUOTED_AFTER, &quoted, 1);
    book_stage(FIRST_LECTURE, &text, text.find(PLACE).unwrap())
}

/// The server compares the quotations with the pages. This answer is the correct one.
fn answer_the_check(app: &mut App) {
    let check = |state, page: u32, text: Option<&str>| QuotationCheck {
        state,
        edition_id: Some(EDITION),
        page: Some(page),
        label: Some(page.to_string()),
        text: text.map(str::to_owned),
    };
    let checks = vec![
        check(QuotationState::OtherWords, 105, Some(FLAME)),
        check(QuotationState::OtherPage, 129, None),
        check(QuotationState::Correct, 105, None),
    ];
    for run in 1..5 {
        let checked = QuotationMessage::Checked(run, Ok(checks.clone()));
        send(app, library(LibraryMessage::Quotations(checked)));
    }
}

fn check_script() -> Script {
    research()
        .moves(window(300.0, 420.0), 0)
        .films()
        .moves(words("library-quotations"), 900)
        .click()
        .wait(450)
        .works(answer_the_check)
        .wait(500)
        .moves(window(240.0, 170.0), 700)
        .click()
        .wait(500)
        .leaves()
}

fn doi_script() -> Script {
    let found = NewWork {
        key: "davy-1817".to_owned(),
        title: DAVY_TITLE.to_owned(),
        creators: vec!["Davy, Humphry".to_owned()],
        edition: NewEdition {
            year: Some(1817),
            ..NewEdition::default()
        },
        entry: String::new(),
    };
    research()
        .tell(library(LibraryMessage::OpenLookup))
        .focus(LOOKUP_INPUT)
        .films()
        .types(DOI, 36)
        .wait(180)
        .tell(library(LibraryMessage::LookUp))
        .wait(300)
        .tell(library(LibraryMessage::LookedUp(Ok(Box::new(found)))))
        .tell(library(LibraryMessage::Imported(imported(vec![davy()], 0))))
        .tell(library(LibraryMessage::Select(DAVY)))
}

fn work(id: Uuid, key: &str, title: &str, creator: &str, year: i32) -> Work {
    Work {
        id,
        organization_id: TEAM,
        key: key.to_owned(),
        title: title.to_owned(),
        creators: vec![creator.to_owned()],
        entry: String::new(),
        editions: vec![Edition {
            id: Uuid::from_u128(id.as_u128() + 100),
            year: Some(year),
            publisher: String::new(),
            language: String::new(),
            translators: Vec::new(),
            standard: true,
            corrections: Vec::new(),
            file: None,
        }],
    }
}

fn davy() -> Work {
    work(DAVY, "davy-1817", DAVY_TITLE, "Davy, Humphry", 1817)
}

fn imported(added: Vec<Work>, skipped: usize) -> Imported {
    Imported {
        added,
        skipped,
        unread: Vec::new(),
        problem: None,
    }
}

/// These are real books. They come from an invented file.
fn import_script() -> Script {
    let books = [
        (
            "boyle-1660",
            "New Experiments Physico-Mechanicall",
            "Boyle, Robert",
            1660,
        ),
        (
            "lavoisier-1789",
            "Traité élémentaire de chimie",
            "Lavoisier, Antoine",
            1789,
        ),
        (
            "priestley-1774",
            "Experiments and Observations on Different Kinds of Air",
            "Priestley, Joseph",
            1774,
        ),
        (
            "davy-1812",
            "Elements of Chemical Philosophy",
            "Davy, Humphry",
            1812,
        ),
        (
            "faraday-1827",
            "Chemical Manipulation",
            "Faraday, Michael",
            1827,
        ),
    ];
    let added = (30..)
        .zip(books)
        .map(|(id, (key, title, creator, year))| {
            work(Uuid::from_u128(id), key, title, creator, year)
        })
        .collect();
    research()
        .tell(library(LibraryMessage::Select(MICROGRAPHIA)))
        .films()
        .wait(700)
        .tell(library(LibraryMessage::Imported(imported(added, 1))))
}

fn reader_stage() -> Stage {
    let mut stage = lecture_at(PLACE);
    open_source(&mut stage.app);
    stage
}

/// The PDF file fills the Research workspace.
fn reader() -> Script {
    let [opened, _] = source_messages();
    Script::default()
        .tell(Message::SelectWorkspace(Workspace::Research))
        .tell(opened)
}

fn on_the_file(message: ReaderMessage) -> Message {
    library(LibraryMessage::Reader(EDITION, message))
}

/// The server keeps the mark and gives it back.
fn mark_the_words(app: &mut App) {
    let text = source_page();
    let (from, to) = text.find(MARKED)[0];
    let areas = text.areas(from, to).into_iter().map(|area| PageArea {
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height,
    });
    let note = Annotation {
        id: NOTE,
        edition_id: EDITION,
        page: 1,
        areas: areas.collect(),
        quote: MARKED.to_owned(),
        note: String::new(),
        shared: false,
        own: true,
        author_id: Some(USER),
        author_name: USER_NAME.to_owned(),
        created_at: jiff::Timestamp::UNIX_EPOCH,
        replies: Vec::new(),
    };
    let added = ReaderMessage::Notes(NotesMessage::Added(Ok(note), true));
    send(app, on_the_file(added));
}

fn highlight_script() -> Script {
    reader()
        .tell(on_the_file(ReaderMessage::Notes(NotesMessage::Toggle)))
        .moves(window(600.0, 300.0), 0)
        .films()
        .wait(400)
        .works(mark_the_words)
        .wait(500)
        .tell(on_the_file(ReaderMessage::Notes(NotesMessage::Edit(NOTE))))
        .focus(NOTE_FIELD)
        .types(REMARK, 45)
}

fn numbers_script() -> Script {
    let start = [
        LibraryMessage::Select(MICROGRAPHIA),
        LibraryMessage::EditPageMap(EDITION),
        LibraryMessage::CorrectionPage("37".to_owned()),
        LibraryMessage::CorrectionStart("1".to_owned()),
        LibraryMessage::CorrectionStyle(LabelStyle::Arabic),
    ];
    start
        .into_iter()
        .fold(research(), |script, message| script.tell(library(message)))
        .films()
        .wait(700)
        .tell(library(LibraryMessage::AddCorrection))
}

fn transcribe_stage() -> Stage {
    let before = format!("{QUOTED_AFTER}, wrote that flame is ");
    let text = book_text(FIRST_LECTURE).replacen(QUOTED_AFTER, &before, 1);
    let mut stage = book_stage(
        FIRST_LECTURE,
        &text,
        text.find(&before).unwrap() + before.len(),
    );
    open_source(&mut stage.app);
    stage
}

fn transcribe_script() -> Script {
    let [opened, beside] = source_messages();
    Script::default()
        .tell(go_to(DRAWING_PAGE))
        .tell(opened)
        .tell(beside)
        .moves(window(924.0, 356.0), 0)
        .press()
        .moves(window(835.0, 386.0), 200)
        .release()
        .films()
        .moves(words("reader-insert"), 600)
        .click()
}

/// The file is beside the text.
fn infile_script() -> Script {
    let [opened, beside] = source_messages();
    let query = |words: &str| on_the_file(ReaderMessage::Query(words.to_owned()));
    Script::default()
        .tell(opened)
        .tell(beside)
        .films()
        .wait(250)
        .tell(query("mix"))
        .wait(150)
        .tell(query("mixture"))
        .wait(150)
        .tell(query("mixture of Air"))
        .wait(250)
        .tell(on_the_file(ReaderMessage::Find))
}
