//! The Packages tab, and the folders with the packages of the person.

use std::path::{Path, PathBuf};

use iced::Task;
use presswork_toolchain::PackageFolders;
use presswork_typst::{OwnPackage, PackageName};

use super::{App, Message, Pane};
use crate::i18n::FluentArgs;
use crate::packages_view::{self, Request};
use crate::{files, links};

pub(super) fn package_folders_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(PackageFolders::FILE))
}

impl App {
    pub(super) fn open_packages(&mut self) -> Task<Message> {
        self.read_own_packages();
        self.follow_repositories();
        self.list_repositories();
        let universe = self
            .packages_view
            .open(self.packages.as_ref())
            .map(Message::Packages);
        Task::batch([universe, self.list_team_packages()])
    }

    pub(super) fn packages_message(&mut self, message: packages_view::Message) -> Task<Message> {
        let is_list = matches!(message, packages_view::Message::TeamLoaded(..));
        let (task, request) = self.packages_view.update(message, self.packages.as_ref());
        if is_list {
            self.offer_new_version();
        }
        let done = request.map_or_else(Task::none, |request| self.packages_request(request));
        Task::batch([task.map(Message::Packages), done])
    }

    fn packages_request(&mut self, request: Request) -> Task<Message> {
        match request {
            Request::Insert(line) => self.insert_line(&line),
            Request::Copy(line) => iced::clipboard::write(line),
            Request::Open(url) => {
                links::open(&url);
                Task::none()
            }
            Request::PickFolder => {
                let title = self.localizer.text("packages-add-folder");
                files::pick_folder(self.main_window, title, self.projects_folder())
                    .map(|folder| Message::Packages(packages_view::Message::FolderPicked(folder)))
            }
            Request::AddFolder(folder) => self.add_package_folder(&folder),
            Request::ShowFolder(folder) => {
                self.show_place(&folder, files::folder_text(&folder));
                Task::none()
            }
            Request::RemoveFolder(folder) => self.forget_package_folder(&folder),
            Request::LoadTeam(organization) => self.load_team(organization),
            Request::TeamReadme(package) => self.team_readme(*package),
            Request::Publish(folder, organization) => self.publish_package(folder, organization),
            Request::DeleteVersion(version) => self.delete_team_package(version),
            Request::Edit(version) => self.edit_package(version),
            Request::Use(package) => self.use_version(&package),
            Request::Git(request) => self.git_request(request),
            Request::Archive(message) => self.archive_message(message),
        }
    }

    pub(super) fn forget_package_folder(&mut self, folder: &Path) -> Task<Message> {
        let result = self.beside.package_folders.remove(folder);
        self.package_folders_changed(result)
    }

    fn add_package_folder(&mut self, folder: &Path) -> Task<Message> {
        if let Err(error) = OwnPackage::read(folder) {
            let mut args = FluentArgs::new();
            args.set("folder", files::folder_text(folder));
            args.set("error", error);
            self.notice = Some(self.localizer.format("packages-not-a-package", &args));
            return Task::none();
        }
        let result = self.beside.package_folders.add(folder);
        let task = self.package_folders_changed(result);
        if let Some(added) = self.beside.package_folders.folders().first().cloned() {
            self.packages_view.select_own(&added);
        }
        task
    }

    #[cfg(test)]
    pub(crate) fn first_package_folder(&self) -> PathBuf {
        self.beside.package_folders.folders()[0].clone()
    }

    fn package_folders_changed(&mut self, result: std::io::Result<()>) -> Task<Message> {
        if let Err(error) = result {
            tracing::warn!(%error, "The package folders were not saved");
            let mut args = FluentArgs::new();
            args.set("error", error.to_string());
            self.notice = Some(self.localizer.format("packages-folders-not-saved", &args));
        }
        self.use_package_folders();
        self.read_own_packages();
        self.request_compile()
    }

    pub(super) fn read_own_packages(&mut self) {
        let folders = self.beside.package_folders.with_typst();
        self.packages_view
            .read_own(&self.beside.package_folders, &folders);
    }

    pub(super) fn show_own_package(&mut self, package: &PackageName) -> Task<Message> {
        self.read_own_packages();
        if self.packages_view.show_own(package) {
            return self.show_pane(Pane::Packages);
        }
        if self.packages_view.show_git(&package.name) {
            return self.show_pane(Pane::Packages);
        }
        if let Some(request) = self.packages_view.show_team(package) {
            let done = self.packages_request(request);
            return Task::batch([self.show_pane(Pane::Packages), done]);
        }
        let mut args = FluentArgs::new();
        args.set("package", package.to_string());
        self.notice = Some(self.localizer.format("definition-local-package", &args));
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced_test::simulator;
    use tempfile::TempDir;

    use super::super::send;
    use super::super::tests::compiled_app;
    use super::*;
    use crate::packages_view::Message as PackagesMessage;

    fn package(version: &str) -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        write_manifest(&folder, version);
        fs::write(folder.path().join("lib.typ"), "#let sheet = [Laid paper]").unwrap();
        fs::write(folder.path().join("README.md"), "Paper for each book.").unwrap();
        folder
    }

    fn write_manifest(folder: &TempDir, version: &str) {
        fs::write(
            folder.path().join("typst.toml"),
            format!(
                "[package]\nname = \"paper\"\nversion = \"{version}\"\n\
                 entrypoint = \"lib.typ\"\ndescription = \"The paper of the press.\"\n"
            ),
        )
        .unwrap();
    }

    fn app() -> App {
        App::with_toolchains(presswork_log::LogStore::with_capacity(10), None)
    }

    fn add(app: &mut App, folder: &TempDir) {
        let picked = PackagesMessage::FolderPicked(Some(folder.path().to_path_buf()));
        send(app, Message::Packages(picked));
    }

    fn shows(app: &App, words: &str) -> bool {
        simulator(app.view()).find(words).is_ok()
    }

    #[test]
    fn an_added_folder_shows_its_package_and_the_book_can_import_it() {
        let folder = package("1.2.0");
        let mut app = app();
        send(&mut app, Message::MenuItem(crate::menu::Item::Packages));

        add(&mut app, &folder);

        for words in [
            "Your packages",
            "The paper of the press.",
            "Remove from the list",
        ] {
            assert!(shows(&app, words), "{words} does not show");
        }
        let place = app.beside.package_folders.folders()[0].clone();
        assert_eq!(app.packages_view.own_folder(), Some(place.as_path()));
        assert_eq!(app.compiler.packages().first(), Some(&place));
    }

    #[test]
    fn a_book_gets_the_package_of_an_added_folder_without_a_restart() {
        let folder = package("1.2.0");
        let mut app = compiled_app("#import \"@local/paper:1.2.0\": sheet\n#sheet");
        let has_errors = |app: &App| {
            let output = app.compiled.as_ref().unwrap();
            output
                .diagnostics
                .iter()
                .any(|problem| problem.severity == presswork_typst::Severity::Error)
        };
        assert!(has_errors(&app));

        add(&mut app, &folder);
        assert!(app.compiler.is_running());
        app.compile_now();

        assert!(!has_errors(&app));
    }

    #[test]
    fn a_removed_folder_goes_from_the_list_and_from_the_search_for_packages() {
        let folder = package("1.2.0");
        let mut app = app();
        add(&mut app, &folder);
        let place = app.compiler.packages()[0].clone();

        send(
            &mut app,
            Message::Packages(PackagesMessage::RemoveFolder(place.clone())),
        );

        assert!(!app.compiler.packages().contains(&place));
        assert_eq!(app.packages_view.own_folder(), None);
        assert!(folder.path().join("lib.typ").is_file());
    }

    #[test]
    fn a_folder_that_is_no_package_gives_a_notice() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = app();

        add(&mut app, &folder);

        let notice = app.notice.clone().unwrap();
        assert!(notice.contains("is not a Typst package"), "{notice}");
        assert_eq!(app.beside.package_folders.folders().len(), 0);
    }

    #[test]
    fn the_definition_of_an_own_package_shows_it_and_a_missing_one_gives_a_notice() {
        let folder = package("1.2.0");
        let mut app = app();
        add(&mut app, &folder);
        let name = |version: &str| PackageName {
            namespace: "local".to_owned(),
            name: "paper".to_owned(),
            version: version.to_owned(),
        };

        let _ = app.show_own_package(&name("1.2.0"));
        assert_eq!(app.pane, Pane::Packages);
        assert_eq!(app.notice, None);

        let _ = app.show_own_package(&name("9.0.0"));
        let notice = app.notice.clone().unwrap();
        assert!(notice.contains("@local/paper:9.0.0"), "{notice}");
    }

    #[test]
    fn a_folder_that_is_not_a_package_now_stays_in_the_list_with_the_reason() {
        let folder = package("1.2.0");
        let mut app = app();
        send(&mut app, Message::MenuItem(crate::menu::Item::Packages));
        add(&mut app, &folder);

        fs::write(
            folder.path().join("typst.toml"),
            "[package]\nname = \"paper\"\n",
        )
        .unwrap();
        app.read_own_packages();

        let place = app.compiler.packages()[0].clone();
        assert_eq!(app.packages_view.own_folder(), Some(place.as_path()));
        assert!(!shows(&app, "Insert import"));
        assert!(shows(&app, "Remove from the list"));
    }
}
