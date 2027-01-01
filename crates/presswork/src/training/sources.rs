//! Sources and citations: a work from its number, a citation, and the list of works.

use std::path::Path;

use presswork_api::{Edition, NewWork, Work};
use presswork_library::Identifier;
use uuid::Uuid;

use super::Course;
use super::book::{first_lecture, lecture, team_book};
use crate::app::{App, Message, send};
use crate::film::{Stage, Target};
use crate::film_scenes::go_to;
use crate::film_stages::TEAM;
use crate::library_view::{Imported, Message as LibraryMessage};

/// The first page of the lecture.
const PAGE: usize = 7;
const CITED: &str = "the Davy-lamp";
const DOI: &str = "10.1098/rspl.1815.0052";
/// The answer of doi.org for this number, without its address and its ISSN.
const ANSWER: &str = "@article{Davy_1833, title={Some researches on flame}, \
    DOI={10.1098/rspl.1815.0052}, number={2}, journal={Abstracts of the Papers Printed in the \
    Philosophical Transactions of the Royal Society of London}, publisher={The Royal Society}, \
    author={Davy, Humphry}, year={1833}, month=Dec, pages={59–61} }";
const KEY: &str = "davy-1833";
const WORK: &str = "Some researches on flame";

/// The library has no works.
pub(super) fn stage() -> Stage {
    let miners = lecture(
        "They are, or were, the candles used by the miners",
        "in coal mines.",
    );
    let lamps = lecture(
        "They have been replaced since then",
        "safety-lamps of various kinds.",
    );
    let mut stage = team_book(&first_lecture(&format!("{miners} {lamps}")), &[]);
    send(
        &mut stage.app,
        Message::Library(LibraryMessage::Loaded(Ok(Vec::new()))),
    );
    stage
}

fn added(new: &NewWork) -> Work {
    Work {
        id: Uuid::from_u128(30),
        organization_id: TEAM,
        key: new.key.clone(),
        title: new.title.clone(),
        creators: new.creators.clone(),
        entry: new.entry.clone(),
        editions: vec![Edition {
            id: Uuid::from_u128(31),
            year: new.edition.year,
            publisher: new.edition.publisher.clone(),
            language: new.edition.language.clone(),
            translators: new.edition.translators.clone(),
            standard: true,
            corrections: Vec::new(),
            file: None,
        }],
    }
}

/// The service gives the work, and the server of the team keeps it.
fn answer(app: &mut App) {
    let new = Identifier::parse(DOI)
        .unwrap()
        .read(ANSWER)
        .unwrap()
        .unwrap();
    let kept = Imported {
        added: vec![added(&new)],
        ..Imported::default()
    };
    for message in [
        LibraryMessage::LookedUp(Ok(Box::new(new))),
        LibraryMessage::Imported(kept),
    ] {
        send(app, Message::Library(message));
    }
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let list = [
        course.words("library-empty"),
        Target::Id("library-add-source"),
    ];
    let form = ["library-lookup-title", "library-lookup-add"].map(|id| course.words(id));
    let work = ["library-form-key", "library-cite-work", "library-add-file"];
    let work = work.map(|id| course.words(id));
    course
        .starts_with(go_to(PAGE))
        .says("Click the text where the citation goes, and write a space.")
        .near_text_and_pages()
        .clicks(Target::AfterText(CITED.to_owned()))
        .writes(" ")
        .says("Click **{workspace-research}**. It shows the library of your team.")
        .far()
        .clicks_on("workspace-research")
        .near(list)
        .says("Click **{library-add-source}**, and select **{library-lookup}**.")
        .clicks_tool("library-add-source")
        .clicks_on("library-lookup")
        .near(form)
        .says("Write the DOI of an article, or the ISBN of a book.")
        .writes(DOI)
        .says("Click **{library-lookup-add}**.")
        .clicks_on("library-lookup-add")
        .waits(1500)
        .with(|script| script.works(answer))
        .near(work)
        .waits(1000)
        .sees(Target::Words(WORK.to_owned()))
        .says("Click **{library-cite-work}**. Presswork writes the citation in your text.")
        .clicks_on("library-cite-work")
        .near_text_and_pages()
        .waits(1500)
        .sees(Target::InText(format!("@{KEY}")))
        .says("The page shows the number of the source.")
        .near_pages()
        .points_at(Target::OnPages("[1]".to_owned()))
        .says("Click **Works**. This page has the list of your sources.")
        .far()
        .clicks(Target::Words("Works".to_owned()))
        .near_pages()
        .points_at(Target::OnPages(WORK.to_owned()))
}
