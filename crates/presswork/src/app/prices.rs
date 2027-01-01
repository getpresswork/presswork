use std::collections::HashMap;

use iced::{Element, Task};
use jiff::Timestamp;
use presswork_api::{NewPermissionRequest, Permission, PermissionNotice};
use presswork_project::Publication;
use uuid::Uuid;

use super::{App, Message, Pending};
use crate::live_session::LiveSession;
use crate::price_view::{self, Edition, Pages, of_price};
use crate::publish_view;
use crate::server_dialog::{Problem, problem};
use crate::server_project::ServerProject;
use crate::workspace::Workspace;

const MM_PER_PT: f64 = 25.4 / 72.0;

impl App {
    pub(super) fn price_area(&self) -> Option<Element<'_, Message>> {
        let publication = &self.project.as_ref()?.manifest().publication;
        let project = self.server_project.as_ref().map(ServerProject::id);
        let price = &self.beside.price;
        let section = match project {
            Some(project) if !self.sees_price(project) => price.locked(project, &self.localizer),
            _ => price.view(
                Edition::of(publication),
                self.printed_pages(),
                project,
                &self.localizer,
            ),
        };
        Some(section.map(|message| Message::Publish(publish_view::Message::Price(message))))
    }

    /// An administrator sees the price, and a person with a permission until its end.
    fn sees_price(&self, project: Uuid) -> bool {
        self.administers_project() || self.beside.price.permits(project, Timestamp::now())
    }

    fn administers_project(&self) -> bool {
        self.server_project
            .as_ref()
            .and_then(|server| server.organization())
            .is_some_and(|(organization, _)| {
                self.server_dialog.account(Some(*organization)).administers
            })
    }

    /// The number of pages, and the size that most of them have.
    fn printed_pages(&self) -> Result<Pages, &'static str> {
        if !self.compiler.backend().is_embedded() {
            return Err("price-needs-engine");
        }
        let document = self.typeset_document().ok_or("price-no-pages")?;
        let mut sizes: HashMap<(u32, u32), usize> = HashMap::new();
        let pages = presswork_typst::page_sizes(&document, false);
        for page in &pages {
            *sizes
                .entry((page.width.to_bits(), page.height.to_bits()))
                .or_default() += 1;
        }
        let (width, height) = sizes
            .into_iter()
            .max_by_key(|(size, count)| (*count, *size))
            .map(|((width, height), _)| (f32::from_bits(width), f32::from_bits(height)))
            .ok_or("price-no-pages")?;
        Ok(Pages {
            count: pages.len(),
            width: f64::from(width) * MM_PER_PT,
            height: f64::from(height) * MM_PER_PT,
        })
    }

    pub(super) fn price_message(&mut self, message: price_view::Message) -> Task<Message> {
        match message {
            price_view::Message::Binding(binding) => self.change_edition(|publication| {
                binding.as_str().clone_into(&mut publication.binding);
            }),
            price_view::Message::Ink(ink) => {
                self.change_edition(|publication| ink.as_str().clone_into(&mut publication.ink))
            }
            price_view::Message::Currency(currency) => self.change_edition(|publication| {
                currency.code().clone_into(&mut publication.currency);
            }),
            price_view::Message::Reason(reason) => {
                self.beside.price.write_reason(reason);
                Task::none()
            }
            price_view::Message::Ask => self.ask_for_price(),
            price_view::Message::Loaded(project, result) => {
                self.beside.price.loaded(project, result);
                Task::none()
            }
        }
    }

    fn change_edition(&mut self, change: impl FnOnce(&mut Publication)) -> Task<Message> {
        let Some(project) = &self.project else {
            return Task::none();
        };
        let mut publication = project.manifest().publication.clone();
        change(&mut publication);
        let (written, trouble) = match self.write_publication(&publication) {
            Ok(written) => (written, None),
            Err(words) => (Task::none(), Some(words)),
        };
        self.beside.price.set_trouble(trouble);
        written
    }

    /// Asks the server if a person who is no administrator can see the price.
    pub(super) fn load_price(&mut self) -> Task<Message> {
        if self.workspace != Workspace::Publish || self.administers_project() {
            return Task::none();
        }
        let Some(project) = self.server_project.as_ref().map(ServerProject::id) else {
            return Task::none();
        };
        let Some(connection) = self.live.as_ref().map(LiveSession::connection).cloned() else {
            self.beside.price.loaded(project, Err(Problem::Unreachable));
            return Task::none();
        };
        self.beside.price.load(project);
        Task::perform(
            async move {
                let states = connection
                    .api
                    .permissions(&connection.token, project)
                    .await
                    .map_err(problem)?;
                of_price(states).ok_or(Problem::Status(404))
            },
            move |result| loaded(project, result),
        )
    }

    fn ask_for_price(&mut self) -> Task<Message> {
        let (Some(server), Some(live)) = (&self.server_project, &self.live) else {
            return Task::none();
        };
        let project = server.id();
        let connection = live.connection().clone();
        let request = NewPermissionRequest {
            permission: Permission::SeePrice,
            reason: self.beside.price.reason().trim().to_owned(),
        };
        Task::perform(
            async move {
                connection
                    .api
                    .request_permission(&connection.token, project, &request)
                    .await
                    .map_err(problem)
            },
            move |result| loaded(project, result),
        )
    }

    /// Opens the page of the project where the permission of a notice has its use.
    pub(super) fn open_permission(
        &mut self,
        project: Uuid,
        notice: &PermissionNotice,
    ) -> Task<Message> {
        let is_open = self
            .server_project
            .as_ref()
            .is_some_and(|server| server.id() == project);
        let workspace = match notice.permission {
            Permission::SeePrice => Workspace::Publish,
            Permission::UseClaude => Workspace::Research,
            Permission::EditText
            | Permission::UseLibrary
            | Permission::UseChat
            | Permission::SeeAllProjects
            | Permission::Unknown => return Task::none(),
        };
        if is_open {
            return self.select_workspace(workspace);
        }
        let Some(document) = self.server_dialog.main_document(project) else {
            return self.tell("inbox-project-gone");
        };
        let open = self.after_question(Pending::Server(document));
        Task::batch([open, self.select_workspace(workspace)])
    }
}

fn loaded(project: Uuid, result: Result<presswork_api::PermissionState, Problem>) -> Message {
    Message::Publish(publish_view::Message::Price(price_view::Message::Loaded(
        project, result,
    )))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced::Size;
    use iced_test::Simulator;
    use presswork_api::{PermissionAnswer, PermissionState};
    use presswork_price::{Binding, Currency};

    use super::super::send;
    use super::super::server_projects::tests::{PROJECT, administers, all_arrive, opened};
    use super::*;

    const BOOK: &str =
        "[project]\nname = \"The Book\"\n\n[publication]\npublisher = \"Field Press\"\n";
    const OCTAVO: &str =
        "#set page(width: 6in, height: 9in)\n#for _ in range(300) [a#pagebreak(weak: true)]";

    fn local(text: &str) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("presswork.toml"), BOOK).unwrap();
        fs::write(folder.path().join("main.typ"), text).unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        let picked = Message::FolderPicked(Some(folder.path().to_path_buf()));
        send(&mut app, picked);
        app.compile_now();
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));
        (app, folder)
    }

    fn shows(app: &App, words: &str) -> bool {
        let size = Size::new(1400.0, 1600.0);
        Simulator::with_size(iced::Settings::default(), size, app.view())
            .find(words)
            .is_ok()
    }

    fn price(message: price_view::Message) -> Message {
        Message::Publish(publish_view::Message::Price(message))
    }

    fn state(allowed: bool) -> PermissionState {
        PermissionState {
            permission: Permission::SeePrice,
            allowed,
            until: None,
            requested: false,
        }
    }

    #[test]
    fn a_local_book_shows_its_price() {
        let (app, _folder) = local(OCTAVO);

        assert!(shows(&app, "Price of one copy"));
        assert!(shows(&app, "$4.60"));
        assert!(shows(
            &app,
            "300 pages, 152 × 229 mm. Without shipping and tax. Rates of December 30, 2026."
        ));
    }

    #[test]
    fn most_pages_give_the_size() {
        let cover = "#page(width: 20cm, height: 20cm)[Cover]\n#set page(width: 10cm, height: 15cm)\nA\n#pagebreak()\nB";
        let (app, _folder) = local(cover);

        let pages = app.printed_pages().unwrap();

        assert_eq!(pages.count, 3);
        assert!((pages.width - 100.0).abs() < 0.01, "{pages:?}");
        assert!((pages.height - 150.0).abs() < 0.01, "{pages:?}");
    }

    #[test]
    fn an_open_cover_does_not_change_the_price() {
        let (mut app, folder) = local(OCTAVO);
        fs::write(folder.path().join("cover.typ"), "Cover").unwrap();
        assert!(app.open_file(std::path::Path::new("cover.typ")));

        app.compile_now();

        assert_eq!(app.printed_pages().unwrap().count, 300);
    }

    #[test]
    fn a_choice_goes_into_the_manifest_with_the_other_details() {
        let (mut app, folder) = local(OCTAVO);

        send(
            &mut app,
            price(price_view::Message::Binding(Binding::Hardcover)),
        );
        send(
            &mut app,
            price(price_view::Message::Currency(Currency::Euro)),
        );

        let saved = Publication::of_folder(folder.path());
        assert_eq!(saved.binding, "hardcover");
        assert_eq!(saved.currency, "EUR");
        assert_eq!(saved.publisher, "Field Press");
        assert!(!shows(&app, "$4.60"));
    }

    #[test]
    fn an_unsaved_manifest_stays_as_it_is() {
        let (mut app, folder) = local(OCTAVO);
        assert!(app.open_file(std::path::Path::new("presswork.toml")));
        let insert = presswork_editor::Action::Insert("# A note\n".to_owned());
        send(&mut app, Message::Editor(insert));

        send(
            &mut app,
            price(price_view::Message::Binding(Binding::Hardcover)),
        );

        assert_eq!(Publication::of_folder(folder.path()).binding, "");
        assert!(shows(&app, &app.localizer.text("publish-profiles-unsaved")));
    }

    #[test]
    fn a_member_sees_the_price_only_with_a_permission() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));
        send(&mut app, loaded(PROJECT, Ok(state(false))));

        assert!(shows(&app, "Ask an administrator"));
        assert!(!shows(&app, "Amazon KDP"));

        send(&mut app, loaded(PROJECT, Ok(state(true))));

        assert!(shows(&app, "Amazon KDP"));
    }

    #[test]
    fn an_administrator_sees_the_price_without_a_request() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        administers(&mut app);

        send(&mut app, Message::SelectWorkspace(Workspace::Publish));

        assert!(shows(&app, "Amazon KDP"));
        assert!(!shows(&app, "Ask an administrator"));
        assert_eq!(app.load_price().units(), 0);
    }

    #[test]
    fn a_notice_about_the_price_opens_the_page_with_it() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        let notice = PermissionNotice {
            organization: Uuid::from_u128(1),
            project_name: "Field Notes".to_owned(),
            request: Uuid::from_u128(70),
            permission: Permission::SeePrice,
            answer: Some(PermissionAnswer::Day),
        };

        let open = app.open_permission(PROJECT, &notice);

        assert_eq!(app.workspace, Workspace::Publish);
        assert!(open.units() > 0);
        app.notice = None;
        let _ = app.open_permission(Uuid::from_u128(77), &notice);
        assert_eq!(app.notice, Some(app.localizer.text("inbox-project-gone")));
    }
}
