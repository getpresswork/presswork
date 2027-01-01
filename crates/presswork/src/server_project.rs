use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use futures::StreamExt;
use iced::Task;
use presswork_api::{Document, NewTask, ProjectFile, is_text_file};
use presswork_project::{MANIFEST, Project, ProjectError, default_manifest};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::files;
use crate::server_dialog::{Connection, Problem, Shelf, problem};

const FOLDER: &str = "server-projects";
pub(crate) const INDEX: &str = ".presswork/server.json";
const MAIN_FILE: &str = "main.typ";
const DOWNLOADS: usize = 4;

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Listed(Uuid, u64, Result<Listing, Problem>),
    Kept(Uuid, Result<usize, Problem>),
    Made(Uuid, PathBuf, Result<Document, Problem>),
    Changed(Uuid, Result<(), Problem>),
    Picked(PathBuf, Vec<PathBuf>),
    Put(Option<PathBuf>, Result<Put, Problem>),
}

#[derive(Debug, Clone)]
pub(crate) enum Source {
    Folder(PathBuf),
    Files(Vec<(PathBuf, String)>),
}

#[derive(Debug, Clone)]
pub(crate) struct Put {
    pub(crate) shelf: Shelf,
    pub(crate) texts: Vec<(PathBuf, String)>,
    pub(crate) refused: Vec<String>,
    /// The project is on the server, but its tasks are not.
    pub(crate) without_tasks: bool,
}

enum Content {
    Text(String),
    File(PathBuf),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Listing {
    pub(crate) documents: Vec<Document>,
    pub(crate) files: Vec<ProjectFile>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    pub(crate) renamed: Vec<(PathBuf, PathBuf)>,
    pub(crate) removed: Vec<(PathBuf, Uuid)>,
    pub(crate) added: Vec<(PathBuf, Document)>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    paths: BTreeSet<String>,
}

#[derive(Debug)]
pub(crate) struct ServerProject {
    id: Uuid,
    organization: Option<(Uuid, String)>,
    root: PathBuf,
    documents: BTreeMap<PathBuf, Document>,
    files: BTreeMap<PathBuf, ProjectFile>,
    kept: BTreeSet<PathBuf>,
    changes: u64,
    manifest_changed: bool,
    /// The documents that this program asked the server to make.
    making: BTreeSet<PathBuf>,
    /// The digests of the files that were equal here and on the server when the
    /// tests started.
    before_tests: BTreeMap<PathBuf, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnServer {
    Text,
    File { is_older: bool },
    Missing,
}

pub(crate) fn projects_folder() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FOLDER))
}

impl ServerProject {
    pub(crate) fn open(
        folder: &Path,
        server: &str,
        id: Uuid,
        name: &str,
        documents: &[Document],
    ) -> Result<(Self, Project), ProjectError> {
        let root = folder
            .join(presswork_client::folder_name(server))
            .join(id.to_string());
        let io_error = |source| ProjectError::Io {
            path: root.clone(),
            source,
        };
        fs::create_dir_all(&root).map_err(io_error)?;
        let kept = kept_paths(&root);
        let mut opened = Self {
            id,
            organization: None,
            root: root.clone(),
            documents: BTreeMap::new(),
            files: BTreeMap::new(),
            kept,
            changes: 0,
            manifest_changed: false,
            making: BTreeSet::new(),
            before_tests: BTreeMap::new(),
        };
        for document in documents {
            opened.add(document.clone());
        }
        let known = Project::open(&root)
            .ok()
            .filter(|project| opened.documents.contains_key(&project.manifest().main));
        let project = if let Some(project) = known {
            project
        } else {
            let main = opened.main_candidate();
            make_file(&root, &main);
            let name = if name.trim().is_empty() {
                "Project"
            } else {
                name
            };
            fs::write(root.join(MANIFEST), default_manifest(name, &main)).map_err(io_error)?;
            Project::open(&root)?
        };
        opened.save_index();
        Ok((opened, project))
    }

    pub(crate) fn id(&self) -> Uuid {
        self.id
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn organization(&self) -> Option<&(Uuid, String)> {
        self.organization.as_ref()
    }

    pub(crate) fn set_organization(&mut self, organization: Option<(Uuid, String)>) {
        self.organization = organization;
    }

    pub(crate) fn document(&self, path: &Path) -> Option<&Document> {
        self.documents.get(path)
    }

    pub(crate) fn documents(&self) -> impl Iterator<Item = (&PathBuf, &Document)> {
        self.documents.iter()
    }

    pub(crate) fn path_of(&self, document: Uuid) -> Option<&Path> {
        self.documents
            .iter()
            .find(|(_, known)| known.id == document)
            .map(|(path, _)| path.as_path())
    }

    pub(crate) fn add(&mut self, document: Document) -> Option<PathBuf> {
        let path = local_path(&document.path)?;
        self.changes += 1;
        if path != Path::new(MANIFEST) {
            make_file(&self.root, &path);
        }
        self.documents.insert(path.clone(), document);
        Some(path)
    }

    fn main_candidate(&self) -> PathBuf {
        let main = PathBuf::from(MAIN_FILE);
        if self.documents.contains_key(&main) {
            return main;
        }
        let typst = || {
            self.documents
                .keys()
                .filter(|path| path.extension().is_some_and(|extension| extension == "typ"))
        };
        typst()
            .find(|path| path.components().count() == 1)
            .or_else(|| typst().next())
            .cloned()
            .unwrap_or(main)
    }

    pub(crate) fn note_manifest_change(&mut self) {
        self.manifest_changed = true;
    }

    pub(crate) fn take_manifest_change(&mut self) -> bool {
        std::mem::take(&mut self.manifest_changed)
    }

    pub(crate) fn changes(&self) -> u64 {
        self.changes
    }

    pub(crate) fn apply(&mut self, listing: Listing) -> Changes {
        let mut before: HashMap<Uuid, PathBuf> = std::mem::take(&mut self.documents)
            .into_iter()
            .map(|(path, document)| (document.id, path))
            .collect();
        let mut changes = Changes::default();
        for document in listing.documents {
            let Some(path) = local_path(&document.path) else {
                continue;
            };
            match before.remove(&document.id) {
                Some(old) if old == path => {}
                Some(old) => {
                    move_file(&self.root, &old, &path);
                    changes.renamed.push((old, path.clone()));
                }
                None => changes.added.push((path.clone(), document.clone())),
            }
            if path != Path::new(MANIFEST) {
                make_file(&self.root, &path);
            }
            self.documents.insert(path, document);
        }
        changes.removed = before.into_iter().map(|(id, path)| (path, id)).collect();
        changes.removed.sort();
        self.files = listing
            .files
            .into_iter()
            .filter_map(|file| Some((local_path(&file.path)?, file)))
            .collect();
        self.remove_old_files();
        self.save_index();
        changes
    }

    /// The files that the project has on the server.
    pub(crate) fn current(&self) -> BTreeSet<PathBuf> {
        self.documents
            .keys()
            .chain(self.files.keys())
            .cloned()
            .collect()
    }

    fn remove_old_files(&mut self) {
        let current = self.current();
        for path in self.kept.difference(&current) {
            if path == Path::new(MANIFEST) {
                continue;
            }
            match fs::remove_file(self.root.join(path)) {
                Ok(()) => tracing::info!(path = %path.display(), "A deleted file left the copy"),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => {
                    tracing::warn!(%error, path = %path.display(), "A deleted file stays in the copy");
                }
            }
        }
        self.kept = current;
    }

    fn save_index(&self) {
        let path = self.root.join(INDEX);
        let index = Index {
            paths: self
                .kept
                .union(&self.current())
                .map(|path| files::display_path(path))
                .collect(),
        };
        let written = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| serde_json::to_vec_pretty(&index).map_err(io::Error::other))
            .and_then(|text| write_whole(&path, &text));
        if let Err(error) = written {
            tracing::warn!(%error, "The list of the kept files was not saved");
        }
    }

    pub(crate) fn list(&self, connection: &Connection) -> Task<Message> {
        let (project, changes) = (self.id, self.changes);
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                let documents = api.documents(&token, project).await.map_err(problem)?;
                let files = api.project_files(&token, project).await.map_err(problem)?;
                Ok(Listing { documents, files })
            },
            move |listing| Message::Listed(project, changes, listing),
        )
    }

    pub(crate) fn keep_files(&self, connection: &Connection) -> Task<Message> {
        if self.files.is_empty() {
            return Task::none();
        }
        let project = self.id;
        let files: Vec<(PathBuf, ProjectFile)> = self
            .files
            .iter()
            .map(|(path, file)| (self.root.join(path), file.clone()))
            .collect();
        Task::perform(download(connection.clone(), files), move |result| {
            Message::Kept(project, result)
        })
    }

    /// The server has no text for this file: the library writes it, or it is not
    /// a document.
    pub(crate) fn only_reads(&self, path: &Path) -> bool {
        path != Path::new(MANIFEST) && !self.documents.contains_key(path) && !self.makes(path)
    }

    fn has_content(&self, path: &Path, sha256: &str) -> bool {
        fs::read(self.root.join(path)).is_ok_and(|content| digest(&content) == sha256)
    }

    pub(crate) fn tests_start(&mut self, files: Vec<PathBuf>) {
        self.before_tests = files
            .into_iter()
            .filter_map(|path| {
                let sha256 = self.files.get(&path)?.sha256.clone();
                self.has_content(&path, &sha256).then_some((path, sha256))
            })
            .collect();
    }

    /// Compares a file that the tests can write with the server. The file of the
    /// server is older only if the tests changed the file here, and no other person
    /// changed it there.
    pub(crate) fn compare(&self, path: &Path) -> OnServer {
        if self.documents.contains_key(path) || self.makes(path) {
            return OnServer::Text;
        }
        let Some(file) = self.files.get(path) else {
            return OnServer::Missing;
        };
        let is_older = self.before_tests.get(path) == Some(&file.sha256)
            && !self.has_content(path, &file.sha256);
        OnServer::File { is_older }
    }

    pub(crate) fn makes(&self, path: &Path) -> bool {
        self.making.contains(path)
    }

    pub(crate) fn made(&mut self, path: &Path) {
        self.making.remove(path);
    }

    pub(crate) fn make(&mut self, connection: &Connection, path: PathBuf) -> Task<Message> {
        self.making.insert(path.clone());
        let project = self.id;
        let name = files::display_path(&path);
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                api.create_document(&token, project, &name)
                    .await
                    .map_err(problem)
            },
            move |result| Message::Made(project, path.clone(), result),
        )
    }

    pub(crate) fn upload(&self, connection: &Connection, path: &Path) -> Task<Message> {
        let project = self.id;
        let name = files::display_path(path);
        let full = self.root.join(path);
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                let content = tokio::task::spawn_blocking(move || fs::read(full))
                    .await
                    .map_err(io::Error::other)
                    .flatten()
                    .map_err(|error| Problem::Refused(error.to_string()))?;
                api.put_project_file(&token, project, &name, content)
                    .await
                    .map(drop)
                    .map_err(problem)
            },
            move |result| Message::Changed(project, result),
        )
    }

    pub(crate) fn rename(
        &mut self,
        connection: &Connection,
        old: &Path,
        new: &Path,
    ) -> Task<Message> {
        let project = self.id;
        let name = files::display_path(new);
        let Connection { api, token, .. } = connection.clone();
        self.changes += 1;
        if let Some(mut document) = self.documents.remove(old) {
            let id = document.id;
            document.path.clone_from(&name);
            self.documents.insert(new.to_path_buf(), document);
            self.kept.remove(old);
            return Task::perform(
                async move {
                    let renamed = api.rename_document(&token, id, &name).await;
                    renamed.map(drop).map_err(problem)
                },
                move |result| Message::Changed(project, result),
            );
        }
        let Some(mut file) = self.files.remove(old) else {
            return Task::none();
        };
        let id = file.id;
        file.path.clone_from(&name);
        self.files.insert(new.to_path_buf(), file);
        self.kept.remove(old);
        Task::perform(
            async move {
                let renamed = api.rename_project_file(&token, id, &name).await;
                renamed.map(drop).map_err(problem)
            },
            move |result| Message::Changed(project, result),
        )
    }

    pub(crate) fn delete(&mut self, connection: &Connection, path: &Path) -> Task<Message> {
        let project = self.id;
        let Connection { api, token, .. } = connection.clone();
        self.changes += 1;
        self.kept.remove(path);
        if let Some(document) = self.documents.remove(path) {
            return Task::perform(
                async move { api.delete_document(&token, document.id).await },
                move |result| Message::Changed(project, result.map_err(problem)),
            );
        }
        let Some(file) = self.files.remove(path) else {
            return Task::none();
        };
        Task::perform(
            async move { api.delete_project_file(&token, file.id).await },
            move |result| Message::Changed(project, result.map_err(problem)),
        )
    }
}

pub(crate) fn put(
    connection: &Connection,
    organization: (Uuid, String),
    name: String,
    source: Source,
    tasks: Vec<NewTask>,
) -> Task<Message> {
    let root = match &source {
        Source::Folder(root) => Some(root.clone()),
        Source::Files(_) => None,
    };
    Task::perform(
        put_with_tasks(connection.clone(), organization, name, source, tasks),
        move |result| Message::Put(root.clone(), result),
    )
}

/// The main file is first. Other persons see the project at once, and a project that they open
/// without this file gets an empty one.
fn read_source(source: Source) -> io::Result<Vec<(PathBuf, Content)>> {
    let mut files = match source {
        Source::Files(files) => files
            .into_iter()
            .map(|(path, text)| (path, Content::Text(text)))
            .collect(),
        Source::Folder(root) => read_folder(&root)?,
    };
    files.sort_by_key(|(path, _)| path != Path::new(MAIN_FILE));
    Ok(files)
}

fn read_folder(root: &Path) -> io::Result<Vec<(PathBuf, Content)>> {
    let project = Project::open(root).map_err(io::Error::other)?;
    Ok(project
        .files()
        .iter()
        .map(|path| {
            let full = root.join(path);
            let text = is_text_file(path)
                .then(|| files::read_text(&full).ok())
                .flatten();
            (
                path.clone(),
                text.map_or(Content::File(full), Content::Text),
            )
        })
        .collect())
}

/// The project stays on the server if its tasks fail. A person can add them later.
async fn put_with_tasks(
    connection: Connection,
    organization: (Uuid, String),
    name: String,
    source: Source,
    tasks: Vec<NewTask>,
) -> Result<Put, Problem> {
    let mut put = put_all(connection.clone(), organization, name, source).await?;
    if tasks.is_empty() {
        return Ok(put);
    }
    let Connection { api, token, .. } = connection;
    let made = api
        .once(Uuid::now_v7())
        .create_tasks(&token, put.shelf.project.id, tasks)
        .await;
    if let Err(error) = made {
        tracing::warn!(%error, "The tasks of a new project did not go to the server");
        put.without_tasks = true;
    }
    Ok(put)
}

async fn put_all(
    connection: Connection,
    (organization_id, organization): (Uuid, String),
    name: String,
    source: Source,
) -> Result<Put, Problem> {
    let Connection { api, token, .. } = connection;
    let files = tokio::task::spawn_blocking(move || read_source(source))
        .await
        .map_err(io::Error::other)
        .flatten()
        .map_err(|error| Problem::Refused(error.to_string()))?;
    let project = api
        .create_project(&token, organization_id, &name)
        .await
        .map_err(problem)?;
    let mut put = Put {
        shelf: Shelf {
            organization,
            project,
            documents: Vec::new(),
        },
        texts: Vec::new(),
        refused: Vec::new(),
        without_tasks: false,
    };
    let mut last = None;
    for (path, content) in files {
        let shown = files::display_path(&path);
        if last == Some(Problem::Unreachable) {
            put.refused.push(shown);
            continue;
        }
        let project = put.shelf.project.id;
        let sent = match content {
            Content::Text(text) => match api.create_document(&token, project, &shown).await {
                Ok(document) => {
                    put.shelf.documents.push(document);
                    put.texts.push((path, text));
                    Ok(())
                }
                Err(error) => Err(problem(error)),
            },
            Content::File(full) => match tokio::fs::read(full).await {
                Ok(content) => api
                    .put_project_file(&token, project, &shown, content)
                    .await
                    .map(drop)
                    .map_err(problem),
                Err(error) => Err(Problem::Refused(error.to_string())),
            },
        };
        if let Err(problem) = sent {
            tracing::warn!(?problem, path = %shown, "A file did not go to the server");
            put.refused.push(shown);
            last = Some(problem);
        }
    }
    match last {
        Some(problem) if put.shelf.documents.is_empty() => Err(problem),
        _ => Ok(put),
    }
}

fn local_path(path: &str) -> Option<PathBuf> {
    let local = files::project_path(path).ok();
    if local.is_none() {
        tracing::warn!(
            path,
            "A file of the project has a name that this app cannot use"
        );
    }
    local
}

fn kept_paths(root: &Path) -> BTreeSet<PathBuf> {
    fs::read(root.join(INDEX))
        .ok()
        .and_then(|text| serde_json::from_slice::<Index>(&text).ok())
        .unwrap_or_default()
        .paths
        .iter()
        .filter_map(|path| files::project_path(path).ok())
        .collect()
}

fn make_file(root: &Path, path: &Path) {
    match files::make_file(root, path) {
        Ok(()) | Err(files::FileError::Exists) => {}
        Err(error) => {
            tracing::warn!(?error, path = %path.display(), "The copy of a file was not made");
        }
    }
}

fn move_file(root: &Path, old: &Path, new: &Path) {
    if let Err(error) = files::rename_file(root, old, new) {
        tracing::warn!(?error, path = %old.display(), "The copy of a file kept its name");
    }
}

fn digest(content: &[u8]) -> String {
    Sha256::digest(content)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

fn write_whole(path: &Path, content: &[u8]) -> io::Result<()> {
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::other("The file has no folder."))?;
    fs::create_dir_all(folder)?;
    presswork_project::write_whole(path, content)
}

async fn download(
    connection: Connection,
    files: Vec<(PathBuf, ProjectFile)>,
) -> Result<usize, Problem> {
    let results: Vec<Result<bool, Problem>> = futures::stream::iter(files)
        .map(|(path, file)| keep_file(connection.clone(), path, file))
        .buffer_unordered(DOWNLOADS)
        .collect()
        .await;
    let mut kept = 0;
    for result in results {
        kept += usize::from(result?);
    }
    Ok(kept)
}

async fn keep_file(
    connection: Connection,
    path: PathBuf,
    file: ProjectFile,
) -> Result<bool, Problem> {
    let known = path.clone();
    let same = tokio::task::spawn_blocking(move || {
        fs::read(known).is_ok_and(|content| digest(&content) == file.sha256)
    })
    .await
    .unwrap_or(false);
    if same {
        return Ok(false);
    }
    let content = connection
        .api
        .project_file(&connection.token, file.id)
        .await
        .map_err(problem)?;
    let shown = file.path;
    let written = tokio::task::spawn_blocking(move || write_whole(&path, &content))
        .await
        .map_err(io::Error::other)
        .flatten();
    if let Err(error) = written {
        tracing::warn!(%error, path = %shown, "A file of the project was not kept");
        return Ok(false);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT: Uuid = Uuid::from_u128(2);

    fn document(id: u128, path: &str) -> Document {
        Document {
            id: Uuid::from_u128(id),
            project_id: PROJECT,
            path: path.to_owned(),
        }
    }

    fn image(id: u128, path: &str) -> ProjectFile {
        ProjectFile {
            id: Uuid::from_u128(id),
            project_id: PROJECT,
            path: path.to_owned(),
            size: 3,
            sha256: digest(b"png"),
        }
    }

    fn open(folder: &Path, documents: &[Document]) -> (ServerProject, Project) {
        ServerProject::open(
            folder,
            "https://press.example.com:8443",
            PROJECT,
            "Field Notes",
            documents,
        )
        .unwrap()
    }

    #[test]
    fn the_main_file_goes_to_the_server_before_all_other_files() {
        let folder = tempfile::tempdir().unwrap();
        for file in ["appendix.typ", "main.typ", "press.png"] {
            fs::write(folder.path().join(file), "ink").unwrap();
        }
        let settings = default_manifest("Atlas", Path::new(MAIN_FILE));
        fs::write(folder.path().join(MANIFEST), settings).unwrap();

        let files = read_source(Source::Folder(folder.path().to_path_buf())).unwrap();

        let paths: Vec<_> = files.iter().map(|(path, _)| path.as_path()).collect();
        let expected = [MAIN_FILE, "appendix.typ", "press.png", MANIFEST].map(Path::new);
        assert_eq!(paths, expected);
    }

    #[test]
    fn a_server_project_becomes_a_project_in_a_folder_of_the_server() {
        let folder = tempfile::tempdir().unwrap();

        let (server, project) = open(
            folder.path(),
            &[document(1, "main.typ"), document(3, "chapters/one.typ")],
        );

        assert_eq!(project.manifest().name, "Field Notes");
        assert_eq!(project.manifest().main, Path::new("main.typ"));
        assert_eq!(
            server.root(),
            folder
                .path()
                .join("press.example.com_8443")
                .join(PROJECT.to_string())
        );
        assert!(server.root().join("chapters").join("one.typ").is_file());
        assert_eq!(
            server.path_of(Uuid::from_u128(3)),
            Some(Path::new("chapters").join("one.typ").as_path())
        );
    }

    #[test]
    fn a_project_without_a_main_typ_uses_a_typst_file_of_the_top_folder() {
        let folder = tempfile::tempdir().unwrap();

        let (_, project) = open(
            folder.path(),
            &[
                document(1, "a/part.typ"),
                document(2, "book.typ"),
                document(3, "works.bib"),
            ],
        );

        assert_eq!(project.manifest().main, Path::new("book.typ"));
    }

    #[test]
    fn a_kept_manifest_with_a_main_file_that_is_gone_is_made_again() {
        let folder = tempfile::tempdir().unwrap();
        let (server, _) = open(folder.path(), &[document(1, "main.typ")]);
        fs::write(
            server.root().join(MANIFEST),
            "[project]\nname = \"Old\"\nmain = \"old.typ\"\n",
        )
        .unwrap();
        fs::write(server.root().join("old.typ"), "").unwrap();

        let (_, project) = open(folder.path(), &[document(1, "main.typ")]);

        assert_eq!(project.manifest().main, Path::new("main.typ"));
    }

    #[test]
    fn a_name_that_goes_out_of_the_folder_is_not_used() {
        let folder = tempfile::tempdir().unwrap();

        let (server, _) = open(
            folder.path(),
            &[document(1, "main.typ"), document(2, "../../out.typ")],
        );

        assert_eq!(server.documents().count(), 1);
        assert!(!folder.path().join("out.typ").exists());
    }

    #[test]
    fn a_new_list_tells_what_changed_on_the_server() {
        let folder = tempfile::tempdir().unwrap();
        let (mut server, _) = open(
            folder.path(),
            &[
                document(1, "main.typ"),
                document(2, "one.typ"),
                document(3, "old.typ"),
            ],
        );

        let changes = server.apply(Listing {
            documents: vec![
                document(1, "main.typ"),
                document(2, "first.typ"),
                document(4, "new.typ"),
            ],
            files: vec![image(9, "images/press.png")],
        });

        assert_eq!(
            changes,
            Changes {
                renamed: vec![(PathBuf::from("one.typ"), PathBuf::from("first.typ"))],
                removed: vec![(PathBuf::from("old.typ"), Uuid::from_u128(3))],
                added: vec![(PathBuf::from("new.typ"), document(4, "new.typ"))],
            }
        );
        assert!(server.root().join("first.typ").is_file());
        assert!(!server.root().join("one.typ").exists());
        assert!(server.root().join("new.typ").is_file());
    }

    #[test]
    fn a_file_that_left_the_server_leaves_the_folder_also_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let main = [document(1, "main.typ")];
        let (mut server, _) = open(folder.path(), &main);
        server.apply(Listing {
            documents: main.to_vec(),
            files: vec![image(9, "press.png")],
        });
        let kept = server.root().join("press.png");
        let own = server.root().join("notes.pdf");
        fs::write(&kept, b"png").unwrap();
        fs::write(&own, b"pdf").unwrap();

        let (mut server, _) = open(folder.path(), &main);
        server.apply(Listing {
            documents: main.to_vec(),
            files: Vec::new(),
        });

        assert!(!kept.exists());
        assert!(own.exists());
    }

    #[test]
    fn only_a_file_that_the_tests_changed_goes_to_the_server() {
        let folder = tempfile::tempdir().unwrap();
        let (mut server, _) = open(folder.path(), &[document(1, "main.typ")]);
        let lock = Path::new("uv.lock");
        let on_server = |text: &str| Listing {
            documents: vec![document(1, "main.typ")],
            files: vec![ProjectFile {
                sha256: digest(text.as_bytes()),
                ..image(2, "uv.lock")
            }],
        };
        let path = server.root().join(lock);
        fs::write(&path, "one").unwrap();
        assert_eq!(server.compare(lock), OnServer::Missing);
        server.apply(on_server("one"));
        server.tests_start(vec![lock.to_path_buf()]);
        assert_eq!(server.compare(lock), OnServer::File { is_older: false });

        fs::write(&path, "two").unwrap();
        assert_eq!(server.compare(lock), OnServer::File { is_older: true });

        server.apply(on_server("three"));
        assert_eq!(server.compare(lock), OnServer::File { is_older: false });
    }

    #[test]
    fn a_file_is_written_in_full_or_not_at_all() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("images").join("press.png");

        write_whole(&path, b"first").unwrap();
        write_whole(&path, b"png").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"png");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        assert_eq!(digest(b"png").len(), 64);
    }

    #[test]
    fn text_files_become_documents_and_the_others_stay_files() {
        for name in ["main.typ", "works.BIB", "presswork.toml", "data/table.csv"] {
            assert!(is_text_file(Path::new(name)), "{name}");
        }
        for name in ["press.png", "cover.svg", "Garamond.otf", "README"] {
            assert!(!is_text_file(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn a_folder_goes_to_a_new_project_and_the_refused_parts_are_told() {
        let project = Uuid::from_u128(9);
        let press = Uuid::from_u128(1);
        let made = presswork_api::Project {
            id: project,
            organization_id: press,
            name: "Atlas".to_owned(),
            draft: None,
        };
        let main = Document {
            id: Uuid::from_u128(20),
            project_id: project,
            path: "main.typ".to_owned(),
        };
        let base = crate::testing::serve(vec![
            crate::testing::Route::json(
                &format!("POST /api/v1/organizations/{press}/projects"),
                &serde_json::to_value(&made).unwrap(),
            )
            .status(201),
            crate::testing::Route::json(
                &format!("POST /api/v1/projects/{project}/documents"),
                &serde_json::to_value(&main).unwrap(),
            )
            .status(201),
        ]);
        let connection = Connection {
            api: presswork_client::Api::new(&base).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        };
        let folder = tempfile::tempdir().unwrap();
        let settings = default_manifest("Atlas", Path::new(MAIN_FILE));
        fs::write(folder.path().join(MANIFEST), settings).unwrap();
        fs::write(folder.path().join(MAIN_FILE), "= Atlas").unwrap();
        fs::write(folder.path().join("press.png"), b"png").unwrap();

        let done = crate::testing::run_task(put(
            &connection,
            (press, "Field Press".to_owned()),
            "Atlas".to_owned(),
            Source::Folder(folder.path().to_path_buf()),
            vec![NewTask {
                title: "Copyedit".to_owned(),
                description: String::new(),
                assignee_id: None,
                due_date: None,
                checklist: Vec::new(),
            }],
        ));

        let [Message::Put(Some(source), Ok(put))] = done.as_slice() else {
            panic!("{done:?}");
        };
        assert_eq!(source, folder.path());
        assert_eq!(put.shelf.project, made);
        assert_eq!(put.shelf.documents.len(), 2);
        assert_eq!(
            put.texts[0],
            (PathBuf::from(MAIN_FILE), "= Atlas".to_owned())
        );
        assert_eq!(put.refused, ["press.png"]);
        assert!(put.without_tasks);
    }
}
