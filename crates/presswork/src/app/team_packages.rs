//! The packages that the organizations of the person keep on their server.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use presswork_api::TeamPackage;
use presswork_toolchain::{PackageSources, TeamPackages, readme_in_folder};
use presswork_typst::Downloader;
use uuid::Uuid;

use super::{App, Message};
use crate::background::background;
use crate::packages_view::Message as PackagesMessage;
use crate::server_dialog;
use crate::team_packages::{Organization, PublishProblem};

/// Where a book finds the packages of the team.
#[derive(Debug, Default)]
pub(super) struct TeamSource {
    /// The folder for the packages of all servers.
    pub(super) root: Option<PathBuf>,
    packages: Option<TeamPackages>,
    /// A project of a server gets only the packages of its organization. Thus, it has the
    /// same pages for each person.
    is_narrow: bool,
    /// The last compilation did not have this source.
    is_new: bool,
}

impl TeamSource {
    /// A folder in the data folder of Presswork.
    pub(super) fn folder(package_folders: Option<&Path>) -> Option<PathBuf> {
        Some(package_folders?.with_file_name(TeamPackages::FOLDER))
    }

    /// The folders with the packages that this computer has. A book on this computer also
    /// finds them without a server.
    fn folders(&self) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = self
            .packages
            .iter()
            .flat_map(TeamPackages::folders)
            .collect();
        if self.is_narrow {
            return folders;
        }
        for kept in self.root.iter().flat_map(|root| TeamPackages::kept(root)) {
            if !folders.contains(&kept) {
                folders.push(kept);
            }
        }
        folders
    }
}

impl App {
    /// The next compilation looks for its packages in the folders of the person, in the
    /// folders of Typst, in the packages from Git, and in the packages of the team.
    pub(super) fn use_package_folders(&mut self) {
        let mut folders = self.beside.package_folders.with_typst();
        folders.extend(self.beside.git.folders());
        folders.extend(self.beside.team.folders());
        self.compiler.set_packages(folders);
        self.compiler.set_downloader(Some(self.package_sources()));
    }

    pub(super) fn package_sources(&self) -> Arc<dyn Downloader> {
        Arc::new(PackageSources {
            universe: self.packages.clone(),
            git: self.beside.git.packages().cloned(),
            team: self.beside.team.packages.clone(),
        })
    }

    /// Follows the sign-in, the organizations, and the open project.
    pub(super) fn follow_teams(&mut self) {
        let is_narrow = self.server_project.is_some();
        let organizations: Vec<Uuid> = match &self.server_project {
            Some(project) => project
                .organization()
                .map(|(id, _)| *id)
                .into_iter()
                .collect(),
            None => self
                .server_dialog
                .organizations()
                .into_iter()
                .map(|organization| organization.id)
                .collect(),
        };
        let connection = self.connection().filter(|_| !organizations.is_empty());
        let known = &self.beside.team;
        let is_same = known.is_narrow == is_narrow
            && match (&known.packages, &connection) {
                (Some(known), Some(connection)) => {
                    known.is_for(&connection.api, &connection.token, &organizations)
                }
                (None, None) => true,
                _ => false,
            };
        if is_same {
            return;
        }
        let root = known.root.as_deref();
        let packages = connection.zip(root).map(|(connection, root)| {
            TeamPackages::new(connection.api, connection.token, organizations, root)
        });
        let team = &mut self.beside.team;
        if packages.is_none() && team.packages.is_none() && team.is_narrow == is_narrow {
            return;
        }
        team.packages = packages;
        team.is_narrow = is_narrow;
        team.is_new = true;
        self.use_package_folders();
    }

    /// The compilation that starts now has the source.
    pub(super) fn use_teams(&mut self) {
        self.follow_teams();
        self.beside.team.is_new = false;
    }

    pub(super) fn has_new_teams(&mut self) -> bool {
        self.follow_teams();
        self.beside.team.is_new
    }

    /// The person signed in or out, or the list of the organizations came.
    pub(super) fn teams_changed(&mut self) -> Task<Message> {
        let lists = self.list_team_packages();
        Task::batch([lists, self.compile_if_missing()])
    }

    /// The server has a new package, or one less.
    pub(super) fn team_packages_changed(&mut self, organization: Uuid) -> Task<Message> {
        self.beside.team.packages = None;
        let list = if self.packages_view.teams().contains(&organization) {
            self.load_team(organization)
        } else {
            Task::none()
        };
        Task::batch([list, self.compile_if_missing()])
    }

    fn compile_if_missing(&mut self) -> Task<Message> {
        if self.has_new_teams() && self.waits_for_package() {
            self.request_compile()
        } else {
            Task::none()
        }
    }

    pub(super) fn list_team_packages(&mut self) -> Task<Message> {
        let managed = self.server_dialog.administered();
        let organizations = self
            .server_dialog
            .organizations()
            .into_iter()
            .map(|organization| Organization {
                manages: managed.iter().any(|(id, _)| *id == organization.id),
                id: organization.id,
                name: organization.name,
            })
            .collect();
        self.packages_view.set_teams(organizations);
        self.list_drafts();
        if self.pane != super::Pane::Packages {
            return Task::none();
        }
        let teams = self.packages_view.teams();
        Task::batch(teams.into_iter().map(|team| self.load_team(team)))
    }

    #[cfg(test)]
    pub(crate) fn show_teams(&mut self, organizations: Vec<Organization>) {
        self.packages_view.set_teams(organizations);
    }

    /// The application of a test has no folder for its data.
    #[cfg(test)]
    pub(crate) fn keep_team_packages_in(&mut self, root: PathBuf) {
        self.beside.team.root = Some(root);
        self.use_teams();
    }

    pub(super) fn load_team(&mut self, organization: Uuid) -> Task<Message> {
        let Some(connection) = self.connection() else {
            return Task::none();
        };
        self.packages_view.team_packages_mut().asks(organization);
        Task::perform(
            async move {
                connection
                    .api
                    .packages(&connection.token, organization)
                    .await
                    .map_err(server_dialog::problem)
            },
            move |result| Message::Packages(PackagesMessage::TeamLoaded(organization, result)),
        )
    }

    /// Downloads the package for its README. A book that uses it then does not wait.
    pub(super) fn team_readme(&mut self, package: TeamPackage) -> Task<Message> {
        self.follow_teams();
        let id = package.id;
        let Some(team) = self.beside.team.packages.clone() else {
            return Task::none();
        };
        Task::perform(
            async move {
                let folder = team.install(&package).await;
                folder
                    .map(|folder| readme_in_folder(&folder))
                    .map_err(|error| error.to_string())
            },
            move |result| Message::Packages(PackagesMessage::TeamReadme(id, result)),
        )
    }

    pub(super) fn publish_package(&self, folder: PathBuf, organization: Uuid) -> Task<Message> {
        let Some(connection) = self.connection() else {
            return Task::none();
        };
        let publish = async move {
            let packed = background("package", move || presswork_package::pack(&folder)).await;
            let Some(packed) = packed else {
                let stopped = String::new();
                return Err(PublishProblem::Package("package-not-read", stopped));
            };
            let (_, archive) = packed?;
            let package = connection
                .api
                .publish_package(&connection.token, organization, archive, None)
                .await?;
            Ok(package)
        };
        Task::perform(publish, |result| {
            Message::Packages(PackagesMessage::Published(result))
        })
    }

    pub(super) fn delete_team_package(&self, version: Uuid) -> Task<Message> {
        let Some(connection) = self.connection() else {
            return Task::none();
        };
        Task::perform(
            async move {
                connection
                    .api
                    .delete_package(&connection.token, version)
                    .await
                    .map_err(server_dialog::problem)
            },
            move |result| Message::Packages(PackagesMessage::VersionDeleted(version, result)),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use presswork_api::{Membership, Role};
    use presswork_client::Api;
    use presswork_typst::Severity;

    use super::super::send;
    use super::super::tests::compiled_app;
    use super::*;
    use crate::live_session::LiveSession;
    use crate::server_dialog::{Connection, Listed};
    use crate::testing::{Route, run_task, serve};

    const PRESS: Uuid = Uuid::from_u128(1);
    const BOOK: &str = "#import \"@local/paper:1.0.0\": sheet\n#sheet";

    /// A server with one package.
    fn server() -> String {
        let folder = tempfile::tempdir().unwrap();
        let manifest =
            "[package]\nname = \"paper\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n";
        fs::write(folder.path().join("typst.toml"), manifest).unwrap();
        fs::write(folder.path().join("lib.typ"), "#let sheet = [Laid paper]").unwrap();
        fs::write(folder.path().join("README.md"), "Paper for each book.").unwrap();
        let (_, archive) = presswork_package::pack(folder.path()).unwrap();
        let package = TeamPackage {
            id: Uuid::from_u128(7),
            organization_id: PRESS,
            name: "paper".to_owned(),
            version: "1.0.0".to_owned(),
            description: None,
            authors: Vec::new(),
            license: None,
            repository: None,
            compiler: None,
            size: archive.len() as u64,
            sha256: presswork_toolchain::Digest::of_bytes(&archive).to_hex(),
            published_by_name: None,
            published_at: jiff::Timestamp::UNIX_EPOCH,
            is_archived: false,
        };
        let list = serde_json::to_vec(&[&package]).unwrap();
        serve(vec![
            Route::new(&format!("GET /api/v1/organizations/{PRESS}/packages"), list),
            Route::new(&format!("GET /api/v1/packages/{}", package.id), archive),
        ])
    }

    fn sign_in(app: &mut App, server: &str) -> Task<Message> {
        let connection = Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        };
        app.live = Some(LiveSession::new(connection.clone()));
        let _ = app.server_dialog.resume(connection);
        let listed = Listed {
            memberships: vec![Membership {
                organization_id: PRESS,
                name: "Field Press".to_owned(),
                role: Role::Administrator,
                role_name: None,
                permissions: None,
            }],
            shelves: Vec::new(),
            me: None,
        };
        app.server(server_dialog::Message::Loaded(Ok(listed)))
    }

    fn has_errors(app: &App) -> bool {
        let output = app.compiled.as_ref().unwrap();
        output
            .diagnostics
            .iter()
            .any(|problem| problem.severity == Severity::Error)
    }

    #[test]
    fn a_book_gets_the_package_of_the_team_after_the_sign_in_and_keeps_it() {
        let server = server();
        let root = tempfile::tempdir().unwrap();
        let mut app = compiled_app(BOOK);
        app.beside.team.root = Some(root.path().to_path_buf());
        assert!(has_errors(&app));

        let _ = sign_in(&mut app, &server);
        assert!(app.compiler.is_running());
        app.compile_now();
        assert!(!has_errors(&app));

        let _ = app.end_session();
        app.use_package_folders();
        app.compile_now();
        assert!(!has_errors(&app));
    }

    #[test]
    fn a_new_package_on_the_server_goes_into_a_book_that_waits_for_it() {
        let root = tempfile::tempdir().unwrap();
        let mut app = compiled_app(BOOK);
        app.beside.team.root = Some(root.path().to_path_buf());
        let _ = sign_in(&mut app, "http://127.0.0.1:9");
        app.compile_now();
        assert!(has_errors(&app));
        assert!(!app.compiler.is_running());

        let _ = app.team_packages_changed(PRESS);

        assert!(app.compiler.is_running());
    }

    #[test]
    fn a_project_of_a_server_gets_only_the_packages_of_its_organization() {
        let root = tempfile::tempdir().unwrap();
        let other = root.path().join("books.example.org").join("other");
        fs::create_dir_all(&other).unwrap();
        let source = |is_narrow| TeamSource {
            root: Some(root.path().to_path_buf()),
            is_narrow,
            ..TeamSource::default()
        };

        assert_eq!(source(false).folders(), [other]);
        assert_eq!(source(true).folders(), [] as [PathBuf; 0]);
    }

    #[test]
    fn the_tab_lists_the_packages_and_shows_the_readme() {
        let server = server();
        let root = tempfile::tempdir().unwrap();
        let mut app = compiled_app("");
        app.beside.team.root = Some(root.path().to_path_buf());
        let _ = sign_in(&mut app, &server);

        for message in run_task(app.show_pane(super::super::Pane::Packages)) {
            send(&mut app, message);
        }
        let name = presswork_typst::PackageName {
            namespace: "local".to_owned(),
            name: "paper".to_owned(),
            version: "1.0.0".to_owned(),
        };
        for message in run_task(app.show_own_package(&name)) {
            send(&mut app, message);
        }

        assert!(iced_test::simulator(app.view()).find("Field Press").is_ok());
        assert!(app.packages_view.has_readme(Uuid::from_u128(7)));
    }
}
