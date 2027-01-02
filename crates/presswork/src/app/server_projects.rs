use std::fs;
use std::path::{Path, PathBuf};

use iced::Task;
use presswork_api::{Document, HouseStyleText, is_text_file};
use presswork_editor::{Action, Editor};
use presswork_project::write_whole;
use presswork_project::{MANIFEST, Project, template_files};
use presswork_python::test_files;

use super::python_cover::cover_files;
use presswork_text::{ChangeSet, Edit, Position};
use uuid::Uuid;

use super::{App, BIBLIOGRAPHY_FILE, Message, Pending, replace_in_editor, write_file};
use crate::files::{self, OpenFile};
use crate::history_view::HistoryView;
use crate::house_style_panel;
use crate::i18n::FluentArgs;
use crate::library_view::LibraryView;
use crate::live_session::{Arrived, LiveSession, State};
use crate::new_project::{self, NewProject};
use crate::proofs_view::ProofsView;
use crate::recovery::Recovery;
use crate::server_dialog::{Connection, Problem, main_document, problem_text};
use crate::server_project::{self, Listing, OnServer, Put, ServerProject, Source};
use crate::task_list::TaskList;
use crate::ticket_panel::TicketPanel;
use crate::workspace::Workspace;

impl App {
    pub(super) fn open_server_document(&mut self, document: Document) -> Task<Message> {
        let path = self
            .server_project
            .as_ref()
            .and_then(|open| open.path_of(document.id))
            .map(Path::to_path_buf)
            .or_else(|| files::project_path(&document.path).ok());
        let same = self
            .server_project
            .as_ref()
            .is_some_and(|open| open.id() == document.project_id);
        let opened = if same {
            if let Some(path) = path.clone() {
                self.start_document(&path, document);
            }
            Task::none()
        } else {
            let Some(opened) = self.open_server_project(&document) else {
                return Task::none();
            };
            opened
        };
        self.show_workspace(Workspace::Write);
        if let Some(path) = path {
            self.open_file(&path);
        }
        opened
    }

    fn open_server_project(&mut self, document: &Document) -> Option<Task<Message>> {
        let connection = self.connection()?;
        let id = document.project_id;
        let name = self.server_dialog.project_name(id).unwrap_or_default();
        let organization = self.server_dialog.organization_of(document);
        let mut documents = self.server_dialog.documents_of(id);
        if !documents.iter().any(|known| known.id == document.id) {
            documents.push(document.clone());
        }
        let Some(folder) = self.server_folder() else {
            self.notice = Some(self.localizer.text("server-project-no-folder"));
            return None;
        };
        let server = connection.api.server();
        let (mut opened, project) =
            match ServerProject::open(&folder, server, id, &name, &documents) {
                Ok(opened) => opened,
                Err(error) => {
                    tracing::warn!(%error, "The server project did not open");
                    self.notice = Some(files::error_text(&self.localizer, &error, &folder));
                    return None;
                }
            };
        tracing::info!(path = %document.path, "Server project opened");
        opened.set_organization(organization.clone());
        let organization_id = organization.as_ref().map(|(id, _)| *id);
        self.close_history();
        self.proofs = Some(ProofsView::new(id, name.clone()));
        self.tasks = Some(TaskList::new(id, name, organization_id));
        self.library = organization
            .as_ref()
            .map(|(id, name)| LibraryView::new(*id, name.clone()));
        let members = organization_id.map_or_else(Task::none, |id| {
            TicketPanel::load_members(&connection, id).map(Message::Tickets)
        });
        if let Some(live) = &mut self.live {
            live.close_documents();
            for (_, document) in opened.documents() {
                live.add_document(document.clone());
            }
            if let Some((organization, name)) = organization {
                live.join_chat(organization, name);
            }
        }
        self.recovery = Recovery::default();
        let main = project.manifest().main.clone();
        self.leave_offers();
        self.notice = self.install_project(project, Editor::new(""));
        for (path, _) in opened.documents().filter(|(path, _)| **path != main) {
            self.others.insert(path.clone(), new_file(""));
        }
        let list = opened.list(&connection).map(Message::ServerProject);
        let style = organization_id.map_or_else(Task::none, |id| {
            house_style_panel::load(&connection, id, Message::HouseStyle)
        });
        self.server_project = Some(opened);
        Some(Task::batch([
            self.request_compile(),
            self.load_library(),
            self.load_channels(),
            members,
            list,
            style,
        ]))
    }

    pub(super) fn house_style_loaded(
        &mut self,
        organization: Uuid,
        result: Result<HouseStyleText, Problem>,
    ) -> Task<Message> {
        let is_open = self
            .server_project
            .as_ref()
            .and_then(ServerProject::organization)
            .is_some_and(|(id, _)| *id == organization);
        if !is_open {
            return Task::none();
        }
        match result {
            Ok(style) if self.proofreader.set_organization_style(&style.text) => self.proofread(),
            Ok(_) => Task::none(),
            Err(problem) => {
                tracing::warn!(?problem, "The house style of the organization did not load");
                Task::none()
            }
        }
    }

    fn server_folder(&mut self) -> Option<PathBuf> {
        #[cfg(test)]
        if self.server_folder.is_none() {
            let folder = tempfile::tempdir().unwrap();
            self.server_folder = Some(folder.path().to_path_buf());
            self.test_folder = Some(folder);
        }
        self.server_folder.clone()
    }

    pub(crate) fn connection(&self) -> Option<Connection> {
        self.live.as_ref().map(|live| live.connection().clone())
    }

    pub(super) fn follow_server_project(&mut self) -> Task<Message> {
        if self.server_project.is_none() {
            return Task::none();
        }
        let manifest = self.read_server_manifest();
        let (Some(server), Some(live)) = (&self.server_project, &mut self.live) else {
            return manifest;
        };
        let document = self
            .file
            .as_deref()
            .and_then(|file| server.document(file))
            .cloned();
        let id = document.as_ref().map(|document| document.id);
        if live.document().map(|shown| shown.id) == id {
            return manifest;
        }
        let organization = server.organization().map(|(id, _)| *id);
        live.show_document(id);
        let connection = live.connection().clone();
        let Some(document) = document else {
            self.tickets.close_document();
            self.close_history();
            return manifest;
        };
        self.tickets.open_document(document.id);
        self.tickets.set_organization(organization);
        self.numbers.set_organization(organization);
        let tickets = self.tickets.load(&connection).map(Message::Tickets);
        let elsewhere = self.load_project_tickets();
        let mut history = HistoryView::new(
            document.project_id,
            document.id,
            jiff::tz::TimeZone::system(),
        );
        let revisions = history.load(&connection).map(Message::History);
        self.history = Some(history);
        Task::batch([manifest, tickets, elsewhere, revisions])
    }

    fn read_server_manifest(&mut self) -> Task<Message> {
        let changed = self
            .server_project
            .as_mut()
            .is_some_and(ServerProject::take_manifest_change);
        let (true, Some(server), Some(project)) = (changed, &self.server_project, &self.project)
        else {
            return Task::none();
        };
        let root = server.root().to_path_buf();
        let next = match Project::open(&root) {
            Ok(next) if server.document(&next.manifest().main).is_some() => next,
            Ok(_) => {
                tracing::warn!("The main file of the manifest is not on the server");
                return Task::none();
            }
            Err(error) => {
                tracing::warn!(%error, "The manifest of the server project was not read");
                return Task::none();
            }
        };
        if next.manifest() == project.manifest() {
            return Task::none();
        }
        let before = project.manifest().main.clone();
        let main = next.manifest().main.clone();
        self.project = Some(next);
        self.publish.clear();
        let backend = self.backend();
        self.compiler.open(&root, &main, backend);
        if main != before && self.file.as_ref() == Some(&before) {
            self.open_file(&main);
        }
        Task::batch([self.give_bibliography(), self.request_compile()])
    }

    pub(super) fn send_manifest(&mut self) -> Task<Message> {
        let path = Path::new(MANIFEST);
        let Some(server) = &self.server_project else {
            return Task::none();
        };
        let root = server.root().to_path_buf();
        let Ok(text) = files::read_text(&root.join(path)) else {
            return Task::none();
        };
        if server.document(path).is_none() {
            self.others.insert(path.to_path_buf(), new_file(&text));
            return self.make_on_server(path);
        }
        self.send_text(&root, path, text);
        Task::none()
    }

    /// Gives the text of a file in the folder to the editor and to the other persons.
    fn send_text(&mut self, root: &Path, path: &Path, text: String) {
        let (editor, saved) = if self.file.as_deref() == Some(path) {
            (&mut self.editor, &mut self.saved)
        } else if let Some(open) = self.others.get_mut(path) {
            (&mut open.editor, &mut open.saved)
        } else {
            return;
        };
        let before = editor.document().buffer().text();
        if *before == *text {
            return;
        }
        let author = editor.suggesting().map(str::to_owned);
        editor.set_suggesting(None);
        let all = Position::new(0)..Position::new(before.len());
        let replaced = replace_in_editor(
            root,
            path,
            editor,
            saved,
            vec![(all, text)],
            &self.localizer,
        );
        editor.set_suggesting(author);
        if let Some(changes) = &replaced.changes {
            self.share_in(path, changes);
        }
    }

    pub(super) fn tests_start(&mut self) {
        if let Some(server) = &mut self.server_project {
            server.tests_start(test_files(server.root()));
        }
    }

    /// Gives the files that the tests wrote into the folder to the other persons.
    pub(super) fn share_test_files(&mut self) -> Task<Message> {
        let Some(server) = &self.server_project else {
            return Task::none();
        };
        let root = server.root().to_path_buf();
        let files = test_files(&root);
        Task::batch(files.iter().map(|path| self.share_file(&root, path)))
    }

    /// Gives the cover that a script drew, and its source, to the other persons.
    pub(super) fn share_cover_files(&mut self) -> Task<Message> {
        let Some(server) = &self.server_project else {
            return Task::none();
        };
        let root = server.root().to_path_buf();
        let files = cover_files(&root);
        Task::batch(files.iter().map(|path| self.share_file(&root, path)))
    }

    fn share_file(&mut self, root: &Path, path: &Path) -> Task<Message> {
        let connection = self.connection();
        let (Some(server), Some(connection)) = (&self.server_project, connection) else {
            return Task::none();
        };
        match server.compare(path) {
            // The text that a person types now is newer than the file.
            OnServer::Text if self.waits_for_a_save(path) => Task::none(),
            OnServer::Text => {
                if let Ok(text) = files::read_text(&root.join(path)) {
                    self.send_text(root, path, text);
                }
                Task::none()
            }
            OnServer::File { is_older: true } => {
                server.upload(&connection, path).map(Message::ServerProject)
            }
            OnServer::File { is_older: false } => Task::none(),
            OnServer::Missing => self.add_to_server(root, path),
        }
    }

    fn waits_for_a_save(&self, path: &Path) -> bool {
        if self.file.as_deref() == Some(path) {
            return self.editor.revision() != self.saved;
        }
        self.others
            .get(path)
            .is_some_and(|open| open.editor.revision() != open.saved)
    }

    /// Returns `true` if the folder does not have all texts of the server yet.
    pub(super) fn texts_arrive(&self) -> bool {
        self.server_project.is_some()
            && self.live.as_ref().is_some_and(|live| {
                matches!(live.link(), State::Live | State::Connecting) && !live.is_complete()
            })
    }

    pub(super) fn server_files_wait(&self) -> bool {
        self.server_project.is_some()
            && (self.editor.revision() != self.saved
                || self
                    .others
                    .values()
                    .any(|open| open.editor.revision() != open.saved))
    }

    pub(super) fn keep_server_files(&mut self) {
        let (Some(server), Some(live)) = (&mut self.server_project, &self.live) else {
            return;
        };
        let root = server.root().to_path_buf();
        let (mut manifest, mut has_written) = (false, false);
        let current = self
            .file
            .as_ref()
            .map(|file| (file, &self.editor, &mut self.saved));
        let others = self
            .others
            .iter_mut()
            .map(|(path, open)| (path, &open.editor, &mut open.saved));
        for (path, editor, saved) in current.into_iter().chain(others) {
            let arrived = server
                .document(path)
                .is_some_and(|document| live.has_text(document.id));
            if !arrived || editor.revision() == *saved {
                continue;
            }
            if write_file(&root, path, editor).is_ok() {
                *saved = editor.revision();
                has_written = true;
                manifest = manifest || path.as_path() == Path::new(MANIFEST);
            }
        }
        if manifest {
            server.note_manifest_change();
        }
        if has_written {
            self.draft_saved();
        }
    }

    pub(super) fn remote_text(&mut self, arrived: Arrived, waited: bool) -> Task<Message> {
        let path = self
            .server_project
            .as_ref()
            .and_then(|server| server.path_of(arrived.document))
            .map(Path::to_path_buf);
        let Some(path) = path else {
            return Task::none();
        };
        let editor = if self.file.as_ref() == Some(&path) {
            &mut self.editor
        } else if let Some(open) = self.others.get_mut(&path) {
            &mut open.editor
        } else {
            return Task::none();
        };
        let revision = editor.revision();
        if let Err(error) = editor.apply_remote(&arrived.changes, Some(arrived.suggestions)) {
            tracing::error!(%error, "A remote change does not agree with the editor");
        }
        let changed = editor.revision() != revision;
        if changed {
            self.text_arrived(&path);
            self.keep_page_lines();
        }
        if changed && path == Path::new(MANIFEST) {
            self.keep_server_files();
        }
        let complete = self.live.as_ref().is_some_and(LiveSession::is_complete);
        if complete && waited {
            return self.request_compile();
        }
        if complete && changed {
            return self.compile_after_change(Some(&path));
        }
        Task::none()
    }

    pub(super) fn share_in(&mut self, path: &Path, changes: &ChangeSet) {
        let document = self
            .server_project
            .as_ref()
            .and_then(|server| server.document(path))
            .map(|document| document.id);
        let (Some(document), Some(live)) = (document, &mut self.live) else {
            return;
        };
        let editor = if self.file.as_deref() == Some(path) {
            &self.editor
        } else if let Some(open) = self.others.get(path) {
            &open.editor
        } else {
            return;
        };
        if let Err(error) = live.local_in(document, changes, editor.document().suggestions()) {
            tracing::warn!(%error, "A local change did not go into the live document");
        }
    }

    fn start_document(&mut self, path: &Path, document: Document) {
        let id = document.id;
        let (Some(server), Some(live)) = (&mut self.server_project, &mut self.live) else {
            return;
        };
        if server.document(path).map(|known| known.id) != Some(id) {
            server.add(document.clone());
        }
        if live.has_document(id) {
            return;
        }
        live.add_document(document);
        if self.file.as_deref() != Some(path) {
            self.others
                .entry(path.to_path_buf())
                .or_insert_with(|| new_file(""));
        }
        self.share_whole(path);
    }

    fn share_whole(&mut self, path: &Path) {
        let editor = if self.file.as_deref() == Some(path) {
            &self.editor
        } else if let Some(open) = self.others.get(path) {
            &open.editor
        } else {
            return;
        };
        let text = editor.document().buffer().text();
        if text.is_empty() {
            return;
        }
        match ChangeSet::new(0, [Edit::insert(Position::new(0), &*text)]) {
            Ok(changes) => self.share_in(path, &changes),
            Err(error) => {
                tracing::error!(%error, "The text of a new file did not go to the server");
            }
        }
    }

    pub(super) fn list_server_project(&self, project: Option<Uuid>) -> Task<Message> {
        let (Some(server), Some(live)) = (&self.server_project, &self.live) else {
            return Task::none();
        };
        if project.is_some_and(|project| project != server.id()) {
            return Task::none();
        }
        server.list(live.connection()).map(Message::ServerProject)
    }

    pub(super) fn server_project_message(
        &mut self,
        message: server_project::Message,
    ) -> Task<Message> {
        if let server_project::Message::Picked(folder, picked) = message {
            return self.add_files(&folder, &picked);
        }
        if let server_project::Message::Put(source, result) = message {
            return self.project_put(source.as_deref(), result);
        }
        let Some(server) = &self.server_project else {
            return Task::none();
        };
        let (open, changes) = (server.id(), server.changes());
        match message {
            server_project::Message::Listed(project, asked, result)
                if project == open && asked == changes =>
            {
                match result {
                    Ok(listing) => self.server_listing(listing),
                    Err(problem) => {
                        tracing::warn!(?problem, "The files of the server project did not come");
                        Task::none()
                    }
                }
            }
            server_project::Message::Kept(project, Ok(kept)) if project == open && kept > 0 => {
                self.refresh_files();
                self.request_compile()
            }
            server_project::Message::Made(project, path, result) if project == open => {
                if let Some(server) = &mut self.server_project {
                    server.made(&path);
                }
                match result {
                    Ok(document) => self.start_document(&path, document),
                    Err(problem) => {
                        self.drop_file(&path);
                        self.server_refused(&problem);
                    }
                }
                Task::none()
            }
            server_project::Message::Changed(project, Err(problem))
            | server_project::Message::Kept(project, Err(problem))
                if project == open =>
            {
                self.server_refused(&problem);
                self.list_server_project(None)
            }
            _ => Task::none(),
        }
    }

    /// The list of task templates for the organization that the dialog shows.
    pub(crate) fn load_plans(&self) -> Task<Message> {
        let organization = self.new_project.as_ref().and_then(NewProject::organization);
        let (Some((organization, _)), Some(connection)) = (organization, self.connection()) else {
            return Task::none();
        };
        let Connection { api, token, .. } = connection;
        let load = async move { api.task_templates(&token, organization).await };
        Task::future(load).then(move |plans| match plans {
            Ok(plans) => {
                let loaded = new_project::Message::PlansLoaded(organization, plans);
                Task::done(Message::NewProject(loaded))
            }
            Err(error) => {
                tracing::warn!(%error, "The list of task templates did not load");
                Task::none()
            }
        })
    }

    pub(super) fn make_server_project(&mut self) -> Task<Message> {
        let Some(dialog) = self.new_project.as_ref().filter(|dialog| dialog.is_ready()) else {
            return Task::none();
        };
        if dialog.source().is_none() {
            return self.after_question(Pending::PutOnServer);
        }
        self.save_all();
        if self.is_saved() {
            return self.put_on_server();
        }
        self.new_project = None;
        Task::none()
    }

    pub(super) fn put_on_server(&mut self) -> Task<Message> {
        let connection = self.connection();
        let (Some(dialog), Some(connection)) = (&mut self.new_project, connection) else {
            return Task::none();
        };
        let Some(organization) = dialog.organization().filter(|_| dialog.is_ready()) else {
            return Task::none();
        };
        let name = dialog.name().to_owned();
        let source = dialog.source().map_or_else(
            || Source::Files(template_files(dialog.template, &name)),
            |root| Source::Folder(root.to_path_buf()),
        );
        let tasks = dialog.tasks();
        dialog.start();
        server_project::put(&connection, organization, name, source, tasks)
            .map(Message::ServerProject)
    }

    fn project_put(
        &mut self,
        source: Option<&Path>,
        result: Result<Put, Problem>,
    ) -> Task<Message> {
        let put = match result {
            Ok(put) => put,
            Err(problem) => {
                if let Some(dialog) = &mut self.new_project {
                    dialog.refuse(problem_text(&problem, &self.localizer));
                }
                return Task::none();
            }
        };
        self.new_project = None;
        self.server_dialog.add_shelf(put.shelf.clone());
        let documents = &put.shelf.documents;
        let Some(document) = main_document(documents).or_else(|| documents.first()) else {
            return Task::none();
        };
        let Some(opened) = self.open_server_project(document) else {
            return Task::none();
        };
        self.give_texts(source, put.texts);
        if !put.refused.is_empty() {
            let mut args = FluentArgs::new();
            args.set("files", put.refused.join(", "));
            self.notice = Some(self.localizer.format("share-refused", &args));
        } else if put.without_tasks {
            self.notice = Some(self.localizer.text("new-project-tasks-missing"));
        }
        Task::batch([opened, self.request_compile()])
    }

    fn give_texts(&mut self, source: Option<&Path>, texts: Vec<(PathBuf, String)>) {
        let Some(root) = self
            .server_project
            .as_ref()
            .map(|server| server.root().to_path_buf())
        else {
            return;
        };
        for (path, text) in texts {
            let editor = match source {
                Some(source) => self.restored_editor(source, &path, &text).0,
                None => Editor::new(&text),
            };
            if let Err(error) = write_whole(&root.join(&path), &text) {
                tracing::warn!(%error, path = %path.display(), "The copy of a file was not written");
            }
            let saved = editor.revision();
            if self.file.as_ref() == Some(&path) {
                self.editor = editor;
                self.saved = saved;
            } else {
                self.others.insert(path.clone(), OpenFile { editor, saved });
            }
            self.share_whole(&path);
        }
        self.apply_suggesting();
        if let Some(server) = &mut self.server_project {
            server.note_manifest_change();
        }
    }

    fn server_refused(&mut self, problem: &Problem) {
        let mut args = FluentArgs::new();
        args.set("problem", problem_text(problem, &self.localizer));
        self.notice = Some(self.localizer.format("server-project-problem", &args));
    }

    fn drop_file(&mut self, path: &Path) {
        let Some((root, main)) = self.project.as_ref().map(|project| {
            (
                project.root().to_path_buf(),
                project.manifest().main.clone(),
            )
        }) else {
            return;
        };
        if self.file.as_deref() == Some(path) {
            self.open_file(&main);
        }
        self.others.remove(path);
        if path == Path::new(MANIFEST) {
            return;
        }
        self.removed_files.push(path.to_path_buf());
        if let Err(error) = fs::remove_file(root.join(path)) {
            tracing::warn!(%error, path = %path.display(), "The file stays in the folder");
        }
        self.refresh_files();
    }

    fn server_listing(&mut self, listing: Listing) -> Task<Message> {
        let main = self
            .project
            .as_ref()
            .map(|project| project.manifest().main.clone());
        let (Some(server), Some(live)) = (&mut self.server_project, &mut self.live) else {
            return Task::none();
        };
        let changes = server.apply(listing);
        let files = server
            .keep_files(live.connection())
            .map(Message::ServerProject);
        for (_, id) in &changes.removed {
            live.remove_document(*id);
        }
        for (path, _) in changes.removed {
            if self.file.as_ref() == Some(&path)
                && let Some(main) = main.as_ref().filter(|main| **main != path)
            {
                self.open_file(main);
            }
            self.others.remove(&path);
            self.removed_files.push(path);
        }
        for (old, new) in changes.renamed {
            self.move_open_file(&old, &new);
        }
        for (path, document) in changes.added {
            if self
                .server_project
                .as_ref()
                .is_some_and(|server| !server.makes(&path))
            {
                self.await_text(&path);
            }
            self.start_document(&path, document);
        }
        self.refresh_files();
        Task::batch([self.request_compile(), files])
    }

    pub(super) fn share_new_file(&mut self, path: &Path, text: &str) -> Task<Message> {
        if self.server_project.is_none() {
            return Task::none();
        }
        self.others.insert(path.to_path_buf(), new_file(text));
        self.make_on_server(path)
    }

    pub(super) fn make_on_server(&mut self, path: &Path) -> Task<Message> {
        let Some(connection) = self.connection() else {
            return Task::none();
        };
        let Some(server) = &mut self.server_project else {
            return Task::none();
        };
        let made = server.make(&connection, path.to_path_buf());
        self.others
            .entry(path.to_path_buf())
            .or_insert_with(|| new_file(""));
        made.map(Message::ServerProject)
    }

    pub(super) fn rename_on_server(&mut self, old: &Path, new: &Path) -> Task<Message> {
        let connection = self.connection();
        let (Some(server), Some(connection)) = (&mut self.server_project, connection) else {
            return Task::none();
        };
        server
            .rename(&connection, old, new)
            .map(Message::ServerProject)
    }

    pub(super) fn delete_on_server(&mut self, path: &Path) -> Task<Message> {
        let connection = self.connection();
        let (Some(server), Some(connection)) = (&mut self.server_project, connection) else {
            return Task::none();
        };
        let document = server.document(path).map(|document| document.id);
        if let (Some(document), Some(live)) = (document, &mut self.live) {
            live.remove_document(document);
        }
        server.delete(&connection, path).map(Message::ServerProject)
    }

    pub(super) fn pick_files(&self, folder: PathBuf) -> Task<Message> {
        let title = self.localizer.text("files-add-title");
        files::pick_files(self.main_window, title).map(move |picked| {
            Message::ServerProject(server_project::Message::Picked(folder.clone(), picked))
        })
    }

    pub(super) fn add_files(&mut self, folder: &Path, picked: &[PathBuf]) -> Task<Message> {
        let Some(root) = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf())
        else {
            return Task::none();
        };
        let mut tasks = Vec::new();
        for source in picked {
            match files::copy_into(&root, folder, source) {
                Ok(path) => {
                    tracing::info!(path = %path.display(), "File added");
                    tasks.push(self.add_to_server(&root, &path));
                }
                Err(error) => {
                    let name = source.file_name().unwrap_or_default().to_string_lossy();
                    self.notice = Some(files::file_error_text(&self.localizer, error, &name));
                }
            }
        }
        self.refresh_files();
        tasks.push(self.request_compile());
        Task::batch(tasks)
    }

    pub(super) fn add_to_server(&mut self, root: &Path, path: &Path) -> Task<Message> {
        let Some(connection) = self.connection() else {
            return Task::none();
        };
        let Some(server) = &self.server_project else {
            return Task::none();
        };
        let text = is_text_file(path)
            .then(|| files::read_text(&root.join(path)).ok())
            .flatten();
        let Some(text) = text else {
            return server.upload(&connection, path).map(Message::ServerProject);
        };
        self.others.insert(path.to_path_buf(), new_file(&text));
        self.make_on_server(path)
    }

    pub(super) fn only_reads(&self, path: &Path) -> bool {
        self.server_project
            .as_ref()
            .is_some_and(|server| server.only_reads(path))
    }

    /// The words about a file that the editor shows but cannot change.
    fn read_only(&self) -> Option<String> {
        let file = self.file.as_deref().filter(|file| self.only_reads(file))?;
        let id = if file == Path::new(BIBLIOGRAPHY_FILE) {
            "files-from-library"
        } else {
            "files-only-on-server"
        };
        let mut args = FluentArgs::new();
        args.set("file", files::display_path(file));
        Some(self.localizer.format(id, &args))
    }

    pub(super) fn refuses(&mut self, action: &Action) -> bool {
        let Some(words) = action.changes_text().then(|| self.read_only()).flatten() else {
            return false;
        };
        self.notice = Some(words);
        true
    }

    /// The first change of the project file puts it on the server.
    pub(super) fn share_manifest(&mut self) -> Task<Message> {
        let path = Path::new(MANIFEST);
        let is_new = self.file.as_deref() == Some(path)
            && self
                .server_project
                .as_ref()
                .is_some_and(|server| server.document(path).is_none() && !server.makes(path));
        if is_new {
            self.make_on_server(path)
        } else {
            Task::none()
        }
    }

    /// The text of the server takes the place of the text of this computer.
    fn await_text(&mut self, path: &Path) {
        if self.file.as_deref() == Some(path) {
            self.editor = Editor::new("");
            self.saved = self.editor.revision();
            self.apply_suggesting();
        } else if let Some(open) = self.others.get_mut(path) {
            *open = new_file("");
        }
    }

    pub(super) fn show_library_text(&mut self, text: &str) {
        let path = Path::new(BIBLIOGRAPHY_FILE);
        if self.file.as_deref() == Some(path) {
            if *self.editor.document().buffer().text() != *text {
                self.editor = Editor::new(text);
                self.saved = self.editor.revision();
                self.apply_suggesting();
            }
        } else if let Some(open) = self.others.get_mut(path) {
            *open = new_file(text);
        }
    }
}

fn new_file(text: &str) -> OpenFile {
    let editor = Editor::new(text);
    OpenFile {
        saved: editor.revision(),
        editor,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use futures::channel::mpsc;
    use presswork_api::live::{ClientMessage, ServerMessage};
    use presswork_api::{Membership, ProjectFile, Role};
    use presswork_client::Api;
    use presswork_sync::TextDocument;

    use super::super::send;
    use super::*;
    use crate::file_panel;
    use crate::live_session;
    use crate::project_search;
    use crate::server_dialog::{self, Listed, Shelf};
    use crate::{menu, new_project};

    pub(in crate::app) const PROJECT: Uuid = Uuid::from_u128(2);
    const PRESS: Uuid = Uuid::from_u128(1);
    pub(in crate::app) const MAIN: Uuid = Uuid::from_u128(4);
    pub(in crate::app) const CHAPTER: Uuid = Uuid::from_u128(5);
    const SETTINGS: Uuid = Uuid::from_u128(6);

    pub(in crate::app) fn document(id: Uuid, path: &str) -> Document {
        Document {
            id,
            project_id: PROJECT,
            path: path.to_owned(),
        }
    }

    pub(in crate::app) fn documents() -> Vec<Document> {
        vec![
            document(CHAPTER, "chapters/one.typ"),
            document(MAIN, "main.typ"),
            document(SETTINGS, MANIFEST),
        ]
    }

    fn signed_in() -> App {
        signed_in_at("https://press.example.com")
    }

    pub(in crate::app) fn signed_in_at(server: &str) -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        app.live = Some(LiveSession::new(Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }));
        let connection = app.connection().unwrap();
        let _ = app.server_dialog.resume(connection);
        app
    }

    fn project_listed() -> Message {
        let shelf = Shelf {
            organization: "Field Press".to_owned(),
            project: presswork_api::Project {
                id: PROJECT,
                organization_id: PRESS,
                name: "Field Notes".to_owned(),
                draft: None,
            },
            documents: documents(),
        };
        let listed = Listed {
            memberships: vec![Membership {
                organization_id: PRESS,
                name: "Field Press".to_owned(),
                role: Role::Member,
                role_name: None,
                permissions: None,
            }],
            shelves: vec![shelf],
            me: None,
        };
        Message::Server(server_dialog::Message::Loaded(Ok(listed)))
    }

    pub(in crate::app) fn connected(app: &mut App) -> mpsc::UnboundedReceiver<ClientMessage> {
        let (sender, mut receiver) = mpsc::unbounded();
        send(app, Message::Live(live_session::Event::Ready(sender)));
        send(app, Message::Live(live_session::Event::Connected(7)));
        sent(&mut receiver);
        receiver
    }

    /// The app of a person who opens the project. The folder keeps the unsent texts.
    fn opened_in(folder: &Path) -> (App, mpsc::UnboundedReceiver<ClientMessage>) {
        let mut app = signed_in();
        app.beside.unsent_texts = Some(folder.to_path_buf());
        app.start_live(app.connection().unwrap());
        send(&mut app, project_listed());
        send(
            &mut app,
            Message::Server(server_dialog::Message::OpenProject(PROJECT)),
        );
        let receiver = connected(&mut app);
        (app, receiver)
    }

    #[test]
    fn words_without_a_connection_are_in_the_book_after_a_close() {
        let folder = tempfile::tempdir().unwrap();
        let server = server_text("= Notes");
        let (mut last, _receiver) = opened_in(folder.path());
        arrives(&mut last, MAIN, &server);
        send(&mut last, Message::Live(live_session::Event::Disconnected));
        send(&mut last, insert("Late. "));
        assert_eq!(text_of(&last), "Late. = Notes");
        drop(last);

        let (mut app, mut receiver) = opened_in(folder.path());
        arrives(&mut app, MAIN, &server);

        assert_eq!(text_of(&app), "Late. = Notes");
        let messages = sent(&mut receiver);
        let is_change = |message: &ClientMessage| matches!(message, ClientMessage::Updates { document, .. } if *document == MAIN);
        assert!(messages.iter().any(is_change), "{messages:?}");
    }

    #[test]
    fn after_a_sudden_stop_a_server_project_opens_again_with_its_cursor() {
        let (mut last, _receiver) = opened();
        all_arrive(&mut last);
        send(
            &mut last,
            Message::Files(file_panel::Message::Open(PathBuf::from("chapters/one.typ"))),
        );
        send(
            &mut last,
            Message::Editor(presswork_editor::Action::MoveTo {
                position: Position::new(4),
                extend: false,
                goal: None,
            }),
        );
        let before = last.open_window();

        let mut app = signed_in();
        let _ = app.reopen(before.clone());
        assert_eq!(app.open_window(), before);
        send(&mut app, project_listed());
        assert_eq!(app.open_window(), before);
        let _receiver = connected(&mut app);
        all_arrive(&mut app);

        assert_eq!(app.file.as_deref(), Some(Path::new("chapters/one.typ")));
        assert_eq!(app.cursor().offset(), 4);
        assert_eq!(app.open_window(), before);
    }

    pub(in crate::app) fn opened() -> (App, mpsc::UnboundedReceiver<ClientMessage>) {
        opened_at("https://press.example.com")
    }

    pub(in crate::app) fn opened_at(server: &str) -> (App, mpsc::UnboundedReceiver<ClientMessage>) {
        let mut app = signed_in_at(server);
        send(&mut app, project_listed());
        send(
            &mut app,
            Message::Server(server_dialog::Message::OpenProject(PROJECT)),
        );
        let receiver = connected(&mut app);
        (app, receiver)
    }

    pub(in crate::app) fn sent(
        receiver: &mut mpsc::UnboundedReceiver<ClientMessage>,
    ) -> Vec<ClientMessage> {
        let mut messages = Vec::new();
        while let Ok(message) = receiver.try_recv() {
            messages.push(message);
        }
        messages
    }

    pub(in crate::app) fn server_text(text: &str) -> TextDocument {
        let mut server = TextDocument::new();
        server
            .apply(
                &ChangeSet::new(0, [Edit::insert(Position::new(0), text)]).unwrap(),
                None,
            )
            .unwrap();
        server
    }

    pub(in crate::app) fn arrives(app: &mut App, document: Uuid, server: &TextDocument) {
        send(
            app,
            Message::Live(live_session::Event::Received(ServerMessage::Subscribed {
                document,
                version: server.version(),
                data: server
                    .updates_since(&TextDocument::new().version())
                    .unwrap(),
            })),
        );
    }

    pub(in crate::app) fn all_arrive(app: &mut App) -> TextDocument {
        let chapter = server_text("= On paper");
        arrives(app, CHAPTER, &chapter);
        arrives(
            app,
            MAIN,
            &server_text("#include \"chapters/one.typ\"\n#image(\"press.png\")"),
        );
        arrives(
            app,
            SETTINGS,
            &server_text("[project]\nname = \"The Notes\"\n"),
        );
        chapter
    }

    fn chapter() -> PathBuf {
        Path::new("chapters").join("one.typ")
    }

    pub(in crate::app) fn text_of(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    fn insert(text: &str) -> Message {
        Message::Editor(presswork_editor::Action::Insert(text.to_owned()))
    }

    pub(in crate::app) fn listed(app: &mut App, documents: Vec<Document>, files: Vec<ProjectFile>) {
        let changes = app.server_project.as_ref().unwrap().changes();
        send(
            app,
            Message::ServerProject(server_project::Message::Listed(
                PROJECT,
                changes,
                Ok(Listing { documents, files }),
            )),
        );
    }

    const RULE: &str = "[[rule]]\ntext = \"colour\"\nreplacement = \"color\"\n";

    fn style(text: &str) -> HouseStyleText {
        HouseStyleText {
            text: text.to_owned(),
            ..HouseStyleText::default()
        }
    }

    #[test]
    fn a_server_project_uses_the_house_style_of_its_organization() {
        let (mut app, _receiver) = opened();

        send(
            &mut app,
            Message::HouseStyle(PROJECT, Ok(style("# Other\n"))),
        );
        send(
            &mut app,
            Message::HouseStyle(PRESS, Err(Problem::Unreachable)),
        );
        assert!(app.proofreader.set_organization_style(RULE));
        assert!(app.proofreader.set_organization_style(""));

        send(&mut app, Message::HouseStyle(PRESS, Ok(style(RULE))));
        assert!(!app.proofreader.set_organization_style(RULE));
    }

    #[test]
    fn a_house_style_that_an_administrator_saves_works_immediately() {
        let (mut app, _receiver) = opened();

        send(
            &mut app,
            Message::Admin(crate::admin_panel::Message::HouseStyle(
                house_style_panel::Message::Saved(PRESS, Ok(style(RULE))),
            )),
        );

        assert!(!app.proofreader.set_organization_style(RULE));
    }

    #[test]
    fn a_server_project_opens_with_all_its_files() {
        let (mut app, _receiver) = opened();

        all_arrive(&mut app);

        let project = app.project.as_ref().unwrap();
        assert_eq!(project.manifest().name, "The Notes");
        assert!(project.files().contains(&chapter()));
        assert!(text_of(&app).starts_with("#include"));
        send(
            &mut app,
            Message::Files(file_panel::Message::Open(chapter())),
        );
        assert_eq!(text_of(&app), "= On paper");
        assert_eq!(app.live.as_ref().unwrap().document().unwrap().id, CHAPTER);
        assert_eq!(app.tickets.document(), Some(CHAPTER));
    }

    #[test]
    fn an_edit_goes_to_the_file_that_the_editor_shows() {
        let (mut app, mut receiver) = opened();
        let mut server = all_arrive(&mut app);
        send(
            &mut app,
            Message::Files(file_panel::Message::Open(chapter())),
        );
        sent(&mut receiver);

        send(&mut app, insert("Late "));

        let updates: Vec<ClientMessage> = sent(&mut receiver)
            .into_iter()
            .filter(|message| matches!(message, ClientMessage::Updates { .. }))
            .collect();
        let [ClientMessage::Updates { document, data, .. }] = updates.as_slice() else {
            panic!("one update must go to the server: {updates:?}");
        };
        assert_eq!(*document, CHAPTER);
        server.merge(data).unwrap();
        assert_eq!(server.text(), "Late = On paper");
    }

    #[test]
    fn a_change_of_another_person_goes_into_a_file_that_is_not_shown() {
        let (mut app, _receiver) = opened();
        let mut server = all_arrive(&mut app);
        let data = server
            .apply(
                &ChangeSet::new(10, [Edit::insert(Position::new(10), " and ink")]).unwrap(),
                None,
            )
            .unwrap();

        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Updates {
                document: CHAPTER,
                data,
            })),
        );
        send(&mut app, Message::KeepUnsaved);

        let root = app.project.as_ref().unwrap().root().to_path_buf();
        assert_eq!(
            fs::read_to_string(root.join(chapter())).unwrap(),
            "= On paper and ink"
        );
        assert!(app.is_saved());
    }

    #[test]
    fn text_that_did_not_come_yet_does_not_replace_the_kept_copy() {
        let (mut app, _receiver) = opened();
        let root = app.project.as_ref().unwrap().root().to_path_buf();
        fs::write(root.join("main.typ"), "Kept.").unwrap();
        send(&mut app, insert("x"));

        send(&mut app, Message::KeepUnsaved);

        assert_eq!(fs::read_to_string(root.join("main.typ")).unwrap(), "Kept.");
    }

    #[test]
    fn a_new_file_goes_to_the_server_with_the_text_that_was_typed_before_the_answer() {
        let (mut app, mut receiver) = opened();
        all_arrive(&mut app);
        send(&mut app, Message::Files(file_panel::Message::New));
        send(
            &mut app,
            Message::Files(file_panel::Message::Name("two.typ".to_owned())),
        );
        send(&mut app, Message::Files(file_panel::Message::Submit));
        assert_eq!(app.file.as_deref(), Some(Path::new("two.typ")));
        send(&mut app, insert("Two."));
        sent(&mut receiver);
        let id = Uuid::from_u128(9);

        send(
            &mut app,
            Message::ServerProject(server_project::Message::Made(
                PROJECT,
                PathBuf::from("two.typ"),
                Ok(document(id, "two.typ")),
            )),
        );
        arrives(&mut app, id, &TextDocument::new());

        assert_eq!(text_of(&app), "Two.");
        assert!(sent(&mut receiver).iter().any(
            |message| matches!(message, ClientMessage::Updates { document, .. } if *document == id)
        ));
    }

    #[test]
    fn a_file_that_the_server_refuses_goes_away_and_the_reason_shows() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        send(&mut app, Message::Files(file_panel::Message::New));
        send(
            &mut app,
            Message::Files(file_panel::Message::Name("two.typ".to_owned())),
        );
        send(&mut app, Message::Files(file_panel::Message::Submit));

        send(
            &mut app,
            Message::ServerProject(server_project::Message::Made(
                PROJECT,
                PathBuf::from("two.typ"),
                Err(Problem::Refused("Your role cannot do this.".to_owned())),
            )),
        );

        assert_eq!(app.file.as_deref(), Some(Path::new("main.typ")));
        assert!(
            !app.project
                .as_ref()
                .unwrap()
                .root()
                .join("two.typ")
                .exists()
        );
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("Your role cannot do this."))
        );
    }

    #[test]
    fn the_changes_of_the_file_list_come_from_the_server() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        send(
            &mut app,
            Message::Files(file_panel::Message::Open(chapter())),
        );

        listed(
            &mut app,
            vec![
                document(CHAPTER, "chapters/paper.typ"),
                document(MAIN, "main.typ"),
                document(SETTINGS, MANIFEST),
                document(Uuid::from_u128(9), "two.typ"),
            ],
            Vec::new(),
        );

        let paper = Path::new("chapters").join("paper.typ");
        assert_eq!(app.file, Some(paper.clone()));
        assert_eq!(text_of(&app), "= On paper");
        assert!(app.others.contains_key(Path::new("two.typ")));
        let files = app.project.as_ref().unwrap().files();
        assert!(files.contains(&paper) && !files.contains(&chapter()));

        listed(
            &mut app,
            vec![document(MAIN, "main.typ"), document(SETTINGS, MANIFEST)],
            Vec::new(),
        );

        assert_eq!(app.file.as_deref(), Some(Path::new("main.typ")));
        assert_eq!(app.project.as_ref().unwrap().files().len(), 2);
    }

    #[test]
    fn an_old_answer_does_not_change_the_file_list() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);

        send(
            &mut app,
            Message::ServerProject(server_project::Message::Listed(
                PROJECT,
                0,
                Ok(Listing::default()),
            )),
        );

        assert!(app.others.contains_key(&chapter()));
    }

    #[test]
    fn a_rename_changes_the_paths_in_the_text_for_all_persons() {
        let (mut app, mut receiver) = opened();
        all_arrive(&mut app);
        sent(&mut receiver);
        send(
            &mut app,
            Message::Files(file_panel::Message::Rename(chapter())),
        );
        send(
            &mut app,
            Message::Files(file_panel::Message::Name("chapters/paper.typ".to_owned())),
        );

        send(&mut app, Message::Files(file_panel::Message::Submit));

        assert!(text_of(&app).contains("chapters/paper.typ"));
        assert!(
            sent(&mut receiver)
                .iter()
                .any(|message| matches!(message, ClientMessage::Updates { document: MAIN, .. }))
        );
    }

    fn root(app: &App) -> PathBuf {
        app.project.as_ref().unwrap().root().to_path_buf()
    }

    fn click(app: &mut App, path: &str) {
        app.refresh_files();
        send(
            app,
            Message::Files(file_panel::Message::Open(PathBuf::from(path))),
        );
    }

    #[test]
    fn a_text_file_that_is_not_a_shared_text_opens_only_to_read() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        fs::write(root(&app).join("rows.yml"), "- one\n").unwrap();

        click(&mut app, "rows.yml");
        send(&mut app, insert("x"));

        assert_eq!(app.file.as_deref(), Some(Path::new("rows.yml")));
        assert_eq!(text_of(&app), "- one\n");
        let notice = app.notice.as_deref().unwrap();
        assert!(notice.contains("You can read it here"), "{notice}");
    }

    #[test]
    fn a_replacement_in_the_project_leaves_a_file_that_is_not_a_shared_text() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        let rows = root(&app).join("rows.yml");
        fs::write(&rows, "- paper\n").unwrap();
        app.refresh_files();
        for message in [
            project_search::Message::Toggle,
            project_search::Message::Query("paper".to_owned()),
            project_search::Message::Replacement("ink".to_owned()),
        ] {
            send(&mut app, Message::ProjectSearch(message));
        }

        let _ = app.replace_in_project();
        send(&mut app, Message::KeepUnsaved);

        assert_eq!(fs::read_to_string(&rows).unwrap(), "- paper\n");
        assert_eq!(
            fs::read_to_string(root(&app).join(chapter())).unwrap(),
            "= On ink"
        );
    }

    #[test]
    fn the_bibliography_of_the_library_opens_and_follows_the_library() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        fs::write(root(&app).join(BIBLIOGRAPHY_FILE), "press: {}\n").unwrap();
        click(&mut app, BIBLIOGRAPHY_FILE);
        assert_eq!(text_of(&app), "press: {}\n");

        app.show_library_text("ink: {}\n");
        send(&mut app, insert("x"));

        assert_eq!(text_of(&app), "ink: {}\n");
        let notice = app.notice.as_deref().unwrap();
        assert!(notice.contains("Change the works in Research"), "{notice}");
    }

    /// A project from before the server kept the project file.
    fn without_settings() -> (App, mpsc::UnboundedReceiver<ClientMessage>) {
        let (mut app, receiver) = opened();
        all_arrive(&mut app);
        listed(
            &mut app,
            vec![
                document(CHAPTER, "chapters/one.typ"),
                document(MAIN, "main.typ"),
            ],
            Vec::new(),
        );
        fs::write(root(&app).join(MANIFEST), SHORT).unwrap();
        click(&mut app, MANIFEST);
        assert_eq!(text_of(&app), SHORT);
        (app, receiver)
    }

    const SHORT: &str = "[project]\nname = \"Notes\"\n";

    #[test]
    fn the_first_change_of_the_project_file_puts_it_on_the_server() {
        let (mut app, mut receiver) = without_settings();

        send(&mut app, insert("# "));
        assert!(
            app.server_project
                .as_ref()
                .unwrap()
                .makes(Path::new(MANIFEST))
        );
        send(&mut app, insert("Ann "));
        sent(&mut receiver);
        send(
            &mut app,
            Message::ServerProject(server_project::Message::Made(
                PROJECT,
                PathBuf::from(MANIFEST),
                Ok(document(SETTINGS, MANIFEST)),
            )),
        );
        arrives(&mut app, SETTINGS, &TextDocument::new());

        let text = format!("# Ann {SHORT}");
        assert_eq!(text_of(&app), text);
        let mut server = TextDocument::new();
        for message in sent(&mut receiver) {
            if let ClientMessage::Updates { document, data, .. } = message {
                assert_eq!(document, SETTINGS);
                server.merge(&data).unwrap();
            }
        }
        assert_eq!(server.text(), text);
    }

    #[test]
    fn the_project_file_of_another_person_replaces_the_one_on_this_computer() {
        let (mut app, _receiver) = without_settings();

        listed(&mut app, documents(), Vec::new());
        let other = "[project]\nname = \"The Notes\"\n";
        arrives(&mut app, SETTINGS, &server_text(other));

        assert_eq!(text_of(&app), other);
    }

    #[test]
    fn a_change_of_the_project_settings_goes_to_all_persons() {
        let (mut app, mut receiver) = opened();
        all_arrive(&mut app);
        sent(&mut receiver);
        app.project
            .as_mut()
            .unwrap()
            .set_typst("=0.14.2", true)
            .unwrap();

        let _ = app.send_manifest();

        assert!(sent(&mut receiver).iter().any(|message| matches!(
            message,
            ClientMessage::Updates {
                document: SETTINGS,
                ..
            }
        )));
        let settings = &app.others[Path::new(MANIFEST)];
        assert!(
            settings
                .editor
                .document()
                .buffer()
                .to_string()
                .contains("=0.14.2")
        );
    }

    #[test]
    fn a_local_project_takes_the_place_of_a_server_project() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);

        send(&mut app, Message::OpenScratchpad);

        assert!(app.server_project.is_none());
        assert!(app.project.is_none());
        assert_eq!(app.live.as_ref().unwrap().document(), None);
    }

    const ATLAS: Uuid = Uuid::from_u128(9);
    const ATLAS_MAIN: Uuid = Uuid::from_u128(20);
    const ATLAS_SETTINGS: Uuid = Uuid::from_u128(21);

    pub(in crate::app) fn administers(app: &mut App) {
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
        send(
            app,
            Message::Server(server_dialog::Message::Loaded(Ok(listed))),
        );
    }

    fn atlas(texts: Vec<(PathBuf, String)>, refused: Vec<String>) -> Put {
        let document = |id, path: &str| Document {
            id,
            project_id: ATLAS,
            path: path.to_owned(),
        };
        Put {
            shelf: Shelf {
                organization: "Field Press".to_owned(),
                project: presswork_api::Project {
                    id: ATLAS,
                    organization_id: PRESS,
                    name: "Atlas".to_owned(),
                    draft: None,
                },
                documents: vec![
                    document(ATLAS_MAIN, "main.typ"),
                    document(ATLAS_SETTINGS, MANIFEST),
                ],
            },
            texts,
            refused,
            without_tasks: false,
        }
    }

    #[test]
    fn a_local_project_goes_to_the_server_and_opens_there() {
        let (mut app, mut receiver) = opened();
        administers(&mut app);
        let folder = tempfile::tempdir().unwrap();
        let settings = "[project]\nname = \"Atlas\"\n";
        fs::write(folder.path().join(MANIFEST), settings).unwrap();
        fs::write(folder.path().join("main.typ"), "= Atlas").unwrap();
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        assert!(app.server_project.is_none());
        assert!(app.server_items().contains(&menu::Item::Share));

        send(&mut app, Message::MenuItem(menu::Item::Share));
        assert_eq!(app.new_project.as_ref().unwrap().name(), "Atlas");
        send(&mut app, Message::NewProject(new_project::Message::Make));
        assert!(app.new_project.as_ref().unwrap().is_busy());
        send(&mut app, Message::NewProject(new_project::Message::Cancel));
        assert!(app.new_project.is_some());
        sent(&mut receiver);
        let texts = vec![
            (PathBuf::from("main.typ"), "= Atlas".to_owned()),
            (PathBuf::from(MANIFEST), settings.to_owned()),
        ];
        send(
            &mut app,
            Message::ServerProject(server_project::Message::Put(
                Some(folder.path().to_path_buf()),
                Ok(atlas(texts, vec!["cover.tiff".to_owned()])),
            )),
        );

        assert!(app.new_project.is_none());
        assert_eq!(app.server_project.as_ref().unwrap().id(), ATLAS);
        assert_eq!(text_of(&app), "= Atlas");
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("cover.tiff"))
        );
        arrives(&mut app, ATLAS_MAIN, &TextDocument::new());
        assert!(sent(&mut receiver).iter().any(|message| matches!(
            message,
            ClientMessage::Updates {
                document: ATLAS_MAIN,
                ..
            }
        )));
        assert_eq!(text_of(&app), "= Atlas");
        assert!(folder.path().join("main.typ").is_file());
        assert!(!app.server_items().contains(&menu::Item::Share));
    }

    #[test]
    fn a_refused_project_stays_in_the_dialog() {
        let (mut app, _receiver) = opened();
        administers(&mut app);
        send(&mut app, Message::MenuItem(menu::Item::NewProject));
        let place = app
            .new_project
            .as_ref()
            .unwrap()
            .places(&app.localizer)
            .pop()
            .unwrap();
        send(
            &mut app,
            Message::NewProject(new_project::Message::Place(place)),
        );
        let name = new_project::Message::Name("Atlas".to_owned());
        send(&mut app, Message::NewProject(name));
        send(&mut app, Message::NewProject(new_project::Message::Make));
        assert!(app.new_project.as_ref().unwrap().is_busy());

        send(
            &mut app,
            Message::ServerProject(server_project::Message::Put(
                None,
                Err(Problem::Status(502)),
            )),
        );

        assert!(app.new_project.as_ref().unwrap().is_ready());
        assert_eq!(app.server_project.as_ref().unwrap().id(), PROJECT);
    }

    #[test]
    fn a_member_cannot_put_a_project_on_the_server() {
        let (mut app, _receiver) = opened();
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join(MANIFEST),
            "[project]\nname = \"Atlas\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), "= Atlas").unwrap();
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );

        assert_eq!(app.server_items(), [menu::Item::Account]);
        send(&mut app, Message::MenuItem(menu::Item::Share));
        assert!(app.new_project.is_none());
    }

    #[test]
    fn a_click_on_a_project_opens_its_main_file() {
        let (mut app, _receiver) = opened();
        send(&mut app, Message::OpenScratchpad);

        send(
            &mut app,
            Message::Server(server_dialog::Message::OpenProject(PROJECT)),
        );

        assert_eq!(app.server_project.as_ref().unwrap().id(), PROJECT);
        assert_eq!(app.file.as_deref(), Some(Path::new("main.typ")));
    }

    #[test]
    fn added_files_go_into_the_folder_of_the_project() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);
        let source = tempfile::tempdir().unwrap();
        let image = source.path().join("press.png");
        let notes = source.path().join("notes.bib");
        fs::write(&image, b"png").unwrap();
        fs::write(&notes, "@book{press}").unwrap();

        send(
            &mut app,
            Message::ServerProject(server_project::Message::Picked(
                PathBuf::new(),
                vec![image, notes],
            )),
        );

        let project = app.project.as_ref().unwrap();
        assert!(project.root().join("press.png").is_file());
        assert!(app.others.contains_key(Path::new("notes.bib")));
        assert!(!app.others.contains_key(Path::new("press.png")));
    }
}
