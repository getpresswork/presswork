//! The draft of a package of the team: it opens, a book tries it, and it becomes the next
//! version (D510).

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use iced::{Element, Task};
use presswork_api::TeamPackage;
use presswork_package::{Manifest, import_versions, is_source, version_numbers, version_range};
use presswork_typst::{LOCAL_NAMESPACE, PackageName, TriedPackage};
use uuid::Uuid;

use super::notices::NoticeAction;
use super::{App, Message, Pane};
use crate::background::background;
use crate::closed_offers::{ClosedOffer, ClosedOffers};
use crate::draft_view::{self, Book, DraftView, Facts, Message as DraftMessage};
use crate::files;
use crate::i18n::FluentArgs;
use crate::open_windows::Shown;
use crate::server_dialog::{self, Problem, Shelf};
use crate::team_packages::{DraftProject, PublishProblem};
use crate::windows::Request;

const MANIFEST: &str = "typst.toml";

#[derive(Debug, Default)]
pub(super) struct Drafting {
    view: DraftView,
    /// The books in the open list.
    pub(super) books: Option<Vec<Book>>,
    trying: Option<Trying>,
    pub(super) closed: ClosedOffers,
}

/// A book that uses the draft of a package in place of the package.
#[derive(Debug)]
struct Trying {
    book: Shown,
    package: TriedPackage,
    /// The book was open. Then the draft ends when the book closes.
    was_open: bool,
}

type Change = (Range<usize>, String);

/// The draft that is open in this window.
struct Work {
    project: Uuid,
    organization: Uuid,
    root: PathBuf,
    package: String,
    base: String,
    /// The name and the version in the manifest of the package.
    manifest: Option<(String, String)>,
}

impl App {
    fn open_draft(&self) -> Option<Work> {
        let server = self.server_project.as_ref()?;
        let draft = self.server_dialog.draft_of(server.id())?;
        let (organization, _) = server.organization()?;
        let manifest = self
            .project_text(server.root(), Path::new(MANIFEST))
            .and_then(|text| Manifest::parse(&text).ok())
            .map(|manifest| (manifest.name, manifest.version));
        Some(Work {
            project: server.id(),
            organization: *organization,
            root: server.root().to_path_buf(),
            package: draft.package.clone(),
            base: draft.base.clone(),
            manifest,
        })
    }

    pub(super) fn draft_message(&mut self, message: DraftMessage) -> Task<Message> {
        match message {
            DraftMessage::Opened(result) => return self.draft_came(result),
            DraftMessage::Version(version) => self.beside.drafting.view.set_version(version),
            DraftMessage::Publish => return self.publish_draft(),
            DraftMessage::Published(result) => return self.draft_published(result),
            DraftMessage::ChooseBook => self.beside.drafting.books = Some(self.books_to_try()),
            DraftMessage::CloseBooks => self.beside.drafting.books = None,
            DraftMessage::Try(book) => self.try_in(book),
        }
        Task::none()
    }

    /// Opens the draft of a package. The server makes one if the package has none.
    pub(super) fn edit_package(&mut self, version: Uuid) -> Task<Message> {
        let teams = self.packages_view.team_packages();
        let known = teams
            .package(version)
            .and_then(|package| teams.draft_of(package));
        if let Some(project) = known {
            return self.show_draft(project);
        }
        let Some(connection) = self.connection() else {
            return Task::none();
        };
        Task::perform(
            async move {
                let (api, token) = (connection.api, connection.token);
                let problem = server_dialog::problem;
                let project = api.open_draft(&token, version).await.map_err(problem)?;
                let documents = api.documents(&token, project.id).await.map_err(problem)?;
                Ok(Box::new(Shelf {
                    organization: String::new(),
                    project,
                    documents,
                }))
            },
            |result| Message::Draft(DraftMessage::Opened(result)),
        )
    }

    fn draft_came(&mut self, result: Result<Box<Shelf>, Problem>) -> Task<Message> {
        let mut made = match result {
            Ok(made) => *made,
            Err(problem) => {
                let problem = match problem {
                    Problem::Status(404) => {
                        Problem::Refused(self.localizer.text("draft-old-server"))
                    }
                    problem => problem,
                };
                let teams = self.packages_view.team_packages_mut();
                teams.opens_draft(None);
                teams.set_problem(problem);
                return Task::none();
            }
        };
        let id = made.project.id;
        let organizations = self.server_dialog.organizations();
        made.organization = organizations
            .into_iter()
            .find(|organization| organization.id == made.project.organization_id)
            .map_or_default(|organization| organization.name);
        self.server_dialog.add_shelf(made);
        self.list_drafts();
        self.show_draft(id)
    }

    /// A draft opens beside the book that is open, because the book can then show it.
    fn show_draft(&mut self, project: Uuid) -> Task<Message> {
        self.packages_view.team_packages_mut().opens_draft(None);
        if self.project.is_some() {
            self.requests.push(Request::Show(Shown::Server(project)));
            return Task::none();
        }
        let open = server_dialog::Message::OpenProject(project);
        Task::done(Message::Server(open))
    }

    /// The Packages tab shows which packages have a draft.
    pub(super) fn list_drafts(&mut self) {
        let drafts = self.server_dialog.listed().iter().filter_map(|shelf| {
            Some(DraftProject {
                id: shelf.project.id,
                organization: shelf.project.organization_id,
                package: shelf.project.draft.as_ref()?.package.clone(),
            })
        });
        let drafts = drafts.collect();
        self.packages_view.team_packages_mut().set_drafts(drafts);
    }

    pub(super) fn close_draft(&mut self) {
        self.beside.drafting.view = DraftView::default();
        self.beside.drafting.books = None;
    }

    pub(super) fn draft_area(&self) -> Option<Element<'_, Message>> {
        let work = self.open_draft()?;
        let versions = self.versions_of(&work);
        let newest = versions
            .iter()
            .max_by_key(|version| version_numbers(version));
        let newer = newest
            .filter(|newest| version_numbers(newest) > version_numbers(&work.base))
            .cloned();
        let facts = Facts {
            next: next_version(&work, &versions),
            newer,
            administers: self
                .server_dialog
                .account(Some(work.organization))
                .administers,
            package: &work.package,
        };
        let view = self.beside.drafting.view.view(&facts, &self.localizer);
        Some(view.map(Message::Draft))
    }

    fn versions_of(&self, work: &Work) -> Vec<String> {
        let teams = self.packages_view.team_packages();
        let versions = teams.versions(work.organization, &work.package);
        versions.into_iter().map(str::to_owned).collect()
    }

    fn publish_draft(&mut self) -> Task<Message> {
        let (Some(work), Some(connection)) = (self.open_draft(), self.connection()) else {
            return Task::none();
        };
        if self.beside.drafting.view.is_busy() {
            return Task::none();
        }
        if self.texts_arrive() {
            return self.tell("draft-wait");
        }
        let versions = self.versions_of(&work);
        let typed = self.beside.drafting.view.version().map(str::trim);
        let version = typed.map_or_else(|| next_version(&work, &versions), str::to_owned);
        if let Some(trouble) = trouble(&work, &version, &versions) {
            self.beside.drafting.view.ends(Some(trouble));
            return Task::none();
        }
        if let Some(problem) = self.write_version(&work, &version) {
            self.notice = Some(problem);
            return Task::none();
        }
        // The archive has the files on the disk.
        self.save_all();
        self.beside.drafting.view.starts();
        let shared = self
            .server_project
            .as_ref()
            .map_or_else(BTreeSet::new, crate::server_project::ServerProject::current);
        let (root, organization, draft) = (work.root, work.organization, work.project);
        let publish = async move {
            let pack = move || {
                presswork_package::pack_files(&root, |path| shared.contains(path))
                    .map(|(_, archive)| archive)
            };
            let Some(archive) = background("package", pack).await else {
                let stopped = String::new();
                return Err(PublishProblem::Package("package-not-read", stopped));
            };
            let (api, token) = (connection.api, connection.token);
            let published = api.publish_package(&token, organization, archive?, Some(draft));
            Ok(published.await?)
        };
        let compile = self.request_compile();
        let publish = Task::perform(publish, |result| {
            Message::Draft(DraftMessage::Published(result.map(Box::new)))
        });
        Task::batch([compile, publish])
    }

    /// Writes the version into the manifest, and into each import of the package in its own
    /// files. Gives the text of the first problem.
    fn write_version(&mut self, work: &Work, version: &str) -> Option<String> {
        let (_, old) = work.manifest.as_ref()?;
        if old == version {
            return None;
        }
        let manifest = Path::new(MANIFEST);
        let text = self.project_text(&work.root, manifest)?;
        let place = version_range(&text)?;
        let edits = vec![(place, format!("\"{version}\""))];
        if let Some(problem) = self.edit_project_ranges(&work.root, manifest, edits) {
            return Some(problem);
        }
        self.change_versions(&work.package, |known| known == old, version)
    }

    /// Changes the version in the imports of a package in all files of the open project.
    fn change_versions(
        &mut self,
        package: &str,
        is_old: impl Fn(&str) -> bool,
        version: &str,
    ) -> Option<String> {
        let project = self.project.as_ref()?;
        let root = project.root().to_path_buf();
        let changes: Vec<(PathBuf, Vec<Change>)> = project
            .files()
            .iter()
            .filter(|file| file.to_str().is_some_and(is_source))
            .filter_map(|file| {
                let text = self.project_text(&root, file)?;
                let edits: Vec<_> = import_versions(&text, package)
                    .filter(|range| is_old(&text[range.clone()]))
                    .map(|range| (range, version.to_owned()))
                    .collect();
                (!edits.is_empty()).then(|| (file.clone(), edits))
            })
            .collect();
        changes
            .into_iter()
            .find_map(|(file, edits)| self.edit_project_ranges(&root, &file, edits))
    }

    fn draft_published(
        &mut self,
        result: Result<Box<TeamPackage>, PublishProblem>,
    ) -> Task<Message> {
        let package = match result {
            Ok(package) => *package,
            Err(problem) => {
                self.beside.drafting.view.ends(Some(problem));
                return Task::none();
            }
        };
        self.beside.drafting.view.ends(None);
        let mut args = FluentArgs::new();
        args.set("package", package.name.clone());
        args.set("version", package.version.clone());
        let words = self.localizer.format("draft-published", &args);
        self.report(words);
        let organization = package.organization_id;
        self.packages_view
            .team_packages_mut()
            .published(Ok(package));
        // The list of the projects also has the version from which the draft starts now.
        let lists = self.server_dialog.refresh().map(Message::Server);
        Task::batch([lists, self.team_packages_changed(organization)])
    }

    /// The books of the organization, and the recent books on this computer.
    fn books_to_try(&self) -> Vec<Book> {
        let organization = self.open_draft().map(|work| work.organization);
        let shared = self.server_dialog.listed().iter().filter(|shelf| {
            shelf.project.draft.is_none() && Some(shelf.project.organization_id) == organization
        });
        let shared = shared.map(|shelf| Book {
            name: shelf.project.name.clone(),
            organization: Some(shelf.organization.clone()),
            shown: Shown::Server(shelf.project.id),
        });
        let recent = self.recent.projects().iter();
        let own = recent
            .filter(|project| project.folder.is_dir())
            .map(|project| Book {
                name: project.name.clone(),
                organization: None,
                shown: Shown::Folder(project.folder.clone()),
            });
        shared.chain(own).collect()
    }

    pub(super) fn draft_books_view(&self) -> Option<Element<'_, Message>> {
        let books = self.beside.drafting.books.clone()?;
        let work = self.open_draft()?;
        let view = draft_view::books_view(&work.package, books, &self.localizer);
        Some(view.map(Message::Draft))
    }

    fn try_in(&mut self, book: Shown) {
        self.beside.drafting.books = None;
        let Some(work) = self.open_draft() else {
            return;
        };
        self.save_all();
        let package = TriedPackage {
            name: work.package,
            folder: work.root,
        };
        self.requests.push(Request::Try(book, package));
    }

    /// Other windows can show the draft in a book.
    pub(super) fn draft_saved(&mut self) {
        if let Some(server) = &self.server_project
            && self.server_dialog.draft_of(server.id()).is_some()
        {
            let root = server.root().to_path_buf();
            self.requests.push(Request::DraftSaved(root));
        }
    }

    pub(crate) fn try_package(&mut self, book: Shown, package: TriedPackage) -> Task<Message> {
        self.beside.drafting.trying = Some(Trying {
            book,
            package,
            was_open: false,
        });
        let is_open = self.tried_package().is_some() && self.preview_window.is_none();
        let pages = if is_open {
            self.show_pane(Pane::Preview)
        } else {
            Task::none()
        };
        Task::batch([pages, self.request_compile()])
    }

    pub(crate) fn tries(&self, folder: &Path) -> bool {
        self.tried_package()
            .is_some_and(|package| package.folder == folder)
    }

    /// The draft that the open book uses.
    pub(super) fn tried_package(&self) -> Option<&TriedPackage> {
        let trying = self.beside.drafting.trying.as_ref()?;
        self.is_shown(&trying.book).then_some(&trying.package)
    }

    pub(crate) fn is_shown(&self, shown: &Shown) -> bool {
        match (shown, &self.server_project, &self.project) {
            (Shown::Server(id), Some(server), _) => server.id() == *id,
            (Shown::Folder(folder), None, Some(project)) => {
                files::is_same_folder(project.root(), folder)
            }
            _ => false,
        }
    }

    /// The compilation that starts now uses the draft, if a person tries one in this book.
    pub(super) fn use_tried_package(&mut self) {
        let is_shown = self.tried_package().is_some();
        let Some(trying) = &mut self.beside.drafting.trying else {
            self.compiler.set_tried(None);
            return;
        };
        if !is_shown {
            // The book of a server opens only after the sign-in.
            if trying.was_open || self.project.is_some() {
                self.beside.drafting.trying = None;
            }
            self.compiler.set_tried(None);
            return;
        }
        trying.was_open = true;
        let package = trying.package.clone();
        let mut args = FluentArgs::new();
        args.set("package", package.name.clone());
        let words = self.localizer.format("draft-in-book", &args);
        self.compiler.set_tried(Some(package));
        self.offer_one_time(words, NoticeAction::StopDraft);
    }

    pub(super) fn stop_draft(&mut self) -> Task<Message> {
        self.beside.drafting.trying = None;
        self.request_compile()
    }

    /// Follows the packages of the team in the pages of the open project.
    pub(super) fn follow_used_packages(&mut self) -> Task<Message> {
        let own = self.open_draft().map(|work| work.package);
        if own.is_some() {
            // A book that shows the draft reads these files.
            self.keep_server_files();
        }
        let packages = self
            .compiled_analysis()
            .map_or_default(presswork_typst::Analysis::packages);
        let used: Vec<PackageName> = packages
            .into_iter()
            .filter(|package| package.namespace == LOCAL_NAMESPACE)
            .filter(|package| own.as_ref() != Some(&package.name))
            .collect();
        let needs_lists = !used.is_empty() || own.is_some();
        self.packages_view.team_packages_mut().set_used(used);
        self.offer_new_version();
        if !needs_lists {
            return Task::none();
        }
        let missing = self.packages_view.team_packages().not_asked();
        Task::batch(missing.into_iter().map(|team| self.load_team(team)))
    }

    /// Offers the newest version of a package to the open book. The book changes only after a
    /// click.
    pub(super) fn offer_new_version(&mut self) {
        let (Some(project), None) = (&self.project, self.tried_package()) else {
            return;
        };
        let book = project.root().to_path_buf();
        let teams = self.packages_view.team_packages();
        let found = teams
            .newer()
            .find(|(_, newest)| !self.beside.drafting.closed.has(&closed(&book, newest)))
            .map(|(used, newest)| (used.version.clone(), newest));
        let Some((used, newest)) = found else {
            self.end_offer(|action| matches!(action, NoticeAction::UseVersion(_)));
            return;
        };
        let mut args = FluentArgs::new();
        args.set("package", newest.name.clone());
        args.set("version", newest.version.clone());
        args.set("used", used);
        let words = self.localizer.format("draft-new-version", &args);
        self.offer_one_time(words, NoticeAction::UseVersion(newest));
    }

    pub(super) fn close_version_offer(&mut self, package: &PackageName) {
        let Some(project) = &self.project else {
            return;
        };
        let offer = closed(project.root(), package);
        self.beside.drafting.closed.add(offer);
        self.offer_new_version();
    }

    /// The open book changes to this version of the package.
    pub(super) fn use_version(&mut self, package: &PackageName) -> Task<Message> {
        if self.texts_arrive() {
            return self.tell("draft-wait");
        }
        self.follow_disk();
        let version = package.version.as_str();
        let problem = self.change_versions(&package.name, |known| known != version, version);
        if problem.is_some() {
            self.notice = problem;
        } else {
            let mut args = FluentArgs::new();
            args.set("package", package.name.clone());
            args.set("version", version.to_owned());
            let words = self.localizer.format("draft-version-used", &args);
            self.report(words);
        }
        self.request_compile()
    }
}

fn closed(book: &Path, package: &PackageName) -> ClosedOffer {
    ClosedOffer {
        book: book.to_path_buf(),
        package: package.name.clone(),
        version: package.version.clone(),
    }
}

/// The version in the manifest, or the next free number if the team has this version.
fn next_version(work: &Work, versions: &[String]) -> String {
    let newest = versions
        .iter()
        .filter_map(|version| version_numbers(version))
        .max()
        .or_else(|| version_numbers(&work.base))
        .unwrap_or_default();
    match &work.manifest {
        Some((_, own)) if version_numbers(own).is_some_and(|own| own > newest) => own.clone(),
        _ => format!("{}.{}.{}", newest[0], newest[1], newest[2] + 1),
    }
}

/// The reason why the server would not take this version of the draft.
fn trouble(work: &Work, version: &str, versions: &[String]) -> Option<PublishProblem> {
    if let Some((name, _)) = &work.manifest
        && *name != work.package
    {
        let package = work.package.clone();
        return Some(PublishProblem::Package("draft-other-name", package));
    }
    if version_numbers(version).is_none() {
        let version = version.to_owned();
        return Some(PublishProblem::Package("package-version", version));
    }
    versions
        .iter()
        .any(|known| known == version)
        .then_some(PublishProblem::Taken)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use futures::channel::mpsc::UnboundedReceiver;
    use iced_test::simulator;
    use presswork_api::live::ClientMessage;
    use presswork_api::{Membership, PackageDraft, Project, Role};

    use super::super::send;
    use super::super::server_projects::tests::{
        PROJECT, arrives, connected, document, server_text, signed_in_at,
    };
    use super::*;
    use crate::packages_view::Message as PackagesMessage;
    use crate::publish_view::Message as PublishMessage;
    use crate::server_dialog::Listed;
    use crate::testing::{Route, run_task, serve};
    use crate::workspace::Workspace;

    const PRESS: Uuid = Uuid::from_u128(1);
    const BOOK: Uuid = Uuid::from_u128(3);
    const FILES: [(&str, &str); 4] = [
        (
            "typst.toml",
            "[package]\nname = \"paper\"\nversion = \"1.0.1\"\nentrypoint = \"lib.typ\"\n",
        ),
        ("lib.typ", "#let sheet = [Laid paper]"),
        (
            "example.typ",
            "#import \"@local/paper:1.0.1\": sheet\n#sheet",
        ),
        (
            "presswork.toml",
            "[project]\nname = \"paper\"\nmain = \"example.typ\"\n",
        ),
    ];

    fn package(version: &str) -> TeamPackage {
        TeamPackage {
            id: version_numbers(version)
                .map(|[first, second, third]| {
                    Uuid::from_u128(u128::from(first * 100 + second * 10 + third))
                })
                .unwrap(),
            organization_id: PRESS,
            name: "paper".to_owned(),
            version: version.to_owned(),
            description: None,
            authors: Vec::new(),
            license: None,
            repository: None,
            compiler: None,
            size: 1,
            sha256: String::new(),
            published_by_name: None,
            published_at: jiff::Timestamp::UNIX_EPOCH,
            is_archived: false,
        }
    }

    fn draft() -> Project {
        Project {
            id: PROJECT,
            organization_id: PRESS,
            name: "paper".to_owned(),
            draft: Some(PackageDraft {
                package: "paper".to_owned(),
                base: "1.0.0".to_owned(),
            }),
        }
    }

    fn shelf(project: Project) -> Shelf {
        let documents = (10..).zip(FILES);
        Shelf {
            organization: "Field Press".to_owned(),
            documents: documents
                .map(|(id, (path, _))| document(Uuid::from_u128(id), path))
                .collect(),
            project,
        }
    }

    fn list(app: &mut App, role: Role, shelves: Vec<Shelf>) {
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
        send(
            app,
            Message::Server(server_dialog::Message::Loaded(Ok(listed))),
        );
    }

    fn has_packages(app: &mut App, versions: &[&str]) {
        let packages = versions.iter().map(|version| package(version)).collect();
        let loaded = PackagesMessage::TeamLoaded(PRESS, Ok(packages));
        send(app, Message::Packages(loaded));
    }

    /// The draft of the package, open on a server that has version 1.0.0.
    fn opened(server: &str, role: Role) -> (App, UnboundedReceiver<ClientMessage>) {
        let mut app = signed_in_at(server);
        list(&mut app, role, vec![shelf(draft())]);
        has_packages(&mut app, &["1.0.0"]);
        send(
            &mut app,
            Message::Server(server_dialog::Message::OpenProject(PROJECT)),
        );
        let receiver = connected(&mut app);
        for (id, (_, text)) in (10..).zip(FILES) {
            arrives(&mut app, Uuid::from_u128(id), &server_text(text));
        }
        app.show_workspace(Workspace::Publish);
        (app, receiver)
    }

    fn on_disk(app: &App, file: &str) -> String {
        let root = app.project.as_ref().unwrap().root();
        fs::read_to_string(root.join(file)).unwrap()
    }

    fn shows(app: &App, words: &str) -> bool {
        simulator(app.view()).find(words).is_ok()
    }

    #[test]
    fn the_draft_becomes_the_next_version_with_the_files_of_the_server() {
        let address = format!("POST /api/v1/organizations/{PRESS}/packages?draft={PROJECT}");
        let answer = serde_json::to_vec(&package("1.1.0")).unwrap();
        let server = serve(vec![Route::new(&address, answer)]);
        let (mut app, _receiver) = opened(&server, Role::Administrator);

        send(
            &mut app,
            Message::Draft(DraftMessage::Version("1.1.0".to_owned())),
        );
        let answers = run_task(app.publish_draft());
        assert!(on_disk(&app, "typst.toml").contains("version = \"1.1.0\""));
        assert!(on_disk(&app, "example.typ").contains("@local/paper:1.1.0"));
        for answer in answers {
            if matches!(answer, Message::Draft(_)) {
                send(&mut app, answer);
            }
        }

        assert_eq!(app.notice.as_deref(), Some("paper 1.1.0 is published."));
        let work = app.open_draft().unwrap();
        assert_eq!(app.versions_of(&work), ["1.1.0", "1.0.0"]);
        assert_eq!(next_version(&work, &app.versions_of(&work)), "1.1.1");
    }

    #[test]
    fn a_version_that_the_server_would_refuse_changes_no_file() {
        let (mut app, _receiver) = opened("http://127.0.0.1:9", Role::Administrator);

        for (version, words) in [
            ("1.0", "is not a correct version"),
            ("1.0.0", "had this version"),
        ] {
            let typed = DraftMessage::Version(version.to_owned());
            send(&mut app, Message::Draft(typed));
            send(&mut app, Message::Draft(DraftMessage::Publish));

            let work = app.open_draft().unwrap();
            let trouble = trouble(&work, version, &["1.0.0".to_owned()]).unwrap();
            let text = trouble.text(&app.localizer);
            assert!(text.contains(words), "{text}");
            assert!(shows(&app, &text), "{text}");
        }

        assert!(on_disk(&app, "typst.toml").contains("version = \"1.0.1\""));
        assert!(!app.beside.drafting.view.is_busy());
    }

    #[test]
    fn a_draft_with_a_different_package_name_cannot_go_out() {
        let work = |name: &str| Work {
            project: PROJECT,
            organization: PRESS,
            root: PathBuf::new(),
            package: "paper".to_owned(),
            base: "1.0.0".to_owned(),
            manifest: Some((name.to_owned(), "1.2.0".to_owned())),
        };

        assert_eq!(
            trouble(&work("sheet"), "1.2.0", &[]),
            Some(PublishProblem::Package(
                "draft-other-name",
                "paper".to_owned()
            ))
        );
        assert_eq!(trouble(&work("paper"), "1.2.0", &[]), None);
        assert_eq!(next_version(&work("paper"), &["1.1.0".to_owned()]), "1.2.0");
        assert_eq!(
            next_version(&work("paper"), &["1.3.9".to_owned()]),
            "1.3.10"
        );
    }

    #[test]
    fn the_books_get_an_edit_of_the_draft_right_after_its_own_pages() {
        let (mut app, _receiver) = opened("http://127.0.0.1:9", Role::Member);
        app.compile_now();
        let folder = app.project.as_ref().unwrap().root().to_path_buf();
        let _ = app.take_requests();

        let typed = presswork_editor::Action::Insert("// Wove\n".to_owned());
        send(&mut app, Message::Editor(typed));
        app.compile_now();

        let saved = [Request::DraftSaved(folder)];
        assert_eq!(app.take_requests(), saved);
        let texts = FILES.map(|(file, _)| on_disk(&app, file));
        assert!(texts.iter().any(|text| text.contains("// Wove")));
    }

    #[test]
    fn only_an_administrator_can_publish_the_draft() {
        for (role, can_publish) in [(Role::Administrator, true), (Role::Member, false)] {
            let (app, _receiver) = opened("http://127.0.0.1:9", role);

            assert!(shows(&app, "Draft of “paper”"));
            assert_eq!(shows(&app, "Version"), can_publish);
            for of_a_book in ["Price of one copy", "Proof links", "Cover…"] {
                assert!(!shows(&app, of_a_book), "{of_a_book}");
            }
        }
    }

    #[test]
    fn a_version_without_the_changes_of_the_draft_gives_a_warning() {
        let (mut app, _receiver) = opened("http://127.0.0.1:9", Role::Administrator);
        let words = "Version 1.0.5 was published without the changes in this draft. The draft \
                     does not have the changes of that version.";
        assert!(!shows(&app, words));

        has_packages(&mut app, &["1.0.5", "1.0.0"]);

        assert!(shows(&app, words));
    }

    #[test]
    fn a_new_draft_opens_beside_the_open_book() {
        let made = serde_json::to_vec(&draft()).unwrap();
        let documents = serde_json::to_vec(&shelf(draft()).documents).unwrap();
        let version = package("1.0.0").id;
        let server = serve(vec![
            Route::new(&format!("POST /api/v1/packages/{version}/draft"), made),
            Route::new(
                &format!("GET /api/v1/projects/{PROJECT}/documents"),
                documents,
            ),
        ]);
        let folder = tempfile::tempdir().unwrap();
        let mut app = signed_in_at(&server);
        list(&mut app, Role::Administrator, Vec::new());
        has_packages(&mut app, &["1.0.0"]);
        let _ = app.open_project(&book(folder.path(), ""));

        for message in run_task(app.edit_package(version)) {
            send(&mut app, message);
        }

        let show = Request::Show(Shown::Server(PROJECT));
        assert_eq!(app.take_requests(), std::slice::from_ref(&show));
        let _ = app.edit_package(version);
        assert_eq!(app.take_requests(), [show]);
    }

    #[test]
    fn an_older_server_without_drafts_gives_the_reason() {
        let mut app = signed_in_at("http://127.0.0.1:9");
        list(&mut app, Role::Administrator, Vec::new());
        has_packages(&mut app, &["1.0.0"]);
        let _ = app.show_pane(Pane::Packages);
        let select = PackagesMessage::SelectVersion(package("1.0.0").id);
        send(&mut app, Message::Packages(select));

        let missing = DraftMessage::Opened(Err(Problem::Status(404)));
        send(&mut app, Message::Draft(missing));

        assert!(shows(
            &app,
            "This server has an older version of Presswork, without drafts."
        ));
    }

    /// Makes a book with this text, and gives its folder.
    fn book(folder: &Path, text: &str) -> PathBuf {
        fs::write(
            folder.join("presswork.toml"),
            "[project]\nname = \"Atlas\"\n",
        )
        .unwrap();
        fs::write(folder.join("main.typ"), text).unwrap();
        folder.to_path_buf()
    }

    const USES: &str = "#import \"@local/paper:1.0.0\": sheet\n#sheet";

    fn draft_folder() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in FILES {
            fs::write(folder.path().join(path), text).unwrap();
        }
        folder
    }

    fn has_error(app: &App) -> bool {
        super::super::compiling::first_error(app.compiled.as_ref().unwrap()).is_some()
    }

    #[test]
    fn a_book_shows_the_draft_until_the_person_stops_it() {
        let (folder, package) = (tempfile::tempdir().unwrap(), draft_folder());
        let root = book(folder.path(), USES);
        let mut app = super::super::tests::compiled_app("");
        let _ = app.open_project(&root);
        app.compile_now();
        assert!(has_error(&app));

        let tried = TriedPackage {
            name: "paper".to_owned(),
            folder: package.path().to_path_buf(),
        };
        let _ = app.show_pane(Pane::Packages);
        let _ = app.try_package(Shown::Folder(root), tried);
        app.compile_now();

        assert!(app.shows_pane(Pane::Preview));
        assert!(!has_error(&app));
        assert!(app.tries(package.path()));
        assert_eq!(
            app.shown_notice(),
            Some("This book uses the draft of “paper”.")
        );
        send(&mut app, Message::Publish(PublishMessage::ExportAll));
        assert!(
            app.notice
                .as_deref()
                .unwrap()
                .starts_with("The pages use a draft.")
        );

        fs::write(package.path().join("lib.typ"), "#let sheet = missing").unwrap();
        app.compile_now();
        assert!(has_error(&app), "the book follows the files of the draft");
        fs::write(package.path().join("lib.typ"), "#let sheet = [Wove]").unwrap();
        app.compile_now();
        assert!(!has_error(&app));

        send(&mut app, Message::DismissNotice);
        send(&mut app, Message::NoticeAction);
        app.compile_now();
        assert!(has_error(&app));
        assert_eq!(app.shown_notice(), None);
    }

    #[test]
    fn a_draft_does_not_go_into_a_different_book() {
        let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (first, second) = (book(first.path(), ""), book(second.path(), ""));
        let mut app = super::super::tests::compiled_app("");
        let tried = TriedPackage {
            name: "paper".to_owned(),
            folder: PathBuf::from("draft"),
        };
        let _ = app.open_project(&first);
        let _ = app.try_package(Shown::Folder(first.clone()), tried);
        app.compile_now();
        assert!(app.tries(Path::new("draft")));

        let _ = app.open_project(&second);
        app.compile_now();
        assert_eq!(app.shown_notice(), None);
        let _ = app.open_project(&first);
        app.compile_now();

        assert!(!app.tries(Path::new("draft")));
    }

    /// A book on this computer that uses version 1.0.0, while the team has version 1.2.0.
    fn with_new_version(folder: &Path) -> App {
        let root = book(folder, USES);
        fs::write(root.join("notes.typ"), USES).unwrap();
        let mut app = signed_in_at("http://127.0.0.1:9");
        list(&mut app, Role::Member, Vec::new());
        let _ = app.open_project(&root);
        app.compile_now();
        has_packages(&mut app, &["1.2.0", "1.0.0"]);
        app
    }

    #[test]
    fn a_book_changes_to_the_new_version_only_after_a_click() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = with_new_version(folder.path());

        assert_eq!(
            app.shown_notice(),
            Some("paper 1.2.0 is published. This book uses 1.0.0.")
        );
        assert_eq!(on_disk(&app, "main.typ"), USES);
        send(&mut app, Message::NoticeAction);

        app.save_all();
        for file in ["main.typ", "notes.typ"] {
            assert!(on_disk(&app, file).contains("@local/paper:1.2.0"), "{file}");
        }
        assert_eq!(
            app.notice.as_deref(),
            Some("The book uses paper 1.2.0 now.")
        );
    }

    #[test]
    fn a_closed_offer_comes_again_only_for_a_newer_version() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = with_new_version(folder.path());

        send(&mut app, Message::DismissNotice);
        app.compile_now();
        has_packages(&mut app, &["1.2.0", "1.0.0"]);
        assert_eq!(app.shown_notice(), None);

        has_packages(&mut app, &["1.3.0", "1.2.0", "1.0.0"]);
        assert!(app.shown_notice().unwrap().starts_with("paper 1.3.0"));
    }

    #[test]
    fn the_list_of_books_has_no_drafts() {
        let folder = tempfile::tempdir().unwrap();
        let (mut app, _receiver) = opened("http://127.0.0.1:9", Role::Member);
        let atlas = Project {
            id: BOOK,
            name: "Atlas".to_owned(),
            draft: None,
            ..draft()
        };
        list(&mut app, Role::Member, vec![shelf(draft()), shelf(atlas)]);
        app.recent.add("Garden Notes", folder.path());

        send(&mut app, Message::Draft(DraftMessage::ChooseBook));

        let books = app.beside.drafting.books.clone().unwrap();
        let names: Vec<_> = books.iter().map(|book| book.name.as_str()).collect();
        assert_eq!(names, ["Atlas", "Garden Notes"]);
        let clicked = simulator(app.view()).click("Atlas").is_ok();
        assert!(clicked);
        send(
            &mut app,
            Message::Draft(DraftMessage::Try(Shown::Server(BOOK))),
        );
        let requests = app.take_requests();
        assert!(
            requests.iter().any(|request| matches!(
                request,
                Request::Try(Shown::Server(BOOK), package) if package.name == "paper"
            )),
            "{requests:?}"
        );
        assert!(app.beside.drafting.books.is_none());
    }
}
