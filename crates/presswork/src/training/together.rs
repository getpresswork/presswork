//! Write with other people: the words of a second person, suggestions, and a ticket.

use std::path::Path;

use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};

use super::Course;
use super::book::{TITLE, lecture, team_book};
use crate::app::{Message, send};
use crate::film::{PREVIEW_PAGES, Stage, Target};
use crate::film_colleague::{COLLEAGUE_NAME, Errand};
use crate::film_scenes::{EDITOR, go_to};
use crate::film_stages::suggestions_for;
use crate::ticket_panel::Message as TicketMessage;

/// The first page of the lecture.
const PAGE: usize = 7;
const WRITTEN_AFTER: &str = "various characters of these candles,";
const WRITTEN: &str = " you see these which I hold in my hand.";
const OLD: &str = "commonly";
const NEW: &str = "usually";
const REPLACED: &str = "an accumulation";
const SUGGESTED: &str = "a layer";
const ASKED: &str = "dips";
const QUESTION: &str = "Is this word clear?";
const ANSWER: &str = "Yes. The next sentence explains it.";

pub(super) fn stage() -> Stage {
    let text = lecture("But we must speak of candles", WRITTEN_AFTER);
    let text = text.replacen(". In order that", ".\n\nIn order that", 1);
    let text = format!("= {TITLE}\n\n{text}\n");
    let (text, _, suggestions) = suggestions_for(&text, REPLACED, SUGGESTED);
    let mut stage = team_book(&text, &suggestions);
    let no_tickets = TicketMessage::Loaded(Ok(Vec::new()));
    send(&mut stage.app, Message::Tickets(no_tickets));
    stage
}

fn comment(texts: &'static [&'static str]) -> Errand {
    Errand::Comment {
        after: "called ",
        words: ASKED,
        texts,
    }
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let [cut, ticket, tickets] =
        ["text-menu-cut", "text-menu-ticket", "tickets-title"].map(|id| course.words(id));
    let start_of_lines = Target::In {
        id: EDITOR,
        x: 0.0,
        y: 0.5,
    };
    let end_of_pages = Target::In {
        id: PREVIEW_PAGES,
        x: 1.0,
        y: 0.5,
    };
    course
        .starts_with(go_to(PAGE))
        .with(|script| script.colleague_stands_after(WRITTEN_AFTER))
        .says(&format!(
            "**{COLLEAGUE_NAME}** writes in the same file. Each word shows at once."
        ))
        .near_text_and_pages()
        .reads()
        .with(|script| script.colleague_types(WRITTEN, 80))
        .says("Click **{suggest-toggle}**. Your changes are then only suggestions.")
        .far()
        .clicks_on("suggest-toggle")
        .says("Click a word two times, and write a different word.")
        .near_text_and_pages()
        .double_clicks(Target::InText(OLD.to_owned()))
        .writes(NEW)
        .says("Click a suggestion of a different person, and push [Ctrl+.].")
        .clicks(Target::InText(SUGGESTED.to_owned()))
        .pushes(Key::Character(".".into()), Modifiers::COMMAND)
        .says("**{suggestion-accept}** is the first choice. Push [Enter].")
        .pushes(Named::Enter.into(), Modifiers::empty())
        .says("For a question, select the words, and right-click them.")
        .double_clicks(Target::InText(ASKED.to_owned()))
        .right_clicks()
        .near([start_of_lines, cut, ticket.clone(), end_of_pages])
        .says("Select **{text-menu-ticket}**, and write your question.")
        .clicks(ticket)
        .near([tickets, Target::Id(EDITOR)])
        .writes(QUESTION)
        .says("Click **{tickets-send}**.")
        .clicks_on("tickets-send")
        .with(|script| script.colleague_does(comment(&[QUESTION])))
        .says("The answer shows below your question.")
        .waits(1000)
        .with(|script| script.colleague_does(comment(&[QUESTION, ANSWER])))
        .points_at(Target::Words(ANSWER.to_owned()))
}
