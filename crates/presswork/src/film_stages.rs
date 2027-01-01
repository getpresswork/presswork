use std::path::{Path, PathBuf};

use presswork_api::live::ServerMessage as LiveMessage;
use presswork_api::{
    Document, Edition, FileState, LibraryFile, Me, Membership, Project, Role, Work,
};
use presswork_client::Api;
use presswork_log::LogStore;
use presswork_ocr::{PageText, PdfReader};
use presswork_sync::TextDocument;
use presswork_text::{ChangeSet, Edit, Position, Suggestion, SuggestionKind};
use presswork_typst::{ExportSettings, Format};
use uuid::Uuid;

use crate::app::{App, Message, send};
use crate::compiler::Compiler;
use crate::file_panel::Message as FilesMessage;
use crate::film::{Stage, film_folder};
use crate::film_colleague::{COLLEAGUE_NAME, Colleague};
use crate::library_view::Message as LibraryMessage;
use crate::live_session::Event as LiveEvent;
use crate::menu;
use crate::pdf_view::{Message as ReaderMessage, Spot};
use crate::screens::select;
use crate::server_dialog::{Connection, Listed, Message as ServerMessage, Shelf};
use crate::unsaved;

pub(crate) const BOOK_NAME: &str = "The Chemical History of a Candle";
pub(crate) const TEAM_NAME: &str = "Candle Books";
pub(crate) const TEAM: Uuid = Uuid::from_u128(1);
pub(crate) const BOOK: Uuid = Uuid::from_u128(2);
pub(crate) const USER: Uuid = Uuid::from_u128(11);
pub(crate) const USER_NAME: &str = "Ann";
const SUGGESTED_AT: i64 = 1_757_000_000;
pub(crate) const EDITION: Uuid = Uuid::from_u128(20);
const FIRST_DOCUMENT: u128 = 100;
pub(crate) const SERVER: &str = "books.example";
const TEXT_FILES: [&str; 3] = ["typ", "yml", "toml"];

fn book() -> PathBuf {
    film_folder().join("book")
}

pub(crate) fn book_text(file: &str) -> String {
    std::fs::read_to_string(book().join(file)).unwrap()
}

/// Copies a folder and gives the paths of its text files.
pub(crate) fn copy_folder(from: &Path, to: &Path, below: &Path, texts: &mut Vec<PathBuf>) {
    std::fs::create_dir_all(to).unwrap();
    let mut entries: Vec<_> = std::fs::read_dir(from)
        .unwrap()
        .map(Result::unwrap)
        .collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let (path, target) = (below.join(entry.file_name()), to.join(entry.file_name()));
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target, &path, texts);
            continue;
        }
        std::fs::copy(entry.path(), target).unwrap();
        if path
            .extension()
            .is_some_and(|kind| TEXT_FILES.iter().any(|text| kind == *text))
        {
            texts.push(path);
        }
    }
}

/// The path of a document on the server has forward slashes on each system.
fn server_path(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

fn documents_of(texts: &[PathBuf]) -> Vec<Document> {
    (FIRST_DOCUMENT..)
        .zip(texts)
        .map(|(id, path)| Document {
            id: Uuid::from_u128(id),
            project_id: BOOK,
            path: server_path(path),
        })
        .collect()
}

/// The number of a file of the book on the server.
pub(crate) fn document_of(file: &str) -> Uuid {
    let mut texts = Vec::new();
    let copy = tempfile::tempdir().unwrap();
    copy_folder(&book(), copy.path(), Path::new(""), &mut texts);
    documents_of(&texts)
        .iter()
        .find(|document| document.path == file)
        .unwrap()
        .id
}

/// Gives the text in which the colleague replaces some words, the place of the
/// change, and the two parts of the suggestion.
pub(crate) fn suggestions_for(
    text: &str,
    old: &str,
    new: &str,
) -> (String, usize, [Suggestion; 2]) {
    let start = text.find(old).unwrap();
    let middle = start + old.len();
    let changed = format!("{}{new}{}", &text[..middle], &text[middle..]);
    let part = |kind, start: usize, words: &str| Suggestion {
        kind,
        range: Position::new(start)..Position::new(start + words.len()),
        author: COLLEAGUE_NAME.to_owned(),
        time: SUGGESTED_AT,
    };
    let parts = [
        part(SuggestionKind::Deletion, start, old),
        part(SuggestionKind::Insertion, middle, new),
    ];
    (changed, start + 1, parts)
}

/// The book is open from the server, and one of its files is in the editor. A
/// second person also has this file open.
pub(crate) fn book_stage(file: &str, text: &str, cursor: usize) -> Stage {
    changed_stage(&[(file, text.to_owned())], cursor, &[])
}

/// The same with the suggestions of the second person.
pub(crate) fn suggested_stage(
    file: &str,
    text: &str,
    cursor: usize,
    suggestions: &[Suggestion],
) -> Stage {
    changed_stage(&[(file, text.to_owned())], cursor, suggestions)
}

/// The book has different texts in some files. The first of them is in the editor.
pub(crate) fn changed_stage(
    texts_now: &[(&str, String)],
    cursor: usize,
    suggestions: &[Suggestion],
) -> Stage {
    let (file, text) = &texts_now[0];
    let folder = tempfile::tempdir().unwrap();
    let copy = folder.path().join(SERVER).join(BOOK.to_string());
    let mut texts = Vec::new();
    copy_folder(&book(), &copy, Path::new(""), &mut texts);
    for (path, now) in texts_now {
        std::fs::write(copy.join(path), now).unwrap();
        if !texts.iter().any(|known| known == Path::new(path)) {
            texts.push(path.into());
        }
    }
    let documents = documents_of(&texts);

    let mut app = App::with_toolchains(LogStore::with_capacity(100), None);
    app.keep_server_projects_in(folder.path().to_path_buf());
    sign_in(&mut app, documents.clone());
    let (sender, outbox) = futures::channel::mpsc::unbounded();
    send(&mut app, Message::Live(LiveEvent::Ready(sender)));
    send(&mut app, Message::Live(LiveEvent::Connected(1)));
    let opened = documents
        .iter()
        .find(|document| document.path == *file)
        .unwrap();
    let colleague = Colleague::new(opened.id, text, suggestions, outbox);
    for document in &documents {
        let arrives = if document.id == opened.id {
            colleague.first_message()
        } else {
            let now = std::fs::read_to_string(copy.join(&document.path)).unwrap();
            first_message(document.id, &now)
        };
        send(&mut app, arrives);
    }
    send(&mut app, Message::Files(FilesMessage::Open((*file).into())));
    select(&mut app, cursor, cursor);
    Stage {
        app,
        colleague: Some(colleague),
        folder: Some(folder),
        cover_pages: 0,
        pages: 0..0,
    }
}

fn first_message(document: Uuid, text: &str) -> Message {
    let mut server = TextDocument::new();
    let start = ChangeSet::new(0, [Edit::insert(Position::new(0), text)]).unwrap();
    server.apply(&start, None).unwrap();
    Message::Live(LiveEvent::Received(LiveMessage::Subscribed {
        document,
        version: server.version(),
        data: server
            .updates_since(&TextDocument::new().version())
            .unwrap(),
    }))
}

fn sign_in(app: &mut App, documents: Vec<Document>) {
    send(app, Message::MenuItem(menu::Item::Connect));
    let connection = Connection {
        api: Api::new(&format!("http://{SERVER}")).unwrap(),
        token: "pws_film".to_owned(),
        user_name: USER_NAME.to_owned(),
    };
    let listed = Listed {
        memberships: vec![Membership {
            organization_id: TEAM,
            name: TEAM_NAME.to_owned(),
            role: Role::Administrator,
            role_name: None,
            permissions: None,
        }],
        shelves: vec![Shelf {
            organization: TEAM_NAME.to_owned(),
            project: Project {
                id: BOOK,
                organization_id: TEAM,
                name: BOOK_NAME.to_owned(),
                draft: None,
            },
            documents,
        }],
        me: Some(Me {
            id: USER,
            name: USER_NAME.to_owned(),
            email: "ann@example.com".to_owned(),
            server_admin: false,
            summary_email: None,
            two_factor: false,
        }),
    };
    for message in [
        ServerMessage::SignedIn(Ok(connection)),
        ServerMessage::Loaded(Ok(listed)),
        ServerMessage::OpenProject(BOOK),
    ] {
        send(app, Message::Server(message));
    }
    send(app, Message::Unsaved(unsaved::Answer::Discard));
}

/// The library has the book that the scenes quote.
pub(crate) fn works() -> Vec<Work> {
    vec![Work {
        id: Uuid::from_u128(21),
        organization_id: TEAM,
        key: "micrographia".to_owned(),
        title: "Micrographia".to_owned(),
        creators: vec!["Hooke, Robert".to_owned()],
        entry: String::new(),
        editions: vec![Edition {
            id: EDITION,
            year: Some(1665),
            publisher: "Jo. Martyn and Ja. Allestry".to_owned(),
            language: String::new(),
            translators: Vec::new(),
            standard: true,
            corrections: Vec::new(),
            file: Some(LibraryFile {
                size: 40_000,
                pages: 292,
                pages_with_text: 292,
                state: FileState::Ready,
                problem: None,
            }),
        }],
    }]
}

pub(crate) fn open_source(app: &mut App) {
    for message in [
        LibraryMessage::Loaded(Ok(works())),
        LibraryMessage::Read(EDITION, None),
    ] {
        send(app, Message::Library(message));
    }
}

fn source_file() -> Vec<u8> {
    let text = std::fs::read_to_string(film_folder().join("sources/micrographia.typ")).unwrap();
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("main.typ"), &text).unwrap();
    let mut compiler = Compiler::new();
    let backend = compiler.backend().clone();
    compiler.open(folder.path(), Path::new("main.typ"), backend);
    let source = compiler.run_now(text.as_str()).unwrap().analysis.unwrap();
    let settings = ExportSettings {
        print_profile: None,
        format: Format::Pdf,
        standards: Vec::new(),
        pixel_per_pt: 1.0,
        date: None,
        pages: None,
    };
    source.export(&settings).unwrap().remove(0)
}

/// The words of the source with their places on the page.
pub(crate) fn source_page() -> PageText {
    let (sender, receiver) = std::sync::mpsc::channel();
    let reader = PdfReader::open(source_file()).unwrap();
    reader.text(0, move |text| {
        let _ = sender.send(text);
    });
    receiver.recv().unwrap()
}

/// The PDF file of the source, next to the text.
pub(crate) fn source_messages() -> [Message; 2] {
    [
        ReaderMessage::Opened(Ok(PdfReader::open(source_file()).unwrap())),
        ReaderMessage::Show(Spot::Beside),
    ]
    .map(|message| Message::Library(LibraryMessage::Reader(EDITION, message)))
}
