//! Send a proof to readers: a link with a name and a time, and the comment of a reader.

use std::path::Path;

use presswork_api::{Notification, NotificationKind, Proof, ProofComment, ProofNotice};
use uuid::Uuid;

use super::Course;
use super::book::{TITLE, lecture, team_book};
use crate::app::{App, Message, send};
use crate::film::{PREVIEW_PAGES, Script, Stage, Target};
use crate::film_colleague::COLLEAGUE_NAME;
use crate::film_scenes::go_to;
use crate::film_stages::{BOOK, BOOK_NAME, USER_NAME};
use crate::film_team::{MORNING, at, notification};
use crate::inbox_panel::Message as InboxMessage;
use crate::proofs_view::{Link, Message as ProofsMessage};
use crate::strip;

/// The first page of the lecture. The comment is at the number of the lecture.
const PAGE: i32 = 7;
const PLACE: (f64, f64) = (0.5, 0.21);
const PROOF: Uuid = Uuid::from_u128(72);
const NAME: &str = "First proof";
const DAYS: i32 = 14;
const WRITTEN_AT: &str = "2025-09-09T14:10:00Z";
const REMARK: &str = "Please add the date of this lecture.";

pub(super) fn stage() -> Stage {
    let text = lecture("I purpose, in return", "physical phenomena of a candle.");
    let mut stage = team_book(&format!("= {TITLE}\n\n{text}\n"), &[]);
    for message in [
        Message::Proofs(ProofsMessage::Loaded(Ok(Vec::new()))),
        Message::Inbox(InboxMessage::Loaded(Ok(Vec::new()))),
    ] {
        send(&mut stage.app, message);
    }
    stage
}

fn proof(app: &App, comments: i64) -> Proof {
    let pages = app.layout_of_the_pages().unwrap().pages.len();
    Proof {
        id: PROOF,
        project_id: BOOK,
        title: NAME.to_owned(),
        created_by: None,
        created_by_name: USER_NAME.to_owned(),
        created_at: at(MORNING),
        expires_at: at("2025-09-22T08:30:00Z"),
        open: true,
        page_count: i64::try_from(pages).unwrap(),
        comment_count: comments,
    }
}

/// The address has an invented server and an invented key.
fn make_link(app: &mut App) {
    let link = Link {
        proof: PROOF,
        address: "https://books.example/proofs/pwp_3kq8v2m7x4c9".to_owned(),
    };
    let proof = proof(app, 0);
    for message in [
        ProofsMessage::Made(Ok(link)),
        ProofsMessage::Loaded(Ok(vec![proof])),
    ] {
        send(app, Message::Proofs(message));
    }
}

fn notify(app: &mut App) {
    let place = ProofNotice {
        project_name: BOOK_NAME.to_owned(),
        proof: PROOF,
        title: NAME.to_owned(),
        page: PAGE,
    };
    let comment = Notification {
        proof: Some(place),
        ..notification(83, NotificationKind::Replied, REMARK, WRITTEN_AT)
    };
    send(app, Message::Inbox(InboxMessage::Loaded(Ok(vec![comment]))));
}

fn load_proof(app: &mut App) {
    let proof = proof(app, 1);
    send(app, Message::Proofs(ProofsMessage::Loaded(Ok(vec![proof]))));
}

fn comment() -> Message {
    let comment = ProofComment {
        id: Uuid::from_u128(84),
        page: PAGE,
        x: Some(PLACE.0),
        y: Some(PLACE.1),
        author_name: COLLEAGUE_NAME.to_owned(),
        text: REMARK.to_owned(),
        created_at: at(WRITTEN_AT),
    };
    Message::Proofs(ProofsMessage::CommentsLoaded(PROOF, Ok(vec![comment])))
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let days = course.control("proofs-open-for");
    let [title, make, copy] =
        ["proofs-title", "proofs-make", "proofs-copy"].map(|id| course.words(id));
    let remark = || Target::Words(REMARK.to_owned());
    course
        .starts_with(go_to(PAGE.try_into().unwrap()))
        .says("Click **{workspace-publish}**. The proof links are below the export profiles.")
        .clicks_on("workspace-publish")
        .says("Write a name for the proof.")
        .near([title.clone(), make.clone()])
        .clicks(Target::Field(BOOK_NAME.to_owned()))
        .with(Script::selects_all)
        .writes(NAME)
        .says("Select how long the link stays open.")
        .clicks(days)
        .chooses(DAYS)
        .says("Click **{proofs-make}**. Presswork sends the pages to the server.")
        .clicks(make.clone())
        .waits(1200)
        .with(|script| script.works(make_link))
        .near([title.clone(), copy.clone()])
        .says("Click **{proofs-copy}**, and send the link to your reader.")
        .clicks(copy)
        .says("Click **{workspace-write}**, and continue your work.")
        .far()
        .clicks_on("workspace-write")
        .says("The reader opens the link in a web browser, and writes a comment.")
        .reads()
        .waits(1500)
        .with(|script| script.works(notify))
        .says("The comment comes to your **{inbox-title}**. Open it, and click the comment.")
        .clicks_tool(strip::INBOX)
        .clicks(remark())
        .with(|script| script.works(load_proof).tell(comment()))
        .says("Click the comment in the list to see its place on the page.")
        .near([title, make, remark()])
        .clicks(remark())
        .near([Target::Id(PREVIEW_PAGES)])
        .points_at(Target::OnPages("LECTURE I".to_owned()))
}
