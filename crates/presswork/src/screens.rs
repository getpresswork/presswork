use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use iced::widget::text_editor;
use iced::{Point, Settings, keyboard, window};
use iced_test::Simulator;
use jiff::Timestamp;
use jiff::civil::{Date, date};
use presswork_log::{Level, LogEntry, LogStore};
use presswork_ui::theme::{Mode, Scheme};
use presswork_ui::{font, font_size};

use presswork_api::live::{ChatMessage, ServerMessage as LiveMessage};
use presswork_api::{
    Annotation, AnnotationReply, ClaudeAccess, Comment, Document, Edition, FileState, LabelStyle,
    LibraryFile, PackageDraft, PageArea, Project, QuotationCheck, QuotationState, SearchHit, Stage,
    Task, TaskState, TeamPackage, Work,
};
use presswork_api::{IsbnBook, IsbnForm, IsbnList, ListedIsbn};
use presswork_api::{ItemState, Removal, RemovedItems, RemovedPackage, RemovedProject};
use presswork_client::Api;
use presswork_editor::{Action as EditorAction, CompletionEvent, Motion, VimKey};
use presswork_git::Address;
use presswork_git::testing::TestRepository;
use presswork_i18n::Language;
use presswork_language::{Dictionaries, Dictionary};
use presswork_preview::Action as PreviewAction;
use presswork_project::TypesetSettings;
use presswork_python::{
    Event, Finding, LineValue, Mark, Measured, MeasuredPage, Outcome, Relation, Test, Unit, Value,
};
use presswork_sync::TextDocument;
use presswork_text::{ChangeSet, Edit, Position, SelectionRange, Suggestion, SuggestionKind};
use presswork_toolchain::{
    Digest, PackageIndex, PackageInfo, Platform, Release, ReleaseFile, Version,
};
use presswork_typst::{
    CoverField, LayoutLine, PageLayout, QuotedText, SourceRange, Typesetter, World,
};
use uuid::Uuid;

use crate::admin_panel::{Message as AdminMessage, Section, Team};
use crate::app::{App, Message, Pane, PlanList, resize, send};
use crate::archive::{Message as ArchiveMessage, Question};
use crate::book_details::{Field as DetailsField, Message as DetailsMessage};
use crate::books::Message as BooksMessage;
use crate::button_sizes::uneven_neighbors;
use crate::chat_panel::Message as ChatPanelMessage;
use crate::claude_panel::Message as ClaudeMessage;
use crate::corrections_panel::Message as CorrectionMessage;
use crate::cover_dialog::Message as CoverMessage;
use crate::date_field::DateText;
use crate::design_dialog::Message as DesignMessage;
use crate::docs_view::Message as DocsMessage;
use crate::draft_view::Message as DraftMessage;
use crate::errata_dialog::Message as ErrataMessage;
use crate::file_panel::Message as FileMessage;
use crate::find_bar::Message as FindMessage;
use crate::git_packages::GitMessage;
use crate::history_view::Message as HistoryMessage;
use crate::house_style_panel::Message as HouseStyleMessage;
use crate::inbox_panel::Message as InboxMessage;
use crate::index_panel::Message as IndexMessage;
use crate::isbn_panel::{self, Message as IsbnMessage};
use crate::library_view::{
    Imported, Menu as LibraryMenu, Message as LibraryMessage, Part as LibraryPart, PickedFile,
    Target,
};
use crate::lift_dialog::Message as LiftMessage;
use crate::live_session::Event as LiveEvent;
use crate::lock_dialog::Message as LockMessage;
use crate::math_builder::Message as MathMessage;
use crate::notifications::Message as NotificationsMessage;
use crate::open_windows::Shown;
use crate::packages_view::Message as PackagesMessage;
use crate::pdf_notes::Message as NotesMessage;
use crate::pdf_page::Gesture;
use crate::pdf_view::{Message as ReaderMessage, Spot};
use crate::project_search::Message as SearchMessage;
use crate::proofreading::Message as ProofreadingMessage;
use crate::proofs_view::Message as ProofsMessage;
use crate::publish_view::Message as PublishMessage;
use crate::quotation_view::Message as QuotationMessage;
use crate::recent::BookSize;
use crate::scan_text::Message as ScanMessage;
use crate::server_dialog::{self, Connection, Listed, Message as ServerMessage, Shelf};
use crate::server_panel::Message as ServerPanelMessage;
use crate::settings_dialog::Message as SettingsMessage;
use crate::steady::{Places, moved, places};
use crate::support_bundle::Message as SupportMessage;
use crate::table_builder::Message as TableMessage;
use crate::task_list::{
    Layout as TaskLayout, Message as TaskListMessage, Selected, TemplatesMessage,
};
use crate::task_plan::Ready;
use crate::team_packages::Organization;
use crate::test_panel::{Message as TestMessage, Step, Wish};
use crate::ticket_panel::Message as TicketMessage;
use crate::toolchain_panel::Message as ToolchainMessage;
use crate::typeset_view::Message as TypesetMessage;
use crate::workspace::Workspace;
use crate::{log_panel, menu, unsaved};

mod wiki;

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 800.0;
const PREVIEW: (f32, f32) = (720.0, 900.0);
const NARROW: (f32, f32) = (760.0, 560.0);
const IMAGE_UPLOAD: Duration = Duration::from_millis(300);
const TOOLTIP_WAIT: Duration = Duration::from_millis(600);

/// What a test finds on the scenes, when it measures them and draws nothing.
#[derive(Default)]
struct Scenes {
    /// The pairs of buttons with different heights.
    uneven: Vec<String>,
    /// The words of each scene and their places.
    places: HashMap<String, Places>,
}

thread_local! {
    static MEASURED: RefCell<Option<Scenes>> = const { RefCell::new(None) };
}

/// The scenes are the same for each test, so only the first one measures them.
fn measured() -> &'static Scenes {
    static ONCE: OnceLock<Scenes> = OnceLock::new();
    ONCE.get_or_init(|| {
        MEASURED.set(Some(Scenes::default()));
        render_screens();
        MEASURED.take().unwrap()
    })
}

fn directory() -> PathBuf {
    std::env::var_os("PRESSWORK_SCREENS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screens"),
        PathBuf::from,
    )
}

/// The language comes from the environment, for example `PRESSWORK_SCREENS_LANGUAGE=es`.
fn sample_app(toolchains: Option<PathBuf>) -> App {
    let mut app = App::with_toolchains(sample_store(), toolchains);
    let wanted = std::env::var("PRESSWORK_SCREENS_LANGUAGE").unwrap_or_default();
    let language = Language::ALL
        .into_iter()
        .find(|language| language.tag() == wanted)
        .unwrap_or_default();
    send(
        &mut app,
        Message::MenuItem(menu::Item::Language(Some(language))),
    );
    send(
        &mut app,
        Message::MenuItem(menu::Item::Scheme(wanted_scheme())),
    );
    app
}

fn settings() -> Settings {
    Settings {
        fonts: crate::fonts(),
        default_font: font::UI,
        default_text_size: font_size::BODY.into(),
        antialiasing: true,
        ..Settings::default()
    }
}

fn render(app: &mut App, name: &str) {
    render_window(app, name, None, (WIDTH, HEIGHT));
}

fn render_schemes(app: &mut App) {
    render_scheme(app, Scheme::Adwaita, "project-adwaita");
    render_scheme(app, Scheme::Cyanotype, "project-cyanotype");
    render_scheme(app, Scheme::HighContrast, "project-contrast");
}

fn render_scheme(app: &mut App, scheme: Scheme, name: &str) {
    send(app, Message::MenuItem(menu::Item::Scheme(scheme)));
    render(app, name);
    send(app, Message::MenuItem(menu::Item::Scheme(wanted_scheme())));
}

/// The colors come from the environment, for example `PRESSWORK_SCREENS_SCHEME=adwaita`.
fn wanted_scheme() -> Scheme {
    let name = std::env::var("PRESSWORK_SCREENS_SCHEME").unwrap_or_default();
    Scheme::ALL
        .into_iter()
        .find(|scheme| scheme.name().eq_ignore_ascii_case(&name))
        .unwrap_or_default()
}

fn render_window(app: &mut App, name: &str, window: Option<window::Id>, size: (f32, f32)) {
    render_scene(app, name, window, size, None);
}

fn render_scene(
    app: &mut App,
    name: &str,
    window: Option<window::Id>,
    size: (f32, f32),
    hover: Option<&str>,
) {
    render_prepared(app, name, window, size, |ui| {
        if let Some(target) = hover {
            rest_on(ui, target);
        }
    });
}

fn render_prepared(
    app: &mut App,
    name: &str,
    window: Option<window::Id>,
    size: (f32, f32),
    prepare: impl Fn(&mut Simulator<'_, Message>),
) {
    if MEASURED.with_borrow(Option::is_some) {
        measure(app, name, window, size);
        return;
    }
    if !is_wanted(name) {
        return;
    }
    let directory = directory();
    std::fs::create_dir_all(&directory).unwrap();
    app.render_pages_now();
    for (label, mode) in [("light", Mode::Light), ("dark", Mode::Dark)] {
        send(app, Message::SystemTheme(mode));
        app.draw_wiki_now();
        let theme = app.theme();
        let stem = format!("{name}-{label}");
        for old in std::fs::read_dir(&directory).unwrap().flatten() {
            if old.file_name().to_string_lossy().starts_with(&stem) {
                std::fs::remove_file(old.path()).unwrap();
            }
        }
        let view = window.map_or_else(|| app.view(), |id| app.view_window(id));
        let mut ui = Simulator::with_size(settings(), size, view);
        prepare(&mut ui);
        let _ = ui.snapshot(&theme).unwrap();
        std::thread::sleep(IMAGE_UPLOAD);
        ui.snapshot(&theme)
            .unwrap()
            .matches_image(directory.join(stem))
            .unwrap();
    }
}

fn measure(app: &App, name: &str, window: Option<window::Id>, size: (f32, f32)) {
    let view = window.map_or_else(|| app.view(), |id| app.view_window(id));
    let mut ui = Simulator::with_size(settings(), size, view);
    let pairs = uneven_neighbors(&mut ui)
        .into_iter()
        .map(|pair| format!("{name}: {pair}"));
    let words = places(&mut ui);
    MEASURED.with_borrow_mut(|all| {
        let all = all.get_or_insert_default();
        all.uneven.extend(pairs);
        all.places.insert(name.to_owned(), words);
    });
}

/// `PRESSWORK_SCREENS_ONLY` has the start of each name to draw, for example `home,project`.
fn is_wanted(name: &str) -> bool {
    std::env::var("PRESSWORK_SCREENS_ONLY").map_or(true, |wanted| {
        wanted.split(',').any(|start| name.starts_with(start))
    })
}

fn rest_on(ui: &mut Simulator<'_, Message>, target: &str) {
    let center = ui
        .find(iced::widget::Id::from(target.to_owned()))
        .unwrap()
        .bounds()
        .center();
    let moved = iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: center });
    ui.point_at(center);
    let _ = ui.simulate([moved.clone()]);
    std::thread::sleep(TOOLTIP_WAIT);
    let _ = ui.simulate([moved]);
}

pub(crate) fn open_folder(app: &mut App, folder: &std::path::Path) {
    send(app, Message::FolderPicked(Some(folder.to_path_buf())));
    send(app, Message::Unsaved(unsaved::Answer::Discard));
}

fn sample_store() -> LogStore {
    let store = LogStore::with_capacity(100);
    let samples = [
        (
            Level::Info,
            "presswork::app",
            "Presswork started",
            vec![("version", "0.1.0")],
        ),
        (
            Level::Debug,
            "presswork::app",
            "Workspace selected",
            vec![("workspace", "Review")],
        ),
        (
            Level::Warn,
            "presswork_typst::world",
            "Font not found",
            vec![("family", "Libertinus Serif")],
        ),
        (
            Level::Info,
            "presswork_typst::compile",
            "Compiled",
            vec![("pages", "214"), ("duration_ms", "87")],
        ),
        (
            Level::Error,
            "presswork_sync::client",
            "Connection lost",
            vec![("access_token", "[removed]")],
        ),
    ];
    for (level, target, message, fields) in samples {
        store.push(LogEntry {
            sequence: 0,
            time: Timestamp::now(),
            level,
            target: target.to_owned(),
            message: message.to_owned(),
            fields: fields
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            spans: Vec::new(),
            repeats: 0,
        });
    }
    store
}

#[test]
#[ignore = "writes screen images for design reviews"]
fn render_screens() {
    let toolchains = tempfile::tempdir().unwrap();
    let installed = toolchains.path().join("typst/0.14.2");
    std::fs::create_dir_all(&installed).unwrap();
    std::fs::write(installed.join(Platform::current().executable()), "").unwrap();
    let mut app = sample_app(Some(toolchains.path().to_path_buf()));
    app.compile_now();
    render(&mut app, "main-window");

    send(&mut app, Message::ToggleMenu);
    render(&mut app, "menu");
    send(&mut app, Message::CloseMenu);
    render_settings(&mut app);

    resize(&mut app, NARROW.0);
    render_window(&mut app, "narrow", None, NARROW);
    resize(&mut app, 1280.0);

    send(&mut app, Message::Logs(log_panel::Message::Toggle));
    render(&mut app, "log-panel");

    send(&mut app, Message::Logs(log_panel::Message::Close));
    send(
        &mut app,
        Message::Editor(presswork_editor::Action::Insert("#nothing\n".to_owned())),
    );
    app.compile_now();
    render(&mut app, "write-error");

    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", BOOK),
    ]);
    open_folder(&mut app, book.path());
    send(
        &mut app,
        Message::Editor(EditorAction::Move {
            motion: Motion::DocumentEnd,
            extend: false,
        }),
    );
    send(
        &mut app,
        Message::Editor(EditorAction::Insert(
            "\nThe last proof goes to the printer.\n".to_owned(),
        )),
    );
    app.compile_now();
    let sentence = "Good books start with good paper.";
    let start = BOOK.find(sentence).unwrap();
    select(&mut app, start, start + sentence.len());
    render(&mut app, "project");
    render_schemes(&mut app);

    render_find(&mut app);

    send(&mut app, Message::MenuItem(menu::Item::Quit));
    render(&mut app, "unsaved");
    send(&mut app, Message::Unsaved(unsaved::Answer::Cancel));

    send(&mut app, Message::Preview(PreviewAction::ZoomIn));
    send(&mut app, Message::Preview(PreviewAction::ZoomIn));
    render(&mut app, "preview-zoom");
    send(&mut app, Message::Preview(PreviewAction::FitWidth));

    send(&mut app, Message::Preview(PreviewAction::Detach));
    let preview = app.preview_window().unwrap();
    render_window(&mut app, "preview-window", Some(preview), PREVIEW);
    send(&mut app, Message::WindowClosed(preview));

    render_notice(&mut app);
    send(&mut app, Message::SelectWorkspace(Workspace::Plan));
    render(&mut app, "plan-workspace");

    send(&mut app, Message::SelectWorkspace(Workspace::Write));
    for message in [
        ToolchainMessage::Use(Version::new(0, 14, 1), PageLayout::Corrected),
        ToolchainMessage::Toggle,
        ToolchainMessage::Loaded(Ok(sample_releases())),
        ToolchainMessage::Progress(Version::new(0, 14, 1), 45),
    ] {
        send(&mut app, Message::Toolchains(message));
    }
    render(&mut app, "toolchains");
    send(&mut app, Message::Toolchains(ToolchainMessage::Toggle));

    render_server(&mut app);
    render_members(&mut app);
    render_support(&mut app);
    render_chat(&mut app);
    render_tasks(&mut app);
    render_library(&mut app);
    render_spreads(&mut app);
    render_price(&mut app);
    render_publish(&mut app);
    render_cover_script(&mut app);
    render_shop_data(&mut app);
    render_typeset(&mut app);
    render_problem_marks(&mut app);
    render_picture_size(&mut app);
    render_page_locks(&mut app);
    render_source_checks(&mut app);
    render_house_style(&mut app);
    render_suggestions(&mut app);
    render_server_suggestions(&mut app);
    render_packages(&mut app);
    render_files(&mut app);
    render_draft(&mut app);
    render_index();
    render_corrections();
    render_python_tests();
    render_home();
}

#[test]
fn the_buttons_of_each_screen_have_one_height() {
    let uneven = &measured().uneven;
    assert!(uneven.is_empty(), "{}", uneven.join("\n"));
}

/// Each pair has the screen while its data loads, and the same screen with the data.
const LOADS: [(&str, &str); 9] = [
    ("archive-loads", "archive"),
    ("books-waiting", "books-board"),
    ("history-waiting", "history"),
    ("library-waiting", "server-library"),
    ("server-home-loads", "server-home"),
    ("task-templates-waiting", "task-templates"),
    ("tasks-waiting", "tasks-list"),
    ("wiki-text-waits", "wiki-page"),
    ("wiki-waiting", "wiki-page"),
];

#[test]
fn no_words_move_when_the_data_comes() {
    let places = &measured().places;
    let moved: Vec<String> = LOADS
        .iter()
        .flat_map(|(before, after)| {
            moved(&places[*before], &places[*after])
                .into_iter()
                .map(move |words| format!("{after}: {words}"))
        })
        .collect();
    assert!(moved.is_empty(), "{}", moved.join("\n"));
}

/// The tests in the pictures. Each value at the end of a line is a value of the sample book.
const TEST_FILE: &str = "tests/test_book.py";
const PAGE_TESTS: &str = r#""""The pages of the book."""

from presswork import Layout
from presswork.typst import cm, mm


def test_the_title_is_high(book: Layout):
    title = book.line("Field Notes")
    assert title.top < cm(3)


def test_the_margin_is_empty(book: Layout):
    right = book.pages[0].area.right
    for line in book.lines:
        assert line.right < right + mm(1)


def test_the_text_has_an_indent(book: Layout):
    first = book.line("Good books")
    assert first.left > mm(20)
"#;

fn render_python_tests() {
    let manifest = "[project]\nname = \"Field Notes\"\n[tests]\nbefore-export = true\n";
    let book = folder(&[("presswork.toml", manifest), ("main.typ", BOOK)]);
    std::fs::create_dir(book.path().join("tests")).unwrap();
    let mut app = sample_app(None);
    open_folder(&mut app, book.path());
    app.compile_now();
    send(&mut app, Message::MenuItem(menu::Item::Tests));
    render(&mut app, "python-tests-setup");

    std::fs::write(book.path().join(TEST_FILE), PAGE_TESTS).unwrap();
    send(
        &mut app,
        Message::Files(FileMessage::Open(TEST_FILE.into())),
    );
    app.test_panel().set_ready(true);
    send(&mut app, Message::Tests(TestMessage::Examples));
    render(&mut app, "python-tests-examples");
    send(&mut app, Message::Tests(TestMessage::Examples));
    let run = app.test_panel().start(&Wish::All);
    render(&mut app, "python-tests-waiting");
    let step = |app: &mut App, event: Event| {
        send(
            app,
            Message::Tests(TestMessage::Step(run, Step::Event(event))),
        );
    };
    let id = |name: &str| format!("{TEST_FILE}::test_{name}");
    let places = [
        ("the_title_is_high", 7),
        ("the_margin_is_empty", 12),
        ("the_text_has_an_indent", 18),
    ];
    let tests = places.map(|(name, line)| Test {
        id: id(name),
        file: TEST_FILE.into(),
        line,
    });
    let tests = tests.to_vec();
    step(&mut app, Event::Collected { tests });
    for (event, (name, _)) in measured_pages(book.path(), id).into_iter().zip(places) {
        step(&mut app, Event::Started { id: id(name) });
        if name.contains("indent") {
            render(&mut app, "python-tests-running");
        }
        step(&mut app, event);
    }
    let ended = Message::Tests(TestMessage::Step(run, Step::Ended(Ok(()))));
    send(&mut app, ended);
    render(&mut app, "python-tests");
    send(&mut app, Message::Tests(TestMessage::ShowPage(2)));
    render(&mut app, "python-tests-page");
    send(&mut app, Message::Tests(TestMessage::ClosePage));

    app.test_panel().ask(Wish::All);
    render(&mut app, "python-tests-question");
}

/// The results of the tests in the pictures, measured on the pages of the sample book.
fn measured_pages(root: &Path, id: impl Fn(&str) -> String) -> [Event; 3] {
    const MM: f64 = 72.0 / 25.4;
    let world = World::open(
        crate::compiler::fonts(),
        None,
        root.to_path_buf(),
        Path::new("main.typ"),
    );
    let mut typesetter = Typesetter::new(world);
    let main = Path::new("main.typ");
    let typeset = typesetter
        .typeset(main, BOOK, &[], &TypesetSettings::default())
        .unwrap();
    let page = &typeset.layout.pages[0];
    let line = |words: &str| {
        let found = page.lines.iter().find(|line| line.text.contains(words));
        found.unwrap()
    };
    let (title, first) = (line("Field Notes"), line("Good books"));
    let left = |line: &LayoutLine| line.runs[0].x;
    let right = |line: &LayoutLine| line.runs.last().map_or(0.0, |run| run.x + run.width);
    let rights = || {
        let pages = typeset.layout.pages.iter();
        pages.flat_map(|page| page.lines.iter().map(right))
    };
    let number = |line: usize, least: f64, most: f64| LineValue {
        line,
        value: Measured::Number {
            least: least / MM,
            most: most / MM,
            digits: 1,
            unit: Some(Unit::Mm),
        },
    };
    let on_page = |line: usize| LineValue {
        line,
        value: Measured::Page {
            words: vec![page.label.clone()],
        },
    };
    let top = title.baseline - title.ascent;
    let passed = |name: &str, values: Vec<LineValue>| Event::Finished {
        id: id(name),
        outcome: Outcome::Passed,
        seconds: 0.2,
        message: String::new(),
        line: None,
        differs: false,
        finding: None,
        page: None,
        values,
    };
    let finding = Finding {
        measure: "left".to_owned(),
        value: Value::Number(left(first) / MM),
        source: "first.left".to_owned(),
        unit: Some(Unit::Mm),
        digits: 1,
        words: Some("Good books start with good paper. The\u{2026}".to_owned()),
        page: Some(page.label.clone()),
        other: None,
        relation: Some(Relation::More),
        wanted: Some(Value::Number(20.0)),
    };
    #[expect(clippy::cast_possible_truncation, reason = "A page is small.")]
    let short = |length: f64| length as f32;
    let picture = MeasuredPage {
        width: short(page.width),
        height: short(page.height),
        marks: vec![Mark {
            left: short(left(first)),
            top: short(first.baseline - first.ascent),
            right: short(right(first)),
            bottom: short(first.baseline + first.descent),
        }],
        picture: typesetter.picture(main, BOOK, &[], 0, usize::MAX).unwrap(),
    };
    [
        passed("the_title_is_high", vec![on_page(8), number(9, top, top)]),
        passed(
            "the_margin_is_empty",
            vec![number(
                15,
                rights().fold(f64::MAX, f64::min),
                rights().fold(0.0, f64::max),
            )],
        ),
        Event::Finished {
            id: id("the_text_has_an_indent"),
            outcome: Outcome::Failed,
            seconds: 0.2,
            message: "assert 51 > 57".to_owned(),
            line: Some(20),
            differs: false,
            finding: Some(Box::new(finding)),
            page: Some(Box::new(picture)),
            values: vec![on_page(19), number(20, left(first), left(first))],
        },
    ]
}

fn render_index() {
    let mut text = BOOK.replace(
        "Good books start with good paper. The weight, the grain,",
        "Good books start with good paper#index(\"paper\"). The weight#index(\"paper\", \"weight\"), \
         the grain#index(\"paper\", \"grain\"),",
    );
    text.insert_str(0, "#import \"index.typ\": index, print-index\n");
    text.push_str(
        "\n#index(\"stock\", see: \"paper\")\n#pagebreak()\n= Presses\nA wooden press#index(\"press\") needs \
         damp paper#index(\"paper\"), and an iron press#index(\"press\", \"iron\") does not.\n\
         #pagebreak()\n#print-index()\n",
    );
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", &text),
        ("index.typ", presswork_typst::INDEX_SOURCE),
    ]);
    let mut app = sample_app(None);
    open_folder(&mut app, book.path());
    app.compile_now();
    send(
        &mut app,
        Message::Outline(crate::outline_panel::Message::Toggle),
    );
    send(&mut app, Message::Index(IndexMessage::Toggle));
    send(&mut app, Message::Index(IndexMessage::Go(1)));
    render(&mut app, "book-index");
}

fn render_notice(app: &mut App) {
    let notes = folder(&[("notes.txt", "")]);
    open_folder(app, notes.path());
    render(app, "notice");
    send(app, Message::Notifications(NotificationsMessage::Toggle));
    render(app, "notifications");
    send(app, Message::Notifications(NotificationsMessage::Toggle));
    send(app, Message::DismissNotice);
}

fn render_settings(app: &mut App) {
    send(app, Message::MenuItem(menu::Item::Settings));
    render(app, "settings");
    send(
        app,
        Message::Settings(SettingsMessage::Query("dark".to_owned())),
    );
    render(app, "settings-search");
    send(app, Message::MenuItem(menu::Item::Settings));
}

fn render_home() {
    let shelf = tempfile::Builder::new()
        .prefix("books")
        .rand_bytes(0)
        .tempdir()
        .unwrap();
    let mut app = sample_app(None);
    for (path, name, pages, words) in [
        ("spring-list", "Spring List", 24, 5_120),
        ("press-history", "Press History", 388, 121_400),
        ("atlas-of-presses", "Atlas of Presses", 212, 48_210),
        ("field-notes", "Field Notes", 96, 27_350),
    ] {
        let book = shelf.path().join(path);
        std::fs::create_dir(&book).unwrap();
        let manifest = format!("[project]\nname = \"{name}\"\n");
        std::fs::write(book.join("presswork.toml"), manifest).unwrap();
        std::fs::write(book.join("main.typ"), BOOK).unwrap();
        open_folder(&mut app, &book);
        app.compile_now();
        app.recent.set_size(&book, BookSize { pages, words });
    }
    send(&mut app, Message::SelectWorkspace(Workspace::Home));
    render(&mut app, "home");

    send(&mut app, Message::SelectWorkspace(Workspace::Write));
    let table = BOOK.find("columns: 3").unwrap();
    select(&mut app, table, table);
    send(&mut app, Message::MenuItem(menu::Item::Table));
    render(&mut app, "table-builder");
    send(&mut app, Message::Table(TableMessage::ToggleMerge));
    for (row, column) in [(1, 0), (2, 0), (3, 1), (3, 2), (1, 1)] {
        let pick = TableMessage::Pick(row, column);
        send(&mut app, Message::Table(pick));
    }
    render(&mut app, "table-merge");
    send(&mut app, Message::Table(TableMessage::Cancel));
    send(&mut app, Message::MenuItem(menu::Item::Design));
    render(&mut app, "page-design");
    send(&mut app, Message::Design(DesignMessage::Cancel));
    send(&mut app, Message::MenuItem(menu::Item::NewProject));
    render(&mut app, "new-project");
    send(&mut app, Message::Escape);
    let formula = BOOK.find("area").unwrap();
    select(&mut app, formula, formula);
    send(&mut app, Message::MenuItem(menu::Item::Math));
    send(&mut app, Message::Math(MathMessage::Group(1)));
    app.draw_equation();
    render(&mut app, "math-builder");
    send(&mut app, Message::Math(MathMessage::Cancel));
    send(&mut app, Message::MenuItem(menu::Item::Vim));
    render(&mut app, "vim-normal");
    for typed in ['v', '2', 'e'] {
        let key = VimKey::Character {
            typed,
            latin: typed,
        };
        send(&mut app, Message::Vim(key));
    }
    render(&mut app, "vim-visual");
    send(&mut app, Message::MenuItem(menu::Item::Vim));
}

fn render_files(app: &mut App) {
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", "= Field Notes\n#include \"chapters/one.typ\"\n"),
    ]);
    for part in ["chapters", "images"] {
        std::fs::create_dir(book.path().join(part)).unwrap();
    }
    std::fs::write(
        book.path().join("chapters").join("one.typ"),
        "= One\nThe press stopped.\n",
    )
    .unwrap();
    std::fs::write(
        book.path().join("images").join("cover.png"),
        [0x89, b'P', b'N', b'G', 0xff, 0xfe],
    )
    .unwrap();
    open_folder(app, book.path());
    app.compile_now();
    send(
        app,
        Message::Files(crate::file_panel::Message::Open(PathBuf::from(
            "images/cover.png",
        ))),
    );
    render(app, "files-image");
    render_versions(app);
    render_image(app);
}

fn render_image(app: &mut App) {
    use crate::image_dialog::{Message as ImageMessage, Width};
    let photo = PathBuf::from("photos").join("iron-press.jpg");
    for message in [
        ImageMessage::Picked(Some(photo)),
        ImageMessage::Caption("The iron press of 1840".to_owned()),
        ImageMessage::Alt("A tall press with a long handle at its right side".to_owned()),
        ImageMessage::Width(Width::Most),
    ] {
        send(app, Message::Image(message));
    }
    render(app, "image");
    send(app, Message::Image(ImageMessage::Cancel));
}

fn render_versions(app: &mut App) {
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", HANDBOOK),
    ]);
    let versions = book.path().join(".presswork/history/main.typ");
    std::fs::create_dir_all(&versions).unwrap();
    let ink = HANDBOOK.find("#pagebreak()").unwrap();
    let edited = HANDBOOK
        .replace(" Then print ten sheets and compare them.", "")
        .replace("Hold each sheet to the light", "Look at each sheet");
    for (second, text) in [
        (1_797_674_400, &HANDBOOK[..ink]),
        (1_797_847_200, edited.as_str()),
        (1_797_849_900, edited.as_str()),
    ] {
        std::fs::write(versions.join(format!("{second}.txt")), text).unwrap();
    }
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::Pane(Pane::History));
    render(app, "versions");
    let version = Timestamp::from_second(1_797_849_900).unwrap();
    let select = crate::versions::Message::Select(version);
    send(app, Message::Versions(select));
    render(app, "version-changes");
    send(app, Message::Pane(Pane::Preview));
}
const PACKAGE_README: &str = "# Sketch\n\nSketch draws figures with Typst.\n\n\
                              ## Usage\n\n\
                              ```typ\n#import \"@preview/sketch:0.3.4\"\n\
                              #sketch.canvas({\n  circle((0, 0), radius: 1)\n})\n```\n\n\
                              - Lines, circles, and arcs\n\
                              - Points with `anchors`\n\n\
                              Read the [manual](https://example.com/sketch).\n";

pub(crate) fn package(name: &str, version: &str, description: &str) -> PackageInfo {
    PackageInfo {
        name: name.to_owned(),
        version: version.to_owned(),
        description: Some(description.to_owned()),
        ..PackageInfo::default()
    }
}

fn field_packages(press: Uuid) -> Vec<TeamPackage> {
    let package = |id: u128, name: &str, version: &str, description: &str| TeamPackage {
        id: Uuid::from_u128(id),
        organization_id: press,
        name: name.to_owned(),
        version: version.to_owned(),
        description: Some(description.to_owned()),
        authors: vec!["Ann Lee".to_owned()],
        license: None,
        repository: None,
        compiler: None,
        size: 4_200,
        sha256: String::new(),
        published_by_name: Some("Ann Lee".to_owned()),
        published_at: "2026-11-30T09:00:00Z".parse().unwrap(),
        is_archived: false,
    };
    vec![
        package(
            1,
            "field-notes",
            "2.1.0",
            "The series Field Notes: pages, headings, and captions.",
        ),
        package(
            2,
            "field-notes",
            "2.0.3",
            "The series Field Notes: pages, headings, and captions.",
        ),
        package(
            3,
            "imprint",
            "1.4.0",
            "The title page and the page with the rights.",
        ),
    ]
}

fn render_team_package(app: &mut App) {
    let press = Uuid::from_u128(1);
    app.show_teams(vec![Organization {
        id: press,
        name: "Field Press".to_owned(),
        manages: true,
    }]);
    let readme = "# Field Notes\n\nPut this rule at the start of the book:\n\n\
                  ```typ\n#show: book.with(title: \"Moths of the Coast\")\n```\n";
    for message in [
        PackagesMessage::TeamLoaded(press, Ok(field_packages(press))),
        PackagesMessage::SelectVersion(Uuid::from_u128(1)),
        PackagesMessage::TeamReadme(Uuid::from_u128(1), Ok(Some(readme.to_owned()))),
    ] {
        send(app, Message::Packages(message));
    }
    render(app, "packages-team");
    app.show_teams(Vec::new());
}

/// The form with an address, and the package that comes from it.
fn render_git_package(app: &mut App) {
    let address = "https://example.org/press/letterhead";
    let repository = TestRepository::of_package("letterhead", &["1.1.0", "1.2.0"]).unwrap();
    let data = tempfile::tempdir().unwrap();
    app.use_repository(&Address::parse(address).unwrap(), &repository, data.path());
    let git = |message| Message::Packages(PackagesMessage::Git(message));
    send(app, git(GitMessage::OpenForm));
    send(app, git(GitMessage::Address(address.to_owned())));
    render(app, "packages-git-form");
    let mut tasks = vec![app.update(git(GitMessage::Add))];
    while let Some(task) = tasks.pop() {
        for message in crate::testing::run_task(task) {
            tasks.push(app.update(message));
        }
    }
    // The project is on a server that does not exist.
    send(app, Message::DismissNotice);
    render(app, "packages-git");
    send(app, git(GitMessage::Remove("letterhead".to_owned())));
}

fn render_own_package(app: &mut App) {
    let folder = std::env::temp_dir().join("Press").join("letterhead");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("typst.toml"),
        "[package]\nname = \"letterhead\"\nversion = \"1.2.0\"\nentrypoint = \"lib.typ\"\n\
         description = \"The letters and the invoices of the press.\"\nauthors = [\"Ann Lee\"]\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("README.md"),
        "# Letterhead\n\nPut your text into `letter`:\n\n\
         ```typ\n#show: letter.with(to: \"The binder\")\n```\n",
    )
    .unwrap();
    send(
        app,
        Message::Packages(PackagesMessage::Query(String::new())),
    );
    send(
        app,
        Message::Packages(PackagesMessage::FolderPicked(Some(folder.clone()))),
    );
    render(app, "packages-own");
    let added = app.first_package_folder();
    send(app, Message::Packages(PackagesMessage::RemoveFolder(added)));
}

fn render_packages(app: &mut App) {
    send(app, Message::SelectWorkspace(Workspace::Write));
    send(app, Message::Pane(Pane::Packages));
    let index = PackageIndex::new(vec![
        PackageInfo {
            authors: vec!["Ann Lee".to_owned(), "Bob Ito".to_owned()],
            license: Some("MIT".to_owned()),
            repository: Some("https://example.com/sketch".to_owned()),
            compiler: Some("0.13.1".to_owned()),
            ..package(
                "sketch",
                "0.3.4",
                "Draw figures with lines, circles, and arcs.",
            )
        },
        package("sketch", "0.3.3", "Draw figures."),
        package("sketch-plot", "0.1.1", "Plots for sketch."),
        package(
            "arrows",
            "0.5.7",
            "Diagrams with nodes and arrows. Uses sketch.",
        ),
        package("tables", "0.0.9", "Tables with more control."),
        package("slides", "0.6.1", "Presentation slides."),
    ]);
    send(
        app,
        Message::Packages(PackagesMessage::Loaded(Ok(Arc::new(index)))),
    );
    send(
        app,
        Message::Packages(PackagesMessage::Query("sketch".to_owned())),
    );
    send(
        app,
        Message::Packages(PackagesMessage::Select("sketch".to_owned())),
    );
    send(
        app,
        Message::Packages(PackagesMessage::Readme {
            name: "sketch".to_owned(),
            version: "0.3.4".to_owned(),
            result: Ok(Some(PACKAGE_README.to_owned())),
        }),
    );
    render(app, "packages");
    render_own_package(app);
    render_team_package(app);
    render_git_package(app);
    send(app, Message::Pane(Pane::Docs));
    render(app, "docs-contents");
    send(app, Message::Docs(DocsMessage::Open("text".to_owned())));
    render(app, "docs-page");
    send(app, Message::Docs(DocsMessage::Open("circle".to_owned())));
    render(app, "docs-example");
    send(app, Message::Pane(Pane::Preview));
}

const LIVE_SUGGESTED: &str = "#set text(font: \"Libertinus Serif\")\n= Paper\n\n\
                              The press prints fourtwelve sheets in an hour. \
                              Each proof goes to the author.\n";

const SERVER_MAIN: &str = "#set page(width: 105mm, height: 148mm, margin: 14mm)\n\
                           #set text(size: 9pt)\n#include \"chapters/paper.typ\"\n";

fn main_arrives(app: &mut App) {
    let mut server = TextDocument::new();
    server
        .apply(
            &ChangeSet::new(0, [Edit::insert(Position::new(0), SERVER_MAIN)]).unwrap(),
            None,
        )
        .unwrap();
    send(
        app,
        Message::Live(LiveEvent::Received(LiveMessage::Subscribed {
            document: Uuid::from_u128(201),
            version: server.version(),
            data: server
                .updates_since(&TextDocument::new().version())
                .unwrap(),
        })),
    );
}

fn render_server_suggestions(app: &mut App) {
    let id = Uuid::from_u128(202);
    let document = Document {
        id,
        project_id: Uuid::from_u128(2),
        path: "chapters/paper.typ".to_owned(),
    };
    send(app, Message::Server(ServerMessage::Made(Ok(document))));
    send(app, Message::Unsaved(unsaved::Answer::Discard));
    let (sender, _receiver) = futures::channel::mpsc::unbounded();
    send(app, Message::Live(LiveEvent::Ready(sender)));
    send(app, Message::Live(LiveEvent::Connected(1)));
    let by_bob = |kind, start: usize, end: usize| Suggestion {
        kind,
        range: Position::new(start)..Position::new(end),
        author: "Bob".to_owned(),
        time: 1_795_340_000,
    };
    let four = LIVE_SUGGESTED.find("four").unwrap();
    let marks = [
        by_bob(SuggestionKind::Deletion, four, four + "four".len()),
        by_bob(
            SuggestionKind::Insertion,
            four + "four".len(),
            four + "fourtwelve".len(),
        ),
    ];
    let mut server = TextDocument::new();
    server
        .apply(
            &ChangeSet::new(0, [Edit::insert(Position::new(0), LIVE_SUGGESTED)]).unwrap(),
            Some(&marks),
        )
        .unwrap();
    send(
        app,
        Message::Live(LiveEvent::Received(LiveMessage::Subscribed {
            document: id,
            version: server.version(),
            data: server
                .updates_since(&TextDocument::new().version())
                .unwrap(),
        })),
    );
    main_arrives(app);
    let author = LIVE_SUGGESTED.find("the author").unwrap() + "the author".len();
    select(app, author, author);
    send(
        app,
        Message::Editor(EditorAction::Insert(" and the editor".to_owned())),
    );
    app.compile_now();
    send(app, Message::Hover(Some(Position::new(four + 1))));
    render(app, "server-suggestions");
    send(app, Message::Hover(None));
    render_presence(app, id, &server);
    render_tickets(app, id, &server);
}

fn render_presence(app: &mut App, id: Uuid, server: &TextDocument) {
    let text = server.text();
    let person = |connection: u64, name: &str, anchor: &str, head: &str, following| {
        let at = |words: &str| {
            server
                .cursor(Position::new(text.find(words).unwrap()))
                .unwrap()
        };
        LiveMessage::Presence {
            document: id,
            peer: presswork_api::live::Peer {
                connection,
                user: person_id(name),
                name: name.to_owned(),
            },
            presence: Box::new(presswork_api::live::Presence {
                selections: vec![presswork_api::live::Selection {
                    anchor: at(anchor),
                    head: at(head),
                }],
                view: None,
                following,
            }),
        }
    };
    for presence in [
        person(3, "Bob", "Paper", "Paper", None),
        person(4, "Cleo", "Each proof", "goes to", Some(1)),
    ] {
        send(app, Message::Live(LiveEvent::Received(presence)));
    }
    render(app, "presence");
}

fn tickets_of_the_project(
    ticket: &presswork_api::Ticket,
    question: presswork_api::Comment,
) -> Message {
    let elsewhere = presswork_api::Ticket {
        id: Uuid::from_u128(52),
        document_id: Uuid::from_u128(201),
        anchor: presswork_api::Anchor {
            start: vec![1],
            end: vec![2],
            quote: "First edition".to_owned(),
        },
        comments: vec![question],
        assignee: None,
        number: 15,
        ..ticket.clone()
    };
    let open = vec![ticket.clone(), elsewhere];
    Message::Tickets(TicketMessage::ProjectLoaded(Uuid::from_u128(2), Ok(open)))
}

fn render_tickets(app: &mut App, id: Uuid, server: &TextDocument) {
    let text = server.text();
    let stamp: Timestamp = "2026-12-21T08:30:00Z".parse().unwrap();
    let comment = |name: &str, words: &str| presswork_api::Comment {
        id: Uuid::nil(),
        author_id: Some(person_id(name)),
        author_name: name.to_owned(),
        text: words.to_owned(),
        created_at: stamp,
    };
    let hour = text.find("in an hour").unwrap();
    let ticket = presswork_api::Ticket {
        id: Uuid::from_u128(50),
        document_id: id,
        anchor: presswork_api::Anchor {
            start: server.cursor(Position::new(hour)).unwrap(),
            end: server
                .end_cursor(Position::new(hour + "in an hour".len()))
                .unwrap(),
            quote: "in an hour".to_owned(),
        },
        state: presswork_api::TicketState::Open,
        created_by: Some(person_id("Cleo")),
        created_at: stamp,
        updated_at: stamp,
        comments: vec![
            comment("Cleo", "Is this rate for one press or for the shop?"),
            comment("Bob", "For one press."),
        ],
        assignee: Some(presswork_api::Member {
            id: person_id("Bob"),
            name: "Bob".to_owned(),
        }),
        number: 12,
    };
    let members = ["Bob", "Cleo", "Dev"]
        .map(|name| presswork_api::Member {
            id: person_id(name),
            name: name.to_owned(),
        })
        .to_vec();
    send(
        app,
        Message::Tickets(TicketMessage::MembersLoaded(Ok(members))),
    );
    let question = comment("Dev", "Is this the second edition?");
    send(app, tickets_of_the_project(&ticket, question));
    send(
        app,
        Message::Tickets(TicketMessage::Loaded(Ok(vec![ticket]))),
    );
    send(app, Message::Tickets(TicketMessage::Toggle));
    send(
        app,
        Message::Tickets(TicketMessage::Select(Uuid::from_u128(50))),
    );
    send(
        app,
        Message::Tickets(TicketMessage::BacklinksLoaded(
            Uuid::from_u128(50),
            Ok(crate::ticket_panel::MentionedIn {
                comments: vec![presswork_api::Backlink {
                    ticket_id: Uuid::from_u128(51),
                    ticket_number: 14,
                    document_id: id,
                    project_id: Uuid::from_u128(2),
                    path: "chapters/press.typ".to_owned(),
                    author_name: "Dev".to_owned(),
                    excerpt: "Same rate as #12.".to_owned(),
                    created_at: stamp,
                }],
                pages: Vec::new(),
            }),
        )),
    );
    send(
        app,
        Message::Tickets(TicketMessage::ReplyDraft("Thanks. @d".to_owned())),
    );
    let structure = || Message::Outline(crate::outline_panel::Message::Toggle);
    send(app, structure());
    render(app, "tickets");
    send(app, structure());
    app.compile_now();
    send(app, Message::Preview(PreviewAction::Comments));
    render(app, "page-comments");
    send(app, Message::Preview(PreviewAction::Comments));
    send(app, Message::Related(crate::related_panel::Message::Toggle));
    render(app, "related");
    send(app, Message::Related(crate::related_panel::Message::Toggle));
    send(app, Message::Tickets(TicketMessage::Toggle));
    render_inbox(app, id, stamp);
    render_offline(app);
    render_history(app, id);
}

fn render_offline(app: &mut App) {
    use crate::offline_queue::{Change, Message as OfflineMessage};
    for change in [
        Change::Comment {
            ticket: Uuid::from_u128(50),
            text: "For one press, at 24 sheets in an hour.".to_owned(),
        },
        Change::EditTicket {
            ticket: Uuid::from_u128(50),
            change: presswork_api::TicketChange {
                state: Some(presswork_api::TicketState::Resolved),
                ..presswork_api::TicketChange::default()
            },
        },
    ] {
        send(app, Message::Tickets(TicketMessage::Queued(change.into())));
    }
    send(
        app,
        Message::QueueSent(
            1,
            Err(crate::server_dialog::Problem::Refused(
                "You do not have the permission for this function.".to_owned(),
            )),
        ),
    );
    send(
        app,
        Message::QueueSent(2, Err(crate::server_dialog::Problem::Unreachable)),
    );
    send(app, Message::Offline(OfflineMessage::Toggle));
    render(app, "offline-queue");
    for id in [1, 2] {
        send(app, Message::Offline(OfflineMessage::Discard(id)));
    }
    send(app, Message::Offline(OfflineMessage::Close));
}

fn render_inbox(app: &mut App, document: Uuid, stamp: jiff::Timestamp) {
    let notification = |id: u128,
                        kind: presswork_api::NotificationKind,
                        actor: &str,
                        excerpt: &str,
                        minutes: i64,
                        read: bool| presswork_api::Notification {
        id: Uuid::from_u128(id),
        kind,
        ticket_id: Uuid::from_u128(50),
        document_id: document,
        project_id: Uuid::from_u128(2),
        path: "chapters/press.typ".to_owned(),
        quote: "in an hour".to_owned(),
        actor_id: Some(person_id(actor)),
        actor_name: actor.to_owned(),
        excerpt: excerpt.to_owned(),
        created_at: stamp
            .checked_sub(jiff::SignedDuration::from_mins(minutes))
            .unwrap(),
        read,
        chat: None,
        task: None,
        proof: None,
        annotation: None,
        permission: None,
    };
    let notifications = vec![
        presswork_api::Notification {
            permission: Some(presswork_api::PermissionNotice {
                organization: Uuid::from_u128(1),
                project_name: "Field Notes".to_owned(),
                request: Uuid::from_u128(71),
                permission: presswork_api::Permission::SeePrice,
                answer: None,
            }),
            ..notification(
                84,
                presswork_api::NotificationKind::PermissionRequested,
                "Bob",
                "For the offer to the museum shop.",
                1,
                false,
            )
        },
        presswork_api::Notification {
            proof: Some(presswork_api::ProofNotice {
                project_name: "Field Notes".to_owned(),
                proof: Uuid::from_u128(70),
                title: "Second proof".to_owned(),
                page: 3,
            }),
            ..notification(
                83,
                presswork_api::NotificationKind::Replied,
                "Dev Rao",
                "The caption is too near the table.",
                2,
                false,
            )
        },
        notification(
            82,
            presswork_api::NotificationKind::Replied,
            "Bob",
            "For one press.",
            5,
            false,
        ),
        notification(
            81,
            presswork_api::NotificationKind::Assigned,
            "Cleo",
            "",
            40,
            false,
        ),
        notification(
            80,
            presswork_api::NotificationKind::Mentioned,
            "Cleo",
            "@Ann is this rate for one press or for the shop?",
            42,
            true,
        ),
    ];
    send(app, Message::Inbox(InboxMessage::Loaded(Ok(notifications))));
    send(app, Message::Inbox(InboxMessage::Toggle));
    render(app, "inbox");
    send(app, Message::Inbox(InboxMessage::Toggle));
}

fn render_history(app: &mut App, id: Uuid) {
    let proofs = Uuid::from_u128(60);
    let revision = |revision_id: Uuid, message: &str, second: i64| presswork_api::Revision {
        id: revision_id,
        project_id: Uuid::from_u128(2),
        message: message.to_owned(),
        created_by: Some(person_id("Cleo")),
        author_name: "Cleo".to_owned(),
        created_at: jiff::Timestamp::from_second(second).unwrap(),
    };
    send(app, Message::Pane(Pane::History));
    render(app, "history-waiting");
    send(
        app,
        Message::History(HistoryMessage::Loaded(Ok(vec![
            revision(proofs, "First proofs", 1_795_340_000),
            revision(Uuid::from_u128(61), "Draft for the author", 1_795_000_000),
        ]))),
    );
    render(app, "history");
    send(app, Message::History(HistoryMessage::Select(proofs)));
    send(
        app,
        Message::History(HistoryMessage::TextLoaded(Ok(
            presswork_api::RevisionText {
                revision_id: proofs,
                document_id: id,
                text: LIVE_SUGGESTED.replace("fourtwelve", "four"),
            },
        ))),
    );
    render(app, "history-compare");
    let mut pending =
        crate::testing::run_task(app.update(Message::History(HistoryMessage::ShowPages(true))));
    for _ in 0..50 {
        let Some(message) = pending.pop() else {
            break;
        };
        pending.extend(crate::testing::run_task(app.update(message)));
    }
    render(app, "history-pages");
    send(app, Message::History(HistoryMessage::ShowPages(false)));
    send(app, Message::History(HistoryMessage::Back));
    render_edits(app, id);
    send(app, Message::Pane(Pane::Preview));
}

fn render_edits(app: &mut App, id: Uuid) {
    let step = |first: i64, last: i64, author: &str, second: i64| presswork_api::EditStep {
        first,
        last,
        created_by: Some(person_id(author)),
        author_name: author.to_owned(),
        started_at: jiff::Timestamp::from_second(second - 240).unwrap(),
        ended_at: jiff::Timestamp::from_second(second).unwrap(),
    };
    let text = |sequence: i64, text: String| {
        Message::History(HistoryMessage::EditTextLoaded(Ok(
            presswork_api::EditText {
                document_id: id,
                sequence,
                text,
            },
        )))
    };
    send(app, Message::History(HistoryMessage::OpenEdits));
    send(
        app,
        Message::History(HistoryMessage::EditsLoaded(Ok(vec![
            step(1, 4, "Cleo", 1_795_000_000),
            step(5, 9, "Dev", 1_795_200_000),
            step(10, 12, "Cleo", 1_795_340_000),
        ]))),
    );
    send(app, text(9, LIVE_SUGGESTED.replace("fourtwelve", "four")));
    send(
        app,
        text(12, LIVE_SUGGESTED.replace("fourtwelve", "twelve")),
    );
    render(app, "history-edits");
    send(app, Message::History(HistoryMessage::Back));
}

const SUGGESTED: &str = "#set text(font: \"Libertinus Serif\")\n= Field notes\n\n\
                         The paper for the first proof comes from the mill. \
                         We cut each sheet by hand and fold it twice.\n";

fn render_suggestions(app: &mut App) {
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", SUGGESTED),
    ]);
    send(app, Message::SelectWorkspace(Workspace::Write));
    open_folder(app, book.path());
    app.suggest_as("Ann Lee");
    let first = SUGGESTED.find("first").unwrap();
    select(app, first, first + "first".len());
    send(
        app,
        Message::Editor(EditorAction::Insert("second".to_owned())),
    );
    let twice = SUGGESTED.find(" and fold it twice").unwrap() + "second".len();
    select(app, twice, twice + " and fold it twice".len());
    send(
        app,
        Message::Editor(EditorAction::Delete(presswork_editor::Deletion::Backward)),
    );
    let mill = SUGGESTED.find("mill").unwrap() + "second".len() + "mill".len();
    select(app, mill, mill);
    send(
        app,
        Message::Editor(EditorAction::Insert(" at Arches".to_owned())),
    );
    app.compile_now();
    send(app, Message::Hover(Some(Position::new(first + 2))));
    render(app, "suggestions");

    send(app, Message::Hover(None));
    select(app, first + 1, first + 1);
    send(
        app,
        Message::Complete(presswork_editor::CompletionEvent::Correct),
    );
    render(app, "suggestion-choices");
}

const STYLED_NOTES: &str = "#set text(font: \"Libertinus Serif\")\n= Field notes\n\n\
                            We organise the notes in order to find them on pages 12-19.\n\
                            The papr is cut by hand.\n";

const HOUSE_STYLE: &str = "[[rule]]\ntext = \"organise\"\nreplacement = \"organize\"\n\n\
                           [[rule]]\ntext = \"in order to\"\nreplacement = \"to\"\n\
                           message = \"Use the short form.\"\n\n\
                           [[rule]]\npattern = '(\\d+)-(\\d+)'\nreplacement = '$1–$2'\n\
                           message = \"Use an en dash between two numbers.\"\n";

fn render_house_style(app: &mut App) {
    let words = "field notes we organise the in order to find them on pages is cut by hand paper";
    let dic = format!(
        "{}\n{}\n",
        words.split(' ').count(),
        words.replace(' ', "\n")
    );
    let mut dictionaries = Dictionaries::default();
    dictionaries.insert(
        "en-US",
        Dictionary::new(b"SET UTF-8\n", dic.as_bytes()).unwrap(),
    );
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", STYLED_NOTES),
        ("presswork-style.toml", HOUSE_STYLE),
    ]);
    send(app, Message::SelectWorkspace(Workspace::Write));
    open_folder(app, book.path());
    send(
        app,
        Message::Proofreading(ProofreadingMessage::Loaded(Arc::new(dictionaries))),
    );
    app.compile_now();
    app.proofread_now();
    let range = STYLED_NOTES.find("12-19").unwrap() + 1;
    send(app, Message::Hover(Some(Position::new(range))));
    render(app, "house-style");

    send(app, Message::Hover(None));
    let personal = tempfile::tempdir().unwrap();
    app.set_personal_list(personal.path().join("personal-words.txt"));
    let papr = STYLED_NOTES.find("papr").unwrap();
    send(
        app,
        Message::Editor(EditorAction::MoveTo {
            position: Position::new(papr + 2),
            extend: false,
            goal: None,
        }),
    );
    app.correct_now();
    render(app, "corrections");
}

const TYPESET: &str = "#set page(width: 105mm, height: 74mm, margin: 8mm)\n\
                       #set text(font: \"Libertinus Serif\", size: 10pt, costs: (widow: 0%, orphan: 0%))\n\
                       #set par(justify: true)\n\
                       #lorem(70)\n\n\
                       A typesetter considers incomprehensibilities thoroughly. The last line of this \
                       paragraph is short \\ it.\n";

fn render_typeset(app: &mut App) {
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", TYPESET),
    ]);
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::SelectWorkspace(Workspace::Typeset));
    send(app, Message::Typeset(TypesetMessage::Show(0)));
    render(app, "typeset-qa");
}

fn render_problem_marks(app: &mut App) {
    let text = format!(
        "{TYPESET}#pagebreak()\n#text(fill: rgb(\"#d6249f\"))[A note in the color of the brand.]\n"
    );
    let book = folder(&[
        (
            "presswork.toml",
            "[project]\nname = \"Field Notes\"\n\n[[export]]\nname = \"Print\"\ncolors = \"cmyk\"\n",
        ),
        ("main.typ", &text),
    ]);
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::SelectWorkspace(Workspace::Write));
    render_scene(
        app,
        "problem-marks",
        None,
        (WIDTH, HEIGHT),
        Some("problem-1-0"),
    );
}

const FLAMES: &str = "#set page(width: 126mm, height: 178mm, margin: (x: 18mm, y: 20mm))\n\
    #set text(font: \"Libertinus Serif\", size: 10pt)\n\
    #set par(justify: true, first-line-indent: 1em)\n\n\
    Now, I have here a picture of the flames that come up from a wide fire. Each tongue of flame \
    has a different shape, and all of them came at almost the same time.\n\n\
    #figure(\n  image(\"tongues.png\", width: 55%, alt: \"Four flames\"),\n  caption: [Tongues of flame],\n)\n\n\
    It is too much to see at once with the eye. The picture keeps them apart for us, one next to \
    the other.\n";

/// The width of the page in points.
const FLAMES_WIDTH: f32 = 126.0 / 25.4 * 72.0;

/// A person pulls the lower right corner of the picture.
fn render_picture_size(app: &mut App) {
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", FLAMES),
    ]);
    let figure = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../film/book/figures/fig-06.png"
    );
    std::fs::copy(figure, book.path().join("tongues.png")).unwrap();
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::SelectWorkspace(Workspace::Write));
    let (x, y) = app.picture_corner();
    #[expect(clippy::cast_possible_truncation, reason = "a page is small")]
    let corner = iced::Vector::new(x as f32, y as f32);
    render_prepared(app, "picture-size", None, (WIDTH, HEIGHT), |ui| {
        let page = ui.find(iced::widget::Id::from("page-0")).unwrap().bounds();
        let scale = page.width / FLAMES_WIDTH;
        let from = page.position() + corner * scale;
        for (position, event) in [
            (from, None),
            (
                from,
                Some(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)),
            ),
            (from + iced::Vector::new(46.0, 26.0) * scale, None),
        ] {
            ui.point_at(position);
            let event = event.unwrap_or(iced::mouse::Event::CursorMoved { position });
            let _ = ui.simulate([iced::Event::Mouse(event)]);
        }
    });
}

const CHAPTERS: [&str; 3] = [
    "= On paper\n\nGood books start with good paper. The fine grain of the paper gives the \
     page its color, and the ink follows the grain. Hold each sheet to the light before the \
     first proof, and put the sheets with marks aside.\n",
    "= On ink\n\nBlack ink is not one color. Mix a small quantity, print it, and let it dry \
     for a night before you decide. The fine grain of a hard paper shows each fault of the \
     ink.\n",
    "= On the press\n\nA damp sheet takes less ink. Keep the paper in the press room for one \
     day, so it has the same moisture as the room. Then print ten sheets and compare them.\n",
];

fn render_page_locks(app: &mut App) {
    let main = format!(
        "#set page(paper: \"a6\", numbering: \"1\")\n#set text(font: \"Libertinus Serif\")\n\
         #set par(justify: true)\n{}",
        CHAPTERS.join("#pagebreak()\n")
    );
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", &main),
    ]);
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::Preview(PreviewAction::Thumbnails));
    send(app, Message::MenuItem(menu::Item::LockPages));
    send(app, Message::Lock(LockMessage::Pages("1-2".to_owned())));
    send(app, Message::Lock(LockMessage::Lock));
    send(app, Message::Lock(LockMessage::Close));
    let edit = main.find("and let it dry").unwrap();
    send(
        app,
        Message::Editor(EditorAction::MoveTo {
            position: Position::new(edit),
            extend: false,
            goal: None,
        }),
    );
    let words = "look at it in the light of the day, ".to_owned();
    send(app, Message::Editor(EditorAction::Insert(words)));
    app.compile_now();
    render(app, "page-locks");
    send(app, Message::Preview(PreviewAction::Thumbnails));
}

const CORRECTIONS: &str = r#"[[correction]]
id = "a"
page = "1"
words = "the light before the first proof"
text = "the daylight before the first proof"
for = "reprint"
file = "main.typ"
before = "Hold each sheet to "
by = "Ann Lee"
added = 2026-11-20

[[correction]]
id = "b"
page = "2"
words = "a small quantity"
text = "Give the quantity: 20 grams."
for = "reprint"
file = "main.typ"
by = "Ben Cole"
added = 2026-11-22
done = 2026-12-01

[[correction]]
id = "c"
page = "xi"
text = "The name of the mill has two l."
for = "reprint"
by = "Ann Lee"
added = 2026-11-25

[[correction]]
id = "d"
page = "3"
text = "Add a table with the moisture for each season."
for = "new-edition"
by = "Ben Cole"
added = 2026-11-22

[[correction]]
id = "e"
text = "New photo for the cover"
for = "new-edition"
added = 2026-12-02
"#;

fn render_corrections() {
    let main = format!(
        "#set page(paper: \"a6\", numbering: \"1\")\n#set text(font: \"Libertinus Serif\")\n\
         #set par(justify: true)\n{}",
        CHAPTERS.join("#pagebreak()\n")
    );
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", &main),
    ]);
    let mut app = sample_app(None);
    open_folder(&mut app, book.path());
    app.compile_now();
    let list = |app: &mut App, message| send(app, Message::Corrections(message));
    list(&mut app, CorrectionMessage::Toggle);
    render(&mut app, "next-edition-empty");

    let file = book.path().join("next-edition.toml");
    std::fs::write(&file, CORRECTIONS).unwrap();
    send(&mut app, Message::Focused);
    list(&mut app, CorrectionMessage::Go("a".to_owned()));
    render(&mut app, "next-edition");

    let words = "Keep the paper in the press room";
    let start = main.find(words).unwrap();
    select(&mut app, start, start + words.len());
    list(&mut app, CorrectionMessage::Start);
    render(&mut app, "next-edition-form");
    list(&mut app, CorrectionMessage::Cancel);
    list(&mut app, CorrectionMessage::Delete("c".to_owned()));
    render(&mut app, "next-edition-delete");
    list(&mut app, CorrectionMessage::Keep);

    list(&mut app, CorrectionMessage::Errata);
    render(&mut app, "errata");
    send(&mut app, Message::Errata(ErrataMessage::Close));
    std::fs::write(&file, "[[correction]]\ntext = \n").unwrap();
    send(&mut app, Message::Focused);
    render(&mut app, "next-edition-wrong");
}

const UNCHECKED: &str = "#set page(paper: \"a6\")\n#set text(font: \"Libertinus Serif\")\n#let draft = true\n\
                         = Prices of paper\n\nIn 1840, a ream was $5 or $10. The mill made \
                         ~50 reams each week #footnote[The books of the mill, 1841.].\n\n\
                         == The mill\n\nWrite to <author> for the list.\n";

fn render_source_checks(app: &mut App) {
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
        ("main.typ", UNCHECKED),
    ]);
    open_folder(app, book.path());
    app.compile_now();
    app.proofread_now();
    let price = UNCHECKED.find("$5").unwrap();
    send(
        app,
        Message::Editor(EditorAction::MoveTo {
            position: Position::new(price + 1),
            extend: false,
            goal: None,
        }),
    );
    app.correct_now();
    render(app, "source-checks");
}

const EXPORTS: &str = "[project]\nname = \"Field Notes\"\n\n\
                       [[export]]\nname = \"Print\"\nstandards = [\"a-2b\"]\nimage-ppi = 300\n\
                       page-size = \"148mm x 210mm\"\ncolors = \"cmyk\"\n\
                       output = \"out/field-notes-print.pdf\"\n\n\
                       [[export]]\nname = \"Screen\"\nstandards = [\"ua-1\"]\n\
                       output = \"out/field-notes.pdf\"\n\n\
                       [[export]]\nname = \"Pages\"\nformat = \"png\"\nppi = 144\n\
                       output = \"out/pages/page-{0p}.png\"\n";

const MAP: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"120\" height=\"80\">\
                   <rect width=\"120\" height=\"80\" fill=\"#E8E1D3\"/>\
                   <path d=\"M10 60 Q40 10 70 40 T110 20\" stroke=\"#8C2F39\" \
                   stroke-width=\"3\" fill=\"none\"/></svg>";

/// The Publish page of a book with a cover that a Python script draws.
fn render_cover_script(app: &mut App) {
    use presswork_python::{Change, State};

    let text = "#set page(width: 5.5in, height: 8.5in)\n= Candle Making\n\nText.\n";
    let manifest = "[project]\nname = \"Candle Making\"\n\n\
                    [[export]]\nname = \"Print\"\nstandards = [\"a-2b\"]\n\
                    output = \"out/candle-making.pdf\"\n";
    let book = folder(&[("presswork.toml", manifest), ("main.typ", text)]);
    presswork_python::write_cover(book.path()).unwrap();
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::SelectWorkspace(Workspace::Publish));
    let stood = |state| crate::cover_panel::Message::Stood(book.path().to_path_buf(), Ok(state));
    render(app, "publish-cover-new");
    app.show_built_cover(&[
        "The barcode is 2.1 mm from the fold. The smallest distance is 6.35 mm.",
    ]);
    send(app, Message::PythonCover(stood(State::NotRecorded)));
    render(app, "publish-cover");
    app.show_built_cover(&[]);
    let pages = Change::Pages {
        recorded: 212,
        now: 240,
    };
    send(
        app,
        Message::PythonCover(stood(State::Changed(vec![pages]))),
    );
    render(app, "publish-cover-changed");
    send(
        app,
        Message::PythonCover(crate::cover_panel::Message::Build),
    );
    render(app, "publish-cover-question");
    let no = crate::cover_panel::Message::Trust(false);
    send(app, Message::PythonCover(no));
}

fn render_shop_data(app: &mut App) {
    let text = "#set page(width: 5.5in, height: 8.5in)\n\
                #set document(title: \"Candle Making\", author: \"Ann Lee\")\n\
                = Candle Making\n\nText.\n";
    let manifest = "[project]\nname = \"Candle Making\"\n\n\
                    [publication]\npublisher = \"Field Press\"\n\
                    isbn = \"978-3-16-148410-0\"\n\n\
                    [[export]]\nname = \"Print\"\nstandards = [\"a-2b\"]\n\
                    output = \"out/candle-making.pdf\"\n";
    let book = folder(&[("presswork.toml", manifest), ("main.typ", text)]);
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::SelectWorkspace(Workspace::Publish));
    let export = Message::Shops(crate::shop_panel::Message::Export);
    send(app, export.clone());
    render(app, "publish-shops-missing");
    let complete = manifest.replace("isbn =", "published = \"2027-03\"\nisbn =");
    std::fs::write(book.path().join("presswork.toml"), complete).unwrap();
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::SelectWorkspace(Workspace::Publish));
    send(app, export);
    render(app, "publish-shops");
}

fn render_publish(app: &mut App) {
    let text = "#set page(paper: \"a5\")\n#set text(font: \"Libertinus Serif\")\n\
                #show heading: set text(fill: rgb(\"#8c2f39\"))\n\
                = Field notes\n\n#image(\"meadow.png\", width: 5cm, alt: \"A meadow at dawn\")\n\n\
                #image(\"map.svg\", width: 4cm)\n";
    let book = folder(&[
        ("presswork.toml", EXPORTS),
        ("main.typ", text),
        ("map.svg", MAP),
    ]);
    std::fs::write(book.path().join("meadow.png"), gradient(300, 200)).unwrap();
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::SelectWorkspace(Workspace::Publish));
    app.export_now(0);
    send(app, Message::Publish(PublishMessage::Export(2)));
    render(app, "publish");
    send(app, Message::Publish(PublishMessage::Edit(0)));
    render(app, "publish-form");
    let cancel = crate::export_form::Message::Cancel;
    send(app, Message::Publish(PublishMessage::Form(cancel)));
    send(app, Message::Publish(PublishMessage::Details));
    for (field, text) in [
        (DetailsField::Publisher, "Field Press"),
        (DetailsField::Isbn, "978-0-306-40615-7"),
        (DetailsField::EbookIsbn, "978-3-16-148410-0"),
        (DetailsField::Published, "03/01/2027"),
        (DetailsField::Subjects, "Printing, Paper"),
        (DetailsField::Rights, "© 2027 Ann Field"),
    ] {
        send(
            app,
            Message::Details(DetailsMessage::Set(field, text.to_owned())),
        );
    }
    render(app, "book-details");
    send(app, Message::Details(DetailsMessage::Cancel));
    render_cover(app);
    render_publish_server(app);
}

fn render_cover(app: &mut App) {
    send(app, Message::Publish(PublishMessage::Cover));
    let blurb = "Good books start with good paper. The fine grain of the paper gives \
                 the page its color, and the ink follows the grain.";
    for (field, text) in [
        (CoverField::Subtitle, "A Small Handbook for Printers"),
        (CoverField::Author, "Ann Field"),
        (CoverField::Isbn, "978-0-306-40615-7"),
        (CoverField::Sheet, "0.004504in"),
    ] {
        send(
            app,
            Message::Cover(CoverMessage::Set(field, text.to_owned())),
        );
    }
    let paste = text_editor::Edit::Paste(Arc::new(blurb.to_owned()));
    let write = CoverMessage::Blurb(text_editor::Action::Edit(paste));
    send(app, Message::Cover(write));
    app.draw_cover(248);
    render(app, "cover");
    send(app, Message::Cover(CoverMessage::Paper(4)));
    app.draw_cover(248);
    render(app, "cover-ingramspark");
    send(app, Message::Cover(CoverMessage::Paper(0)));
    app.draw_cover(248);
    send(app, Message::Cover(CoverMessage::Save));
    let cover = crate::file_panel::Message::Open(PathBuf::from("cover.typ"));
    send(app, Message::Files(cover));
    send(app, Message::SelectWorkspace(Workspace::Write));
    app.compile_now();
    app.draw_document_now();
    render(app, "cover-preview");
    send(app, Message::SelectWorkspace(Workspace::Publish));
}

fn render_price(app: &mut App) {
    let manifest = concat!(
        "[project]\nname = \"Field Notes\"\n\n",
        "[[export]]\nname = \"print\"\nformat = \"pdf\"\n",
    );
    let text = concat!(
        "#set page(width: 6in, height: 9in)\n",
        "#for number in range(1, 141) [= Sheet #number\n#lorem(90)\n#pagebreak()\n#lorem(120)\n#pagebreak(weak: true)]\n",
    );
    let book = folder(&[("presswork.toml", manifest), ("main.typ", text)]);
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::SelectWorkspace(Workspace::Publish));
    render(app, "price");
}

fn render_publish_server(app: &mut App) {
    let made: Timestamp = "2026-12-21T09:00:00Z".parse().unwrap();
    let project = Uuid::from_u128(2);
    let proof = |id: u128, title: &str, open: bool, comments: i64| presswork_api::Proof {
        id: Uuid::from_u128(id),
        project_id: project,
        title: title.to_owned(),
        created_by: Some(person_id("Ann")),
        created_by_name: "Ann".to_owned(),
        created_at: made,
        expires_at: "2027-01-20T09:00:00Z".parse().unwrap(),
        open,
        page_count: 48,
        comment_count: comments,
    };
    let notification = presswork_api::Notification {
        id: Uuid::from_u128(84),
        kind: presswork_api::NotificationKind::Replied,
        ticket_id: Uuid::from_u128(50),
        document_id: Uuid::from_u128(201),
        project_id: project,
        path: "main.typ".to_owned(),
        quote: String::new(),
        actor_id: Some(person_id("Dev Rao")),
        actor_name: "Dev Rao".to_owned(),
        excerpt: "Can this line start on the next page?".to_owned(),
        created_at: made,
        read: false,
        chat: None,
        task: None,
        proof: Some(presswork_api::ProofNotice {
            project_name: "Field Notes".to_owned(),
            proof: Uuid::from_u128(72),
            title: "Second proof".to_owned(),
            page: 3,
        }),
        annotation: None,
        permission: None,
    };
    let id = notification.id;
    for message in [
        Message::Inbox(InboxMessage::Loaded(Ok(vec![notification]))),
        Message::Inbox(InboxMessage::Open(id)),
        Message::Proofs(ProofsMessage::Loaded(Ok(vec![
            proof(72, "Second proof", true, 2),
            proof(71, "First proof", false, 5),
        ]))),
    ] {
        send(app, message);
    }
    render(app, "publish-server");
}

fn gradient(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let pixels: Vec<u8> = (0..height)
        .flat_map(|y| {
            (0..width).flat_map(move |x| {
                let across = u8::try_from(x * 100 / width).unwrap();
                let down = u8::try_from(y * 60 / height).unwrap();
                [110 + across, 150 + down, 120]
            })
        })
        .collect();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    bytes
}

fn render_spreads(app: &mut App) {
    let chapters: Vec<String> = (1..=4)
        .map(|number| {
            format!(
                "= Chapter {number}\n\n{}\n",
                "Good books start with good paper. ".repeat(40)
            )
        })
        .collect();
    let text = format!(
        "#set page(paper: \"a5\", numbering: \"1\")\n#set text(font: \"Libertinus Serif\")\n{}",
        chapters.join("#pagebreak()\n")
    );
    let book = folder(&[
        ("presswork.toml", "[project]\nname = \"Spreads\"\n"),
        ("main.typ", &text),
    ]);
    send(app, Message::SelectWorkspace(Workspace::Write));
    open_folder(app, book.path());
    app.compile_now();
    send(app, Message::Preview(PreviewAction::Spreads));
    render(app, "spreads");
    send(app, Message::Preview(PreviewAction::Spreads));
    send(app, Message::Preview(PreviewAction::Thumbnails));
    render(app, "thumbnails");
    send(app, Message::Preview(PreviewAction::Thumbnails));
    render_guides(app);
}

fn render_guides(app: &mut App) {
    let text = "#set page(paper: \"a5\", bleed: 3mm, background: place(top, \
                rect(width: 100%, height: 4cm, fill: rgb(\"#8C2F39\"))))\n\
                #set text(font: \"Libertinus Serif\", top-edge: 11pt, bottom-edge: 0pt)\n\
                #set par(leading: 2pt, spacing: 2pt)\n\
                #v(4cm)\n= A cover band in the bleed\n\nThe colored band goes over the trim \
                line into the bleed, so the printer can cut the page without a white edge. \
                The lines of this paragraph stand on the baseline grid of the project.";
    let book = folder(&[
        (
            "presswork.toml",
            "[project]\nname = \"Guides\"\n\n[typeset]\nbaseline-grid = \"13pt\"\n",
        ),
        ("main.typ", text),
    ]);
    open_folder(app, book.path());
    send(app, Message::Preview(PreviewAction::Guides));
    app.compile_now();
    render(app, "guides");
}

fn render_find(app: &mut App) {
    let letter = if cfg!(target_os = "macos") { "f" } else { "h" };
    let modifiers = if cfg!(target_os = "macos") {
        keyboard::Modifiers::COMMAND | keyboard::Modifiers::ALT
    } else {
        keyboard::Modifiers::COMMAND
    };
    send(
        app,
        Message::Key(keyboard::Event::KeyPressed {
            key: keyboard::Key::Character(letter.into()),
            modified_key: keyboard::Key::Character(letter.into()),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        }),
    );
    send(app, Message::Find(FindMessage::Query("paper".to_owned())));
    send(
        app,
        Message::Find(FindMessage::Replacement("stock".to_owned())),
    );
    render(app, "find-replace");
    send(app, Message::Find(FindMessage::Close));
    send(app, Message::Editor(EditorAction::SelectEvery));
    render(app, "many-cursors");
    send(app, Message::Editor(EditorAction::SingleCursor));
    send(app, Message::ProjectSearch(SearchMessage::Toggle));
    send(
        app,
        Message::ProjectSearch(SearchMessage::Query("paper".to_owned())),
    );
    render(app, "project-search");
    send(app, Message::ProjectSearch(SearchMessage::Toggle));
    let start = BOOK.find("== Weights\n").unwrap() + "== Weights\n".len();
    let end = BOOK.find(")\n\n== Ink").unwrap() + 2;
    let section = Position::new(start)..Position::new(end);
    send(app, Message::Editor(EditorAction::Fold(section.clone())));
    render(app, "folding");
    send(app, Message::Editor(EditorAction::Unfold(section)));
    render_page_lines(app);
    render_search_and_tabs(app);
}

/// A paste from a PDF viewer with the offer, and the joined lines.
fn render_page_lines(app: &mut App) {
    let end = BOOK.find("== Ink").unwrap();
    send(
        app,
        Message::Editor(EditorAction::Select(SelectionRange::cursor(Position::new(
            end,
        )))),
    );
    let lines = "A watermark is a picture in the sheet itself. The pa-\n\
        per maker puts a wire with the form of the picture on\n\
        the mold, and the sheet is thinner at this place. A\n\
        well-known mark is the crown.\n\
        Hold the sheet against the light to see the mark. Most\n\
        machine-made papers do not have one.\n\n";
    send(app, Message::Editor(EditorAction::Paste(lines.to_owned())));
    render(app, "join-lines");
    send(app, Message::Complete(CompletionEvent::Correct));
    render(app, "join-lines-joined");
    send(app, Message::Editor(EditorAction::Undo));
    send(app, Message::Editor(EditorAction::Undo));
}

fn render_search_and_tabs(app: &mut App) {
    send(app, Message::MenuItem(menu::Item::Search));
    send(
        app,
        Message::Search(crate::search_everywhere::Message::Query("pa".to_owned())),
    );
    render(app, "search-everywhere");
    send(
        app,
        Message::Search(crate::search_everywhere::Message::Close),
    );
    send(
        app,
        Message::Files(crate::file_panel::Message::Open(PathBuf::from(
            "presswork.toml",
        ))),
    );
    render(app, "editor-tabs");
    send(
        app,
        Message::Tabs(crate::editor_tabs::Message::Select(PathBuf::from(
            "main.typ",
        ))),
    );
}

fn render_library(app: &mut App) {
    send(app, Message::SelectWorkspace(Workspace::Research));
    render(app, "library-waiting");
    let edition = |id: u128, year, publisher: &str, pages: u32, state, standard| Edition {
        id: Uuid::from_u128(id),
        year: Some(year),
        publisher: publisher.to_owned(),
        language: String::new(),
        translators: Vec::new(),
        standard,
        corrections: Vec::new(),
        file: Some(LibraryFile {
            size: u64::from(pages) * 40_000,
            pages,
            pages_with_text: if state == FileState::Ready { pages } else { 0 },
            state,
            problem: None,
        }),
    };
    let work = |id: u128, key: &str, title: &str, creator: &str, editions| Work {
        id: Uuid::from_u128(id),
        organization_id: Uuid::from_u128(1),
        key: key.to_owned(),
        title: title.to_owned(),
        creators: vec![creator.to_owned()],
        entry: String::new(),
        editions,
    };
    let mut reprint = edition(22, 1958, "Dover", 230, FileState::Ready, false);
    reprint.language = "en".to_owned();
    let mut translation = edition(23, 1962, "Hauswedell", 248, FileState::Reading, false);
    translation.language = "de".to_owned();
    translation.translators = vec!["Bauer, Konrad".to_owned()];
    let mut original = edition(21, 1683, "Moxon", 212, FileState::Recognizing, true);
    if let Some(file) = &mut original.file {
        file.pages_with_text = 12;
    }
    let works = vec![
        work(
            12,
            "atlas-of-presses",
            "Atlas of Presses",
            "Moxon, Joseph",
            vec![original, reprint, translation],
        ),
        work(
            11,
            "field-notes",
            "Field Notes: A Small Handbook for Printers",
            "Gutenberg, Johannes",
            vec![edition(20, 1455, "Field Press", 2, FileState::Ready, true)],
        ),
    ];
    send(app, Message::Library(LibraryMessage::Loaded(Ok(works))));
    render(app, "server-library");
    render_library_panels(app);
    render_library_search(app);
    render_quotations(app);
    render_page_map(app);
    render_new_work(app);
    render_reader(app);
    render_lift(app, Uuid::from_u128(20));
    render_import(app);
}

fn render_library_panels(app: &mut App) {
    let atlas = Uuid::from_u128(12);
    send(
        app,
        Message::Library(LibraryMessage::Menu(LibraryMenu::Add)),
    );
    render(app, "server-library-menu");
    send(app, Message::Library(LibraryMessage::CloseMenu));
    render_window(app, "server-library-narrow", None, NARROW);
    send(app, Message::Library(LibraryMessage::Select(atlas)));
    render_window(app, "server-library-narrow-details", None, NARROW);
    send(app, Message::Library(LibraryMessage::Back));
}

fn render_library_search(app: &mut App) {
    send(
        app,
        Message::Library(LibraryMessage::Show(LibraryPart::Pages)),
    );
    send(
        app,
        Message::Library(LibraryMessage::Query("fine grain".to_owned())),
    );
    let hit = |work: u128, edition: u128, title: &str, page, snippet: &str, standard| SearchHit {
        work_id: Uuid::from_u128(work),
        edition_id: Uuid::from_u128(edition),
        key: String::new(),
        title: title.to_owned(),
        page,
        label: (page + 10).to_string(),
        snippet: snippet.to_owned(),
        standard,
    };
    let hits = vec![
        hit(
            11,
            20,
            "Field Notes: A Small Handbook for Printers",
            1,
            "The fine grain of the paper gives the page its color.",
            true,
        ),
        hit(
            12,
            22,
            "Atlas of Presses",
            87,
            "A paper with a fine grain takes the ink of the press evenly.",
            false,
        ),
    ];
    send(app, Message::Library(LibraryMessage::Found(Ok(hits))));
    render(app, "server-library-search");
    send(
        app,
        Message::Library(LibraryMessage::Show(LibraryPart::Works)),
    );
}

fn render_quotations(app: &mut App) {
    send(
        app,
        Message::Library(LibraryMessage::Show(LibraryPart::Quotations)),
    );
    let quotation = |text: &str, citation: &str| QuotedText {
        key: "field-notes".to_owned(),
        citation: Some(citation.to_owned()),
        text: text.to_owned(),
        source: SourceRange::Main(0..1),
        citation_text: format!("@field-notes[{citation}]"),
        citation_source: SourceRange::Main(0..1),
    };
    let check = |state, page: Option<u32>, text: Option<&str>| QuotationCheck {
        state,
        edition_id: Some(Uuid::from_u128(20)),
        page,
        label: page.map(|page| page.to_string()),
        text: text.map(str::to_owned),
    };
    let run = app.ask_quotations(vec![
        quotation(
            "Good books start with good paper. The fine grain of the paper gives each page its \
             color, and the ink always follows the grain.",
            "p. 1",
        ),
        quotation("Black ink is not one color.", "p. 1"),
        quotation("A damp sheet takes less ink.", "p. 1"),
        quotation("The wise printer never sleeps.", "p. 2"),
    ]);
    let checks = vec![
        check(
            QuotationState::OtherWords,
            Some(1),
            Some(
                "Good books start with good paper. The fine grain of the paper gives the page its \
                 color, and the ink follows the grain",
            ),
        ),
        check(QuotationState::OtherPage, Some(2), None),
        check(QuotationState::Correct, Some(1), None),
        check(QuotationState::NotFound, None, None),
    ];
    for message in [
        QuotationMessage::Checked(run, Ok(checks)),
        QuotationMessage::Select(0),
    ] {
        send(app, Message::Library(LibraryMessage::Quotations(message)));
    }
    render(app, "server-library-quotations");
    send(
        app,
        Message::Library(LibraryMessage::Quotations(QuotationMessage::Select(1))),
    );
    render_window(app, "server-library-quotations-narrow", None, NARROW);
    send(
        app,
        Message::Library(LibraryMessage::Show(LibraryPart::Works)),
    );
}

const HANDBOOK: &str = r#"
#set page(width: 140mm, height: 210mm, margin: 18mm, numbering: "1")
#set par(justify: true)
#set text(size: 10pt)
= On paper
Good books start with good paper. The fine grain of the paper gives the page its color, and the ink follows the grain. Hold each sheet to the light before the first proof, and put the sheets with marks aside.

A damp sheet takes less ink. Keep the paper in the press room for one day, so that it has the same moisture as the room. Then print ten sheets and compare them.

== The direction of the grain
Fold a sheet two times, one time in each direction. The fold with the grain is clean. The fold against the grain breaks the fibers. In a bound book, the grain must go from the head to the foot, or the pages do not open flat.
#pagebreak()
= On ink
Black ink is not one color. Mix a small quantity, print it, and let it dry for a night before you decide. The fine grain of a hard paper shows each fault of the ink.
"#;

fn printed(book: &str) -> presswork_ocr::PdfReader {
    let output = crate::compiler::Compiler::new().run_now(book).unwrap();
    let settings = presswork_typst::ExportSettings {
        print_profile: None,
        format: presswork_typst::Format::Pdf,
        standards: Vec::new(),
        pixel_per_pt: 1.0,
        date: None,
        pages: None,
    };
    let mut files = output.analysis.unwrap().export(&settings).unwrap();
    presswork_ocr::PdfReader::open(files.remove(0)).unwrap()
}

fn render_reader(app: &mut App) {
    let edition = Uuid::from_u128(20);
    let reader = printed(HANDBOOK);
    let pages = [page_text(&reader, 0), page_text(&reader, 1)];
    send(app, Message::Library(LibraryMessage::Read(edition, None)));
    for message in [
        ReaderMessage::Opened(Ok(reader)),
        ReaderMessage::Query("fine grain".to_owned()),
        ReaderMessage::Find,
        ReaderMessage::Gesture(0, Gesture::Press(Point::new(60.0, 90.0))),
        ReaderMessage::Gesture(0, Gesture::Drag(Point::new(330.0, 100.0))),
    ] {
        read(app, edition, message);
    }
    render(app, "server-library-reader");
    render_window(app, "server-library-reader-narrow", None, NARROW);
    render_reader_notes(app, edition, &pages);
    send(
        app,
        Message::Library(LibraryMessage::Reader(edition, ReaderMessage::Close)),
    );
    render_scan_text(app, edition);
}

const WEIGHTS: &str = r#"
#set page(width: 380pt, height: 520pt, margin: 40pt)
#set text(font: "Libertinus Serif", size: 10pt)
#set par(justify: true)
The weight of a sheet decides how a book opens, and how much it costs to send. A heavy sheet
hides the print on its back, but the spine of a thick book breaks sooner.
#v(6pt)
#align(center)[*Table 4.* Papers for the text and the cover]
#table(
  columns: (1fr, auto, auto, auto),
  align: (left, right, right, right),
  stroke: none,
  table.hline(),
  table.header(
    table.cell(rowspan: 2, align: bottom)[Paper], table.cell(colspan: 2, align: center)[Weight], [Sheets],
    [g/m#super[2]], [lb], [per cm],
  ),
  table.hline(stroke: 0.5pt),
  [Bible paper], [40], [27], [213],
  [Book, uncoated], [80], [54], [104],
  [Book, coated], [115], [78], [118],
  [Laid, handmade], [120], [81], [57],
  [Cover, matte#super[a]], [270], [100], [31],
  [Cover, linen], [300], [111], [26],
  table.hline(),
)
#text(size: 8.5pt)[#super[a] With a film on the outer side.]
#v(6pt)
Examine each sheet in the light of the window before the first proof.
"#;

fn render_lift(app: &mut App, edition: Uuid) {
    let reader = printed(WEIGHTS);
    send(app, Message::Library(LibraryMessage::Read(edition, None)));
    read(app, edition, ReaderMessage::Opened(Ok(reader)));
    let lift = LibraryMessage::Reader(edition, ReaderMessage::Lift);
    send(app, Message::Library(lift));
    let access = LiftMessage::Access(Ok(ClaudeAccess::Ready));
    send(app, Message::Lift(access));
    for gesture in [
        Gesture::Press(Point::new(34.0, 88.0)),
        Gesture::Drag(Point::new(346.0, 264.0)),
    ] {
        read(app, edition, ReaderMessage::Gesture(0, gesture));
    }
    render(app, "lift-frame");
    read(app, edition, ReaderMessage::Gesture(0, Gesture::Release));
    render(app, "lift-before");
    app.lift_now(sample_table());
    render(app, "lift-result");
    render_window(app, "lift-result-narrow", None, NARROW);
    send(app, Message::Lift(LiftMessage::Cancel));
    let reader = LibraryMessage::Reader(edition, ReaderMessage::Close);
    send(app, Message::Library(reader));
}

/// An answer with one wrong number and one cell that was not readable.
fn sample_table() -> presswork_api::LiftedTable {
    let row = |cells: [&str; 4]| cells.map(str::to_owned).to_vec();
    let merged = |row, column, down, across| presswork_api::MergedCell {
        row,
        column,
        down,
        across,
    };
    presswork_api::LiftedTable {
        id: Uuid::from_u128(90),
        state: presswork_api::LiftState::Done,
        reader: presswork_api::TableReader::Quick,
        cost: Some(1_150_000),
        table: Some(presswork_api::TableContent {
            caption: "Papers for the text and the cover".to_owned(),
            columns: vec![
                presswork_api::ColumnSide::Left,
                presswork_api::ColumnSide::Right,
                presswork_api::ColumnSide::Right,
                presswork_api::ColumnSide::Right,
            ],
            header_rows: 2,
            rows: vec![
                row(["Paper", "Weight", "", "Sheets"]),
                row(["", "g/m<sup>2</sup>", "lb", "per cm"]),
                row(["Bible paper", "40", "27", "213"]),
                row(["Book, uncoated", "80", "54", "104"]),
                row(["Book, coated", "115", "78", "113"]),
                row(["Laid, handmade", "120", "81", "57"]),
                row(["Cover, matte<sup>a</sup>", "270", "100", "31"]),
                row(["Cover, linen", "300", "[?]", "26"]),
            ],
            merged: vec![merged(0, 0, 2, 1), merged(0, 1, 1, 2)],
            lines: vec![0, 2, 8],
            notes: vec!["<sup>a</sup> With a film on the outer side.".to_owned()],
        }),
        second: Some(presswork_api::SecondReader {
            name: "Opus".to_owned(),
            cost: 40_800_000,
        }),
    }
}

/// Sends a message to the reader, and waits for the pictures of its pages.
fn read(app: &mut App, edition: Uuid, message: ReaderMessage) {
    let mut waiting = vec![Message::Library(LibraryMessage::Reader(edition, message))];
    while let Some(message) = waiting.pop() {
        waiting.extend(crate::testing::run_task(app.update(message)));
    }
}

fn page_text(reader: &presswork_ocr::PdfReader, page: usize) -> presswork_ocr::PageText {
    let (sender, receiver) = std::sync::mpsc::channel();
    reader.text(page, move |text| {
        let _ = sender.send(text);
    });
    receiver.recv().unwrap()
}

const CANDLES: &str = r#"
#set page(width: 380pt, height: 560pt, margin: (x: 44pt, y: 48pt))
#set text(font: "Libertinus Serif", size: 11.5pt)
#set par(justify: true, first-line-indent: 1.2em, leading: 0.72em, spacing: 0.72em)
#align(center)[CHAPTER II.]
#v(2pt)
#align(center)[#smallcaps[Of the Wick, and of the Flame]]
#v(8pt)
The wick of a good candle is of cotton, and it has a loose twist. The melted wax goes up between the threads, as water goes up in a sponge, and the heat of the flame makes it a gas. A wick that is too thin drowns in its own wax; a wick that is too thick smokes, and the candle lasts only half the night.

For a candle with a width of one inch, take a wick of 12 threads. Put it in the warm wax for one minute, then pull it straight, and let it dry on a rod. The makers of Dijon did this in the year 1804, before the first machines, and their candles burned for eight hours without a knife or a pair of snuffers.

Look at the flame in a room without wind. The dark part near the wick is the gas that does not burn. Above it is the bright part, which lights the page that you read. A cold spoon in the bright part becomes black in a moment, because the small grains of carbon stay on the metal. They give the flame its light; without them it is blue, as the flame of spirit is.

The same grains are the black smoke of a lamp with a wick that is too long.
#pagebreak()
Cut the wick before each use, and keep it as short as the width of a straw. The flame then stands still, and the edge of the cup stays dry.
"#;

/// What the text recognition read on the page.
const MISREAD: [(&str, &str); 6] = [
    ("melted", "rnelted"),
    ("smokes,", "srnokes,"),
    ("12", "l2"),
    ("1804,", "18O4,"),
    ("becomes", "becornes"),
    ("grains", "gra1ns"),
];

/// A PDF file with a picture of each page on gray paper, and the recognized words above it. Of
/// each pair, the first word is on the page and the second one is the result of the recognition.
pub(crate) fn scan_of(book: &str, misread: &[(&str, &str)]) -> Vec<u8> {
    let reader = printed(book);
    let sizes = reader.sizes().to_vec();
    let pages = sizes
        .into_iter()
        .enumerate()
        .map(|(page, (width, height))| {
            let (sender, receiver) = std::sync::mpsc::channel();
            reader.image(page, 3.0, move |image| {
                let _ = sender.send(image);
            });
            let image = receiver.recv().unwrap();
            let pixels = image.rgba.chunks(4).enumerate().map(|(place, pixel)| {
                let dirt = u8::try_from(place * 7919 % 61 % 9).unwrap();
                pixel[1].saturating_sub(12 + dirt).max(38 + dirt)
            });
            let whole = presswork_ocr::Area {
                x: 0.0,
                y: 0.0,
                width,
                height,
            };
            let text = page_text(&reader, page);
            let lines = text.lines_in(whole);
            let words: Vec<(&str, [f32; 4])> = lines
                .iter()
                .flatten()
                .map(|word| {
                    let read = misread.iter().find(|(right, _)| *right == word.text);
                    let area = word.area;
                    let place = [
                        area.x,
                        height - area.y - 0.8 * area.height,
                        area.width,
                        11.5,
                    ];
                    (read.map_or(word.text.as_str(), |(_, wrong)| wrong), place)
                })
                .collect();
            presswork_ocr::testing::TestPage::Scan {
                width: f64::from(width),
                height: f64::from(height),
                columns: image.width,
                rows: image.height,
                pixels: pixels.collect(),
                words: presswork_ocr::testing::recognized(&words),
            }
        });
    let pages: Vec<_> = pages.collect();
    presswork_ocr::testing::pdf_of(&pages, "")
}

fn render_scan_text(app: &mut App, edition: Uuid) {
    let words: HashSet<&str> = CANDLES
        .split(|letter: char| !letter.is_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    let list = words.iter().fold(words.len().to_string(), |list, word| {
        format!("{list}\n{word}")
    });
    let mut dictionaries = Dictionaries::default();
    let dictionary = Dictionary::new(b"SET UTF-8\n", list.as_bytes()).unwrap();
    dictionaries.insert("en", dictionary);
    let loaded = ProofreadingMessage::Loaded(Arc::new(dictionaries));
    send(app, Message::Proofreading(loaded));
    send(app, Message::Library(LibraryMessage::Read(edition, None)));
    let scan = |app: &mut App, message: ScanMessage| {
        read(app, edition, ReaderMessage::Scan(message));
    };
    let scanned = presswork_ocr::PdfReader::open(scan_of(CANDLES, &MISREAD)).unwrap();
    read(app, edition, ReaderMessage::Opened(Ok(scanned)));
    scan(app, ScanMessage::Toggle);
    render(app, "server-library-scan");
    render_window(app, "server-library-scan-narrow", None, NARROW);
    scan(app, ScanMessage::Next);
    scan(app, ScanMessage::Next);
    read(app, edition, ReaderMessage::Show(Spot::Beside));
    render(app, "scan-beside");
    read(app, edition, ReaderMessage::Show(Spot::Research));
    let close = LibraryMessage::Reader(edition, ReaderMessage::Close);
    send(app, Message::Library(close));
}

fn render_reader_notes(app: &mut App, edition: Uuid, pages: &[presswork_ocr::PageText]) {
    let note = |id: u128, page: u32, quote: &str, note: &str, author: &str| {
        let own = author == "Ann";
        let text = &pages[page as usize - 1];
        let (from, to) = text.find(quote)[0];
        let areas = text.areas(from, to).into_iter().map(|area| PageArea {
            x: area.x,
            y: area.y,
            width: area.width,
            height: area.height,
        });
        Annotation {
            id: Uuid::from_u128(id),
            edition_id: edition,
            page,
            areas: areas.collect(),
            quote: quote.to_owned(),
            note: note.to_owned(),
            shared: !own,
            own,
            author_id: Some(person_id(author)),
            author_name: author.to_owned(),
            created_at: "2026-12-18T14:05:00Z".parse().unwrap(),
            replies: Vec::new(),
        }
    };
    let reply = |id: u128, words: &str, author: &str| AnnotationReply {
        author_id: Some(person_id(author)),
        id: Uuid::from_u128(id),
        author_name: author.to_owned(),
        text: words.to_owned(),
        own: author == "Ann",
        created_at: "2026-12-17T09:40:00Z".parse().unwrap(),
    };
    let mut notes = vec![
        note(
            1,
            1,
            "Good books start with good paper. The fine grain of the paper gives the page its color",
            "Use this in the first chapter.",
            "Ann",
        ),
        note(
            2,
            1,
            "Fold a sheet two times, one time in each direction.",
            "Dev, can you check the older edition?",
            "Cleo",
        ),
        note(3, 2, "Black ink is not one color.", "", "Cleo"),
    ];
    notes[1].replies = vec![
        reply(
            11,
            "The older edition has the same sentence, on page 41.",
            "Dev",
        ),
        reply(12, "Then I cite that one.", "Ann"),
    ];
    for message in [
        NotesMessage::Loaded(Ok(notes)),
        NotesMessage::Toggle,
        NotesMessage::Select(Uuid::from_u128(1)),
    ] {
        read(app, edition, ReaderMessage::Notes(message));
    }
    render(app, "server-library-notes");
    let select = NotesMessage::Select(Uuid::from_u128(2));
    read(app, edition, ReaderMessage::Notes(select));
    render(app, "server-library-replies");
    read(app, edition, ReaderMessage::Show(Spot::Window));
    let window = *app.windows().last().unwrap();
    render_window(app, "source-window", Some(window), (900.0, 960.0));
    read(app, edition, ReaderMessage::Show(Spot::Beside));
    render(app, "source-beside");
    send(app, Message::SelectWorkspace(Workspace::Research));
}

fn render_import(app: &mut App) {
    send(app, Message::Library(LibraryMessage::Cancel));
    send(app, Message::Library(LibraryMessage::OpenLookup));
    render(app, "server-library-lookup");
    send(app, Message::Library(LibraryMessage::Cancel));
    let article = Work {
        id: Uuid::from_u128(13),
        organization_id: Uuid::from_u128(1),
        key: "knuth-1984".to_owned(),
        title: "Literate Programming".to_owned(),
        creators: vec!["Knuth, Donald E.".to_owned()],
        entry: String::new(),
        editions: vec![Edition {
            id: Uuid::from_u128(24),
            year: Some(1984),
            publisher: String::new(),
            language: String::new(),
            translators: Vec::new(),
            standard: true,
            corrections: Vec::new(),
            file: None,
        }],
    };
    let outcome = Imported {
        added: vec![article],
        skipped: 2,
        unread: vec!["moxon1683".to_owned()],
        problem: None,
    };
    send(app, Message::Library(LibraryMessage::Imported(outcome)));
    render(app, "server-library-import");
}

fn render_new_work(app: &mut App) {
    send(
        app,
        Message::Library(LibraryMessage::Picked(
            Target::Work,
            Some(PickedFile::new("mechanick-exercises.pdf", vec![0; 10])),
        )),
    );
    send(
        app,
        Message::Library(LibraryMessage::Creators("Moxon, Joseph".to_owned())),
    );
    send(
        app,
        Message::Library(LibraryMessage::Year("1683".to_owned())),
    );
    render(app, "server-library-add");
}

fn render_page_map(app: &mut App) {
    send(
        app,
        Message::Library(LibraryMessage::EditPageMap(Uuid::from_u128(21))),
    );
    for message in [
        LibraryMessage::CorrectionPage("1".to_owned()),
        LibraryMessage::CorrectionStyle(LabelStyle::LowerRoman),
        LibraryMessage::AddCorrection,
        LibraryMessage::CorrectionPage("9".to_owned()),
        LibraryMessage::CorrectionStyle(LabelStyle::Arabic),
        LibraryMessage::AddCorrection,
        LibraryMessage::CorrectionPage("15".to_owned()),
    ] {
        send(app, Message::Library(message));
    }
    render(app, "server-library-pages");
    send(app, Message::Library(LibraryMessage::Cancel));
}

fn render_sign_in(app: &mut App) {
    send(app, Message::MenuItem(menu::Item::Connect));
    for message in [
        ServerMessage::Mode(crate::server_dialog::Mode::Invite),
        ServerMessage::Address("https://press.example.com".to_owned()),
        ServerMessage::Token("pwi_3kq8v2m7x4c9t6b1n5w0".to_owned()),
        ServerMessage::Name("Cleo Marsh".to_owned()),
        ServerMessage::Password("correct horse battery".to_owned()),
    ] {
        send(app, Message::Server(message));
    }
    render(app, "server-invite");
    send(
        app,
        Message::Server(ServerMessage::Mode(crate::server_dialog::Mode::SignIn)),
    );
    for message in [
        ServerMessage::Address("https://press.example.com".to_owned()),
        ServerMessage::Email("ann@example.com".to_owned()),
        ServerMessage::Password("correct horse battery".to_owned()),
    ] {
        send(app, Message::Server(message));
    }
    render(app, "server-sign-in");
}

fn render_archive(app: &mut App) {
    let press = server_dialog::Organization {
        id: Uuid::from_u128(1),
        name: "Field Press".to_owned(),
    };
    let removal = |state, at: &str, person: &str, until: Option<&str>| Removal {
        state,
        at: at.parse().unwrap(),
        by_name: Some(person.to_owned()),
        until: until.map(|until| until.parse().unwrap()),
    };
    let project = |number, name: &str, removal| RemovedProject {
        id: Uuid::from_u128(number),
        name: name.to_owned(),
        removal,
        is_draft: false,
    };
    let (archived, deleted) = (ItemState::Archived, ItemState::Deleted);
    let (at, until) = ("2026-11-09T12:00:00Z", "2027-11-09T12:00:00Z");
    let items = RemovedItems {
        projects: vec![
            project(
                21,
                "Press History",
                removal(archived, "2026-12-04T12:00:00Z", "Ann", None),
            ),
            project(
                22,
                "Autumn List",
                removal(archived, "2026-10-02T12:00:00Z", "Bob", None),
            ),
            project(
                23,
                "Trial of the Template",
                removal(deleted, at, "Ann", Some(until)),
            ),
        ],
        packages: vec![RemovedPackage {
            name: "letterhead".to_owned(),
            versions: vec!["1.1.0".to_owned(), "1.0.0".to_owned()],
            removal: removal(archived, "2026-11-20T12:00:00Z", "Ann", None),
        }],
        pages: vec![presswork_api::RemovedWikiPage {
            id: Uuid::from_u128(714),
            title: "Prices of 2025".to_owned(),
            removal: removal(deleted, at, "Bob", Some(until)),
        }],
    };
    let archive = Message::Archive;
    send(app, archive(ArchiveMessage::Open(press.clone())));
    render(app, "archive-loads");
    send(app, archive(ArchiveMessage::Loaded(press.id, Ok(items))));
    render(app, "archive");
    send(app, Message::Escape);
    let question = Question::Project {
        organization: press,
        id: Uuid::from_u128(3),
        name: "Atlas of Presses".to_owned(),
    };
    send(app, archive(ArchiveMessage::Ask(question)));
    render(app, "archive-delete");
    send(app, Message::Escape);
}

fn render_server(app: &mut App) {
    render_sign_in(app);
    let connection = Connection {
        api: Api::new("https://press.example.com").unwrap(),
        token: "pws_ann".to_owned(),
        user_name: "Ann".to_owned(),
    };
    send(
        app,
        Message::Server(ServerMessage::SignedIn(Ok(connection))),
    );
    let shelf = |project: u128, name: &str, paths: &[&str]| Shelf {
        organization: "Field Press".to_owned(),
        project: Project {
            id: Uuid::from_u128(project),
            organization_id: Uuid::from_u128(1),
            name: name.to_owned(),
            draft: None,
        },
        documents: paths
            .iter()
            .enumerate()
            .map(|(index, path)| Document {
                id: Uuid::from_u128(project * 100 + index as u128),
                project_id: Uuid::from_u128(project),
                path: (*path).to_owned(),
            })
            .collect(),
    };
    let shelves = vec![
        shelf(2, "Field Notes", &["chapters/paper.typ", "main.typ"]),
        shelf(3, "Atlas of Presses", &["main.typ"]),
        shelf(4, "Ink and Paper", &["main.typ"]),
        shelf(5, "Spring List", &["main.typ"]),
    ];
    let listed = Listed {
        memberships: vec![presswork_api::Membership {
            organization_id: Uuid::from_u128(1),
            name: "Field Press".to_owned(),
            role: presswork_api::Role::Administrator,
            role_name: None,
            permissions: None,
        }],
        shelves,
        me: Some(presswork_api::Me {
            id: Uuid::from_u128(10),
            name: "Ann".to_owned(),
            email: "ann@fieldpress.example".to_owned(),
            server_admin: true,
            summary_email: Some(presswork_api::SummaryEmail::Daily),
            two_factor: false,
        }),
    };
    send(app, Message::Server(ServerMessage::Loaded(Ok(listed))));
    send(app, Message::SelectWorkspace(Workspace::Home));
    render(app, "server-home-loads");
    fill_server_home(app);
    render(app, "server-home");
    render_window(app, "server-home-narrow", None, NARROW);
    send(app, Message::Home(crate::home_view::Action::ShowNews));
    render(app, "home-news");
    send(app, Message::Escape);
    render_archive(app);
    send(app, Message::MenuItem(menu::Item::NewProject));
    render(app, "server-new-project");
    send(app, Message::Escape);

    send(
        app,
        Message::Server(ServerMessage::OpenProject(Uuid::from_u128(2))),
    );
    send(app, Message::Unsaved(unsaved::Answer::Discard));
    let (sender, _receiver) = futures::channel::mpsc::unbounded();
    send(app, Message::Live(LiveEvent::Ready(sender)));
    send(app, Message::Live(LiveEvent::Connected(1)));
    let mut server = TextDocument::new();
    server
        .apply(
            &ChangeSet::new(0, [Edit::insert(Position::new(0), BOOK)]).unwrap(),
            None,
        )
        .unwrap();
    send(
        app,
        Message::Live(LiveEvent::Received(LiveMessage::Subscribed {
            document: Uuid::from_u128(201),
            version: server.version(),
            data: server
                .updates_since(&TextDocument::new().version())
                .unwrap(),
        })),
    );
    app.compile_now();
    render(app, "server-live");
}

/// The draft of a package on the server, and then a book that shows it.
fn render_draft(app: &mut App) {
    let (press, draft) = (Uuid::from_u128(1), Uuid::from_u128(6));
    let texts = [
        (
            "typst.toml",
            "[package]\nname = \"field-notes\"\nversion = \"2.1.1\"\nentrypoint = \"lib.typ\"\n",
        ),
        (
            "lib.typ",
            "#let book(title: none, body) = {\n  set page(width: 6in, height: 9in)\n  align(center, text(24pt, title))\n  body\n}\n",
        ),
        (
            "example.typ",
            "#import \"@local/field-notes:2.1.1\": book\n\n#show: book.with(title: \"Moths of the Coast\")\n\n#lorem(120)\n",
        ),
        (
            "presswork.toml",
            "[project]\nname = \"field-notes\"\nmain = \"example.typ\"\n",
        ),
    ];
    let shelf = |id: Uuid, name: &str, paths: &[&str], draft: Option<PackageDraft>| Shelf {
        organization: "Field Press".to_owned(),
        project: Project {
            id,
            organization_id: press,
            name: name.to_owned(),
            draft,
        },
        documents: (600..)
            .zip(paths)
            .map(|(document, path)| Document {
                id: Uuid::from_u128(document),
                project_id: id,
                path: (*path).to_owned(),
            })
            .collect(),
    };
    let of_package = PackageDraft {
        package: "field-notes".to_owned(),
        base: "2.1.0".to_owned(),
    };
    let listed = Listed {
        memberships: vec![presswork_api::Membership {
            organization_id: press,
            name: "Field Press".to_owned(),
            role: presswork_api::Role::Administrator,
            role_name: None,
            permissions: None,
        }],
        shelves: vec![
            shelf(
                draft,
                "field-notes",
                &texts.map(|(path, _)| path),
                Some(of_package),
            ),
            shelf(Uuid::from_u128(2), "Field Notes", &["main.typ"], None),
            shelf(Uuid::from_u128(3), "Atlas of Presses", &["main.typ"], None),
            shelf(Uuid::from_u128(4), "Ink and Paper", &["main.typ"], None),
        ],
        me: None,
    };
    send(app, Message::Server(ServerMessage::Loaded(Ok(listed))));
    let packages = PackagesMessage::TeamLoaded(press, Ok(field_packages(press)));
    send(app, Message::Packages(packages));
    send(app, Message::Server(ServerMessage::OpenProject(draft)));
    send(app, Message::Unsaved(unsaved::Answer::Discard));
    let (sender, _receiver) = futures::channel::mpsc::unbounded();
    send(app, Message::Live(LiveEvent::Ready(sender)));
    send(app, Message::Live(LiveEvent::Connected(1)));
    for (document, (_, text)) in (600..).zip(texts) {
        let mut server = TextDocument::new();
        let insert = Edit::insert(Position::new(0), text);
        server
            .apply(&ChangeSet::new(0, [insert]).unwrap(), None)
            .unwrap();
        let received = LiveMessage::Subscribed {
            document: Uuid::from_u128(document),
            version: server.version(),
            data: server
                .updates_since(&TextDocument::new().version())
                .unwrap(),
        };
        send(app, Message::Live(LiveEvent::Received(received)));
    }
    app.compile_now();
    send(app, Message::SelectWorkspace(Workspace::Publish));
    render(app, "draft");
    send(app, Message::Draft(DraftMessage::ChooseBook));
    render(app, "draft-books");
    send(app, Message::Escape);
    render_tried_draft(app);
}

fn render_tried_draft(app: &mut App) {
    let package = folder(&[
        (
            "typst.toml",
            "[package]\nname = \"field-notes\"\nversion = \"2.1.1\"\nentrypoint = \"lib.typ\"\n",
        ),
        (
            "lib.typ",
            "#let book(title: none, body) = {\n  set page(width: 6in, height: 9in)\n  align(center, text(24pt, title))\n  body\n}\n",
        ),
    ]);
    let book = folder(&[
        (
            "presswork.toml",
            "[project]\nname = \"Moths of the Coast\"\n",
        ),
        (
            "main.typ",
            "#import \"@local/field-notes:2.1.0\": book\n\n#show: book.with(title: \"Moths of the Coast\")\n\n#lorem(260)\n",
        ),
    ]);
    open_folder(app, book.path());
    let tried = presswork_typst::TriedPackage {
        name: "field-notes".to_owned(),
        folder: package.path().to_path_buf(),
    };
    let _ = app.try_package(Shown::Folder(book.path().to_path_buf()), tried);
    app.compile_now();
    app.draw_document_now();
    send(app, Message::SelectWorkspace(Workspace::Write));
    render(app, "draft-in-book");
    send(app, Message::DismissNotice);
}

fn sample_events() -> Vec<presswork_api::AuditEvent> {
    [
        (
            34,
            presswork_api::AuditAction::MemberRemoved,
            Some("Ann"),
            "Gus",
            "gus@fieldpress.example",
        ),
        (
            33,
            presswork_api::AuditAction::RoleChanged,
            Some("Ann"),
            "Cleo",
            "member",
        ),
        (
            32,
            presswork_api::AuditAction::InviteAccepted,
            Some("Dev"),
            "Dev",
            "member",
        ),
        (
            31,
            presswork_api::AuditAction::InviteMade,
            Some("Ann"),
            "dev@fieldpress.example",
            "member",
        ),
        (
            30,
            presswork_api::AuditAction::InviteMade,
            None,
            "ann@fieldpress.example",
            "administrator",
        ),
    ]
    .into_iter()
    .map(
        |(id, action, actor, subject, detail)| presswork_api::AuditEvent {
            id: Uuid::from_u128(id),
            action,
            actor_id: actor.map(person_id),
            actor_name: actor.map(str::to_owned),
            subject: subject.to_owned(),
            detail: detail.to_owned(),
            created_at: Timestamp::from_second(1_795_340_000 + i64::try_from(id).unwrap() * 3_600)
                .unwrap(),
        },
    )
    .collect()
}

fn sample_server() -> crate::server_panel::ServerData {
    let user = |name: &str, organizations: i64, server_admin: bool, seen: Option<i64>| {
        presswork_api::ServerUser {
            id: person_id(name),
            name: name.to_owned(),
            email: format!("{}@fieldpress.example", name.to_lowercase()),
            created_at: Timestamp::UNIX_EPOCH,
            organizations,
            server_admin,
            last_seen: seen.map(|second| Timestamp::from_second(second).unwrap()),
        }
    };
    crate::server_panel::ServerData {
        overview: Box::new(presswork_api::ServerOverview {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            database_version: 21,
            started_at: Timestamp::from_second(1_795_300_000).unwrap(),
            organizations: 2,
            users: 4,
            server_admins: 1,
            active_sessions: 6,
            library_files: 14,
            library_bytes: 498_000_000,
            jobs: presswork_api::JobCounts {
                queued: 1,
                running: 1,
                failed: 0,
            },
            backups: Some(presswork_api::BackupState {
                folder: "/var/lib/presswork/backups".to_owned(),
                time: "03:00".to_owned(),
                keep: 7,
                files: 7,
                last: Some(presswork_api::BackupFile {
                    name: "presswork-2026-11-30T030000Z.tar.gz".to_owned(),
                    bytes: 512_000_000,
                    modified_at: Timestamp::from_second(1_795_316_400).unwrap(),
                }),
                offsite: Some(presswork_api::OffsiteState {
                    bucket: "presswork-backups".to_owned(),
                    last: Some(presswork_api::BackupFile {
                        name: "presswork-2026-11-30T030000Z.tar.gz".to_owned(),
                        bytes: 512_000_000,
                        modified_at: Timestamp::from_second(1_795_316_520).unwrap(),
                    }),
                    error: None,
                }),
            }),
        }),
        organizations: Vec::new(),
        users: vec![
            user("Ann", 1, true, Some(1_795_340_000)),
            user("Cleo", 1, false, Some(1_795_330_000)),
            user("Dev", 2, false, None),
            user("Gus", 0, false, Some(1_794_900_000)),
        ],
        jobs: Vec::new(),
    }
}

fn render_members(app: &mut App) {
    let member =
        |name: &str, role: presswork_api::Role, days: i64| presswork_api::OrganizationMember {
            id: person_id(name),
            name: name.to_owned(),
            email: format!("{}@fieldpress.example", name.to_lowercase()),
            role,
            joined_at: Timestamp::UNIX_EPOCH
                .checked_add(jiff::SignedDuration::from_hours(days * 24))
                .unwrap(),
            role_id: None,
        };
    let team = Team {
        overview: presswork_api::OrganizationOverview {
            members: 3,
            administrators: 1,
            invites: 1,
            projects: 2,
            documents: 7,
            open_tickets: 4,
            works: 18,
            files: 12,
            file_bytes: 412_000_000,
            files_in_progress: 1,
            files_failed: 0,
        },
        members: vec![
            member("Ann", presswork_api::Role::Administrator, 20_400),
            member("Cleo", presswork_api::Role::Member, 20_410),
            member("Dev", presswork_api::Role::Member, 20_420),
        ],
        invites: vec![presswork_api::PendingInvite {
            id: Uuid::from_u128(20),
            email: "eli@fieldpress.example".to_owned(),
            role: presswork_api::Role::Member,
            expires_at: "2026-12-06T10:00:00Z".parse().unwrap(),
            role_id: None,
        }],
        events: sample_events(),
    };
    send(app, Message::MenuItem(menu::Item::Admin));
    send(
        app,
        Message::Admin(AdminMessage::Loaded(Uuid::from_u128(1), Ok(team))),
    );
    render(app, "admin-overview");
    send(app, Message::Admin(AdminMessage::Show(Section::Members)));
    send(app, Message::Admin(AdminMessage::Remove(person_id("Dev"))));
    render(app, "admin-members");
    send(app, Message::Admin(AdminMessage::Show(Section::Invites)));
    send(
        app,
        Message::Admin(AdminMessage::Email("fay@fieldpress.example".to_owned())),
    );
    send(
        app,
        Message::Admin(AdminMessage::Invited(Ok(presswork_api::CreatedInvite {
            token: "pwi_3kq8v2m7x4c9t6b1n5w0".to_owned(),
            email: "fay@fieldpress.example".to_owned(),
            role: presswork_api::Role::Member,
            expires_at: "2026-12-06T10:00:00Z".parse().unwrap(),
            emailed: false,
        }))),
    );
    render(app, "admin-invites");
    send(app, Message::Admin(AdminMessage::Show(Section::Activity)));
    render(app, "admin-activity");
    send(
        app,
        Message::Admin(AdminMessage::Server(ServerPanelMessage::Loaded(Ok(
            sample_server(),
        )))),
    );
    send(app, Message::Admin(AdminMessage::Show(Section::Server)));
    render(app, "admin-server");
    send(app, Message::Admin(AdminMessage::Show(Section::Users)));
    render(app, "admin-users");
    render_shared_style(app);
    render_claude_panel(app);
    render_isbns(app);
    send(app, Message::Admin(AdminMessage::Close));
}

fn render_isbns(app: &mut App) {
    let isbns = |message| Message::Admin(AdminMessage::Isbns(message));
    let organization = Uuid::from_u128(1);
    let numbers = presswork_trade::read_numbers("978-3-16-148").unwrap();
    let number = |title: usize| &numbers[400 + title];
    let listed = |title: usize, book: Option<IsbnBook>| ListedIsbn {
        digits: number(title).digits().to_owned(),
        number: number(title).text().to_owned(),
        book,
    };
    let book = |title: &str, form, person: &str, day: &str| IsbnBook {
        title: title.to_owned(),
        form,
        project_id: None,
        person_id: Some(person_id(person)),
        person_name: person.to_owned(),
        taken_at: format!("{day}T09:20:00Z").parse().unwrap(),
    };
    let (print, ebook) = (IsbnForm::Print, IsbnForm::Ebook);
    let taken = [
        book("Field Notes", ebook, "Ben Cole", "2026-12-18"),
        book("Field Notes", print, "Ben Cole", "2026-12-18"),
        book("Candle Making", ebook, "Ann", "2026-11-30"),
        book("Candle Making", print, "Ann", "2026-11-28"),
        book(
            "The Chemical History of a Candle",
            print,
            "Cora Lind",
            "2026-10-02",
        ),
        book("Paper and Ink", print, "Ann", "2025-06-14"),
    ];
    let taken = (10..).zip(taken).map(|(title, of)| listed(title, Some(of)));
    let free = (20..40).map(|title| listed(title, None)).collect();
    for (is_taken, numbers) in [(true, taken.collect()), (false, free)] {
        let part = isbn_panel::Part {
            organization,
            taken: is_taken,
            words: String::new(),
            skip: 0,
        };
        let list = IsbnList {
            free: 94,
            taken: 6,
            isbns: numbers,
            more: !is_taken,
        };
        send(app, Message::Admin(AdminMessage::Show(Section::Isbns)));
        send(app, isbns(IsbnMessage::Loaded(part, Ok(list))));
    }
    render(app, "admin-isbns");
    send(app, isbns(IsbnMessage::ShowTaken(false)));
    let second = number(21).digits().to_owned();
    send(app, isbns(IsbnMessage::Open(second)));
    send(
        app,
        isbns(IsbnMessage::Title("Birds of the Coast".to_owned())),
    );
    render(app, "admin-isbns-free");
    send(app, isbns(IsbnMessage::Adding(true)));
    let paste = text_editor::Edit::Paste(Arc::new("978-3-16-149".to_owned()));
    send(
        app,
        isbns(IsbnMessage::Edit(text_editor::Action::Edit(paste))),
    );
    render(app, "admin-isbns-add");
}

fn render_claude_panel(app: &mut App) {
    let person =
        |name: &str, administrator, permitted, tables, spent| presswork_api::ClaudePerson {
            user_id: person_id(name),
            name: name.to_owned(),
            administrator,
            permitted,
            tables,
            spent,
        };
    let state = presswork_api::ClaudeState {
        access: ClaudeAccess::Ready,
        account: Some(presswork_api::ClaudeAccount {
            monthly_limit: 500,
            spent: 87_400_000,
            people: vec![
                person("Ann", true, true, 14, 15_900_000),
                person("Ben Cole", false, true, 9, 71_500_000),
                person("Cora Lind", false, false, 0, 0),
                person("Dev Rao", false, false, 0, 0),
            ],
        }),
    };
    send(app, Message::Admin(AdminMessage::Show(Section::Claude)));
    let loaded = ClaudeMessage::Loaded(Uuid::from_u128(1), Ok(state));
    send(app, Message::Admin(AdminMessage::Claude(loaded)));
    render(app, "admin-claude");
}

fn render_shared_style(app: &mut App) {
    let rules = "[[rule]]\ntext = \"organise\"\nreplacement = \"organize\"\n\n\
                 [[rule]]\npattern = '(\\d+)-(\\d+)'\nreplacement = '$1\u{2013}$2'\n\
                 message = \"Use an en dash between numbers.\"\n\n\
                 [[rule]]\ntext = \"in order to\"\nreplacement = \"to\"\n";
    send(
        app,
        Message::Admin(AdminMessage::HouseStyle(HouseStyleMessage::Loaded(
            Uuid::from_u128(1),
            Ok(presswork_api::HouseStyleText {
                text: rules.to_owned(),
                updated_at: Some("2026-11-30T09:20:00Z".parse().unwrap()),
                updated_by_name: Some("Ann".to_owned()),
            }),
        ))),
    );
    send(app, Message::Admin(AdminMessage::Show(Section::HouseStyle)));
    render(app, "admin-house-style");
}

fn render_support(app: &mut App) {
    let logs = tempfile::tempdir().unwrap();
    for (day, size) in [
        ("2026-11-27", 9_000),
        ("2026-11-28", 31_000),
        ("2026-11-29", 4_000),
    ] {
        std::fs::write(
            logs.path().join(format!("presswork.{day}.log")),
            "{}\n".repeat(size / 3),
        )
        .unwrap();
    }
    app.set_log_folder(Some(logs.path().to_path_buf()));
    send(app, Message::MenuItem(menu::Item::SupportBundle));
    render(app, "support-bundle");
    send(app, Message::Support(SupportMessage::Cancel));
    app.set_log_folder(None);
}

/// A person has the same ID, and thus the same color, on each screen.
fn person_id(name: &str) -> Uuid {
    let names = [
        ["Ann", "Ann"],
        ["Cleo", "Ben Cole"],
        ["Dev", "Dev Rao"],
        ["Bob", "Cora Lind"],
        ["Gus", "Gus"],
    ];
    let place = names.iter().position(|names| names.contains(&name));
    Uuid::from_u128(10 + u128::try_from(place.unwrap()).unwrap())
}

fn render_chat(app: &mut App) {
    let said = |id: u128, author: &str, minutes: i64, text: &str| ChatMessage {
        id: Uuid::from_u128(id),
        organization: Uuid::from_u128(1),
        author: person_id(author),
        author_name: author.to_owned(),
        text: text.to_owned(),
        sent_at: Timestamp::from_second(1_795_340_000 + minutes * 60).unwrap(),
        channel: Uuid::from_u128(90),
        reply_to: None,
        replies: 0,
        file: None,
    };
    send(
        app,
        Message::Live(LiveEvent::Received(LiveMessage::Joined {
            unread: 0,
            organization: Uuid::from_u128(1),
            channel: Uuid::from_u128(90),
            messages: vec![
                said(
                    1,
                    "Bob",
                    0,
                    "I changed the table of weights for #12. Please check it.",
                ),
                said(2, "Ann", 3, "Looks good. I will add the plates now."),
                said(
                    3,
                    "Bob",
                    4,
                    "Thank you. The proofs go to the printer at noon.",
                ),
            ],
        })),
    );
    let channel = |id: u128, name: &str| presswork_api::Channel {
        id: Uuid::from_u128(id),
        organization_id: Uuid::from_u128(1),
        name: name.to_owned(),
        general: id == 90,
        created_at: Timestamp::UNIX_EPOCH,
        direct: false,
        private: false,
        members: Vec::new(),
    };
    send(
        app,
        Message::ChannelsLoaded(
            Uuid::from_u128(1),
            Ok(vec![
                channel(90, "general"),
                channel(91, "cover"),
                channel(92, "proofs"),
                presswork_api::Channel {
                    direct: true,
                    ..channel(93, "Cleo")
                },
            ]),
        ),
    );
    for id in [10, 11] {
        send(
            app,
            Message::Live(LiveEvent::Received(LiveMessage::Said {
                message: Box::new(ChatMessage {
                    channel: Uuid::from_u128(92),
                    ..said(id, "Cleo", 5, "The second proofs are here.")
                }),
            })),
        );
    }
    send(app, Message::Chat(ChatPanelMessage::Toggle));
    send(
        app,
        Message::ChatPeople(vec![crate::chat_panel::Person {
            id: person_id("Dev"),
            name: "Dev".to_owned(),
        }]),
    );
    send(
        app,
        Message::Chat(ChatPanelMessage::Draft("Noon is fine.".to_owned())),
    );
    render(app, "server-chat");
    render_scheme(app, Scheme::Adwaita, "server-chat-adwaita");
    send(app, Message::Chat(ChatPanelMessage::Toggle));
}

fn render_proofs(app: &mut App) {
    send(app, Message::SelectWorkspace(Workspace::Publish));
    let proof = |id: u128, title: &str, open: bool, comments: i64| presswork_api::Proof {
        id: Uuid::from_u128(id),
        project_id: Uuid::from_u128(2),
        title: title.to_owned(),
        created_by: Some(person_id("Ann")),
        created_by_name: "Ann".to_owned(),
        created_at: "2026-12-21T09:00:00Z".parse().unwrap(),
        expires_at: "2027-01-20T09:00:00Z".parse().unwrap(),
        open,
        page_count: 48,
        comment_count: comments,
    };
    let comment = |id: u128, page: i32, author: &str, words: &str| presswork_api::ProofComment {
        id: Uuid::from_u128(id),
        page,
        x: Some(0.5),
        y: Some(0.5),
        author_name: author.to_owned(),
        text: words.to_owned(),
        created_at: "2026-12-21T15:00:00Z".parse().unwrap(),
    };
    let comments = vec![
        comment(1, 3, "Cleo Marsh", "The caption is too near the table."),
        comment(2, 11, "Dev Rao", "Can this line start on the next page?"),
    ];
    let second = Uuid::from_u128(72);
    for message in [
        ProofsMessage::Loaded(Ok(vec![
            proof(72, "Second proof", true, 2),
            proof(71, "First proof", false, 5),
        ])),
        ProofsMessage::Title("Final proof".to_owned()),
        ProofsMessage::Open(second),
        ProofsMessage::CommentsLoaded(second, Ok(comments)),
        ProofsMessage::Made(Ok(crate::proofs_view::Link {
            proof: Uuid::from_u128(73),
            address: "https://press.example.com/proofs/pwp_3kq8v2m7x4c9t6b1n5w0".to_owned(),
        })),
    ] {
        send(app, Message::Proofs(message));
    }
    render(app, "server-proofs");
}

fn task_comment(id: u128, author: &str, words: &str, at: &str) -> Comment {
    Comment {
        id: Uuid::from_u128(id),
        author_id: Some(person_id(author)),
        author_name: author.to_owned(),
        text: words.to_owned(),
        created_at: at.parse().unwrap(),
    }
}

fn render_tasks(app: &mut App) {
    render_proofs(app);
    send(app, Message::SelectWorkspace(Workspace::Plan));
    render(app, "tasks-waiting");
    let people = ["Ann", "Bob"].map(|name| presswork_api::Member {
        id: person_id(name),
        name: name.to_owned(),
    });
    let task = |id: u128, title: &str, state: TaskState, due: Option<(i16, i8, i8)>| Task {
        id: Uuid::from_u128(id),
        project_id: Uuid::from_u128(2),
        title: title.to_owned(),
        description: String::new(),
        state,
        assignee_id: None,
        due_date: due.map(|(year, month, day)| jiff::civil::date(year, month, day)),
        created_by: None,
        created_at: Timestamp::UNIX_EPOCH,
        updated_at: Timestamp::UNIX_EPOCH,
        number: i64::try_from(id).unwrap_or(0),
        comment_count: 0,
        checklist: Some(Vec::new()),
    };
    let tasks = vec![
        task(1, "Order the paper", TaskState::Done, Some((2026, 11, 18))),
        task(2, "Check the table of weights", TaskState::Done, None),
        task(
            3,
            "Add the plates",
            TaskState::InProgress,
            Some((2026, 11, 20)),
        ),
        Task {
            checklist: Some(cover_checklist()),
            ..task(4, "Proof the cover", TaskState::ToDo, Some((2026, 11, 23)))
        },
        task(
            5,
            "Send the proofs to the printer",
            TaskState::ToDo,
            Some((2026, 11, 23)),
        ),
    ];
    send(app, Message::Tasks(TaskListMessage::Loaded(Ok(tasks))));
    send(
        app,
        Message::Tasks(TaskListMessage::MembersLoaded(Ok(people.to_vec()))),
    );
    for (task, person) in [(3, "Ann"), (4, "Bob")] {
        send(
            app,
            Message::Tasks(TaskListMessage::Assign(
                Uuid::from_u128(task),
                Some(person_id(person)),
            )),
        );
    }
    render(app, "tasks-list");
    send(
        app,
        Message::Tasks(TaskListMessage::Edit(Uuid::from_u128(4))),
    );
    let comments = vec![
        task_comment(
            1,
            "Bob",
            "Is the spine width from the new paper?",
            "2026-11-20T15:12:00Z",
        ),
        task_comment(
            2,
            "Ann",
            "Yes, 9 mm. The printer confirmed it.",
            "2026-11-20T16:40:00Z",
        ),
    ];
    send(
        app,
        Message::Tasks(TaskListMessage::CommentsLoaded(
            Uuid::from_u128(4),
            Ok(comments),
        )),
    );
    render(app, "server-tasks");
    send(app, Message::Tasks(TaskListMessage::Month(Some(-1))));
    for (layout, name) in [
        (TaskLayout::Board, "server-tasks-board"),
        (TaskLayout::Calendar, "server-tasks-calendar"),
    ] {
        send(app, Message::Tasks(TaskListMessage::Show(layout)));
        render(app, name);
    }
    send(app, Message::Tasks(TaskListMessage::Show(TaskLayout::List)));
    render_task_templates(app);
    render_your_tasks(app);
    render_books(app);
    wiki::render_wiki(app);
}

fn cover_checklist() -> Vec<presswork_api::ChecklistItem> {
    let done: Timestamp = "2026-11-20T16:45:00Z".parse().unwrap();
    [
        ("Width of the spine", true),
        ("Names of the authors", false),
        ("ISBN and barcode", false),
    ]
    .into_iter()
    .zip(60..)
    .map(|((words, is_done), id)| presswork_api::ChecklistItem {
        id: Uuid::from_u128(id),
        text: words.to_owned(),
        done_by: is_done.then(|| person_id("Ann")),
        done_at: is_done.then_some(done),
    })
    .collect()
}

fn render_task_templates(app: &mut App) {
    let own = presswork_api::TaskTemplate {
        id: Uuid::from_u128(70),
        organization_id: Uuid::from_u128(1),
        name: "Field guide".to_owned(),
        steps: vec![presswork_api::TemplateStep {
            title: "Order the paper".to_owned(),
            description: String::new(),
            days_before: Some(60),
            checklist: Vec::new(),
        }],
        updated_at: Timestamp::UNIX_EPOCH,
    };
    let templates = |message| Message::Tasks(TaskListMessage::Templates(message));
    send(app, Message::Tasks(TaskListMessage::OpenTemplates));
    render(app, "task-templates-waiting");
    send(app, templates(TemplatesMessage::Loaded(Ok(vec![own]))));
    send(
        app,
        templates(TemplatesMessage::Select(Selected::Ready(Ready::Book))),
    );
    send(
        app,
        templates(TemplatesMessage::Publication(DateText::Date(Some(
            jiff::civil::date(2027, 5, 14),
        )))),
    );
    render(app, "task-templates");
    send(
        app,
        templates(TemplatesMessage::Copy(Selected::Ready(Ready::Book))),
    );
    render(app, "task-templates-edit");
    send(app, templates(TemplatesMessage::Close));
}

fn assigned_ticket() -> presswork_api::AssignedTicket {
    let ann = person_id("Ann");
    presswork_api::AssignedTicket {
        organization_id: Uuid::from_u128(1),
        organization_name: "Field Press".to_owned(),
        project_id: Uuid::from_u128(2),
        project_name: "Field Notes".to_owned(),
        path: "chapters/paper.typ".to_owned(),
        ticket: presswork_api::Ticket {
            id: Uuid::from_u128(50),
            document_id: Uuid::from_u128(3),
            anchor: presswork_api::Anchor {
                start: Vec::new(),
                end: Vec::new(),
                quote: "in an hour".to_owned(),
            },
            state: presswork_api::TicketState::Open,
            created_by: Some(ann),
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            comments: vec![presswork_api::Comment {
                id: Uuid::nil(),
                author_id: Some(ann),
                author_name: "Ann".to_owned(),
                text: "Is this rate for one press or for the shop?".to_owned(),
                created_at: Timestamp::UNIX_EPOCH,
            }],
            assignee: Some(presswork_api::Member {
                id: ann,
                name: "Ann".to_owned(),
            }),
            number: 12,
        },
    }
}

fn fill_server_home(app: &mut App) {
    let now = jiff::ZonedDateTime::now();
    let today = now.date();
    let day = |days: i64| today.checked_add(jiff::Span::new().days(days)).unwrap();
    let hours = |hours: i64| Some(now.timestamp() - jiff::SignedDuration::from_hours(hours));
    let next = |title: &str, days| presswork_api::NextTask {
        id: Uuid::from_u128(90),
        title: title.to_owned(),
        due_date: day(days),
    };
    let book = |project: u128, stage, done, tasks, tickets, next_task, changed, person: &str| {
        presswork_api::BookStatus {
            project_id: Uuid::from_u128(project),
            stage,
            stage_due_date: None,
            tasks,
            tasks_done: done,
            tasks_late: 0,
            next_task,
            open_tickets: tickets,
            changed_at: changed,
            changed_by: (!person.is_empty()).then(|| person.to_owned()),
        }
    };
    let books = vec![
        book(
            2,
            Stage::Proofs,
            14,
            18,
            3,
            Some(next("Proof the cover", -2)),
            hours(1),
            "Bob",
        ),
        book(
            3,
            Stage::Typesetting,
            6,
            21,
            0,
            Some(next("Set the maps", 4)),
            hours(26),
            "Ann",
        ),
        book(
            4,
            Stage::Editing,
            2,
            9,
            1,
            Some(next("Edit chapter 4", 12)),
            hours(75),
            "Carla",
        ),
        book(5, Stage::Manuscript, 0, 0, 0, None, None, ""),
    ];
    send(
        app,
        Message::Home(crate::home_view::Action::Books(Ok(books))),
    );
    let task = |id: u128, project: &str, title: &str, days| presswork_api::AssignedTask {
        organization_id: Uuid::from_u128(1),
        organization_name: "Field Press".to_owned(),
        project_name: project.to_owned(),
        task: Task {
            id: Uuid::from_u128(id),
            project_id: Uuid::from_u128(2),
            title: title.to_owned(),
            description: String::new(),
            state: TaskState::ToDo,
            assignee_id: Some(person_id("Ann")),
            due_date: Some(day(days)),
            created_by: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            number: 0,
            comment_count: 0,
            checklist: Some(Vec::new()),
        },
    };
    let tasks = vec![
        task(91, "Field Notes", "Proof the cover", -2),
        task(92, "Field Notes", "Add the plates", 0),
        task(93, "Atlas of Presses", "Set the maps", 4),
        task(94, "Atlas of Presses", "Ask for the rights of plate 7", 9),
        task(95, "Ink and Paper", "Edit chapter 4", 12),
        task(96, "Ink and Paper", "Read the index", 20),
    ];
    let assigned = crate::your_tasks::Assigned {
        tasks,
        ..crate::your_tasks::Assigned::default()
    };
    let loaded = crate::your_tasks::Message::Loaded(today, Ok(assigned));
    send(app, Message::YourTasks(loaded));
}

/// The board of the books of the press, with the details of one book.
fn render_books(app: &mut App) {
    let books = [
        ("Field Notes", Stage::Typesetting, Some(date(2026, 11, 20))),
        ("Spring List", Stage::Manuscript, Some(date(2026, 12, 4))),
        ("Press History", Stage::Proofs, Some(date(2026, 11, 23))),
        ("Letters from the Coast", Stage::Editing, None),
        (
            "A Dictionary of Printing Terms",
            Stage::Editing,
            Some(date(2027, 2, 1)),
        ),
        ("Candle Making", Stage::Published, Some(date(2026, 9, 1))),
    ];
    let id = |index: usize| Uuid::from_u128(70 + u128::try_from(index).unwrap_or(0));
    let loaded = books
        .into_iter()
        .enumerate()
        .map(|(index, (name, stage, due))| {
            let project = presswork_api::Project {
                id: id(index),
                organization_id: Uuid::from_u128(1),
                name: name.to_owned(),
                draft: None,
            };
            let stage = presswork_api::ProjectStage {
                project_id: id(index),
                stage,
                due_date: due,
                updated_at: Timestamp::UNIX_EPOCH,
            };
            (project, stage)
        });
    let loaded = Ok(loaded.unzip());
    send(app, Message::ShowPlan(PlanList::Books));
    render(app, "books-waiting");
    let day = date(2026, 11, 23);
    let loaded = BooksMessage::Loaded(Uuid::from_u128(1), day, loaded);
    send(app, Message::Books(loaded));
    render(app, "books-board");
    send(app, Message::Books(BooksMessage::Edit(id(0))));
    render(app, "books");
    send(app, Message::ShowPlan(PlanList::Project));
}

fn render_your_tasks(app: &mut App) {
    let assigned = |id: u128, project: &str, title: &str, state: TaskState, due: Option<Date>| {
        presswork_api::AssignedTask {
            organization_id: Uuid::from_u128(1),
            organization_name: "Field Press".to_owned(),
            project_name: project.to_owned(),
            task: Task {
                id: Uuid::from_u128(id),
                project_id: Uuid::from_u128(2),
                title: title.to_owned(),
                description: String::new(),
                state,
                assignee_id: Some(person_id("Ann")),
                due_date: due,
                created_by: None,
                created_at: Timestamp::UNIX_EPOCH,
                updated_at: Timestamp::UNIX_EPOCH,
                number: i64::try_from(id).unwrap_or(0),
                comment_count: 0,
                checklist: Some(Vec::new()),
            },
        }
    };
    let tasks = vec![
        assigned(
            3,
            "Field Notes",
            "Add the plates",
            TaskState::InProgress,
            Some(date(2026, 11, 20)),
        ),
        assigned(
            21,
            "Spring List",
            "Write the catalog text",
            TaskState::ToDo,
            Some(date(2026, 11, 23)),
        ),
        assigned(
            18,
            "Press History",
            "Check the index",
            TaskState::ToDo,
            Some(date(2026, 12, 4)),
        ),
        assigned(
            24,
            "Spring List",
            "Select the paper samples",
            TaskState::ToDo,
            None,
        ),
    ];
    send(app, Message::ShowPlan(PlanList::Yours));
    send(
        app,
        Message::YourTasks(crate::your_tasks::Message::Loaded(
            date(2026, 11, 23),
            Ok(crate::your_tasks::Assigned {
                tasks,
                tickets: vec![assigned_ticket()],
                lacks_tickets: false,
            }),
        )),
    );
    render(app, "your-tasks");
    send(app, Message::ShowPlan(PlanList::Project));
}

pub(crate) fn sample_releases() -> Vec<Release> {
    let name = Platform::current().release_file().unwrap();
    [
        ("0.15.1", 22_463_684),
        ("0.15.0", 22_310_112),
        ("0.14.2", 21_904_208),
        ("0.14.1", 21_887_540),
        ("0.14.0", 21_850_016),
        ("0.13.1", 20_731_392),
        ("0.12.0", 19_986_844),
    ]
    .into_iter()
    .map(|(version, size)| Release {
        version: Version::parse(version).unwrap(),
        files: vec![ReleaseFile {
            name: name.clone(),
            url: String::new(),
            size,
            digest: Digest::from_hex(&"0".repeat(64)),
        }],
    })
    .collect()
}

const BOOK: &str = r#"#set page(paper: "a5", margin: (x: 1.8cm, y: 2cm), numbering: "1")
#set text(font: "Libertinus Serif", size: 10.5pt, lang: "en")
#set par(justify: true)
#set heading(numbering: "1.1")

#align(center)[
  #text(size: 20pt, weight: "bold")[Field Notes]
  #v(-4pt)
  #text(size: 11pt, style: "italic")[A small handbook for printers]
]

= Paper and ink <paper>

Good books start with good paper. The weight, the grain, and the color of the paper change how the type looks on the page. Test each paper with the ink of your press before you print the full edition.

== Weights

#figure(
  table(
    columns: 3,
    table.header([*Use*], [*Weight*], [*Feel*]),
    [Text], [90 g/m²], [Soft],
    [Cover], [250 g/m²], [Firm],
    [Plates], [150 g/m²], [Smooth],
  ),
  caption: [Paper weights],
)

== Ink

The ink must dry before you fold the sheets. @paper explains why the paper comes first.#footnote[Most inks dry in 24 hours.]

$ "coverage" = "ink area" / "page area" $
"#;

pub(crate) fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for (path, text) in files {
        std::fs::write(folder.path().join(path), text).unwrap();
    }
    folder
}

pub(crate) fn select(app: &mut App, start: usize, end: usize) {
    for (offset, extend) in [(start, false), (end, true)] {
        send(
            app,
            Message::Editor(EditorAction::MoveTo {
                position: Position::new(offset),
                extend,
                goal: None,
            }),
        );
    }
}
