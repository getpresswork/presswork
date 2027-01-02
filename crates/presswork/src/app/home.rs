//! The Home page: its data from the server, and the actions of its rows.

use iced::{Element, Task};

use super::{App, Message, PlanList, tabs};
use crate::files;
use crate::home_cards::{self, Waiting};
use crate::home_view::{self, Action};
use crate::news;
use crate::server_dialog::{Connection, Shelves, problem};
use crate::workspace::Workspace;
use crate::your_tasks::YourTasks;

impl App {
    pub(super) fn home_action(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::Search(words) => self.home.search = words,
            Action::Forget(folder) => {
                self.recent.remove(&folder);
                if self.notice.as_ref() == Some(&self.missing_folder(&folder)) {
                    self.notice = None;
                }
            }
            Action::ShowFolder(folder) => {
                self.show_place(&folder, files::folder_text(&folder));
            }
            Action::CopyPath(folder) => return tabs::copy_path(&folder),
            Action::ShowAll => self.home.shows_all = true,
            Action::ShowNews => self.home.news = Some(0),
            Action::CloseNews => self.home.news = None,
            Action::ShowRelease(index) => self.home.news = Some(index),
            Action::ShowWork => {
                self.plan = PlanList::Yours;
                return self.select_workspace(Workspace::Plan);
            }
            Action::Books(Err(problem)) if matches!(self.home.books, Some(Ok(_))) => {
                tracing::warn!(?problem, "The books did not load again");
            }
            Action::Books(books) => self.home.books = Some(books),
        }
        Task::none()
    }

    /// Loads how the books of the server stand, and the work of the person.
    pub(super) fn load_home(&self) -> Task<Message> {
        let Some(live) = self.live.as_ref().filter(|live| !live.is_signed_out()) else {
            return Task::none();
        };
        let connection = live.connection();
        let Connection { api, token, .. } = connection.clone();
        let today = jiff::ZonedDateTime::now().date();
        let books = Task::perform(
            async move { api.book_status(&token, today).await.map_err(problem) },
            |books| Message::Home(Action::Books(books)),
        );
        Task::batch([books, YourTasks::load(connection).map(Message::YourTasks)])
    }

    /// Loads the projects again, and how the books stand if a person looks at them.
    pub(super) fn reload_projects(&self) -> Task<Message> {
        let home = if self.workspace == Workspace::Home {
            self.load_home()
        } else {
            self.reload_books()
        };
        let lists = self.server_dialog.refresh().map(Message::Server);
        Task::batch([lists, home])
    }

    /// Loads what other persons can have changed before the connection started. The first list
    /// of a session is not old, so it does not load two times.
    pub(super) fn catch_up(&self) -> Task<Message> {
        if matches!(self.server_dialog.shelves(), Shelves::Loading) {
            Task::none()
        } else {
            self.reload_projects()
        }
    }

    /// Loads the data after the first list of the projects, if a person looks at the page.
    pub(super) fn fill_home(&mut self) -> Task<Message> {
        if let (Some(server), Shelves::Loaded(shelves)) =
            (self.server_dialog.host(), self.server_dialog.shelves())
        {
            let rows = home_view::rows_of(&self.server_dialog.organizations(), shelves);
            self.home.rows.set(server, rows);
        }
        if self.workspace == Workspace::Home && self.home.books.is_none() {
            self.load_home()
        } else {
            Task::none()
        }
    }

    pub(super) fn news_view(&self) -> Option<Element<'_, Message>> {
        let releases = news::releases(self.localizer.language());
        let today = jiff::ZonedDateTime::now().date();
        Some(home_cards::news_dialog(
            &self.localizer,
            releases,
            self.home.news?,
            today,
        ))
    }

    pub(super) fn home_area(&self) -> Element<'_, Message> {
        let today = jiff::ZonedDateTime::now().date();
        let server = self.server_dialog.host().map(|host| home_view::Server {
            host,
            shelves: self.server_dialog.shelves(),
            problem: self.server_dialog.problem(),
            organizations: self.server_dialog.organizations(),
            administered: self
                .server_dialog
                .administered()
                .into_iter()
                .map(|(id, _)| id)
                .collect(),
            renaming: self.server_dialog.renaming(),
            work: Waiting {
                assigned: self.your_tasks.assigned(),
                unread: self.inbox.unread(),
                today,
                failed: self.your_tasks.did_not_load(),
            },
        });
        let home = home_view::Home {
            recent: self.recent.projects(),
            server,
            state: &self.home,
            today,
        };
        home_view::view(&self.localizer, home)
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_api::live::ServerMessage;
    use presswork_api::{Membership, Project, Role};
    use serde_json::json;
    use uuid::Uuid;

    use super::super::send;
    use super::super::tests::{app, signed_in_at};
    use super::*;
    use crate::live_session;
    use crate::server_dialog::{self, Listed, Problem, Shelf};
    use crate::testing::{Route, run_task, serve};

    const NOTES: Uuid = Uuid::from_u128(2);
    const ATLAS: Uuid = Uuid::from_u128(3);

    fn signed_in(server: &str) -> App {
        let mut app = app();
        signed_in_at(&mut app, server);
        send(&mut app, Message::SelectWorkspace(Workspace::Home));
        app
    }

    fn load(app: &mut App) {
        for message in run_task(app.load_home()) {
            send(app, message);
        }
    }

    #[test]
    fn home_loads_how_the_books_stand_and_the_work_of_the_person() {
        let book = json!([{
            "project_id": NOTES,
            "stage": "proofs",
            "stage_due_date": null,
            "tasks": 4,
            "tasks_done": 1,
            "tasks_late": 0,
            "next_task": null,
            "open_tickets": 2,
            "changed_at": null,
            "changed_by": null,
        }]);
        let server = serve(vec![
            Route::json("GET /api/v1/book-status", &book),
            Route::json("GET /api/v1/tasks", &json!([])),
            Route::json("GET /api/v1/tickets", &json!([])),
        ]);
        let mut app = signed_in(&server);

        load(&mut app);

        let books = app.home.books.as_ref().unwrap().as_ref().unwrap();
        assert_eq!((books[0].project_id, books[0].tasks), (NOTES, 4));
        assert!(
            simulator(app.home_area())
                .find("Nothing waits for you.")
                .is_ok()
        );
    }

    /// The requests of Home, with the projects of these names.
    fn press(names: &[(Uuid, &str)]) -> String {
        let organization = Uuid::from_u128(1);
        let membership = Membership {
            organization_id: organization,
            name: "Field Press".to_owned(),
            role: Role::Member,
            role_name: None,
            permissions: None,
        };
        let projects: Vec<_> = names
            .iter()
            .map(|(id, name)| Project {
                id: *id,
                organization_id: organization,
                name: (*name).to_owned(),
                draft: None,
            })
            .collect();
        let status: Vec<_> = names
            .iter()
            .map(|(id, _)| {
                json!({
                    "project_id": id,
                    "stage": "proofs",
                    "stage_due_date": null,
                    "tasks": 0,
                    "tasks_done": 0,
                    "tasks_late": 0,
                    "next_task": null,
                    "open_tickets": 0,
                    "changed_at": null,
                    "changed_by": null,
                })
            })
            .collect();
        let mut routes = vec![
            Route::json("GET /api/v1/organizations", &json!([membership])),
            Route::json(
                &format!("GET /api/v1/organizations/{organization}/projects"),
                &json!(projects),
            ),
            Route::json("GET /api/v1/book-status", &json!(status)),
            Route::json("GET /api/v1/tasks", &json!([])),
            Route::json("GET /api/v1/tickets", &json!([])),
        ];
        routes.extend(names.iter().map(|(id, _)| {
            Route::json(&format!("GET /api/v1/projects/{id}/documents"), &json!([]))
        }));
        serve(routes)
    }

    fn lists(names: &[(Uuid, &str)]) -> Message {
        let shelves = names
            .iter()
            .map(|(id, name)| Shelf {
                organization: "Field Press".to_owned(),
                project: Project {
                    id: *id,
                    organization_id: Uuid::from_u128(1),
                    name: (*name).to_owned(),
                    draft: None,
                },
                documents: Vec::new(),
            })
            .collect();
        let listed = Listed {
            memberships: Vec::new(),
            shelves,
            me: None,
        };
        Message::Server(server_dialog::Message::Loaded(Ok(listed)))
    }

    fn live(app: &mut App, event: live_session::Event) {
        for message in run_task(app.update(Message::Live(event))) {
            send(app, message);
        }
    }

    const BOOKS: [(Uuid, &str); 2] = [(NOTES, "Field Notes"), (ATLAS, "Atlas")];

    #[test]
    fn a_new_project_of_another_person_shows_with_its_stage() {
        let mut app = signed_in(&press(&BOOKS));
        send(&mut app, lists(&BOOKS[..1]));
        send(&mut app, Message::Home(Action::Books(Ok(Vec::new()))));

        live(
            &mut app,
            live_session::Event::Received(ServerMessage::ProjectsChanged {
                organization: Uuid::from_u128(1),
            }),
        );

        let mut ui = simulator(app.home_area());
        assert!(ui.find("Atlas").is_ok());
        let books = app.home.books.as_ref().unwrap().as_ref().unwrap();
        assert!(books.iter().any(|book| book.project_id == ATLAS));
    }

    #[test]
    fn a_project_that_came_without_a_connection_shows_when_the_connection_is_back() {
        let mut app = signed_in(&press(&BOOKS));
        send(&mut app, lists(&BOOKS[..1]));

        live(&mut app, live_session::Event::Disconnected);
        live(&mut app, live_session::Event::Connected(8));

        assert!(simulator(app.home_area()).find("Atlas").is_ok());
    }

    #[test]
    fn the_first_list_of_a_session_does_not_load_two_times() {
        let mut app = signed_in(&press(&BOOKS));

        live(&mut app, live_session::Event::Connected(7));

        assert!(matches!(app.server_dialog.shelves(), Shelves::Loading));
    }

    #[test]
    fn a_failed_request_keeps_how_the_books_stand() {
        let mut app = signed_in("https://press.example.com");
        send(&mut app, Message::Home(Action::Books(Ok(Vec::new()))));

        let failed = Err(Problem::Unreachable);
        send(&mut app, Message::Home(Action::Books(failed)));

        assert!(matches!(app.home.books, Some(Ok(_))));
    }

    #[test]
    fn an_older_server_has_no_list_of_the_books() {
        let mut app = signed_in(&serve(Vec::new()));

        load(&mut app);

        assert!(matches!(app.home.books, Some(Err(Problem::Status(404)))));
        assert!(
            simulator(app.home_area())
                .find("Your tasks did not load.")
                .is_ok()
        );
    }

    #[test]
    fn a_different_session_does_not_keep_the_books() {
        let mut app = signed_in("https://press.example.com");
        send(&mut app, Message::Home(Action::Books(Ok(Vec::new()))));

        send(&mut app, Message::Server(server_dialog::Message::SignOut));

        assert!(app.home.books.is_none());
    }

    #[test]
    fn the_news_open_and_close() {
        let mut app = app();
        let older = &news::releases(app.localizer.language())[1];
        let shows = |app: &App| {
            let dialog = app.dialog()?;
            Some(simulator(dialog).find(older.news[0].text.as_str()).is_ok())
        };

        send(&mut app, Message::Home(Action::ShowNews));
        assert_eq!(shows(&app), Some(false));

        send(&mut app, Message::Home(Action::ShowRelease(1)));
        assert_eq!(shows(&app), Some(true));

        send(&mut app, Message::Escape);
        assert_eq!(shows(&app), None);
    }

    #[test]
    fn home_keeps_the_number_of_the_books_for_the_next_time() {
        let mut app = signed_in("https://press.example.com");
        let shelf = Shelf {
            organization: "Field Press".to_owned(),
            project: Project {
                id: NOTES,
                organization_id: Uuid::from_u128(1),
                name: "Field Notes".to_owned(),
                draft: None,
            },
            documents: Vec::new(),
        };
        let listed = Listed {
            memberships: vec![Membership {
                organization_id: Uuid::from_u128(1),
                name: "Field Press".to_owned(),
                role: Role::Member,
                role_name: None,
                permissions: None,
            }],
            shelves: vec![shelf],
            me: None,
        };

        send(
            &mut app,
            Message::Server(server_dialog::Message::Loaded(Ok(listed))),
        );

        assert_eq!(app.home.rows.of("press.example.com"), [1]);
    }

    #[test]
    fn show_all_opens_the_tasks_of_the_person_in_the_plan() {
        let mut app = signed_in("https://press.example.com");

        send(&mut app, Message::Home(Action::ShowWork));

        assert_eq!(app.workspace, Workspace::Plan);
        assert!(app.shows_your_tasks());
    }

    #[test]
    fn without_a_server_home_has_only_the_projects_and_the_news() {
        let mut app = app();
        send(&mut app, Message::SelectWorkspace(Workspace::Home));
        let mut ui = simulator(app.home_area());

        assert!(ui.find("On this computer").is_ok());
        let newest = &news::releases(app.localizer.language())[0];
        assert!(ui.find(newest.news[0].title.as_str()).is_ok());
        assert!(ui.find("For you").is_err());
    }
}
