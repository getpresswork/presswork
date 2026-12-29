//! The packages that the open project gets from Git repositories.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use iced::Task;
use iced::widget::operation;
use presswork_git::{Address, Git};
use presswork_project::{MANIFEST, Repositories};
use presswork_toolchain::GitPackages;
use presswork_typst::{Analysis, PackageName};

use super::notices::NoticeAction;
use super::{App, Message, sentence};
use crate::background::background;
use crate::git_packages::{ADDRESS_INPUT, GitMessage, GitProblem, GitRequest};
use crate::i18n::FluentArgs;
use crate::known_repositories::{self, KnownRepositories};
use crate::packages_view::Message as PackagesMessage;

/// A package that the book needs and that this computer does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Missing {
    /// The person did not let Presswork connect to the repository yet.
    Asks,
    Loads,
    Failed(GitProblem),
}

#[derive(Debug, Default)]
pub(super) struct GitSource {
    git: Git,
    /// The folder for the packages of all repositories.
    root: Option<PathBuf>,
    known: KnownRepositories,
    /// The repositories in the file of the open project.
    named: Repositories,
    packages: Option<GitPackages>,
    missing: BTreeMap<PackageName, Missing>,
    /// The last notice about them. A notice that the person closed does not come again.
    told: Option<String>,
}

impl GitSource {
    /// Keeps its files beside the list of the package folders.
    pub(super) fn beside(package_folders: Option<&Path>) -> Self {
        let place = |name: &str| Some(package_folders?.with_file_name(name));
        Self {
            root: place(GitPackages::FOLDER),
            known: KnownRepositories::load(place(known_repositories::FILE)),
            ..Self::default()
        }
    }

    pub(super) fn packages(&self) -> Option<&GitPackages> {
        self.packages.as_ref()
    }

    pub(super) fn folders(&self) -> Vec<PathBuf> {
        self.packages
            .iter()
            .flat_map(GitPackages::folders)
            .collect()
    }

    fn source(&self, repositories: &Repositories) -> Option<GitPackages> {
        let root = self.root.as_deref()?;
        Some(GitPackages::new(self.git.clone(), repositories, root).that_waits())
    }
}

impl App {
    /// Follows the repositories in the file of the open project.
    pub(super) fn follow_repositories(&mut self) {
        let named = self
            .project
            .as_ref()
            .map_or_else(Repositories::default, |project| {
                project.manifest().packages.clone()
            });
        let git = &mut self.beside.git;
        if git.named == named {
            return;
        }
        git.packages = if named.is_empty() {
            None
        } else {
            git.source(&named)
        };
        git.named = named;
        git.missing.clear();
        self.follow_missing();
        self.use_package_folders();
        self.list_repositories();
    }

    pub(super) fn list_repositories(&mut self) {
        let has_project = self.project.is_some();
        self.packages_view
            .set_repositories(has_project, self.beside.git.packages());
    }

    /// Gets the packages that the last compilation did not find. Before the first connection
    /// to a repository, a notice tells its address and waits for the person.
    pub(super) fn get_missing(&mut self) -> Task<Message> {
        let git = &mut self.beside.git;
        let Some(packages) = git.packages.clone() else {
            return Task::none();
        };
        let wanted: Vec<PackageName> = self
            .compiled
            .as_ref()
            .and_then(|output| output.analysis.as_ref())
            .map_or_else(Default::default, Analysis::missing_packages)
            .into_iter()
            .filter(|package| is_from_git(package, &packages))
            .collect();
        git.missing
            .retain(|package, state| *state == Missing::Loads || wanted.contains(package));
        let mut loads = Vec::new();
        for package in wanted {
            // A person can permit the repository later, in the Packages tab.
            let waits = git
                .missing
                .get(&package)
                .is_none_or(|state| *state == Missing::Asks);
            if !waits {
                continue;
            }
            let is_known = packages
                .repository(&package.name)
                .is_some_and(|address| git.known.has(address));
            if is_known {
                loads.push(package);
            } else {
                git.missing.insert(package, Missing::Asks);
            }
        }
        self.follow_missing();
        let loads: Vec<Task<Message>> = loads
            .into_iter()
            .map(|package| self.get_package(package))
            .collect();
        Task::batch(loads)
    }

    /// The person lets Presswork connect to the repositories in the notice.
    pub(super) fn get_offered(&mut self) -> Task<Message> {
        let git = &mut self.beside.git;
        let offered: Vec<PackageName> = git
            .missing
            .iter()
            .filter(|(_, state)| **state != Missing::Loads)
            .map(|(package, _)| package.clone())
            .collect();
        for package in &offered {
            if let Some(address) = git.named.get(&package.name) {
                git.known.add(address);
            }
        }
        let loads: Vec<Task<Message>> = offered
            .into_iter()
            .map(|package| self.get_package(package))
            .collect();
        self.follow_missing();
        Task::batch(loads)
    }

    fn get_package(&mut self, package: PackageName) -> Task<Message> {
        let git = &mut self.beside.git;
        let Some(packages) = git.packages.clone() else {
            return Task::none();
        };
        git.missing.insert(package.clone(), Missing::Loads);
        let wanted = package.clone();
        let work = background("git-package", move || packages.install(&wanted));
        Task::perform(work, move |result| {
            let result = match result {
                Some(Ok(_)) => Ok(()),
                Some(Err(error)) => Err(error.into()),
                None => Err(GitProblem::no_answer()),
            };
            Message::Packages(PackagesMessage::Git(GitMessage::Downloaded(
                package, result,
            )))
        })
    }

    pub(super) fn package_came(
        &mut self,
        package: PackageName,
        result: Result<(), GitProblem>,
    ) -> Task<Message> {
        let git = &mut self.beside.git;
        if git.missing.get(&package) != Some(&Missing::Loads) {
            return Task::none();
        }
        let task = match result {
            Ok(()) => {
                tracing::info!(%package, "Package downloaded from its Git repository");
                git.missing.remove(&package);
                self.list_repositories();
                self.request_compile()
            }
            Err(problem) => {
                tracing::warn!(%package, ?problem, "Package not downloaded from Git");
                git.missing.insert(package, Missing::Failed(problem));
                Task::none()
            }
        };
        self.follow_missing();
        task
    }

    /// The notice tells about the packages that wait for the person.
    fn follow_missing(&mut self) {
        let git = &self.beside.git;
        let waits: Vec<(&PackageName, &Missing)> = git
            .missing
            .iter()
            .filter(|(_, state)| **state != Missing::Loads)
            .collect();
        let names: Vec<String> = waits
            .iter()
            .map(|(package, _)| format!("{} {}", package.name, package.version))
            .collect();
        let mut places: Vec<String> = waits
            .iter()
            .filter_map(|(package, _)| Some(git.named.get(&package.name)?.short().to_owned()))
            .collect();
        places.dedup();
        let problem = waits.iter().find_map(|(_, state)| match state {
            Missing::Failed(problem) => Some(problem.text(&self.localizer)),
            Missing::Asks | Missing::Loads => None,
        });
        let mut args = FluentArgs::new();
        args.set("packages", self.localizer.list(&names));
        args.set("places", self.localizer.list(&places));
        let notice = if names.is_empty() {
            None
        } else if let Some(problem) = problem {
            args.set("problem", problem);
            let text = self.localizer.format("git-package-failed", &args);
            Some((text, NoticeAction::GetPackagesAgain))
        } else {
            let text = self.localizer.format("git-package-asks", &args);
            Some((text, NoticeAction::GetPackages))
        };
        let told = notice.as_ref().map(|(text, _)| text.clone());
        if self.beside.git.told != told {
            self.beside.git.told = told;
            self.show_packages_offer(notice);
        }
    }

    pub(super) fn git_request(&mut self, request: GitRequest) -> Task<Message> {
        match request {
            GitRequest::Focus => operation::focus(ADDRESS_INPUT),
            GitRequest::Add(address) => self.add_repository(address),
            GitRequest::GetNewest(name) => self.get_newest(name),
            GitRequest::Write(name, address) => {
                let written = self.write_repository(&name, Some(&address));
                self.packages_view.show_git(&name);
                written
            }
            GitRequest::Came(name) => {
                self.list_repositories();
                self.packages_view.show_git(&name);
                self.get_missing()
            }
            GitRequest::Remove(name) => self.write_repository(&name, None),
            GitRequest::Downloaded(package, result) => self.package_came(package, result),
        }
    }

    /// The person typed or selected this address, so a question is not necessary.
    fn add_repository(&mut self, address: Address) -> Task<Message> {
        self.newest_of(address.clone(), move |result| {
            GitMessage::Added(address, result)
        })
    }

    fn get_newest(&mut self, name: String) -> Task<Message> {
        let Some(address) = self.beside.git.named.get(&name).cloned() else {
            return Task::none();
        };
        self.newest_of(address, move |result| GitMessage::Newest(name, result))
    }

    fn newest_of(
        &mut self,
        address: Address,
        message: impl FnOnce(Result<PackageName, GitProblem>) -> GitMessage + Send + 'static,
    ) -> Task<Message> {
        let git = &mut self.beside.git;
        git.known.add(&address);
        let packages = git.packages.clone().or_else(|| git.source(&git.named));
        let work = background("git-package", move || {
            packages.map(|packages| packages.install_newest(&address))
        });
        Task::perform(work, move |result| {
            let result = match result.flatten() {
                Some(result) => result.map_err(GitProblem::from),
                None => Err(GitProblem::no_answer()),
            };
            Message::Packages(PackagesMessage::Git(message(result)))
        })
    }

    /// Writes the repository of a package into the file of the project, or removes it.
    pub(super) fn write_repository(
        &mut self,
        name: &str,
        address: Option<&Address>,
    ) -> Task<Message> {
        if self.server_project.is_some() {
            self.keep_server_files();
        }
        let manifest = Path::new(MANIFEST);
        if self.changed_files().iter().any(|file| file == manifest) {
            self.notice = Some(self.localizer.text("git-package-unsaved"));
            return Task::none();
        }
        let Some(project) = &mut self.project else {
            return Task::none();
        };
        if let Err(error) = project.set_repository(name, address) {
            tracing::warn!(%error, "The repository was not written");
            let mut args = FluentArgs::new();
            args.set("error", sentence(&error.to_string()));
            self.notice = Some(self.localizer.format("git-package-not-written", &args));
            return Task::none();
        }
        let written = self.manifest_written();
        self.follow_repositories();
        Task::batch([written, self.request_compile()])
    }
}

fn is_from_git(package: &PackageName, packages: &GitPackages) -> bool {
    package.namespace == "local" && packages.repository(&package.name).is_some()
}

#[cfg(test)]
impl App {
    /// Gets the packages of this address from a repository on this computer.
    pub(crate) fn use_repository(
        &mut self,
        address: &Address,
        repository: &presswork_git::testing::TestRepository,
        data: &Path,
    ) {
        self.beside.git = GitSource {
            git: Git::default().with_place(address, repository),
            ..GitSource::beside(Some(&data.join("package-folders.json")))
        };
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced_test::simulator;
    use presswork_git::testing::TestRepository;
    use tempfile::TempDir;

    use super::super::send;
    use super::*;
    use crate::packages_view::Message as PackagesMessage;
    use crate::testing::run_task;

    const ADDRESS: &str = "https://example.org/press/letterhead";
    const ASKS: &str = "This project uses letterhead 1.0.0 from example.org/press/letterhead.";

    fn address() -> Address {
        Address::parse(ADDRESS).unwrap()
    }

    struct Book {
        app: App,
        folder: TempDir,
        _data: TempDir,
        _repository: TestRepository,
    }

    impl Book {
        /// A project that imports this version of the package.
        fn new(version: &str, names_repository: bool) -> Self {
            let repository = TestRepository::of_package("letterhead", &["1.0.0", "1.2.0"]).unwrap();
            let folder = tempfile::tempdir().unwrap();
            let packages = if names_repository {
                format!("\n[packages]\nletterhead = {{ git = \"{ADDRESS}\" }}\n")
            } else {
                String::new()
            };
            fs::write(
                folder.path().join(MANIFEST),
                format!("[project]\nname = \"Paper\"\n{packages}"),
            )
            .unwrap();
            let main = format!("#import \"@local/letterhead:{version}\": made\nMade #made");
            fs::write(folder.path().join("main.typ"), main).unwrap();
            let data = tempfile::tempdir().unwrap();
            let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
            app.use_repository(&address(), &repository, data.path());
            let _ = app.open_project(folder.path());
            app.compile_now();
            Self {
                app,
                folder,
                _data: data,
                _repository: repository,
            }
        }

        /// Does the work of the task, and tells the app the results.
        fn run(&mut self, task: Task<Message>) {
            for message in run_task(task) {
                let next = self.app.update(message);
                if self.app.compiler.is_running() {
                    self.app.compile_now();
                } else {
                    self.run(next);
                }
            }
        }

        fn tell(&mut self, message: GitMessage) {
            let task = self
                .app
                .update(Message::Packages(PackagesMessage::Git(message)));
            self.run(task);
        }

        fn has_pages(&self) -> bool {
            let output = self.app.compiled.as_ref();
            output.is_some_and(|output| output.has_pages())
        }

        fn shows(&self, words: &str) -> bool {
            simulator(self.app.view()).find(words).is_ok()
        }

        fn manifest(&self) -> String {
            fs::read_to_string(self.folder.path().join(MANIFEST)).unwrap()
        }

        fn downloaded(&self) -> usize {
            let packages = self.app.beside.git.packages().unwrap();
            packages.versions("letterhead").len()
        }
    }

    #[test]
    fn a_project_does_not_connect_to_a_new_repository_without_the_person() {
        let mut book = Book::new("1.0.0", true);

        assert_eq!(book.app.shown_notice(), Some(ASKS));
        assert!(!book.has_pages());
        assert_eq!(book.downloaded(), 0);

        let get = book.app.notice_action();
        book.run(get);

        assert!(book.has_pages());
        assert_eq!(book.app.shown_notice(), None);
        assert!(book.app.beside.git.known.has(&address()));
    }

    #[test]
    fn a_known_repository_gives_its_packages_without_a_question() {
        let mut book = Book::new("1.0.0", true);
        book.app.beside.git.known.add(&address());
        book.app.beside.git.missing.clear();

        let get = book.app.get_missing();
        assert_eq!(book.app.shown_notice(), None);
        book.run(get);

        assert!(book.has_pages());
    }

    #[test]
    fn a_closed_question_does_not_come_again_after_each_edit() {
        let mut book = Book::new("1.0.0", true);

        send(&mut book.app, Message::DismissNotice);
        book.app.compile_now();

        assert_eq!(book.app.shown_notice(), None);
        assert_eq!(book.downloaded(), 0);
    }

    #[test]
    fn the_newest_version_from_the_tab_also_brings_the_version_of_the_book() {
        let mut book = Book::new("1.0.0", true);
        send(&mut book.app, Message::DismissNotice);

        book.tell(GitMessage::GetNewest("letterhead".to_owned()));

        assert_eq!(book.downloaded(), 2);
        assert!(book.has_pages());
    }

    #[test]
    fn a_failed_download_tells_the_reason_and_can_start_again() {
        let mut book = Book::new("3.0.0", true);

        let get = book.app.notice_action();
        book.run(get);

        let notice = book.app.shown_notice().unwrap().to_owned();
        assert!(
            notice.ends_with("has no version 3.0.0. Its newest version is 1.2.0."),
            "{notice}"
        );
        assert!(book.shows("Try again"));
        let _ = book.app.notice_action();
        assert_eq!(book.app.shown_notice(), None);
    }

    #[test]
    fn the_question_goes_away_when_the_text_does_not_use_the_package() {
        let mut book = Book::new("1.0.0", true);
        let main = book.folder.path().join("main.typ");
        fs::write(main, "Paper.").unwrap();

        let _ = book.app.open_project(book.folder.path());
        book.app.compile_now();

        assert_eq!(book.app.shown_notice(), None);
    }

    #[test]
    fn the_form_adds_the_newest_version_to_the_project() {
        let mut book = Book::new("1.2.0", false);
        assert_eq!(book.app.shown_notice(), None);
        send(
            &mut book.app,
            Message::MenuItem(crate::menu::Item::Packages),
        );

        book.tell(GitMessage::OpenForm);
        assert!(book.shows("Address of the repository"));
        book.tell(GitMessage::Address(format!("{ADDRESS} ")));
        book.tell(GitMessage::Add);

        assert!(
            book.manifest().ends_with(&format!(
                "[packages]\nletterhead = {{ git = \"{ADDRESS}\" }}\n"
            )),
            "{}",
            book.manifest()
        );
        assert!(book.has_pages());
        for words in ["Packages from Git", "The letterhead of the press.", "1.2.0"] {
            assert!(book.shows(words), "{words} does not show");
        }
    }

    #[test]
    fn an_address_that_is_not_correct_stays_in_the_form() {
        let mut book = Book::new("1.0.0", false);
        send(
            &mut book.app,
            Message::MenuItem(crate::menu::Item::Packages),
        );
        book.tell(GitMessage::OpenForm);

        book.tell(GitMessage::Address("/home/ann/paper".to_owned()));
        book.tell(GitMessage::Add);

        assert!(book.shows("The address must start with https:// or ssh://."));
        assert!(!book.manifest().contains("packages"));
    }

    #[test]
    fn a_package_gets_its_newest_version_and_goes_from_the_project() {
        let mut book = Book::new("1.0.0", true);
        let get = book.app.notice_action();
        book.run(get);
        send(
            &mut book.app,
            Message::MenuItem(crate::menu::Item::Packages),
        );
        book.tell(GitMessage::Select("letterhead".to_owned()));
        assert!(!book.shows("1.2.0"));

        book.tell(GitMessage::GetNewest("letterhead".to_owned()));
        assert_eq!(book.downloaded(), 2);
        assert!(book.shows("1.2.0"));

        book.tell(GitMessage::Remove("letterhead".to_owned()));
        assert_eq!(book.manifest(), "[project]\nname = \"Paper\"\n");
        assert!(!book.shows("Packages from Git"));
    }

    #[test]
    fn a_project_file_that_is_not_saved_stays_as_it_is() {
        let mut book = Book::new("1.0.0", true);
        let before = book.manifest();
        send(
            &mut book.app,
            Message::Files(crate::file_panel::Message::Open(MANIFEST.into())),
        );
        let text = "# A\n".to_owned();
        send(
            &mut book.app,
            Message::Editor(presswork_editor::Action::Insert(text)),
        );

        book.tell(GitMessage::Remove("letterhead".to_owned()));

        assert_eq!(book.manifest(), before);
        let notice = book.app.notice.clone().unwrap();
        assert!(notice.contains("Save presswork.toml first"), "{notice}");
    }
}
