//! The open tickets of a project below its open tasks.

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{button, column, container, row};
use iced::{Element, Fill};
use presswork_api::Ticket;
use presswork_ui::icon::Icon;
use presswork_ui::line::line;
use presswork_ui::style;
use presswork_ui::widget::{checkbox, text};
use presswork_ui::{font, font_size, space as gap};

use super::{ASSIGNEE_WIDTH, Message, NUMBER_WIDTH, group_title};
use crate::i18n::Localizer;
use crate::right_click;
use crate::your_tasks::{all_words, first_words};

pub(super) fn group<'a>(
    tickets: Vec<(String, &'a Ticket)>,
    last_width: f32,
    localizer: &Localizer,
) -> Option<Element<'a, Message>> {
    if tickets.is_empty() {
        return None;
    }
    let title = group_title("your-tasks-tickets", localizer);
    let rows = tickets
        .into_iter()
        .map(|(path, ticket)| entry(path, ticket, last_width, localizer));
    Some(column![title].extend(rows).into())
}

/// The columns are those of a task, with the file in the place of the date.
fn entry<'a>(
    path: String,
    ticket: &'a Ticket,
    last_width: f32,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let id = ticket.id;
    let number = (ticket.number > 0).then(|| {
        text(format!("#{}", ticket.number))
            .size(font_size::SMALL)
            .style(style::muted)
    });
    let assignee = ticket.assignee.as_ref().map(|member| {
        line(member.name.as_str())
            .size(font_size::SMALL)
            .font(font::UI_MEDIUM)
            .width(Fill)
    });
    let file = line(path).size(font_size::SMALL).style(style::muted);
    let parts = row![
        line(first_words(ticket)).width(Fill),
        container(column![number]).width(NUMBER_WIDTH),
        container(column![assignee]).width(ASSIGNEE_WIDTH),
        container(file).width(last_width).align_x(Horizontal::Right),
    ]
    .spacing(gap::M)
    .align_y(Vertical::Center);
    let open = Message::OpenTicket {
        document: ticket.document_id,
        ticket: id,
    };
    let row = row![
        checkbox(false).on_toggle(move |_| Message::ResolveTicket(id)),
        button(parts)
            .padding([gap::XS, gap::S])
            .width(Fill)
            .style(style::list_item(false))
            .on_press(open.clone()),
    ]
    .spacing(gap::XS)
    .align_y(Vertical::Center);
    let row = right_click::row_menu(row, id, localizer, move |localizer| {
        let resolve = Message::ResolveTicket(id);
        vec![
            right_click::open(localizer, open.clone()),
            right_click::entry(localizer, Icon::CircleCheck, "tickets-resolve", resolve),
            right_click::copy(localizer, Message::Copy(all_words(ticket).to_owned())),
        ]
    });
    container(row).padding([gap::XXS, gap::S]).into()
}
