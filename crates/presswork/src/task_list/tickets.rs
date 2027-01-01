//! The open tickets of a project below its open tasks.

use iced::Element;
use presswork_api::Ticket;
use presswork_ui::icon::Icon;
use presswork_ui::page::{Section, rows};
use presswork_ui::style::Tone;

use super::Message;
use crate::i18n::Localizer;
use crate::right_click;
use crate::task_row::{Owner, TaskRow};
use crate::your_tasks::{all_words, first_words};

pub(super) fn group<'a>(
    tickets: Vec<(String, &'a Ticket)>,
    last_width: f32,
    localizer: &Localizer,
) -> Option<Section<'a, Message>> {
    if tickets.is_empty() {
        return None;
    }
    let entries = tickets
        .into_iter()
        .map(|(path, ticket)| entry(path, ticket, last_width, localizer));
    Some(Section::new(localizer.text("your-tasks-tickets")).push(rows(entries)))
}

/// The file is in the place of the date of a task.
fn entry<'a>(
    path: String,
    ticket: &'a Ticket,
    last_width: f32,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let id = ticket.id;
    let open = Message::OpenTicket {
        document: ticket.document_id,
        ticket: id,
    };
    let assignee = ticket.assignee.as_ref();
    let row = TaskRow {
        id,
        title: first_words(ticket),
        number: ticket.number,
        owner: assignee.map(|person| Owner::Person(person.id, &person.name)),
        last: Some((path, Tone::Neutral)),
        ..TaskRow::default()
    };
    let row = row.view(last_width, Message::ResolveTicket(id), open.clone());
    right_click::row_menu(row, id, localizer, move |localizer| {
        let resolve = Message::ResolveTicket(id);
        vec![
            right_click::open(localizer, open.clone()),
            right_click::entry(localizer, Icon::CircleCheck, "tickets-resolve", resolve),
            right_click::copy(localizer, Message::Copy(all_words(ticket).to_owned())),
        ]
    })
}
