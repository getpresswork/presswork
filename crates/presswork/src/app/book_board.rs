use iced::Task;

use super::{App, Message, PlanList};
use crate::books::{self, Books};
use crate::live_session::Chat;
use crate::server_dialog;
use crate::workspace::Workspace;

impl App {
    pub(super) fn shows_books(&self) -> bool {
        self.live.is_some() && self.plan == PlanList::Books
    }

    pub(super) fn load_books(&self) -> Task<Message> {
        let Some(live) = &self.live else {
            return Task::none();
        };
        let Some(organization) = live.chat().map(Chat::organization) else {
            return Task::none();
        };
        Books::load(live.connection(), organization).map(Message::Books)
    }

    pub(super) fn reload_books(&self) -> Task<Message> {
        if self.workspace == Workspace::Plan && self.shows_books() {
            self.load_books()
        } else {
            Task::none()
        }
    }

    pub(super) fn books_message(&mut self, message: books::Message) -> Task<Message> {
        let Some(live) = &self.live else {
            return Task::none();
        };
        let (task, opened) = self.books.update(message, live.connection());
        let task = task.map(Message::Books);
        match opened {
            Some(project) => Task::batch([
                task,
                Task::done(Message::Server(server_dialog::Message::OpenProject(
                    project,
                ))),
            ]),
            None => task,
        }
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_api::{Project, ProjectStage, Stage};
    use uuid::Uuid;

    use super::super::send;
    use super::*;

    fn app() -> App {
        App::with_toolchains(presswork_log::LogStore::with_capacity(10), None)
    }

    fn signed_in(app: &mut App) {
        send(app, Message::MenuItem(crate::menu::Item::Connect));
        let connection = server_dialog::Connection {
            api: presswork_client::Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        };
        send(
            app,
            Message::Server(server_dialog::Message::SignedIn(Ok(connection))),
        );
    }

    #[test]
    fn the_plan_workspace_has_a_board_of_the_books() {
        let mut app = app();
        signed_in(&mut app);
        send(&mut app, Message::Server(server_dialog::Message::Close));
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));

        let mut ui = simulator(app.view());
        ui.click("Books").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(&mut app, message);
        }
        let atlas = Uuid::from_u128(5);
        send(
            &mut app,
            Message::Books(books::Message::Loaded(
                Uuid::from_u128(1),
                jiff::civil::date(2026, 12, 21),
                Ok((
                    vec![Project {
                        id: atlas,
                        organization_id: Uuid::from_u128(1),
                        name: "Atlas".to_owned(),
                        draft: None,
                    }],
                    vec![ProjectStage {
                        project_id: atlas,
                        stage: Stage::Printing,
                        due_date: None,
                        updated_at: jiff::Timestamp::UNIX_EPOCH,
                    }],
                )),
            )),
        );

        assert!(app.shows_books());
        assert!(!app.shows_your_tasks());
        assert!(simulator(app.view()).find("At the printer (1)").is_ok());
        send(&mut app, Message::ShowPlan(PlanList::Yours));
        assert!(simulator(app.view()).find("At the printer (1)").is_err());
    }
}
