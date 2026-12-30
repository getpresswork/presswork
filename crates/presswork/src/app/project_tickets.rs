use iced::{Element, Task};
use presswork_api::Ticket;
use uuid::Uuid;

use super::{App, Message};
use crate::files::display_path;
use crate::live_session::LiveSession;
use crate::server_project::ServerProject;
use crate::ticket_panel;

impl App {
    pub(super) fn ticket_area(&self) -> Element<'_, ticket_panel::Message> {
        let mut elsewhere = self.project_tickets();
        elsewhere.retain(|(_, ticket)| Some(ticket.document_id) != self.tickets.document());
        self.tickets
            .view(&self.localizer, &self.detached_tickets(), elsewhere)
    }

    pub(super) fn project_tickets(&self) -> Vec<(String, &Ticket)> {
        let Some(server) = &self.server_project else {
            return Vec::new();
        };
        let mut tickets: Vec<(String, &Ticket)> = self
            .tickets
            .of_project(server.id())
            .iter()
            .filter_map(|ticket| Some((display_path(server.path_of(ticket.document_id)?), ticket)))
            .collect();
        tickets.sort_by(|(path, ticket), (other, next)| {
            (path, ticket.number).cmp(&(other, next.number))
        });
        tickets
    }

    pub(super) fn open_first_ticket(&mut self) -> Task<Message> {
        let first = self
            .project_tickets()
            .first()
            .map(|(_, ticket)| (ticket.document_id, ticket.id));
        first.map_or_else(Task::none, |(document, ticket)| {
            self.open_project_ticket(document, ticket)
        })
    }

    pub(super) fn open_project_ticket(&mut self, document: Uuid, ticket: Uuid) -> Task<Message> {
        let place = self.server_project.as_ref().and_then(|server| {
            let path = display_path(server.path_of(document)?);
            Some((server.id(), path))
        });
        let Some((project, path)) = place else {
            return Task::none();
        };
        self.open_ticket(document, project, path, ticket)
    }

    pub(super) fn show_ticket_text(&mut self) -> Task<Message> {
        let range = self
            .tickets
            .take_revealed()
            .and_then(|id| self.tickets.ticket(id))
            .zip(self.live.as_ref())
            .and_then(|(ticket, live)| live.place(&ticket.anchor))
            .filter(|range| !range.is_empty());
        range.map_or_else(Task::none, |range| self.show_commented(&range))
    }

    pub(super) fn load_project_tickets(&mut self) -> Task<Message> {
        let project = self.server_project.as_ref().map(ServerProject::id);
        let connection = self.live.as_ref().map(LiveSession::connection);
        let (Some(project), Some(connection)) = (project, connection) else {
            return Task::none();
        };
        self.tickets
            .load_project(project, connection)
            .map(Message::Tickets)
    }
}

#[cfg(test)]
mod tests {
    use presswork_api::live::ServerMessage;
    use presswork_api::{Anchor, Comment, TicketState};
    use presswork_text::Position;

    use super::super::readiness::Check;
    use super::super::server_projects::tests::{
        CHAPTER, MAIN, PROJECT, all_arrive, opened, text_of,
    };
    use super::super::{PlanList, send};
    use super::*;
    use crate::live_session;
    use crate::server_dialog::Problem;
    use crate::task_list;
    use crate::workspace::Workspace;

    const QUERY: Uuid = Uuid::from_u128(21);
    const OTHER: Uuid = Uuid::from_u128(22);

    fn ticket(id: Uuid, document: Uuid, anchor: Anchor, words: &str) -> Ticket {
        Ticket {
            id,
            document_id: document,
            anchor,
            state: TicketState::Open,
            created_by: None,
            created_at: jiff::Timestamp::UNIX_EPOCH,
            updated_at: jiff::Timestamp::UNIX_EPOCH,
            comments: vec![Comment {
                id: Uuid::nil(),
                author_id: None,
                author_name: "Bob".to_owned(),
                text: words.to_owned(),
                created_at: jiff::Timestamp::UNIX_EPOCH,
            }],
            assignee: None,
            number: i64::try_from(id.as_u128()).unwrap(),
        }
    }

    fn quote(words: &str) -> Anchor {
        Anchor {
            start: vec![1],
            end: vec![2],
            quote: words.to_owned(),
        }
    }

    fn arrived(app: &mut App, message: ticket_panel::Message) {
        send(app, Message::Tickets(message));
    }

    fn shows(app: &App, words: &str) -> bool {
        iced_test::simulator(app.ticket_area()).find(words).is_ok()
    }

    #[test]
    fn a_ticket_of_a_different_file_opens_with_its_text() {
        let (mut app, _receiver) = opened();
        let chapter = all_arrive(&mut app);
        let paper = Anchor {
            start: chapter.cursor(Position::new(5)).unwrap(),
            end: chapter.end_cursor(Position::new(10)).unwrap(),
            quote: "paper".to_owned(),
        };
        let query = ticket(QUERY, CHAPTER, paper, "Which paper?");
        let here = ticket(OTHER, MAIN, quote("include"), "Is this correct?");
        let all = vec![here.clone(), query.clone()];
        arrived(&mut app, ticket_panel::Message::Loaded(Ok(vec![here])));
        arrived(
            &mut app,
            ticket_panel::Message::ProjectLoaded(PROJECT, Ok(all)),
        );
        arrived(&mut app, ticket_panel::Message::Toggle);

        assert!(shows(&app, "In the other files"));
        assert!(shows(&app, "chapters/one.typ"));
        assert!(shows(&app, "Which paper?"));
        arrived(
            &mut app,
            ticket_panel::Message::OpenElsewhere(CHAPTER, QUERY),
        );

        assert_eq!(text_of(&app), "= On paper");
        assert_eq!(app.tickets.document(), Some(CHAPTER));
        arrived(&mut app, ticket_panel::Message::Loaded(Ok(vec![query])));
        assert_eq!(app.editor.selected_text(), "paper");
        assert!(shows(&app, "main.typ"));
    }

    #[test]
    fn the_tasks_of_the_project_have_its_open_tickets_below_them() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        let query = ticket(
            QUERY,
            CHAPTER,
            quote("paper"),
            "Which paper?\nThe thin one?",
        );
        arrived(
            &mut app,
            ticket_panel::Message::ProjectLoaded(PROJECT, Ok(vec![query])),
        );
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        send(&mut app, Message::ShowPlan(PlanList::Project));
        send(
            &mut app,
            Message::Tasks(task_list::Message::Loaded(Ok(Vec::new()))),
        );

        let mut ui = iced_test::simulator(app.plan_area().unwrap());
        assert!(ui.find("#21").is_ok());
        assert!(ui.find("chapters/one.typ").is_ok());
        ui.click("Which paper?").unwrap();
        let clicked: Vec<Message> = ui.into_messages().collect();
        for message in clicked {
            send(&mut app, message);
        }

        assert_eq!(app.workspace, Workspace::Write);
        assert_eq!(app.tickets.document(), Some(CHAPTER));
        assert!(app.tickets.is_open());
    }

    #[test]
    fn the_open_tickets_of_all_files_stand_before_a_publication() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        let query = ticket(QUERY, CHAPTER, quote("paper"), "Which paper?");
        let tickets = |app: &App| {
            app.open_checks()
                .into_iter()
                .find(|(check, _)| *check == Check::Tickets)
        };
        assert_eq!(tickets(&app), None);

        let live = live_session::Event::Received(ServerMessage::TicketChanged {
            ticket: Box::new(query.clone()),
        });
        arrived(
            &mut app,
            ticket_panel::Message::ProjectLoaded(PROJECT, Ok(Vec::new())),
        );
        send(&mut app, Message::Live(live));

        assert_eq!(tickets(&app), Some((Check::Tickets, 1)));
        send(&mut app, Message::ShowCheck(Check::Tickets));
        assert_eq!(app.workspace, Workspace::Write);
        assert_eq!(app.tickets.document(), Some(CHAPTER));
        assert!(app.tickets.is_open());

        let resolved = Ticket {
            state: TicketState::Resolved,
            ..query
        };
        arrived(&mut app, ticket_panel::Message::Changed(Ok(resolved)));
        assert_eq!(tickets(&app), None);
        send(&mut app, Message::ShowCheck(Check::Tickets));
    }

    #[test]
    fn tickets_of_a_different_project_or_a_failure_change_nothing() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        let query = ticket(QUERY, CHAPTER, quote("paper"), "Which paper?");
        arrived(
            &mut app,
            ticket_panel::Message::ProjectLoaded(PROJECT, Ok(vec![query.clone()])),
        );

        for message in [
            ticket_panel::Message::ProjectLoaded(OTHER, Ok(Vec::new())),
            ticket_panel::Message::ProjectLoaded(PROJECT, Err(Problem::Unreachable)),
            ticket_panel::Message::OpenElsewhere(OTHER, QUERY),
        ] {
            arrived(&mut app, message);
        }

        assert_eq!(
            app.project_tickets(),
            [("chapters/one.typ".to_owned(), &query)]
        );
        assert_eq!(app.tickets.document(), Some(MAIN));
    }
}
