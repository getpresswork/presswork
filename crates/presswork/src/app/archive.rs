//! Projects and packages go to the archive, go away, and come back (D509).

use std::path::{Path, PathBuf};

use iced::{Element, Task};
use presswork_api::ItemState;
use presswork_client::ClientError;
use uuid::Uuid;

use super::{App, Message};
use crate::archive::{Archive, Item, Message as ArchiveMessage, Question};
use crate::background::background;
use crate::files;
use crate::i18n::FluentArgs;
use crate::server_dialog::{Organization, problem};
use crate::workspace::Workspace;

/// The dialog with the archive, and the question about one item.
#[derive(Debug, Default)]
pub(super) struct Archiving {
    pub(super) archive: Option<Archive>,
    pub(super) question: Option<Question>,
}

impl App {
    pub(super) fn archive_message(&mut self, message: ArchiveMessage) -> Task<Message> {
        match message {
            ArchiveMessage::Open(organization) => return self.open_archive(organization),
            ArchiveMessage::Close => self.beside.archiving.archive = None,
            ArchiveMessage::Loaded(organization, result) => {
                if let Some(archive) = self.shown_archive(organization) {
                    archive.loaded(result);
                }
            }
            ArchiveMessage::Set(organization, item, state) => {
                return self.set_item(organization, item, state);
            }
            ArchiveMessage::Done(organization, item, state, result) => {
                return self.item_set(organization, &item, state, result);
            }
            ArchiveMessage::Ask(question) => self.beside.archiving.question = Some(question),
            ArchiveMessage::Cancel => self.beside.archiving.question = None,
            ArchiveMessage::Confirm => return self.delete_item(),
            ArchiveMessage::Trashed(folder, name, is_gone) => {
                return self.folder_trashed(&folder, name, is_gone);
            }
            ArchiveMessage::Gone(project) => return self.server_project_gone(project),
        }
        Task::none()
    }

    pub(super) fn archive_view(&self) -> Option<Element<'_, Message>> {
        let archive = self.beside.archiving.archive.as_ref()?;
        Some(archive.view(&self.localizer).map(Message::Archive))
    }

    pub(super) fn removal_view(&self) -> Option<Element<'_, Message>> {
        let question = self.beside.archiving.question.as_ref()?;
        Some(question.view(&self.localizer).map(Message::Archive))
    }

    fn shown_archive(&mut self, organization: Uuid) -> Option<&mut Archive> {
        self.beside
            .archiving
            .archive
            .as_mut()
            .filter(|archive| archive.organization() == organization)
    }

    fn open_archive(&mut self, organization: Organization) -> Task<Message> {
        let id = organization.id;
        let administers = self.server_dialog.account(Some(id)).administers;
        self.beside.archiving.archive = Some(Archive::new(organization, administers));
        self.load_archive(id)
    }

    fn load_archive(&self, organization: Uuid) -> Task<Message> {
        let Some(connection) = self.connection() else {
            return Task::none();
        };
        Task::perform(
            async move {
                let items = connection
                    .api
                    .removed_items(&connection.token, organization);
                items.await.map_err(problem)
            },
            move |result| Message::Archive(ArchiveMessage::Loaded(organization, result)),
        )
    }

    fn set_item(&self, organization: Uuid, item: Item, state: ItemState) -> Task<Message> {
        let Some(connection) = self.connection() else {
            return Task::none();
        };
        let changed = item.clone();
        Task::perform(
            async move {
                let (api, token) = (connection.api, connection.token);
                match &changed {
                    Item::Project(id) => api.set_project_state(&token, *id, state).await,
                    Item::Page(id) => api.set_wiki_page_state(&token, *id, state).await,
                    Item::Package(name, _) => {
                        let change = changed.change(state);
                        api.set_package_state(&token, organization, name, &change)
                            .await
                    }
                }
                .map_err(problem)
            },
            move |result| {
                let done = ArchiveMessage::Done(organization, item.clone(), state, result);
                Message::Archive(done)
            },
        )
    }

    /// The server also sends a message about the change. The lists load here too, because the
    /// live connection can be away.
    fn item_set(
        &mut self,
        organization: Uuid,
        item: &Item,
        state: ItemState,
        result: Result<(), crate::server_dialog::Problem>,
    ) -> Task<Message> {
        let failure = result.err();
        let has_failed = failure.is_some();
        if let Some(archive) = self.shown_archive(organization) {
            archive.set_problem(failure);
        } else if let Some(problem) = failure {
            self.notice = Some(crate::server_dialog::problem_text(
                &problem,
                &self.localizer,
            ));
        } else if state == ItemState::Archived
            && let Some(name) = self.item_name(item)
        {
            let words = self.item_notice("archive-moved", name);
            self.report(words);
        }
        if has_failed {
            return Task::none();
        }
        let lists = match item {
            Item::Project(_) => self.server_dialog.refresh().map(Message::Server),
            Item::Package(..) => self.team_packages_changed(organization),
            Item::Page(_) => self.reload_wiki(),
        };
        Task::batch([lists, self.refresh_archive(organization)])
    }

    fn item_name(&self, item: &Item) -> Option<String> {
        match item {
            Item::Project(id) => self.server_dialog.project_name(*id),
            Item::Package(name, _) => Some(name.clone()),
            Item::Page(id) => self.wiki.find(*id).map(|page| page.title.clone()),
        }
    }

    fn item_notice(&self, id: &str, name: String) -> String {
        let mut args = FluentArgs::new();
        args.set("name", name);
        self.localizer.format(id, &args)
    }

    pub(super) fn refresh_archive(&self, organization: Uuid) -> Task<Message> {
        match &self.beside.archiving.archive {
            Some(archive) if archive.organization() == organization => {
                self.load_archive(organization)
            }
            _ => Task::none(),
        }
    }

    pub(super) fn projects_changed(&self, organization: Uuid) -> Task<Message> {
        Task::batch([self.reload_projects(), self.refresh_archive(organization)])
    }

    fn delete_item(&mut self) -> Task<Message> {
        match self.beside.archiving.question.take() {
            Some(
                Question::Project {
                    organization, id, ..
                }
                | Question::Draft {
                    organization, id, ..
                },
            ) => self.set_item(organization.id, Item::Project(id), ItemState::Deleted),
            Some(Question::Page {
                organization, id, ..
            }) => self.set_item(organization.id, Item::Page(id), ItemState::Deleted),
            Some(Question::Package { organization, name }) => {
                let item = Item::Package(name, Vec::new());
                self.set_item(organization.id, item, ItemState::Deleted)
            }
            Some(Question::Folder { name, folder }) => self.trash_folder(name, folder),
            None => Task::none(),
        }
    }

    fn trash_folder(&mut self, name: String, folder: PathBuf) -> Task<Message> {
        let is_open = self
            .project
            .as_ref()
            .is_some_and(|project| files::is_same_folder(project.root(), &folder));
        let closed = if is_open {
            self.close_for_good()
        } else {
            Task::none()
        };
        let (discard, place) = (self.discard, folder.clone());
        let trashed = Task::perform(
            background("trash", move || match discard(&place) {
                Ok(()) => true,
                Err(error) => {
                    tracing::warn!(%error, "The folder did not go to the trash");
                    false
                }
            }),
            move |is_gone| {
                let is_gone = is_gone.unwrap_or(false);
                let trashed = ArchiveMessage::Trashed(folder.clone(), name.clone(), is_gone);
                Message::Archive(trashed)
            },
        );
        Task::batch([closed, trashed])
    }

    fn folder_trashed(&mut self, folder: &Path, name: String, is_gone: bool) -> Task<Message> {
        if !is_gone {
            self.notice = Some(self.item_notice("archive-trash-error", name));
            return Task::none();
        }
        self.recent.remove(folder);
        self.forget_package_folder(folder)
    }

    /// The project closes, and the Home page shows what is left.
    fn close_for_good(&mut self) -> Task<Message> {
        let closed = self.open_scratchpad();
        Task::batch([closed, self.select_workspace(Workspace::Home)])
    }

    /// Asks the server for the open project if the project is not in the lists. An archived
    /// project stays open.
    pub(super) fn check_open_project(&self) -> Task<Message> {
        let (Some(project), Some(connection)) = (&self.server_project, self.connection()) else {
            return Task::none();
        };
        let id = project.id();
        if self.server_dialog.project_name(id).is_some() {
            return Task::none();
        }
        Task::perform(
            async move {
                let answer = connection.api.documents(&connection.token, id).await;
                matches!(answer, Err(ClientError::Refused { code, .. }) if code == "not_found")
            },
            move |is_gone| is_gone.then_some(id),
        )
        .and_then(|id| Task::done(Message::Archive(ArchiveMessage::Gone(id))))
    }

    fn server_project_gone(&mut self, id: Uuid) -> Task<Message> {
        if self
            .server_project
            .as_ref()
            .map(crate::server_project::ServerProject::id)
            != Some(id)
        {
            return Task::none();
        }
        let name = self.project_name().unwrap_or_default().to_owned();
        let closed = self.close_for_good();
        self.notice = Some(self.item_notice("archive-project-gone", name));
        closed
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use presswork_api::live::ServerMessage;
    use presswork_api::{Membership, Role};
    use serde_json::json;

    use super::super::send;
    use super::super::server_projects::tests::opened_at;
    use super::super::tests::{app, open, signed_in_at};
    use super::*;
    use crate::server_dialog::{self, Listed, Shelf};
    use crate::testing::{Route, run_task, serve};

    const PRESS: Uuid = Uuid::from_u128(1);
    const ATLAS: Uuid = Uuid::from_u128(77);

    fn press() -> Organization {
        Organization {
            id: PRESS,
            name: "Field Press".to_owned(),
        }
    }

    fn listed(role: Role, shelves: Vec<Shelf>) -> Message {
        let listed = Listed {
            memberships: vec![Membership {
                organization_id: PRESS,
                name: "Field Press".to_owned(),
                role,
                role_name: None,
                permissions: None,
            }],
            shelves,
            me: None,
        };
        Message::Server(server_dialog::Message::Loaded(Ok(listed)))
    }

    fn atlas() -> Shelf {
        Shelf {
            organization: "Field Press".to_owned(),
            project: presswork_api::Project {
                id: ATLAS,
                organization_id: PRESS,
                name: "Atlas".to_owned(),
                draft: None,
            },
            documents: Vec::new(),
        }
    }

    fn act(app: &mut App, message: ArchiveMessage) -> Vec<Message> {
        run_task(app.update(Message::Archive(message)))
    }

    fn administrator(server: &str) -> App {
        let mut app = app();
        signed_in_at(&mut app, server);
        send(&mut app, listed(Role::Administrator, vec![atlas()]));
        app
    }

    fn state_route() -> Route {
        Route::new(&format!("PUT /api/v1/projects/{ATLAS}/state"), "").status(204)
    }

    #[test]
    fn a_deletion_asks_first_and_then_goes_to_the_server() {
        let mut app = administrator(&serve(vec![state_route()]));
        let question = Question::Project {
            organization: press(),
            id: ATLAS,
            name: "Atlas".to_owned(),
        };

        assert!(act(&mut app, ArchiveMessage::Ask(question.clone())).is_empty());
        assert!(app.has_dialog());
        assert!(act(&mut app, ArchiveMessage::Cancel).is_empty());
        assert!(!app.has_dialog());
        act(&mut app, ArchiveMessage::Ask(question));
        let done = act(&mut app, ArchiveMessage::Confirm);

        assert!(!app.has_dialog());
        assert!(matches!(
            done.as_slice(),
            [Message::Archive(ArchiveMessage::Done(
                PRESS,
                Item::Project(ATLAS),
                ItemState::Deleted,
                Ok(())
            ))]
        ));
    }

    #[test]
    fn an_archived_project_has_a_notice_and_a_refused_one_has_the_reason() {
        let mut app = administrator(&serve(vec![state_route()]));
        let item = Item::Project(ATLAS);
        let done = |result| ArchiveMessage::Done(PRESS, item.clone(), ItemState::Archived, result);

        act(&mut app, done(Ok(())));
        assert_eq!(app.notice.as_deref(), Some("“Atlas” is in the archive."));

        act(&mut app, done(Err(server_dialog::Problem::Status(502))));
        let words = "The server answered with the status 502.";
        assert_eq!(app.notice.as_deref(), Some(words));
    }

    #[test]
    fn an_archived_package_has_a_notice_with_its_name() {
        let mut app = administrator(&serve(Vec::new()));
        let item = Item::Package("letterhead".to_owned(), Vec::new());

        act(
            &mut app,
            ArchiveMessage::Done(PRESS, item, ItemState::Archived, Ok(())),
        );

        let words = "“letterhead” is in the archive.";
        assert_eq!(app.notice.as_deref(), Some(words));
    }

    #[test]
    fn the_archive_loads_when_it_opens_and_after_each_change() {
        let items = json!({ "projects": [], "packages": [] });
        let request = format!("GET /api/v1/organizations/{PRESS}/removed");
        let mut app = administrator(&serve(vec![Route::json(&request, &items)]));

        let opened = act(&mut app, ArchiveMessage::Open(press()));
        assert!(matches!(
            opened.as_slice(),
            [Message::Archive(ArchiveMessage::Loaded(PRESS, Ok(_)))]
        ));
        let changed = run_task(app.projects_changed(PRESS));
        assert!(changed.iter().any(|message| matches!(
            message,
            Message::Archive(ArchiveMessage::Loaded(PRESS, Ok(_)))
        )));

        act(&mut app, ArchiveMessage::Close);
        assert!(!app.has_dialog());
        assert!(run_task(app.refresh_archive(PRESS)).is_empty());
    }

    /// The answers for the open project while the project is not in the lists.
    fn check(answer: Route) -> (App, Vec<Message>) {
        let (mut app, _receiver) = opened_at(&serve(vec![answer]));
        send(&mut app, listed(Role::Member, Vec::new()));
        let messages = run_task(app.check_open_project());
        (app, messages)
    }

    fn documents_of_the_open_project() -> String {
        let (app, _receiver) = opened_at("https://press.example.com");
        let id = app.server_project.as_ref().unwrap().id();
        format!("GET /api/v1/projects/{id}/documents")
    }

    #[test]
    fn a_deleted_project_closes_with_a_notice() {
        let gone = json!({ "code": "not_found", "message": "not found" });
        let answer = Route::json(&documents_of_the_open_project(), &gone).status(404);

        let (mut app, messages) = check(answer);
        for message in messages {
            send(&mut app, message);
        }

        assert!(app.server_project.is_none() && app.project.is_none());
        assert_eq!(app.workspace, Workspace::Home);
        assert!(app.notice.unwrap().contains("is not on the server anymore"));
    }

    #[test]
    fn an_archived_project_stays_open() {
        let answer = Route::json(&documents_of_the_open_project(), &json!([]));

        let (app, messages) = check(answer);

        assert!(messages.is_empty());
        assert!(app.server_project.is_some());
    }

    #[test]
    fn a_change_of_the_projects_loads_the_lists_again() {
        let mut app = administrator("http://127.0.0.1:1");
        let changed = ServerMessage::ProjectsChanged {
            organization: PRESS,
        };

        let event = crate::live_session::Event::Received(changed);
        let messages = run_task(app.update(Message::Live(event)));

        assert!(matches!(
            messages.as_slice(),
            [Message::Server(server_dialog::Message::Loaded(Err(_)))]
        ));
    }

    fn folder() -> tempfile::TempDir {
        let place = tempfile::tempdir().unwrap();
        fs::write(place.path().join("main.typ"), "Ink").unwrap();
        place
    }

    fn trash(app: &mut App, folder: &Path) {
        app.recent.add("Atlas", folder);
        let question = Question::Folder {
            name: "Atlas".to_owned(),
            folder: folder.to_path_buf(),
        };
        act(app, ArchiveMessage::Ask(question));
        for message in act(app, ArchiveMessage::Confirm) {
            send(app, message);
        }
    }

    #[test]
    fn a_folder_in_the_trash_leaves_the_list_and_its_project_closes() {
        let place = folder();
        let mut app = app();
        open(&mut app, &place);
        app.discard = |folder| fs::remove_dir_all(folder);

        trash(&mut app, place.path());

        assert!(app.project.is_none() && app.recent.projects().is_empty());
        assert!(!place.path().exists());
    }

    #[test]
    fn a_folder_that_cannot_go_to_the_trash_stays_in_the_list() {
        let place = folder();
        let mut app = app();
        app.discard = |_| Err(std::io::Error::other("no trash"));

        trash(&mut app, place.path());

        assert_eq!(app.recent.projects().len(), 1);
        let words = "Presswork cannot move “Atlas” to the trash. The folder stays in its place.";
        assert_eq!(app.notice.as_deref(), Some(words));
    }
}
