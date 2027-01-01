//! Compare and restore versions: a revision, the changes after it, and the older words.

use std::path::Path;

use presswork_api::RevisionText;
use uuid::Uuid;

use super::Course;
use super::book::{first_lecture, lecture, team_book};
use crate::app::{App, Message, send};
use crate::film::{Stage, Target};
use crate::film_colleague::COLLEAGUE_NAME;
use crate::film_scenes::{EDITOR, FIRST_LECTURE, go_to};
use crate::film_stages::{USER_NAME, document_of};
use crate::film_team::{MORNING, edit_step, edit_text, revision, revisions};
use crate::history_view::Message as HistoryMessage;
use crate::strip;

/// The first page of the lecture.
const PAGE: usize = 7;
const REVISION: u128 = 62;
const MESSAGE: &str = "Third proof";
const OLD: &str = "curious";
const NEW: &str = "strange";

fn text_before() -> String {
    let text = lecture("It is a curious thing", "where the wax is melted.");
    first_lecture(&text.replacen(". A lot", ".\n\nA lot", 1))
}

pub(super) fn stage() -> Stage {
    team_book(&text_before(), &[])
}

fn list(app: &mut App) {
    let loaded = HistoryMessage::Loaded(Ok(revisions()));
    send(app, Message::History(loaded));
}

fn save(app: &mut App) {
    let saved = revision(REVISION, USER_NAME, MESSAGE, MORNING);
    send(app, Message::History(HistoryMessage::Saved(Ok(saved))));
}

fn compare(app: &mut App) {
    let text = RevisionText {
        revision_id: Uuid::from_u128(REVISION),
        document_id: document_of(FIRST_LECTURE),
        text: text_before(),
    };
    send(app, Message::History(HistoryMessage::TextLoaded(Ok(text))));
}

/// The steps are invented. The last one is the change of this video.
fn list_edits(app: &mut App) {
    let steps = vec![
        edit_step(1, 4, COLLEAGUE_NAME, "2025-09-05T11:20:00Z"),
        edit_step(5, 9, USER_NAME, "2025-09-08T08:12:00Z"),
        edit_step(10, 11, USER_NAME, "2025-09-08T08:36:00Z"),
    ];
    let before = text_before();
    let now = before.replacen(OLD, NEW, 1);
    for message in [
        Message::History(HistoryMessage::EditsLoaded(Ok(steps))),
        edit_text(9, &before),
        edit_text(11, &now),
    ] {
        send(app, message);
    }
}

fn load_earlier(app: &mut App) {
    send(
        app,
        edit_text(4, &text_before().replacen("A lot of", "Some", 1)),
    );
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let description = Target::Field(course.name("history-placeholder"));
    let [save_button, back] = ["history-save", "history-back"].map(|id| course.words(id));
    let text_and_history = || [Target::Id(EDITOR), Target::Window { x: 1.0, y: 0.5 }];
    let below = Target::Window { x: 1.0, y: 0.62 };
    let pages = [course.words("history-revision"), back.clone(), below];
    course
        .starts_with(go_to(PAGE))
        .says("Click **{pane-history}** at the right edge of the window.")
        .clicks_tool(strip::HISTORY)
        .with(|script| script.works(list))
        .says("Write a short name for a revision.")
        .near([description.clone(), save_button])
        .clicks(description)
        .writes(MESSAGE)
        .says("Click **{history-save}**. The revision keeps the text of each file.")
        .clicks_on("history-save")
        .with(|script| script.works(save))
        .says("Now change a word in the text.")
        .near(text_and_history())
        .double_clicks(Target::InText(OLD.to_owned()))
        .writes(NEW)
        .says("Click the revision to see what changed after it.")
        .clicks(Target::Words(MESSAGE.to_owned()))
        .with(|script| script.works(compare))
        .says("Click **{history-show-pages}** to compare the pages also.")
        .clicks_on("history-show-pages")
        .near(pages)
        .waits(1500)
        .says("Click **{history-back}**, and then click **{history-edits}**.")
        .clicks(back)
        .clicks_on("history-edits")
        .with(|script| script.works(list_edits))
        .says("Click **{history-earlier}** to see the text before your change.")
        .clicks_on("history-earlier")
        .with(|script| script.works(load_earlier))
        .says("Click **{history-restore}**.")
        .near(text_and_history())
        .clicks_on("history-restore")
        .says("The old words are now a suggestion, which you accept or reject.")
        .points_at(Target::InText(OLD.to_owned()))
}
