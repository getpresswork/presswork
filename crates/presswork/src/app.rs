use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    button, column, container, image, operation, responsive, row, rule, space, stack, tooltip,
};
use iced::{
    Element, Event, Fill, Point, Size, Subscription, Task, Theme, event, keyboard, padding, system,
    window,
};
use presswork_api::live::ServerMessage;
use presswork_api::{Document, HouseStyleText, NotificationKind, TicketState};
use presswork_editor::{
    CompletionEvent, CompletionItem, CompletionList, Editor, Emphasis, Labels, Mark, MarkKind, Vim,
    VimEffect, VimKey, VimMode,
};
use presswork_i18n::{dates, fold, numbers};
use presswork_log::{Level, LogStore};
use presswork_preview::{Preview, ProblemMark};
use presswork_project::{
    ExportFormat, ExportProfile, PageSettings, Project, ProjectError, Template, TypesetSettings,
    write_whole,
};
use presswork_text::{ChangeSet, Position, Unit, word_replacements};
use presswork_toolchain::{
    Engine, PackageFolders, Packages, Uv, Version, VersionReq, choose, parse_pin,
};
use presswork_typst::{
    Analysis, Diagnostic, Jump, LabelKind, LabelTarget, Output, PageLayout, PagePoint, Problem,
    Program, Refinements, Severity, SourceCheck, SourceRange,
};
use presswork_ui::columns::columns;
use presswork_ui::entrance::{Ground, entrance, set_motion};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::island::{self, island};
use presswork_ui::line::width_of;
use presswork_ui::page::Page;
use presswork_ui::status::mark;
use presswork_ui::style::{self, Tone};
use presswork_ui::theme::{self as ui_theme, Mode};
use presswork_ui::widget::{dialog_button, text};
use presswork_ui::{font, font_size, size, space as gap};

use crate::account_panel;
use crate::admin_panel::{self, AdminPanel};
use crate::appearance::{self, Appearance, Scale};
use crate::archive as item_archive;
use crate::assist;
use crate::autosave::{self, Autosave};
use crate::book_details::{self, BookDetails};
use crate::book_rows::{self, BookRows};
use crate::books::{self, Books};
use crate::chat_files;
use crate::chat_panel::{self, ChatPanel};
use crate::chrome::{self, Controls, Frame};
use crate::closed_offers::{self, ClosedOffers};
use crate::compiler::{self, Backend, Compiler, Sources};
use crate::corrections_panel;
use crate::cover_dialog::{self, CoverDialog};
use crate::cover_panel;
use crate::design_dialog::{self, DesignDialog};
use crate::docs_view::{self, DocsView};
use crate::draft_view;
use crate::editor_tabs::{self, EditorTabs};
use crate::errata_dialog::{self, ErrataDialog};
use crate::file_panel::{self, FilePanel};
use crate::files;
use crate::files::OpenFile;
use crate::find_bar::{self, FindBar};
use crate::history_view::{self, HistoryView, PageWork};
use crate::home_view;
use crate::house_style_panel;
use crate::i18n::{FluentArgs, Localizer};
use crate::image_dialog::{self, ImageDialog};
use crate::inbox_panel::{self, InboxPanel};
use crate::index_panel::{self, IndexPanel};
use crate::instance;
use crate::invite_link::InviteLink;
use crate::library_view::{self, LibraryView};
use crate::lift_dialog::{self, LiftDialog};
use crate::links;
use crate::live_session::{self, Chat, LiveSession};
use crate::local_bibliography::{self, Call};
use crate::lock_dialog::{self, LockDialog};
use crate::log_panel::{self, LogPanel};
use crate::math_builder::{self, MathBuilder};
use crate::menu::{self, Menu};
use crate::new_project::{self, NewProject};
use crate::notifications::{self, Notifications};
use crate::number_links::{self, NumberLinks};
use crate::offline_queue::{self, OfflineQueue};
use crate::outline_panel::{self, OutlinePanel};
use crate::pace;
use crate::packages_view::{self, PackagesView};
use crate::page_compare_view;
use crate::page_lock::OpenText;
use crate::panes::{self, Panes};
use crate::pdf_notes;
use crate::pdf_view;
use crate::people::{self, People};
use crate::picture_view;
use crate::problems::{problem_sentence, profile_sentence};
use crate::project_search::{self, ProjectSearch};
use crate::proofreading::{self, Correction, Proofreader};
use crate::proofs_view::{self, ProofsView};
use crate::publish_view::{self, PublishView};
use crate::reading_places::{self, ReadingPlaces};
use crate::recent::RecentProjects;
use crate::recovery::{self, Recovery};
use crate::related_panel::{self, RelatedPanel};
use crate::rename_dialog::{self, RenameDialog};
use crate::repair_search;
use crate::room::Room;
use crate::saved_session::{self, SavedSession, SessionStore};
use crate::scratchpad::{self, Scratchpad};
use crate::search_everywhere::{self, SearchEverywhere};
use crate::server_dialog::{self, ServerDialog, server_host};
use crate::server_project::{self, ServerProject};
use crate::settings_dialog::{self, SettingsDialog};
use crate::sidecar;
use crate::source_map::SourceMap;
use crate::start::Start;
use crate::strip::{self, Side, Tool};
use crate::support_bundle::{self, SupportDialog};
use crate::table_builder::{self, TableBuilder};
use crate::task_list::{self, TaskList};
use crate::test_panel;
use crate::text_recognition;
use crate::ticket_panel::{self, TicketPanel};
use crate::tool_header;
use crate::toolchain_panel::{self, Choice, ToolchainPanel, sentence, toolchain_directory};
use crate::trusted::TrustedProjects;
use crate::typeset_view;
use crate::unsaved;
use crate::unsent_texts;
use crate::update_check;
use crate::wiki::{self as team_wiki, Wiki};
use crate::window_places::{self, WindowPlaces};
use crate::windows::{Opened, Request};
use crate::workspace::Workspace;
use crate::your_tasks::{self, YourTasks};

use notices::NoticeAction;

use reader_window::Reader;

mod annotations;
mod archive;
mod book_board;
mod book_index;
mod book_words;
mod chat;
mod compiling;
mod corrections;
mod covers;
mod data_files;
mod details;
mod documents;
mod drafts;
pub(crate) mod editor_menu;
mod export_checks;
mod focus;
mod forms;
mod git_packages;
mod hints;
mod home;
mod images;
#[cfg(test)]
mod keyboard_tests;
mod lifting;
mod menu_commands;
mod notices;
mod organizations;
mod outside;
#[cfg(test)]
mod pace_tests;
mod packages;
mod page_gaps;
mod page_lines;
mod page_locks;
mod page_tests;
#[cfg(test)]
mod pane_tests;
mod place;
mod places;
mod prices;
mod project_tickets;
mod proofs;
mod python_cover;
mod python_files;
mod quotations;
mod reader_window;
mod readiness;
mod rename;
mod reopening;
mod repairs;
mod scan_fixes;
mod search;
mod server_age;
mod server_projects;
mod shops;
mod source_change;
mod source_checks;
mod sources;
mod tabs;
mod team_packages;
mod text_links;
mod ticket_places;
mod tool_windows;
mod versions;
mod wiki;
mod windowing;
mod without_server;
mod writing;

use compiling::preview_words;

const TOOLTIP_LINES: usize = 12;
const MARK_SIZE: f32 = 16.0;
pub(crate) const BRAND: &str = "presswork-menu";
const EDITOR: &str = "editor";
const PANE: &str = "pane";
const DRAG_SPACE: f32 = 48.0;
const DESCRIPTION_WIDTH: f32 = 380.0;
const MAIN_WINDOW: Size = Size::new(1280.0, 800.0);
const PREVIEW_WINDOW: Size = Size::new(720.0, 900.0);
const COMPACT_STATUS_BAR: f32 = 900.0;
const ISLANDS: &str = "islands";
const NOTICE: &str = "notice-card";
const DURATION_FROM: Widths = Widths {
    alone: 1000.0,
    together: 1200.0,
};
const WORDS_FROM: Widths = Widths {
    alone: 760.0,
    together: 1000.0,
};
const POSITION_FROM: Widths = Widths {
    alone: 0.0,
    together: 1100.0,
};
const NAMED_FILES: usize = 4;
const BIBLIOGRAPHY_FILE: &str = local_bibliography::FILE;

#[derive(Debug, Clone, Copy)]
struct Widths {
    alone: f32,
    together: f32,
}

#[derive(Debug, Default)]
struct Dialogs {
    table: Option<TableBuilder>,
    design: Option<DesignDialog>,
    math: Option<MathBuilder>,
    rename: Option<RenameDialog>,
    lock: Option<LockDialog>,
    cover: Option<CoverDialog>,
    details: Option<BookDetails>,
    image: Option<ImageDialog>,
    lift: Option<LiftDialog>,
    errata: Option<ErrataDialog>,
}

/// What the editor shows at the text: tooltips and completions.
#[derive(Default)]
struct Help {
    hovered: Option<Position>,
    tooltip: Option<presswork_editor::Tooltip>,
    completions: Option<presswork_editor::CompletionList>,
    is_explicit: bool,
    /// The hint, and the position of the parenthesis of its call.
    hint: Option<(usize, presswork_editor::Hint)>,
    closed_hint: Option<usize>,
    page_lines: Option<page_lines::PageLines>,
}

pub(crate) struct App {
    localizer: Localizer,
    workspace: Workspace,
    logs: LogPanel,
    toolchains: ToolchainPanel,
    mode: Mode,
    appearance: Appearance,
    settings: SettingsDialog,
    editor: Editor,
    compiler: Compiler,
    preview: Preview,
    compiled: Option<Arc<Output>>,
    compiled_revision: Option<u64>,
    pages_analysis: Option<Analysis>,
    page_comments: Option<Vec<uuid::Uuid>>,
    outline: OutlinePanel,
    index: IndexPanel,
    people: People,
    tickets: TicketPanel,
    history: Option<HistoryView>,
    file_panel: FilePanel,
    pane: Pane,
    closed_pane: Option<Pane>,
    room: Room,
    docs_view: DocsView,
    packages_view: PackagesView,
    packages: Option<Packages>,
    file: Option<PathBuf>,
    others: BTreeMap<PathBuf, OpenFile>,
    removed_files: Vec<PathBuf>,
    discard: files::Discard,
    opener: links::Opener,
    sessions: saved_session::Sessions,
    pub(crate) recent: RecentProjects,
    recovery: Recovery,
    search: Option<SearchEverywhere>,
    tabs: EditorTabs,
    autosave: Autosave,
    scratchpad: Scratchpad,
    find: FindBar,
    publish: PublishView,
    proofs: Option<ProofsView>,
    quality: Vec<Problem>,
    shown_problem: Option<usize>,
    repairs: repairs::Repairs,
    compiled_map: SourceMap,
    compiled_files: Vec<FileSnapshot>,
    checks_run: u64,
    pages_map: SourceMap,
    proofreader: Proofreader,
    modifiers: keyboard::Modifiers,
    help: Help,
    commands: Vec<ListCommand>,
    edit_mode: EditMode,
    project: Option<Project>,
    saved: u64,
    notice: Option<String>,
    notifications: Notifications,
    requests: Vec<Request>,
    elsewhere: Vec<Opened>,
    offers: Vec<notices::Offer>,
    approved: page_locks::ApprovedPages,
    gap_source: Option<SourceRange>,
    main_window: window::Id,
    preview_window: Option<window::Id>,
    beside: documents::Beside,
    maximized: HashSet<window::Id>,
    menu: Option<Menu>,
    pending: Option<Pending>,
    server_dialog: ServerDialog,
    admin: Option<AdminPanel>,
    support: Option<SupportDialog>,
    dialogs: Dialogs,
    shown: focus::Shown,
    new_project: Option<NewProject>,
    vim: Option<Vim>,
    log_folder: Option<PathBuf>,
    live: Option<LiveSession>,
    chat: ChatPanel,
    inbox: InboxPanel,
    numbers: NumberLinks,
    opening_number: Option<i64>,
    related: RelatedPanel,
    project_search: ProjectSearch,
    offline: OfflineQueue,
    tasks: Option<TaskList>,
    your_tasks: YourTasks,
    books: Books,
    wiki: Wiki,
    plan: PlanList,
    library: Option<LibraryView>,
    home: home_view::State,
    server_project: Option<ServerProject>,
    server_folder: Option<PathBuf>,
    places: WindowPlaces,
    #[cfg(test)]
    test_folder: Option<tempfile::TempDir>,
    reopening: reopening::Reopening,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PlanList {
    #[default]
    Project,
    Yours,
    Books,
    Wiki,
}

#[derive(Debug, Clone)]
enum Pending {
    Quit,
    Project(PathBuf),
    NewProject(PathBuf, Template),
    Server(Document),
    PutOnServer,
    Scratchpad,
    Start(Start),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Pane {
    #[default]
    Preview,
    Docs,
    Packages,
    History,
    Source,
}

impl Pane {
    const ALL: [Self; 5] = [
        Self::Preview,
        Self::Docs,
        Self::Packages,
        Self::History,
        Self::Source,
    ];

    fn text_id(self) -> &'static str {
        match self {
            Self::Preview => "pane-preview",
            Self::Docs => "pane-docs",
            Self::Packages => "pane-packages",
            Self::History => "pane-history",
            Self::Source => "pane-source",
        }
    }

    fn strip_id(self) -> &'static str {
        match self {
            Self::Preview => strip::PREVIEW,
            Self::Docs => strip::DOCS,
            Self::Packages => strip::PACKAGES,
            Self::History => strip::HISTORY,
            Self::Source => strip::SOURCE,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Preview => Icon::Eye,
            Self::Docs => Icon::BookText,
            Self::Packages => Icon::PackageSearch,
            Self::History => Icon::History,
            Self::Source => Icon::BookOpenText,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Positions {
    Preview,
    Export,
}

#[derive(Debug, Clone)]
pub(crate) struct FileSnapshot {
    path: PathBuf,
    revision: u64,
    map: SourceMap,
}

impl FileSnapshot {
    fn of(path: &Path, editor: &Editor) -> Self {
        Self {
            path: path.to_path_buf(),
            revision: editor.revision(),
            map: removed(editor, presswork_text::SuggestionKind::Deletion),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WordTarget {
    Project,
    Personal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditMode {
    Change,
    Suggest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ListCommand {
    AddWord(String, WordTarget),
    IgnoreCheck(SourceCheck),
    Accept(std::ops::Range<Position>),
    Reject(std::ops::Range<Position>),
    /// Adds the text at a different place than the cursor.
    Insert(usize, String),
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    SelectWorkspace(Workspace),
    Logs(log_panel::Message),
    Toolchains(toolchain_panel::Message),
    SystemTheme(Mode),
    Editor(presswork_editor::Action),
    Hover(Option<Position>),
    TextMenu(editor_menu::TextMenuMessage),
    Definition(Position),
    /// The thing that a link names, in a different organization than the open project.
    LinkFound(
        uuid::Uuid,
        i64,
        Result<Option<presswork_api::Reference>, server_dialog::Problem>,
    ),
    NumberFound(
        i64,
        Result<Option<presswork_api::Reference>, server_dialog::Problem>,
    ),
    DefinitionFound {
        revision: u64,
        definition: Option<presswork_typst::Definition>,
    },
    Complete(presswork_editor::CompletionEvent),
    DataChecked {
        version: (u64, u64),
        problems: Vec<crate::data_file::Problem>,
    },
    Python(python_files::PythonMessage),
    HintFound {
        revision: u64,
        offset: usize,
        signature: Option<presswork_typst::Signature>,
    },
    CompletionsFound {
        revision: u64,
        offset: usize,
        explicit: bool,
        completions: Option<presswork_typst::Completions>,
    },
    TooltipFound {
        position: Position,
        revision: u64,
        tooltip: Option<presswork_typst::Tooltip>,
    },
    CorrectionsFound {
        revision: u64,
        range: std::ops::Range<usize>,
        word: String,
        suggestions: Vec<String>,
    },
    Compiled {
        generation: u64,
        revision: u64,
        output: Arc<Output>,
        map: SourceMap,
        files: Vec<FileSnapshot>,
    },
    CompileFailed {
        generation: u64,
        revision: u64,
        error: String,
    },
    Preview(presswork_preview::Action),
    PagesRendered(presswork_preview::Rendered),
    CompileRuns(u64),
    Checked {
        run: u64,
        checks: Option<Checks>,
    },
    QuotesFound(quotations::Found),
    Outline(outline_panel::Message),
    Index(index_panel::Message),
    Tests(test_panel::Message),
    PythonCover(cover_panel::Message),
    Shops(crate::shop_panel::Message),
    /// The ISBNs that the server has for the open book.
    BookNumbers(
        uuid::Uuid,
        Result<presswork_api::ProjectIsbns, server_dialog::Problem>,
    ),
    BookNumberTaken(
        uuid::Uuid,
        presswork_api::IsbnForm,
        Result<presswork_api::ListedIsbn, server_dialog::Problem>,
    ),
    Rename(rename_dialog::Message),
    Lock(lock_dialog::Message),
    People(people::Message),
    Tickets(ticket_panel::Message),
    History(history_view::Message),
    Files(file_panel::Message),
    Pane(Pane),
    Docs(docs_view::Message),
    Packages(packages_view::Message),
    Find(find_bar::Message),
    Publish(publish_view::Message),
    Proofs(proofs_view::Message),
    Corrections(corrections_panel::Message),
    Errata(errata_dialog::Message),
    Typeset(typeset_view::Message),
    Proofreading(proofreading::Message),
    OpenFolder,
    FolderPicked(Option<PathBuf>),
    NewProjectPicked(Option<PathBuf>),
    OpenRecent(PathBuf),
    OpenScratchpad,
    Home(home_view::Action),
    Save,
    ToggleSuggesting,
    Key(keyboard::Event),
    DoubleShift,
    Focused,
    LookForPackages,
    /// A package came from its Git repository, or it did not.
    Panes(panes::Message),
    Busy(bool),
    DismissNotice,
    NoticeEnds(u64),
    NoticeAction,
    KeepUnsaved,
    UpdateFound(Option<update_check::Update>),
    SessionLoaded(Option<saved_session::SavedSession>),
    ToggleMenu,
    ToggleBrightness,
    CloseMenu,
    MenuItem(menu::Item),
    Search(search_everywhere::Message),
    Tabs(editor_tabs::Message),
    Unsaved(unsaved::Answer),
    Server(server_dialog::Message),
    Escape,
    FormKey(forms::FormKey),
    Admin(admin_panel::Message),
    HouseStyle(uuid::Uuid, Result<HouseStyleText, server_dialog::Problem>),
    Support(support_bundle::Message),
    Table(table_builder::Message),
    Lift(lift_dialog::Message),
    Archive(item_archive::Message),
    Draft(draft_view::Message),
    Design(design_dialog::Message),
    Cover(cover_dialog::Message),
    Details(book_details::Message),
    Document(documents::DocumentMessage),
    ShowCheck(readiness::Check),
    ShowFound(usize),
    ShowSourceProblem(usize),
    ShowChapter(usize),
    ShowSource(PathBuf),
    Source(pdf_view::Message),
    PictureDrawn(picture_view::Drawn),
    Recognition(text_recognition::Message),
    Versions(crate::versions::Message),
    Image(image_dialog::Message),
    FileDropped(window::Id, PathBuf),
    Measure,
    PasteOther,
    NewProject(new_project::Message),
    Math(math_builder::Message),
    Vim(VimKey),
    Live(live_session::Event),
    Chat(chat_panel::Message),
    ChannelsLoaded(
        uuid::Uuid,
        Result<Vec<presswork_api::Channel>, server_dialog::Problem>,
    ),
    ChannelCreated(Result<presswork_api::Channel, server_dialog::Problem>),
    ChannelGrown(Result<presswork_api::Channel, server_dialog::Problem>),
    MemberRemoved(uuid::Uuid, uuid::Uuid, Result<(), server_dialog::Problem>),
    ChatPeople(Vec<chat_panel::Person>),
    ChatFile(chat_files::Event),
    Offline(offline_queue::Message),
    QueueSent(u64, Result<offline_queue::Sent, server_dialog::Problem>),
    FlushQueue,
    Inbox(inbox_panel::Message),
    Related(related_panel::Message),
    ProjectSearch(project_search::Message),
    Tasks(task_list::Message),
    YourTasks(your_tasks::Message),
    ShowPlan(PlanList),
    Settings(settings_dialog::Message),
    Notifications(notifications::Message),
    Books(books::Message),
    Wiki(team_wiki::Message),
    Library(library_view::Message),
    Window(window::Id, chrome::Action),
    WindowResized(window::Id, Size),
    WindowMoved(window::Id, Point),
    LayoutShown(window::Id),
    Maximized(window::Id, bool),
    WindowClosed(window::Id),
    Instance(instance::Request),
    ServerProject(server_project::Message),
}

impl App {
    pub(crate) fn new(store: LogStore) -> Self {
        let mut app = Self::with_toolchains(store, toolchain_directory());
        app.discard = files::to_trash;
        app.opener = links::Opener::SYSTEM;
        app.sessions = saved_session::system();
        app.recent = RecentProjects::load(crate::recent::recent_projects_file());
        app.beside.trusted = TrustedProjects::load(crate::trusted::trusted_projects_file());
        app.beside.drafting.closed = ClosedOffers::load(closed_offers::closed_offers_file());
        app.places = WindowPlaces::load(window_places::window_places_file());
        app.beside.reading = ReadingPlaces::load(reading_places::reading_places_file());
        app.beside.panes = Panes::load(panes::panes_file());
        app.home.rows = BookRows::load(book_rows::book_rows_file());
        app.server_folder = server_project::projects_folder();
        app.beside.unsent_texts = unsent_texts::unsent_texts_folder();
        app.appearance = Appearance::load(appearance::appearance_file());
        app.set_localizer(app.appearance.localizer());
        app.vim = app.appearance.vim().then(Vim::default);
        app.offline = OfflineQueue::load(offline_queue::offline_queue_file());
        app.log_folder = crate::logging::log_directory();
        app.check_crash();
        app.scratchpad = Scratchpad::new(scratchpad::scratchpad_file());
        app.editor = Editor::new(&app.scratchpad.text());
        app.saved = app.editor.revision();
        app.workspace = Workspace::Home;
        app.proofreader
            .set_personal_list(proofreading::personal_word_list());
        app.packages = Packages::in_typst_cache(&toolchain_panel::user_agent());
        app.beside.package_folders = PackageFolders::load(packages::package_folders_file());
        app.beside.team.root =
            team_packages::TeamSource::folder(packages::package_folders_file().as_deref());
        app.beside.git =
            git_packages::GitSource::beside(packages::package_folders_file().as_deref());
        app.use_package_folders();
        app
    }

    pub(crate) fn with_toolchains(store: LogStore, toolchains: Option<PathBuf>) -> Self {
        let editor = Editor::new(scratchpad::SAMPLE);
        Self {
            localizer: Localizer::english(),
            workspace: Workspace::default(),
            logs: LogPanel::new(store),
            toolchains: ToolchainPanel::new(toolchains, embedded_version()),
            mode: Mode::None,
            appearance: Appearance::default(),
            settings: SettingsDialog::default(),
            saved: editor.revision(),
            editor,
            compiler: Compiler::new(),
            preview: Preview::default(),
            compiled: None,
            compiled_revision: None,
            pages_analysis: None,
            page_comments: None,
            outline: OutlinePanel::default(),
            index: IndexPanel::default(),
            people: People::default(),
            tickets: TicketPanel::default(),
            history: None,
            file_panel: FilePanel::default(),
            pane: Pane::default(),
            closed_pane: None,
            room: Room::default(),
            docs_view: DocsView::default(),
            packages_view: PackagesView::default(),
            packages: None,
            file: None,
            others: BTreeMap::new(),
            removed_files: Vec::new(),
            discard: files::remove,
            opener: links::Opener::default(),
            sessions: saved_session::nowhere(),
            recent: RecentProjects::default(),
            recovery: Recovery::default(),
            search: None,
            tabs: EditorTabs::default(),
            autosave: Autosave::default(),
            scratchpad: Scratchpad::default(),
            find: FindBar::default(),
            publish: PublishView::default(),
            proofs: None,
            quality: Vec::new(),
            shown_problem: None,
            repairs: repairs::Repairs::default(),
            compiled_map: SourceMap::default(),
            compiled_files: Vec::new(),
            checks_run: 0,
            pages_map: SourceMap::default(),
            proofreader: Proofreader::default(),
            modifiers: keyboard::Modifiers::default(),
            help: Help::default(),
            commands: Vec::new(),
            edit_mode: EditMode::Change,
            project: None,
            notice: None,
            notifications: Notifications::default(),
            requests: Vec::new(),
            elsewhere: Vec::new(),
            offers: Vec::new(),
            approved: page_locks::ApprovedPages::default(),
            gap_source: None,
            main_window: window::Id::unique(),
            preview_window: None,
            beside: documents::Beside::default(),
            maximized: HashSet::new(),
            menu: None,
            pending: None,
            server_dialog: ServerDialog::default(),
            admin: None,
            support: None,
            dialogs: Dialogs::default(),
            shown: focus::Shown::default(),
            new_project: None,
            vim: None,
            log_folder: None,
            live: None,
            chat: ChatPanel::default(),
            inbox: InboxPanel::default(),
            numbers: NumberLinks::default(),
            opening_number: None,
            related: RelatedPanel::default(),
            project_search: ProjectSearch::default(),
            offline: OfflineQueue::default(),
            tasks: None,
            your_tasks: YourTasks::default(),
            books: Books::default(),
            wiki: Wiki::default(),
            plan: PlanList::default(),
            library: None,
            home: home_view::State::default(),
            server_project: None,
            server_folder: None,
            places: WindowPlaces::default(),
            #[cfg(test)]
            test_folder: None,
            reopening: reopening::Reopening::default(),
        }
    }

    pub(crate) fn open_main_window(&mut self, position: window::Position) -> Task<Message> {
        let (id, opened) = chrome::open(self.main_window_settings(position), self.scale());
        self.main_window = id;
        opened
    }

    fn detach_preview(&mut self) -> Task<Message> {
        if let Some(id) = self.preview_window {
            return window::gain_focus(id);
        }
        let settings = chrome::settings(PREVIEW_WINDOW, Controls::CURRENT);
        let (id, opened) = chrome::open(settings, self.scale());
        self.preview_window = Some(id);
        self.preview.set_detached(true);
        self.preview.keep_position();
        tracing::debug!("Preview window opened");
        opened
    }

    #[cfg(test)]
    pub(crate) fn preview_window(&self) -> Option<window::Id> {
        self.preview_window
    }

    pub(crate) fn window_closed(&mut self, id: window::Id) -> bool {
        self.maximized.remove(&id);
        if self.reader_window_closed(id) {
            return false;
        }
        if self.preview_window == Some(id) {
            self.preview_window = None;
            self.preview.set_detached(false);
            self.preview.keep_position();
            return false;
        }
        id == self.main_window
    }

    pub(crate) fn view_window(&self, id: window::Id) -> Element<'_, Message> {
        if self.preview_window == Some(id) {
            let frame = self.frame(id);
            let title = row![
                space().width(gap::S),
                text(self.window_title(id)).font(font::UI_MEDIUM)
            ];
            let content = column![
                chrome::bar(frame, &self.localizer, title),
                surface(island(self.preview_area()))
            ];
            return chrome::window(frame, content);
        }
        if let Some(window) = self.view_reader_window(id) {
            return window;
        }
        self.view()
    }

    pub(crate) fn window_title(&self, id: window::Id) -> String {
        if let Some(title) = self.reader_window_title(id) {
            return title;
        }
        if self.preview_window != Some(id) {
            return self.main_title();
        }
        match &self.project {
            Some(project) => {
                let mut args = FluentArgs::new();
                args.set("name", project.manifest().name.clone());
                self.localizer.format("preview-window-title", &args)
            }
            None => self.localizer.text("preview-window-title-scratch"),
        }
    }

    fn main_title(&self) -> String {
        let (Some(project), Some(file)) = (&self.project, &self.file) else {
            return self.title();
        };
        let mut args = FluentArgs::new();
        args.set("name", project.manifest().name.clone());
        args.set("file", files::display_path(file));
        self.localizer.format("window-title", &args)
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        self.editor.document().buffer().to_string()
    }

    pub(crate) fn window_theme(&self, _id: window::Id) -> Theme {
        self.theme()
    }

    /// The window of Linux and Windows, with its own menu.
    #[cfg(test)]
    pub(crate) fn use_own_controls(&mut self) {
        self.places.controls = Controls::Custom;
    }

    fn frame(&self, id: window::Id) -> Frame {
        Frame {
            id,
            controls: self.places.controls,
            scale: self.scale(),
            maximized: self.maximized.contains(&id),
        }
    }

    fn suggestion_map(&self, kind: presswork_text::SuggestionKind) -> SourceMap {
        removed(&self.editor, kind)
    }

    fn main_active(&self) -> bool {
        match (&self.project, &self.file) {
            (Some(project), Some(file)) => *file == project.manifest().main,
            _ => true,
        }
    }

    fn main_editor(&self) -> &Editor {
        match &self.project {
            Some(project) if !self.main_active() => self
                .others
                .get(&project.manifest().main)
                .map_or(&self.editor, |open| &open.editor),
            _ => &self.editor,
        }
    }

    /// The open files, without the main file.
    fn open_files(&self) -> impl Iterator<Item = (&PathBuf, &Editor)> {
        let main_path = self
            .project
            .as_ref()
            .map(|project| &project.manifest().main);
        let active = self
            .file
            .as_ref()
            .filter(|_| !self.main_active())
            .map(|file| (file, &self.editor));
        let others = self
            .others
            .iter()
            .filter(move |(path, _)| Some(*path) != main_path)
            .map(|(path, open)| (path, &open.editor));
        active.into_iter().chain(others)
    }

    /// The state in which the last compilation read an open file.
    fn compiled_state(&self, file: &Path) -> Option<&FileSnapshot> {
        self.compiled_files
            .iter()
            .find(|snapshot| snapshot.path == file)
    }

    fn sources(
        &self,
        kind: presswork_text::SuggestionKind,
    ) -> (Sources, SourceMap, u64, Vec<FileSnapshot>) {
        let main = self.main_editor();
        let map = removed(main, kind);
        let mut sources = Sources::from(map.text(main.document().buffer().text()));
        sources.removed.clone_from(&self.removed_files);
        let mut snapshots = Vec::new();
        for (path, editor) in self.open_files() {
            let file_map = removed(editor, kind);
            sources.files.push((
                path.clone(),
                file_map.text(editor.document().buffer().text()),
            ));
            snapshots.push(FileSnapshot {
                path: path.clone(),
                revision: editor.revision(),
                map: file_map,
            });
        }
        (sources, map, main.revision(), snapshots)
    }

    fn compile_sources(&self) -> (Sources, SourceMap, u64, Vec<FileSnapshot>) {
        self.sources(presswork_text::SuggestionKind::Deletion)
    }

    /// The text of an open file for the pages.
    fn pages_text(editor: &Editor) -> Arc<str> {
        let map = removed(editor, presswork_text::SuggestionKind::Deletion);
        map.text(editor.document().buffer().text())
    }

    fn preview_map(&self) -> SourceMap {
        self.suggestion_map(presswork_text::SuggestionKind::Deletion)
    }

    fn file_map(&self) -> SourceMap {
        self.suggestion_map(presswork_text::SuggestionKind::Insertion)
    }

    fn compile_text(&self) -> (Arc<str>, SourceMap) {
        let map = self.preview_map();
        (map.text(self.editor.document().buffer().text()), map)
    }

    fn mapped_mark(map: &SourceMap, mark: &Mark) -> Mark {
        let range = map.range_to_editor(mark.range.start.offset()..mark.range.end.offset());
        Mark {
            range: Position::new(range.start)..Position::new(range.end),
            kind: mark.kind,
        }
    }

    fn active_file(&self) -> Option<&Path> {
        if self.main_active() {
            None
        } else {
            self.file.as_deref()
        }
    }

    fn pages_map_of_active(&self) -> Cow<'_, SourceMap> {
        if self.main_active() {
            Cow::Borrowed(&self.pages_map)
        } else {
            Cow::Owned(self.preview_map())
        }
    }

    pub(crate) fn marks(&self) -> Vec<Mark> {
        let mut marks = self.diagnostic_marks();
        let map = self.pages_map_of_active();
        marks.extend(
            self.proofreader
                .marks(self.active_file(), self.editor.revision())
                .into_iter()
                .map(|mark| Self::mapped_mark(&map, &mark)),
        );
        marks.extend(self.quote_marks());
        marks.extend(self.numbers.marks());
        marks.extend(self.beside.data.marks());
        if self.find.is_open() {
            marks.extend(self.find.matches().iter().map(|found| Mark {
                range: Position::new(found.start)..Position::new(found.end),
                kind: MarkKind::Match,
            }));
        }
        if let Some(live) = &self.live {
            marks.extend(
                self.tickets
                    .open_tickets()
                    .filter_map(|ticket| live.place(&ticket.anchor))
                    .filter(|range| !range.is_empty())
                    .map(|range| Mark {
                        range,
                        kind: MarkKind::Ticket,
                    }),
            );
        }
        marks
    }

    fn detached_tickets(&self) -> Vec<uuid::Uuid> {
        let Some(live) = &self.live else {
            return Vec::new();
        };
        self.tickets
            .tickets()
            .iter()
            .filter(|ticket| !ticket.anchor.quote.is_empty())
            .filter(|ticket| {
                live.place(&ticket.anchor)
                    .is_some_and(|range| range.is_empty())
            })
            .map(|ticket| ticket.id)
            .collect()
    }

    fn history_message(&mut self, message: history_view::Message) -> Task<Message> {
        if let history_view::Message::Restore = message {
            let text = self
                .history
                .as_ref()
                .and_then(HistoryView::restored_text)
                .map(str::to_owned);
            return text.map_or_else(Task::none, |text| self.restore_as_suggestions(&text));
        }
        let connection = self.live.as_ref().map(|live| live.connection().clone());
        if let (Some(history), Some(connection)) = (&mut self.history, connection) {
            let task = history.update(message, &connection).map(Message::History);
            return Task::batch([task, self.page_work()]);
        }
        Task::none()
    }

    fn typeset_document(&self) -> Option<Arc<presswork_typst::PagedDocument>> {
        if !self.compiler.backend().is_embedded() {
            return None;
        }
        self.compiled
            .as_ref()?
            .analysis
            .as_ref()?
            .shared_document()
            .cloned()
    }

    pub(crate) fn sources_with(&self, text: &str) -> Sources {
        let mut sources = self.compile_sources().0;
        match self.active_file() {
            None => sources.main = text.into(),
            Some(file) => {
                sources.files.retain(|(path, _)| path != file);
                sources.files.push((file.to_path_buf(), text.into()));
            }
        }
        sources
    }

    fn page_work(&mut self) -> Task<Message> {
        let marks = page_compare_view::Marks::new(ui_theme::colors(&self.theme()));
        let after = self.typeset_document();
        let Some(work) = self.history.as_mut().and_then(HistoryView::page_work) else {
            return Task::none();
        };
        let task = match work {
            PageWork::Start { revision, text } => match after {
                Some(after) => page_compare_view::compile_and_compare(
                    revision,
                    self.compiler.job(self.sources_with(&text)),
                    after,
                    marks,
                ),
                None => Task::done(page_compare_view::Message::Compared(
                    revision,
                    Err(page_compare_view::Failure::Engine),
                )),
            },
            PageWork::Mark(request) => page_compare_view::mark(request, marks),
        };
        task.map(|message| Message::History(history_view::Message::Pages(message)))
    }

    fn compare_pages_again(&self) -> Task<Message> {
        let marks = page_compare_view::Marks::new(ui_theme::colors(&self.theme()));
        let (Some((revision, before, selected)), Some(after)) = (
            self.history.as_ref().and_then(HistoryView::revision_pages),
            self.typeset_document(),
        ) else {
            return Task::none();
        };
        page_compare_view::compare(revision, before, after, selected, marks)
            .map(|message| Message::History(history_view::Message::Pages(message)))
    }

    fn restore_as_suggestions(&mut self, text: &str) -> Task<Message> {
        let (current, map) = self.compile_text();
        let replacements = word_replacements(&current, text)
            .into_iter()
            .map(|(range, words)| {
                let range = map.range_to_editor(range);
                (Position::new(range.start)..Position::new(range.end), words)
            })
            .collect();
        let mode = self.edit_mode;
        self.edit_mode = EditMode::Suggest;
        self.apply_suggesting();
        let task = self.edit(presswork_editor::Action::ReplaceAll(replacements));
        self.edit_mode = mode;
        self.apply_suggesting();
        task
    }

    fn close_history(&mut self) {
        self.history = None;
        if self.pane == Pane::History {
            self.pane = Pane::Preview;
        }
    }

    fn typeset_message(&mut self, message: typeset_view::Message) -> Task<Message> {
        match message {
            typeset_view::Message::Show(index) => self.show_layout_problem(index),
            typeset_view::Message::Source(index) => self.show_layout_source(index),
            typeset_view::Message::FindRepair(index) => self.start_repair(index),
            typeset_view::Message::Repair(message) => self.repair_message(message),
            typeset_view::Message::RoomAfterItalics(on) => self.use_room_after_italics(on),
            typeset_view::Message::Copy(words) => iced::clipboard::write(words),
        }
    }

    fn ticket_message(&mut self, message: ticket_panel::Message) -> Task<Message> {
        if let ticket_panel::Message::Queued(change) = &message {
            self.queue_change(change.clone());
        }
        if let ticket_panel::Message::CorrectLater(id) = message {
            return self.correct_ticket_later(id);
        }
        if let ticket_panel::Message::Link(link) = message {
            return self.follow_link(self.tickets.organization(), link);
        }
        if let ticket_panel::Message::OpenPage(page) = message {
            return self.open_page(self.tickets.organization(), page);
        }
        if let ticket_panel::Message::OpenBacklink(link) = message {
            return self.open_ticket(link.document_id, link.project_id, link.path, link.ticket_id);
        }
        if let ticket_panel::Message::OpenElsewhere(document, ticket) = message {
            return self.open_project_ticket(document, ticket);
        }
        if matches!(message, ticket_panel::Message::Toggle)
            && !self.side_toggles(self.tickets.is_open())
        {
            return Task::none();
        }
        let Some(connection) = self.live.as_ref().map(|live| live.connection().clone()) else {
            return Task::none();
        };
        let select = match &message {
            ticket_panel::Message::Start => return self.start_ticket(),
            ticket_panel::Message::Select(id) => self
                .tickets
                .ticket(*id)
                .zip(self.live.as_ref())
                .and_then(|(ticket, live)| live.place(&ticket.anchor))
                .filter(|range| !range.is_empty()),
            _ => None,
        };
        let loads = matches!(message, ticket_panel::Message::Loaded(_));
        let task = self
            .tickets
            .update(message, &connection)
            .map(Message::Tickets);
        if loads {
            return Task::batch([task, self.show_ticket_text()]);
        }
        match select {
            Some(range) => Task::batch([task, self.show_commented(&range)]),
            None => task,
        }
    }

    fn diagnostic_marks(&self) -> Vec<Mark> {
        let Some(output) = &self.compiled else {
            return Vec::new();
        };
        let main = self.main_active();
        let (revision, map) = if main {
            (self.compiled_revision, &self.compiled_map)
        } else {
            match self
                .file
                .as_deref()
                .and_then(|file| self.compiled_state(file))
            {
                Some(snapshot) => (Some(snapshot.revision), &snapshot.map),
                None => return Vec::new(),
            }
        };
        if revision != Some(self.editor.revision()) {
            return Vec::new();
        }
        output
            .diagnostics
            .iter()
            .filter_map(|diagnostic| {
                let range = match &diagnostic.source {
                    Some(SourceRange::Main(range)) if main => range.clone(),
                    Some(SourceRange::File(path, range))
                        if !main && self.file.as_ref() == Some(path) =>
                    {
                        range.clone()
                    }
                    _ => return None,
                };
                let range = map.range_to_editor(range);
                Some(Mark {
                    range: Position::new(range.start)..Position::new(range.end),
                    kind: match diagnostic.severity {
                        Severity::Error => MarkKind::Error,
                        Severity::Warning => MarkKind::Warning,
                    },
                })
            })
            .collect()
    }

    fn show_problem(&mut self) {
        let Some(source) = self
            .compiled
            .as_ref()
            .and_then(|output| {
                output
                    .diagnostics
                    .iter()
                    .find(|diagnostic| diagnostic.severity == Severity::Error)
            })
            .and_then(|diagnostic| diagnostic.source.clone())
        else {
            return;
        };
        let (file, start) = match source {
            SourceRange::Main(range) => (None, range.start),
            SourceRange::File(path, range) => (Some(path), range.start),
        };
        if !self.open_source(file.as_deref()) {
            return;
        }
        let map = if file.is_none() {
            self.compiled_map.clone()
        } else {
            self.preview_map()
        };
        self.move_cursor(map.to_editor(start, true));
    }

    fn open_recent(&mut self, folder: PathBuf) -> Task<Message> {
        if folder.is_dir() {
            return self.update(Message::FolderPicked(Some(folder)));
        }
        self.notice = Some(self.missing_folder(&folder));
        Task::none()
    }

    fn missing_folder(&self, folder: &Path) -> String {
        let mut args = FluentArgs::new();
        args.set("folder", files::folder_text(folder));
        self.localizer.format("home-folder-missing", &args)
    }

    pub(crate) fn open_at_start(&mut self, start: Start) -> Task<Message> {
        match &start {
            Start::Folder(root) if self.shows_project(root) => return Task::none(),
            Start::File { root, file } if self.shows_project(root) => return self.show_file(file),
            _ => {}
        }
        let mut args = FluentArgs::new();
        let id = match start {
            Start::Folder(root) => return self.open_project(&root),
            Start::File { root, file } => {
                let task = self.open_project(&root);
                if self.shows_project(&root) {
                    self.open_file(&file);
                }
                return task;
            }
            Start::NoProject(file) => {
                args.set("file", file.display().to_string());
                "start-no-project"
            }
            Start::Missing(path) => {
                args.set("path", path.display().to_string());
                "start-missing"
            }
        };
        self.notice = Some(self.localizer.format(id, &args));
        self.request_compile()
    }

    pub(crate) fn open_link(&mut self, text: &str) -> Task<Message> {
        match InviteLink::parse(text) {
            Some(link) => self.server_dialog.open_link(link),
            None => self.notice = Some(self.localizer.text("start-link-not-valid")),
        }
        Task::none()
    }

    fn instance_request(&mut self, request: instance::Request) -> Task<Message> {
        let focus = window::gain_focus(self.main_window);
        let path = match request {
            instance::Request::Show => return focus,
            instance::Request::Link(text) => return Task::batch([focus, self.open_link(&text)]),
            instance::Request::Open(path) => path,
        };
        let opened = match crate::start::target(&path, Path::new("")) {
            start @ (Start::Folder(_) | Start::File { .. }) if !self.shows_start(&start) => {
                self.after_question(Pending::Start(start))
            }
            start => self.open_at_start(start),
        };
        Task::batch([focus, opened])
    }

    fn shows_start(&self, start: &Start) -> bool {
        matches!(start, Start::Folder(root) | Start::File { root, .. } if self.shows_project(root))
    }

    fn shows_project(&self, root: &Path) -> bool {
        self.holds().iter().any(|held| held.is_project(root))
    }

    fn show_file(&mut self, file: &Path) -> Task<Message> {
        let shown = self.select_workspace(Workspace::Write);
        if self.open_file(file) {
            Task::batch([shown, self.compile_opened(), operation::focus(EDITOR)])
        } else {
            shown
        }
    }

    fn open_folder(&self) -> Task<Message> {
        let title = self.localizer.text("open-folder-title");
        files::pick_folder(self.main_window, title, self.projects_folder())
            .map(Message::FolderPicked)
    }

    /// The folder that contains the open project, or the newest project of this computer.
    fn projects_folder(&self) -> Option<PathBuf> {
        let open = self
            .project
            .as_ref()
            .filter(|_| self.server_project.is_none())
            .map(Project::root);
        let newest = self.recent.projects().first();
        let project = open.or_else(|| newest.map(|recent| recent.folder.as_path()))?;
        project.parent().map(Path::to_path_buf)
    }

    fn folder_picked(&mut self, root: PathBuf) -> Task<Message> {
        self.after_question(Pending::Project(root))
    }

    pub(crate) fn check_crash(&mut self) {
        if let Some(folder) = &self.log_folder
            && crate::crash::take_marker(folder)
        {
            let text = self.localizer.text("crash-notice");
            self.offer(text, NoticeAction::SupportBundle);
        }
    }

    pub(crate) fn check_for_update() -> Task<Message> {
        if !update_check::is_on(std::env::var(update_check::SETTING).ok().as_deref()) {
            return Task::none();
        }
        let current =
            Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_else(|_| Version::new(0, 0, 0));
        Task::perform(
            update_check::check(
                update_check::RELEASES.to_owned(),
                toolchain_panel::user_agent(),
                current,
            ),
            Message::UpdateFound,
        )
    }

    fn update_found(&mut self, update: Option<update_check::Update>) {
        let Some(update) = update else { return };
        tracing::info!(version = %update.version, "A new release of Presswork is available");
        if self.shown_notice().is_some() {
            return;
        }
        let mut args = FluentArgs::new();
        args.set("version", update.version.to_string());
        let text = self.localizer.format("update-available", &args);
        self.offer(text, NoticeAction::OpenPage(update.page));
    }

    fn adopt_project(&mut self, root: &Path) -> Task<Message> {
        if let Err(error) = Project::adopt(root) {
            tracing::warn!(%error, "The folder did not become a project");
            self.notice = Some(files::error_text(&self.localizer, &error, root));
            return Task::none();
        }
        tracing::info!(root = %root.display(), "Folder made a project");
        self.open_project(root)
    }

    fn install_project(&mut self, project: Project, editor: Editor) -> Option<String> {
        let root = project.root().to_path_buf();
        let main = project.manifest().main.clone();
        self.close_project(editor);
        self.file = Some(main.clone());
        self.file_panel.set_folds(self.places.folds(&root));
        let style_error = self.proofreader.read_project(&root);
        self.project = Some(project);
        let backend = self.backend();
        self.compiler.open(&root, &main, backend);
        self.load_approved_pages(&root);
        self.find_tests();
        self.find_cover();
        style_error.map(|error| proofreading::style_error_text(&self.localizer, &error))
    }

    fn open_project(&mut self, root: &Path) -> Task<Message> {
        if self.open_elsewhere(root) {
            return Task::none();
        }
        self.leave_offers();
        match files::open(root) {
            Ok(opened) => {
                tracing::info!(root = %root.display(), "Project opened");
                if let Some(live) = &mut self.live {
                    live.close_documents();
                }
                self.tickets.close_document();
                self.numbers.set_organization(None);
                self.close_history();
                self.tasks = None;
                self.proofs = None;
                self.library = None;
                let root = opened.project.root().to_path_buf();
                self.recent.add(&opened.project.manifest().name, &root);
                let main = opened.project.manifest().main.clone();
                let (editor, suggestions_notice) = self.restored_editor(&root, &main, &opened.text);
                let style_notice = self.install_project(opened.project, editor);
                let place = self.restore_place(&root);
                self.restore_unsaved(&root);
                self.notice = suggestions_notice.or(style_notice);
                Task::batch([place, self.request_compile()])
            }
            Err(error) => {
                tracing::warn!(%error, "The folder did not open as a project");
                let candidate = matches!(error, ProjectError::NoManifest(_))
                    .then(|| Project::main_candidate(root))
                    .flatten();
                if let Some(main) = candidate {
                    let mut args = FluentArgs::new();
                    args.set("main", files::display_path(&main));
                    let text = self.localizer.format("project-adopt", &args);
                    self.offer(text, NoticeAction::Adopt(root.to_path_buf()));
                    return Task::none();
                }
                if !root.is_dir() {
                    self.notice = Some(self.missing_folder(root));
                    return Task::none();
                }
                let text = files::error_text(&self.localizer, &error, root);
                match error {
                    ProjectError::NoManifest(_) => {
                        self.offer(text, NoticeAction::MakeProject(root.to_path_buf()));
                    }
                    ProjectError::InvalidManifest(_) => {
                        let manifest = root.join(presswork_project::MANIFEST);
                        self.offer(text, NoticeAction::OpenManifest(manifest));
                    }
                    _ => self.notice = Some(text),
                }
                Task::none()
            }
        }
    }

    fn restore_unsaved(&mut self, root: &Path) {
        self.recovery = Recovery::default();
        let mut names = Vec::new();
        for unsaved in recovery::load(root) {
            let is_saved = unsaved.suggestions.is_empty()
                && files::read_text(&root.join(&unsaved.file))
                    .is_ok_and(|text| *text == *unsaved.text);
            if is_saved {
                continue;
            }
            names.push(files::display_path(&unsaved.file));
            let editor = Editor::with_suggestions(&unsaved.text, unsaved.suggestions);
            if self.file.as_ref() == Some(&unsaved.file) {
                self.editor = editor;
                self.saved = u64::MAX;
            } else {
                let saved = u64::MAX;
                self.others.insert(unsaved.file, OpenFile { editor, saved });
            }
        }
        if names.is_empty() {
            self.recovery.forget(root);
            return;
        }
        tracing::info!(files = names.len(), "Unsaved text came back");
        self.apply_suggesting();
        self.keep_unsaved();
        let mut args = FluentArgs::new();
        args.set("files", names.join(", "));
        let text = self.localizer.format("recovery-notice", &args);
        self.offer(text, NoticeAction::UseSaved);
    }

    fn keep_unsaved(&mut self) -> bool {
        if self.server_project.is_some() {
            self.keep_server_files();
            return true;
        }
        self.with_unsaved(Recovery::keep).unwrap_or(true)
    }

    fn with_unsaved<T>(
        &mut self,
        keep: impl FnOnce(&mut Recovery, &Path, &[(&Path, &Editor)]) -> T,
    ) -> Option<T> {
        let project = self.project.as_ref()?;
        let mut files: Vec<(&Path, &Editor)> = self
            .others
            .iter()
            .filter(|(_, open)| open.editor.revision() != open.saved)
            .map(|(path, open)| (path.as_path(), &open.editor))
            .collect();
        if self.editor.revision() != self.saved
            && let Some(file) = &self.file
        {
            files.push((file, &self.editor));
        }
        for (file, editor) in &files {
            self.autosave.meet(editor, &project.root().join(file));
        }
        Some(keep(&mut self.recovery, project.root(), &files))
    }

    fn keep_edit(&mut self) {
        let edited = self.recovery.sees_edit(&self.editor);
        if edited && self.server_project.is_none() {
            self.with_unsaved(Recovery::keep_soon);
        }
    }

    fn unsaved_tick(&mut self, now: Instant) {
        if !self.saves_itself() {
            self.keep_unsaved();
            return;
        }
        let versions = self
            .unsaved_editors()
            .map(|editor| (editor.id(), editor.revision()))
            .collect();
        match self.autosave.tick(versions, now) {
            autosave::Step::Wait => {}
            autosave::Step::Keep => {
                self.keep_unsaved();
            }
            autosave::Step::Save => self.save_by_itself(false),
        }
    }

    fn unsaved_editors(&self) -> impl Iterator<Item = &Editor> {
        let active = self.file.is_some().then_some((&self.editor, self.saved));
        self.others
            .values()
            .map(|open| (&open.editor, open.saved))
            .chain(active)
            .filter(|(editor, saved)| editor.revision() != *saved)
            .map(|(editor, _)| editor)
    }

    fn saves_itself(&self) -> bool {
        self.appearance.autosave()
            && self.project.is_some()
            && self.server_project.is_none()
            && self.pending.is_none()
            && !(self.offers_saved_files() && self.has_recovered_text())
    }

    fn ask_about_recovered_text(&mut self) {
        let mut names: Vec<String> = self
            .others
            .iter()
            .map(|(file, open)| (file.as_path(), open.saved))
            .chain(self.file.as_deref().map(|file| (file, self.saved)))
            .filter(|(_, saved)| *saved == u64::MAX)
            .map(|(file, _)| files::display_path(file))
            .collect();
        names.sort_unstable();
        let mut args = FluentArgs::new();
        args.set("files", names.join(", "));
        let text = self.localizer.format("recovery-delete-question", &args);
        self.offers.pop();
        self.offer(text, NoticeAction::DeleteRecovered);
    }

    fn has_recovered_text(&self) -> bool {
        self.saved == u64::MAX || self.others.values().any(|open| open.saved == u64::MAX)
    }

    fn opens_again(&self, pending: &Pending) -> bool {
        match (pending, &self.project) {
            (Pending::Project(root), Some(project)) => root == project.root(),
            _ => false,
        }
    }

    fn marked_files(&self) -> Vec<PathBuf> {
        let mut changed = self.changed_files();
        if self.saves_itself() {
            changed.retain(|path| {
                let editor = if self.file.as_ref() == Some(path) {
                    Some(&self.editor)
                } else {
                    self.others.get(path).map(|open| &open.editor)
                };
                editor.is_some_and(|editor| self.autosave.is_held(editor))
            });
        }
        changed
    }

    fn save_before_leaving(&mut self, root: &Path) {
        if self
            .file
            .as_ref()
            .is_some_and(|file| root.join(file).is_file())
        {
            self.save_by_itself(false);
        }
    }

    fn save_by_itself(&mut self, again: bool) {
        if !self.saves_itself() {
            return;
        }
        let Some(root) = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf())
        else {
            return;
        };
        let kept = self.keep_unsaved();
        let mut open: Vec<(&Path, &Editor, &mut u64)> = self
            .others
            .iter_mut()
            .map(|(path, open)| (path.as_path(), &open.editor, &mut open.saved))
            .collect();
        if let Some(file) = &self.file {
            open.push((file.as_path(), &self.editor, &mut self.saved));
        }
        let ids: Vec<u64> = open.iter().map(|(_, editor, _)| editor.id()).collect();
        self.autosave.keep_only(&ids);
        let (mut problem, mut outside, mut gone) = (None, false, None);
        for (file, editor, saved) in open {
            if editor.revision() == *saved || !self.autosave.may_save(editor, again) {
                continue;
            }
            let path = root.join(file);
            let disk = self.autosave.compare(editor, &path);
            if disk == autosave::Disk::Changed {
                if self.autosave.stop(editor) {
                    tracing::warn!(path = %path.display(), "Another program changed the file");
                    if path.exists() {
                        outside = true;
                    } else {
                        gone = Some(file.to_path_buf());
                    }
                }
                continue;
            }
            let written = if kept && disk == autosave::Disk::Same {
                write_file(&root, file, editor).inspect_err(|_| self.autosave.look(editor, &path))
            } else {
                Err(SaveError::new(file, self.recovery.problem()))
            };
            match written {
                Ok(()) => {
                    *saved = editor.revision();
                    self.autosave.wrote(editor);
                }
                Err(error) => {
                    if self.autosave.fail(editor) {
                        problem = Some(error.text(&self.localizer));
                    }
                }
            }
        }
        self.settle_offers();
        if outside {
            self.offer_disk();
        }
        self.tell_save(problem.or_else(|| gone.map(|file| self.gone_notice(&file))));
        self.keep_unsaved();
    }

    fn restored_editor(
        &mut self,
        root: &Path,
        main: &Path,
        text: &str,
    ) -> (Editor, Option<String>) {
        let (editor, notice) = self.read_editor(root, main, text);
        self.autosave.read(&editor, text);
        (editor, notice)
    }

    fn read_editor(&self, root: &Path, main: &Path, text: &str) -> (Editor, Option<String>) {
        let mut args = FluentArgs::new();
        args.set("file", main.display().to_string());
        match sidecar::load(root, main, text) {
            Ok(sidecar::Loaded::Restored { text, suggestions }) => {
                (Editor::with_suggestions(&text, suggestions), None)
            }
            Ok(sidecar::Loaded::Nothing) => (Editor::new(text), None),
            Ok(sidecar::Loaded::Moved(path)) => {
                tracing::warn!(path = %path.display(), "The suggestions did not agree with the file");
                args.set("path", path.display().to_string());
                (
                    Editor::new(text),
                    Some(self.localizer.format("suggestions-moved", &args)),
                )
            }
            Err(error) => {
                tracing::warn!(%error, "The suggestions were not read");
                args.set("error", error.to_string());
                (
                    Editor::new(text),
                    Some(self.localizer.format("suggestions-read-error", &args)),
                )
            }
        }
    }

    fn open_scratchpad(&mut self) -> Task<Message> {
        if self.scratchpad_elsewhere() {
            return Task::none();
        }
        tracing::info!("Scratchpad opened");
        if let Some(live) = &mut self.live {
            live.close_documents();
        }
        self.tickets.close_document();
        self.close_history();
        self.tasks = None;
        self.proofs = None;
        self.library = None;
        self.leave_project(Editor::new(&self.scratchpad.text()));
        self.request_compile()
    }

    fn leave_project(&mut self, editor: Editor) {
        self.close_project(editor);
        self.compiler.scratch();
        self.leave_offers();
        self.numbers.set_organization(None);
    }

    /// Removes everything that belongs to the open project, before a different project or the
    /// scratchpad opens.
    fn close_project(&mut self, editor: Editor) {
        self.keep_place();
        self.project = None;
        self.server_project = None;
        self.editor = editor;
        self.file = None;
        self.others.clear();
        self.tabs.clear();
        self.removed_files.clear();
        self.file_panel.cancel();
        self.file_panel.unselect();
        self.apply_suggesting();
        self.saved = self.editor.revision();
        self.reopening = reopening::Reopening::default();
        self.proofreader.close_project();
        self.approved = page_locks::ApprovedPages::default();
        self.gap_source = None;
        self.clear_pages();
        self.publish.clear();
        self.beside.source = None;
        self.beside.picture = None;
        self.beside.waiting = page_tests::WaitingExports::default();
        self.beside.tests.close_project();
        self.beside.cover.close_project();
        self.beside.shops = crate::shop_panel::ShopPanel::default();
        self.close_draft();
        self.logs.close_project();
        self.notice = None;
        self.workspace = Workspace::Write;
    }

    fn file_message(&mut self, message: file_panel::Message) -> Task<Message> {
        match message {
            file_panel::Message::Toggle => {
                if self.side_toggles(self.file_panel.is_open()) {
                    self.file_panel.toggle();
                }
            }
            file_panel::Message::Open(path) => {
                let is_pdf = path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
                if is_pdf {
                    self.file_panel.select(path.clone());
                    return self.open_pdf(&path);
                }
                if image_dialog::is_photo(&path) {
                    self.file_panel.select(path.clone());
                    return self.open_picture(&path);
                }
                let is_active = self.file.as_deref() == Some(path.as_path());
                if self.open_file(&path) {
                    let place = if is_active {
                        Task::none()
                    } else {
                        self.show_file_in_preview()
                    };
                    let compile = self.compile_opened();
                    return Task::batch([compile, operation::focus(EDITOR), place]);
                }
            }
            file_panel::Message::Fold(folder) => self.fold(&folder),
            file_panel::Message::New => {
                let folder = self.file.as_deref().and_then(Path::parent);
                let folder = folder.map_or_else(PathBuf::new, Path::to_path_buf);
                return self.start_file_in(&folder);
            }
            file_panel::Message::NewIn(folder) => return self.start_file_in(&folder),
            file_panel::Message::CopyPath(path) => return tabs::copy_path(&path),
            file_panel::Message::ShowFolder(path) => self.show_folder(&path),
            file_panel::Message::Add => {
                let folder = self.file.as_deref().and_then(Path::parent);
                return self.pick_files(folder.map_or_else(PathBuf::new, Path::to_path_buf));
            }
            file_panel::Message::Rename(path) => {
                if !self.is_fixed(&path) {
                    let name = files::display_path(&path);
                    self.file_panel
                        .start(file_panel::Editing::Rename(path), name);
                    return operation::focus(file_panel::NAME_INPUT);
                }
            }
            file_panel::Message::Delete(path) => {
                if !self.is_fixed(&path) {
                    self.file_panel.ask_delete(path);
                }
            }
            file_panel::Message::Name(name) => self.file_panel.set_name(name),
            file_panel::Message::Submit => return self.submit_file_name(),
            file_panel::Message::ConfirmDelete => {
                if let Some(path) = self.file_panel.take_deleting() {
                    return self.delete_file(&path);
                }
            }
            file_panel::Message::Cancel => self.file_panel.cancel(),
        }
        Task::none()
    }

    fn show_pane(&mut self, pane: Pane) -> Task<Message> {
        if !self.shows_pane(pane) {
            self.preview.keep_position();
        }
        self.pane = pane;
        self.closed_pane = None;
        if pane != Pane::Source {
            self.file_panel.unselect();
        }
        if self.room == Room::NarrowWithSide {
            self.room = Room::NarrowWithPane;
        }
        let workspace = self.select_workspace(Workspace::Write);
        let shown = match pane {
            Pane::Preview | Pane::Docs | Pane::History | Pane::Source => Task::none(),
            Pane::Packages => self.open_packages(),
        };
        Task::batch([workspace, shown])
    }

    fn shows_pane(&self, pane: Pane) -> bool {
        self.pane == pane
            && self.closed_pane != Some(pane)
            && self.window_of_pane(pane).is_none()
            && self.room.shows_pane(self.has_side_panel())
    }

    fn has_side_panel(&self) -> bool {
        self.tickets.is_open()
            || (self.beside.corrections.is_open() && self.project.is_some())
            || self.outline.is_open()
            || (self.index.is_open() && self.project.is_some())
            || (self.related.is_open() && self.tickets.document().is_some())
            || (self.project.is_some()
                && (self.file_panel.is_open() || self.project_search.is_open()))
    }

    fn side_toggles(&mut self, open: bool) -> bool {
        if self.room.shows_side() {
            return true;
        }
        self.room = Room::NarrowWithSide;
        !open
    }

    fn toggle_pane(&mut self, pane: Pane) -> Task<Message> {
        if let Some(id) = self.window_of_pane(pane) {
            return window::gain_focus(id);
        }
        if !self.shows_pane(pane) {
            return self.open_pane(pane);
        }
        self.preview.keep_position();
        self.closed_pane = Some(pane);
        Task::none()
    }

    fn open_pane(&mut self, pane: Pane) -> Task<Message> {
        let shown = self.show_pane(pane);
        let search = match pane {
            Pane::Preview | Pane::History | Pane::Source => return shown,
            Pane::Docs => docs_view::SEARCH_INPUT,
            Pane::Packages => packages_view::SEARCH_INPUT,
        };
        Task::batch([shown, operation::focus(search)])
    }

    fn docs_message(&mut self, message: docs_view::Message) -> Task<Message> {
        if let Some(docs_view::Request::Open(url)) = self.docs_view.update(message) {
            links::open(&url);
        }
        self.docs_view.render().map(Message::Docs)
    }

    fn insert_line(&mut self, line: &str) -> Task<Message> {
        let buffer = self.editor.document().buffer();
        let cursor = buffer.line_column(self.cursor(), Unit::Byte);
        let start = buffer.position(
            presswork_text::LineColumn {
                line: cursor.line,
                column: 0,
            },
            Unit::Byte,
        );
        Task::batch([
            self.edit(presswork_editor::Action::MoveTo {
                position: start,
                extend: false,
                goal: None,
            }),
            self.edit(presswork_editor::Action::Insert(format!("{line}\n"))),
            operation::focus(EDITOR),
        ])
    }

    fn is_fixed(&self, path: &Path) -> bool {
        self.project
            .as_ref()
            .is_none_or(|project| file_panel::is_fixed(path, &project.manifest().main))
    }

    fn submit_file_name(&mut self) -> Task<Message> {
        let Some(root) = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf())
        else {
            return Task::none();
        };
        let Some((editing, name)) = self
            .file_panel
            .editing()
            .map(|(editing, name)| (editing.clone(), name.trim().to_owned()))
        else {
            return Task::none();
        };
        if name.is_empty() {
            self.file_panel.cancel();
            return Task::none();
        }
        self.follow_disk();
        let result = files::project_path(&name).and_then(|path| {
            match &editing {
                file_panel::Editing::New => files::make_file(&root, &path),
                file_panel::Editing::Rename(old) if *old == path => Ok(()),
                file_panel::Editing::Rename(old) => files::rename_file(&root, old, &path),
            }
            .map(|()| path)
        });
        let path = match result {
            Ok(path) => path,
            Err(error) => {
                tracing::info!(?error, "The file name was not used");
                self.file_panel
                    .fail(files::file_error_text(&self.localizer, error, &name));
                return Task::none();
            }
        };
        self.file_panel.cancel();
        self.refresh_files();
        let shared = match editing {
            file_panel::Editing::New => {
                tracing::info!(path = %path.display(), "File made");
                let made = self.make_on_server(&path);
                self.open_file(&path);
                made
            }
            file_panel::Editing::Rename(old) if old != path => {
                let renamed = self.rename_on_server(&old, &path);
                self.renamed(&old, &path);
                renamed
            }
            file_panel::Editing::Rename(_) => Task::none(),
        };
        Task::batch([shared, self.request_compile(), operation::focus(EDITOR)])
    }

    fn renamed(&mut self, old: &Path, new: &Path) {
        tracing::info!(old = %old.display(), new = %new.display(), "File renamed");
        self.move_open_file(old, new);
        self.change_paths(old, new);
    }

    fn move_open_file(&mut self, old: &Path, new: &Path) {
        if self.file.as_deref() == Some(old) {
            self.file = Some(new.to_path_buf());
        } else if let Some(open) = self.others.remove(old) {
            self.others.insert(new.to_path_buf(), open);
        }
        if self.file_panel.selected() == Some(old) {
            self.file_panel.select(new.to_path_buf());
        }
        self.removed_files.push(old.to_path_buf());
    }

    fn change_paths(&mut self, old: &Path, new: &Path) {
        let Some(project) = &self.project else {
            return;
        };
        let root = project.root().to_path_buf();
        let sources: Vec<PathBuf> = project
            .files()
            .iter()
            .filter(|file| file.extension().is_some_and(|extension| extension == "typ"))
            .cloned()
            .collect();
        let mut changed = 0_usize;
        let mut problem = None;
        for file in &sources {
            let change = PathChange {
                root: &root,
                file,
                before: if file == new { old } else { file },
                old,
                new,
            };
            let (done, notice) = self.change_paths_in(&change);
            changed += usize::from(done);
            problem = notice.or(problem);
        }
        if changed > 0 {
            tracing::info!(changed, "Paths changed after a rename");
        }
        if problem.is_some() {
            self.notice = problem;
        } else if changed > 0 {
            let mut args = FluentArgs::new();
            args.set("count", changed);
            self.report(self.localizer.format("files-paths-changed", &args));
        }
    }

    fn change_paths_in(&mut self, change: &PathChange<'_>) -> (bool, Option<String>) {
        let open = if self.file.as_deref() == Some(change.file) {
            Some((&mut self.editor, &mut self.saved))
        } else {
            self.others
                .get_mut(change.file)
                .map(|open| (&mut open.editor, &mut open.saved))
        };
        if let Some((editor, saved)) = open {
            let replaced = change_editor_paths(change, editor, saved, &self.localizer);
            self.autosave.follow(editor, *saved);
            if let Some(changes) = &replaced.changes {
                self.share_in(change.file, changes);
            }
            return (replaced.done, replaced.problem);
        }
        let Ok(text) = files::read_text(&change.root.join(change.file)) else {
            return (false, None);
        };
        if sidecar::path(change.root, change.file).is_file() {
            let (mut editor, notice) = self.restored_editor(change.root, change.file, &text);
            let mut saved = editor.revision();
            let replaced = change_editor_paths(change, &mut editor, &mut saved, &self.localizer);
            return (replaced.done, replaced.problem.or(notice));
        }
        let edits = presswork_typst::renamed_paths(&text, change.before, change.old, change.new);
        if edits.is_empty() {
            return (false, None);
        }
        let mut text = text;
        for (range, literal) in edits.into_iter().rev() {
            text.replace_range(range, &literal);
        }
        match write_whole(&change.root.join(change.file), text) {
            Ok(()) => (true, None),
            Err(error) => {
                tracing::error!(%error, path = %change.file.display(), "The paths did not change");
                let failure = SaveError::new(change.file, error);
                (false, Some(failure.text(&self.localizer)))
            }
        }
    }

    fn delete_file(&mut self, path: &Path) -> Task<Message> {
        let Some((root, main)) = self.project.as_ref().map(|project| {
            (
                project.root().to_path_buf(),
                project.manifest().main.clone(),
            )
        }) else {
            return Task::none();
        };
        if let Err(error) = files::delete_file(&root, path, self.discard) {
            tracing::warn!(path = %path.display(), "The file was not deleted");
            let file = files::display_path(path);
            self.notice = Some(files::file_error_text(&self.localizer, error, &file));
            return Task::none();
        }
        tracing::info!(path = %path.display(), "File deleted");
        if self.file_panel.selected() == Some(path) {
            self.file_panel.unselect();
        }
        if self.file.as_deref() == Some(path) {
            self.open_file(&main);
        }
        self.others.remove(path);
        self.removed_files.push(path.to_path_buf());
        self.refresh_files();
        let shared = self.delete_on_server(path);
        Task::batch([shared, self.request_compile()])
    }

    fn refresh_files(&mut self) {
        self.project_search.search_again();
        if let Some(project) = &mut self.project
            && let Err(error) = project.refresh_files()
        {
            tracing::warn!(%error, "The file list was not read again");
        }
        self.find_sources();
        self.find_tests();
        self.find_cover();
        self.beside.data.expire();
    }

    fn open_file(&mut self, path: &Path) -> bool {
        let Some(root) = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf())
        else {
            return false;
        };
        if self.file.as_deref() == Some(path) {
            self.file_panel.unselect();
            return true;
        }
        self.save_before_leaving(&root);
        let next = match self.others.remove(path) {
            Some(open) => open,
            None => match files::read_text(&root.join(path)) {
                Ok(text) => {
                    let (editor, notice) = self.restored_editor(&root, path, &text);
                    if notice.is_some() {
                        self.notice = notice;
                    }
                    self.approved.opened(OpenText::of(path, &editor));
                    OpenFile {
                        saved: editor.revision(),
                        editor,
                    }
                }
                Err(files::ReadError::NotText) => {
                    self.file_panel.select(path.to_path_buf());
                    if presswork_api::is_text_file(path) {
                        let mut args = FluentArgs::new();
                        args.set("file", files::display_path(path));
                        self.notice = Some(self.localizer.format("files-not-text", &args));
                    }
                    return false;
                }
                Err(files::ReadError::Io) => {
                    tracing::warn!(path = %path.display(), "The file did not open");
                    let mut args = FluentArgs::new();
                    args.set("file", files::display_path(path));
                    self.notice = Some(self.localizer.format("files-read-error", &args));
                    return false;
                }
            },
        };
        self.file_panel.unselect();
        let previous = OpenFile {
            editor: std::mem::replace(&mut self.editor, next.editor),
            saved: std::mem::replace(&mut self.saved, next.saved),
        };
        if let Some(old) = self.file.replace(path.to_path_buf()) {
            self.tabs.add(&old);
            self.others.insert(old, previous);
        }
        self.tabs.add(path);
        self.apply_suggesting();
        self.help = Help::default();
        true
    }

    fn open_source(&mut self, file: Option<&Path>) -> bool {
        match file {
            Some(path) => {
                let opened = self.open_file(path);
                if !opened && self.project.is_none() {
                    self.other_file_notice(path);
                }
                opened
            }
            None => match self
                .project
                .as_ref()
                .map(|project| project.manifest().main.clone())
            {
                Some(main) => self.open_file(&main),
                None => true,
            },
        }
    }

    fn toggle_suggesting(&mut self) {
        self.edit_mode = match self.edit_mode {
            EditMode::Change => EditMode::Suggest,
            EditMode::Suggest => EditMode::Change,
        };
        self.apply_suggesting();
    }

    fn apply_suggesting(&mut self) {
        let suggesting = self.edit_mode == EditMode::Suggest;
        let author = suggesting.then(|| {
            let account = self
                .live
                .as_ref()
                .map(|live| live.connection().user_name.as_str());
            author_name(account, |name| std::env::var(name).ok())
        });
        self.editor.set_suggesting(author);
    }

    fn clear_pages(&mut self) {
        self.preview = Preview::default();
        self.compiled = None;
        self.compiler.compiled_in = None;
        self.compiled_revision = None;
        self.pages_analysis = None;
        self.outline.set_analysis(None);
        self.show_index();
        self.quality.clear();
        self.beside.words.set_document(None);
        self.shown_problem = None;
        self.repairs.search = None;
        self.compiled_map = SourceMap::default();
        self.compiled_files.clear();
        self.pages_map = SourceMap::default();
    }

    fn load_library(&mut self) -> Task<Message> {
        if self.library.is_none() && self.live.is_some() {
            self.library = self
                .server_dialog
                .first_organization()
                .map(|(id, name)| LibraryView::new(id, name));
        }
        match (&mut self.library, &self.live) {
            (Some(library), Some(live)) => library.load(live.connection()).map(Message::Library),
            _ => Task::none(),
        }
    }

    fn library_message(&mut self, message: library_view::Message) -> Task<Message> {
        if let Some(library) = &mut self.library {
            library.set_dictionaries(self.proofreader.dictionaries());
        }
        if let library_view::Message::Gone = &message {
            return self.tell("library-source-gone");
        }
        if let library_view::Message::Cite(hit) = &message {
            return self.cite(&format!("@{}[p. {}]", hit.key, hit.label));
        }
        if let library_view::Message::Reader(_, pdf_view::Message::Cite) = &message {
            let citation = self.library.as_ref().and_then(LibraryView::reader_citation);
            return citation.map_or_else(Task::none, |citation| self.cite(&citation));
        }
        if let library_view::Message::Reader(
            _,
            pdf_view::Message::Notes(pdf_notes::Message::Cite(note)),
        ) = &message
        {
            let citation = self
                .library
                .as_ref()
                .and_then(|library| library.note_citation(*note));
            return citation.map_or_else(Task::none, |citation| self.cite(&citation));
        }
        if let library_view::Message::Reader(_, message) = &message {
            match message {
                pdf_view::Message::OpenAddress(address) => {
                    (self.opener.link)(address);
                    return Task::none();
                }
                pdf_view::Message::Insert => return self.insert_from_source(Reader::Library),
                pdf_view::Message::Lift => return self.start_lift(Reader::Library),
                pdf_view::Message::Dictionaries => return self.open_dictionaries(),
                pdf_view::Message::Lifted(cutout) => {
                    return self.open_lift(Reader::Library, Arc::clone(cutout));
                }
                pdf_view::Message::Show(spot) => return self.move_reader(Reader::Library, *spot),
                pdf_view::Message::Close if self.pane == Pane::Source => {
                    self.pane = Pane::Preview;
                }
                _ => {}
            }
        }
        if let library_view::Message::CiteWork(key) = &message {
            return self.cite(&format!("@{key}"));
        }
        if let library_view::Message::Quotations(message) = message {
            return self.quotation_message(message);
        }
        let shows_quotations = matches!(
            message,
            library_view::Message::Show(library_view::Part::Quotations)
        );
        let works_changed = matches!(
            message,
            library_view::Message::Loaded(Ok(_))
                | library_view::Message::Uploaded(Ok(_))
                | library_view::Message::Changed(Ok(_))
                | library_view::Message::Imported(_)
        );
        let task = self.update_library(message);
        if works_changed && self.library.is_some() {
            return Task::batch([
                task,
                self.give_bibliography(),
                self.refresh_quotations(),
                self.follow_new_quotes(),
            ]);
        }
        if shows_quotations {
            return Task::batch([task, self.refresh_quotations()]);
        }
        task
    }

    fn update_library(&mut self, message: library_view::Message) -> Task<Message> {
        let message = self.with_last_page(message);
        if let library_view::Message::Reader(_, pdf_view::Message::Close) = message {
            self.keep_reading_place();
            self.beside.reading.save();
        }
        let front = if matches!(message, library_view::Message::Read(..)) {
            self.focus_library_window()
        } else {
            Task::none()
        };
        let task = match (&mut self.library, &self.live) {
            (Some(library), Some(live)) => {
                let dialog = message.dialog(self.main_window);
                let update = library.update(message, live.connection());
                Task::batch([update, dialog]).map(Message::Library)
            }
            _ => Task::none(),
        };
        self.keep_reading_place();
        Task::batch([task, front])
    }

    fn give_bibliography(&mut self) -> Task<Message> {
        let Some(root) = self
            .server_project
            .as_ref()
            .filter(|server| server.document(Path::new(BIBLIOGRAPHY_FILE)).is_none())
            .map(|server| server.root().to_path_buf())
        else {
            return Task::none();
        };
        let Some(works) = self.library.as_ref().and_then(LibraryView::works) else {
            return Task::none();
        };
        match presswork_library::bibliography(works) {
            Ok(yaml) => {
                if let Err(error) = write_whole(&root.join(BIBLIOGRAPHY_FILE), &yaml) {
                    tracing::warn!(%error, "The bibliography of the library was not kept");
                }
                self.compiler.set_file(Path::new(BIBLIOGRAPHY_FILE), &yaml);
                self.show_library_text(&yaml);
                self.refresh_files();
                self.request_compile()
            }
            Err(error) => {
                tracing::warn!(%error, "The bibliography of the library was not made");
                Task::none()
            }
        }
    }

    fn cite(&mut self, citation: &str) -> Task<Message> {
        let Some(root) = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf())
        else {
            self.notice = Some(self.localizer.text("library-cite-needs-document"));
            return Task::none();
        };
        if !self.edits_typst() {
            self.notice = Some(self.localizer.text("design-needs-typst"));
            return Task::none();
        }
        let from_server = self
            .server_project
            .as_ref()
            .is_some_and(|server| server.document(Path::new(BIBLIOGRAPHY_FILE)).is_none());
        if !from_server && let Err(problem) = self.add_to_project_library(&root, citation) {
            self.notice = Some(problem);
            return Task::none();
        }
        self.show_workspace(Workspace::Write);
        let cited = self.edit(presswork_editor::Action::Insert(citation.to_owned()));
        let called = self.add_bibliography_call(&root);
        Task::batch([cited, called, self.request_compile()])
    }

    fn add_to_project_library(&mut self, root: &Path, citation: &str) -> Result<(), String> {
        let key = presswork_typst::citation_keys(citation)
            .pop()
            .map(|(_, key)| key);
        let work = self
            .library
            .as_ref()
            .and_then(LibraryView::works)
            .unwrap_or_default()
            .iter()
            .find(|work| Some(&work.key) == key.as_ref());
        let Some(work) = work else {
            return Err(self.localizer.text("library-cite-no-work"));
        };
        let file = Path::new(BIBLIOGRAPHY_FILE);
        let is_new = !root.join(file).exists();
        let text = if is_new {
            Arc::default()
        } else {
            self.project_text(root, file)
                .ok_or_else(|| self.localizer.text("library-cite-unreadable"))?
        };
        let merged = presswork_library::with_work(&text, work).map_err(|error| {
            tracing::warn!(%error, "The work did not go into the bibliography of the project");
            self.localizer.text("library-cite-unreadable")
        })?;
        if !is_new && *merged == *text {
            return Ok(());
        }
        if !is_new {
            let problem = self.edit_project_file(root, file, 0..text.len(), merged);
            return problem.map_or(Ok(()), Err);
        }
        if let Err(error) = write_whole(&root.join(file), merged) {
            tracing::error!(%error, "The bibliography of the project was not written");
            return Err(SaveError::new(file, error).text(&self.localizer));
        }
        self.refresh_files();
        Ok(())
    }

    fn add_bibliography_call(&mut self, root: &Path) -> Task<Message> {
        let Some(project) = &self.project else {
            return Task::none();
        };
        let main = project.manifest().main.clone();
        let sources = project
            .files()
            .iter()
            .filter(|file| **file != main)
            .filter(|file| file.extension().is_some_and(|extension| extension == "typ"));
        let found = std::iter::once(&main).chain(sources).find_map(|file| {
            let text = self.project_text(root, file)?;
            let call = local_bibliography::call_in(&text, file);
            (call != Call::Missing).then(|| (file.clone(), call))
        });
        let (file, range, words) = match found {
            Some((_, Call::Complete)) => return Task::none(),
            Some((file, Call::Add(range, words))) => (file, range, words),
            Some((file, Call::Unknown | Call::Missing)) => {
                let mut args = FluentArgs::new();
                args.set("file", files::display_path(&file));
                self.notice = Some(self.localizer.format("library-cite-add-file", &args));
                return Task::none();
            }
            None => {
                let end = self.project_text(root, &main).map_or(0, |text| text.len());
                let words = local_bibliography::new_call(&main);
                (main, end..end, words)
            }
        };
        let cursor = self.cursor();
        let stays = self.file.as_ref() == Some(&file) && cursor.offset() <= range.start;
        if let Some(problem) = self.edit_project_file(root, &file, range, words) {
            self.notice = Some(problem);
        }
        if !stays {
            return Task::none();
        }
        self.edit(presswork_editor::Action::MoveTo {
            position: cursor,
            extend: false,
            goal: None,
        })
    }

    fn project_text(&self, root: &Path, file: &Path) -> Option<Arc<str>> {
        if self.file.as_deref() == Some(file) {
            return Some(self.editor.document().buffer().text());
        }
        if let Some(open) = self.others.get(file) {
            return Some(open.editor.document().buffer().text());
        }
        let text = files::read_text(&root.join(file)).ok()?;
        Some(sidecar::whole_text(root, file, text).into())
    }

    fn edit_project_file(
        &mut self,
        root: &Path,
        file: &Path,
        range: std::ops::Range<usize>,
        words: String,
    ) -> Option<String> {
        self.edit_project_ranges(root, file, vec![(range, words)])
    }

    fn edit_project_ranges(
        &mut self,
        root: &Path,
        file: &Path,
        edits: Vec<(std::ops::Range<usize>, String)>,
    ) -> Option<String> {
        let edits = edits
            .into_iter()
            .map(|(range, words)| (Position::new(range.start)..Position::new(range.end), words))
            .collect();
        if self.file.as_deref() == Some(file) {
            let (editor, saved) = (&mut self.editor, &mut self.saved);
            let replaced = change_editor(root, file, editor, saved, edits, &self.localizer);
            self.autosave.follow(&self.editor, self.saved);
            if let Some(changes) = &replaced.changes {
                self.share_in(file, changes);
            }
            return replaced.problem;
        }
        if let Some(open) = self.others.get_mut(file) {
            let (editor, saved) = (&mut open.editor, &mut open.saved);
            let replaced = change_editor(root, file, editor, saved, edits, &self.localizer);
            self.autosave.follow(&open.editor, open.saved);
            if let Some(changes) = &replaced.changes {
                self.share_in(file, changes);
            }
            return replaced.problem;
        }
        let Ok(text) = files::read_text(&root.join(file)) else {
            return Some(SaveError::new(file, None).text(&self.localizer));
        };
        let (mut editor, notice) = self.restored_editor(root, file, &text);
        if notice.is_some() {
            self.notice = notice;
        }
        let mut saved = editor.revision();
        change_editor(root, file, &mut editor, &mut saved, edits, &self.localizer).problem
    }

    fn editor_action(&mut self, action: presswork_editor::Action) -> Task<Message> {
        if self.pending.is_some() {
            return Task::none();
        }
        let edited = self.edit(action);
        if let Some(vim) = &mut self.vim {
            vim.follow_selection(&self.editor);
        }
        Task::batch([edited, self.settle_vim()])
    }

    fn vim_key(&mut self, key: VimKey) -> Task<Message> {
        if self.pending.is_some() {
            return Task::none();
        }
        self.set_python_indent();
        let effects = self
            .vim
            .as_mut()
            .map_or_else(Vec::new, |vim| vim.press(key, &self.editor));
        let mut tasks = Vec::new();
        for effect in effects {
            tasks.push(match effect {
                VimEffect::Act(action) => self.edit(action),
                VimEffect::Copy(text) => iced::clipboard::write(text),
                VimEffect::Find => {
                    let opened = self.open_find(false);
                    self.find.close_after_enter();
                    opened
                }
                VimEffect::FindNext => self.find_again(true),
                VimEffect::FindPrevious => self.find_again(false),
            });
        }
        tasks.push(self.settle_vim());
        Task::batch(tasks)
    }

    fn find_again(&mut self, forward: bool) -> Task<Message> {
        let from = self.selection_bounds().0;
        match self.find.again(&self.editor, from, forward) {
            Some(found) => self.select_range(found.start, found.end),
            None => Task::none(),
        }
    }

    fn settle_vim(&mut self) -> Task<Message> {
        let action = self.vim.as_ref().and_then(|vim| vim.settle(&self.editor));
        action.map_or_else(Task::none, |action| self.edit(action))
    }

    fn edit(&mut self, action: presswork_editor::Action) -> Task<Message> {
        if self.refuses(&action) {
            return Task::none();
        }
        let action = self.with_block_indent(self.with_comment_sign(action));
        if let Some(vim) = &mut self.vim {
            vim.typed(&action);
        }
        if matches!(action, presswork_editor::Action::Indent { .. }) {
            self.set_python_indent();
        }
        self.people.stop_following();
        let typed = matches!(action, presswork_editor::Action::Insert(_));
        let starts_call = matches!(
            &action,
            presswork_editor::Action::Replace { text, select, .. }
                if text.get(..select.start).is_some_and(|before| before.ends_with('('))
        );
        let revision = self.editor.revision();
        let head = self.cursor();
        let page_lines = self.start_of_page_lines(&action);
        self.keep_cut(&action);
        match self.editor.perform(action, Instant::now()) {
            Ok(Some(changes)) => self.share(&changes),
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, "Editor action failed"),
        }
        if self.editor.revision() != revision || self.cursor() != head {
            self.offer_page_lines(page_lines);
        }
        if self.editor.revision() != revision {
            self.help.tooltip = None;
            if self
                .help
                .completions
                .as_ref()
                .is_some_and(|list| list.to.is_some())
            {
                self.help.completions = None;
            }
            let file = self.file.clone();
            let compile = self.compile_after_change(file.as_deref());
            let compile = Task::batch([self.share_manifest(), compile]);
            let hint = if typed || self.help.hint.is_some() || starts_call {
                self.request_hint()
            } else {
                Task::none()
            };
            if !typed && self.help.completions.is_none() {
                return Task::batch([compile, hint]);
            }
            let explicit = self.help.completions.is_some() && self.help.is_explicit;
            return Task::batch([compile, hint, self.request_completions(explicit)]);
        }
        if self.cursor() == head {
            return Task::none();
        }
        self.help.completions = None;
        let hint = if self.help.hint.is_some() {
            self.request_hint()
        } else {
            Task::none()
        };
        Task::batch([hint, self.follow_cursor(None)])
    }

    fn cursor(&self) -> Position {
        self.editor.document().selection().primary().head
    }

    fn preview_action(&mut self, action: presswork_preview::Action) -> Task<Message> {
        let task = match action {
            presswork_preview::Action::ShowProblem => {
                self.show_problem();
                Task::none()
            }
            presswork_preview::Action::Click(point) if self.preview.is_commenting() => {
                return self.comment_on_page(point);
            }
            presswork_preview::Action::Click(point)
            | presswork_preview::Action::GoToSource(point) => self.jump_to_source(point),
            presswork_preview::Action::CommentAt(point) => return self.comment_on_page(point),
            presswork_preview::Action::LockPage(page) => {
                self.lock_or_unlock(page);
                return Task::none();
            }
            presswork_preview::Action::OpenComment(id) => {
                self.open_page_comment(uuid::Uuid::from_u128(id))
            }
            presswork_preview::Action::Resize(resized) => self.resize_picture(resized),
            presswork_preview::Action::GoToPage(page) => self.preview.go_to_page(page),
            presswork_preview::Action::Thumbnails => self.preview.show_or_hide_thumbnails(),
            presswork_preview::Action::Locks => return self.open_page_locks(),
            presswork_preview::Action::ShowGapSource => return self.show_gap_source(),
            presswork_preview::Action::CloseNote => {
                self.preview.set_note(None);
                return Task::none();
            }
            presswork_preview::Action::Scrolled(viewport) => self.preview.scrolled(viewport),
            presswork_preview::Action::Detach => return self.detach_preview(),
            presswork_preview::Action::Attach => {
                return self.preview_window.map_or_else(Task::none, window::close);
            }
            action => {
                self.preview.perform(&action);
                Task::none()
            }
        };
        Task::batch([task, self.preview.render(Message::PagesRendered)])
    }

    fn key(&mut self, event: keyboard::Event) -> Task<Message> {
        let keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            ..
        } = event
        else {
            if let keyboard::Event::ModifiersChanged(modifiers) = event {
                self.modifiers = modifiers;
            }
            return Task::none();
        };
        if let Some(task) = self.tab_key(&key, modifiers) {
            return task;
        }
        if self.has_dialog() && !self.works_in_a_dialog(key.to_latin(physical_key), modifiers) {
            return Task::none();
        }
        if key == keyboard::Key::Named(keyboard::key::Named::F1) {
            return self.open_pane(Pane::Docs);
        }
        if key == keyboard::Key::Named(keyboard::key::Named::F3) {
            return self.find_message(if modifiers.shift() {
                find_bar::Message::Previous
            } else {
                find_bar::Message::Next
            });
        }
        let wiki_key = match key {
            keyboard::Key::Named(keyboard::key::Named::F2) => self.wiki_key(wiki::WikiKey::Rename),
            keyboard::Key::Named(keyboard::key::Named::F4) => self.wiki_key(wiki::WikiKey::Edit),
            _ => None,
        };
        if let Some(message) = wiki_key {
            return self.update(message);
        }
        if let Some(task) = self.tool_window_key(&key, physical_key, modifiers) {
            return task;
        }
        if key == keyboard::Key::Named(keyboard::key::Named::Tab) && modifiers.control() {
            return self.next_tab(modifiers.shift());
        }
        if !modifiers.command() {
            return Task::none();
        }
        match key.to_latin(physical_key) {
            Some('e') if modifiers.shift() => self.toggle_suggesting(),
            Some('e') => return self.open_recent_files(),
            Some('g') => return self.open_line_search(),
            Some('k') if !modifiers.shift() && !modifiers.alt() => {
                return self.choose(menu::Item::Search);
            }
            Some(',') => return self.choose(menu::Item::Settings),
            Some('=' | '+') if !modifiers.alt() => return self.choose(menu::Item::Larger),
            Some('-') if !modifiers.alt() => return self.choose(menu::Item::Smaller),
            Some('0') if !modifiers.alt() && !cfg!(target_os = "macos") => {
                return self.choose(menu::Item::UsualSize);
            }
            Some('s') => self.save(),
            Some('w') if !modifiers.shift() && !modifiers.alt() => return self.close_key(),
            Some('o') => return self.open_folder(),
            Some('q') => return self.quit_all(),
            Some('n') if modifiers.shift() => return self.new_window(),
            Some('f') if modifiers.shift() => return self.open_project_search(),
            Some('f') if cfg!(target_os = "macos") && modifiers.alt() => {
                return self.open_find(true);
            }
            Some('f') => return self.choose(menu::Item::Find),
            Some('h') if !cfg!(target_os = "macos") => return self.open_find(true),
            Some('m') if modifiers.alt() && self.tickets.document().is_some() => {
                return self.start_ticket();
            }
            _ => {}
        }
        Task::none()
    }

    fn selected_words(&self) -> Option<String> {
        let selected = self.editor.selected_text();
        (!selected.is_empty() && !selected.contains(['\n', '\r'])).then_some(selected)
    }

    fn open_project_search(&mut self) -> Task<Message> {
        if self.project.is_none() {
            return self.open_find(false);
        }
        let workspace = self.select_workspace(Workspace::Write);
        self.side_toggles(false);
        self.project_search.open(self.selected_words());
        Task::batch([workspace, focus_project_search()])
    }

    fn project_search_message(&mut self, message: project_search::Message) -> Task<Message> {
        match message {
            project_search::Message::Toggle => {
                if self.side_toggles(self.project_search.is_open()) {
                    self.project_search.toggle();
                }
                if self.project_search.is_open() {
                    return focus_project_search();
                }
            }
            project_search::Message::Open(path, range) => {
                if !self.open_file(&path) {
                    return Task::none();
                }
                let workspace = self.select_workspace(Workspace::Write);
                let select = self.select_range(range.start, range.end);
                let compile = self.compile_opened();
                return Task::batch([workspace, compile, select, operation::focus(EDITOR)]);
            }
            project_search::Message::ReplaceAll => return self.replace_in_project(),
            project_search::Message::Copy(words) => return iced::clipboard::write(words),
            project_search::Message::CopyPath(path) => return tabs::copy_path(&path),
            message => self.project_search.update(message),
        }
        Task::none()
    }

    fn search_project(&mut self) {
        let paths = self.project_search.start(self.project.as_ref());
        let Some(root) = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf())
        else {
            return;
        };
        for path in paths {
            let text = if self.file.as_ref() == Some(&path) {
                self.editor.document().buffer().text()
            } else if let Some(open) = self.others.get(&path) {
                open.editor.document().buffer().text()
            } else {
                let Ok(text) = files::read_text(&root.join(&path)) else {
                    continue;
                };
                if sidecar::path(&root, &path).is_file() {
                    let (editor, notice) = self.restored_editor(&root, &path, &text);
                    self.notice = notice.or(self.notice.take());
                    editor.document().buffer().text()
                } else {
                    text.into()
                }
            };
            self.project_search.set_text(&path, &text);
        }
    }

    fn replace_in_project(&mut self) -> Task<Message> {
        let Some(root) = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf())
        else {
            return Task::none();
        };
        self.follow_disk();
        let author = self.editor.suggesting().map(str::to_owned);
        let (mut total, mut changed, mut problem) = (0, Vec::new(), None);
        for path in self.project_search.found_files() {
            if self.only_reads(&path) {
                continue;
            }
            let (count, notice) = self.replace_in_file(&root, &path, author.clone());
            total += count;
            if count > 0 {
                changed.push(files::display_path(&path));
            }
            problem = notice.or(problem);
        }
        tracing::info!(total, files = changed.len(), "Text replaced in the project");
        self.project_search.search_again();
        self.help.completions = None;
        if problem.is_some() {
            self.notice = problem;
        } else {
            let mut args = FluentArgs::new();
            args.set("total", total);
            args.set("files", self.file_list(&changed));
            let id = if self.project_search.deletes() {
                "search-deleted"
            } else {
                "search-replaced"
            };
            self.report(self.localizer.format(id, &args));
        }
        self.request_compile()
    }

    fn file_list(&self, files: &[String]) -> String {
        let mut args = FluentArgs::new();
        if files.len() > NAMED_FILES {
            args.set("files", files[..NAMED_FILES].join(", "));
            args.set("count", files.len() - NAMED_FILES);
            return self.localizer.format("file-list-more", &args);
        }
        self.localizer.list(files)
    }

    fn replace_in_file(
        &mut self,
        root: &Path,
        file: &Path,
        author: Option<String>,
    ) -> (usize, Option<String>) {
        let mut notice = None;
        let (editor, saved) = if self.file.as_deref() == Some(file) {
            (&mut self.editor, &mut self.saved)
        } else {
            if !self.others.contains_key(file) {
                let Ok(text) = files::read_text(&root.join(file)) else {
                    return (0, None);
                };
                let (editor, moved) = self.restored_editor(root, file, &text);
                notice = moved;
                let saved = editor.revision();
                self.others
                    .insert(file.to_path_buf(), OpenFile { editor, saved });
            }
            let Some(open) = self.others.get_mut(file) else {
                return (0, notice);
            };
            (&mut open.editor, &mut open.saved)
        };
        let text = editor.document().buffer().text();
        let replacements = self.project_search.replacements(&text);
        let count = replacements.len();
        editor.set_suggesting(author);
        let replaced = replace_in_editor(root, file, editor, saved, replacements, &self.localizer);
        self.autosave.follow(editor, *saved);
        if let Some(changes) = &replaced.changes {
            self.share_in(file, changes);
        }
        (
            if replaced.done { count } else { 0 },
            replaced.problem.or(notice),
        )
    }

    fn open_find(&mut self, replacing: bool) -> Task<Message> {
        if self.workspace != Workspace::Write {
            return Task::none();
        }
        let (start, end) = self.selection_bounds();
        let is_match = self.find.is_open() && self.find.index_of(&(start..end)).is_some();
        let selected = self.selected_words().filter(|_| !is_match);
        self.find.open(replacing, selected);
        self.find.refresh(&self.editor);
        operation::focus(find_bar::FIND_INPUT).chain(operation::select_all(find_bar::FIND_INPUT))
    }

    fn find_message(&mut self, message: find_bar::Message) -> Task<Message> {
        self.find.refresh(&self.editor);
        let message = match message {
            find_bar::Message::Submit if self.modifiers.shift() => find_bar::Message::Previous,
            find_bar::Message::Submit if self.find.closes_after_enter() => find_bar::Message::Close,
            find_bar::Message::Submit => find_bar::Message::Next,
            message => message,
        };
        match message {
            find_bar::Message::Next => self.find_next(),
            find_bar::Message::Previous => self.find_previous(),
            find_bar::Message::Replace => self.replace_match(),
            find_bar::Message::ReplaceAll => self.replace_matches(),
            find_bar::Message::Close => {
                self.find.close();
                Task::batch([self.settle_vim(), operation::focus(EDITOR)])
            }
            message => {
                let searching = !matches!(
                    message,
                    find_bar::Message::Replacement(_) | find_bar::Message::ToggleReplace
                );
                self.find.update(message);
                self.find.refresh(&self.editor);
                if searching {
                    self.find_from(self.selection_bounds().0)
                } else {
                    Task::none()
                }
            }
        }
    }

    fn find_from(&mut self, from: usize) -> Task<Message> {
        match self.find.next(from) {
            Some(found) => self.select_range(found.start, found.end),
            None => Task::none(),
        }
    }

    fn find_next(&mut self) -> Task<Message> {
        self.find_from(self.selection_bounds().1)
    }

    fn find_previous(&mut self) -> Task<Message> {
        match self.find.previous(self.selection_bounds().0) {
            Some(found) => self.select_range(found.start, found.end),
            None => Task::none(),
        }
    }

    fn replace_match(&mut self) -> Task<Message> {
        let (start, end) = self.selection_bounds();
        if self.find.index_of(&(start..end)).is_none() {
            return self.find_next();
        }
        let text = self.editor.document().buffer().text();
        let replacement = self.find.replacement_for(&text, start..end);
        let length = replacement.len();
        let replaced = self.edit(presswork_editor::Action::Replace {
            range: Position::new(start)..Position::new(end),
            text: replacement,
            select: length..length,
        });
        self.find.refresh(&self.editor);
        Task::batch([replaced, self.find_next()])
    }

    fn replace_matches(&mut self) -> Task<Message> {
        let text = self.editor.document().buffer().text();
        let replacements: Vec<_> = self
            .find
            .replacements(&text)
            .into_iter()
            .map(|(range, with)| (Position::new(range.start)..Position::new(range.end), with))
            .collect();
        if replacements.is_empty() {
            return Task::none();
        }
        self.edit(presswork_editor::Action::ReplaceAll(replacements))
    }

    fn selection_bounds(&self) -> (usize, usize) {
        let range = self.editor.document().selection().primary();
        (range.start().offset(), range.end().offset())
    }

    fn select_range(&mut self, start: usize, end: usize) -> Task<Message> {
        let start = self.snapped(start);
        let end = self.snapped(end);
        let at_start = self.edit(presswork_editor::Action::MoveTo {
            position: start,
            extend: false,
            goal: None,
        });
        let to_end = self.edit(presswork_editor::Action::MoveTo {
            position: end,
            extend: true,
            goal: None,
        });
        Task::batch([at_start, to_end])
    }

    fn outline_message(&mut self, message: outline_panel::Message) -> Task<Message> {
        match message {
            outline_panel::Message::Toggle => {
                if self.side_toggles(self.outline.is_open()) {
                    self.outline.toggle();
                }
                Task::none()
            }
            outline_panel::Message::Select(index) => {
                let heading = self.outline.heading(index).cloned();
                heading.map_or_else(Task::none, |heading| {
                    self.go_to(heading.point, heading.source)
                })
            }
            outline_panel::Message::SelectFigure(index) => {
                let figure = self.outline.figure(index).cloned();
                figure.map_or_else(Task::none, |figure| self.go_to(figure.point, figure.source))
            }
            outline_panel::Message::Scrolled(top) => {
                self.outline.scrolled(top);
                Task::none()
            }
            outline_panel::Message::Copy(words) => iced::clipboard::write(words),
        }
    }

    fn publish_message(&mut self, message: publish_view::Message) -> Task<Message> {
        match message {
            export @ (publish_view::Message::Export(_)
            | publish_view::Message::ExportChanged(_)
            | publish_view::Message::ExportAll) => {
                if self.tried_package().is_some() {
                    return self.tell("draft-no-export");
                }
                self.export_after_tests(export)
            }
            publish_view::Message::Open(index) => self.open_export(index, self.opener.file),
            publish_view::Message::ShowInFolder(index) => {
                self.open_export(index, self.opener.folder)
            }
            publish_view::Message::Copy(words) => iced::clipboard::write(words),
            publish_view::Message::Details => self.open_details(),
            publish_view::Message::Cover => self.open_cover(),
            publish_view::Message::Price(message) => self.price_message(message),
            publish_view::Message::Exported { index, run, result } => {
                match &result {
                    Ok(report) => tracing::info!(
                        files = report.files.len(),
                        problems = report.problems.len(),
                        "Export finished"
                    ),
                    Err(failure) => tracing::warn!(?failure, "The export did not finish"),
                }
                if let Some(pages) = self.publish.finish(index, run, result) {
                    self.exported_pages(index, pages);
                }
                self.check_export(index)
            }
            publish_view::Message::Check(index) => self.check_or_download(index),
            publish_view::Message::CheckStep { index, run, step } => {
                self.check_step(index, run, step)
            }
            publish_view::Message::ShowProblem(index, problem) => {
                self.show_export_problem(index, problem)
            }
            publish_view::Message::ShowList => operation::scroll_to(
                publish_view::PAGE,
                operation::AbsoluteOffset { x: 0.0, y: 0.0 },
            ),
            message => self.change_profiles(message),
        }
    }

    fn export_message(&mut self, message: &publish_view::Message) -> Task<Message> {
        match message {
            publish_view::Message::Export(index) => self.export(*index),
            publish_view::Message::ExportChanged(index) => self.export_changed(*index),
            publish_view::Message::ExportAll => self.export_all(),
            _ => Task::none(),
        }
    }

    fn export_all(&mut self) -> Task<Message> {
        let count = self
            .project
            .as_ref()
            .map_or(0, |project| project.manifest().export_profiles().len());
        Task::batch(
            (0..count)
                .map(|index| self.export(index))
                .collect::<Vec<_>>(),
        )
    }

    fn open_export(&mut self, index: usize, open: fn(&Path) -> bool) -> Task<Message> {
        let file = self.publish.first_file(index).zip(self.project.as_ref());
        let Some((file, project)) = file else {
            return Task::none();
        };
        let place: PathBuf = project.root().join(file).components().collect();
        if !open(&place) {
            let mut args = FluentArgs::new();
            args.set("file", files::display_path(file));
            self.notice = Some(self.localizer.format("publish-open-failed", &args));
        }
        Task::none()
    }

    fn change_profiles(&mut self, message: publish_view::Message) -> Task<Message> {
        let manifest = Path::new(presswork_project::MANIFEST);
        if self.server_project.is_some() {
            self.keep_server_files();
        }
        let unsaved = self.changed_files().iter().any(|file| file == manifest);
        let had_form = self.publish.has_form();
        let saves = matches!(
            message,
            publish_view::Message::Form(crate::export_form::Message::Save)
        );
        let Some(project) = &mut self.project else {
            self.publish.clear();
            return Task::none();
        };
        if !self.publish.change_profiles(message, project, unsaved) {
            if !had_form && self.publish.has_form() {
                return operation::focus(crate::export_form::NAME_INPUT);
            }
            if saves && self.publish.has_form() {
                return forms::show_problem();
            }
            return Task::none();
        }
        let checks = match self.compiled.clone().filter(|output| output.has_pages()) {
            Some(output) => self.start_checks(output),
            None => Task::none(),
        };
        Task::batch([self.manifest_written(), checks])
    }

    fn manifest_written(&mut self) -> Task<Message> {
        if self.server_project.is_some() {
            return self.send_manifest();
        }
        let Some(root) = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf())
        else {
            return Task::none();
        };
        let manifest = Path::new(presswork_project::MANIFEST);
        self.others.remove(manifest);
        if self.file.as_deref() == Some(manifest)
            && let Ok(text) = files::read_text(&root.join(manifest))
        {
            let (editor, notice) = self.restored_editor(&root, manifest, &text);
            self.editor = editor;
            self.apply_suggesting();
            self.saved = self.editor.revision();
            self.help.completions = None;
            self.notice = notice.or_else(|| self.notice.take());
        }
        Task::none()
    }

    fn export(&mut self, index: usize) -> Task<Message> {
        let Some((run, sources, profile)) = self.start_export(index) else {
            return Task::none();
        };
        self.exported(index, run, sources, profile, None)
    }

    fn export_changed(&mut self, index: usize) -> Task<Message> {
        let Some((run, sources, profile)) = self.start_export(index) else {
            return Task::none();
        };
        let before = self
            .approved
            .exported
            .of(&profile.name)
            .map(<[u128]>::to_vec);
        self.exported(index, run, sources, profile, before)
    }

    fn exported(
        &self,
        index: usize,
        run: u64,
        sources: Sources,
        profile: ExportProfile,
        before: Option<Vec<u128>>,
    ) -> Task<Message> {
        let job = self.compiler.export_job(sources, profile, before);
        Task::perform(job, move |result| {
            Message::Publish(publish_view::Message::Exported { index, run, result })
        })
    }

    fn exported_pages(&mut self, index: usize, pages: Vec<u128>) {
        let profile = self
            .project
            .as_ref()
            .and_then(|project| export_profiles(project).0.into_iter().nth(index));
        if let Some(profile) = profile {
            self.keep_exported_pages(&profile.name, pages);
        }
    }

    #[cfg(test)]
    pub(crate) fn export_now(&mut self, index: usize) {
        if let Some((run, sources, profile)) = self.start_export(index) {
            let result = self.compiler.export_now(sources, &profile);
            send(
                self,
                Message::Publish(publish_view::Message::Exported { index, run, result }),
            );
        }
    }

    /// Ends an export that a click started, because `send` drops its task.
    #[cfg(test)]
    pub(crate) fn finish_export(&mut self, index: usize, run: u64, only_changed: bool) {
        let profile = export_profiles(self.project.as_ref().unwrap())
            .0
            .remove(index);
        let (mut sources, ..) = self.sources(presswork_text::SuggestionKind::Insertion);
        sources.pages = self.page_count();
        let pages = self.approved.exported.of(&profile.name);
        let before = pages.filter(|_| only_changed).map(<[u128]>::to_vec);
        for message in crate::testing::run_task(self.exported(index, run, sources, profile, before))
        {
            assert!(
                matches!(
                    &message,
                    Message::Publish(publish_view::Message::Exported { result: Ok(report), .. })
                        if report.problems.is_empty()
                ),
                "{message:?}"
            );
            send(self, message);
        }
    }

    fn start_export(&mut self, index: usize) -> Option<(u64, Sources, ExportProfile)> {
        let profile = self
            .project
            .as_ref()
            .and_then(|project| export_profiles(project).0.into_iter().nth(index))?;
        let run = self.publish.start(index)?;
        tracing::info!(profile = %profile.name, "Export started");
        let (mut sources, ..) = self.sources(presswork_text::SuggestionKind::Insertion);
        sources.pages = self.page_count();
        Some((run, sources, profile))
    }

    fn show_export_problem(&mut self, index: usize, problem: usize) -> Task<Message> {
        let source = self
            .publish
            .problem(index, problem)
            .and_then(|problem| problem.source.clone());
        self.show_source(source, Positions::Export)
    }

    fn show_layout_problem(&mut self, index: usize) -> Task<Message> {
        let Some(problem) = self.quality.get(index) else {
            return Task::none();
        };
        self.shown_problem = Some(index);
        match (problem.page, problem.area) {
            (Some(page), Some(area)) => {
                let center = PagePoint {
                    page,
                    x: area.x + area.width / 2.0,
                    y: area.y + area.height / 2.0,
                };
                self.preview.show_point(center, Instant::now())
            }
            _ => Task::none(),
        }
    }

    fn show_layout_source(&mut self, index: usize) -> Task<Message> {
        let source = self
            .quality
            .get(index)
            .and_then(|problem| problem.source.clone());
        self.show_source(source, Positions::Preview)
    }

    fn show_source(&mut self, source: Option<SourceRange>, positions: Positions) -> Task<Message> {
        let Some(source) = source else {
            return Task::none();
        };
        let (file, range) = match source {
            SourceRange::Main(range) => (None, range),
            SourceRange::File(path, range) => (Some(path), range),
        };
        if !self.open_source(file.as_deref()) {
            return Task::none();
        }
        let range = self
            .positions_map(positions, file.is_none())
            .range_to_editor(range);
        let workspace = self.select_workspace(Workspace::Write);
        let select = self.select_range(range.start, range.end);
        Task::batch([workspace, select, operation::focus(EDITOR)])
    }

    fn positions_map(&self, positions: Positions, main: bool) -> SourceMap {
        match (positions, main) {
            (Positions::Preview, true) => self.pages_map.clone(),
            (Positions::Preview, false) => self.preview_map(),
            (Positions::Export, _) => self.file_map(),
        }
    }

    fn other_file_notice(&mut self, path: &Path) {
        let mut args = FluentArgs::new();
        args.set("file", path.display().to_string());
        self.notice = Some(self.localizer.format("preview-jump-other-file", &args));
    }

    /// Goes to a part of the document. The preview always moves, so the part is at the same
    /// height after each click.
    fn go_to(&mut self, point: Option<PagePoint>, source: Option<SourceRange>) -> Task<Message> {
        let preview = match point {
            Some(point) => self.preview.go_to_point(point, Instant::now()),
            None => Task::none(),
        };
        let (file, start) = match source {
            Some(SourceRange::Main(range)) => (None, range.start),
            Some(SourceRange::File(path, range)) => (Some(path), range.start),
            None => return preview,
        };
        if !self.open_source(file.as_deref()) {
            return preview;
        }
        let start = self
            .positions_map(Positions::Preview, file.is_none())
            .to_editor(start, true);
        self.move_cursor(start);
        Task::batch([self.compile_opened(), operation::focus(EDITOR), preview])
    }

    fn assist_message(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Hover(position) => return self.hover(position),
            Message::TooltipFound {
                position,
                revision,
                tooltip,
            } => self.tooltip_found(position, revision, tooltip),
            Message::CorrectionsFound {
                revision,
                range,
                word,
                suggestions,
            } => {
                self.corrections_found(revision, range, suggestions, Some(word));
                self.fill_text_menu();
            }
            Message::TextMenu(message) => return self.text_menu_message(message),
            Message::DataChecked { version, problems } => {
                self.beside.data.finish(version, problems);
            }
            Message::Definition(position) => {
                if let Some(number) = self.numbers.at(position) {
                    return self.open_number(number);
                }
                return self.find_definition(position);
            }
            Message::DefinitionFound {
                revision,
                definition,
            } => return self.definition_found(revision, definition),
            Message::Complete(event) => return self.complete(event),
            Message::HintFound {
                revision,
                offset,
                signature,
            } => self.hint_found(revision, offset, signature),
            Message::CompletionsFound {
                revision,
                offset,
                explicit,
                completions,
            } => self.completions_found(revision, offset, explicit, completions),
            _ => {}
        }
        Task::none()
    }

    fn find_definition(&self, position: Position) -> Task<Message> {
        if self.edits_python() {
            return self.find_python_definition(position);
        }
        let Some(analysis) = self.assist_analysis() else {
            return Task::none();
        };
        let (text, map) = self.compile_text();
        let revision = self.editor.revision();
        let file = self.active_file().map(Path::to_path_buf);
        Task::perform(
            assist::definition(analysis, file, text, map.to_compiled(position.offset())),
            move |definition| Message::DefinitionFound {
                revision,
                definition,
            },
        )
    }

    fn definition_found(
        &mut self,
        revision: u64,
        definition: Option<presswork_typst::Definition>,
    ) -> Task<Message> {
        if revision != self.editor.revision() {
            return Task::none();
        }
        match definition {
            Some(presswork_typst::Definition::Main(range)) => {
                let moved = !self.main_active();
                if !self.open_source(None) {
                    return Task::none();
                }
                let range = self.preview_map().range_to_editor(range);
                let select = self.select_range(range.start, range.end);
                if moved {
                    return Task::batch([select, operation::focus(EDITOR)]);
                }
                select
            }
            Some(presswork_typst::Definition::File(path, range)) => {
                if self.project.is_none() {
                    let mut args = FluentArgs::new();
                    args.set("file", files::display_path(&path));
                    self.notice = Some(self.localizer.format("definition-other-file", &args));
                    return Task::none();
                }
                let Some(range) = range else {
                    return self.file_message(file_panel::Message::Open(path));
                };
                self.open_definition(&path, range)
            }
            Some(presswork_typst::Definition::Package(package)) => {
                if package.namespace != "preview" {
                    return self.show_own_package(&package);
                }
                let pane = self.show_pane(Pane::Packages);
                let shown = self
                    .packages_view
                    .show(&package.name, self.packages.as_ref())
                    .map(Message::Packages);
                Task::batch([pane, shown])
            }
            Some(presswork_typst::Definition::Library(name)) => {
                if self.docs_view.open(&name) {
                    let pane = self.show_pane(Pane::Docs);
                    return Task::batch([pane, self.docs_view.render().map(Message::Docs)]);
                }
                let mut args = FluentArgs::new();
                args.set("name", name);
                self.report(self.localizer.format("definition-in-library", &args));
                Task::none()
            }
            None => Task::none(),
        }
    }

    fn open_definition(&mut self, path: &Path, range: std::ops::Range<usize>) -> Task<Message> {
        if !self.open_file(path) {
            return Task::none();
        }
        let range = self.preview_map().range_to_editor(range);
        let select = self.select_range(range.start, range.end);
        Task::batch([self.compile_opened(), select, operation::focus(EDITOR)])
    }

    fn complete(&mut self, event: CompletionEvent) -> Task<Message> {
        match event {
            CompletionEvent::Request => return self.request_completions(true),
            CompletionEvent::Hint => return self.show_hint(),
            CompletionEvent::Correct => {
                return self
                    .join_page_lines()
                    .unwrap_or_else(|| self.request_corrections());
            }
            CompletionEvent::Next => {
                if let Some(list) = &mut self.help.completions {
                    list.next();
                }
            }
            CompletionEvent::Previous => {
                if let Some(list) = &mut self.help.completions {
                    list.previous();
                }
            }
            CompletionEvent::Accept => {
                if let Some(index) = self.help.completions.as_ref().map(|list| list.selected) {
                    return self.apply_completion(index);
                }
            }
            CompletionEvent::Choose(index) => return self.apply_completion(index),
            CompletionEvent::Close => {
                let closed =
                    self.help.completions.take().is_some() || self.help.page_lines.take().is_some();
                if !closed {
                    self.close_hint();
                }
            }
        }
        Task::none()
    }

    fn correction_here(&self, revision: u64) -> Option<Correction> {
        let map = self.pages_map_of_active();
        let place = map.to_compiled(self.cursor().offset());
        let correction = self
            .proofreader
            .correction_at(self.active_file(), revision, place)
            .or_else(|| self.quote_correction(revision, place))?;
        Some(match correction {
            Correction::Replacement { range, text } => Correction::Replacement {
                range: map.range_to_editor(range),
                text,
            },
            Correction::Spelling {
                range,
                word,
                language,
            } => Correction::Spelling {
                range: map.range_to_editor(range),
                word,
                language,
            },
            Correction::Source { range, check, text } => Correction::Source {
                range: map.range_to_editor(range),
                check,
                text,
            },
        })
    }

    fn suggestion_choices(&mut self) -> bool {
        let suggestions = self.editor.document().suggestions();
        let Some(group) = presswork_text::group_at(suggestions, self.cursor()) else {
            return false;
        };
        let others = suggestions.iter().any(|suggestion| {
            suggestion.range.end <= group.start || group.end <= suggestion.range.start
        });
        let everything = Position::default()..Position::new(self.editor.document().buffer().len());
        let mut choices = vec![
            ("suggestion-accept", ListCommand::Accept(group.clone())),
            ("suggestion-reject", ListCommand::Reject(group.clone())),
        ];
        if others {
            choices.push((
                "suggestion-accept-all",
                ListCommand::Accept(everything.clone()),
            ));
            choices.push(("suggestion-reject-all", ListCommand::Reject(everything)));
        }
        let items = choices
            .iter()
            .map(|(id, command)| CompletionItem {
                label: self.localizer.text(id),
                detail: Some(self.localizer.text(match command {
                    ListCommand::Reject(_) => "suggestion-reject-detail",
                    _ => "suggestion-accept-detail",
                })),
                text: String::new(),
                select: 0..0,
            })
            .collect();
        self.commands = choices.into_iter().map(|(_, command)| command).collect();
        self.help.completions = Some(CompletionList {
            from: group.start,
            to: Some(group.end),
            items,
            labels: Labels::Words,
            selected: 0,
        });
        self.help.is_explicit = false;
        true
    }

    fn request_corrections(&mut self) -> Task<Message> {
        if self.suggestion_choices() || self.show_file_correction() {
            return Task::none();
        }
        let revision = self.editor.revision();
        match self.correction_here(revision) {
            Some(Correction::Replacement { range, text }) => {
                self.corrections_found(revision, range, vec![text], None);
                Task::none()
            }
            Some(Correction::Spelling {
                range,
                word,
                language,
            }) => Task::perform(
                proofreading::suggestions(self.proofreader.dictionaries(), word.clone(), language),
                move |suggestions| Message::CorrectionsFound {
                    revision,
                    range,
                    word,
                    suggestions,
                },
            ),
            Some(Correction::Source { range, check, text }) => {
                self.show_source_choices(&range, check, text);
                Task::none()
            }
            None => {
                self.show_no_corrections();
                Task::none()
            }
        }
    }

    fn corrections_found(
        &mut self,
        revision: u64,
        range: std::ops::Range<usize>,
        suggestions: Vec<String>,
        word: Option<String>,
    ) {
        if revision != self.editor.revision() {
            return;
        }
        let mut items: Vec<CompletionItem> = suggestions
            .into_iter()
            .map(|text| CompletionItem {
                label: text.clone(),
                detail: None,
                select: text.len()..text.len(),
                text,
            })
            .collect();
        let mut targets = Vec::new();
        if word.is_some() {
            if self.project.is_some() {
                targets.push(WordTarget::Project);
            }
            if self.proofreader.has_personal_list() {
                targets.push(WordTarget::Personal);
            }
        }
        if let Some(word) = &word {
            let mut args = FluentArgs::new();
            args.set("word", word.clone());
            for target in &targets {
                let (label, detail) = match target {
                    WordTarget::Project => {
                        ("proofreading-add-word", "proofreading-add-word-detail")
                    }
                    WordTarget::Personal => (
                        "proofreading-add-personal",
                        "proofreading-add-personal-detail",
                    ),
                };
                items.push(CompletionItem {
                    label: self.localizer.format(label, &args),
                    detail: Some(self.localizer.text(detail)),
                    text: String::new(),
                    select: 0..0,
                });
            }
        }
        if items.is_empty() {
            self.show_no_corrections();
            return;
        }
        self.commands = word.map_or_else(Vec::new, |word| {
            targets
                .into_iter()
                .map(|target| ListCommand::AddWord(word.clone(), target))
                .collect()
        });
        self.help.completions = Some(CompletionList {
            from: Position::new(range.start),
            to: Some(Position::new(range.end)),
            items,
            labels: Labels::Words,
            selected: 0,
        });
        self.help.is_explicit = false;
    }

    fn add_to_word_list(&mut self, word: &str, target: WordTarget) {
        let (result, error_id) = match target {
            WordTarget::Project => {
                let Some(project) = &self.project else {
                    return;
                };
                (
                    self.proofreader.add_word(project.root(), word),
                    "proofreading-add-word-error",
                )
            }
            WordTarget::Personal => (
                self.proofreader.add_personal_word(word),
                "proofreading-add-personal-error",
            ),
        };
        if let Err(error) = result {
            tracing::warn!(%error, ?target, "The word list was not written");
            let mut args = FluentArgs::new();
            args.set("error", error.to_string());
            self.notice = Some(self.localizer.format(error_id, &args));
        }
    }

    fn show_no_corrections(&mut self) {
        self.help.tooltip = Some(presswork_editor::Tooltip {
            position: self.cursor(),
            text: self.localizer.text("proofreading-no-corrections"),
            code: false,
            docs: None,
        });
    }

    fn apply_completion(&mut self, index: usize) -> Task<Message> {
        let Some(list) = self.help.completions.take() else {
            return Task::none();
        };
        let mut commands = std::mem::take(&mut self.commands);
        if list.to.is_some()
            && let Some(at) = index.checked_sub(list.items.len().saturating_sub(commands.len()))
            && at < commands.len()
        {
            return match commands.swap_remove(at) {
                ListCommand::AddWord(word, target) => {
                    self.add_to_word_list(&word, target);
                    Task::none()
                }
                ListCommand::IgnoreCheck(check) => self.ignore_check(check),
                ListCommand::Accept(range) => self.edit(presswork_editor::Action::Accept(range)),
                ListCommand::Reject(range) => self.edit(presswork_editor::Action::Reject(range)),
                ListCommand::Insert(place, text) => {
                    let place = Position::new(place);
                    let change = vec![(place..place, text)];
                    self.edit(presswork_editor::Action::ReplaceAll(change))
                }
            };
        }
        let edited = match list.apply(index, self.cursor()) {
            Some(action) => self.edit(action),
            None => Task::none(),
        };
        // After a key, its values are the next step.
        if self.data_format().is_some() {
            self.suggest_data(false);
        }
        edited
    }

    fn request_completions(&mut self, explicit: bool) -> Task<Message> {
        if self.edits_python() {
            return self
                .suggest_book_words(explicit)
                .unwrap_or_else(|| self.request_python_completions(explicit));
        }
        if !self.edits_typst() {
            self.suggest_data(explicit);
            return Task::none();
        }
        let Some(analysis) = self.assist_analysis() else {
            return Task::none();
        };
        let (text, map) = self.compile_text();
        let revision = self.editor.revision();
        let offset = self.cursor().offset();
        let file = self.active_file().map(Path::to_path_buf);
        Task::perform(
            assist::completions(analysis, file, text, map.to_compiled(offset), explicit),
            move |completions| Message::CompletionsFound {
                revision,
                offset,
                explicit,
                completions,
            },
        )
    }

    fn completions_found(
        &mut self,
        revision: u64,
        offset: usize,
        explicit: bool,
        completions: Option<presswork_typst::Completions>,
    ) {
        if revision != self.editor.revision() || offset != self.cursor().offset() {
            return;
        }
        self.help.completions =
            completions.and_then(|completions| self.completion_list(completions));
        self.help.is_explicit = explicit && self.help.completions.is_some();
    }

    fn completion_list(&self, completions: presswork_typst::Completions) -> Option<CompletionList> {
        let cursor = self.cursor().offset();
        let from = self
            .preview_map()
            .to_editor(completions.from, true)
            .min(cursor);
        let buffer = self.editor.document().buffer();
        let typed = fold(&buffer.slice(Position::new(from)..Position::new(cursor)));
        let items: Vec<CompletionItem> = completions
            .items
            .into_iter()
            .filter(|item| fold(&item.label).starts_with(&typed))
            .map(|item| CompletionItem {
                detail: match &item.target {
                    Some(target) => Some(label_detail(&self.localizer, target)),
                    None => item.detail,
                },
                label: item.label,
                text: item.text,
                select: item.select,
            })
            .collect();
        (!items.is_empty()).then(|| CompletionList {
            from: Position::new(from),
            to: None,
            items,
            labels: Labels::Code,
            selected: 0,
        })
    }

    fn hover(&mut self, position: Option<Position>) -> Task<Message> {
        self.help.hovered = position;
        self.help.tooltip = None;
        let Some(position) = position else {
            return Task::none();
        };
        if let Some(number) = self.numbers.at(position) {
            return self.show_number(position, number);
        }
        if let Some(text) = self.suggestion_tip(position) {
            self.help.tooltip = Some(presswork_editor::Tooltip {
                position,
                text,
                code: false,
                docs: None,
            });
            return Task::none();
        }
        let found = self.proofreader.tooltip(
            &self.localizer,
            self.active_file(),
            self.editor.revision(),
            self.pages_map_of_active().to_compiled(position.offset()),
        );
        let found = found
            .or_else(|| self.quote_tip(position.offset()))
            .or_else(|| self.data_tip(position.offset()));
        if let Some(text) = found {
            self.help.tooltip = Some(presswork_editor::Tooltip {
                position,
                text,
                code: false,
                docs: None,
            });
            return Task::none();
        }
        if self.edits_python() {
            return self.request_python_tooltip(position);
        }
        if !self.edits_typst() {
            return Task::none();
        }
        let Some(analysis) = self.assist_analysis() else {
            return Task::none();
        };
        let (text, map) = self.compile_text();
        let revision = self.editor.revision();
        let file = self.active_file().map(Path::to_path_buf);
        Task::perform(
            assist::tooltip(analysis, file, text, map.to_compiled(position.offset())),
            move |tooltip| Message::TooltipFound {
                position,
                revision,
                tooltip,
            },
        )
    }

    fn show_number(&mut self, position: Position, number: i64) -> Task<Message> {
        if let Some(card) = self.numbers.card(number) {
            self.help.tooltip = Some(presswork_editor::Tooltip {
                position,
                text: self.card_text(number, card),
                code: false,
                docs: None,
            });
            return Task::none();
        }
        let Some(connection) = self.live.as_ref().map(|live| live.connection().clone()) else {
            return Task::none();
        };
        let organization = self.numbers.organization();
        self.numbers
            .fetch(number, organization, &connection, Message::NumberFound)
    }

    fn number_found(
        &mut self,
        number: i64,
        result: Result<Option<presswork_api::Reference>, server_dialog::Problem>,
    ) -> Task<Message> {
        self.numbers.found(number, result);
        let mut task = Task::none();
        if let Some(position) = self.help.hovered
            && self.numbers.at(position) == Some(number)
        {
            task = self.show_number(position, number);
        }
        if self.opening_number == Some(number) {
            self.opening_number = None;
            return Task::batch([task, self.open_number(number)]);
        }
        task
    }

    fn open_number(&mut self, number: i64) -> Task<Message> {
        let organization = self.links_organization();
        let target = match self.numbers.card(number) {
            Some(number_links::Card::Found(reference)) => reference.target.clone(),
            Some(number_links::Card::Missing) => {
                self.tell_missing(number);
                return Task::none();
            }
            None => {
                self.opening_number = Some(number);
                let Some(connection) = self.live.as_ref().map(|live| live.connection().clone())
                else {
                    return Task::none();
                };
                return self
                    .numbers
                    .fetch(number, organization, &connection, Message::NumberFound);
            }
        };
        self.open_target(organization, target)
    }

    fn suggestion_tip(&self, position: Position) -> Option<String> {
        let suggestion = self
            .editor
            .document()
            .suggestions()
            .iter()
            .find(|suggestion| suggestion.range.contains(&position))?;
        let mut args = FluentArgs::new();
        let author = if suggestion.author.is_empty() {
            self.localizer.text("suggestion-unknown-author")
        } else {
            suggestion.author.clone()
        };
        args.set("author", author);
        args.set(
            "time",
            suggestion_time(
                &self.localizer,
                suggestion.time,
                &jiff::tz::TimeZone::system(),
            ),
        );
        let id = match suggestion.kind {
            presswork_text::SuggestionKind::Insertion => "suggestion-insertion-tip",
            presswork_text::SuggestionKind::Deletion => "suggestion-deletion-tip",
        };
        Some(self.localizer.format(id, &args))
    }

    fn assist_analysis(&self) -> Option<Analysis> {
        self.pages_analysis
            .clone()
            .or_else(|| self.compiled.as_ref()?.analysis.clone())
    }

    fn tooltip_found(
        &mut self,
        position: Position,
        revision: u64,
        tooltip: Option<presswork_typst::Tooltip>,
    ) {
        if self.help.hovered != Some(position) || revision != self.editor.revision() {
            return;
        }
        self.help.tooltip = tooltip.map(|tooltip| {
            let (text, code) = match tooltip {
                presswork_typst::Tooltip::Text(text) => (text, false),
                presswork_typst::Tooltip::Code(code) => (first_lines(code), true),
            };
            presswork_editor::Tooltip {
                position,
                text,
                code,
                docs: None,
            }
        });
    }

    /// Marks the place of the cursor in the preview. The text of a caption can be
    /// on more than one page, and a place on the preferred page is first.
    fn follow_cursor(&mut self, preferred: Option<usize>) -> Task<Message> {
        let offset = self
            .pages_map_of_active()
            .to_compiled(self.cursor().offset());
        let points = self
            .pages_analysis
            .as_ref()
            .map_or_default(|analysis| analysis.jump_from_cursor(self.active_file(), offset));
        let point = points
            .iter()
            .find(|point| Some(point.page) == preferred)
            .or(points.first());
        match point.copied() {
            Some(point) => self.preview.show_point(point, Instant::now()),
            None => Task::none(),
        }
    }

    /// Shows the pages of the file that came into the editor. The cursor can be in code, and
    /// then the heading before it gives the place.
    fn show_file_in_preview(&mut self) -> Task<Message> {
        let offset = self
            .pages_map_of_active()
            .to_compiled(self.cursor().offset());
        let file = self.active_file();
        // No text is before the start of the file, so the search starts after its first letter.
        let point = self
            .pages_analysis
            .as_ref()
            .and_then(|analysis| {
                analysis
                    .jump_from_cursor(file, offset.max(1))
                    .first()
                    .copied()
            })
            .or_else(|| self.outline.place_near(file, offset));
        match point {
            Some(point) => self.preview.show_point(point, Instant::now()),
            None => Task::none(),
        }
    }

    fn jump_to_source(&mut self, point: PagePoint) -> Task<Message> {
        if self.explains_gap(point) {
            return Task::none();
        }
        match self.source_at(point) {
            Ok(offset) => {
                self.move_cursor(offset);
                Task::batch([
                    operation::focus(EDITOR),
                    self.follow_cursor(Some(point.page)),
                ])
            }
            Err(task) => task,
        }
    }

    fn source_at(&mut self, point: PagePoint) -> Result<usize, Task<Message>> {
        if matches!(self.compiler.backend(), Backend::Program(_)) {
            self.notice = Some(self.localizer.text("preview-jump-needs-engine"));
            return Err(Task::none());
        }
        let Some(jump) = self
            .pages_analysis
            .as_ref()
            .map(|analysis| analysis.jump_from_click(point))
        else {
            return Err(Task::none());
        };
        let (file, offset) = match jump {
            Some(Jump::Main(offset)) => (None, offset),
            Some(Jump::File(path, offset)) => (Some(path), offset),
            Some(Jump::Page(target)) => {
                return Err(self.preview.show_point(target, Instant::now()));
            }
            None => return Err(Task::none()),
        };
        if !self.open_source(file.as_deref()) {
            return Err(Task::none());
        }
        Ok(self
            .positions_map(Positions::Preview, file.is_none())
            .to_editor(offset, true))
    }

    fn snapped(&self, offset: usize) -> Position {
        let buffer = self.editor.document().buffer();
        let start = Position::new(offset.min(buffer.len()));
        buffer.position(buffer.line_column(start, Unit::Byte), Unit::Byte)
    }

    fn move_cursor(&mut self, offset: usize) {
        self.set_cursor(self.snapped(offset), false);
    }

    /// Moves the cursor. The pages stay where they are.
    fn set_cursor(&mut self, position: Position, extend: bool) {
        let action = presswork_editor::Action::MoveTo {
            position,
            extend,
            goal: None,
        };
        if let Err(error) = self.editor.perform(action, Instant::now()) {
            tracing::warn!(%error, "The cursor did not move");
        }
    }

    pub(crate) fn resume_session(&self) -> Task<Message> {
        let sessions = self.sessions.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || sessions.load())
                    .await
                    .ok()
                    .flatten()
            },
            Message::SessionLoaded,
        )
    }

    fn keep_session(
        &self,
        change: impl FnOnce(&dyn SessionStore) + Send + 'static,
    ) -> Task<Message> {
        let sessions = self.sessions.clone();
        Task::perform(
            async move {
                let _ = tokio::task::spawn_blocking(move || change(sessions.as_ref())).await;
            },
            |()| (),
        )
        .discard()
    }

    fn session_loaded(&mut self, saved: Option<SavedSession>) -> Task<Message> {
        let Some(saved) = saved else {
            return Task::none();
        };
        if self.live.is_some() {
            return Task::none();
        }
        let Ok(api) = presswork_client::Api::new(&saved.server) else {
            return self.keep_session(|store| store.forget());
        };
        tracing::info!("The kept server session is used");
        let connection = server_dialog::Connection {
            api,
            token: saved.token,
            user_name: saved.user_name,
        };
        self.use_connection(connection)
    }

    pub(crate) fn use_connection(
        &mut self,
        connection: server_dialog::Connection,
    ) -> Task<Message> {
        self.start_live(connection.clone());
        self.apply_suggesting();
        self.server_dialog.resume(connection).map(Message::Server)
    }

    fn start_live(&mut self, connection: server_dialog::Connection) {
        // The last session writes its unsent texts when it ends, and the new one gets them.
        self.live = None;
        let folder = self.beside.unsent_texts.as_deref();
        self.live = Some(LiveSession::with_unsent_texts(connection, folder));
    }

    fn end_session(&mut self) -> Task<Message> {
        let forget = self.keep_session(|store| store.forget());
        let closed = if self.server_project.is_some() {
            self.open_scratchpad()
        } else {
            Task::none()
        };
        self.live = None;
        self.close_team_panels();
        Task::batch([forget, closed])
    }

    /// The server ended the session. An open project stays, because it can have changes
    /// that the server does not have.
    fn session_expired(&mut self) -> Task<Message> {
        if self.server_project.is_none() {
            return self.end_session();
        }
        if let Some(live) = &mut self.live {
            live.sign_out();
        }
        self.close_team_panels();
        self.keep_session(|store| store.forget())
    }

    fn close_team_panels(&mut self) {
        self.settle_offers();
        self.admin = None;
        self.tasks = None;
        self.proofs = None;
        self.library = None;
        self.your_tasks = YourTasks::default();
        self.home.books = None;
        self.books = Books::default();
        self.wiki = Wiki::default();
        self.packages_view.set_teams(Vec::new());
    }

    fn server(&mut self, message: server_dialog::Message) -> Task<Message> {
        let mut kept = Task::none();
        if let server_dialog::Message::SignedIn(Ok(connection)) = &message
            && self.server_dialog.is_open()
        {
            let continues = self
                .live
                .as_mut()
                .is_some_and(|live| live.renew(connection));
            if !continues {
                if self.server_project.is_some() {
                    kept = self.open_scratchpad();
                }
                self.start_live(connection.clone());
            }
            self.settle_offers();
            self.your_tasks = YourTasks::default();
            self.home.books = None;
            self.apply_suggesting();
            let saved = SavedSession {
                server: connection.api.server().to_owned(),
                token: connection.token.clone(),
                user_name: connection.user_name.clone(),
            };
            kept = Task::batch([kept, self.keep_session(move |store| store.save(&saved))]);
        }
        match message {
            server_dialog::Message::SignOut => kept = self.end_session(),
            server_dialog::Message::Loaded(Err(server_dialog::Problem::Expired)) => {
                kept = self.session_expired();
            }
            _ => {}
        }
        let opened = match &message {
            server_dialog::Message::Made(Ok(document)) => Some(document.clone()),
            server_dialog::Message::OpenProject(project) => {
                self.server_dialog.main_document(*project)
            }
            _ => None,
        };
        let listed = matches!(message, server_dialog::Message::Loaded(Ok(_)));
        let chosen = match &message {
            server_dialog::Message::Choose(organization) => Some(organization.clone()),
            _ => None,
        };
        let dialog = self.server_dialog.update(message).map(Message::Server);
        if let Some(organization) = chosen {
            kept = Task::batch([kept, self.choose_organization(organization)]);
        }
        if listed {
            kept = Task::batch([
                kept,
                self.organizations_listed(),
                self.reopen_server_project(),
                self.teams_changed(),
                self.load_price(),
                self.fill_home(),
                self.check_open_project(),
            ]);
        }
        match opened {
            Some(document) => {
                Task::batch([kept, dialog, self.after_question(Pending::Server(document))])
            }
            None => Task::batch([kept, dialog]),
        }
    }

    fn load_channels(&self) -> Task<Message> {
        let Some(live) = &self.live else {
            return Task::none();
        };
        let Some(organization) = live.chat().map(Chat::organization) else {
            return Task::none();
        };
        let server_dialog::Connection { api, token, .. } = live.connection().clone();
        Task::perform(
            async move {
                api.channels(&token, organization)
                    .await
                    .map_err(server_dialog::problem)
            },
            move |result| Message::ChannelsLoaded(organization, result),
        )
    }

    fn load_chat_people(&self) -> Task<Message> {
        let Some(live) = &self.live else {
            return Task::none();
        };
        let Some(organization) = live.chat().map(Chat::organization) else {
            return Task::none();
        };
        let server_dialog::Connection {
            api,
            token,
            user_name,
        } = live.connection().clone();
        Task::perform(
            async move { api.members(&token, organization).await },
            move |result| {
                let people = result
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|member| member.name != user_name)
                    .map(|member| chat_panel::Person {
                        id: member.id,
                        name: member.name,
                    })
                    .collect();
                Message::ChatPeople(people)
            },
        )
    }

    fn channels_loaded(
        &mut self,
        organization: uuid::Uuid,
        result: Result<Vec<presswork_api::Channel>, server_dialog::Problem>,
    ) {
        match (result, &mut self.live) {
            (Ok(channels), Some(live)) => live.set_channels(organization, channels),
            (Err(problem), _) => self
                .chat
                .set_problem(server_dialog::problem_text(&problem, &self.localizer)),
            (Ok(_), None) => {}
        }
    }

    fn channel_created(&mut self, result: Result<presswork_api::Channel, server_dialog::Problem>) {
        match (result, &mut self.live) {
            (Ok(channel), Some(live)) => {
                live.add_channel(channel, true);
                self.chat.channel_made();
            }
            (Err(problem), _) => self
                .chat
                .channel_refused(server_dialog::problem_text(&problem, &self.localizer)),
            (Ok(_), None) => {}
        }
    }

    fn inbox_message(&mut self, message: inbox_panel::Message) -> Task<Message> {
        let Some(connection) = self.live.as_ref().map(|live| live.connection().clone()) else {
            return Task::none();
        };
        let opening = matches!(message, inbox_panel::Message::Toggle) && !self.inbox.is_open();
        let (task, opened) = self.inbox.update(message, &connection);
        let task = task.map(Message::Inbox);
        if opening {
            self.logs.update(log_panel::Message::Close);
            self.toolchains.close();
            self.chat.close();
            self.offline.close();
        }
        let Some(notification) = opened else {
            return task;
        };
        Task::batch([task, self.open_notification(&notification)])
    }

    fn queue_change(&mut self, unsent: offline_queue::Unsent) {
        if let Some(live) = &self.live {
            self.offline.push(live.connection(), unsent);
        }
    }

    /// A request can end without an answer while the live connection stays open. Then no
    /// new connection starts the queue again.
    fn queue_time(&self) -> Subscription<Message> {
        let waits = self.live.as_ref().is_some_and(|live| {
            live.is_connected() && self.offline.next_waiting(live.connection()).is_some()
        });
        if waits {
            iced::time::every(offline_queue::PAUSE).map(|_| Message::FlushQueue)
        } else {
            Subscription::none()
        }
    }

    fn flush_queue(&mut self) -> Task<Message> {
        if self.offline.sending {
            return Task::none();
        }
        let Some(live) = &self.live else {
            return Task::none();
        };
        let connection = live.connection().clone();
        let Some(entry) = self.offline.next_waiting(&connection).cloned() else {
            return Task::none();
        };
        self.offline.sending = true;
        let server_dialog::Connection { api, token, .. } = connection;
        Task::perform(
            async move {
                offline_queue::send(&api.once(entry.key), &token, &entry.change)
                    .await
                    .map_err(server_dialog::problem)
            },
            move |result| Message::QueueSent(entry.id, result),
        )
    }

    fn queue_sent(
        &mut self,
        id: u64,
        result: Result<offline_queue::Sent, server_dialog::Problem>,
    ) -> Task<Message> {
        self.offline.sending = false;
        match result {
            Ok(offline_queue::Sent::Ticket(ticket)) => {
                self.offline.sent(id);
                self.tickets.changed(*ticket);
            }
            Ok(offline_queue::Sent::Said) => self.offline.sent(id),
            Ok(offline_queue::Sent::Comment(task, comment)) => {
                self.offline.sent(id);
                if let Some(tasks) = &mut self.tasks {
                    tasks.commented(task, *comment);
                }
            }
            Ok(offline_queue::Sent::Deleted(task)) => {
                self.offline.sent(id);
                self.your_tasks.removed(task);
                if let Some(tasks) = &mut self.tasks {
                    tasks.removed(task);
                }
            }
            Ok(offline_queue::Sent::Task(task)) => {
                self.offline.sent(id);
                self.your_tasks.changed(&task);
                if let Some(tasks) = &mut self.tasks {
                    tasks.changed(*task);
                }
            }
            Err(server_dialog::Problem::Unreachable) => return Task::none(),
            Err(problem) => {
                let reason = server_dialog::problem_text(&problem, &self.localizer);
                self.offline.refused(id, reason);
            }
        }
        self.flush_queue()
    }

    fn team_message(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PythonCover(message) => return self.python_cover_message(message),
            Message::Shops(message) => return self.shops_message(message),
            Message::BookNumbers(project, result) => self.book_numbers_loaded(project, result),
            Message::BookNumberTaken(project, form, result) => {
                self.book_number_taken(project, form, result);
            }
            Message::LinkFound(organization, number, result) => {
                return self.link_found(organization, number, result);
            }
            Message::ChannelsLoaded(organization, result) => {
                self.channels_loaded(organization, result);
            }
            Message::ChannelCreated(result) => self.channel_created(result),
            Message::MemberRemoved(channel, person, result) => match (result, &mut self.live) {
                (Ok(()), Some(live)) => live.member_removed(channel, person),
                (Err(problem), _) => self
                    .chat
                    .set_problem(server_dialog::problem_text(&problem, &self.localizer)),
                (Ok(()), None) => {}
            },
            Message::ChannelGrown(result) => match (result, &mut self.live) {
                (Ok(channel), Some(live)) => live.add_channel(channel, false),
                (Err(problem), _) => self
                    .chat
                    .set_problem(server_dialog::problem_text(&problem, &self.localizer)),
                (Ok(_), None) => {}
            },
            Message::ChatPeople(people) => self.chat.set_people(people),
            Message::Wiki(message) => return self.wiki_message(message),

            Message::Offline(message) => return self.offline_message(&message),
            Message::FlushQueue => return self.flush_queue(),
            Message::QueueSent(id, result) => return self.queue_sent(id, result),
            Message::Admin(message) => return self.admin_message(message),
            Message::HouseStyle(organization, result) => {
                return self.house_style_loaded(organization, result);
            }
            Message::Support(message) => return self.support_message(message),
            Message::Table(message) => return self.table_message(message),
            Message::Lift(message) => return self.lift_message(message),
            Message::Archive(message) => return self.archive_message(message),
            Message::Draft(message) => return self.draft_message(message),
            Message::Design(message) => return self.design_message(message),
            Message::Cover(message) => return self.cover_message(message),
            Message::Corrections(message) => return self.corrections_message(message),
            Message::Errata(message) => return self.errata_message(message),
            Message::Details(message) => return self.details_message(message),
            Message::Document(message) => return self.document_message(message),
            Message::ShowCheck(check) => return self.show_check(check),
            Message::ShowFound(index) => return self.show_found(index),
            Message::ShowSourceProblem(index) => return self.show_source_problem(index),
            Message::ShowChapter(index) => return self.show_chapter(index),
            Message::ShowSource(file) => return self.show_project_source(file),
            Message::Source(message) => return self.source_message(message),
            Message::PictureDrawn(drawn) => {
                if let Some(picture) = &mut self.beside.picture {
                    picture.drawn(drawn);
                }
            }
            Message::Recognition(message) => return self.recognition_message(message),
            Message::Versions(message) => return self.versions_message(&message),
            Message::Image(message) => return self.image_message(message),
            Message::Measure => return self.measure(),
            Message::PasteOther => return self.paste_other(),
            Message::FileDropped(window, file) => {
                if window == self.main_window {
                    return self.file_dropped(file);
                }
            }
            Message::NewProject(message) => return self.new_project_message(&message),
            Message::Math(message) => return self.math_message(message),
            _ => {}
        }
        Task::none()
    }

    fn chat_file_event(&mut self, event: chat_files::Event) -> Task<Message> {
        let Some(live) = &self.live else {
            return Task::none();
        };
        let connection = live.connection().clone();
        match event {
            chat_files::Event::Picked(Some(picked)) => {
                if picked.content.len() > chat_files::MAX_FILE_BYTES {
                    self.chat
                        .set_problem(self.localizer.text("chat-file-too-large"));
                    return Task::none();
                }
                let Some((channel, reply_to)) = live.chat_target() else {
                    return Task::none();
                };
                return Task::perform(
                    chat_files::share(connection, channel, reply_to, picked),
                    |shared| Message::ChatFile(chat_files::Event::Shared(shared)),
                );
            }
            chat_files::Event::Shared(Err(problem)) => self
                .chat
                .set_problem(server_dialog::problem_text(&problem, &self.localizer)),
            chat_files::Event::Target(file, Some(path)) => {
                let name = file.name.clone();
                return Task::perform(chat_files::save(connection, file, path), move |saved| {
                    Message::ChatFile(chat_files::Event::Saved(name.clone(), saved))
                });
            }
            chat_files::Event::Saved(name, Ok(())) => {
                let mut args = FluentArgs::new();
                args.set("name", name);
                self.report(self.localizer.format("chat-file-saved", &args));
            }
            chat_files::Event::Saved(_, Err(failure)) => {
                let reason = match failure {
                    chat_files::Failure::Server(problem) => {
                        server_dialog::problem_text(&problem, &self.localizer)
                    }
                    chat_files::Failure::Disk(reason) => reason,
                };
                let mut args = FluentArgs::new();
                args.set("reason", reason);
                self.chat
                    .set_problem(self.localizer.format("chat-file-not-saved", &args));
            }
            _ => {}
        }
        Task::none()
    }

    fn offline_message(&mut self, message: &offline_queue::Message) -> Task<Message> {
        match message {
            offline_queue::Message::Toggle => {
                self.offline.toggle();
                if self.offline.is_open() {
                    self.logs.update(log_panel::Message::Close);
                    self.toolchains.close();
                    self.chat.close();
                    self.inbox.close();
                }
            }
            offline_queue::Message::Close => self.offline.close(),
            offline_queue::Message::Discard(id) => self.offline.discard(*id),
            offline_queue::Message::SendNow => {
                if let Some(live) = &self.live {
                    let connection = live.connection().clone();
                    self.offline.retry_refused(&connection);
                }
                return self.flush_queue();
            }
        }
        Task::none()
    }

    fn open_notification(&mut self, notification: &presswork_api::Notification) -> Task<Message> {
        if let Some(chat) = &notification.chat {
            return self.show_chat(Some(chat.organization), chat.channel, chat.thread);
        }
        if let Some(proof) = &notification.proof {
            return self.open_proof(notification.project_id, proof);
        }
        if let Some(annotation) = &notification.annotation {
            return self.open_annotation(annotation);
        }
        if let Some(permission) = &notification.permission {
            return self.open_permission(notification.project_id, permission);
        }
        if let Some(task) = &notification.task {
            return self.open_task(
                notification.project_id,
                task.project_name.clone(),
                Some(task.organization),
                task.task,
            );
        }
        self.open_ticket(
            notification.document_id,
            notification.project_id,
            notification.path.clone(),
            notification.ticket_id,
        )
    }

    fn open_task(
        &mut self,
        project: uuid::Uuid,
        project_name: String,
        organization: Option<uuid::Uuid>,
        task: uuid::Uuid,
    ) -> Task<Message> {
        let mut tasks = self
            .tasks
            .take()
            .filter(|tasks| tasks.project() == project)
            .unwrap_or_else(|| TaskList::new(project, project_name, organization));
        tasks.reveal(task);
        self.tasks = Some(tasks);
        self.plan = PlanList::Project;
        self.select_workspace(Workspace::Plan)
    }

    fn open_ticket(
        &mut self,
        document_id: uuid::Uuid,
        project_id: uuid::Uuid,
        path: String,
        ticket_id: uuid::Uuid,
    ) -> Task<Message> {
        // The tickets are beside the pages while a person comments on them.
        let own_path = self
            .server_project
            .as_ref()
            .filter(|_| self.workspace == Workspace::Typeset && self.preview.is_commenting())
            .and_then(|server| server.path_of(document_id))
            .map(Path::to_path_buf);
        if own_path.is_none() {
            self.show_workspace(Workspace::Write);
        }
        self.side_toggles(true);
        self.tickets.reveal(document_id, ticket_id);
        let open = self
            .live
            .as_ref()
            .and_then(LiveSession::document)
            .is_some_and(|document| document.id == document_id);
        if open {
            return self.show_ticket_text();
        }
        if let Some(path) = own_path {
            self.open_file(&path);
            return Task::none();
        }
        let document = Document {
            id: document_id,
            project_id,
            path,
        };
        self.after_question(Pending::Server(document))
    }

    fn select_workspace(&mut self, workspace: Workspace) -> Task<Message> {
        tracing::debug!(?workspace, "Workspace selected");
        self.admin = None;
        self.show_workspace(workspace);
        match workspace {
            Workspace::Home => self.reload_projects(),
            Workspace::Plan => self.load_plan(),
            Workspace::Research => {
                self.find_sources();
                self.load_library()
            }
            Workspace::Publish => {
                self.show_own_proofs();
                Task::batch([self.load_proofs(), self.load_price(), self.check_cover()])
            }
            _ => Task::none(),
        }
    }

    fn show_workspace(&mut self, workspace: Workspace) {
        if workspace != self.workspace {
            self.preview.keep_position();
            self.end_repair();
        }
        self.workspace = workspace;
    }

    fn show_plan(&mut self, list: PlanList) -> Task<Message> {
        self.plan = list;
        self.load_plan()
    }

    fn load_plan(&mut self) -> Task<Message> {
        if self.shows_books() {
            return self.load_books();
        }
        if self.shows_wiki() {
            return self.load_wiki();
        }
        let shows_yours = self.shows_your_tasks();
        match (&mut self.tasks, &self.live) {
            (_, Some(live)) if shows_yours => {
                YourTasks::load(live.connection()).map(Message::YourTasks)
            }
            (Some(tasks), Some(live)) => tasks.load(live.connection()).map(Message::Tasks),
            _ => Task::none(),
        }
    }

    fn refresh_task(&mut self, task: uuid::Uuid) -> Task<Message> {
        if self.workspace != Workspace::Plan {
            return Task::none();
        }
        if self.shows_your_tasks() {
            return self.load_plan();
        }
        match (&self.tasks, &self.live) {
            (Some(tasks), Some(live)) if tasks.is_open(task) => {
                tasks.load_comments(live.connection()).map(Message::Tasks)
            }
            _ => Task::none(),
        }
    }

    fn shows_your_tasks(&self) -> bool {
        self.live.is_some()
            && self.plan != PlanList::Books
            && !self.shows_wiki()
            && (self.tasks.is_none() || self.plan == PlanList::Yours)
    }

    fn your_tasks_message(&mut self, message: your_tasks::Message) -> Task<Message> {
        if let your_tasks::Message::Queued(change) = &message {
            self.queue_change(change.clone());
        }
        let Some(live) = &self.live else {
            return Task::none();
        };
        let (task, opened) = self.your_tasks.update(message, live.connection());
        let task = task.map(Message::YourTasks);
        let open = match opened {
            None => return task,
            Some(your_tasks::Opened::Task(opened)) => self.open_task(
                opened.task.project_id,
                opened.project_name,
                Some(opened.organization_id),
                opened.task.id,
            ),
            Some(your_tasks::Opened::Ticket(opened)) => self.open_ticket(
                opened.ticket.document_id,
                opened.project_id,
                opened.path,
                opened.ticket.id,
            ),
        };
        Task::batch([task, open])
    }

    /// The page of the plan in its island, with the panels at its sides.
    fn plan_area(&self) -> Option<Element<'_, Message>> {
        let yours = self.shows_your_tasks();
        let (before, list, beside) = if self.shows_books() {
            let books = self.books.view(&self.localizer).map(Message::Books);
            let details = self.books.details(&self.localizer);
            (None, books, details.map(|panel| panel.map(Message::Books)))
        } else if self.shows_wiki() {
            let (page, history) = self.wiki_view();
            (None, page, history)
        } else if yours {
            let tasks = self.your_tasks.view(&self.localizer);
            (None, tasks.map(Message::YourTasks), None)
        } else {
            let tasks = self.tasks.as_ref()?;
            let parts = tasks.view(&self.localizer, self.project_tickets());
            let parts = parts.map(Message::Tasks);
            (parts.before, parts.page, parts.beside)
        };
        let framed = |page| {
            let beside = beside.map(|panel| island::panel(entrance(panel, Ground::Panel)));
            row![]
                .push(before.map(island::panel))
                .push(island(page))
                .push(beside)
                .spacing(size::ISLAND_GAP)
                .into()
        };
        if self.live.is_none() {
            return Some(framed(list));
        }
        let shown = if self.shows_books() {
            PlanList::Books
        } else if self.shows_wiki() {
            PlanList::Wiki
        } else if yours {
            PlanList::Yours
        } else {
            PlanList::Project
        };
        let tab = |name: &str, plan: PlanList| {
            presswork_ui::widget::tab(self.localizer.text(name), shown == plan)
                .on_press(Message::ShowPlan(plan))
        };
        let tabs = container(
            row![tab("your-tasks-title", PlanList::Yours)]
                .push(
                    self.tasks
                        .is_some()
                        .then(|| tab("your-tasks-project", PlanList::Project)),
                )
                .push(tab("books-tab", PlanList::Books))
                .push(self.has_wiki().then(|| tab("wiki-tab", PlanList::Wiki)))
                .spacing(gap::XS),
        )
        .padding([0.0, gap::M])
        .center_y(size::HEADER)
        .width(Fill);
        Some(framed(column![tabs, hairline(), list].into()))
    }

    fn task_message(&mut self, message: task_list::Message) -> Task<Message> {
        if let task_list::Message::Link(link) = message {
            let organization = self.tasks.as_ref().and_then(TaskList::organization);
            return self.follow_link(organization, link);
        }
        if let task_list::Message::OpenTicket { document, ticket } = message {
            return self.open_project_ticket(document, ticket);
        }
        if let task_list::Message::ResolveTicket(id) = message {
            let resolved = ticket_panel::Message::SetState(id, TicketState::Resolved);
            return self.ticket_message(resolved);
        }
        if let task_list::Message::Queued(change) = &message {
            self.queue_change(change.clone());
        }
        if matches!(message, task_list::Message::OpenTemplates) {
            return self.open_templates();
        }
        match (&mut self.tasks, &self.live) {
            (Some(tasks), Some(live)) => {
                tasks.set_account(self.server_dialog.account(tasks.organization()));
                tasks.update(message, live.connection()).map(Message::Tasks)
            }
            _ => Task::none(),
        }
    }

    fn open_templates(&mut self) -> Task<Message> {
        let (Some(tasks), Some(live)) = (&mut self.tasks, &self.live) else {
            return Task::none();
        };
        tasks.set_account(self.server_dialog.account(tasks.organization()));
        tasks
            .open_templates(live.connection(), &self.localizer)
            .map(Message::Tasks)
    }

    fn share(&mut self, changes: &ChangeSet) {
        if self.server_project.is_some()
            && let Some(file) = self.file.clone()
        {
            self.share_in(&file, changes);
        }
    }

    fn live_event(&mut self, event: live_session::Event) -> Task<Message> {
        if matches!(event, live_session::Event::SignedOut) {
            if !self.is_signed_in() {
                return Task::none();
            }
            let expired = Err(server_dialog::Problem::Expired);
            return self.server(server_dialog::Message::Loaded(expired));
        }
        if let live_session::Event::Received(ServerMessage::TicketChanged { ticket }) = event {
            self.your_tasks.ticket_changed(&ticket);
            self.tickets.changed(*ticket);
            return Task::none();
        }
        if let live_session::Event::Received(ServerMessage::FilesChanged { project }) = event {
            return self.list_server_project(Some(project));
        }
        if let live_session::Event::Received(ServerMessage::ProofChanged { project, proof }) = event
        {
            return self.refresh_proof(project, proof);
        }
        if let live_session::Event::Received(ServerMessage::AnnotationsChanged { edition }) = event
        {
            return self.refresh_annotations(Some(edition));
        }
        if let live_session::Event::Received(ServerMessage::TextFixesChanged { edition }) = event {
            return self.refresh_text_fixes(edition);
        }
        if let live_session::Event::Received(ServerMessage::PackagesChanged { organization }) =
            event
        {
            let packages = self.team_packages_changed(organization);
            return Task::batch([packages, self.refresh_archive(organization)]);
        }
        if let live_session::Event::Received(
            ServerMessage::ProjectsChanged { organization }
            | ServerMessage::AccessChanged { organization },
        ) = event
        {
            return self.projects_changed(organization);
        }
        if let live_session::Event::Received(ServerMessage::WikiChanged { organization }) = event {
            return self.wiki_changed(organization);
        }
        if let live_session::Event::Received(ServerMessage::Notified { notification }) = event {
            let task = notification.task.as_ref().map(|notice| notice.task);
            let is_assigned = notification.kind == NotificationKind::Assigned;
            let is_answer = notification.kind == NotificationKind::PermissionAnswered;
            self.inbox.arrived(*notification);
            if is_answer {
                return self.load_price();
            }
            if is_assigned && self.workspace == Workspace::Home {
                return self.load_home();
            }
            if is_assigned && self.workspace == Workspace::Plan && self.shows_your_tasks() {
                return self.load_plan();
            }
            return task.map_or_else(Task::none, |task| self.refresh_task(task));
        }
        let inbox = match (&event, &self.live) {
            (live_session::Event::Connected(_), Some(live)) => {
                InboxPanel::load(live.connection()).map(Message::Inbox)
            }
            _ => Task::none(),
        };
        let flush = if matches!(event, live_session::Event::Connected(_)) {
            self.offline.sending = false;
            Task::batch([
                self.flush_queue(),
                self.catch_up(),
                self.list_server_project(None),
                self.refresh_annotations(None),
                self.load_price(),
                self.reload_wiki(),
            ])
        } else {
            Task::none()
        };
        let before = self.server_age();
        let shared = self.share_live_event(event);
        self.tell_server_age(before);
        Task::batch([inbox, flush, shared])
    }

    fn share_live_event(&mut self, event: live_session::Event) -> Task<Message> {
        if let live_session::Event::Received(ServerMessage::WorkChanged { work }) = &event {
            let changed = self
                .library
                .as_mut()
                .is_some_and(|library| library.changed((**work).clone()));
            return if changed {
                self.give_bibliography()
            } else {
                Task::none()
            };
        }
        let Some(live) = &mut self.live else {
            return Task::none();
        };
        let waited = !live.is_complete();
        match live.event(event) {
            Ok(Some(arrived)) => {
                return match self.arrived_in_the_wiki(arrived) {
                    Some(arrived) => self.remote_text(arrived, waited),
                    None => Task::none(),
                };
            }
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, "A live change was not applied"),
        }
        Task::none()
    }

    fn save(&mut self) {
        if self.server_project.is_some() {
            self.keep_server_files();
            return;
        }
        if let Some(file) = self.file.clone() {
            self.save_files(&[file]);
        }
    }

    fn save_all(&mut self) {
        if self.server_project.is_some() {
            self.keep_server_files();
            return;
        }
        let changed: Vec<PathBuf> = self.changed_files();
        self.save_files(&changed);
    }

    fn save_files(&mut self, files: &[PathBuf]) {
        let Some(root) = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf())
        else {
            return;
        };
        let (mut outside, mut problem) = (false, None);
        for file in files {
            let (editor, saved) = if self.file.as_ref() == Some(file) {
                (&self.editor, &mut self.saved)
            } else if let Some(open) = self.others.get_mut(file) {
                (&open.editor, &mut open.saved)
            } else {
                continue;
            };
            match outside::save_over(&root, file, editor, &mut self.autosave) {
                Ok(outside::Written::Saved) => *saved = editor.revision(),
                Ok(outside::Written::Waits) => outside = true,
                Err(error) => problem = Some(error.text(&self.localizer)),
            }
        }
        self.tell_save(problem);
        self.settle_offers();
        if outside {
            self.offer_disk();
        }
        self.keep_unsaved();
    }

    fn is_saved(&self) -> bool {
        self.project.is_none()
            || self.server_project.is_some()
            || (self.editor.revision() == self.saved
                && self
                    .others
                    .values()
                    .all(|open| open.editor.revision() == open.saved))
    }

    fn changed_files(&self) -> Vec<PathBuf> {
        if self.server_project.is_some() {
            return Vec::new();
        }
        let mut changed: Vec<PathBuf> = self
            .others
            .iter()
            .filter(|(_, open)| open.editor.revision() != open.saved)
            .map(|(path, _)| path.clone())
            .collect();
        if self.editor.revision() != self.saved
            && let Some(file) = &self.file
        {
            changed.push(file.clone());
        }
        changed.sort();
        changed
    }

    fn choice(&self) -> Option<Choice> {
        let project = self.project.as_ref()?;
        let Some(pin) = project.manifest().typst.as_deref() else {
            return Some(Choice::Engine(Engine::Embedded));
        };
        Some(match parse_pin(pin) {
            Ok(pin) => Choice::Engine(choose(
                Some(&pin),
                self.toolchains.embedded(),
                self.toolchains.installed(),
            )),
            Err(_) => Choice::InvalidPin(pin.to_owned()),
        })
    }

    fn layout(&self) -> PageLayout {
        match &self.project {
            Some(project) if !project.manifest().typst_corrections => PageLayout::Official,
            _ => PageLayout::Corrected,
        }
    }

    fn refinements(&self) -> Refinements {
        let project = self.project.as_ref();
        project.map_or_else(Refinements::default, |project| {
            presswork_typst::refinements(project.manifest())
        })
    }

    /// The official pages, and the pages of an installed Typst, have no settings.
    fn page_settings(&self) -> Option<PageSettings> {
        let manifest = self.project.as_ref()?.manifest();
        let corrected = manifest.typst_corrections && self.compiler.backend().is_embedded();
        corrected.then_some(manifest.pages)
    }

    fn backend(&self) -> Backend {
        match self.choice() {
            None | Some(Choice::Engine(Engine::Embedded)) => {
                Backend::Embedded(self.layout(), self.refinements())
            }
            Some(Choice::Engine(Engine::Managed(version))) => self
                .toolchains
                .executable(&version)
                .map_or(Backend::Unavailable, |path| {
                    Backend::Program(Program::new(path, version))
                }),
            Some(Choice::Engine(Engine::Missing(_)) | Choice::InvalidPin(_)) => {
                Backend::Unavailable
            }
        }
    }

    fn sync_backend(&mut self) -> Task<Message> {
        let backend = self.backend();
        let same_engine = backend.is_embedded() && self.compiler.backend().is_embedded();
        if !self.compiler.set_backend(backend) {
            return Task::none();
        }
        tracing::info!(backend = ?self.compiler.backend(), "Typst engine changed");
        // The preview keeps its place, so that the user can compare the two layouts of a page.
        if !same_engine {
            self.clear_pages();
        }
        self.request_compile()
    }

    fn preview_text(&self) -> String {
        if self.compiler.backend() != &Backend::Unavailable {
            return self.localizer.text("preview-empty");
        }
        match self.choice() {
            Some(Choice::InvalidPin(_)) => self.localizer.text("preview-invalid-pin"),
            _ => self.localizer.text("preview-empty"),
        }
    }

    fn preview_area(&self) -> Element<'_, Message> {
        if self.compiler.backend() == &Backend::Unavailable
            && let Some(Choice::Engine(Engine::Missing(pin))) = self.choice()
        {
            return self.missing_typst(pin);
        }
        let words = preview_words(&self.localizer, self.preview_text());
        self.preview.view(words, Message::Preview)
    }

    fn missing_typst(&self, pin: VersionReq) -> Element<'_, Message> {
        let mut args = FluentArgs::new();
        args.set("pin", pin_text(&pin));
        let install = toolchain_panel::Message::InstallPinned(pin);
        let content = column![
            text(self.localizer.format("preview-needs-typst", &args))
                .style(style::muted)
                .width(DESCRIPTION_WIDTH)
                .align_x(Horizontal::Center),
            dialog_button(self.localizer.text("toolchains-install"), style::primary)
                .on_press_maybe(
                    (!self.toolchains.is_busy()).then_some(Message::Toolchains(install))
                ),
        ]
        .spacing(gap::M)
        .align_x(Horizontal::Center);
        container(content).center(Fill).style(style::page).into()
    }

    fn open_personal_words(&mut self) {
        if !self.proofreader.has_personal_list() {
            self.notice = Some(self.localizer.text("proofreading-personal-unavailable"));
            return;
        }
        let mut args = FluentArgs::new();
        match self.proofreader.personal_list_file() {
            Ok(path) => {
                if !links::open_file(&path) {
                    args.set("path", path.display().to_string());
                    self.notice = Some(
                        self.localizer
                            .format("proofreading-personal-open-error", &args),
                    );
                }
            }
            Err(error) => {
                tracing::warn!(%error, "The personal dictionary was not made");
                args.set("error", sentence(&error.to_string()));
                self.notice = Some(self.localizer.format("proofreading-personal-error", &args));
            }
        }
    }

    fn use_room_after_italics(&mut self, on: bool) -> Task<Message> {
        let Some(project) = &mut self.project else {
            return Task::none();
        };
        if let Err(error) = project.set_room_after_italics(on) {
            tracing::warn!(%error, "The page setting was not written");
            let mut args = FluentArgs::new();
            args.set("error", sentence(&error.to_string()));
            self.notice = Some(self.localizer.format("typeset-setting-error", &args));
            return Task::none();
        }
        let shared = self.send_manifest();
        Task::batch([shared, self.sync_backend()])
    }

    fn use_typst(&mut self, version: &Version, layout: PageLayout) {
        let Some(project) = &mut self.project else {
            return;
        };
        let corrections = layout == PageLayout::Corrected;
        match project.set_typst(&format!("={version}"), corrections) {
            Ok(()) => tracing::info!(%version, corrections, "Typst pin written"),
            Err(error) => {
                tracing::warn!(%error, %version, "Typst pin not written");
                let mut args = FluentArgs::new();
                args.set("error", sentence(&error.to_string()));
                self.notice = Some(self.localizer.format("toolchains-pin-error", &args));
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn compile_now(&mut self) {
        self.follow_repositories();
        self.use_tried_package();
        let (sources, map, revision, files) = self.compile_sources();
        self.keep_compile_texts();
        let result = self.compiler.run_now(sources);
        let _ = self.update(compiled(
            self.compiler.generation(),
            revision,
            result,
            map,
            files,
        ));
        if let Some(output) = self.compiled.clone().filter(|output| output.has_pages()) {
            let (settings, profiles) = self.check_inputs();
            let checks = run_checks(&output, &settings, &profiles);
            self.apply_checks(self.checks_run, Some(checks));
        }
        self.find_quotes_now();
        self.preview.render_now();
    }

    /// Runs the tasks for the help at the text, because `send` drops them.
    #[cfg(test)]
    pub(crate) fn help_now(&mut self, typed: bool, accepted: bool) {
        let mut help = Vec::new();
        if typed {
            help.push(self.request_completions(false));
        }
        if typed || accepted || self.help.hint.is_some() {
            help.push(self.request_hint());
        }
        for found in crate::testing::run_task(Task::batch(help)) {
            send(self, found);
        }
    }

    /// The film must be the same each time, and this time is not.
    #[cfg(test)]
    pub(crate) fn forget_compile_time(&mut self) {
        self.compiler.compiled_in = None;
    }

    #[cfg(test)]
    pub(crate) fn keep_server_projects_in(&mut self, folder: PathBuf) {
        self.server_folder = Some(folder);
    }

    #[cfg(test)]
    pub(crate) fn stand_on_day(&mut self, today: jiff::civil::Date) {
        if let Some(tasks) = &mut self.tasks {
            tasks.stand_on_day(today);
        }
    }

    #[cfg(test)]
    pub(crate) fn page_picture(&self, page: usize, scale: f32) -> presswork_typst::PageImage {
        let document = self.pages_analysis.as_ref().unwrap().shared_document();
        presswork_typst::render_page(document.unwrap(), page, scale, false).unwrap()
    }

    #[cfg(test)]
    pub(crate) fn text_error(&self) -> Option<&str> {
        let output = self.compiled.as_ref()?;
        compiling::first_error(output).map(|error| error.message.as_str())
    }

    #[cfg(test)]
    pub(crate) fn pages_are_late(&self) -> bool {
        self.is_late()
    }

    #[cfg(test)]
    pub(crate) fn layout_of_the_pages(&self) -> Option<presswork_typst::Layout> {
        self.pages_analysis.as_ref().and_then(Analysis::layout)
    }

    /// Does the work of the timer that saves the text. Returns `true` if it saved all files.
    #[cfg(test)]
    pub(crate) fn saves_at(&mut self, now: Instant) -> bool {
        if self.unsaved_editors().next().is_none() {
            return false;
        }
        self.unsaved_tick(now);
        self.unsaved_editors().next().is_none()
    }

    #[cfg(test)]
    pub(crate) fn render_pages_now(&mut self) {
        self.preview.render_now();
        self.docs_view.render_now();
    }

    /// The lower right corner of the first picture on the first page, in points.
    #[cfg(test)]
    pub(crate) fn picture_corner(&self) -> (f64, f64) {
        let pictures = self.pages_analysis.as_ref().unwrap().pictures(0);
        let area = pictures[0].area;
        (area.x + area.width, area.y + area.height)
    }

    fn show_output(
        &mut self,
        generation: u64,
        revision: u64,
        output: Arc<Output>,
        map: SourceMap,
        files: Vec<FileSnapshot>,
    ) -> Task<Message> {
        if generation != self.compiler.generation() {
            return Task::none();
        }
        self.compiled_revision = Some(revision);
        self.compiled_map = map;
        self.compiled_files = files;
        self.compile_texts_are_used();
        tracing::debug!(
            duration_ms = output.duration.as_millis(),
            diagnostics = output.diagnostics.len(),
            "Compiled"
        );
        self.end_repair();
        self.preview.show(&output, compiler::SCALE);
        let pages = self.preview.render(Message::PagesRendered);
        let problem = self.show_compile_problem(&output);
        let mut checks = Task::none();
        if output.has_pages() {
            self.pages_analysis.clone_from(&output.analysis);
            self.pages_map.clone_from(&self.compiled_map);
            self.page_comments = None;
            self.outline.set_analysis(self.pages_analysis.as_ref());
            self.show_index();
            checks = self.start_checks(Arc::clone(&output));
            self.publish.document_is_good();
        }
        let duration = output.duration;
        let proofread = if output.has_pages() {
            self.proofread()
        } else {
            Task::none()
        };
        let typeset = output.has_pages();
        self.compiled = Some(output);
        let compare = if typeset {
            Task::batch([
                self.compare_pages_again(),
                self.refresh_quotations(),
                self.follow_quotes(),
            ])
        } else {
            Task::none()
        };
        if self.pane == Pane::Packages {
            self.read_own_packages();
        }
        let again = if self.compiler.finish(duration) {
            self.start_compile()
        } else if self.compiled_analysis().is_some() {
            self.compile_opened()
        } else {
            Task::none()
        };
        Task::batch([pages, checks, proofread, compare, problem, again])
    }

    fn check_inputs(&self) -> (TypesetSettings, Vec<ExportProfile>) {
        let profiles = self.project.as_ref().map_or_else(
            || vec![ExportProfile::named("PDF", ExportFormat::Pdf)],
            |project| export_profiles(project).0,
        );
        (self.typeset_settings(), profiles)
    }

    fn start_checks(&mut self, output: Arc<Output>) -> Task<Message> {
        self.checks_run += 1;
        let run = self.checks_run;
        let (settings, profiles) = self.check_inputs();
        let (sender, receiver) = futures::channel::oneshot::channel();
        let spawned = presswork_typst::thread("checks").spawn(move || {
            let _ = sender.send(run_checks(&output, &settings, &profiles));
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "The check thread did not start");
            return Task::none();
        }
        Task::perform(async move { receiver.await.ok() }, move |checks| {
            Message::Checked { run, checks }
        })
    }

    fn apply_checks(&mut self, run: u64, checks: Option<Checks>) {
        let Some(checks) = checks.filter(|_| run == self.checks_run) else {
            return;
        };
        self.end_repair();
        self.quality = checks.quality;
        self.beside.words.set_document(checks.words);
        self.note_size();
        self.preview.set_baseline_grid(checks.grid);
        self.shown_problem = None;
        let marks = self.problem_marks(&checks.preflight);
        self.preview.set_problem_marks(marks);
        self.publish.set_found(checks.preflight, &self.localizer);
        self.follow_pages(checks.pages);
    }

    fn typeset_settings(&self) -> TypesetSettings {
        self.project
            .as_ref()
            .map_or_default(|project| project.manifest().typeset)
    }

    fn problem_marks(&self, preflight: &[(String, Problem)]) -> Vec<ProblemMark> {
        let layout = self.quality.iter().filter_map(|problem| {
            problem_mark(
                problem,
                problem_sentence(problem, &self.localizer),
                Severity::Warning,
            )
        });
        let preflight = preflight.iter().filter_map(|(profile, problem)| {
            let text = profile_sentence(profile, problem, &self.localizer);
            problem_mark(problem, text, Severity::Error)
        });
        layout.chain(preflight).collect()
    }

    fn toolchain_message(&mut self, message: toolchain_panel::Message) -> Task<Message> {
        if let toolchain_panel::Message::Use(version, layout) = &message {
            self.use_typst(version, *layout);
            let shared = self.send_manifest();
            return Task::batch([shared, self.sync_backend()]);
        }
        let toggled = matches!(
            message,
            toolchain_panel::Message::Toggle | toolchain_panel::Message::InstallPinned(_)
        );
        let dictionaries = matches!(
            &message,
            toolchain_panel::Message::Dictionaries(message) if message.changes_dictionaries()
        );
        let task = self.toolchains.update(message);
        if toggled && self.toolchains.is_open() {
            self.logs.update(log_panel::Message::Close);
            self.chat.close();
            self.inbox.close();
            self.offline.close();
        }
        let sync = self.sync_backend();
        let reload = if dictionaries {
            self.load_dictionaries()
        } else {
            Task::none()
        };
        Task::batch([task.map(Message::Toolchains), sync, reload])
    }

    fn read_project_files(&mut self) {
        self.proofreader.read_personal();
        let Some(project) = &self.project else {
            return;
        };
        self.proofreader
            .set_source_checks(&project.manifest().source);
        if let Some(error) = self.proofreader.read_project(project.root()) {
            self.notice = Some(proofreading::style_error_text(&self.localizer, &error));
        }
    }

    fn proofread(&mut self) -> Task<Message> {
        self.read_project_files();
        let (Some(analysis), Some(revisions)) = (self.pages_analysis.clone(), self.revisions())
        else {
            return Task::none();
        };
        self.proofreader
            .check(analysis, revisions)
            .map(Message::Proofreading)
    }

    fn revisions(&self) -> Option<proofreading::Revisions> {
        Some(proofreading::Revisions {
            main: self.compiled_revision?,
            files: self
                .compiled_files
                .iter()
                .map(|snapshot| (snapshot.path.clone(), snapshot.revision))
                .collect(),
        })
    }

    fn proofreading_message(&mut self, message: proofreading::Message) -> Task<Message> {
        let loaded = matches!(message, proofreading::Message::Loaded(_));
        let task = self.proofreader.update(message).map(Message::Proofreading);
        if loaded {
            let dictionaries = self.proofreader.dictionaries();
            if let Some(source) = &mut self.beside.source {
                source.set_dictionaries(Arc::clone(&dictionaries));
            }
            if let Some(library) = &mut self.library {
                library.set_dictionaries(dictionaries);
            }
            return Task::batch([task, self.proofread()]);
        }
        task
    }

    pub(crate) fn load_dictionaries(&self) -> Task<Message> {
        proofreading::load_task(self.toolchains.dictionary_root()).map(Message::Proofreading)
    }

    #[cfg(test)]
    pub(crate) fn suggest_as(&mut self, author: &str) {
        self.edit_mode = EditMode::Suggest;
        self.editor.set_suggesting(Some(author.to_owned()));
    }

    #[cfg(test)]
    pub(crate) fn set_personal_list(&mut self, path: PathBuf) {
        self.proofreader.set_personal_list(Some(path));
    }

    #[cfg(test)]
    pub(crate) fn correct_now(&mut self) {
        let revision = self.editor.revision();
        if let Some(Correction::Spelling {
            range,
            word,
            language,
        }) = self.correction_here(revision)
        {
            let suggestions = futures::executor::block_on(proofreading::suggestions(
                self.proofreader.dictionaries(),
                word.clone(),
                language,
            ));
            self.corrections_found(revision, range, suggestions, Some(word));
        } else {
            let _ = self.request_corrections();
        }
    }

    #[cfg(test)]
    pub(crate) fn proofread_now(&mut self) {
        self.read_project_files();
        if let (Some(analysis), Some(revisions)) = (self.pages_analysis.clone(), self.revisions()) {
            self.proofreader.check_now(&analysis, revisions);
        }
    }

    fn compile_failed(&mut self, generation: u64, revision: u64, error: &str) -> Task<Message> {
        tracing::warn!(%error, "The Typst program did not compile");
        let output = Arc::new(self.failed_output(error));
        self.show_output(
            generation,
            revision,
            output,
            SourceMap::default(),
            Vec::new(),
        )
    }

    fn failed_output(&self, error: &str) -> Output {
        let mut args = FluentArgs::new();
        args.set("error", sentence(error));
        Output {
            diagnostics: vec![Diagnostic {
                severity: Severity::Error,
                source: None,
                line: None,
                message: self.localizer.format("preview-program-error", &args),
                hints: Vec::new(),
            }],
            ..Output::default()
        }
    }

    pub(crate) fn title(&self) -> String {
        self.localizer.text("app-title")
    }

    pub(crate) fn theme(&self) -> Theme {
        let mode = self.appearance.brightness().mode(self.mode);
        self.appearance.scheme().theme(mode)
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        let action = pace::name(&message);
        let start = Instant::now();
        let task = self.act(message);
        self.beside.pace.end(action, start.elapsed());
        task
    }

    fn act(&mut self, message: Message) -> Task<Message> {
        let side = self.open_side_tools();
        let shown = self.shown_form();
        let covered = self.covers_text();
        let manifest = self.saved_manifest();
        let mut task = self.handle(message);
        if self.saved_manifest() != manifest {
            task = Task::batch([task, self.follow_manifest()]);
        }
        let task = Task::batch([
            self.focus_text_again(covered).chain(task),
            self.focus_new_form(shown),
            self.show_active_tab(),
            self.show_open_file(),
            self.show_current_heading(),
            self.close_empty_reader_window(),
        ]);
        self.keep_one_in_each_group(&side);
        self.list_notice();
        let document = self.follow_document();
        let task = Task::batch([task, self.follow_server_project(), document]);
        if let Some(live) = &mut self.live {
            live.watch_chat(self.chat.is_open());
        }
        self.find.refresh(&self.editor);
        let colors = ui_theme::colors(&self.theme());
        let live = self.live.as_mut().and_then(|live| {
            let document = live.document()?.id;
            Some((live, document))
        });
        self.people.refresh(live, &self.editor, colors);
        let wiki = self.refresh_wiki(colors);
        if let Some(history) = &mut self.history {
            history.refresh(&self.editor);
        }
        self.follow_versions();
        self.beside.words.refresh(&self.editor);
        self.numbers.refresh(&self.editor);
        self.related.refresh(&self.editor);
        self.refresh_page_comments();
        self.follow_corrections();
        self.follow_scan_fixes();
        if self.project_search.needs_search(self.project.as_ref()) {
            self.search_project();
        }
        self.project_search
            .refresh(self.file.as_deref(), &self.editor);
        if self.in_scratchpad() {
            self.scratchpad.keep_soon(&self.editor);
        }
        self.keep_edit();
        Task::batch([task, wiki, self.fetch_related_numbers(), self.check_file()])
    }

    fn related_section(&self) -> std::ops::Range<usize> {
        self.related.section_at(self.cursor().offset()).0
    }

    fn fetch_related_numbers(&mut self) -> Task<Message> {
        if !self.related.is_open() || self.tickets.document().is_none() {
            return Task::none();
        }
        let Some(connection) = self.live.as_ref().map(|live| live.connection().clone()) else {
            return Task::none();
        };
        let range = self.related_section();
        let organization = self.numbers.organization();
        let tasks: Vec<Task<Message>> = self
            .numbers
            .in_range(&range)
            .into_iter()
            .map(|number| {
                self.numbers
                    .fetch(number, organization, &connection, Message::NumberFound)
            })
            .collect();
        Task::batch(tasks)
    }

    fn collect_related(&self) -> related_panel::Related {
        let (range, heading) = self.related.section_at(self.cursor().offset());
        related_panel::Related {
            section: heading.map(|heading| heading.title.clone()),
            tickets: self.related_tickets(&range),
            references: self.related_references(&range),
            citations: self.related_citations(&range),
        }
    }

    fn related_tickets(&self, range: &std::ops::Range<usize>) -> Vec<related_panel::Item> {
        let Some(live) = &self.live else {
            return Vec::new();
        };
        self.tickets
            .open_tickets()
            .filter(|ticket| {
                live.place(&ticket.anchor).is_some_and(|place| {
                    !place.is_empty()
                        && place.start.offset() < range.end
                        && place.end.offset() > range.start
                })
            })
            .map(|ticket| related_panel::Item {
                label: format!("#{} “{}”", ticket.number, ticket.anchor.quote),
                detail: Some(ticket.comments.first().map_or_else(String::new, |comment| {
                    format!("{}: {}", comment.author_name, comment.text)
                })),
                action: related_panel::Message::Ticket(ticket.id),
            })
            .collect()
    }

    fn related_references(&self, range: &std::ops::Range<usize>) -> Vec<related_panel::Item> {
        self.numbers
            .in_range(range)
            .into_iter()
            .map(|number| {
                let (label, detail) = match self.numbers.card(number) {
                    Some(card) => {
                        let text = self.card_text(number, card);
                        let mut lines = text.lines();
                        (
                            lines.next().unwrap_or_default().to_owned(),
                            Some(lines.next().unwrap_or_default().to_owned()),
                        )
                    }
                    None => (format!("#{number}"), None),
                };
                related_panel::Item {
                    label,
                    detail,
                    action: related_panel::Message::Number(number),
                }
            })
            .collect()
    }

    fn related_citations(&self, range: &std::ops::Range<usize>) -> Vec<related_panel::Item> {
        let works = self
            .library
            .as_ref()
            .and_then(LibraryView::works)
            .unwrap_or_default();
        self.related
            .citations_in(range)
            .into_iter()
            .map(|key| {
                let detail = works.iter().find(|work| work.key == key).map_or_else(
                    || self.localizer.text("related-not-in-library"),
                    |work| {
                        let mut args = FluentArgs::new();
                        args.set("count", work.editions.len());
                        let mut parts = vec![work.title.clone()];
                        if !work.creators.is_empty() {
                            parts.push(work.creators.join("; "));
                        }
                        parts.push(self.localizer.format("related-editions", &args));
                        parts.join(" · ")
                    },
                );
                related_panel::Item {
                    label: format!("@{key}"),
                    detail: Some(detail),
                    action: related_panel::Message::Citation(key.to_owned()),
                }
            })
            .collect()
    }

    fn related_message(&mut self, message: &related_panel::Message) -> Task<Message> {
        match message {
            related_panel::Message::Toggle => {
                if self.side_toggles(self.related.is_open()) {
                    self.related.toggle();
                }
                Task::none()
            }
            related_panel::Message::Ticket(id) => {
                if let Some(document) = self.tickets.document() {
                    self.tickets.reveal(document, *id);
                }
                self.ticket_message(ticket_panel::Message::Select(*id))
            }
            related_panel::Message::Number(number) => self.open_number(*number),
            related_panel::Message::Citation(_) => self.select_workspace(Workspace::Research),
        }
    }

    pub(crate) fn logs_message(&mut self, message: log_panel::Message) -> Task<Message> {
        let copied = self.logs.update(message);
        if self.logs.is_open() {
            self.toolchains.close();
            self.chat.close();
            self.inbox.close();
            self.offline.close();
        }
        copied.map_or_else(Task::none, iced::clipboard::write)
    }

    pub(crate) fn in_scratchpad(&self) -> bool {
        self.project.is_none()
            && self
                .live
                .as_ref()
                .is_none_or(|live| live.document().is_none())
    }

    fn compile_message(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Compiled {
                generation,
                revision,
                output,
                map,
                files,
            } => {
                let shown = self.show_output(generation, revision, output, map, files);
                Task::batch([shown, self.get_missing(), self.follow_used_packages()])
            }
            Message::CompileFailed {
                generation,
                revision,
                error,
            } => self.compile_failed(generation, revision, &error),
            _ => Task::none(),
        }
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectWorkspace(workspace) => return self.select_workspace(workspace),
            Message::Logs(message) => return self.logs_message(message),
            Message::Inbox(message) => return self.inbox_message(message),
            Message::YourTasks(message) => return self.your_tasks_message(message),
            Message::ShowPlan(list) => return self.show_plan(list),
            Message::Books(message) => return self.books_message(message),
            Message::Related(message) => return self.related_message(&message),
            Message::ProjectSearch(message) => return self.project_search_message(message),
            Message::Toolchains(message) => return self.toolchain_message(message),
            Message::SystemTheme(mode) => self.mode = mode,
            Message::Editor(action) => return self.editor_action(action),
            Message::Vim(key) => return self.vim_key(key),
            Message::ToggleSuggesting => self.toggle_suggesting(),
            message @ (Message::Hover(_)
            | Message::TooltipFound { .. }
            | Message::CorrectionsFound { .. }
            | Message::TextMenu(_)
            | Message::DataChecked { .. }
            | Message::Definition(_)
            | Message::DefinitionFound { .. }
            | Message::Complete(_)
            | Message::HintFound { .. }
            | Message::CompletionsFound { .. }) => return self.assist_message(message),
            Message::NumberFound(number, result) => return self.number_found(number, result),
            Message::Python(message) => return self.python_message(message),
            Message::Server(message) => return self.server(message),
            Message::Escape => return self.escape(),
            Message::FormKey(key) => return self.form_key(key),
            Message::Live(event) => return self.live_event(event),
            Message::Chat(message) => return self.chat_message(message),
            Message::ChatFile(event) => return self.chat_file_event(event),
            Message::Tasks(message) => return self.task_message(message),
            Message::Library(message) => return self.library_message(message),
            message @ (Message::Compiled { .. } | Message::CompileFailed { .. }) => {
                return self.compile_message(message);
            }
            Message::Settings(message) => return self.settings_message(message),
            Message::Notifications(message) => self.notifications.update(message),
            Message::Preview(action) => return self.preview_action(action),
            Message::PagesRendered(rendered) => return self.pages_rendered(rendered),
            Message::Checked { run, checks } => self.apply_checks(run, checks),
            Message::QuotesFound(found) => return self.quotes_found(found),
            Message::CompileRuns(run) => return self.compile_runs(run),
            Message::Outline(message) => return self.outline_message(message),
            Message::Index(message) => return self.index_message(message),
            Message::Tests(message) => return self.tests_message(message),
            Message::Rename(message) => return self.rename_message(message),
            Message::Lock(message) => return self.lock_message(message),
            Message::People(message) => self.people_message(message),
            Message::Tickets(message) => return self.ticket_message(message),
            Message::History(message) => return self.history_message(message),
            Message::Files(message) => return self.file_message(message),
            Message::Pane(pane) => return self.toggle_pane(pane),
            Message::Docs(message) => return self.docs_message(message),
            Message::Packages(message) => return self.packages_message(message),
            Message::Find(message) => return self.find_message(message),
            Message::Publish(message) => return self.publish_message(message),
            Message::Proofs(message) => return self.proofs_message(message),
            Message::Typeset(message) => return self.typeset_message(message),
            Message::Proofreading(message) => return self.proofreading_message(message),
            Message::ToggleMenu => self.toggle_menu(Menu::Presswork),
            Message::ToggleBrightness => self.toggle_menu(Menu::Brightness),
            Message::CloseMenu => self.menu = None,
            Message::MenuItem(item) => return self.menu_item(item),
            Message::Search(message) => return self.search_message(message),
            Message::Tabs(message) => return self.tab_message(message),
            Message::Unsaved(answer) => return self.answer(answer),
            message @ (Message::Window(..)
            | Message::WindowResized(..)
            | Message::WindowMoved(..)
            | Message::LayoutShown(_)
            | Message::Maximized(..)
            | Message::WindowClosed(_)) => return self.window_message(&message),
            Message::OpenFolder => return self.open_folder(),
            Message::FolderPicked(Some(root)) => return self.folder_picked(root),
            Message::Save => self.save(),
            Message::Key(event) => return self.key(event),
            Message::DoubleShift if self.has_dialog() && self.search.is_none() => {}
            Message::DoubleShift => return self.open_search(),
            Message::Focused => return self.focused(),
            Message::LookForPackages => return self.compile_if_old(),
            Message::Panes(message) => self.beside.panes.update(message),
            Message::Busy(is_busy) => self.tell_busy(is_busy, Instant::now()),
            Message::NewProjectPicked(Some(root)) => return self.make_project(root),
            Message::FolderPicked(None) | Message::NewProjectPicked(None) => {}
            Message::OpenRecent(folder) => return self.open_recent(folder),
            Message::Home(action) => return self.home_action(action),
            Message::OpenScratchpad => return self.after_question(Pending::Scratchpad),
            Message::NoticeEnds(number) => self.end_notice(number),
            Message::DismissNotice => return self.dismiss_notice(),
            Message::NoticeAction => return self.notice_action(),
            Message::KeepUnsaved => self.unsaved_tick(Instant::now()),
            Message::UpdateFound(update) => self.update_found(update),
            Message::SessionLoaded(saved) => return self.session_loaded(saved),
            Message::Instance(request) => return self.instance_request(request),
            Message::ServerProject(message) => return self.server_project_message(message),
            message => return self.team_message(message),
        }
        Task::none()
    }

    fn pages_rendered(&mut self, rendered: presswork_preview::Rendered) -> Task<Message> {
        self.preview.rendered(rendered);
        self.preview.render(Message::PagesRendered)
    }

    fn window_message(&mut self, message: &Message) -> Task<Message> {
        match *message {
            Message::Window(id, chrome::Action::Close) => return self.close_window(id),
            Message::Window(id, action) => return chrome::perform(id, action),
            Message::WindowResized(id, size) => {
                if id == self.main_window {
                    self.room = self.room.resized(size.width);
                    self.tabs.resized();
                    if !self.shows_only_text() {
                        self.places.current.resized(size);
                    }
                }
                return window::is_maximized(id)
                    .map(move |maximized| Message::Maximized(id, maximized));
            }
            Message::WindowMoved(id, position) => return self.window_moved(id, position),
            Message::LayoutShown(id) => self.layout_shown(id),
            Message::Maximized(id, true) => {
                self.maximized.insert(id);
                self.settle_place(id, true);
            }
            Message::Maximized(id, false) => {
                self.maximized.remove(&id);
                self.settle_place(id, false);
            }
            Message::WindowClosed(id) if self.window_closed(id) => self.close_this_window(),
            _ => {}
        }
        Task::none()
    }

    pub(crate) fn subscription(&self) -> Subscription<Message> {
        let live = self.live.as_ref().map_or_else(Subscription::none, |live| {
            live.subscription().map(Message::Live)
        });
        let kept = self.is_saved() && self.recovery.is_empty() && !self.server_files_wait();
        let unsaved = if kept {
            Subscription::none()
        } else {
            let waits = self.saves_itself()
                && self
                    .unsaved_editors()
                    .any(|editor| self.autosave.may_save(editor, false));
            let pause = if waits {
                autosave::TICK
            } else {
                recovery::PAUSE
            };
            iced::time::every(pause).map(|_| Message::KeepUnsaved)
        };
        Subscription::batch([
            self.logs.subscription().map(Message::Logs),
            system::theme_changes().map(Message::SystemTheme),
            window::events().filter_map(window_event),
            live,
            unsaved,
            self.notice_time(),
            self.queue_time(),
            self.kept_places(),
            self.missing_packages(),
            self.load(),
        ])
    }

    /// Each window reports when it shows a picture, but only while a preview keeps its place.
    /// Each message makes a new picture, so without this limit the pictures do not stop.
    fn kept_places(&self) -> Subscription<Message> {
        if self.preview.keeps_position() || self.beside.document.keeps_position() {
            event::listen_raw(shown_layout)
        } else {
            Subscription::none()
        }
    }

    fn layout_shown(&mut self, id: window::Id) {
        if id == self.preview_window.unwrap_or(self.main_window) {
            self.preview.layout_shown();
        }
        if id == self.main_window {
            self.beside.document.layout_shown();
        }
    }

    fn escape(&mut self) -> Task<Message> {
        let message = if let Some(cancel) = self.cancel_dialog() {
            cancel
        } else if self.admin.is_some() {
            Message::Admin(admin_panel::Message::Close)
        } else if self.server_dialog.renaming().is_some() {
            Message::Server(server_dialog::Message::CancelName)
        } else if self.workspace == Workspace::Research
            && !self.is_in_window(Reader::Library)
            && let Some(close) = self.library.as_ref().and_then(LibraryView::close_reader)
        {
            Message::Library(close)
        } else if let Some(message) = self.wiki_key(wiki::WikiKey::Escape) {
            message
        } else if self.repairs.search.is_some() {
            let close = repair_search::Message::Close;
            Message::Typeset(typeset_view::Message::Repair(close))
        } else if self.find.is_open() {
            Message::Find(find_bar::Message::Close)
        } else {
            return Task::none();
        };
        self.update(message)
    }

    fn close_window(&mut self, id: window::Id) -> Task<Message> {
        if self.preview_window == Some(id) || self.reader_window() == Some(id) {
            return window::close(id);
        }
        if id != self.main_window {
            return Task::none();
        }
        self.quit_window()
    }

    fn after_question(&mut self, pending: Pending) -> Task<Message> {
        if !self.opens_again(&pending) {
            self.save_by_itself(true);
        }
        if self.is_saved() {
            self.keep_unsaved();
            return self.continue_with(pending);
        }
        self.pending = Some(pending);
        Task::none()
    }

    fn continue_with(&mut self, pending: Pending) -> Task<Message> {
        match pending {
            Pending::Quit => {
                self.close_this_window();
                Task::none()
            }
            Pending::Project(root) => self.open_project(&root),
            Pending::NewProject(root, template) => match Project::create(&root, template) {
                Ok(_) => self.open_project(&root),
                Err(error) => {
                    tracing::warn!(%error, "The new project was not made");
                    self.notice = Some(files::error_text(&self.localizer, &error, &root));
                    Task::none()
                }
            },
            Pending::Server(document) => self.open_server_document(document),
            Pending::PutOnServer => self.put_on_server(),
            Pending::Scratchpad => self.open_scratchpad(),
            Pending::Start(start) => self.open_at_start(start),
        }
    }

    fn answer(&mut self, answer: unsaved::Answer) -> Task<Message> {
        let Some(pending) = self.pending.take() else {
            return Task::none();
        };
        match answer {
            unsaved::Answer::Save => {
                self.save_all();
                if self.is_saved() {
                    self.continue_with(pending)
                } else {
                    Task::none()
                }
            }
            unsaved::Answer::Discard => {
                if let Some(project) = &self.project {
                    self.recovery.forget(project.root());
                }
                self.continue_with(pending)
            }
            unsaved::Answer::Cancel => Task::none(),
        }
    }

    #[cfg(test)]
    pub(crate) fn set_log_folder(&mut self, folder: Option<PathBuf>) {
        self.log_folder = folder;
    }

    fn workspace_selected(&self, workspace: Workspace) -> bool {
        workspace == self.workspace && self.admin.is_none()
    }

    pub(crate) fn can_administer(&self) -> bool {
        self.live.is_some()
            && (self.server_dialog.is_server_admin()
                || !self.server_dialog.administered().is_empty())
    }

    fn open_admin(&mut self) -> Task<Message> {
        if !self.can_administer() {
            return Task::none();
        }
        self.open_panel()
    }

    fn open_account(&mut self) -> Task<Message> {
        let task = self.open_panel();
        let Some(panel) = &mut self.admin else {
            return task;
        };
        let shown = panel.update(admin_panel::Message::Show(admin_panel::Section::Sessions));
        Task::batch([task, shown.map(Message::Admin)])
    }

    fn open_panel(&mut self) -> Task<Message> {
        let Some(live) = &self.live else {
            return Task::none();
        };
        let organizations = self.server_dialog.administered();
        let current = self.numbers.organization();
        let organization = organizations
            .iter()
            .map(|(id, _)| *id)
            .find(|id| Some(*id) == current)
            .or_else(|| organizations.first().map(|(id, _)| *id));
        let (panel, task) = AdminPanel::open(
            live.connection().clone(),
            organizations,
            organization,
            self.server_dialog.is_server_admin(),
        );
        self.admin = Some(panel);
        task.map(Message::Admin)
    }

    fn admin_message(&mut self, message: admin_panel::Message) -> Task<Message> {
        if matches!(
            message,
            admin_panel::Message::Account(account_panel::Message::SignOut)
        ) {
            return self.server(server_dialog::Message::SignOut);
        }
        if matches!(message, admin_panel::Message::Close) {
            self.admin = None;
            return Task::none();
        }
        let check = if let admin_panel::Message::HouseStyle(house_style_panel::Message::Saved(
            organization,
            Ok(style),
        )) = &message
        {
            self.house_style_loaded(*organization, Ok(style.clone()))
        } else {
            Task::none()
        };
        let update = self.admin.as_mut().map_or_else(Task::none, |members| {
            members.update(message).map(Message::Admin)
        });
        Task::batch([check, update])
    }

    fn support_facts(&self) -> support_bundle::Facts {
        support_bundle::Facts {
            presswork: env!("CARGO_PKG_VERSION").to_owned(),
            system: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            typst: self.layout().label(self.toolchains.embedded()),
            installed: self
                .toolchains
                .installed()
                .iter()
                .map(ToString::to_string)
                .collect(),
            pinned: self
                .project
                .as_ref()
                .and_then(|project| project.manifest().typst.clone()),
            language: self.localizer.language().tag(),
            server: self.live.as_ref().map(|_| presswork_api::live::PROTOCOL),
            made: jiff::Timestamp::now(),
        }
    }

    fn open_support(&mut self) {
        let facts = self.support_facts();
        let home = directories::BaseDirs::new().map(|dirs| dirs.home_dir().to_path_buf());
        let scrubber = support_bundle::Scrubber::new(
            home.as_deref(),
            self.project.as_ref().map(Project::root).into_iter().chain(
                self.recent
                    .projects()
                    .iter()
                    .map(|recent| recent.folder.as_path()),
            ),
        );
        let bundle = support_bundle::collect(&facts, self.log_folder.as_deref(), &scrubber);
        self.support = Some(SupportDialog::new(
            bundle,
            support_bundle::file_name(facts.made),
        ));
    }

    fn support_message(&mut self, message: support_bundle::Message) -> Task<Message> {
        let Some(support) = &mut self.support else {
            return Task::none();
        };
        match message {
            support_bundle::Message::Save => support
                .pick(self.main_window, self.localizer.text("support-title"))
                .map(Message::Support),
            support_bundle::Message::Picked(path) => {
                if let support_bundle::Outcome::Saved(path) = support.picked(path) {
                    self.report(support_bundle::saved_text(&self.localizer, &path));
                    self.support = None;
                }
                Task::none()
            }
            support_bundle::Message::Cancel => {
                self.support = None;
                Task::none()
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn draw_equation(&mut self) {
        if let Some(math) = &mut self.dialogs.math {
            math.draw_now();
        }
    }

    fn math_message(&mut self, message: math_builder::Message) -> Task<Message> {
        let Some(math) = &mut self.dialogs.math else {
            return Task::none();
        };
        let edited = match message {
            math_builder::Message::Save => {
                let text = self.editor.document().buffer().text();
                let cursor = self.editor.document().selection().primary().head.offset();
                match math.outcome(&text, cursor) {
                    math_builder::Outcome::Same => Task::none(),
                    math_builder::Outcome::Changed => return Task::none(),
                    math_builder::Outcome::Replace(range, text) => {
                        let length = text.len();
                        self.edit(presswork_editor::Action::Replace {
                            range: Position::new(range.start)..Position::new(range.end),
                            text,
                            select: length..length,
                        })
                    }
                }
            }
            math_builder::Message::Cancel => Task::none(),
            message => return math.update(message).map(Message::Math),
        };
        self.dialogs.math = None;
        Task::batch([edited, operation::focus(EDITOR)])
    }

    fn edits_typst(&self) -> bool {
        self.active_file()
            .is_none_or(|file| file.extension().is_some_and(|extension| extension == "typ"))
    }

    fn design_message(&mut self, message: design_dialog::Message) -> Task<Message> {
        let Some(design) = &mut self.dialogs.design else {
            return Task::none();
        };
        let applies = matches!(message, design_dialog::Message::Apply);
        let edited = match message {
            design_dialog::Message::Save | design_dialog::Message::Apply
                if !design.is_correct() =>
            {
                return forms::show_problem();
            }
            design_dialog::Message::Save | design_dialog::Message::Apply => {
                let text = self.editor.document().buffer().text();
                match design.change(&text) {
                    Some((range, text)) => {
                        let length = text.len();
                        self.edit(presswork_editor::Action::Replace {
                            range: Position::new(range.start)..Position::new(range.end),
                            text,
                            select: length..length,
                        })
                    }
                    None => Task::none(),
                }
            }
            design_dialog::Message::Cancel => Task::none(),
            message @ design_dialog::Message::Set(..) => {
                design.update(message);
                return Task::none();
            }
        };
        if applies {
            let text = self.editor.document().buffer().text();
            self.dialogs.design = Some(DesignDialog::open(&text, compiler::font_families()));
            return edited;
        }
        self.dialogs.design = None;
        Task::batch([edited, operation::focus(EDITOR)])
    }

    fn is_signed_in(&self) -> bool {
        self.live.as_ref().is_some_and(|live| !live.is_signed_out())
    }

    pub(crate) fn server_items(&self) -> Vec<menu::Item> {
        if !self.is_signed_in() {
            return vec![menu::Item::Connect];
        }
        let local = self.project.is_some() && self.server_project.is_none();
        let can_share = local && !self.server_dialog.administered().is_empty();
        [
            (can_share, menu::Item::Share),
            (true, menu::Item::Account),
            (self.can_administer(), menu::Item::Admin),
        ]
        .into_iter()
        .filter_map(|(shows, item)| shows.then_some(item))
        .collect()
    }

    fn share_project(&mut self) {
        let organizations = self.server_dialog.administered();
        let Some(project) = &self.project else {
            return;
        };
        if self.server_project.is_some() || organizations.is_empty() {
            return;
        }
        self.new_project = Some(NewProject::share(
            project.root().to_path_buf(),
            project.manifest().name.clone(),
            organizations,
        ));
    }

    fn new_project_message(&mut self, message: &new_project::Message) -> Task<Message> {
        match message {
            new_project::Message::Enter => {
                let action = self.new_project.as_ref().and_then(NewProject::main_action);
                return action.map_or_else(Task::none, |action| self.new_project_message(&action));
            }
            new_project::Message::Make => {
                let folder = self.new_project.as_ref().and_then(NewProject::folder);
                return match folder.map(Path::to_path_buf) {
                    Some(folder) => self.make_project(folder),
                    None => self.make_server_project(),
                };
            }
            new_project::Message::SelectFolder => {
                let title = self.localizer.text("new-project-title");
                return files::pick_folder(self.main_window, title, self.projects_folder())
                    .map(Message::NewProjectPicked);
            }
            new_project::Message::Cancel => {
                if !self.new_project.as_ref().is_some_and(NewProject::is_busy) {
                    self.new_project = None;
                }
            }
            message => {
                if let Some(dialog) = &mut self.new_project {
                    dialog.update(message);
                }
                if matches!(message, new_project::Message::Place(_)) {
                    return self.load_plans();
                }
            }
        }
        Task::none()
    }

    fn make_project(&mut self, root: PathBuf) -> Task<Message> {
        let template = self.new_project.take().unwrap_or_default().template;
        self.after_question(Pending::NewProject(root, template))
    }

    fn open_table(&mut self) -> Task<Message> {
        let workspace = self.select_workspace(Workspace::Write);
        let text = self.editor.document().buffer().text();
        self.dialogs.table = TableBuilder::open(&text, self.cursor().offset());
        if self.dialogs.table.is_none() {
            self.notice = Some(self.localizer.text("table-not-editable"));
            return workspace;
        }
        Task::batch([workspace, TableBuilder::focus_first().map(Message::Table)])
    }

    fn table_message(&mut self, message: table_builder::Message) -> Task<Message> {
        let Some(table) = &mut self.dialogs.table else {
            return Task::none();
        };
        let edited = match message {
            table_builder::Message::Save => {
                let text = self.editor.document().buffer().text();
                let cursor = self.editor.document().selection().primary().head.offset();
                match table.outcome(&text, cursor) {
                    table_builder::Outcome::Same => Task::none(),
                    table_builder::Outcome::Changed => return Task::none(),
                    table_builder::Outcome::Replace(range, text) => {
                        let length = text.len();
                        self.edit(presswork_editor::Action::Replace {
                            range: Position::new(range.start)..Position::new(range.end),
                            text,
                            select: length..length,
                        })
                    }
                }
            }
            table_builder::Message::Cancel => Task::none(),
            message => return table.update(message).map(Message::Table),
        };
        self.dialogs.table = None;
        Task::batch([edited, operation::focus(EDITOR)])
    }

    fn choose(&mut self, item: menu::Item) -> Task<Message> {
        match item {
            menu::Item::NewProject => {
                self.new_project = Some(NewProject::new(self.server_dialog.administered()));
                Task::none()
            }
            menu::Item::OpenFolder => self.open_folder(),
            menu::Item::Search => self.open_search(),
            menu::Item::Save => {
                self.save();
                Task::none()
            }
            menu::Item::Share => {
                self.share_project();
                self.load_plans()
            }
            menu::Item::Connect if self.is_signed_in() => self.open_account(),
            menu::Item::Connect => {
                self.server_dialog.open();
                Task::none()
            }
            menu::Item::Admin => self.open_admin(),
            menu::Item::Account => self.open_account(),
            menu::Item::Typst => self.update(Message::Toolchains(toolchain_panel::Message::Toggle)),
            menu::Item::Documentation => self.open_pane(Pane::Docs),
            menu::Item::Packages => self.open_pane(Pane::Packages),
            menu::Item::Tests => self.show_tests(),
            menu::Item::Table | menu::Item::Design | menu::Item::Math if !self.edits_typst() => {
                self.notice = Some(self.localizer.text("design-needs-typst"));
                Task::none()
            }
            menu::Item::Bold => self.emphasize(Emphasis::Strong),
            menu::Item::Italic => self.emphasize(Emphasis::Emph),
            menu::Item::Comment => self.comment_lines(),
            menu::Item::Image => self.pick_image(),
            menu::Item::Table => self.open_table(),
            menu::Item::Math => {
                let text = self.editor.document().buffer().text();
                let (math, drawn) = MathBuilder::open(&text, self.cursor().offset());
                self.dialogs.math = Some(math);
                let workspace = self.select_workspace(Workspace::Write);
                Task::batch([workspace, drawn.map(Message::Math)])
            }
            menu::Item::Index => self.mark_for_index(),
            menu::Item::RenameLabel => self.start_rename(),
            menu::Item::Format => self.format_file(),
            menu::Item::LockPages => self.open_page_locks(),
            menu::Item::Details => self.open_details(),
            menu::Item::Cover => self.open_cover(),
            menu::Item::PythonCover => self.python_cover_message(cover_panel::Message::New),
            menu::Item::Correction => self.start_correction(),
            menu::Item::Focus => self.toggle_focus(),
            menu::Item::Design => {
                let text = self.editor.document().buffer().text();
                self.dialogs.design = Some(DesignDialog::open(&text, compiler::font_families()));
                self.select_workspace(Workspace::Write)
            }
            menu::Item::PersonalWords => {
                self.open_personal_words();
                Task::none()
            }
            menu::Item::Settings => self.toggle_settings(),
            menu::Item::Brightness(_)
            | menu::Item::Language(_)
            | menu::Item::Scheme(_)
            | menu::Item::Motion
            | menu::Item::Autosave => {
                self.change_appearance(item);
                Task::none()
            }
            menu::Item::BusyNotice => self.switch_busy_notice(),
            menu::Item::Larger => self.change_scale(Scale::larger),
            menu::Item::Smaller => self.change_scale(Scale::smaller),
            menu::Item::UsualSize => self.change_scale(|_| Scale::default()),
            menu::Item::Size(percent) => self.change_scale(|_| Scale::of(percent)),
            menu::Item::Vim => {
                self.vim = self.vim.is_none().then(Vim::default);
                self.appearance.set_vim(self.vim.is_some());
                self.settle_vim()
            }
            menu::Item::Logs => self.update(Message::Logs(log_panel::Message::Toggle)),
            menu::Item::SupportBundle => {
                self.open_support();
                Task::none()
            }
            menu::Item::Find => self.find_here(),
            menu::Item::Close => self.close_file_or_window(),
            menu::Item::Quit => self.quit_all(),
            menu::Item::NewWindow => self.new_window(),
        }
    }

    fn toggle_settings(&mut self) -> Task<Message> {
        self.settings.toggle();
        if self.settings.is_open() {
            operation::focus(settings_dialog::SEARCH)
        } else {
            Task::none()
        }
    }

    fn whole_window(&self) -> Element<'_, Message> {
        let mut below = Vec::new();
        if self.logs.is_open() {
            let colors = ui_theme::colors(&self.theme());
            let logs = self.logs.view(&self.localizer, colors).map(Message::Logs);
            below.push(lower("logs", logs));
        }
        if self.toolchains.is_open() {
            let choice = self.choice();
            below.push(lower(
                "toolchains",
                self.toolchains
                    .view(&self.localizer, choice.as_ref(), self.layout())
                    .map(Message::Toolchains),
            ));
        }
        if self.chat.is_open()
            && let Some(chat) = self.live.as_ref().and_then(LiveSession::chat)
        {
            let chat = self.chat.view(chat, &self.localizer).map(Message::Chat);
            below.push(lower("chat", chat));
        }
        if self.inbox.is_open() && self.live.is_some() {
            let inbox = self.inbox.view(&self.localizer).map(Message::Inbox);
            below.push(lower("inbox", inbox));
        }
        if self.notifications.is_open() {
            let list = self.notifications.view(&self.localizer);
            below.push(lower("notifications", list.map(Message::Notifications)));
        }
        if self.offline.is_open()
            && let Some(live) = &self.live
        {
            below.push(lower(
                "offline",
                self.offline
                    .view(live.connection(), &self.localizer)
                    .map(Message::Offline),
            ));
        }
        let notice = layer(self.notice_balloon(below.len()));
        let islands = column![self.main_area()]
            .extend(below)
            .spacing(size::ISLAND_GAP);
        let middle = row![
            self.left_strip(),
            stack![
                container(islands).id(ISLANDS).width(Fill).height(Fill),
                notice
            ],
            self.right_strip()
        ];
        column![
            self.top_bar(),
            container(middle).style(style::chrome),
            self.status_bar()
        ]
        .into()
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        set_motion(self.appearance.motion());
        presswork_ui::scale::set_scale(self.scale());
        let content = if self.shows_only_text() {
            stack![self.text_area(), layer(self.notice_balloon(0))].into()
        } else {
            self.whole_window()
        };
        let layers = stack![
            content,
            layer(self.menu.map(|menu| self.menu_view(menu))),
            layer(self.dialog()),
        ];
        chrome::window(self.frame(self.main_window), layers)
    }

    fn menu_item(&mut self, item: menu::Item) -> Task<Message> {
        self.menu = None;
        self.choose(item)
    }

    fn people_message(&mut self, message: people::Message) {
        match message {
            people::Message::ToggleList => return self.toggle_menu(Menu::People),
            people::Message::Follow(_) => self.menu = None,
            people::Message::Top(_) => {}
        }
        self.people.update(message);
    }

    fn toggle_menu(&mut self, menu: Menu) {
        self.menu = (self.menu != Some(menu)).then_some(menu);
    }

    fn menu_view(&self, menu: Menu) -> Element<'_, Message> {
        match menu {
            Menu::Presswork => menu::view(
                &self.localizer,
                self.project.is_some(),
                &self.server_items(),
            ),
            Menu::Brightness => menu::brightness(&self.localizer, self.appearance().brightness()),
            Menu::People => match self.people_here() {
                Some((people, message)) => menu::people(people.list(&self.localizer).map(message)),
                None => space().into(),
            },
        }
    }

    fn shows_write(&self) -> bool {
        self.workspace == Workspace::Write && self.admin.is_none()
    }

    fn left_strip(&self) -> Element<'_, Message> {
        let (top, bottom) = self.left_tools();
        strip::view(Side::Left, top, bottom)
    }

    fn right_strip(&self) -> Element<'_, Message> {
        let (top, bottom) = self.right_tools();
        strip::view(Side::Right, top, bottom)
    }

    fn tools(&self) -> Vec<Tool> {
        let (left, bottom) = self.left_tools();
        let (panes, right) = self.right_tools();
        left.into_iter()
            .chain(bottom)
            .chain(panes)
            .chain(right)
            .collect()
    }

    fn left_tools(&self) -> (Vec<Tool>, Vec<Tool>) {
        let mut top = Vec::new();
        let shows_side = self.room.shows_side();
        let tickets = match self.tickets.open_tickets().count() {
            0 => self.localizer.text("tickets-toggle"),
            count => format!("{} {count}", self.localizer.text("tickets-toggle")),
        };
        if self.shows_write() {
            if self.project.is_some() {
                top.push(Tool {
                    id: strip::FILES,
                    symbol: Icon::Files,
                    words: self.localizer.text("files-toggle"),
                    unread: 0,
                    open: shows_side && self.file_panel.is_open(),
                    message: Message::Files(file_panel::Message::Toggle),
                });
                top.push(Tool {
                    id: strip::SEARCH,
                    symbol: Icon::Search,
                    words: self.localizer.text("search-toggle"),
                    unread: 0,
                    open: shows_side && self.project_search.is_open(),
                    message: Message::ProjectSearch(project_search::Message::Toggle),
                });
            }
            if self.tickets.document().is_some() {
                top.push(Tool {
                    id: strip::TICKETS,
                    symbol: Icon::MessageSquareText,
                    words: tickets,
                    unread: 0,
                    open: shows_side && self.tickets.is_open(),
                    message: Message::Tickets(ticket_panel::Message::Toggle),
                });
            }
            if self.project.is_some() {
                top.push(Tool {
                    id: strip::CORRECTIONS,
                    symbol: Icon::BookCheck,
                    words: self.localizer.text("corrections-title"),
                    unread: 0,
                    open: shows_side && self.beside.corrections.is_open(),
                    message: Message::Corrections(corrections_panel::Message::Toggle),
                });
            }
            top.push(Tool {
                id: strip::OUTLINE,
                symbol: Icon::TableOfContents,
                words: self.localizer.text("outline-toggle"),
                unread: 0,
                open: shows_side && self.outline.is_open(),
                message: Message::Outline(outline_panel::Message::Toggle),
            });
            if self.project.is_some() {
                top.push(Tool {
                    id: strip::INDEX,
                    symbol: Icon::BookA,
                    words: self.localizer.text("index-toggle"),
                    unread: 0,
                    open: shows_side && self.index.is_open(),
                    message: Message::Index(index_panel::Message::Toggle),
                });
            }
            if self.beside.tests.is_ready() || self.beside.tests.is_open() {
                top.push(Tool {
                    id: strip::TESTS,
                    symbol: Icon::FlaskConical,
                    words: self.localizer.text("tests-title"),
                    unread: 0,
                    open: shows_side && self.beside.tests.is_open(),
                    message: Message::Tests(test_panel::Message::Toggle),
                });
            }
            if self.tickets.document().is_some() {
                top.push(Tool {
                    id: strip::RELATED,
                    symbol: Icon::Link,
                    words: self.localizer.text("related-toggle"),
                    unread: 0,
                    open: shows_side && self.related.is_open(),
                    message: Message::Related(related_panel::Message::Toggle),
                });
            }
        }
        (top, self.bottom_tools())
    }

    fn bottom_tools(&self) -> Vec<Tool> {
        let logs = Tool {
            id: strip::LOGS,
            symbol: Icon::ScrollText,
            words: self.localizer.text("logs-toggle"),
            unread: 0,
            open: self.logs.is_open(),
            message: Message::Logs(log_panel::Message::Toggle),
        };
        let brightness = Tool {
            id: strip::BRIGHTNESS,
            symbol: menu::Item::Brightness(self.appearance().brightness()).icon(),
            words: self.localizer.text("settings-brightness"),
            unread: 0,
            open: self.menu == Some(Menu::Brightness),
            message: Message::ToggleBrightness,
        };
        let settings = Tool {
            id: strip::SETTINGS,
            symbol: menu::Item::Settings.icon(),
            words: self.localizer.text("settings-title"),
            unread: 0,
            open: false,
            message: Message::MenuItem(menu::Item::Settings),
        };
        vec![logs, brightness, settings]
    }

    fn right_tools(&self) -> (Vec<Tool>, Vec<Tool>) {
        let mut top = Vec::new();
        if self.shows_write() {
            top.extend(
                Pane::ALL
                    .into_iter()
                    .filter(|pane| match pane {
                        Pane::History => self.history.is_some() || self.has_versions(),
                        Pane::Source => self.has_source(),
                        Pane::Preview | Pane::Docs | Pane::Packages => true,
                    })
                    .map(|pane| Tool {
                        id: pane.strip_id(),
                        symbol: pane.icon(),
                        words: self.localizer.text(pane.text_id()),
                        unread: 0,
                        open: self.shows_pane(pane),
                        message: Message::Pane(pane),
                    }),
            );
        }
        let mut bottom = Vec::new();
        if let Some(live) = &self.live {
            if let Some(chat) = live.chat() {
                bottom.push(Tool {
                    id: strip::CHAT,
                    symbol: Icon::MessagesSquare,
                    words: self.localizer.text("chat-toggle"),
                    unread: chat.total_unread(),
                    open: self.chat.is_open(),
                    message: Message::Chat(chat_panel::Message::Toggle),
                });
            }
            bottom.push(Tool {
                id: strip::INBOX,
                symbol: Icon::Inbox,
                words: self.localizer.text("inbox-toggle"),
                unread: self.inbox.unread(),
                open: self.inbox.is_open(),
                message: Message::Inbox(inbox_panel::Message::Toggle),
            });
        }
        bottom.push(Tool {
            id: strip::NOTIFICATIONS,
            symbol: Icon::Bell,
            words: self.localizer.text("notifications-toggle"),
            unread: self.notifications.unread(),
            open: self.notifications.is_open(),
            message: Message::Notifications(notifications::Message::Toggle),
        });
        (top, bottom)
    }

    fn top_bar(&self) -> Element<'_, Message> {
        let frame = self.frame(self.main_window);
        let content =
            responsive(move |available| self.bar_content(available.width, frame.controls))
                .height(size::TOP_BAR);
        chrome::bar(frame, &self.localizer, content)
    }

    fn bar_width(&self, controls: Controls, compact: bool) -> f32 {
        let label = |id: &str, size: f32, font: iced::Font| {
            if compact {
                0.0
            } else {
                width_of(&self.localizer.text(id), size, font)
            }
        };
        let brand = if controls.has_menu() {
            2.0 * gap::S
                + MARK_SIZE
                + width_of(&self.title(), font_size::BODY, font::UI_SEMIBOLD)
                + size::ICON_SMALL
                + 2.0 * (gap::XS + gap::XXS)
                + 2.0 * gap::S
                + gap::XS
        } else {
            0.0
        };
        let tabs: f32 = Workspace::shown()
            .map(|workspace| {
                2.0 * (gap::S + gap::XXS)
                    + size::ICON
                    + gap::XS
                    + 2.0 * gap::XXS
                    + label(workspace.text_id(), font_size::BODY, font::UI_MEDIUM)
            })
            .sum();
        let open = 2.0 * gap::S
            + size::ICON_SMALL
            + gap::XS
            + label("open-folder", font_size::SMALL, font::UI);
        let search = 2.0 * gap::S + size::ICON_SMALL;
        brand + tabs + open + search + 3.0 * gap::S + DRAG_SPACE
    }

    /// The name of the app, which opens the Presswork menu.
    fn brand(&self) -> Element<'_, Message> {
        let mark =
            crate::icons::bar_icon().map(|icon| image(icon).width(MARK_SIZE).height(MARK_SIZE));
        let brand = button(
            row![
                mark,
                text(self.title()).font(font::UI_SEMIBOLD),
                icon(Icon::ChevronDown)
                    .size(size::ICON_SMALL)
                    .style(style::muted)
            ]
            .spacing(gap::XS + gap::XXS)
            .align_y(Vertical::Center),
        )
        .padding([gap::XS, gap::S])
        .style(style::tab(self.menu == Some(Menu::Presswork)))
        .on_press(Message::ToggleMenu);
        row![container(brand).id(BRAND), space().width(gap::XS)]
            .spacing(gap::S)
            .into()
    }

    fn bar_content(&self, width: f32, controls: Controls) -> Element<'_, Message> {
        let compact = width < self.bar_width(controls, false);
        let has_words = width >= self.bar_width(controls, compact) + self.place_width();
        let brand = controls.has_menu().then(|| self.brand());
        let tabs = row(Workspace::shown().map(|workspace| self.workspace_tab(workspace, compact)))
            .spacing(gap::XXS);
        let words = self.localizer.text("open-folder");
        let mut label = row![icon(Icon::FolderOpen).size(size::ICON_SMALL)]
            .spacing(gap::XS)
            .align_y(Vertical::Center);
        if !compact {
            label = label.push(text(words.clone()).size(font_size::SMALL));
        }
        let open = button(label)
            .padding([gap::XS, gap::S])
            .style(style::ghost)
            .on_press(Message::OpenFolder);
        let open = if compact {
            chrome::tip(open, words, tooltip::Position::Bottom)
        } else {
            open.into()
        };
        let search = chrome::tip(
            button(icon(Icon::Search).size(size::ICON_SMALL))
                .padding([gap::XS, gap::S])
                .style(style::ghost)
                .on_press(Message::MenuItem(menu::Item::Search)),
            self.search_tip(),
            tooltip::Position::Bottom,
        );
        row![
            brand,
            tabs,
            space().width(Fill),
            self.place_sign(has_words),
            search,
            open
        ]
        .spacing(gap::S)
        .height(Fill)
        .align_y(Vertical::Center)
        .into()
    }

    fn workspace_tab(&self, workspace: Workspace, compact: bool) -> Element<'_, Message> {
        let name = self.localizer.text(workspace.text_id());
        let mut content = row![icon(workspace.icon())]
            .spacing(gap::XS + gap::XXS)
            .align_y(Vertical::Center);
        if !compact {
            content = content.push(text(name.clone()).font(font::UI_MEDIUM));
        }
        let tab = button(content)
            .padding([gap::XS, gap::S + gap::XXS])
            .style(style::tab(self.workspace_selected(workspace)))
            .on_press(Message::SelectWorkspace(workspace));
        if compact {
            chrome::tip(tab, name, tooltip::Position::Bottom)
        } else {
            tab.into()
        }
    }

    fn main_area(&self) -> Element<'_, Message> {
        let workspace = entrance(self.workspace_area(), Ground::Window).key((
            std::mem::discriminant(&self.workspace),
            self.admin.is_some(),
        ));
        workspace.into()
    }

    fn side_panels(&self) -> Option<Element<'_, Message>> {
        if !self.room.shows_side() {
            return None;
        }
        let mut side = Vec::new();
        if self.project.is_some() && self.project_search.is_open() {
            let colors = ui_theme::colors(&self.theme());
            let search = self.project_search.view(&self.localizer, colors);
            side.push(("search", search.map(Message::ProjectSearch)));
        }
        if self.tickets.is_open() {
            side.push(("tickets", self.ticket_area().map(Message::Tickets)));
        }
        if self.beside.corrections.is_open() && self.project.is_some() {
            let list = self
                .beside
                .corrections
                .view(&self.localizer, corrections::today());
            side.push(("corrections", list.map(Message::Corrections)));
        }
        if let Some(project) = self.project.as_ref().filter(|_| self.file_panel.is_open()) {
            side.push((
                "files",
                self.file_panel
                    .view(
                        &self.localizer,
                        project.files(),
                        &project.manifest().main,
                        self.file_panel.selected().or(self.file.as_deref()),
                        &self.marked_files(),
                        self.place_folder().is_some(),
                    )
                    .map(Message::Files),
            ));
        }
        if self.outline.is_open() {
            let note = if !self.compiler.backend().is_embedded() {
                Some("outline-needs-engine")
            } else if self.pages_analysis.is_none() && self.compiled.is_some() {
                Some("outline-errors")
            } else {
                None
            };
            let note = note.map(|id| self.localizer.text(id));
            let current = self.heading_trail().last().copied();
            let outline = self.outline.view(&self.localizer, current, note);
            side.push(("outline", outline.map(Message::Outline)));
        }
        if self.index.is_open() && self.project.is_some() {
            let note = (!self.compiler.backend().is_embedded())
                .then(|| self.localizer.text("index-needs-engine"));
            let index = self
                .index
                .view(&self.localizer, note, self.has_words_for_index());
            side.push(("index", index.map(Message::Index)));
        }
        if self.beside.tests.is_open() && self.project.is_some() {
            let tests = self.beside.tests.view(
                &self.localizer,
                self.toolchains.uv().and_then(Uv::missing_bytes),
                self.tests_before_export(),
            );
            side.push(("tests", tests.map(Message::Tests)));
        }
        if self.related.is_open() && self.tickets.document().is_some() {
            let related = RelatedPanel::view(self.collect_related(), &self.localizer);
            side.push(("related", related.map(Message::Related)));
        }
        let panels = side
            .into_iter()
            .map(|(name, panel)| (name, lower(name, panel)))
            .collect();
        self.beside.panes.stack(panels, Message::Panes)
    }

    fn editor_text(&self) -> Element<'_, Message> {
        let colors = ui_theme::colors(&self.theme());
        let editor = presswork_editor::view(&self.editor, colors, Message::Editor)
            .id(EDITOR)
            .language(self.language())
            .autofocus(true)
            .marks(self.marks())
            .line_notes(self.line_notes())
            .on_hover(Message::Hover)
            .tooltip(self.help.tooltip.as_ref())
            .on_complete(Message::Complete)
            .completions(self.help.completions.as_ref())
            .hint(self.help.hint.as_ref().map(|(_, hint)| hint))
            .offer(self.page_lines_offer())
            .on_definition(Message::Definition)
            .on_other_paste(|| Message::PasteOther)
            .remote_cursors(self.people.cursors())
            .on_view(|line| Message::People(people::Message::Top(line)))
            .scroll_to(self.people.scroll())
            .on_menu(|| Message::TextMenu(editor_menu::TextMenuMessage::Open))
            .vim(self.vim.as_ref(), Message::Vim);
        self.with_text_menu(editor.into())
    }

    fn find_area(&self) -> Option<Element<'_, Message>> {
        self.find.is_open().then(|| {
            let (start, end) = self.selection_bounds();
            self.find
                .view(&self.localizer, &(start..end))
                .map(Message::Find)
        })
    }

    fn workspace_area(&self) -> Element<'_, Message> {
        if let Some(admin) = &self.admin {
            return admin.view(&self.localizer).map(Message::Admin);
        }
        let workspace = self.workspace;
        if workspace == Workspace::Home {
            return island(self.home_area());
        }
        if workspace == Workspace::Plan
            && let Some(plan) = self.plan_area()
        {
            return plan;
        }
        if workspace == Workspace::Research
            && let Some(library) = &self.library
        {
            let content = if self.is_in_window(Reader::Library) {
                library.view_works(&self.localizer)
            } else {
                library.view(&self.localizer)
            };
            return content.map(Message::Library);
        }
        if workspace == Workspace::Publish {
            return island(self.publish_area());
        }
        if workspace == Workspace::Typeset {
            return self.typeset_area();
        }
        if workspace == Workspace::Write {
            let editor = column![self.editor_bar(), hairline()]
                .push(self.find_area())
                .push(self.find.is_open().then(hairline))
                .push(self.editor_text());
            let editor = self.with_breadcrumbs(editor.into());
            let editor = island(container(editor).width(Fill).height(Fill));
            let pane = self.shows_pane(self.pane).then(|| {
                let pane = container(self.right_pane()).width(Fill).height(Fill);
                let (ground, beside): (_, fn(_) -> _) = if self.pane == Pane::Preview {
                    (Ground::Island, island)
                } else {
                    (Ground::Panel, island::panel)
                };
                beside(entrance(pane, ground).key(std::mem::discriminant(&self.pane)))
            });
            let panes = &self.beside.panes;
            return panes.write(self.side_panels(), editor, pane, Message::Panes);
        }
        if self.live.is_none()
            && let Some(page) = self.without_server()
        {
            return island(page);
        }
        let connect = presswork_ui::widget::dialog_button(
            self.localizer.text("menu-connect"),
            style::secondary,
        );
        let page = Page::new(self.localizer.text(workspace.text_id()))
            .push(text(self.localizer.text(workspace.description_id())))
            .push(connect.on_press(Message::MenuItem(menu::Item::Connect)));
        island(page.view())
    }

    fn editor_title(&self) -> String {
        let live = self
            .live
            .as_ref()
            .and_then(LiveSession::document)
            .map(|document| document.path.as_str());
        let file = self
            .file
            .as_deref()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str());
        live.and_then(|path| path.rsplit('/').next())
            .or(file)
            .map_or_else(|| self.localizer.text("editor-title"), str::to_owned)
    }

    fn editor_bar(&self) -> Element<'_, Message> {
        let mut tools = row![self.tab_strip()]
            .spacing(gap::XXS)
            .align_y(Vertical::Center);
        if self.edits_typst() {
            for item in [
                menu::Item::Bold,
                menu::Item::Italic,
                menu::Item::Image,
                menu::Item::Table,
                menu::Item::Math,
                menu::Item::Design,
            ] {
                let mut words = self.localizer.text(item.text_id());
                if let Some(keys) = item.keys(&self.localizer) {
                    words = format!("{words} ({keys})");
                }
                let tool = button(icon(item.icon()))
                    .padding(gap::XS)
                    .style(style::ghost)
                    .on_press(Message::MenuItem(item));
                let tool = chrome::tip(tool, words, tooltip::Position::Bottom);
                tools = tools.push(container(tool).id(item.text_id()));
            }
        }
        container(tools)
            .padding(padding::left(gap::M).right(gap::S))
            .center_y(size::HEADER)
            .width(Fill)
            .into()
    }

    fn right_pane(&self) -> Element<'_, Message> {
        let measured = self
            .beside
            .tests
            .page()
            .filter(|_| self.pane == Pane::Preview);
        let (title, close) = if measured.is_some() {
            let close = Message::Tests(test_panel::Message::ClosePage);
            (self.localizer.text("tests-page"), close)
        } else {
            (self.preview_title(), Message::Pane(self.pane))
        };
        let header = tool_header::view(&self.localizer, PANE, title, Vec::new(), close);
        let header = container(header).padding([gap::S, gap::M]).width(Fill);
        if let Some(measured) = measured {
            return column![header, hairline(), measured.view()].into();
        }
        let document = (self.pane == Pane::Preview)
            .then(|| self.document_area())
            .flatten();
        let body = match self.pane {
            Pane::Preview if document.is_some() => document.unwrap_or_else(|| self.preview_area()),
            Pane::Preview if self.preview_window.is_some() => {
                container(text(self.localizer.text("pane-preview-in-window")).style(style::muted))
                    .center(Fill)
                    .into()
            }
            Pane::Preview => self.preview_area(),
            Pane::Docs => self
                .docs_view
                .view(&self.localizer, &self.theme())
                .map(Message::Docs),
            Pane::Packages => self
                .packages_view
                .view(&self.localizer, &self.theme())
                .map(Message::Packages),
            Pane::History => match &self.history {
                Some(history) => history
                    .view(&self.localizer, ui_theme::colors(&self.theme()))
                    .map(Message::History),
                None if self.has_versions() => self.versions_area(),
                None => self.preview_area(),
            },
            Pane::Source => self.source_area().unwrap_or_else(|| self.preview_area()),
        };
        column![header, hairline(), body].into()
    }

    fn typeset_area(&self) -> Element<'_, Message> {
        let available = self.compiler.backend().is_embedded();
        let detached = self.preview_window.is_some();
        let tickets = self.preview.is_commenting().then(|| {
            self.ticket_area().map(|message| match message {
                ticket_panel::Message::Toggle => {
                    Message::Preview(presswork_preview::Action::Comments)
                }
                message => Message::Tickets(message),
            })
        });
        let problems = tickets.unwrap_or_else(|| {
            typeset_view::view(
                &self.localizer,
                &self.quality,
                available,
                self.shown_problem,
                self.repairs.search.as_ref(),
                self.page_settings(),
            )
            .map(Message::Typeset)
        });
        let preview =
            (!detached).then(|| island(container(self.preview_area()).width(Fill).height(Fill)));
        let panes = &self.beside.panes;
        panes.typeset(island::panel(problems), preview, Message::Panes)
    }

    fn publish_area(&self) -> Element<'_, Message> {
        let draft = self.draft_area();
        let is_book = draft.is_none();
        let proofs = self.proofs.as_ref().filter(|_| is_book).map(|proofs| {
            let can_make = self.can_make_proofs();
            let other_project = !can_make && self.project.is_some();
            proofs
                .view(&self.localizer, can_make, other_project)
                .map(Message::Proofs)
        });
        let Some(project) = &self.project else {
            return match proofs {
                Some(proofs) => self.publish_page().push(proofs).view(),
                None => publish_view::no_project(&self.localizer).map(Message::Publish),
            };
        };
        let (profiles, from_manifest) = export_profiles(project);
        let pinned = match self.compiler.backend() {
            Backend::Program(program) => Some(program.version().to_string()),
            Backend::Embedded(..) | Backend::Unavailable => None,
        };
        let export = self
            .publish
            .view(
                &self.localizer,
                &profiles,
                &project.manifest().main,
                from_manifest,
                pinned.as_deref(),
            )
            .map(Message::Publish);
        let cover = self.beside.cover.view(&self.localizer);
        let shops = self.shop_file().map(|file| {
            let part = self.beside.shops.view(&file, &self.localizer);
            part.map(Message::Shops)
        });
        let content = column![]
            .push(draft)
            .push(self.readiness_area())
            .push(self.waiting_exports())
            .push(export)
            .push(cover.map(|cover| cover.map(Message::PythonCover)))
            .push(shops)
            .push(proofs)
            .spacing(gap::XL);
        let mut page = self.publish_page();
        if is_book {
            for (words, message) in [
                ("book-details-open", publish_view::Message::Details),
                ("publish-cover", publish_view::Message::Cover),
            ] {
                let words = self.localizer.text(words);
                let button = presswork_ui::widget::dialog_button(words, style::secondary);
                page = page.control(button.on_press(Message::Publish(message)));
            }
        }
        match self.price_area().filter(|_| is_book) {
            Some(price) => page.push(columns(content, price)).view(),
            None => page.push(content).view(),
        }
    }

    fn page_of_the_book(&self) -> Page<'_, Message> {
        let of_server = || self.proofs.as_ref().map(ProofsView::name);
        let name = (self.project.as_ref())
            .map(|project| project.manifest().name.as_str())
            .or_else(of_server);
        Page::of_book(name.unwrap_or_default())
    }

    fn publish_page(&self) -> Page<'_, Message> {
        self.page_of_the_book().named(publish_view::PAGE)
    }

    fn location(&self) -> String {
        if let Some(document) = self.live.as_ref().and_then(LiveSession::document) {
            return document.path.clone();
        }
        let Some(project) = &self.project else {
            return self.localizer.text("status-no-project");
        };
        files::display_path(self.file.as_ref().unwrap_or(&project.manifest().main))
    }

    fn cursor_position(&self) -> String {
        let document = self.editor.document();
        let head = document.selection().primary().head;
        let position = document.buffer().line_column(head, Unit::Char);
        let mut args = FluentArgs::new();
        args.set("line", position.line + 1);
        args.set("column", position.column + 1);
        self.localizer.format("status-position", &args)
    }

    fn typst_button(&self, compact: bool) -> Element<'_, Message> {
        let mut args = FluentArgs::new();
        let (id, tone) = match self.choice() {
            None | Some(Choice::Engine(Engine::Embedded)) => {
                args.set("version", self.layout().label(self.toolchains.embedded()));
                let id = match self.layout() {
                    PageLayout::Corrected => "status-typst",
                    PageLayout::Official => "status-typst-official",
                };
                (id, None)
            }
            Some(Choice::Engine(Engine::Managed(version))) => {
                args.set("version", version.to_string());
                ("status-typst", None)
            }
            Some(Choice::Engine(Engine::Missing(pin))) => {
                args.set("pin", pin_text(&pin));
                ("status-typst-missing", Some(Tone::Warning))
            }
            Some(Choice::InvalidPin(_)) => ("status-typst-invalid", Some(Tone::Danger)),
        };
        let words = self.localizer.format(id, &args);
        let is_short = compact && tone.is_none();
        let label = (!is_short).then(|| {
            let label = text(words.clone()).size(font_size::SMALL);
            match tone {
                Some(tone) => label.style(style::tone(tone)),
                None => label,
            }
        });
        let button = button(
            row![icon(Icon::Package).size(size::ICON_SMALL)]
                .push(label)
                .spacing(gap::XS)
                .align_y(Vertical::Center),
        )
        .padding([gap::XXS, gap::S])
        .style(style::tab(self.toolchains.is_open()))
        .on_press(Message::Toolchains(toolchain_panel::Message::Toggle));
        if is_short {
            chrome::tip(button, words, tooltip::Position::Top)
        } else {
            button.into()
        }
    }

    fn suggest_button(&self) -> Element<'_, Message> {
        let content = row![
            icon(Icon::FilePen).size(size::ICON_SMALL),
            text(self.localizer.text("suggest-toggle")).size(font_size::SMALL)
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        let mut args = FluentArgs::new();
        args.set("shortcut", chrome::shift_shortcut(&self.localizer, 'E'));
        chrome::tip(
            button(content)
                .padding([gap::XXS, gap::S])
                .style(style::tab(self.edit_mode == EditMode::Suggest))
                .on_press(Message::ToggleSuggesting),
            self.localizer.format("suggest-toggle-tip", &args),
            tooltip::Position::Top,
        )
    }

    fn server_button(&self, compact: bool) -> Element<'_, Message> {
        let mut args = FluentArgs::new();
        if let Some(live) = &self.live {
            let connection = live.connection();
            args.set("server", server_host(connection.api.server()).to_owned());
            args.set("user", connection.user_name.clone());
        }
        let (glyph, tone, id, tip) = self.server_state();
        let mut symbol = icon(glyph).size(size::ICON_SMALL);
        symbol = match tone {
            Some(tone) => symbol.style(style::tone(tone)),
            None => symbol.style(style::muted),
        };
        let mut content = row![symbol].spacing(gap::XS).align_y(Vertical::Center);
        if !compact {
            let mut label = text(self.localizer.format(id, &args)).size(font_size::SMALL);
            if self.live.is_none() {
                label = label.style(style::muted);
            }
            content = content.push(label);
        }
        chrome::tip(
            button(content)
                .padding([gap::XXS, gap::S])
                .style(style::ghost)
                .on_press(Message::MenuItem(menu::Item::Connect)),
            self.localizer.format(tip, &args),
            tooltip::Position::Top,
        )
    }

    fn settings_message(&mut self, message: settings_dialog::Message) -> Task<Message> {
        let opens_the_panel = message == settings_dialog::Message::Dictionaries;
        self.settings.update(message);
        if !opens_the_panel {
            return Task::none();
        }
        self.open_dictionaries()
    }

    fn open_dictionaries(&mut self) -> Task<Message> {
        if self.toolchains.is_open() {
            return Task::none();
        }
        self.update(Message::Toolchains(toolchain_panel::Message::Toggle))
    }

    fn status_bar(&self) -> Element<'_, Message> {
        responsive(move |available| self.status_bar_content(available.width))
            .height(size::STATUS_BAR)
            .into()
    }

    fn status_bar_content(&self, width: f32) -> Element<'_, Message> {
        let (errors, warnings) = self.logs.counts();
        let has = |from: Widths| {
            let together = self.tickets.document().is_some();
            width >= if together { from.together } else { from.alone }
        };
        let mut indicators = row![].spacing(gap::XS).align_y(Vertical::Center);
        if self.shows_write() {
            let compiled = match self.failed_status() {
                None if has(DURATION_FROM) => self.compile_status(),
                failed => failed,
            };
            indicators = indicators.extend(compiled);
            if has(WORDS_FROM) {
                let words = self.beside.words.text(&self.localizer);
                indicators = indicators.push(words.map(status_text));
            }
            if has(POSITION_FROM) {
                indicators = indicators.push(status_text(self.cursor_position()));
            }
            if let Some(vim) = &self.vim {
                let mode = self.localizer.text(vim_mode_id(vim.mode()));
                indicators = indicators.push(status_text(mode));
            }
            indicators = indicators.push(self.suggest_button());
        }
        if let Some((people, message)) = self.people_here()
            && let Some(chips) = people.view(&self.localizer, ui_theme::colors(&self.theme()))
        {
            indicators = indicators.push(chips.map(message));
        }
        if let Some(live) = &self.live
            && let Some(waiting) = self
                .offline
                .toggle_button(live.connection(), &self.localizer)
        {
            indicators = indicators.push(waiting.map(Message::Offline));
        }
        indicators = indicators.push(self.typst_button(width < COMPACT_STATUS_BAR));

        if errors > 0 {
            let words = self.log_text("logs-errors", errors);
            indicators = indicators.push(count_button(
                Icon::CircleX,
                numbers::grouped(&self.localizer, errors),
                words,
                Tone::Danger,
                Level::Error,
            ));
        }
        if warnings > 0 && (errors > 0 || self.logs.is_open()) {
            let words = self.log_text("logs-warnings", warnings);
            indicators = indicators.push(count_button(
                Icon::TriangleAlert,
                numbers::grouped(&self.localizer, warnings),
                words,
                Tone::Warning,
                Level::Warn,
            ));
        }
        container(
            row![self.location_view()]
                .push(space().width(Fill))
                .push(indicators)
                .push(self.organization_picker())
                .push(self.server_button(width < COMPACT_STATUS_BAR))
                .spacing(gap::XS)
                .align_y(Vertical::Center),
        )
        .id(chrome::STATUS_BAR)
        .padding(padding::left(gap::S).right(gap::S))
        .width(Fill)
        .height(size::STATUS_BAR)
        .align_y(Vertical::Center)
        .style(style::chrome)
        .into()
    }

    fn log_text(&self, id: &str, count: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("count", count);
        self.localizer.format(id, &args)
    }

    fn location_view(&self) -> Element<'_, Message> {
        let mut location = row![
            text(self.location())
                .size(font_size::SMALL)
                .style(style::muted)
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        if !self.marked_files().is_empty() {
            location = location.push(
                button(
                    text(self.localizer.text("status-not-saved"))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Warning)),
                )
                .padding([gap::XXS, gap::XS])
                .style(style::ghost)
                .on_press(Message::Save),
            );
        }
        location.into()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Checks {
    quality: Vec<Problem>,
    grid: Option<presswork_typst::Grid>,
    preflight: Vec<(String, Problem)>,
    words: Option<presswork_typst::Words>,
    pages: Vec<u128>,
}

fn run_checks(output: &Output, settings: &TypesetSettings, profiles: &[ExportProfile]) -> Checks {
    let analysis = output.analysis.as_ref();
    Checks {
        quality: analysis.map_or_else(Vec::new, |analysis| analysis.quality(settings)),
        words: analysis.map(presswork_typst::Analysis::words),
        pages: analysis
            .and_then(presswork_typst::Analysis::shared_document)
            .map_or_else(Vec::new, |document| presswork_typst::page_prints(document)),
        grid: analysis.and_then(|analysis| analysis.baseline_grid(settings)),
        preflight: output
            .preflight_profiles(profiles)
            .into_iter()
            .map(|(profile, problem)| (profile.name.clone(), problem))
            .collect(),
    }
}

struct SaveError {
    file: PathBuf,
    reason: Option<io::Error>,
}

impl SaveError {
    fn new(file: &Path, reason: impl Into<Option<io::Error>>) -> Self {
        Self {
            file: file.to_path_buf(),
            reason: reason.into(),
        }
    }

    fn text(&self, localizer: &Localizer) -> String {
        let mut args = FluentArgs::new();
        args.set("file", files::display_path(&self.file));
        let Some(reason) = &self.reason else {
            return localizer.format("save-error", &args);
        };
        let key = match reason.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => "save-error-full",
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                "save-error-refused"
            }
            _ => "save-error-other",
        };
        args.set("reason", reason.to_string());
        localizer.format(key, &args)
    }
}

#[derive(Default)]
struct Replaced {
    done: bool,
    changes: Option<ChangeSet>,
    problem: Option<String>,
}

struct PathChange<'a> {
    root: &'a Path,
    file: &'a Path,
    before: &'a Path,
    old: &'a Path,
    new: &'a Path,
}

fn change_editor_paths(
    change: &PathChange<'_>,
    editor: &mut Editor,
    saved: &mut u64,
    localizer: &Localizer,
) -> Replaced {
    let text = editor.document().buffer().text();
    let edits = presswork_typst::renamed_paths(&text, change.before, change.old, change.new);
    if edits.is_empty() {
        return Replaced::default();
    }
    let clean = editor.revision() == *saved;
    let Some(changes) = outside::apply_outside(editor, edits) else {
        return Replaced::default();
    };
    let mut replaced = Replaced {
        done: true,
        changes: Some(changes),
        problem: None,
    };
    if clean {
        match write_file(change.root, change.file, editor) {
            Ok(()) => *saved = editor.revision(),
            Err(failure) => replaced.problem = Some(failure.text(localizer)),
        }
    }
    replaced
}

fn change_editor(
    root: &Path,
    file: &Path,
    editor: &mut Editor,
    saved: &mut u64,
    replacements: Vec<(std::ops::Range<Position>, String)>,
    localizer: &Localizer,
) -> Replaced {
    let author = editor.suggesting().map(str::to_owned);
    editor.set_suggesting(None);
    let result = replace_in_editor(root, file, editor, saved, replacements, localizer);
    editor.set_suggesting(author);
    result
}

fn focus_project_search() -> Task<Message> {
    operation::focus(project_search::SEARCH_INPUT)
        .chain(operation::select_all(project_search::SEARCH_INPUT))
}

fn replace_in_editor(
    root: &Path,
    file: &Path,
    editor: &mut Editor,
    saved: &mut u64,
    replacements: Vec<(std::ops::Range<Position>, String)>,
    localizer: &Localizer,
) -> Replaced {
    if replacements.is_empty() {
        return Replaced::default();
    }
    let clean = editor.revision() == *saved;
    let result = editor.perform(
        presswork_editor::Action::ReplaceAll(replacements),
        Instant::now(),
    );
    let mut replaced = match result {
        Ok(changes) => Replaced {
            done: true,
            changes,
            problem: None,
        },
        Err(error) => {
            tracing::warn!(%error, path = %file.display(), "The text was not replaced");
            return Replaced::default();
        }
    };
    if clean {
        match write_file(root, file, editor) {
            Ok(()) => *saved = editor.revision(),
            Err(failure) => replaced.problem = Some(failure.text(localizer)),
        }
    }
    replaced
}

fn write_file(root: &Path, file: &Path, editor: &Editor) -> Result<(), SaveError> {
    let path = root.join(file);
    let text = editor.document().buffer().text();
    let suggestions = editor.document().suggestions();
    let on_disk = sidecar::file_text(&text, suggestions);
    if let Err(error) = crate::versions::keep(root, file, &on_disk) {
        tracing::warn!(%error, "The earlier version was not kept");
    }
    let written =
        write_whole(&path, on_disk).and_then(|()| sidecar::save(root, file, &text, suggestions));
    match written {
        Ok(()) => {
            tracing::info!(path = %path.display(), "File saved");
            Ok(())
        }
        Err(error) => {
            tracing::error!(%error, path = %path.display(), "File not saved");
            Err(SaveError::new(file, error))
        }
    }
}

pub(crate) fn removed(editor: &Editor, kind: presswork_text::SuggestionKind) -> SourceMap {
    SourceMap::removing(
        editor
            .document()
            .suggestions()
            .iter()
            .filter(|suggestion| suggestion.kind == kind)
            .map(|suggestion| suggestion.range.start.offset()..suggestion.range.end.offset()),
    )
}

fn compiled(
    generation: u64,
    revision: u64,
    result: Result<Output, String>,
    map: SourceMap,
    files: Vec<FileSnapshot>,
) -> Message {
    match result {
        Ok(output) => Message::Compiled {
            generation,
            revision,
            output: Arc::new(output),
            map,
            files,
        },
        Err(error) => Message::CompileFailed {
            generation,
            revision,
            error,
        },
    }
}

fn hairline<'a>() -> Element<'a, Message> {
    rule::horizontal(1).style(style::hairline).into()
}

fn label_detail(localizer: &Localizer, target: &LabelTarget) -> String {
    let kind = localizer.text(label_kind_id(target.kind));
    let place = match &target.page {
        Some(page) => {
            let mut args = FluentArgs::new();
            args.set("kind", kind);
            args.set("page", page.clone());
            localizer.format("completion-label-page", &args)
        }
        None => kind,
    };
    match target.text.as_deref().filter(|text| !text.is_empty()) {
        Some(text) => {
            let mut args = FluentArgs::new();
            args.set("place", place);
            args.set("text", text.to_owned());
            localizer.format("completion-label-text", &args)
        }
        None => place,
    }
}

fn label_kind_id(kind: LabelKind) -> &'static str {
    match kind {
        LabelKind::Heading => "label-kind-heading",
        LabelKind::Figure => "label-kind-figure",
        LabelKind::Table => "label-kind-table",
        LabelKind::Listing => "label-kind-code",
        LabelKind::Equation => "label-kind-equation",
        LabelKind::Other => "label-kind-other",
    }
}

fn direct_channel(live: &LiveSession, person: uuid::Uuid) -> Task<Message> {
    let Some(organization) = live.chat().map(Chat::organization) else {
        return Task::none();
    };
    let server_dialog::Connection { api, token, .. } = live.connection().clone();
    Task::perform(
        async move {
            api.direct_channel(&token, organization, &[person])
                .await
                .map_err(server_dialog::problem)
        },
        Message::ChannelCreated,
    )
}

fn escape_key(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key: pressed, .. }) = event else {
        return None;
    };
    (pressed == keyboard::Key::Named(keyboard::key::Named::Escape)).then_some(Message::Escape)
}
fn window_event((id, event): (window::Id, window::Event)) -> Option<Message> {
    match event {
        window::Event::Closed => Some(Message::WindowClosed(id)),
        window::Event::CloseRequested => Some(Message::Window(id, chrome::Action::Close)),
        window::Event::Resized(size) => Some(Message::WindowResized(id, size)),
        window::Event::Moved(position) => Some(Message::WindowMoved(id, position)),
        window::Event::FileDropped(file) => Some(Message::FileDropped(id, file)),
        _ => None,
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "iced gives the event to a function with these types"
)]
fn shown_layout(event: Event, _: event::Status, id: window::Id) -> Option<Message> {
    let is_shown = matches!(event, Event::Window(window::Event::RedrawRequested(_)));
    is_shown.then_some(Message::LayoutShown(id))
}

fn embedded_version() -> Version {
    Version::parse(presswork_typst::version()).unwrap_or_else(|_| Version::new(0, 0, 0))
}

pub(crate) fn pin_text(pin: &VersionReq) -> String {
    pin.to_string().trim_start_matches('=').to_owned()
}

fn export_profiles(project: &Project) -> (Vec<ExportProfile>, bool) {
    let manifest = project.manifest();
    (manifest.export_profiles(), !manifest.exports.is_empty())
}

#[cfg(test)]
pub(crate) fn resize(app: &mut App, width: f32) {
    let message = Message::WindowResized(app.main_window, Size::new(width, 560.0));
    send(app, message);
}

#[cfg(test)]
pub(crate) fn send(app: &mut App, message: Message) {
    let _ = app.update(message);
}

fn suggestion_time(localizer: &Localizer, time: i64, zone: &jiff::tz::TimeZone) -> String {
    jiff::Timestamp::from_second(time).map_or_else(
        |_| String::new(),
        |time| dates::day_and_time(localizer, time, jiff::Timestamp::now(), zone),
    )
}

fn author_name(account: Option<&str>, variable: impl Fn(&str) -> Option<String>) -> String {
    let named = |name: &str| {
        let name = name.trim();
        (!name.is_empty()).then(|| name.to_owned())
    };
    account
        .and_then(named)
        .or_else(|| {
            ["USERNAME", "USER", "LOGNAME"]
                .into_iter()
                .find_map(|key| variable(key).as_deref().and_then(named))
        })
        .unwrap_or_default()
}

fn problem_mark(problem: &Problem, text: String, severity: Severity) -> Option<ProblemMark> {
    Some(ProblemMark {
        page: problem.page?,
        area: problem.area?,
        text,
        severity,
    })
}

fn lower<'a>(name: &str, panel: Element<'a, Message>) -> Element<'a, Message> {
    entrance(island::panel(panel), Ground::Window)
        .key(name)
        .into()
}

fn surface<'a>(islands: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(islands)
        .padding(padding::all(size::ISLAND_GAP).top(0))
        .width(Fill)
        .height(Fill)
        .style(style::chrome)
        .into()
}

const BALLOON_WIDTH: f32 = 380.0;
/// The height that a lower panel takes from the islands above it.
const LOWER: f32 = size::PANEL + size::ISLAND_GAP;
/// The height that a notice with a button and three lines of text needs.
const NOTICE_ROOM: f32 = 120.0;

/// The notice stands above the lower panels, because these have buttons at their right end. In
/// a window without room above the panels, it stands on them.
fn notice_bar(
    notice: &str,
    tone: Tone,
    action: Option<String>,
    panels_below: usize,
) -> Element<'_, Message> {
    let panels = u8::try_from(panels_below).map_or(0.0, f32::from) * LOWER;
    let bar = move |room: Size| {
        let fits = room.height - panels >= NOTICE_ROOM;
        let below = if fits { panels } else { 0.0 };
        container(notice_card(notice, tone, action.clone()))
            .padding(padding::all(gap::L).bottom(gap::L + below))
            .width(Fill)
            .height(Fill)
            .align_x(Horizontal::Right)
            .align_y(Vertical::Bottom)
            .into()
    };
    responsive(bar).into()
}

fn notice_card(notice: &str, tone: Tone, action: Option<String>) -> Element<'_, Message> {
    let action = action.map(|words| {
        presswork_ui::widget::small_button(words, style::primary).on_press(Message::NoticeAction)
    });
    let words = text(notice).size(font_size::SMALL);
    let card = container(
        row![
            mark(tone.symbol(), tone),
            column![words].push(action).spacing(gap::S).width(Fill),
        ]
        .push(
            button(icon(Icon::X).size(size::ICON_SMALL))
                .padding(gap::XXS)
                .style(style::ghost)
                .on_press(Message::DismissNotice),
        )
        .spacing(gap::S),
    )
    .padding([gap::S, gap::M])
    .id(NOTICE)
    .max_width(BALLOON_WIDTH)
    .style(style::popup);
    entrance(card, Ground::Window).into()
}

fn vim_mode_id(mode: VimMode) -> &'static str {
    match mode {
        VimMode::Normal => "vim-normal",
        VimMode::Insert => "vim-insert",
        VimMode::Visual => "vim-visual",
        VimMode::VisualLine => "vim-visual-line",
    }
}

/// The start of a value. A list of all headings of a book has thousands of lines.
fn first_lines(code: String) -> String {
    let Some((end, _)) = code.match_indices('\n').nth(TOOLTIP_LINES - 1) else {
        return code;
    };
    format!("{}\n…", &code[..end])
}

fn status_text<'a>(content: String) -> Element<'a, Message> {
    container(text(content).size(font_size::SMALL).style(style::muted))
        .padding([0.0, gap::S])
        .into()
}

fn count_button<'a>(
    symbol: Icon,
    count: String,
    words: String,
    tone: Tone,
    level: Level,
) -> Element<'a, Message> {
    let content = row![
        icon(symbol).size(size::ICON_SMALL).style(style::tone(tone)),
        text(count)
            .size(font_size::SMALL)
            .font(font::UI_MEDIUM)
            .style(style::tone(tone)),
    ]
    .spacing(gap::XXS)
    .align_y(Vertical::Center);
    let control = button(content)
        .padding([gap::XXS, gap::XS + gap::XXS])
        .style(style::ghost)
        .on_press(Message::Logs(log_panel::Message::Show(level)));
    chrome::tip(control, words, tooltip::Position::Top)
}

/// Each layer of the window is always there. If a notice came into a stack without its layer, the
/// open dialog would lose its place and its focus.
fn layer(shown: Option<Element<'_, Message>>) -> Element<'_, Message> {
    shown.unwrap_or_else(|| space().into())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Duration;

    use super::editor_menu::TextMenuMessage;
    use super::*;
    use iced_test::simulator;
    use presswork_api::live::{ClientMessage, ServerMessage};
    use presswork_log::LogEntry;
    use presswork_sync::TextDocument;
    use presswork_text::{ChangeSet, Edit};
    use presswork_typst::{DesignField, Diagnostic};
    use presswork_ui::theme::Scheme;

    pub(super) fn insert(text: &str) -> Message {
        Message::Editor(presswork_editor::Action::Insert(text.to_owned()))
    }

    fn compiled(output: Output) -> Message {
        Message::Compiled {
            generation: 0,
            revision: 0,
            output: Arc::new(output),
            map: SourceMap::default(),
            files: Vec::new(),
        }
    }

    fn error_at(offset: usize) -> Diagnostic {
        Diagnostic {
            severity: Severity::Error,
            source: Some(SourceRange::Main(offset..offset + 1)),
            line: None,
            message: "unknown variable: x".to_owned(),
            hints: Vec::new(),
        }
    }

    #[test]
    fn a_click_on_the_problem_moves_the_cursor_to_the_error() {
        let mut app = app();
        let line_two = app.editor.document().buffer().line_start(1).offset();
        send(
            &mut app,
            compiled(Output {
                diagnostics: vec![error_at(line_two)],
                ..Output::default()
            }),
        );

        send(
            &mut app,
            Message::Preview(presswork_preview::Action::ShowProblem),
        );

        assert_eq!(
            app.editor.document().selection().primary().head,
            Position::new(line_two)
        );
    }

    #[test]
    fn marks_show_only_while_the_text_agrees_with_the_compilation() {
        let mut app = app();
        send(
            &mut app,
            compiled(Output {
                diagnostics: vec![error_at(0)],
                ..Output::default()
            }),
        );
        assert_eq!(app.marks().len(), 1);

        send(&mut app, insert("x"));

        assert_eq!(app.marks(), []);
    }

    const TWO_PAGES: &str = "First page.\n#pagebreak()\nSecond page.";

    pub(super) fn compiled_app(text: &str) -> App {
        let mut app = app();
        app.editor = Editor::new(text);
        app.compile_now();
        app
    }

    fn page_point(app: &App, offset: usize) -> PagePoint {
        let point = app
            .pages_analysis
            .as_ref()
            .unwrap()
            .jump_from_cursor(None, offset)[0];
        PagePoint {
            x: point.x + 0.5,
            ..point
        }
    }

    fn click(point: PagePoint) -> Message {
        Message::Preview(presswork_preview::Action::Click(point))
    }

    pub(super) fn move_to(offset: usize) -> Message {
        Message::Editor(presswork_editor::Action::MoveTo {
            position: Position::new(offset),
            extend: false,
            goal: None,
        })
    }

    #[test]
    fn a_click_on_the_pages_moves_the_cursor_to_the_text_and_focuses_the_editor() {
        let mut app = compiled_app(TWO_PAGES);
        let offset = TWO_PAGES.find("Second").unwrap() + 2;
        let point = page_point(&app, offset);

        let task = app.update(click(point));

        assert_eq!(app.cursor(), Position::new(offset));
        assert!(task.units() > 0);
    }

    #[test]
    fn the_guides_draw_the_pages_again_with_the_bleed() {
        let text = "#set page(width: 100pt, height: 50pt, bleed: 5pt)\nText.";
        let mut app = compiled_app(text);
        let generation = app.compiler.generation();

        let task = app.update(Message::Preview(presswork_preview::Action::Guides));

        assert!(app.preview.guides());
        assert!(task.units() > 0);
        assert_eq!(app.compiler.generation(), generation);
    }

    #[test]
    fn a_click_on_a_thumbnail_scrolls_the_preview_to_its_page() {
        let mut app = compiled_app(TWO_PAGES);
        send(
            &mut app,
            Message::Preview(presswork_preview::Action::Scrolled(
                presswork_preview::Viewport::default(),
            )),
        );

        let task = app.update(Message::Preview(presswork_preview::Action::GoToPage(1)));

        assert!(task.units() > 0);
    }

    #[test]
    fn the_thumbnails_open_at_the_page_in_the_view() {
        use presswork_preview::Action;

        let pages = vec!["Text."; 60].join("\n#pagebreak()\n");
        let text = format!("#set page(width: 100pt, height: 100pt)\n{pages}");
        let mut hands = crate::testing::Hands::on(compiled_app(&text));
        hands.redraw();
        hands.tell(Message::Preview(Action::GoToPage(40)));
        hands.redraw();
        assert_eq!(hands.app.preview.current_page(), Some(40));

        hands.tell(Message::Preview(Action::Thumbnails));
        hands.redraw();
        hands.redraw();

        assert!(hands.visible_part("thumbnail-40") > 0.99);
        assert!(hands.visible_part("page-40") > 0.99);

        hands.tell(Message::Preview(Action::Thumbnails));
        hands.redraw();
        hands.redraw();

        assert!(hands.visible_part("page-40") > 0.99);
    }

    #[test]
    fn a_click_on_text_of_another_file_opens_the_file() {
        let folder = project_folder(&[
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            ("main.typ", "#include \"part.typ\""),
            ("part.typ", "Included words."),
        ]);
        let mut app = app();
        open(&mut app, &folder);
        app.compile_now();

        send(
            &mut app,
            click(PagePoint {
                page: 0,
                x: 72.0,
                y: 75.0,
            }),
        );

        assert_eq!(editor_text(&app), "Included words.");
        assert_eq!(app.notice, None);
    }

    #[test]
    fn a_click_without_the_built_in_engine_tells_why_nothing_happens() {
        let mut app = app();
        app.compiler.set_backend(Backend::Program(Program::new(
            PathBuf::from("typst"),
            Version::new(0, 14, 2),
        )));
        let output = Output {
            pages: Some(vec![presswork_typst::PageImage {
                width: 20,
                height: 30,
                rgba: vec![255; 20 * 30 * 4],
                ..presswork_typst::PageImage::default()
            }]),
            analysis: Some(presswork_typst::source_analysis(
                &mut presswork_typst::World::new(
                    Arc::new(presswork_typst::Fonts::embedded()),
                    None,
                ),
                "Text.",
            )),
            ..Output::default()
        };
        let generation = app.compiler.generation();
        let revision = app.editor.revision();
        send(
            &mut app,
            Message::Compiled {
                generation,
                revision,
                output: Arc::new(output),
                map: SourceMap::default(),
                files: Vec::new(),
            },
        );

        send(
            &mut app,
            click(PagePoint {
                page: 0,
                x: 5.0,
                y: 5.0,
            }),
        );

        assert_eq!(
            app.notice.as_deref(),
            Some(app.localizer.text("preview-jump-needs-engine").as_str())
        );
    }

    #[test]
    fn moving_the_cursor_marks_its_place_in_the_preview() {
        let mut app = compiled_app(TWO_PAGES);

        send(&mut app, move_to(TWO_PAGES.find("Second").unwrap()));

        assert_eq!(app.preview.marked().map(|point| point.page), Some(1));
    }

    #[test]
    fn a_click_on_a_caption_in_a_list_of_figures_marks_the_list() {
        let text = "#outline(target: figure)\n#pagebreak()\n#figure([X], caption: [Yield])";
        let mut app = compiled_app(text);
        let point = app
            .pages_analysis
            .as_ref()
            .unwrap()
            .jump_from_cursor(None, text.find("Yield").unwrap() + 2)[0];
        assert_eq!(point.page, 1);

        send(&mut app, click(point));

        assert_eq!(app.preview.marked().map(|point| point.page), Some(1));
        assert_eq!(app.cursor(), Position::new(text.find("Yield").unwrap() + 2));
    }

    #[test]
    fn typing_does_not_mark_the_preview() {
        let mut app = compiled_app(TWO_PAGES);

        send(&mut app, insert("x"));

        assert_eq!(app.preview.marked(), None);
    }

    const LENGTH: &str = "#let gap = 10pt";

    fn hover_at(offset: usize) -> Message {
        Message::Hover(Some(Position::new(offset)))
    }

    fn found(app: &App, offset: usize, tooltip: presswork_typst::Tooltip) -> Message {
        Message::TooltipFound {
            position: Position::new(offset),
            revision: app.editor.revision(),
            tooltip: Some(tooltip),
        }
    }

    #[test]
    fn a_long_value_shows_only_its_first_lines() {
        let mut app = compiled_app(LENGTH);
        let lines = |count: usize| vec!["line"; count].join("\n");
        send(&mut app, hover_at(5));

        for (value, shown) in [
            (lines(TOOLTIP_LINES), lines(TOOLTIP_LINES)),
            (lines(5000), format!("{}\n…", lines(TOOLTIP_LINES))),
        ] {
            let message = found(&app, 5, code(&value));
            send(&mut app, message);

            assert_eq!(app.help.tooltip.as_ref().unwrap().text, shown);
        }
    }

    fn code(text: &str) -> presswork_typst::Tooltip {
        presswork_typst::Tooltip::Code(text.to_owned())
    }

    #[test]
    fn resting_on_text_asks_for_its_tooltip() {
        let mut app = compiled_app(LENGTH);

        let task = app.update(hover_at(12));

        assert!(task.units() > 0);
    }

    #[test]
    fn a_found_tooltip_shows_at_the_hovered_text() {
        let mut app = compiled_app(LENGTH);
        send(&mut app, hover_at(12));

        let message = found(&app, 12, code("10pt = 3.53mm"));
        send(&mut app, message);

        assert_eq!(
            app.help.tooltip,
            Some(presswork_editor::Tooltip {
                position: Position::new(12),
                text: "10pt = 3.53mm".to_owned(),
                code: true,
                docs: None,
            })
        );
    }

    #[test]
    fn a_tooltip_for_another_position_or_other_text_is_dropped() {
        let mut app = compiled_app(LENGTH);
        send(&mut app, hover_at(12));

        let other_position = found(&app, 5, code("10pt"));
        send(&mut app, other_position);
        let other_text = Message::TooltipFound {
            position: Position::new(12),
            revision: app.editor.revision() + 1,
            tooltip: Some(code("10pt")),
        };
        send(&mut app, other_text);

        assert_eq!(app.help.tooltip, None);
    }

    fn typed_app(text: &str) -> App {
        let mut app = compiled_app(text);
        send(&mut app, move_to(text.len()));
        app
    }

    fn completion(
        label: &str,
        text: &str,
        select: std::ops::Range<usize>,
    ) -> presswork_typst::Completion {
        presswork_typst::Completion {
            kind: presswork_typst::CompletionKind::Function,
            label: label.to_owned(),
            detail: None,
            text: text.to_owned(),
            select,
            target: None,
        }
    }

    fn completions_found(app: &App, from: usize) -> Message {
        Message::CompletionsFound {
            revision: app.editor.revision(),
            offset: app.cursor().offset(),
            explicit: false,
            completions: Some(presswork_typst::Completions {
                from,
                items: vec![
                    completion("text", "text()", 5..5),
                    completion("table", "table()", 6..6),
                    completion("rgb", "rgb()", 4..4),
                ],
            }),
        }
    }

    fn labels(app: &App) -> Vec<String> {
        app.help.completions.as_ref().map_or_else(Vec::new, |list| {
            list.items.iter().map(|item| item.label.clone()).collect()
        })
    }

    fn open_completions(text: &str) -> App {
        let mut app = typed_app(text);
        let found = completions_found(&app, 1);
        send(&mut app, found);
        app
    }

    #[test]
    fn found_completions_show_the_items_that_match_the_typed_text() {
        let app = open_completions("#t");

        assert_eq!(labels(&app), ["text", "table"]);
    }

    #[test]
    fn completions_for_other_text_are_dropped() {
        let mut app = typed_app("#t");
        let mut found = completions_found(&app, 1);
        if let Message::CompletionsFound { revision, .. } = &mut found {
            *revision += 1;
        }

        send(&mut app, found);

        assert_eq!(app.help.completions, None);
    }

    #[test]
    fn accepting_the_next_item_puts_it_into_the_text() {
        let mut app = open_completions("#t");

        send(&mut app, Message::Complete(CompletionEvent::Next));
        send(&mut app, Message::Complete(CompletionEvent::Accept));

        assert_eq!(app.editor.document().buffer().to_string(), "#table()");
        assert_eq!(app.cursor(), Position::new(7));
        assert_eq!(app.help.completions, None);
    }

    #[test]
    fn a_chosen_item_goes_into_the_text() {
        let mut app = open_completions("#t");

        send(&mut app, Message::Complete(CompletionEvent::Choose(0)));

        assert_eq!(app.editor.document().buffer().to_string(), "#text()");
        assert_eq!(app.cursor(), Position::new(6));
    }

    #[test]
    fn escape_and_cursor_moves_close_the_list() {
        let mut app = open_completions("#t");
        send(&mut app, Message::Complete(CompletionEvent::Close));
        assert_eq!(app.help.completions, None);

        let mut app = open_completions("#t");
        send(&mut app, move_to(0));
        assert_eq!(app.help.completions, None);
    }

    #[test]
    fn typing_and_control_space_ask_for_completions() {
        let mut app = typed_app("#t");

        assert!(
            app.update(Message::Complete(CompletionEvent::Request))
                .units()
                > 0
        );
        assert!(app.update(insert("e")).units() > 1);
    }

    fn label_completion(
        kind: presswork_typst::LabelKind,
        text: Option<&str>,
        page: Option<&str>,
    ) -> presswork_typst::Completion {
        presswork_typst::Completion {
            kind: presswork_typst::CompletionKind::Label,
            target: Some(presswork_typst::LabelTarget {
                name: "cat".to_owned(),
                kind,
                text: text.map(str::to_owned),
                page: page.map(str::to_owned),
            }),
            ..completion("cat", "cat", 3..3)
        }
    }

    fn label_details(items: Vec<presswork_typst::Completion>) -> Vec<Option<String>> {
        let mut app = typed_app("See @");
        let found = Message::CompletionsFound {
            revision: app.editor.revision(),
            offset: app.cursor().offset(),
            explicit: false,
            completions: Some(presswork_typst::Completions { from: 5, items }),
        };
        send(&mut app, found);
        app.help.completions.map_or_else(Vec::new, |list| {
            list.items.into_iter().map(|item| item.detail).collect()
        })
    }

    #[test]
    fn a_label_completion_tells_the_kind_the_page_and_the_text() {
        use presswork_typst::LabelKind;

        let details = label_details(vec![
            label_completion(LabelKind::Figure, Some("A cat"), Some("4")),
            label_completion(LabelKind::Heading, None, Some("iv")),
            label_completion(LabelKind::Listing, Some("Code"), None),
        ]);

        assert_eq!(
            details,
            [
                Some("Figure, page 4: A cat".to_owned()),
                Some("Heading, page iv".to_owned()),
                Some("Code: Code".to_owned()),
            ]
        );
    }

    #[test]
    fn each_label_kind_has_english_text() {
        use presswork_typst::LabelKind;
        let localizer = Localizer::english();

        for kind in [
            LabelKind::Heading,
            LabelKind::Figure,
            LabelKind::Table,
            LabelKind::Listing,
            LabelKind::Equation,
            LabelKind::Other,
        ] {
            let id = label_kind_id(kind);
            assert_ne!(localizer.text(id), id);
        }
    }

    const CHAPTERS: &str = "= One\nText.\n#pagebreak()\n= Two\nMore.";

    fn click_in<S>(app: &mut App, selector: S)
    where
        S: iced_test::Selector + Send,
        S::Output: iced_test::selector::Bounded + Clone + Send + Sync + 'static,
    {
        let mut ui = simulator(app.view());
        ui.click(selector).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(app, message);
        }
    }

    #[test]
    fn the_first_lines_of_the_islands_are_at_one_height() {
        let app = compiled_app(CHAPTERS);
        let mut ui = simulator(app.view());

        let tops = ["Structure", "Scratchpad", "Preview"]
            .map(|title| ui.find(title).unwrap().bounds().y.to_bits());

        assert_eq!(tops, [tops[0]; 3]);
    }

    #[test]
    fn the_rows_of_a_panel_start_below_its_title() {
        let app = compiled_app(CHAPTERS);
        let mut ui = simulator(app.view());

        let [title, row] = ["Structure", "One"].map(|words| ui.find(words).unwrap().bounds().x);

        assert!((title - row).abs() < 0.01, "{title} {row}");
    }

    #[test]
    fn the_outline_shows_the_headings_of_the_pages() {
        let app = compiled_app(CHAPTERS);

        let mut ui = simulator(app.view());

        assert!(ui.find("One").is_ok());
        assert!(ui.find("Two").is_ok());
    }

    #[test]
    fn a_click_on_a_heading_moves_the_cursor_and_marks_its_page() {
        let mut app = compiled_app(CHAPTERS);

        click_in(&mut app, "Two");

        assert_eq!(app.cursor(), Position::new(CHAPTERS.find("= Two").unwrap()));
        assert_eq!(app.preview.marked().map(|point| point.page), Some(1));
    }

    #[test]
    fn a_heading_in_another_file_opens_the_file() {
        let folder = project_folder(&[
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            ("main.typ", "#include \"part.typ\""),
            ("part.typ", "= Part"),
        ]);
        let mut app = app();
        open(&mut app, &folder);
        app.compile_now();

        click_in(&mut app, "Part");

        assert_eq!(editor_text(&app), "= Part");
        assert_eq!(app.cursor(), Position::new(0));
    }

    #[test]
    fn the_outline_button_closes_and_opens_the_outline() {
        let mut app = compiled_app(CHAPTERS);

        let title = app.localizer.text("outline-title");
        click_in(&mut app, iced_test::selector::id(strip::OUTLINE));
        assert!(simulator(app.view()).find(title.as_str()).is_err());

        click_in(&mut app, iced_test::selector::id(strip::OUTLINE));
        assert!(simulator(app.view()).find(title.as_str()).is_ok());
    }

    #[test]
    fn without_the_built_in_engine_the_outline_tells_why_it_is_empty() {
        let mut app = app();
        app.compiler.set_backend(Backend::Program(Program::new(
            PathBuf::from("typst"),
            Version::new(0, 14, 2),
        )));

        let mut ui = simulator(app.view());

        assert!(
            ui.find("The structure is available only with the built-in Typst engine.")
                .is_ok()
        );
    }

    #[test]
    fn another_project_clears_the_outline() {
        let mut app = compiled_app(CHAPTERS);

        open(&mut app, &book());

        assert!(simulator(app.view()).find("One").is_err());
    }

    const DOT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><rect width=\"10\" height=\"10\"/></svg>";

    fn publish(app: &mut App) {
        send(app, Message::SelectWorkspace(Workspace::Publish));
    }

    #[test]
    fn without_a_project_the_publish_workspace_asks_for_one() {
        let mut app = app();

        publish(&mut app);

        assert!(
            simulator(app.view())
                .find("Open a project to export it.")
                .is_ok()
        );
    }

    #[test]
    fn the_publish_workspace_shows_the_export_profiles_of_the_project() {
        let folder = project_folder(&[
            (
                "presswork.toml",
                "[project]\nname = \"The Book\"\n\n[[export]]\nname = \"print\"\nstandards = [\"a-2b\"]\noutput = \"out/book.pdf\"\n",
            ),
            ("main.typ", "= Book"),
        ]);
        let mut app = app();
        open(&mut app, &folder);

        publish(&mut app);

        let mut ui = simulator(app.view());
        assert!(ui.find("print").is_ok());
        assert!(ui.find("out/book.pdf").is_ok());
    }

    #[test]
    fn the_export_button_starts_the_export() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        publish(&mut app);

        click_in(
            &mut app,
            iced_test::selector::id(publish_view::export_id(0)),
        );

        assert!(simulator(app.view()).find("Exporting…").is_ok());
    }

    #[test]
    fn a_finished_export_shows_its_file() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        publish(&mut app);

        app.export_now(0);

        assert!(folder.path().join("main.pdf").is_file());
        assert!(folder.path().join("PDF.report.json").is_file());
        assert!(simulator(app.view()).find(EXPORTED).is_ok());
    }

    #[test]
    fn a_click_on_an_export_problem_selects_its_source() {
        let text = "Text.\n#image(\"dot.svg\", width: 1in)";
        let folder = project_folder(&[
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            ("main.typ", text),
            ("dot.svg", DOT),
        ]);
        let mut app = app();
        open(&mut app, &folder);
        publish(&mut app);
        app.export_now(0);

        click_in(&mut app, "Page 1: The image has no alternative text.");

        assert_eq!(app.workspace, Workspace::Write);
        assert_eq!(
            app.selection_bounds(),
            (text.find("image").unwrap(), text.len())
        );
    }

    fn profile_form(message: crate::export_form::Message) -> Message {
        Message::Publish(publish_view::Message::Form(message))
    }

    fn add_profile(app: &mut App, name: &str) {
        let name =
            crate::export_form::Message::Set(crate::export_form::Field::Name, name.to_owned());
        send(app, Message::Publish(publish_view::Message::Add));
        send(app, profile_form(name));
        send(app, profile_form(crate::export_form::Message::Save));
    }

    #[test]
    fn a_new_profile_goes_into_the_manifest_and_the_list() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        publish(&mut app);

        add_profile(&mut app, "print");

        assert!(!app.publish.has_form());
        assert!(simulator(app.view()).find("print").is_ok());
        assert_eq!(
            fs::read_to_string(folder.path().join("presswork.toml")).unwrap(),
            "[project]\nname = \"The Book\"\n\n[[export]]\nname = \"PDF\"\n\n[[export]]\nname = \"print\"\n"
        );
    }

    #[test]
    fn a_new_profile_shows_in_the_manifest_that_is_open_in_the_editor() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "presswork.toml");
        publish(&mut app);

        add_profile(&mut app, "print");

        assert!(editor_text(&app).contains("name = \"print\""));
        assert!(app.is_saved());
    }

    #[test]
    fn a_manifest_with_unsaved_changes_stops_a_new_profile() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "presswork.toml");
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::Insert("# Draft\n".to_owned())),
        );
        publish(&mut app);

        add_profile(&mut app, "print");

        let words = app.localizer.text("publish-profiles-unsaved");
        assert!(simulator(app.view()).find(words).is_ok());
        assert!(editor_text(&app).contains("# Draft"));
        assert_eq!(app.project.as_ref().unwrap().manifest().exports.len(), 0);
    }

    #[test]
    fn escape_closes_the_form_of_a_profile_without_a_change() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        publish(&mut app);
        send(&mut app, Message::Publish(publish_view::Message::Edit(0)));
        assert!(
            simulator(app.view())
                .find("Edit the export profile")
                .is_ok()
        );

        let _ = app.escape();

        assert!(!app.publish.has_form());
        assert_eq!(app.project.as_ref().unwrap().manifest().exports.len(), 0);
    }

    #[test]
    fn another_project_clears_the_export_results() {
        let (first, second) = (book(), book());
        let mut app = app();
        open(&mut app, &first);
        publish(&mut app);
        app.export_now(0);
        assert!(simulator(app.view()).find(EXPORTED).is_ok());

        open(&mut app, &second);
        publish(&mut app);

        assert!(simulator(app.view()).find(EXPORTED).is_err());
    }

    const EXPORTED: &str = "Presswork wrote main.pdf and the build report PDF.report.json.";

    fn english_dictionary() -> Message {
        let mut dictionaries = presswork_language::Dictionaries::default();
        dictionaries.insert(
            "en-US",
            presswork_language::Dictionary::new(b"SET UTF-8\n", b"4\nthe\ncat\nsat\non\n").unwrap(),
        );
        Message::Proofreading(proofreading::Message::Loaded(Arc::new(dictionaries)))
    }

    fn marks_of(app: &App, kind: MarkKind) -> Vec<std::ops::Range<Position>> {
        app.marks()
            .into_iter()
            .filter(|mark| mark.kind == kind)
            .map(|mark| mark.range)
            .collect()
    }

    fn spelling_marks(app: &App) -> Vec<std::ops::Range<Position>> {
        marks_of(app, MarkKind::Spelling)
    }

    #[test]
    fn misspelled_words_of_the_editor_text_have_marks() {
        let mut app = compiled_app("The cat sat on the mta.");
        send(&mut app, english_dictionary());

        app.proofread_now();

        assert_eq!(spelling_marks(&app), [Position::new(19)..Position::new(22)]);
        send(&mut app, insert("x"));
        assert_eq!(spelling_marks(&app), []);
    }

    #[test]
    fn resting_on_a_misspelled_word_shows_its_problem_at_once() {
        let mut app = compiled_app("The cat sat on the mta.");
        send(&mut app, english_dictionary());
        app.proofread_now();

        let task = app.update(hover_at(20));

        assert_eq!(task.units(), 0);
        assert_eq!(
            app.help.tooltip,
            Some(presswork_editor::Tooltip {
                position: Position::new(20),
                text: format!(
                    "The word “mta” is not in the dictionary for en.\n\
                     Push {} to show the corrections.",
                    crate::chrome::shortcut(&app.localizer, '.')
                ),
                code: false,
                docs: None,
            })
        );
    }

    const STYLE_BOOK: &str = "The cat sat on the mta.";

    fn styled_book(style: &str) -> tempfile::TempDir {
        project_folder(&[
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            ("main.typ", STYLE_BOOK),
            ("presswork-style.toml", style),
        ])
    }

    #[test]
    fn house_style_problems_of_the_project_have_marks() {
        let (app, _folder) = proofread_style_book();

        assert_eq!(
            marks_of(&app, MarkKind::Style),
            [Position::new(19)..Position::new(22)]
        );
    }

    fn proofread_style_book() -> (App, tempfile::TempDir) {
        let folder = styled_book("[[rule]]\ntext = \"mta\"\nreplacement = \"mat\"\n");
        let mut app = app();
        open(&mut app, &folder);
        app.compile_now();
        app.proofread_now();
        (app, folder)
    }

    #[test]
    fn command_period_on_a_style_problem_offers_its_replacement() {
        let (mut app, _folder) = proofread_style_book();
        send(&mut app, move_to(20));

        send(&mut app, Message::Complete(CompletionEvent::Correct));
        assert_eq!(labels(&app), ["mat"]);
        send(&mut app, Message::Complete(CompletionEvent::Accept));

        assert_eq!(
            app.editor.document().buffer().to_string(),
            "The cat sat on the mat."
        );
    }

    #[test]
    fn typing_closes_the_corrections() {
        let (mut app, _folder) = proofread_style_book();
        send(&mut app, move_to(22));
        send(&mut app, Message::Complete(CompletionEvent::Correct));
        assert_eq!(labels(&app), ["mat"]);

        send(&mut app, insert("x"));

        assert_eq!(labels(&app), Vec::<String>::new());
    }

    #[test]
    fn suggestions_for_a_misspelled_word_replace_the_whole_word() {
        let mut app = compiled_app(STYLE_BOOK);
        send(&mut app, english_dictionary());
        app.proofread_now();
        send(&mut app, move_to(20));

        let task = app.update(Message::Complete(CompletionEvent::Correct));
        assert!(task.units() > 0);
        let found = misspelling_found(&app, &["mat", "met"]);
        send(&mut app, found);
        assert_eq!(labels(&app), ["mat", "met"]);
        send(&mut app, Message::Complete(CompletionEvent::Accept));

        assert_eq!(
            app.editor.document().buffer().to_string(),
            "The cat sat on the mat."
        );
    }

    fn misspelling_found(app: &App, suggestions: &[&str]) -> Message {
        Message::CorrectionsFound {
            revision: app.editor.revision(),
            range: 19..22,
            word: "mta".to_owned(),
            suggestions: suggestions
                .iter()
                .map(|suggestion| (*suggestion).to_owned())
                .collect(),
        }
    }

    fn proofread_spelling_book() -> (App, tempfile::TempDir) {
        let folder = project_folder(&[
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            ("main.typ", STYLE_BOOK),
        ]);
        let mut app = app();
        open(&mut app, &folder);
        app.compile_now();
        send(&mut app, english_dictionary());
        app.proofread_now();
        send(&mut app, move_to(20));
        (app, folder)
    }

    #[test]
    fn the_corrections_of_a_misspelled_word_end_with_adding_it_to_the_word_list() {
        let (mut app, folder) = proofread_spelling_book();
        let found = misspelling_found(&app, &["mat"]);
        send(&mut app, found);
        assert_eq!(labels(&app), ["mat", "Add “mta” to the word list"]);

        send(&mut app, Message::Complete(CompletionEvent::Choose(1)));

        assert_eq!(
            fs::read_to_string(folder.path().join("presswork-words.txt")).unwrap(),
            "mta\n"
        );
        assert_eq!(app.editor.document().buffer().to_string(), STYLE_BOOK);
        assert_eq!(spelling_marks(&app), []);
        assert_eq!(app.help.completions, None);
    }

    fn text_commands(app: &App) -> Vec<String> {
        let entries = app.text_entries();
        entries
            .iter()
            .map(|entry| entry.words().to_owned())
            .collect()
    }

    #[test]
    fn the_menu_of_a_misspelled_word_starts_with_the_corrections() {
        let (mut app, _folder) = proofread_spelling_book();

        let task = app.update(Message::TextMenu(TextMenuMessage::Open));
        assert!(task.units() > 0);
        let found = misspelling_found(&app, &["mat", "met"]);
        send(&mut app, found);

        assert_eq!(app.help.completions, None);
        assert_eq!(
            text_commands(&app)[..5],
            ["mat", "met", "Add “mta” to the word list", "Cut", "Copy"]
        );
        send(&mut app, Message::TextMenu(TextMenuMessage::Correct(0)));
        assert_eq!(
            app.editor.document().buffer().to_string(),
            "The cat sat on the mat."
        );
    }

    #[test]
    fn the_menu_shows_at_most_five_corrections_and_then_the_word_lists() {
        let (mut app, _folder) = proofread_spelling_book();
        send(&mut app, Message::TextMenu(TextMenuMessage::Open));
        let found = misspelling_found(&app, &["mat", "met", "ma", "mt", "eta", "data"]);
        send(&mut app, found);

        let commands = text_commands(&app);
        assert_eq!(commands[4..7], ["eta", "Add “mta” to the word list", "Cut"]);
        send(&mut app, Message::TextMenu(TextMenuMessage::Correct(6)));

        assert_eq!(spelling_marks(&app), []);
    }

    #[test]
    fn a_label_has_its_new_name_in_the_menu() {
        let mut app = compiled_app("= Ink <ink>\nWords.");
        let rename = "Rename the label…".to_owned();

        send(&mut app, move_to(8));
        send(&mut app, Message::TextMenu(TextMenuMessage::Open));
        assert!(text_commands(&app).contains(&rename));

        send(&mut app, move_to(14));
        send(&mut app, Message::TextMenu(TextMenuMessage::Open));
        assert!(!text_commands(&app).contains(&rename));
    }

    #[test]
    fn cut_and_paste_from_the_menu_change_the_text() {
        let mut app = compiled_app("One line.");
        let text = |app: &App| app.editor.document().buffer().to_string();
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::SelectAll),
        );

        let task = app.update(Message::TextMenu(TextMenuMessage::Cut));
        assert!(task.units() > 0);
        assert_eq!(text(&app), "");

        let pasted = Some("Two lines.".to_owned());
        send(&mut app, Message::TextMenu(TextMenuMessage::Pasted(pasted)));
        assert_eq!(text(&app), "Two lines.");
    }

    /// The app after a paste into an empty text. A test thread has less stack than the
    /// main thread, where the window works.
    fn app_with_paste(text: String) -> App {
        let mut app = compiled_app("");
        send(
            &mut app,
            Message::TextMenu(TextMenuMessage::Pasted(Some(text))),
        );
        app.compile_now();
        send(
            &mut app,
            Message::Preview(presswork_preview::Action::ProblemLasts(1)),
        );
        app
    }

    #[test]
    fn a_paste_of_sixteen_thousand_rules_shows_an_error() {
        let app = app_with_paste("#set text(red)\n".repeat(16_000));

        let mut ui = simulator(app.view());

        assert!(ui.find("Not compiled: 1 error").is_ok());
        assert_eq!(app.editor.document().buffer().line_count(), 16_001);
    }

    #[test]
    fn a_paste_of_a_sum_with_sixteen_thousand_terms_shows_an_error() {
        let app = app_with_paste(format!("#let sum = 0{}", " + 1".repeat(16_000)));

        let mut ui = simulator(app.view());

        assert!(ui.find("Not compiled: 1 error").is_ok());
    }

    const PERSONAL: &str = "personal-words.txt";

    fn personal_list(app: &mut App) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        app.proofreader
            .set_personal_list(Some(folder.path().join(PERSONAL)));
        folder
    }

    #[test]
    fn with_a_project_the_corrections_offer_both_word_lists() {
        let (mut app, folder) = proofread_spelling_book();
        let personal = personal_list(&mut app);
        let found = misspelling_found(&app, &["mat"]);
        send(&mut app, found);
        assert_eq!(
            labels(&app),
            [
                "mat",
                "Add “mta” to the word list",
                "Add “mta” to the personal dictionary"
            ]
        );

        send(&mut app, Message::Complete(CompletionEvent::Choose(2)));

        assert_eq!(
            fs::read_to_string(personal.path().join(PERSONAL)).unwrap(),
            "mta\n"
        );
        assert!(!folder.path().join("presswork-words.txt").exists());
        assert_eq!(spelling_marks(&app), []);
    }

    #[test]
    fn without_a_project_the_corrections_offer_the_personal_dictionary() {
        let mut app = compiled_app(STYLE_BOOK);
        let _personal = personal_list(&mut app);
        send(&mut app, english_dictionary());
        app.proofread_now();
        send(&mut app, move_to(20));
        let found = misspelling_found(&app, &["mat"]);

        send(&mut app, found);

        assert_eq!(
            labels(&app),
            ["mat", "Add “mta” to the personal dictionary"]
        );
    }

    #[test]
    fn a_misspelled_word_without_suggestions_can_still_go_into_the_word_list() {
        let (mut app, _folder) = proofread_spelling_book();
        let found = misspelling_found(&app, &[]);

        send(&mut app, found);

        assert_eq!(labels(&app), ["Add “mta” to the word list"]);
        assert_eq!(app.help.tooltip, None);
    }

    #[test]
    fn command_period_without_a_problem_says_that_there_are_no_corrections() {
        let mut app = compiled_app("The cat sat on the mat.");
        send(&mut app, english_dictionary());
        app.proofread_now();
        send(&mut app, move_to(5));

        send(&mut app, Message::Complete(CompletionEvent::Correct));

        assert_eq!(app.help.completions, None);
        assert_eq!(
            app.help
                .tooltip
                .as_ref()
                .map(|tooltip| tooltip.text.as_str()),
            Some("Presswork has no corrections for the text at the cursor.")
        );
    }

    #[test]
    fn a_house_style_file_that_is_not_valid_shows_a_notice() {
        let folder = styled_book("[[rule]]\nmessage = \"No text.\"\n");
        let mut app = app();

        open(&mut app, &folder);

        assert_eq!(
            app.notice.as_deref(),
            Some("Rule 1 in presswork-style.toml has no text and no pattern.")
        );
    }

    #[test]
    fn the_word_list_of_the_project_permits_its_words() {
        let folder = project_folder(&[
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            ("main.typ", "The cat sat on the mta."),
            ("presswork-words.txt", "mta\n"),
        ]);
        let mut app = app();
        open(&mut app, &folder);
        app.compile_now();
        send(&mut app, english_dictionary());

        app.proofread_now();

        assert_eq!(spelling_marks(&app), []);
    }

    const SHORT_END: &str = "A line of text \\ it.";
    const SHORT_END_PROBLEM: &str = "qa-problem-0";

    fn typeset_app() -> App {
        let mut app = compiled_app(SHORT_END);
        send(&mut app, Message::SelectWorkspace(Workspace::Typeset));
        app
    }

    #[test]
    fn the_typeset_workspace_shows_the_preview_beside_the_problems() {
        let app = typeset_app();

        let mut ui = simulator(app.view());

        assert!(ui.find("3 characters · page 1").is_ok());
        assert!(ui.find(iced::widget::Id::from("page-0".to_owned())).is_ok());
    }

    #[test]
    fn a_click_on_a_layout_problem_shows_it_in_the_preview() {
        let mut app = typeset_app();

        click_in(&mut app, iced_test::selector::id(SHORT_END_PROBLEM));

        assert_eq!(app.workspace, Workspace::Typeset);
        let area = app.quality[0].area.unwrap();
        let marked = app.preview.marked().unwrap();
        assert_eq!(marked.page, 0);
        assert!(
            marked.x > area.x
                && marked.x < area.x + area.width
                && marked.y > area.y
                && marked.y < area.y + area.height,
            "{marked:?} {area:?}"
        );
        assert_eq!(app.shown_problem, Some(0));
    }

    #[test]
    fn the_source_button_of_a_layout_problem_selects_its_source() {
        let mut app = typeset_app();

        click_in(&mut app, iced::widget::Id::from("qa-source-0".to_owned()));

        assert_eq!(app.workspace, Workspace::Write);
        let start = SHORT_END.find("it.").unwrap();
        assert_eq!(app.selection_bounds(), (start, start + 3));
    }

    #[test]
    fn with_the_preview_in_its_own_window_the_typeset_workspace_shows_only_the_problems() {
        let mut app = compiled_app(SHORT_END);
        let _ = detach(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Typeset));

        let mut ui = simulator(app.view());

        assert!(ui.find("3 characters · page 1").is_ok());
        assert!(
            ui.find(iced::widget::Id::from("page-0".to_owned()))
                .is_err()
        );
    }

    #[test]
    fn a_new_compilation_forgets_the_shown_problem() {
        let mut app = typeset_app();
        click_in(&mut app, iced_test::selector::id(SHORT_END_PROBLEM));

        app.compile_now();

        assert_eq!(app.shown_problem, None);
    }

    fn grid_problems(app: &App) -> usize {
        app.quality
            .iter()
            .filter(|problem| matches!(problem.kind, presswork_typst::ProblemKind::OffGrid { .. }))
            .count()
    }

    #[test]
    fn the_baseline_grid_of_the_project_finds_body_lines_off_the_grid() {
        let text = "#set page(width: 200pt, height: auto, margin: 10pt)\n\
                    #set text(size: 10pt, top-edge: 10pt, bottom-edge: 0pt)\n\
                    #set par(leading: 2pt, spacing: 2pt)\n\
                    The first one.\n\nThe second one.\n\n#v(6pt)\nThe third one.";
        let grid = "[project]\nname = \"The Book\"\n\n[typeset]\nbaseline-grid = \"12pt\"\n";
        let mut app = app();
        let with_grid = project_folder(&[("presswork.toml", grid), ("main.typ", text)]);
        open(&mut app, &with_grid);
        app.compile_now();
        assert_eq!(grid_problems(&app), 1);

        let without = project_folder(&[
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            ("main.typ", text),
        ]);
        open(&mut app, &without);
        app.compile_now();
        assert_eq!(grid_problems(&app), 0);
    }

    #[test]
    fn the_preview_gets_the_baseline_grid_of_the_project() {
        let grid = "[project]\nname = \"The Book\"\n\n[typeset]\nbaseline-grid = \"12pt\"\nbaseline-start = \"30pt\"\n";
        let folder = project_folder(&[("presswork.toml", grid), ("main.typ", "Text.")]);
        let mut app = app();
        open(&mut app, &folder);

        app.compile_now();

        assert_eq!(
            app.preview.baseline_grid(),
            Some(presswork_typst::Grid {
                start: 30.0,
                step: 12.0,
                from: presswork_project::BaselineFrom::Page,
            })
        );
    }

    fn problem_marks(app: &App) -> Vec<(usize, &str, Severity)> {
        app.preview
            .problem_marks()
            .iter()
            .map(|mark| (mark.page, mark.text.as_str(), mark.severity))
            .collect()
    }

    #[test]
    fn layout_problems_have_marks_on_the_preview_pages() {
        let app = compiled_app(SHORT_END);

        assert_eq!(
            problem_marks(&app),
            [(
                0,
                "The last line of a paragraph has only 3 characters.",
                Severity::Warning
            )]
        );
    }

    #[test]
    fn preflight_problems_of_the_export_profiles_have_marks_on_the_preview_pages() {
        let folder = project_folder(&[
            (
                "presswork.toml",
                "[project]\nname = \"The Book\"\n\n[[export]]\nname = \"Print\"\ncolors = \"cmyk\"\n",
            ),
            ("main.typ", "#text(fill: rgb(\"#ff0000\"))[Red] 日"),
        ]);
        let mut app = app();
        open(&mut app, &folder);

        app.compile_now();

        assert_eq!(
            problem_marks(&app),
            [
                (
                    0,
                    "Export profile “Print”: The document uses the color rgb(\"#ff0000\"). \
                     The profile permits only CMYK, gray, and spot colors.",
                    Severity::Error
                ),
                (0, "No font has these characters: 日", Severity::Error),
            ]
        );
    }

    const CATS: &str = "a cat and a cat";

    fn find(message: find_bar::Message) -> Message {
        Message::Find(message)
    }

    fn finding(query: &str) -> App {
        let mut app = typed_app(CATS);
        send(&mut app, control_key('f'));
        send(&mut app, find(find_bar::Message::Query(query.to_owned())));
        app
    }

    fn selected(app: &App) -> (usize, usize) {
        let range = app.editor.document().selection().primary();
        (range.start().offset(), range.end().offset())
    }

    fn found_marks(app: &App) -> usize {
        app.marks()
            .iter()
            .filter(|mark| mark.kind == MarkKind::Match)
            .count()
    }

    fn text_of(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    fn project_search_shortcut() -> Message {
        let mut message = control_key('f');
        if let Message::Key(keyboard::Event::KeyPressed { modifiers, .. }) = &mut message {
            *modifiers |= keyboard::Modifiers::SHIFT;
        }
        message
    }

    fn replace_shortcut() -> Message {
        let Message::Key(keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            modifiers,
            text,
            repeat,
        }) = control_key(if cfg!(target_os = "macos") { 'f' } else { 'h' })
        else {
            unreachable!()
        };
        let modifiers = if cfg!(target_os = "macos") {
            modifiers | keyboard::Modifiers::ALT
        } else {
            modifiers
        };
        Message::Key(keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            modifiers,
            text,
            repeat,
        })
    }

    #[test]
    fn the_find_shortcut_opens_the_find_bar_with_the_selected_word() {
        let mut app = typed_app(CATS);
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::SelectWord(Position::new(3))),
        );

        send(&mut app, control_key('f'));

        assert!(app.find.is_open());
        assert_eq!(found_marks(&app), 2);
    }

    #[test]
    fn a_query_marks_all_matches_and_selects_the_next_one() {
        let app = finding("cat");

        assert_eq!(found_marks(&app), 2);
        assert_eq!(selected(&app), (2, 5));
        assert!(simulator(app.view()).find("1 of 2").is_ok());
    }

    #[test]
    fn next_and_previous_go_through_the_matches() {
        let mut app = finding("cat");

        send(&mut app, find(find_bar::Message::Next));
        assert_eq!(selected(&app), (12, 15));
        send(&mut app, find(find_bar::Message::Next));
        assert_eq!(selected(&app), (2, 5));
        send(&mut app, find(find_bar::Message::Previous));
        assert_eq!(selected(&app), (12, 15));
    }

    #[test]
    fn enter_with_shift_goes_to_the_previous_match() {
        let mut app = finding("cat");

        send(
            &mut app,
            Message::Key(keyboard::Event::ModifiersChanged(
                keyboard::Modifiers::SHIFT,
            )),
        );
        send(&mut app, find(find_bar::Message::Submit));

        assert_eq!(selected(&app), (12, 15));
    }

    #[test]
    fn replace_changes_the_selected_match_and_selects_the_next() {
        let mut app = finding("cat");
        send(
            &mut app,
            find(find_bar::Message::Replacement("dog".to_owned())),
        );

        send(&mut app, find(find_bar::Message::Replace));

        assert_eq!(text_of(&app), "a dog and a cat");
        assert_eq!(selected(&app), (12, 15));
    }

    #[test]
    fn a_failed_save_tells_the_reason() {
        let localizer = Localizer::english();
        let text = |kind: io::ErrorKind| {
            let error = SaveError::new(Path::new("main.typ"), io::Error::from(kind));
            error.text(&localizer)
        };

        assert!(text(io::ErrorKind::StorageFull).ends_with("The disk is full."));
        assert!(text(io::ErrorKind::PermissionDenied).contains("the right to change"));
        assert!(text(io::ErrorKind::TimedOut).contains("timed out"));
        let unknown = SaveError::new(Path::new("main.typ"), None).text(&localizer);
        assert!(unknown.ends_with(" main.typ."), "{unknown}");
    }

    #[test]
    fn replace_all_changes_all_matches_in_one_undo_step() {
        let mut app = finding("cat");
        send(
            &mut app,
            find(find_bar::Message::Replacement("dog".to_owned())),
        );

        send(&mut app, find(find_bar::Message::ReplaceAll));
        assert_eq!(text_of(&app), "a dog and a dog");

        send(&mut app, Message::Editor(presswork_editor::Action::Undo));
        assert_eq!(text_of(&app), CATS);
    }

    #[test]
    fn the_matches_follow_the_changes_of_the_text() {
        let mut app = finding("cat");

        send(&mut app, move_to(CATS.len()));
        send(&mut app, insert(" cat"));

        assert_eq!(found_marks(&app), 3);
    }

    fn search_in_project(app: &mut App, query: &str, replacement: &str) {
        for message in [
            project_search::Message::Query(query.to_owned()),
            project_search::Message::Replacement(replacement.to_owned()),
        ] {
            send(app, Message::ProjectSearch(message));
        }
    }

    #[test]
    fn a_result_of_the_project_search_opens_its_file() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, project_search_shortcut());
        search_in_project(&mut app, "press", "");
        let start = CHAPTER.find("press").unwrap();
        let path = PathBuf::from("chapters").join("one.typ");
        assert_eq!(
            app.project_search.found_files(),
            std::slice::from_ref(&path)
        );

        let result = project_search::Message::Open(path.clone(), start..start + 5);
        send(&mut app, Message::ProjectSearch(result));

        assert_eq!(app.file, Some(path));
        assert_eq!(app.editor.selected_text(), "press");
    }

    #[test]
    fn replace_all_changes_the_open_and_the_closed_files() {
        let folder = chaptered();
        let chapter = folder.path().join("chapters").join("one.typ");
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("One more. "));
        send(&mut app, project_search_shortcut());
        search_in_project(&mut app, "One", "Two");

        send(
            &mut app,
            Message::ProjectSearch(project_search::Message::ReplaceAll),
        );

        assert_eq!(
            app.notice.as_deref(),
            Some(
                "Presswork replaced 3 results in chapters/one.typ and main.typ. You can undo the change in each file."
            )
        );
        assert!(editor_text(&app).starts_with("Two more. "));
        assert!(editor_text(&app).contains("chapters/Two.typ"));
        assert_eq!(app.changed_files(), [PathBuf::from("main.typ")]);
        assert_eq!(
            fs::read_to_string(folder.path().join("main.typ")).unwrap(),
            CHAPTERED_MAIN
        );
        assert_eq!(
            fs::read_to_string(&chapter).unwrap(),
            CHAPTER.replace("One", "Two")
        );
        assert_eq!(app.project_search.found_files(), [] as [PathBuf; 0]);

        open_file(&mut app, "chapters/one.typ");
        send(&mut app, Message::Editor(presswork_editor::Action::Undo));
        assert_eq!(editor_text(&app), CHAPTER);
    }

    #[test]
    fn an_empty_replacement_tells_that_it_deletes_before_and_after() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, project_search_shortcut());
        search_in_project(&mut app, "One", "");
        let mut ui = simulator(app.view());
        assert!(ui.find("Replace all").is_err());

        ui.click("Delete 2 results").unwrap();
        for message in ui.into_messages().collect::<Vec<_>>() {
            send(&mut app, message);
        }

        assert_eq!(
            app.notice.as_deref(),
            Some(
                "Presswork deleted 2 results in chapters/one.typ and main.typ. You can undo the change in each file."
            )
        );
    }

    #[test]
    fn a_long_list_of_files_names_the_first_four() {
        let files: Vec<String> = ["a", "b", "c", "d", "e", "f"].map(str::to_owned).into();

        assert_eq!(app().file_list(&files), "a, b, c, d and 2 more files");
        assert_eq!(app().file_list(&files[..3]), "a, b and c");
        assert_eq!(app().file_list(&files[..1]), "a");
    }

    #[test]
    fn the_project_search_follows_the_files_of_the_project() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, project_search_shortcut());
        search_in_project(&mut app, "press", "");

        rename(&mut app, "chapters/one.typ", "chapters/first.typ");
        send(&mut app, project_search_shortcut());
        assert_eq!(
            app.project_search.found_files(),
            [PathBuf::from("chapters").join("first.typ")]
        );
        open(&mut app, &book());

        assert_eq!(app.project_search.found_files(), [] as [PathBuf; 0]);
    }

    #[test]
    fn closing_the_find_bar_removes_the_marks() {
        let mut app = finding("cat");

        send(&mut app, find(find_bar::Message::Close));

        assert!(!app.find.is_open());
        assert_eq!(found_marks(&app), 0);
    }

    #[test]
    fn escape_is_a_message_also_from_a_field() {
        let escape = keyboard::Key::Named(keyboard::key::Named::Escape);
        let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: escape.clone(),
            modified_key: escape,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        });

        let message = escape_key(event, event::Status::Captured, window::Id::unique());

        assert!(matches!(message, Some(Message::Escape)));
    }

    #[test]
    fn the_replace_shortcut_shows_the_replace_row() {
        let mut app = typed_app(CATS);

        send(&mut app, replace_shortcut());

        assert!(simulator(app.view()).find("Replace all").is_ok());
    }

    const BINDING: &str = "#let gap = 1pt\n#gap";

    fn definition_found(app: &App, definition: presswork_typst::Definition) -> Message {
        Message::DefinitionFound {
            revision: app.editor.revision(),
            definition: Some(definition),
        }
    }

    #[test]
    fn a_definition_request_asks_the_engine() {
        let mut app = compiled_app(BINDING);

        let task = app.update(Message::Definition(Position::new(17)));

        assert!(task.units() > 0);
    }

    #[test]
    fn a_definition_in_the_main_file_selects_its_name() {
        let mut app = typed_app(BINDING);

        let found = definition_found(&app, presswork_typst::Definition::Main(5..8));
        send(&mut app, found);

        let selection = app.editor.document().selection().primary();
        assert_eq!(
            (selection.anchor, selection.head),
            (Position::new(5), Position::new(8))
        );
    }

    #[test]
    fn a_definition_in_another_file_names_the_file() {
        let mut app = typed_app(BINDING);

        let found = definition_found(
            &app,
            presswork_typst::Definition::File(PathBuf::from("part.typ"), None),
        );
        send(&mut app, found);

        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("part.typ")),
            "{:?}",
            app.notice
        );
    }

    fn package_index() -> Arc<presswork_toolchain::PackageIndex> {
        Arc::new(presswork_toolchain::PackageIndex::new(vec![
            presswork_toolchain::PackageInfo {
                name: "cetz".to_owned(),
                version: "0.3.4".to_owned(),
                description: Some("Drawing with Typst.".to_owned()),
                ..presswork_toolchain::PackageInfo::default()
            },
        ]))
    }

    fn packages(message: packages_view::Message) -> Message {
        Message::Packages(message)
    }

    #[test]
    fn the_icon_of_the_shown_pane_closes_it_and_opens_it_again() {
        let mut app = app();
        let width = |app: &App| {
            simulator(app.view())
                .find(iced::widget::Id::from(EDITOR))
                .unwrap()
                .bounds()
                .width
        };
        let narrow = width(&app);

        click_in(&mut app, iced_test::selector::id(strip::PREVIEW));
        assert!(width(&app) > 1.5 * narrow);

        click_in(&mut app, iced_test::selector::id(strip::PREVIEW));
        assert!((width(&app) - narrow).abs() < 1.0);
    }

    #[test]
    fn the_hide_button_of_the_pane_closes_it() {
        let mut app = app();
        assert!(app.shows_pane(Pane::Preview));

        click_in(
            &mut app,
            iced_test::selector::id(tool_header::hide_id(PANE)),
        );

        assert!(!app.shows_pane(Pane::Preview));
    }

    #[test]
    fn the_preview_shows_first_and_the_packages_icon_opens_the_packages() {
        let mut app = app();
        assert_eq!(app.pane, Pane::Preview);

        click_in(&mut app, iced_test::selector::id(strip::PACKAGES));

        assert_eq!(app.pane, Pane::Packages);
        let mut ui = simulator(app.view());
        assert!(
            ui.find(iced_test::selector::id(packages_view::SEARCH_INPUT))
                .is_ok()
        );
        assert!(ui.find("The list of packages is not available.").is_ok());
    }

    #[test]
    fn the_personal_dictionary_without_a_folder_gives_a_note() {
        let mut app = app();

        send(&mut app, Message::MenuItem(menu::Item::PersonalWords));

        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("personal dictionary")),
            "{:?}",
            app.notice
        );
    }

    #[test]
    fn the_menu_opens_the_packages() {
        let mut app = app();

        send(&mut app, Message::MenuItem(menu::Item::Packages));

        assert_eq!(app.pane, Pane::Packages);
    }

    #[test]
    fn insert_import_puts_the_import_line_above_the_line_of_the_cursor() {
        let mut app = app();
        app.editor = Editor::new("Hello.\nWorld.");
        send(&mut app, Message::Pane(Pane::Packages));
        send(&mut app, move_to(9));
        send(
            &mut app,
            packages(packages_view::Message::Loaded(Ok(package_index()))),
        );
        send(
            &mut app,
            packages(packages_view::Message::Select("cetz".to_owned())),
        );

        click_in(&mut app, "Insert import");

        assert_eq!(
            editor_text(&app),
            "Hello.\n#import \"@preview/cetz:0.3.4\"\nWorld."
        );
    }

    #[test]
    fn a_definition_in_a_package_opens_the_package() {
        let mut app = typed_app("#import \"@preview/cetz:0.3.4\"");

        let found = definition_found(
            &app,
            presswork_typst::Definition::Package(presswork_typst::PackageName {
                namespace: "preview".to_owned(),
                name: "cetz".to_owned(),
                version: "0.3.4".to_owned(),
            }),
        );
        send(&mut app, found);

        assert_eq!(app.pane, Pane::Packages);
        assert_eq!(app.packages_view.selected(), Some("cetz"));
    }

    #[test]
    fn a_definition_in_the_library_opens_its_documentation() {
        let mut app = typed_app(BINDING);

        let found = definition_found(
            &app,
            presswork_typst::Definition::Library("calc.pow".to_owned()),
        );
        send(&mut app, found);

        assert_eq!(app.pane, Pane::Docs);
        assert_eq!(app.docs_view.current(), Some("calc.pow"));
        assert_eq!(app.notice, None);
        assert_eq!(app.docs_view.render().units(), 0);
    }

    #[test]
    fn a_library_name_without_a_page_tells_its_name() {
        let mut app = typed_app(BINDING);

        let found = definition_found(
            &app,
            presswork_typst::Definition::Library("nothing".to_owned()),
        );
        send(&mut app, found);

        assert_eq!(app.pane, Pane::Preview);
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("nothing")),
            "{:?}",
            app.notice
        );
    }

    #[test]
    fn f1_and_the_menu_open_the_documentation() {
        let mut app = app();
        let iced::Event::Keyboard(f1) = crate::testing::key_press(keyboard::key::Named::F1) else {
            panic!("not a key");
        };

        send(&mut app, Message::Key(f1));
        assert_eq!(app.pane, Pane::Docs);
        send(&mut app, Message::Pane(Pane::Preview));
        send(&mut app, Message::MenuItem(menu::Item::Documentation));
        assert_eq!(app.pane, Pane::Docs);
        assert!(
            simulator(app.view())
                .find(iced_test::selector::id(docs_view::SEARCH_INPUT))
                .is_ok()
        );
    }

    #[test]
    fn a_definition_for_other_text_is_dropped() {
        let mut app = typed_app(BINDING);
        let head = app.cursor();
        let revision = app.editor.revision() + 1;

        send(
            &mut app,
            Message::DefinitionFound {
                revision,
                definition: Some(presswork_typst::Definition::Main(5..8)),
            },
        );

        assert_eq!(app.cursor(), head);
    }

    #[test]
    fn the_end_of_a_hover_hides_the_tooltip() {
        let mut app = compiled_app(LENGTH);
        send(&mut app, hover_at(12));
        let message = found(&app, 12, code("10pt"));
        send(&mut app, message);

        send(&mut app, Message::Hover(None));

        assert_eq!(app.help.tooltip, None);
    }

    fn project_folder(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            fs::write(folder.path().join(path), text).unwrap();
        }
        folder
    }

    fn book() -> tempfile::TempDir {
        project_folder(&[
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            ("main.typ", "= Book"),
        ])
    }

    pub(super) fn open(app: &mut App, folder: &tempfile::TempDir) {
        send(
            app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
    }

    const CHAPTERED_MAIN: &str = "= Book\n#include \"chapters/one.typ\"\n";
    const CHAPTER: &str = "= One\nThe press stopped.\n";

    pub(super) fn chaptered() -> tempfile::TempDir {
        let folder = project_folder(&[
            ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
            ("main.typ", CHAPTERED_MAIN),
        ]);
        fs::create_dir(folder.path().join("chapters")).unwrap();
        fs::write(folder.path().join("chapters").join("one.typ"), CHAPTER).unwrap();
        folder
    }

    fn open_file(app: &mut App, path: &str) {
        send(
            app,
            Message::Files(file_panel::Message::Open(PathBuf::from(path))),
        );
    }

    fn editor_text(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    #[test]
    fn a_new_project_makes_its_files_and_opens() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("Field Notes");
        fs::create_dir(&root).unwrap();
        let mut app = app();

        send(&mut app, Message::NewProjectPicked(Some(root.clone())));

        assert_eq!(editor_text(&app), "= Field Notes\n");
        assert!(root.join("presswork.toml").is_file());
    }

    #[test]
    fn a_new_project_uses_the_template_of_the_dialog() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("Field Notes");
        fs::create_dir(&root).unwrap();
        let mut app = app();
        send(&mut app, Message::MenuItem(menu::Item::NewProject));
        let book = new_project::Message::Choose(Template::Book);
        send(&mut app, Message::NewProject(book));

        send(&mut app, Message::NewProjectPicked(None));
        assert!(app.new_project.is_some());
        send(&mut app, Message::NewProjectPicked(Some(root.clone())));

        assert!(app.new_project.is_none());
        assert!(editor_text(&app).contains("chapters/one.typ"));
        assert!(root.join("chapters/two.typ").is_file());
    }

    #[test]
    fn another_project_opens_only_after_a_question_about_the_changes() {
        let folder = chaptered();
        let other = book();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("Late. "));

        open(&mut app, &other);

        assert_eq!(editor_text(&app), format!("Late. {CHAPTERED_MAIN}"));
        assert!(
            simulator(app.view())
                .find("Save the changes to main.typ?")
                .is_ok()
        );
        send(&mut app, Message::Unsaved(unsaved::Answer::Discard));
        assert_eq!(editor_text(&app), "= Book");
        assert_eq!(
            fs::read_to_string(folder.path().join("main.typ")).unwrap(),
            CHAPTERED_MAIN
        );
    }

    #[test]
    fn a_path_from_another_start_opens_after_the_question_about_the_changes() {
        let folder = chaptered();
        let other = book();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("Late. "));

        send(
            &mut app,
            Message::Instance(instance::Request::Open(other.path().to_path_buf())),
        );

        assert_eq!(editor_text(&app), format!("Late. {CHAPTERED_MAIN}"));
        send(&mut app, Message::Unsaved(unsaved::Answer::Discard));
        assert_eq!(editor_text(&app), "= Book");
    }

    #[test]
    fn a_file_from_another_start_opens_in_its_project() {
        let folder = chaptered();
        let mut app = app();
        let file = folder.path().join("chapters").join("one.typ");

        send(&mut app, Message::Instance(instance::Request::Open(file)));

        assert_eq!(
            app.file.as_deref(),
            Some(PathBuf::from("chapters").join("one.typ").as_path())
        );
        assert_eq!(editor_text(&app), CHAPTER);
    }

    #[test]
    fn a_path_from_another_start_without_a_project_gives_only_a_note() {
        let folder = chaptered();
        let loose = tempfile::tempdir().unwrap();
        let note = loose.path().join("note.typ");
        fs::write(&note, "").unwrap();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("Late. "));

        send(&mut app, Message::Instance(instance::Request::Open(note)));
        send(&mut app, Message::Instance(instance::Request::Show));

        assert!(app.pending.is_none());
        assert_eq!(editor_text(&app), format!("Late. {CHAPTERED_MAIN}"));
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("note.typ")),
            "{:?}",
            app.notice
        );
    }

    const RECOVERY: &str = ".presswork/recovery.json";

    fn stopped_with_changes(folder: &tempfile::TempDir) {
        let mut app = app();
        open(&mut app, folder);
        assert!(app.open_file(Path::new("chapters/one.typ")));
        send(&mut app, insert("New. "));
        assert!(app.open_file(Path::new("main.typ")));
        send(&mut app, insert("Late. "));
        app.unsaved_tick(Instant::now());
    }

    #[test]
    fn the_first_edit_is_kept_before_the_next_tick() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);

        send(&mut app, insert("Late. "));

        app.recovery.settle();
        let kept = recovery::load(folder.path());
        assert_eq!(kept.len(), 1);
        assert_eq!(*kept[0].text, *format!("Late. {CHAPTERED_MAIN}"));
    }

    #[test]
    fn unsaved_text_comes_back_after_presswork_stopped() {
        let folder = chaptered();
        stopped_with_changes(&folder);
        let mut app = app();

        open(&mut app, &folder);

        assert_eq!(editor_text(&app), format!("Late. {CHAPTERED_MAIN}"));
        assert_eq!(app.changed_files().len(), 2);
        assert!(simulator(app.view()).find("Use the saved files").is_ok());
        assert!(app.open_file(Path::new("chapters/one.typ")));
        assert!(editor_text(&app).starts_with("New. "));

        app.save_all();

        assert!(app.is_saved());
        assert!(!folder.path().join(RECOVERY).exists());
    }

    #[test]
    fn the_saved_files_replace_the_unsaved_text_after_a_question() {
        let folder = chaptered();
        stopped_with_changes(&folder);
        let mut app = app();
        open(&mut app, &folder);

        send(&mut app, Message::NoticeAction);
        assert_eq!(editor_text(&app), format!("Late. {CHAPTERED_MAIN}"));
        assert!(app.pending.is_none());
        let mut ui = simulator(app.view());
        ui.click("Delete the unsaved text").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(&mut app, message);
        }

        assert_eq!(editor_text(&app), CHAPTERED_MAIN);
        assert_eq!(app.shown_notice(), None);
        assert!(app.is_saved());
        assert!(!folder.path().join(RECOVERY).exists());
    }

    fn saving_app(folder: &tempfile::TempDir) -> App {
        let mut app = app();
        app.appearance.set_autosave(true);
        open(&mut app, folder);
        app
    }

    fn after_a_pause(app: &mut App) {
        let now = Instant::now();
        app.unsaved_tick(now);
        app.unsaved_tick(now + autosave::PAUSE);
        app.recovery.settle();
    }

    fn disk_text(folder: &tempfile::TempDir, path: &str) -> String {
        fs::read_to_string(folder.path().join(path)).unwrap()
    }

    #[test]
    fn the_text_goes_to_the_disk_after_a_pause_and_undo_continues() {
        let folder = chaptered();
        let mut app = saving_app(&folder);
        send(&mut app, insert("Late. "));
        let cursor = app.cursor();

        app.unsaved_tick(Instant::now());
        assert_eq!(disk_text(&folder, "main.typ"), CHAPTERED_MAIN);
        assert!(!app.is_saved());
        assert!(simulator(app.view()).find("Not saved").is_err());
        after_a_pause(&mut app);

        assert_eq!(
            disk_text(&folder, "main.typ"),
            format!("Late. {CHAPTERED_MAIN}")
        );
        assert!(app.is_saved());
        assert_eq!(app.cursor(), cursor);
        assert!(!folder.path().join(RECOVERY).exists());

        send(&mut app, Message::Editor(presswork_editor::Action::Undo));
        assert_eq!(editor_text(&app), CHAPTERED_MAIN);
        after_a_pause(&mut app);
        assert_eq!(disk_text(&folder, "main.typ"), CHAPTERED_MAIN);
    }

    #[test]
    fn presswork_waits_for_the_save_command_without_automatic_saving() {
        let folder = chaptered();
        let mut app = saving_app(&folder);
        send(&mut app, Message::MenuItem(menu::Item::Autosave));
        assert!(!app.appearance.autosave());
        send(&mut app, insert("Late. "));

        after_a_pause(&mut app);

        assert_eq!(disk_text(&folder, "main.typ"), CHAPTERED_MAIN);
        assert!(simulator(app.view()).find("Not saved").is_ok());
        assert!(folder.path().join(RECOVERY).exists());

        send(&mut app, Message::MenuItem(menu::Item::Autosave));
        after_a_pause(&mut app);
        assert!(app.is_saved());
    }

    #[test]
    fn suggestions_stay_beside_the_file_after_an_automatic_save() {
        let folder = chaptered();
        let mut app = saving_app(&folder);
        send(&mut app, Message::ToggleSuggesting);
        send(&mut app, insert("Late. "));

        after_a_pause(&mut app);

        assert!(app.is_saved());
        assert_eq!(disk_text(&folder, "main.typ"), CHAPTERED_MAIN);
        assert!(sidecar::path(folder.path(), Path::new("main.typ")).is_file());
        send(&mut app, insert("Again. "));
        after_a_pause(&mut app);
        assert!(app.is_saved());
        assert_eq!(app.notice, None);
    }

    #[test]
    fn a_file_is_saved_before_another_file_opens() {
        let folder = chaptered();
        let mut app = saving_app(&folder);
        send(&mut app, insert("Late. "));

        open_file(&mut app, "chapters/one.typ");

        assert_eq!(
            disk_text(&folder, "main.typ"),
            format!("Late. {CHAPTERED_MAIN}")
        );
        assert!(app.is_saved());
    }

    #[test]
    fn another_project_and_quit_need_no_question_with_automatic_saving() {
        let folder = chaptered();
        let other = book();
        let mut app = saving_app(&folder);
        send(&mut app, insert("Late. "));

        open(&mut app, &other);

        assert_eq!(editor_text(&app), "= Book");
        assert_eq!(
            disk_text(&folder, "main.typ"),
            format!("Late. {CHAPTERED_MAIN}")
        );
        send(&mut app, insert("x"));
        close_main(&mut app);
        assert!(app.pending.is_none());
        assert_eq!(disk_text(&other, "main.typ"), "x= Book");
    }

    #[test]
    fn a_file_that_another_program_changed_is_not_replaced_without_a_command() {
        let folder = chaptered();
        let mut app = saving_app(&folder);
        fs::write(folder.path().join("main.typ"), "= Other").unwrap();
        send(&mut app, insert("Late. "));

        after_a_pause(&mut app);

        assert_eq!(disk_text(&folder, "main.typ"), "= Other");
        assert!(
            app.shown_notice()
                .is_some_and(|notice| notice.starts_with("Another program changed main.typ."))
        );
        assert!(simulator(app.view()).find("Not saved").is_ok());
        assert!(folder.path().join(RECOVERY).exists());

        send(&mut app, Message::DismissNotice);
        send(&mut app, insert("Now. "));
        after_a_pause(&mut app);
        assert_eq!(app.notice, None);
        close_main(&mut app);
        assert!(app.pending.is_some());
        send(&mut app, Message::Unsaved(unsaved::Answer::Cancel));

        send(&mut app, Message::Save);
        assert_eq!(
            disk_text(&folder, "main.typ"),
            format!("Late. Now. {CHAPTERED_MAIN}")
        );
        send(&mut app, insert("Then. "));
        after_a_pause(&mut app);
        assert!(app.is_saved());
    }

    #[test]
    fn a_failed_automatic_save_is_told_one_time_and_keeps_the_question() {
        let folder = chaptered();
        let mut app = saving_app(&folder);
        let obstacle = sidecar::path(folder.path(), Path::new("main.typ"));
        fs::create_dir_all(&obstacle).unwrap();
        send(&mut app, insert("Late. "));

        after_a_pause(&mut app);

        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("main.typ"))
        );
        assert!(!app.is_saved());
        assert!(simulator(app.view()).find("Not saved").is_ok());
        assert!(folder.path().join(RECOVERY).exists());

        send(&mut app, Message::DismissNotice);
        send(&mut app, insert("Now. "));
        after_a_pause(&mut app);
        assert_eq!(app.notice, None);

        close_main(&mut app);
        assert!(simulator(app.view()).find(UNSAVED_QUESTION).is_ok());
        send(&mut app, Message::Unsaved(unsaved::Answer::Cancel));
        fs::remove_dir(&obstacle).unwrap();
        send(&mut app, insert("Then. "));
        after_a_pause(&mut app);
        assert!(app.is_saved());
        assert!(!folder.path().join(RECOVERY).exists());
    }

    #[test]
    fn the_notice_about_a_failed_save_goes_away_after_a_good_save() {
        let folder = chaptered();
        let mut app = saving_app(&folder);
        let obstacle = sidecar::path(folder.path(), Path::new("main.typ"));
        fs::create_dir_all(&obstacle).unwrap();
        send(&mut app, insert("Late. "));
        send(&mut app, Message::Save);
        assert!(app.notice.is_some());

        fs::remove_dir(&obstacle).unwrap();
        send(&mut app, Message::Save);

        assert!(app.is_saved());
        assert_eq!(app.notice, None);
    }

    #[test]
    fn recovered_text_does_not_replace_the_saved_files_before_a_person_selects() {
        let folder = chaptered();
        stopped_with_changes(&folder);
        let mut app = saving_app(&folder);

        after_a_pause(&mut app);
        assert_eq!(disk_text(&folder, "main.typ"), CHAPTERED_MAIN);

        send(&mut app, Message::NoticeAction);
        after_a_pause(&mut app);
        assert_eq!(disk_text(&folder, "main.typ"), CHAPTERED_MAIN);
        assert_eq!(
            app.shown_notice(),
            Some(
                "This deletes the unsaved text of chapters/one.typ, main.typ. You cannot undo it."
            )
        );

        send(&mut app, Message::DismissNotice);
        after_a_pause(&mut app);
        assert_eq!(
            disk_text(&folder, "main.typ"),
            format!("Late. {CHAPTERED_MAIN}")
        );
        assert!(app.is_saved());
    }

    #[test]
    fn a_renamed_path_is_not_a_change_of_another_program() {
        let folder = chaptered();
        let mut app = saving_app(&folder);

        rename(&mut app, "chapters/one.typ", "chapters/first.typ");
        send(&mut app, insert("Now. "));
        after_a_pause(&mut app);

        assert_eq!(
            disk_text(&folder, "main.typ"),
            "Now. = Book\n#include \"chapters/first.typ\"\n"
        );
    }

    #[test]
    fn a_deleted_file_does_not_come_back_with_automatic_saving() {
        let folder = chaptered();
        let mut app = saving_app(&folder);
        open_file(&mut app, "chapters/one.typ");
        send(&mut app, insert("Now. "));

        files_message(
            &mut app,
            file_panel::Message::Delete(PathBuf::from("chapters/one.typ")),
        );
        files_message(&mut app, file_panel::Message::ConfirmDelete);
        after_a_pause(&mut app);

        assert!(!folder.path().join("chapters").join("one.typ").exists());
        assert_eq!(app.notice, None);
    }

    #[test]
    fn save_before_another_project_saves_the_changes_and_opens_it() {
        let folder = chaptered();
        let other = book();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("Late. "));
        open(&mut app, &other);

        send(&mut app, Message::Unsaved(unsaved::Answer::Save));

        assert_eq!(
            fs::read_to_string(folder.path().join("main.typ")).unwrap(),
            format!("Late. {CHAPTERED_MAIN}")
        );
        assert_eq!(editor_text(&app), "= Book");
    }

    #[test]
    fn cancel_keeps_the_project_and_its_changes() {
        let folder = chaptered();
        let other = book();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("Late. "));
        open(&mut app, &other);

        send(&mut app, Message::Unsaved(unsaved::Answer::Cancel));

        assert_eq!(editor_text(&app), format!("Late. {CHAPTERED_MAIN}"));
        assert!(simulator(app.view()).find("main.typ").is_ok());
        assert!(
            simulator(app.view())
                .find("Save the changes to main.typ?")
                .is_err()
        );
    }

    #[test]
    fn a_server_document_opens_only_after_a_question_about_the_changes() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("Late. "));

        let _receiver = open_server_document(&mut app);

        assert_eq!(editor_text(&app), format!("Late. {CHAPTERED_MAIN}"));
        send(&mut app, Message::Unsaved(unsaved::Answer::Discard));
        assert_eq!(editor_text(&app), "");
    }

    #[test]
    fn the_files_panel_lists_the_files_of_the_project() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);

        let mut ui = simulator(app.view());

        assert!(ui.find("chapters").is_ok());
        assert!(ui.find("one.typ").is_ok());
    }

    #[test]
    fn the_page_design_and_the_table_builder_need_a_typst_file() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "presswork.toml");

        for item in [menu::Item::Design, menu::Item::Table, menu::Item::Math] {
            send(&mut app, Message::MenuItem(item));

            assert!(app.dialogs.design.is_none() && app.dialogs.table.is_none());
            assert!(app.notice.is_some());
        }
        open_file(&mut app, "chapters/one.typ");
        send(&mut app, Message::MenuItem(menu::Item::Design));
        assert!(app.dialogs.design.is_some());
    }

    #[test]
    fn a_file_of_the_project_opens_in_the_editor() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);

        open_file(&mut app, "chapters/one.typ");

        assert_eq!(editor_text(&app), CHAPTER);
        assert!(simulator(app.view()).find("chapters/one.typ").is_ok());
    }

    #[test]
    fn the_changes_of_each_file_stay_when_you_open_another_file() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("Late. "));
        open_file(&mut app, "chapters/one.typ");
        send(&mut app, insert("Now. "));

        open_file(&mut app, "main.typ");
        assert_eq!(editor_text(&app), format!("Late. {CHAPTERED_MAIN}"));
        open_file(&mut app, "chapters/one.typ");
        assert_eq!(editor_text(&app), format!("Now. {CHAPTER}"));
        assert!(!app.is_saved());
    }

    #[test]
    fn save_writes_the_file_in_the_editor() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "chapters/one.typ");
        send(&mut app, insert("Now. "));

        send(&mut app, Message::Save);

        let read = |path: &str| fs::read_to_string(folder.path().join(path)).unwrap();
        assert_eq!(read("chapters/one.typ"), format!("Now. {CHAPTER}"));
        assert_eq!(read("main.typ"), CHAPTERED_MAIN);
        assert!(app.is_saved());
    }

    #[test]
    fn the_question_before_quit_names_each_changed_file_and_saves_all() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("Late. "));
        open_file(&mut app, "chapters/one.typ");
        send(&mut app, insert("Now. "));

        send(&mut app, Message::MenuItem(menu::Item::Quit));
        assert!(
            simulator(app.view())
                .find("Save the changes to chapters/one.typ, main.typ?")
                .is_ok()
        );
        send(&mut app, Message::Unsaved(unsaved::Answer::Save));

        let read = |path: &str| fs::read_to_string(folder.path().join(path)).unwrap();
        assert_eq!(read("main.typ"), format!("Late. {CHAPTERED_MAIN}"));
        assert_eq!(read("chapters/one.typ"), format!("Now. {CHAPTER}"));
        assert!(app.is_saved());
    }

    #[test]
    fn the_preview_uses_the_unsaved_text_of_each_open_file() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "chapters/one.typ");
        send(&mut app, insert("= Prologue\n"));

        app.compile_now();

        let titles: Vec<String> = app
            .compiled
            .as_ref()
            .unwrap()
            .analysis
            .as_ref()
            .unwrap()
            .outline()
            .into_iter()
            .map(|heading| heading.title)
            .collect();
        assert_eq!(titles, ["Book", "Prologue", "One"]);
    }

    #[test]
    fn errors_in_the_open_file_are_marked() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "chapters/one.typ");
        send(&mut app, insert("#nothing\n"));

        app.compile_now();

        assert!(
            app.marks()
                .iter()
                .any(|mark| mark.kind == MarkKind::Error && mark.range.start == Position::new(1)),
            "{:?}",
            app.marks()
        );
    }

    const COVER: [u8; 5] = [0x89, b'P', 0xff, 0xfe, 0x00];

    fn has_rename_button(app: &App) -> bool {
        simulator(app.view())
            .find(iced_test::selector::id(file_panel::RENAME))
            .is_ok()
    }

    #[test]
    fn a_file_that_is_not_text_is_selected_and_does_not_open() {
        let folder = chaptered();
        fs::write(folder.path().join("cover.png"), COVER).unwrap();
        let mut app = app();
        open(&mut app, &folder);
        assert!(!has_rename_button(&app));

        open_file(&mut app, "cover.png");

        assert_eq!(editor_text(&app), CHAPTERED_MAIN);
        assert_eq!(app.notice, None);
        assert_eq!(app.file_panel.selected(), Some(Path::new("cover.png")));
        assert!(has_rename_button(&app));
        open_file(&mut app, "chapters/one.typ");
        assert_eq!(app.file_panel.selected(), None);
    }

    #[test]
    fn an_image_can_be_renamed_and_the_paths_to_it_change() {
        let folder = chaptered();
        fs::write(folder.path().join("cover.png"), COVER).unwrap();
        let chapter = folder.path().join("chapters").join("one.typ");
        fs::write(&chapter, "= One\n#image(\"../cover.png\")\n").unwrap();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "cover.png");

        rename(&mut app, "cover.png", "images/cover.png");

        assert!(!folder.path().join("cover.png").exists());
        assert!(folder.path().join("images").join("cover.png").is_file());
        assert_eq!(
            fs::read_to_string(&chapter).unwrap(),
            "= One\n#image(\"../images/cover.png\")\n"
        );
        assert_eq!(
            app.file_panel.selected(),
            Some(Path::new("images/cover.png"))
        );
    }

    #[test]
    fn a_file_that_cannot_go_to_the_trash_stays_and_a_note_tells_why() {
        let folder = chaptered();
        let mut app = app();
        app.discard = |_| Err(std::io::Error::other("no trash"));
        open(&mut app, &folder);
        let path = PathBuf::from("chapters/one.typ");

        files_message(&mut app, file_panel::Message::Delete(path.clone()));
        files_message(&mut app, file_panel::Message::ConfirmDelete);

        assert!(folder.path().join(&path).is_file());
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("to the trash")),
            "{:?}",
            app.notice
        );
    }

    #[test]
    fn an_image_can_be_deleted() {
        let folder = chaptered();
        fs::write(folder.path().join("cover.png"), COVER).unwrap();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "cover.png");

        files_message(
            &mut app,
            file_panel::Message::Delete(PathBuf::from("cover.png")),
        );
        files_message(&mut app, file_panel::Message::ConfirmDelete);

        assert!(!folder.path().join("cover.png").exists());
        assert_eq!(app.file_panel.selected(), None);
        assert_eq!(editor_text(&app), CHAPTERED_MAIN);
    }

    fn with_scratchpad(app: &mut App, folder: &tempfile::TempDir, text: &str) -> PathBuf {
        let file = folder.path().join("scratchpad.typ");
        fs::write(&file, text).unwrap();
        app.scratchpad = Scratchpad::new(Some(file.clone()));
        file
    }

    #[test]
    fn the_scratchpad_opens_from_home_and_leaves_the_project() {
        let data = tempfile::tempdir().unwrap();
        let folder = chaptered();
        let mut app = app();
        with_scratchpad(&mut app, &data, "= Idea");
        open(&mut app, &folder);
        send(&mut app, Message::SelectWorkspace(Workspace::Home));

        send(&mut app, Message::OpenScratchpad);

        assert!(app.project.is_none());
        assert_eq!(editor_text(&app), "= Idea");
        assert_eq!(app.workspace, Workspace::Write);
    }

    #[test]
    fn the_scratchpad_shows_nothing_of_the_project_before_it() {
        let data = tempfile::tempdir().unwrap();
        let folder = chaptered();
        let mut app = app();
        with_scratchpad(&mut app, &data, "= Idea");
        open(&mut app, &folder);
        app.beside.source = Some(pdf_view::PdfView::local("scan.pdf".to_owned()));
        app.beside.tests.set_ready(true);
        assert!(app.open_file(Path::new("chapters/one.typ")));
        assert!(!app.others.is_empty());

        send(&mut app, Message::OpenScratchpad);

        assert!(app.beside.source.is_none());
        assert!(!app.beside.tests.is_ready());
        assert!(app.others.is_empty());
    }

    #[test]
    fn the_scratchpad_keeps_its_changes_but_a_project_does_not_change_it() {
        let data = tempfile::tempdir().unwrap();
        let folder = chaptered();
        let mut app = app();
        let file = with_scratchpad(&mut app, &data, "= Idea");
        send(&mut app, Message::OpenScratchpad);

        send(&mut app, insert("Now. "));
        app.scratchpad.settle();
        assert_eq!(fs::read_to_string(&file).unwrap(), "Now. = Idea");
        open(&mut app, &folder);
        send(&mut app, insert("Later. "));
        app.scratchpad.settle();

        assert_eq!(fs::read_to_string(&file).unwrap(), "Now. = Idea");
    }

    #[test]
    fn an_opened_project_goes_to_the_top_of_the_recent_projects() {
        let first = chaptered();
        let second = book();
        let mut app = app();

        open(&mut app, &first);
        open(&mut app, &second);

        let names: Vec<&str> = app
            .recent
            .projects()
            .iter()
            .map(|project| project.name.as_str())
            .collect();
        assert_eq!(names, ["The Book", "Field Notes"]);
        assert_eq!(app.recent.projects()[1].folder, first.path());
    }

    #[test]
    fn the_folder_dialog_starts_beside_the_open_project() {
        let folder = book();
        let mut app = app();

        open(&mut app, &folder);

        assert_eq!(app.projects_folder().as_deref(), folder.path().parent());
    }

    #[test]
    fn without_an_open_project_the_folder_dialog_starts_beside_the_newest_one() {
        let mut app = app();
        app.recent.add("Old", &PathBuf::from("letters").join("old"));
        app.recent.add("New", &PathBuf::from("books").join("new"));

        assert_eq!(app.projects_folder(), Some(PathBuf::from("books")));
    }

    #[test]
    fn without_a_project_the_folder_dialog_has_no_folder_of_projects() {
        assert_eq!(app().projects_folder(), None);
    }

    #[test]
    fn a_recent_project_opens_from_the_home() {
        let first = chaptered();
        let second = book();
        let mut app = app();
        open(&mut app, &first);
        open(&mut app, &second);
        send(&mut app, Message::SelectWorkspace(Workspace::Home));

        send(&mut app, Message::OpenRecent(first.path().to_path_buf()));

        assert_eq!(
            app.project
                .as_ref()
                .map(|project| project.manifest().name.as_str()),
            Some("Field Notes")
        );
        assert_eq!(app.workspace, Workspace::Write);
    }

    #[test]
    fn a_recent_project_without_its_folder_gives_a_note_and_can_leave_the_list() {
        let mut app = app();
        let missing = PathBuf::from("books").join("gone");
        app.recent.add("Gone", &missing);

        send(&mut app, Message::OpenRecent(missing.clone()));

        assert!(app.project.is_none());
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("gone")),
            "{:?}",
            app.notice
        );
        send(&mut app, Message::Home(home_view::Action::Forget(missing)));
        assert_eq!(app.recent.projects().len(), 0);
        assert_eq!(app.notice, None);
    }

    #[test]
    fn a_folder_from_the_command_line_opens_as_the_project() {
        let folder = book();
        let mut app = app();
        app.workspace = Workspace::Home;

        drop(app.open_at_start(Start::Folder(folder.path().to_path_buf())));

        assert_eq!(
            app.project
                .as_ref()
                .map(|project| project.manifest().name.as_str()),
            Some("The Book")
        );
        assert_eq!(app.workspace, Workspace::Write);
    }

    #[test]
    fn a_file_from_the_command_line_opens_in_its_project() {
        let folder = chaptered();
        let mut app = app();

        drop(app.open_at_start(Start::File {
            root: folder.path().to_path_buf(),
            file: PathBuf::from("chapters").join("one.typ"),
        }));

        assert_eq!(
            app.project
                .as_ref()
                .map(|project| project.manifest().name.as_str()),
            Some("Field Notes")
        );
        assert_eq!(
            app.file.as_deref(),
            Some(PathBuf::from("chapters").join("one.typ").as_path())
        );
        assert_eq!(editor_text(&app), CHAPTER);
    }

    #[test]
    fn a_start_path_without_a_project_or_a_file_gives_a_note() {
        let mut app = app();

        let idea = PathBuf::from("notes").join("idea.typ");
        drop(app.open_at_start(Start::NoProject(idea.clone())));
        assert!(app.project.is_none());
        assert_eq!(
            app.notice,
            Some(format!(
                "The file {} is not in a Presswork project. Open the folder of its project.",
                idea.display()
            ))
        );

        drop(app.open_at_start(Start::Missing(PathBuf::from("notes").join("gone"))));
        assert!(app.project.is_none());
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.starts_with("Presswork cannot find ")
                    && notice.contains("gone")),
            "{:?}",
            app.notice
        );
    }

    const INVITE_LINK: &str =
        "presswork://join?server=https%3A%2F%2Fpress.example.com&token=pwi_abc123";

    #[test]
    fn an_invite_link_at_the_start_opens_the_invite_form() {
        let mut app = app();

        drop(app.open_link(INVITE_LINK));

        assert!(app.server_dialog.is_open());
        let mut ui = simulator(app.view());
        assert!(ui.find("Join with an invite").is_ok());
        assert!(ui.find("https://press.example.com").is_ok());
        assert!(ui.find("pwi_abc123").is_ok());
    }

    #[test]
    fn an_invite_link_from_another_start_opens_the_invite_form() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);

        send(
            &mut app,
            Message::Instance(instance::Request::Link(INVITE_LINK.to_owned())),
        );

        assert!(app.server_dialog.is_open());
        assert!(simulator(app.view()).find("Join with an invite").is_ok());
        assert_eq!(editor_text(&app), CHAPTERED_MAIN);
    }

    #[test]
    fn a_link_that_is_not_correct_gives_only_a_note() {
        let mut app = app();

        drop(app.open_link("presswork://join?server=file%3A%2F%2F%2Fetc&token=pwi_abc"));

        assert!(!app.server_dialog.is_open());
        assert_eq!(
            app.notice.as_deref(),
            Some(
                "The link is not a correct Presswork link. Ask your administrator for a new link."
            )
        );
    }

    #[test]
    fn the_side_panels_keep_their_width_when_both_show() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        assert!(app.file_panel.is_open() && app.outline.is_open());

        let editor = simulator(app.view())
            .find(iced::widget::Id::from(EDITOR))
            .unwrap()
            .bounds();

        let expected = size::STRIP + size::PANEL + size::ISLAND_GAP;
        assert!((editor.x - expected).abs() < 1.5, "{editor:?}");
    }

    #[test]
    fn another_project_has_no_selected_file() {
        let folder = chaptered();
        fs::write(folder.path().join("cover.png"), COVER).unwrap();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "cover.png");

        open(&mut app, &book());

        assert_eq!(app.file_panel.selected(), None);
    }

    fn files_message(app: &mut App, message: file_panel::Message) {
        send(app, Message::Files(message));
    }

    fn name_file(app: &mut App, name: &str) {
        files_message(app, file_panel::Message::Name(name.to_owned()));
        files_message(app, file_panel::Message::Submit);
    }

    fn field_text(app: &App) -> Option<String> {
        app.file_panel.editing().map(|(_, name)| name.to_owned())
    }

    fn error_count(app: &App) -> usize {
        app.compiled.as_ref().map_or(0, |output| {
            output
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .count()
        })
    }

    #[test]
    fn a_new_file_is_made_in_the_folder_of_the_open_file_and_opens() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "chapters/one.typ");

        files_message(&mut app, file_panel::Message::New);
        assert_eq!(field_text(&app).as_deref(), Some("chapters/"));
        name_file(&mut app, "chapters/two.typ");

        let made = folder.path().join("chapters").join("two.typ");
        assert_eq!(fs::read_to_string(made).unwrap(), "");
        assert_eq!(editor_text(&app), "");
        assert_eq!(field_text(&app), None);
        let mut ui = simulator(app.view());
        assert!(ui.find("chapters/two.typ").is_ok());
        assert!(ui.find("two.typ").is_ok());
    }

    #[test]
    fn a_new_file_does_not_replace_a_file() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);

        files_message(&mut app, file_panel::Message::New);
        name_file(&mut app, "chapters/one.typ");

        assert_eq!(
            fs::read_to_string(folder.path().join("chapters").join("one.typ")).unwrap(),
            CHAPTER
        );
        assert_eq!(editor_text(&app), CHAPTERED_MAIN);
        assert!(
            simulator(app.view())
                .find("A file with the name chapters/one.typ is already in the project.")
                .is_ok()
        );
    }

    #[test]
    fn a_renamed_file_keeps_its_changes() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "chapters/one.typ");
        send(&mut app, insert("Now. "));

        files_message(
            &mut app,
            file_panel::Message::Rename(PathBuf::from("chapters/one.typ")),
        );
        assert_eq!(field_text(&app).as_deref(), Some("chapters/one.typ"));
        name_file(&mut app, "chapters/first.typ");

        let chapters = folder.path().join("chapters");
        assert!(!chapters.join("one.typ").exists());
        assert_eq!(
            fs::read_to_string(chapters.join("first.typ")).unwrap(),
            CHAPTER
        );
        assert_eq!(editor_text(&app), format!("Now. {CHAPTER}"));
        assert!(simulator(app.view()).find("chapters/first.typ").is_ok());
        send(&mut app, Message::Save);
        assert_eq!(
            fs::read_to_string(chapters.join("first.typ")).unwrap(),
            format!("Now. {CHAPTER}")
        );
    }

    fn rename(app: &mut App, old: &str, new: &str) {
        files_message(app, file_panel::Message::Rename(PathBuf::from(old)));
        name_file(app, new);
    }

    #[test]
    fn the_main_file_finds_a_renamed_file() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "chapters/one.typ");
        app.compile_now();
        assert_eq!(error_count(&app), 0);

        rename(&mut app, "chapters/one.typ", "chapters/first.typ");
        app.compile_now();

        assert_eq!(error_count(&app), 0);
        assert_eq!(
            fs::read_to_string(folder.path().join("main.typ")).unwrap(),
            "= Book\n#include \"chapters/first.typ\"\n"
        );
        assert_eq!(app.changed_files(), Vec::<PathBuf>::new());
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("1 file")),
            "{:?}",
            app.notice
        );
    }

    #[test]
    fn a_changed_open_file_gets_the_new_path_and_stays_unsaved() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("Now. "));

        rename(&mut app, "chapters/one.typ", "chapters/first.typ");

        assert_eq!(
            editor_text(&app),
            "Now. = Book\n#include \"chapters/first.typ\"\n"
        );
        assert_eq!(
            fs::read_to_string(folder.path().join("main.typ")).unwrap(),
            CHAPTERED_MAIN
        );
        assert_eq!(app.changed_files(), [PathBuf::from("main.typ")]);
    }

    #[test]
    fn a_closed_file_gets_the_new_path_on_the_disk_and_keeps_its_suggestions() {
        let folder = chaptered();
        let notes = "= Notes\n#include \"chapters/one.typ\"\n";
        fs::write(folder.path().join("notes.typ"), notes).unwrap();
        let inserted = presswork_text::Suggestion {
            kind: presswork_text::SuggestionKind::Insertion,
            range: Position::new(notes.len())..Position::new(notes.len() + 5),
            author: "Ann".to_owned(),
            time: 1_763_700_000,
        };
        crate::sidecar::save(
            folder.path(),
            Path::new("notes.typ"),
            &format!("{notes}More."),
            &[inserted],
        )
        .unwrap();
        let mut app = app();
        open(&mut app, &folder);

        rename(&mut app, "chapters/one.typ", "chapters/first.typ");

        let changed = "= Notes\n#include \"chapters/first.typ\"\n";
        assert_eq!(
            fs::read_to_string(folder.path().join("notes.typ")).unwrap(),
            changed
        );
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("2 files")),
            "{:?}",
            app.notice
        );
        open_file(&mut app, "notes.typ");
        assert_eq!(editor_text(&app), format!("{changed}More."));
        assert_eq!(app.editor.document().suggestions().len(), 1);
    }

    #[test]
    fn a_moved_file_keeps_the_targets_of_its_own_paths() {
        let folder = chaptered();
        let chapters = folder.path().join("chapters");
        fs::write(chapters.join("one.typ"), "= One\n#include \"one-a.typ\"\n").unwrap();
        fs::write(chapters.join("one-a.typ"), "More.").unwrap();
        let mut app = app();
        open(&mut app, &folder);

        rename(&mut app, "chapters/one.typ", "parts/one.typ");
        app.compile_now();

        assert_eq!(
            fs::read_to_string(folder.path().join("parts").join("one.typ")).unwrap(),
            "= One\n#include \"../chapters/one-a.typ\"\n"
        );
        assert_eq!(editor_text(&app), "= Book\n#include \"parts/one.typ\"\n");
        assert_eq!(error_count(&app), 0);
    }

    #[test]
    fn the_main_file_and_the_manifest_cannot_be_renamed_or_deleted() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);

        for file in ["main.typ", "presswork.toml"] {
            files_message(&mut app, file_panel::Message::Rename(PathBuf::from(file)));
            assert_eq!(field_text(&app), None, "{file}");
            files_message(&mut app, file_panel::Message::Delete(PathBuf::from(file)));
            files_message(&mut app, file_panel::Message::ConfirmDelete);
            assert!(folder.path().join(file).is_file(), "{file}");
        }
    }

    #[test]
    fn a_file_is_deleted_only_after_a_question() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "chapters/one.typ");
        send(&mut app, insert("Now. "));
        let path = PathBuf::from("chapters/one.typ");

        files_message(&mut app, file_panel::Message::Delete(path.clone()));
        assert!(
            simulator(app.view())
                .find("Delete chapters/one.typ?")
                .is_ok()
        );
        assert!(folder.path().join(&path).is_file());
        files_message(&mut app, file_panel::Message::ConfirmDelete);

        assert!(!folder.path().join(&path).exists());
        assert_eq!(editor_text(&app), CHAPTERED_MAIN);
        assert!(app.is_saved());
        assert!(!app.project.as_ref().unwrap().files().contains(&path));
    }

    #[test]
    fn cancel_keeps_the_file_that_was_to_be_deleted() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "chapters/one.typ");
        let path = PathBuf::from("chapters/one.typ");
        files_message(&mut app, file_panel::Message::Delete(path.clone()));
        assert!(
            simulator(app.view())
                .find("Delete chapters/one.typ?")
                .is_ok()
        );

        files_message(&mut app, file_panel::Message::Cancel);

        assert!(folder.path().join(&path).is_file());
        assert!(
            simulator(app.view())
                .find("Delete chapters/one.typ?")
                .is_err()
        );
    }

    fn chapter_app(chapter: &str) -> (App, tempfile::TempDir) {
        let folder = chaptered();
        fs::write(folder.path().join("chapters").join("one.typ"), chapter).unwrap();
        let mut app = app();
        open(&mut app, &folder);
        open_file(&mut app, "chapters/one.typ");
        app.compile_now();
        (app, folder)
    }

    fn proofread_chapter() -> (App, tempfile::TempDir) {
        let (mut app, folder) = chapter_app(STYLE_BOOK);
        send(&mut app, english_dictionary());
        app.proofread_now();
        (app, folder)
    }

    #[test]
    fn misspelled_words_of_another_file_have_marks() {
        let (mut app, _folder) = proofread_chapter();

        assert_eq!(spelling_marks(&app), [Position::new(19)..Position::new(22)]);
        send(&mut app, insert("x"));
        assert_eq!(spelling_marks(&app), []);
    }

    #[test]
    fn resting_on_a_misspelled_word_of_another_file_shows_its_problem() {
        let (mut app, _folder) = proofread_chapter();

        let task = app.update(hover_at(20));

        assert_eq!(task.units(), 0);
        assert!(
            app.help
                .tooltip
                .as_ref()
                .is_some_and(|tooltip| tooltip.text.contains("“mta”")),
            "{:?}",
            app.help.tooltip
        );
    }

    #[test]
    fn the_corrections_of_a_misspelled_word_of_another_file_offer_the_word_list() {
        let (mut app, _folder) = proofread_chapter();
        send(&mut app, move_to(20));

        app.correct_now();

        assert_eq!(
            labels(&app).last().map(String::as_str),
            Some("Add “mta” to the word list")
        );
    }

    #[test]
    fn the_editor_help_asks_the_engine_also_in_another_file() {
        let (mut app, _folder) = chapter_app("#let gap = 10pt\n#gap");

        assert!(app.update(hover_at(13)).units() > 0);
        assert!(app.update(Message::Definition(Position::new(18))).units() > 0);
        send(&mut app, move_to(20));
        assert!(
            app.update(Message::Complete(CompletionEvent::Request))
                .units()
                > 0
        );
    }

    #[test]
    fn a_definition_in_the_main_file_opens_the_main_file() {
        let (mut app, _folder) = chapter_app(CHAPTER);

        let found = definition_found(&app, presswork_typst::Definition::Main(2..6));
        send(&mut app, found);

        assert_eq!(editor_text(&app), CHAPTERED_MAIN);
        let selection = app.editor.document().selection().primary();
        assert_eq!(
            (selection.anchor, selection.head),
            (Position::new(2), Position::new(6))
        );
    }

    #[test]
    fn the_preview_marks_the_place_of_the_cursor_in_another_file() {
        let (mut app, _folder) = chapter_app(CHAPTER);
        assert_eq!(app.preview.marked(), None);

        send(&mut app, move_to(CHAPTER.find("press").unwrap() + 1));

        assert!(app.preview.marked().is_some());
    }

    #[test]
    fn a_file_from_the_list_shows_its_pages_in_the_preview() {
        for (chapter, page) in [
            ("= One\nThe press stopped.\n", 1),
            ("The press stopped.\n", 1),
            ("#let gap = 10pt\n= One\nThe press stopped.\n", 1),
        ] {
            let folder = chaptered();
            let main = "= Book\n#pagebreak()\n#include \"chapters/one.typ\"\n";
            fs::write(folder.path().join("main.typ"), main).unwrap();
            fs::write(folder.path().join("chapters/one.typ"), chapter).unwrap();
            let mut app = app();
            open(&mut app, &folder);
            app.compile_now();

            open_file(&mut app, "chapters/one.typ");

            let marked = app.preview.marked().map(|point| point.page);
            assert_eq!(marked, Some(page), "{chapter}");
        }
    }

    #[test]
    fn a_click_on_the_open_file_does_not_move_the_preview() {
        let (mut app, _folder) = chapter_app(CHAPTER);
        assert_eq!(app.preview.marked(), None);

        open_file(&mut app, "chapters/one.typ");

        assert_eq!(app.preview.marked(), None);
    }

    #[test]
    fn a_heading_of_the_main_file_opens_the_main_file() {
        let folder = chaptered();
        let mut app = app();
        open(&mut app, &folder);
        app.compile_now();
        open_file(&mut app, "chapters/one.typ");

        send(
            &mut app,
            Message::Outline(outline_panel::Message::Select(0)),
        );

        assert_eq!(editor_text(&app), CHAPTERED_MAIN);
        assert_eq!(app.cursor(), Position::new(0));
    }

    #[test]
    fn opening_a_project_folder_shows_its_main_file() {
        let folder = book();
        let mut app = app();

        open(&mut app, &folder);

        assert_eq!(app.editor.document().buffer().to_string(), "= Book");
        let mut ui = simulator(app.view());
        assert!(ui.find("main.typ").is_ok());
    }

    #[test]
    fn a_folder_that_is_not_a_project_shows_a_notice() {
        let folder = project_folder(&[("notes.txt", "")]);
        let mut app = app();

        open(&mut app, &folder);

        let mut ui = simulator(app.view());
        let notice = format!(
            "{} is not a Presswork project. A project folder contains a presswork.toml file.",
            files::folder_text(folder.path())
        );
        assert!(ui.find(notice.as_str()).is_ok());
        assert!(ui.find("No project open").is_ok());
    }

    #[test]
    fn a_folder_without_a_project_can_get_one() {
        let folder = project_folder(&[("notes.txt", "")]);
        let mut app = app();
        open(&mut app, &folder);

        send(&mut app, Message::NoticeAction);
        send(&mut app, Message::NewProject(new_project::Message::Enter));

        assert!(app.new_project.is_none());
        assert!(folder.path().join("presswork.toml").is_file());
        assert!(app.project.is_some());
    }

    #[test]
    fn a_wrong_manifest_shows_its_line_and_opens_in_an_editor() {
        static OPENED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
        let manifest = "[project]\nname = \"Book\"\nmain = 3\n";
        let folder = project_folder(&[("presswork.toml", manifest), ("main.typ", "= Book")]);
        let mut app = app();
        app.opener.file = |file| {
            OPENED.lock().unwrap().push(file.to_path_buf());
            true
        };

        open(&mut app, &folder);
        let notice = app.shown_notice().unwrap_or_default().to_owned();
        send(&mut app, Message::NoticeAction);

        assert!(notice.contains("line 3, "), "{notice}");
        assert_eq!(
            *OPENED.lock().unwrap(),
            [folder.path().join("presswork.toml")]
        );
    }

    #[test]
    fn a_main_file_that_is_not_text_tells_so() {
        let folder = project_folder(&[("presswork.toml", "[project]\nname = \"Book\"\n")]);
        fs::write(folder.path().join("main.typ"), [0x42, 0xfc, 0x63, 0x68]).unwrap();
        let mut app = app();

        open(&mut app, &folder);

        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.starts_with("main.typ is not UTF-8 text.")),
            "{:?}",
            app.notice
        );
    }

    #[test]
    fn a_folder_with_typst_files_offers_to_become_a_project() {
        let folder = project_folder(&[("thesis.typ", "= Thesis"), ("notes.txt", "")]);
        let mut app = app();

        open(&mut app, &folder);

        let notice = "This folder has Typst files but no presswork.toml. Presswork can add the file with thesis.typ as the main file.";
        assert!(simulator(app.view()).find(notice).is_ok());
        assert!(!folder.path().join("presswork.toml").exists());
        let mut ui = simulator(app.view());
        ui.click("Make it a project").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            messages
                .iter()
                .any(|message| matches!(message, Message::NoticeAction)),
            "{messages:?}"
        );

        send(&mut app, Message::NoticeAction);

        assert_eq!(app.notice, None);
        assert!(folder.path().join("presswork.toml").exists());
        assert_eq!(app.editor.document().buffer().to_string(), "= Thesis");
        assert!(simulator(app.view()).find("Make it a project").is_err());
    }

    fn update() -> update_check::Update {
        update_check::Update {
            version: Version::new(0, 5, 0),
            page: "https://github.com/getpresswork/presswork/releases/tag/v0.5.0".to_owned(),
        }
    }

    #[test]
    fn a_new_release_shows_a_notice_that_opens_its_page() {
        static OPENED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        let mut app = app();
        app.opener.link = |url| {
            OPENED.lock().unwrap().push(url.to_owned());
            true
        };

        send(&mut app, Message::UpdateFound(Some(update())));

        assert!(
            simulator(app.view())
                .find("Presswork 0.5.0 is available.")
                .is_ok()
        );
        simulator(app.view())
            .click("Open the release page")
            .unwrap();
        send(&mut app, Message::NoticeAction);
        assert_eq!(*OPENED.lock().unwrap(), [update().page]);
        assert_eq!(app.notice, None);
    }

    #[test]
    fn an_update_does_not_replace_another_notice() {
        let mut app = app();
        app.notice = Some("The folder did not open.".to_owned());

        send(&mut app, Message::UpdateFound(Some(update())));
        send(&mut app, Message::UpdateFound(None));

        assert_eq!(app.shown_notice(), Some("The folder did not open."));
        send(&mut app, Message::DismissNotice);
        assert_eq!(app.shown_notice(), None);
    }

    #[test]
    fn after_a_crash_the_next_start_offers_a_support_bundle_one_time() {
        let folder = tempfile::tempdir().unwrap();
        let crash = crate::crash::Crash {
            message: "index out of bounds",
            location: None,
            thread: "main",
            backtrace: "",
            at: "2026-12-01T10:15:00Z".parse().unwrap(),
        };
        crate::crash::write(folder.path(), &crash).unwrap();
        let mut app = app();
        app.set_log_folder(Some(folder.path().to_path_buf()));

        app.check_crash();

        let notice = "Presswork stopped because of an error the last time. A support bundle helps to find the cause.";
        assert!(simulator(app.view()).find(notice).is_ok());
        send(&mut app, Message::NoticeAction);
        assert!(simulator(app.view()).find("Make a support bundle").is_ok());
        assert!(simulator(app.view()).find(notice).is_err());
        let mut again = self::app();
        again.set_log_folder(Some(folder.path().to_path_buf()));
        again.check_crash();
        assert_eq!(again.shown_notice(), None);
    }

    #[test]
    fn a_folder_without_typst_files_offers_no_project() {
        let folder = project_folder(&[("notes.txt", "")]);
        let mut app = app();

        open(&mut app, &folder);

        assert!(simulator(app.view()).find("Make it a project").is_err());
    }

    #[test]
    fn a_notice_goes_away_when_dismissed() {
        let folder = project_folder(&[("notes.txt", "")]);
        let mut app = app();
        open(&mut app, &folder);

        send(&mut app, Message::DismissNotice);

        assert_eq!(app.notice, None);
    }

    #[test]
    fn save_writes_the_text_to_the_main_file() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("x"));
        assert!(simulator(app.view()).find("Not saved").is_ok());

        send(&mut app, Message::Save);

        let saved = fs::read_to_string(folder.path().join("main.typ")).unwrap();
        assert_eq!(saved, "x= Book");
        assert!(simulator(app.view()).find("Not saved").is_err());
    }

    const SIDECAR: &str = ".presswork/suggestions/main.typ.json";

    fn suggested_book() -> (App, tempfile::TempDir) {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        app.editor.set_suggesting(Some("Ann".to_owned()));
        send(&mut app, insert("x"));
        (app, folder)
    }

    #[test]
    fn save_keeps_open_suggestions_out_of_the_file() {
        let (mut suggested, folder) = suggested_book();

        send(&mut suggested, Message::Save);

        assert_eq!(
            fs::read_to_string(folder.path().join("main.typ")).unwrap(),
            "= Book"
        );
        assert!(folder.path().join(SIDECAR).is_file());
    }

    #[test]
    fn opening_a_project_brings_back_its_suggestions() {
        let (mut suggested, folder) = suggested_book();
        send(&mut suggested, Message::Save);
        let mut reopened = app();

        open(&mut reopened, &folder);

        assert_eq!(reopened.editor.document().buffer().to_string(), "x= Book");
        assert_eq!(reopened.editor.document().suggestions().len(), 1);
    }

    #[test]
    fn suggestions_for_a_changed_file_move_away_with_a_notice() {
        let (mut suggested, folder) = suggested_book();
        send(&mut suggested, Message::Save);
        fs::write(folder.path().join("main.typ"), "= Other").unwrap();
        let mut reopened = app();

        open(&mut reopened, &folder);

        assert_eq!(reopened.editor.document().buffer().to_string(), "= Other");
        assert_eq!(reopened.editor.document().suggestions(), []);
        assert!(
            reopened
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("main.typ.json.old")),
            "{:?}",
            reopened.notice
        );
    }

    fn deletion(range: std::ops::Range<usize>) -> presswork_text::Suggestion {
        presswork_text::Suggestion {
            kind: presswork_text::SuggestionKind::Deletion,
            range: Position::new(range.start)..Position::new(range.end),
            author: "Ann".to_owned(),
            time: 0,
        }
    }

    #[test]
    fn the_preview_compiles_the_text_without_suggested_deletions() {
        let mut app = app();
        app.editor = Editor::with_suggestions("= Old\n= New", vec![deletion(0..6)]);

        app.compile_now();

        assert_eq!(
            app.outline.heading(0).map(|heading| heading.title.as_str()),
            Some("New")
        );
        assert!(app.outline.heading(1).is_none());
        send(
            &mut app,
            Message::Outline(outline_panel::Message::Select(0)),
        );
        assert_eq!(app.cursor().offset(), 6);
    }

    #[test]
    fn an_error_after_a_suggested_deletion_marks_its_place_in_the_editor() {
        let mut app = app();
        app.editor = Editor::with_suggestions("Gone #nothing", vec![deletion(0..5)]);

        app.compile_now();

        let errors: Vec<Mark> = app
            .marks()
            .into_iter()
            .filter(|mark| mark.kind == MarkKind::Error)
            .collect();
        assert_eq!(
            errors,
            [Mark {
                range: Position::new(6)..Position::new(13),
                kind: MarkKind::Error,
            }]
        );
    }

    #[test]
    fn an_export_uses_the_text_of_the_file() {
        let (mut suggested, _folder) = suggested_book();

        let (_, sources, _) = suggested.start_export(0).unwrap();

        assert_eq!(&*sources.main, "= Book");
    }

    fn suggestion_key() -> Message {
        let pressed = keyboard::Key::Character("e".into());
        Message::Key(keyboard::Event::KeyPressed {
            key: pressed.clone(),
            modified_key: keyboard::Key::Character("E".into()),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyE),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::COMMAND | keyboard::Modifiers::SHIFT,
            text: None,
            repeat: false,
        })
    }

    fn suggestion_kinds(app: &App) -> Vec<presswork_text::SuggestionKind> {
        app.editor
            .document()
            .suggestions()
            .iter()
            .map(|suggestion| suggestion.kind)
            .collect()
    }

    #[test]
    fn the_suggest_button_records_the_edits_as_suggestions() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);

        let mut ui = simulator(app.view());
        ui.click("Suggest")
            .expect("the status bar has the suggest button");
        for message in ui.into_messages() {
            send(&mut app, message);
        }
        send(&mut app, insert("x"));

        assert_eq!(
            suggestion_kinds(&app),
            [presswork_text::SuggestionKind::Insertion]
        );
    }

    #[test]
    fn control_shift_and_e_turns_suggestion_mode_on_and_off() {
        let mut app = app();

        send(&mut app, suggestion_key());
        assert!(app.editor.suggesting().is_some());

        send(&mut app, suggestion_key());
        assert!(app.editor.suggesting().is_none());
    }

    #[test]
    fn suggestion_mode_stays_on_for_the_next_project() {
        let folder = book();
        let mut app = app();
        send(&mut app, suggestion_key());

        open(&mut app, &folder);

        assert!(app.editor.suggesting().is_some());
    }

    #[test]
    fn a_suggestion_has_the_name_of_the_account() {
        let folder = book();
        let mut app = app();
        signed_in(&mut app);
        send(&mut app, Message::Server(server_dialog::Message::Close));
        open(&mut app, &folder);

        send(&mut app, suggestion_key());

        assert_eq!(app.editor.suggesting(), Some("Ann"));
    }

    #[test]
    fn a_sign_in_gives_the_next_suggestions_the_name_of_the_account() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, suggestion_key());

        signed_in(&mut app);

        assert_eq!(app.editor.suggesting(), Some("Ann"));
    }

    #[test]
    fn the_author_is_the_account_else_the_user_of_the_computer() {
        let user = |name: &str| (name == "USER").then(|| "ann".to_owned());
        let nobody = |_: &str| None;

        assert_eq!(author_name(Some("Ann Lee"), user), "Ann Lee");
        assert_eq!(author_name(Some(" "), user), "ann");
        assert_eq!(author_name(None, user), "ann");
        assert_eq!(author_name(None, nobody), "");
    }

    #[test]
    fn a_server_document_has_suggestion_mode() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);

        send(&mut app, suggestion_key());

        assert_eq!(app.editor.suggesting(), Some("Ann"));
        assert!(simulator(app.view()).find("Suggest").is_ok());
    }

    #[test]
    fn suggestion_mode_stays_on_for_a_server_document() {
        let mut app = app();
        send(&mut app, suggestion_key());

        let _receiver = open_server_document(&mut app);

        assert_eq!(app.editor.suggesting(), Some("Ann"));
    }

    #[test]
    fn a_suggestion_in_a_server_document_goes_to_the_server() {
        let mut app = app();
        let mut receiver = open_server_document(&mut app);
        let mut server = server_with("The press stopped.");
        subscribed(&mut app, &server);
        send(&mut app, suggestion_key());
        drained(&mut receiver);

        send(&mut app, insert("Late: "));

        for message in drained(&mut receiver) {
            if let ClientMessage::Updates { data, .. } = message {
                server.merge(&data).unwrap();
            }
        }
        let marks: Vec<_> = server
            .suggestions()
            .into_iter()
            .map(|mark| (mark.kind, mark.range, mark.author))
            .collect();
        assert_eq!(server.text(), "Late: The press stopped.");
        assert_eq!(
            marks,
            [(
                presswork_text::SuggestionKind::Insertion,
                Position::new(0)..Position::new(6),
                "Ann".to_owned()
            )]
        );
    }

    fn insertion(range: std::ops::Range<usize>) -> presswork_text::Suggestion {
        presswork_text::Suggestion {
            kind: presswork_text::SuggestionKind::Insertion,
            ..deletion(range)
        }
    }

    fn replaced_app() -> App {
        let mut app = app();
        app.editor = Editor::with_suggestions(
            "The catdog sat. A big hat.",
            vec![deletion(4..7), insertion(7..10), deletion(18..22)],
        );
        send(&mut app, move_to(5));
        app
    }

    #[test]
    fn control_and_period_in_a_suggestion_offers_to_accept_or_reject_it() {
        let mut app = replaced_app();

        send(&mut app, Message::Complete(CompletionEvent::Correct));

        assert_eq!(
            labels(&app),
            [
                "Accept the suggestion",
                "Reject the suggestion",
                "Accept all suggestions",
                "Reject all suggestions"
            ]
        );
    }

    #[test]
    fn the_choices_of_a_suggestion_are_words_and_not_code() {
        let mut app = replaced_app();

        send(&mut app, Message::Complete(CompletionEvent::Correct));

        let list = app.help.completions.as_ref().unwrap();
        assert_eq!(list.labels, Labels::Words);
    }

    #[test]
    fn accepting_a_suggested_replacement_keeps_the_new_text() {
        let mut app = replaced_app();
        send(&mut app, Message::Complete(CompletionEvent::Correct));

        send(&mut app, Message::Complete(CompletionEvent::Choose(0)));

        assert_eq!(
            app.editor.document().buffer().to_string(),
            "The dog sat. A big hat."
        );
        assert_eq!(
            suggestion_kinds(&app),
            [presswork_text::SuggestionKind::Deletion]
        );
    }

    #[test]
    fn rejecting_all_suggestions_keeps_the_old_text() {
        let mut app = replaced_app();
        send(&mut app, Message::Complete(CompletionEvent::Correct));

        send(&mut app, Message::Complete(CompletionEvent::Choose(3)));

        assert_eq!(
            app.editor.document().buffer().to_string(),
            "The cat sat. A big hat."
        );
        assert_eq!(suggestion_kinds(&app), []);
    }

    #[test]
    fn a_suggestion_under_the_mouse_shows_its_author_and_time() {
        let mut app = replaced_app();

        send(&mut app, Message::Hover(Some(Position::new(8))));

        let text = app
            .help
            .tooltip
            .as_ref()
            .map_or_default(|tooltip| tooltip.text.clone());
        assert!(text.starts_with("Insertion from Ann · "), "{text}");
    }

    #[test]
    fn the_time_of_a_suggestion_has_the_date_and_the_hour() {
        assert_eq!(
            suggestion_time(
                &Localizer::english(),
                1_763_700_000,
                &jiff::tz::TimeZone::UTC
            ),
            "November 21, 2025, 4:40\u{a0}AM"
        );
    }

    #[test]
    fn the_only_suggestion_has_no_choices_for_all_suggestions() {
        let mut app = app();
        app.editor = Editor::with_suggestions("A big hat.", vec![deletion(2..6)]);
        send(&mut app, move_to(3));

        send(&mut app, Message::Complete(CompletionEvent::Correct));

        assert_eq!(
            labels(&app),
            ["Accept the suggestion", "Reject the suggestion"]
        );
    }

    #[test]
    fn control_and_s_saves_the_file() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("x"));

        send(
            &mut app,
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Character("s".into()),
                modified_key: keyboard::Key::Character("s".into()),
                physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyS),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::COMMAND,
                text: None,
                repeat: false,
            }),
        );

        assert!(app.is_saved());
    }

    #[test]
    fn a_result_from_an_older_compiler_is_ignored() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);

        send(&mut app, compiled(Output::default()));

        assert!(app.compiled.is_none());
    }

    #[test]
    fn an_edit_starts_a_compilation() {
        let mut app = app();
        assert!(!app.compiler.is_running());

        send(&mut app, insert("x"));

        assert!(app.compiler.is_running());
    }

    #[test]
    fn edits_during_a_compilation_start_one_more() {
        let mut app = app();
        send(&mut app, insert("x"));
        send(&mut app, insert("y"));

        send(&mut app, compiled(Output::default()));
        assert!(app.compiler.is_running());

        send(&mut app, compiled(Output::default()));
        assert!(!app.compiler.is_running());
    }

    #[test]
    fn the_preview_waits_for_the_first_compilation() {
        let app = app();
        let mut ui = simulator(app.view());

        assert!(
            ui.find("The preview shows the pages after the first compilation.")
                .is_ok()
        );
    }

    #[test]
    fn the_status_bar_shows_the_time_of_the_last_compilation() {
        let mut app = app();
        send(
            &mut app,
            compiled(Output {
                duration: Duration::from_millis(85),
                ..Output::default()
            }),
        );

        let mut ui = simulator(app.view());

        assert!(ui.find("Compiled in 85 ms").is_ok());
    }

    #[test]
    fn a_very_fast_compilation_shows_one_millisecond() {
        let mut app = app();
        send(
            &mut app,
            compiled(Output {
                duration: Duration::from_micros(300),
                ..Output::default()
            }),
        );

        let mut ui = simulator(app.view());

        assert!(ui.find("Compiled in 1 ms").is_ok());
    }

    #[test]
    fn an_error_appears_above_the_preview_with_its_line() {
        let mut app = app();
        let line_two = app.editor.document().buffer().line_start(1).offset();
        let error = Diagnostic {
            severity: Severity::Error,
            source: Some(SourceRange::Main(line_two..line_two + 1)),
            line: None,
            message: "unknown variable: x".to_owned(),
            hints: Vec::new(),
        };
        send(
            &mut app,
            compiled(Output {
                diagnostics: vec![error],
                ..Output::default()
            }),
        );

        let mut ui = simulator(app.view());

        assert!(ui.find("Line 2: unknown variable: x").is_err());
        drop(ui);
        problem_lasts(&mut app);
        let mut ui = simulator(app.view());
        assert!(ui.find("Line 2: unknown variable: x").is_ok());
    }

    fn problem_lasts(app: &mut App) {
        let action = presswork_preview::Action::ProblemLasts(1);
        send(app, Message::Preview(action));
    }

    fn app_with_errors(count: usize) -> App {
        let mut app = app();
        send(
            &mut app,
            compiled(Output {
                duration: Duration::from_millis(85),
                ..Output::default()
            }),
        );
        let diagnostics = (0..count).map(error_at).collect();
        send(
            &mut app,
            compiled(Output {
                duration: Duration::from_millis(1),
                diagnostics,
                ..Output::default()
            }),
        );
        app
    }

    #[test]
    fn an_error_that_lasts_replaces_the_time_of_the_compilation() {
        let mut app = app_with_errors(2);
        let shows = |app: &App, words: &str| simulator(app.view()).find(words).is_ok();
        assert!(shows(&app, "Compiled in 85 ms"));

        problem_lasts(&mut app);

        assert!(shows(&app, "Not compiled: 2 errors"));
        assert!(!shows(&app, "Compiled in 85 ms"));
        send(&mut app, compiled(Output::default()));
        assert!(shows(&app, "Compiled in 1 ms"));
    }

    #[test]
    fn a_click_on_the_failed_compilation_goes_to_the_error() {
        let mut app = app_with_errors(1);
        problem_lasts(&mut app);
        let mut ui = simulator(app.view());

        ui.click("Not compiled: 1 error").unwrap();

        assert!(ui.into_messages().any(|message| matches!(
            message,
            Message::Preview(presswork_preview::Action::ShowProblem)
        )));
    }

    #[test]
    fn a_narrow_status_bar_shows_a_failed_compilation_before_all_other_facts() {
        let mut app = app_with_errors(1);
        problem_lasts(&mut app);
        let mut ui = simulator(app.status_bar_content(chrome::MINIMUM_SIZE.width));

        assert!(ui.find("Not compiled: 1 error").is_ok());
        assert!(ui.find("Typst 0.15.1-pw").is_err());
        assert!(ui.find("Line 1, column 1").is_ok());
    }

    #[test]
    fn an_error_in_a_chapter_names_its_file_and_line() {
        let (mut app, _folder) = chapter_app("One.\n\n#unknown\n");
        problem_lasts(&mut app);

        let mut ui = simulator(app.view());

        assert!(
            ui.find("chapters/one.typ, line 3: unknown variable: unknown")
                .is_ok()
        );
    }

    #[test]
    fn a_compilation_now_shows_the_pages_of_the_scratch_text() {
        let mut app = app();

        app.compile_now();

        assert_eq!(app.preview.page_count(), 1);
    }

    pub(super) fn app() -> App {
        App::with_toolchains(LogStore::with_capacity(10), None)
    }

    fn pinned_book(pin: &str) -> tempfile::TempDir {
        project_folder(&[
            (
                "presswork.toml",
                &format!("[project]\nname = \"The Book\"\ntypst = \"{pin}\"\n"),
            ),
            ("main.typ", "= Book"),
        ])
    }

    #[test]
    fn the_status_bar_shows_the_built_in_typst_version() {
        let app = app();
        let mut ui = simulator(app.view());

        assert!(
            ui.find(format!("Typst {}-pw", presswork_typst::version()))
                .is_ok()
        );
    }

    #[test]
    fn a_pin_without_an_installed_version_shows_a_warning() {
        let folder = pinned_book("=0.13.1");
        let mut app = app();
        open(&mut app, &folder);

        let mut ui = simulator(app.view());

        assert!(ui.find("Typst 0.13.1 is not installed").is_ok());
    }

    #[test]
    fn a_pin_that_is_not_valid_shows_a_problem() {
        let folder = pinned_book("latest");
        let mut app = app();
        open(&mut app, &folder);

        let mut ui = simulator(app.view());

        assert!(ui.find("The Typst pin is not valid").is_ok());
    }

    #[test]
    fn a_click_on_the_typst_version_opens_the_toolchain_panel() {
        let mut app = app();
        let mut ui = simulator(app.view());

        ui.click(format!("Typst {}-pw", presswork_typst::version()))
            .unwrap();
        for message in ui.into_messages() {
            send(&mut app, message);
        }

        assert!(app.toolchains.is_open());
    }

    #[test]
    fn use_for_this_project_writes_an_exact_pin() {
        let folder = pinned_book("=0.13.1");
        let mut app = app();
        open(&mut app, &folder);
        let embedded = app.toolchains.embedded().clone();

        send(
            &mut app,
            Message::Toolchains(toolchain_panel::Message::Use(
                embedded.clone(),
                PageLayout::Corrected,
            )),
        );

        let manifest = fs::read_to_string(folder.path().join("presswork.toml")).unwrap();
        assert!(manifest.contains(&format!("typst = \"={embedded}\"")));
        assert!(
            simulator(app.view())
                .find(format!("Typst {embedded}-pw"))
                .is_ok()
        );
    }

    #[test]
    fn a_project_gets_the_pages_of_the_official_typst_and_back() {
        let folder = pinned_book("0.15");
        // The official Typst puts this footnote on a page before its reference.
        let text = "#set page(width: 200pt, height: 120pt, margin: 10pt)\n\
                    #set text(size: 10pt)\n\
                    #lorem(2) Reference#footnote[Entry #lorem(30)#footnote[#lorem(10)]]. #lorem(40)";
        fs::write(folder.path().join("main.typ"), text).unwrap();
        let mut app = app();
        open(&mut app, &folder);
        let embedded = app.toolchains.embedded().clone();
        let is_together = |app: &mut App| {
            app.compile_now();
            let pages = presswork_typst::proof_pages(&app.typeset_document().unwrap()).unwrap();
            let page = |word| pages.iter().position(|page| page.text.contains(word));
            page("Entry") == page("Reference")
        };
        let use_layout = |app: &mut App, layout| {
            let message = toolchain_panel::Message::Use(embedded.clone(), layout);
            send(app, Message::Toolchains(message));
        };
        assert!(is_together(&mut app));

        use_layout(&mut app, PageLayout::Official);
        let shows = |app: &App, words: String| simulator(app.view()).find(words).is_ok();
        assert!(shows(&app, format!("Typst {embedded}, official pages")));
        assert!(!is_together(&mut app));

        use_layout(&mut app, PageLayout::Corrected);
        assert!(shows(&app, format!("Typst {embedded}-pw")));
        assert!(is_together(&mut app));
    }

    #[test]
    fn the_room_after_italics_goes_into_the_project_and_onto_the_page() {
        let mut app = app();
        let folder = project_folder(&[
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            (
                "main.typ",
                "#let width(it) = measure(it).width\n#context [Room #(width[_child_)] > width[_child_] + width[)] + 0.5pt)]",
            ),
        ]);
        open(&mut app, &folder);
        app.compile_now();
        let has_room = |app: &App| {
            let pages = presswork_typst::proof_pages(&app.typeset_document().unwrap()).unwrap();
            pages[0].text.contains("Room true")
        };
        assert!(!has_room(&app));

        let on = typeset_view::Message::RoomAfterItalics(true);
        send(&mut app, Message::Typeset(on));
        app.compile_now();

        assert!(has_room(&app));
        let manifest = fs::read_to_string(folder.path().join("presswork.toml")).unwrap();
        assert!(manifest.contains("[pages]\nroom-after-italics = true"));
    }

    #[test]
    fn the_official_pages_have_no_page_settings() {
        let mut app = app();
        let folder = pinned_book(&format!("={}", app.toolchains.embedded()));
        open(&mut app, &folder);
        assert!(app.page_settings().is_some());

        let official =
            toolchain_panel::Message::Use(app.toolchains.embedded().clone(), PageLayout::Official);
        send(&mut app, Message::Toolchains(official));

        assert!(app.page_settings().is_none());
    }

    #[test]
    fn the_pages_stay_until_the_other_layout_is_ready() {
        let mut app = app();
        let embedded = app.toolchains.embedded().clone();
        let folder = pinned_book(&format!("={embedded}"));
        open(&mut app, &folder);
        app.compile_now();

        let message = toolchain_panel::Message::Use(embedded, PageLayout::Official);
        send(&mut app, Message::Toolchains(message));

        assert!(app.typeset_document().is_some());
    }

    fn fake_install(root: &std::path::Path, version: &str) -> PathBuf {
        let folder = root.join("typst").join(version);
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join(presswork_toolchain::Platform::current().executable());
        fs::write(&program, "").unwrap();
        program
    }

    #[test]
    fn a_missing_pinned_version_gives_no_preview_and_tells_what_to_install() {
        let folder = pinned_book("=0.13.1");
        let mut app = app();

        open(&mut app, &folder);

        assert!(!app.compiler.is_running());
        let mut ui = simulator(app.view());
        assert!(
            ui.find("This project needs Typst 0.13.1, which is not installed.")
                .is_ok()
        );
        ui.click("Install").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(messages.iter().any(|message| matches!(
            message,
            Message::Toolchains(toolchain_panel::Message::InstallPinned(pin))
                if pin.to_string() == "=0.13.1"
        )));
    }

    #[test]
    fn a_narrow_window_shows_the_pane_or_the_side_panels() {
        let mut app = app();
        let main = app.main_window;
        assert!(app.outline.is_open() && app.shows_pane(Pane::Preview));

        send(
            &mut app,
            Message::WindowResized(main, Size::new(760.0, 560.0)),
        );
        assert!(app.side_panels().is_none());
        assert!(app.shows_pane(Pane::Preview));

        send(&mut app, Message::Outline(outline_panel::Message::Toggle));
        assert!(app.side_panels().is_some());
        assert!(!app.shows_pane(Pane::Preview));

        send(&mut app, Message::Pane(Pane::Preview));
        assert!(app.side_panels().is_none());
        assert!(app.shows_pane(Pane::Preview));

        send(
            &mut app,
            Message::WindowResized(main, Size::new(1280.0, 800.0)),
        );
        assert!(app.side_panels().is_some());
        assert!(app.shows_pane(Pane::Preview));
    }

    #[test]
    fn the_size_of_the_preview_window_does_not_change_the_main_window() {
        let mut app = app();
        let preview = detach(&mut app);

        send(
            &mut app,
            Message::WindowResized(preview, Size::new(500.0, 500.0)),
        );

        assert!(app.side_panels().is_some());
    }

    #[test]
    fn an_installed_pinned_version_compiles_with_its_program() {
        let toolchains = tempfile::tempdir().unwrap();
        let program = fake_install(toolchains.path(), "0.14.2");
        let folder = pinned_book("=0.14.2");
        let mut app = App::with_toolchains(
            LogStore::with_capacity(10),
            Some(toolchains.path().to_path_buf()),
        );

        open(&mut app, &folder);

        assert_eq!(
            app.compiler.backend(),
            &Backend::Program(Program::new(program, Version::new(0, 14, 2)))
        );
        assert!(app.compiler.is_running());
    }

    #[test]
    #[ignore = "compiles with the real Typst 0.14.2 in the folder that PRESSWORK_TOOLCHAINS names"]
    fn a_pinned_project_previews_with_the_real_program() {
        let toolchains = PathBuf::from(std::env::var_os("PRESSWORK_TOOLCHAINS").unwrap());
        let folder = pinned_book("=0.14.2");
        let mut app = App::with_toolchains(LogStore::with_capacity(10), Some(toolchains));
        open(&mut app, &folder);

        app.compile_now();

        assert!(matches!(app.compiler.backend(), Backend::Program(_)));
        assert_eq!(app.preview.page_count(), 1);
    }

    #[test]
    fn installing_the_pinned_version_starts_the_preview() {
        let toolchains = tempfile::tempdir().unwrap();
        let folder = pinned_book("=0.14.2");
        let mut app = App::with_toolchains(
            LogStore::with_capacity(10),
            Some(toolchains.path().to_path_buf()),
        );
        open(&mut app, &folder);
        assert_eq!(app.compiler.backend(), &Backend::Unavailable);

        fake_install(toolchains.path(), "0.14.2");
        send(
            &mut app,
            Message::Toolchains(toolchain_panel::Message::Installed(
                Version::new(0, 14, 2),
                Ok(()),
            )),
        );

        assert!(matches!(app.compiler.backend(), Backend::Program(_)));
        assert!(app.compiler.is_running());
    }

    #[test]
    fn a_program_that_fails_shows_the_problem_above_the_preview() {
        let mut app = app();
        let generation = app.compiler.generation();
        let revision = app.editor.revision();

        send(
            &mut app,
            Message::CompileFailed {
                generation,
                revision,
                error: "the program does not start: not found".to_owned(),
            },
        );
        problem_lasts(&mut app);

        let mut ui = simulator(app.view());
        assert!(
            ui.find(
                "Presswork cannot run the Typst program. The program does not start: not found."
            )
            .is_ok()
        );
    }

    const EMPTY_PREVIEW: &str = "The preview shows the pages after the first compilation.";

    fn detach(app: &mut App) -> window::Id {
        send(app, Message::Preview(presswork_preview::Action::Detach));
        app.preview_window.unwrap()
    }

    #[test]
    fn detaching_the_preview_moves_it_into_its_own_window() {
        let mut app = app();

        let preview = detach(&mut app);

        assert!(simulator(app.view()).find(EMPTY_PREVIEW).is_err());
        assert!(
            simulator(app.view_window(preview))
                .find(EMPTY_PREVIEW)
                .is_ok()
        );
    }

    #[test]
    fn closing_the_preview_window_brings_the_preview_back() {
        let mut app = app();
        let preview = detach(&mut app);

        send(&mut app, Message::WindowClosed(preview));

        assert_eq!(app.preview_window, None);
        assert!(simulator(app.view()).find(EMPTY_PREVIEW).is_ok());
    }

    const THREE_PAGES: &str = "One.\n#pagebreak()\nTwo.\n#pagebreak()\nThree.";

    fn scrolled_to(top: f32) -> Message {
        Message::Preview(presswork_preview::Action::Scrolled(
            presswork_preview::Viewport::new(top, 600.0, 640.0),
        ))
    }

    #[test]
    fn the_preview_keeps_its_place_when_the_workspace_changes() {
        let mut app = compiled_app(THREE_PAGES);
        send(&mut app, scrolled_to(1500.0));
        send(&mut app, Message::SelectWorkspace(Workspace::Typeset));

        let task = app.update(scrolled_to(0.0));

        assert!(task.units() > 0);
    }

    #[test]
    fn the_preview_keeps_its_place_when_you_hide_and_show_it() {
        let mut app = compiled_app(THREE_PAGES);
        send(&mut app, scrolled_to(1500.0));
        let _ = app.toggle_pane(Pane::Preview);
        assert!(!app.shows_pane(Pane::Preview));
        app.preview.layout_shown();
        let _ = app.toggle_pane(Pane::Preview);

        let task = app.update(scrolled_to(0.0));

        assert!(task.units() > 0);
    }

    #[test]
    fn the_preview_keeps_its_place_after_a_citation_from_the_library() {
        let folder = titled(THREE_PAGES);
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        open(&mut app, &folder);
        app.compile_now();
        send(&mut app, Message::SelectWorkspace(Workspace::Research));
        // This scroll ends the time in which the preview keeps its place after the click on the tab.
        send(&mut app, scrolled_to(1500.0));

        cite_field_notes(&mut app);
        let task = app.update(scrolled_to(0.0));

        assert_eq!(app.workspace, Workspace::Write);
        assert!(task.units() > 0);
    }

    #[test]
    fn a_scroll_to_the_top_in_the_same_workspace_stays_there() {
        let mut app = compiled_app(THREE_PAGES);
        send(&mut app, scrolled_to(1500.0));
        send(&mut app, Message::SelectWorkspace(Workspace::Write));

        let task = app.update(scrolled_to(0.0));

        assert_eq!(task.units(), 0);
    }

    #[test]
    fn the_preview_keeps_its_place_when_it_moves_into_its_own_window() {
        let mut app = compiled_app(THREE_PAGES);
        send(&mut app, scrolled_to(1500.0));
        let _ = detach(&mut app);

        let task = app.update(scrolled_to(0.0));

        assert!(task.units() > 0);
    }

    #[test]
    fn the_preview_keeps_its_place_when_its_window_closes() {
        let mut app = compiled_app(THREE_PAGES);
        let preview = detach(&mut app);
        send(&mut app, scrolled_to(1500.0));
        send(&mut app, Message::WindowClosed(preview));

        let task = app.update(scrolled_to(0.0));

        assert!(task.units() > 0);
    }

    #[test]
    fn a_second_detach_keeps_one_preview_window() {
        let mut app = app();
        let preview = detach(&mut app);

        assert_eq!(detach(&mut app), preview);
    }

    #[test]
    fn the_preview_window_has_the_name_of_the_project_in_its_title() {
        let folder = book();
        let mut app = app();
        let preview = detach(&mut app);
        assert_eq!(app.window_title(preview), "Preview");

        open(&mut app, &folder);

        assert_eq!(app.window_title(preview), "Preview · The Book");
        assert_eq!(
            app.window_title(app.main_window),
            "main.typ · The Book – Presswork"
        );
    }

    #[test]
    fn the_preview_window_has_its_own_top_bar() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        let preview = detach(&mut app);

        let mut ui = simulator(app.view_window(preview));

        assert!(ui.find("Preview · The Book").is_ok());
        let buttons = ui.find(iced_test::selector::id("window-close")).is_ok();
        assert_eq!(buttons, Controls::CURRENT == Controls::Custom);
    }

    #[test]
    fn closing_the_main_window_ends_the_application() {
        let mut app = app();
        let preview = detach(&mut app);

        assert!(!app.window_closed(preview));
        let main = app.main_window;
        assert!(app.window_closed(main));
    }

    #[test]
    fn the_toolchain_panel_and_the_log_panel_do_not_open_together() {
        let mut app = app();
        send(&mut app, Message::Logs(log_panel::Message::Toggle));

        send(
            &mut app,
            Message::Toolchains(toolchain_panel::Message::Toggle),
        );
        assert!(app.toolchains.is_open());
        assert!(!app.logs.is_open());

        send(&mut app, Message::Logs(log_panel::Message::Toggle));
        assert!(app.logs.is_open());
        assert!(!app.toolchains.is_open());
    }

    #[test]
    fn starts_in_the_write_workspace() {
        assert_eq!(app().workspace, Workspace::Write);
    }

    #[test]
    fn theme_follows_the_system_mode() {
        let mut app = app();

        send(&mut app, Message::SystemTheme(Mode::Dark));
        assert!(app.theme().extended_palette().is_dark);

        send(&mut app, Message::SystemTheme(Mode::Light));
        assert!(!app.theme().extended_palette().is_dark);
    }

    #[test]
    fn vim_keys_change_the_text_and_show_the_mode() {
        let mut app = app();
        app.editor = Editor::new("one two");
        send(&mut app, Message::MenuItem(menu::Item::Vim));
        assert!(simulator(app.view()).find("Normal").is_ok());

        for typed in ['d', 'w', 'i'] {
            let key = VimKey::Character {
                typed,
                latin: typed,
            };
            send(&mut app, Message::Vim(key));
        }
        send(&mut app, insert("a "));
        assert_eq!(text_of(&app), "a two");
        assert!(simulator(app.view()).find("Insert").is_ok());

        send(&mut app, Message::Vim(VimKey::Escape));
        assert!(simulator(app.view()).find("Normal").is_ok());
        send(&mut app, Message::MenuItem(menu::Item::Vim));
        assert!(simulator(app.view()).find("Normal").is_err());
    }

    #[test]
    fn each_vim_mode_has_an_english_name() {
        let localizer = Localizer::english();
        for mode in [
            VimMode::Normal,
            VimMode::Insert,
            VimMode::Visual,
            VimMode::VisualLine,
        ] {
            let id = vim_mode_id(mode);
            assert_ne!(localizer.text(id), id);
        }
    }

    #[test]
    fn n_goes_to_the_next_match_of_the_find_bar() {
        let mut app = app();
        app.editor = Editor::new("cat dog cat dog");
        let letter = |typed| {
            Message::Vim(VimKey::Character {
                typed,
                latin: typed,
            })
        };
        send(&mut app, Message::MenuItem(menu::Item::Vim));
        send(&mut app, letter('/'));
        send(
            &mut app,
            Message::Find(find_bar::Message::Query("dog".to_owned())),
        );
        send(&mut app, Message::Find(find_bar::Message::Close));
        assert_eq!(app.cursor(), Position::new(4));

        send(&mut app, letter('n'));
        assert_eq!(app.cursor(), Position::new(12));
        send(&mut app, letter('n'));
        assert_eq!(app.cursor(), Position::new(4));
        send(&mut app, letter('N'));
        assert_eq!(app.cursor(), Position::new(12));
    }

    #[test]
    fn the_bar_above_the_editor_opens_the_builders() {
        for item in [menu::Item::Table, menu::Item::Math, menu::Item::Design] {
            let app = app();
            let mut ui = sized(app.view(), 1600.0);

            ui.click(iced_test::selector::id(item.text_id())).unwrap();

            let messages: Vec<Message> = ui.into_messages().collect();
            assert!(
                messages
                    .iter()
                    .any(|message| matches!(message, Message::MenuItem(sent) if *sent == item)),
                "{item:?}: {messages:?}"
            );
        }
    }

    #[test]
    fn the_settings_open_from_the_menu_and_close_with_escape() {
        let mut app = app();
        send(&mut app, Message::MenuItem(menu::Item::Settings));
        assert!(simulator(app.view()).find("Light or dark").is_ok());

        send(&mut app, Message::Escape);

        assert!(simulator(app.view()).find("Light or dark").is_err());
    }

    #[test]
    fn the_dictionaries_button_of_the_settings_opens_their_panel() {
        let mut app = app();
        send(&mut app, Message::MenuItem(menu::Item::Settings));

        for _ in 0..2 {
            let message = settings_dialog::Message::Dictionaries;
            send(&mut app, Message::Settings(message));

            assert!(!app.settings.is_open());
            assert!(app.toolchains.is_open());
            send(&mut app, Message::MenuItem(menu::Item::Settings));
        }
    }

    #[test]
    fn the_status_bar_shows_warnings_only_beside_the_logs_or_an_error() {
        let store = presswork_log::LogStore::with_capacity(10);
        let push = |level| {
            store.push(LogEntry {
                level,
                target: "presswork::app".to_owned(),
                ..LogEntry::default()
            });
        };
        push(Level::Warn);
        let mut app = App::with_toolchains(store.clone(), None);
        let shown = |app: &App| simulator(app.status_bar_content(1280.0)).find("1").is_ok();
        assert!(!shown(&app));

        send(&mut app, Message::Logs(log_panel::Message::Toggle));
        assert!(shown(&app));
        send(&mut app, Message::Logs(log_panel::Message::Toggle));
        assert!(!shown(&app));

        push(Level::Error);
        send(&mut app, Message::Logs(log_panel::Message::Changed));
        assert!(shown(&app));
    }

    #[test]
    fn a_selected_brightness_does_not_follow_the_system() {
        let mut app = app();
        let dark = menu::Item::Brightness(crate::appearance::Brightness::Dark);
        send(&mut app, Message::MenuItem(dark));

        send(&mut app, Message::SystemTheme(Mode::Light));

        assert_eq!(app.theme(), Scheme::Islands.theme(Mode::Dark));
    }

    #[test]
    fn settings_change_the_language_at_once() {
        let mut app = app();
        send(&mut app, Message::MenuItem(menu::Item::Settings));
        let spanish = menu::Item::Language(Some(presswork_i18n::Language::Spanish));

        send(&mut app, Message::MenuItem(spanish));

        let mut ui = simulator(app.view());
        assert!(ui.find("Idioma").is_ok());
        assert!(ui.find("Colores").is_ok());
        assert!(ui.find("Colors").is_err());
    }

    #[test]
    fn the_menu_changes_the_color_scheme_in_both_modes() {
        let mut app = app();

        send(
            &mut app,
            Message::MenuItem(menu::Item::Scheme(Scheme::Adwaita)),
        );

        for mode in [Mode::Light, Mode::Dark] {
            send(&mut app, Message::SystemTheme(mode));
            assert_eq!(app.theme(), Scheme::Adwaita.theme(mode));
        }
    }

    #[test]
    fn main_area_describes_a_workspace_without_content() {
        let mut app = app();
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        let mut ui = simulator(app.view());

        let words = app.localizer.text("local-open-project");
        assert!(ui.find(words).is_ok());
        ui.click("Connect to a server\u{2026}").unwrap();
        assert!(
            ui.into_messages()
                .any(|message| matches!(message, Message::MenuItem(menu::Item::Connect)))
        );
    }

    #[test]
    fn typing_in_the_write_workspace_changes_the_text() {
        let mut app = app();
        let mut ui = simulator(app.view());

        ui.typewrite("x");
        for message in ui.into_messages() {
            send(&mut app, message);
        }

        assert!(app.editor.document().buffer().to_string().starts_with('x'));
    }

    #[test]
    fn other_workspaces_ignore_typing() {
        let mut app = app();
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        let mut ui = simulator(app.view());

        ui.typewrite("x");

        assert_eq!(ui.into_messages().count(), 0);
    }

    #[test]
    fn status_bar_counts_the_words_of_the_document_and_the_selection() {
        let mut app = app();
        app.editor = Editor::new("= Paper\nGood *paper* and ink.");
        app.compile_now();
        send(&mut app, move_to(0));
        assert!(simulator(app.view()).find("5 words").is_ok());

        send(
            &mut app,
            Message::Editor(presswork_editor::Action::SelectLine(Position::new(0))),
        );

        assert!(simulator(app.view()).find("1 of 5 words").is_ok());
    }

    #[test]
    fn status_bar_shows_the_cursor_position() {
        let app = app();
        let mut ui = simulator(app.view());

        assert!(ui.find("Line 1, column 1").is_ok());
    }

    #[test]
    fn status_bar_says_when_no_server_is_connected_and_opens_the_server_dialog() {
        let app = app();
        let mut ui = simulator(app.view());

        ui.click("Not connected")
            .expect("the server state is in the status bar");

        assert!(opens_the_server_dialog(ui.into_messages()));
    }

    #[test]
    fn status_bar_shows_the_server_the_user_and_the_connection_state() {
        let mut app = app();
        signed_in(&mut app);
        send(&mut app, Message::Server(server_dialog::Message::Close));
        let shows = |app: &App, words: &str| simulator(app.view()).find(words).is_ok();

        assert!(shows(&app, "press.example.com · Connecting"));
        send(&mut app, Message::Live(live_session::Event::Connected(7)));
        assert!(shows(&app, "press.example.com · Ann"));
        send(&mut app, Message::Live(live_session::Event::Disconnected));
        assert!(shows(&app, "press.example.com · Offline"));
        assert!(!shows(&app, "Not connected"));
        let mut ui = simulator(app.view());
        ui.click("press.example.com · Offline").unwrap();
        assert!(opens_the_server_dialog(ui.into_messages()));
    }

    fn opens_the_server_dialog(mut messages: impl Iterator<Item = Message>) -> bool {
        messages.any(|message| matches!(message, Message::MenuItem(menu::Item::Connect)))
    }

    #[test]
    fn each_server_status_text_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for state in ["none", "live", "connecting", "offline", "incompatible"] {
            for id in [
                format!("status-server-{state}"),
                format!("status-server-tip-{state}"),
            ] {
                assert_ne!(localizer.text(&id), id, "{id} has no English text");
            }
        }
    }

    #[test]
    fn click_on_logs_opens_the_log_panel() {
        let mut app = app();

        click_in(&mut app, iced_test::selector::id(strip::LOGS));

        assert!(app.logs.is_open());
    }

    #[test]
    fn click_on_the_error_count_shows_only_the_errors() {
        let store = LogStore::with_capacity(10);
        for (level, message) in [(Level::Info, "Compiled"), (Level::Error, "Connection lost")] {
            store.push(LogEntry {
                level,
                target: "presswork::app".to_owned(),
                message: message.to_owned(),
                ..LogEntry::default()
            });
        }
        let mut app = App::new(store);

        let mut ui = simulator(app.view());
        ui.click("1").expect("the error count is in the view");
        for message in ui.into_messages() {
            send(&mut app, message);
        }

        let mut ui = simulator(app.view());
        assert!(ui.find("Connection lost").is_ok());
        assert!(ui.find("Compiled").is_err());
    }

    #[test]
    fn copy_in_the_log_panel_writes_the_entries_to_the_clipboard() {
        let store = LogStore::with_capacity(10);
        store.push(LogEntry {
            target: "presswork::app".to_owned(),
            message: "Compiled".to_owned(),
            ..LogEntry::default()
        });
        let mut app = App::with_toolchains(store, None);

        let task = app.update(Message::Logs(log_panel::Message::Copy));

        let mut copied = Vec::new();
        crate::testing::run_actions(task, |action| {
            if let iced_runtime::Action::Clipboard(iced_runtime::clipboard::Action::Write {
                contents,
                ..
            }) = action
            {
                copied.push(contents);
            }
        });
        assert_eq!(copied.len(), 1);
        assert!(copied[0].ends_with("INFO app Compiled"), "{copied:?}");
    }

    #[test]
    fn select_workspace_changes_the_workspace() {
        let mut app = app();

        send(&mut app, Message::SelectWorkspace(Workspace::Review));

        assert_eq!(app.workspace, Workspace::Review);
    }

    #[test]
    fn title_is_presswork() {
        assert_eq!(app().title(), "Presswork");
    }

    #[test]
    fn workspace_bar_shows_each_workspace() {
        let app = app();
        let mut ui = sized(app.view(), 1280.0);

        for label in ["Plan", "Research", "Write", "Typeset", "Publish"] {
            assert!(ui.find(label).is_ok(), "{label} is not in the view");
        }
        assert!(ui.find("Translate").is_err());
        assert!(ui.find("Review").is_err());
    }

    #[test]
    fn click_on_a_workspace_selects_it() {
        let mut app = app();
        let mut ui = sized(app.view(), 1280.0);

        ui.click("Plan").expect("Plan is in the view");
        for message in ui.into_messages() {
            send(&mut app, message);
        }

        assert_eq!(app.workspace, Workspace::Plan);
    }

    #[test]
    fn window_events_become_messages() {
        let id = window::Id::unique();

        assert!(matches!(
            window_event((id, window::Event::Closed)),
            Some(Message::WindowClosed(target)) if target == id
        ));
        assert!(matches!(
            window_event((id, window::Event::CloseRequested)),
            Some(Message::Window(target, chrome::Action::Close)) if target == id
        ));
        assert!(matches!(
            window_event((id, window::Event::Resized(Size::new(900.0, 600.0)))),
            Some(Message::WindowResized(target, size)) if target == id && size.width > 899.0
        ));
        assert!(matches!(
            window_event((id, window::Event::Moved(Point::new(40.0, 30.0)))),
            Some(Message::WindowMoved(target, position)) if target == id && position.x > 39.0
        ));
        assert!(window_event((id, window::Event::Focused)).is_none());
    }

    #[test]
    fn only_a_shown_picture_tells_that_the_layout_is_shown() {
        let id = window::Id::unique();
        let told = |event| shown_layout(Event::Window(event), event::Status::Ignored, id);

        assert!(matches!(
            told(window::Event::RedrawRequested(Instant::now())),
            Some(Message::LayoutShown(shown)) if shown == id
        ));
        assert!(told(window::Event::Focused).is_none());
    }

    #[test]
    fn a_scroll_after_the_new_layout_is_shown_stays_where_it_goes() {
        let mut app = compiled_app(THREE_PAGES);
        send(&mut app, scrolled_to(1500.0));
        send(
            &mut app,
            Message::Preview(presswork_preview::Action::Spreads),
        );
        assert!(app.preview.keeps_position());

        let main = app.main_window;
        send(&mut app, Message::LayoutShown(main));

        assert_eq!(app.update(scrolled_to(0.0)).units(), 0);
    }

    #[test]
    fn a_picture_of_the_main_window_does_not_end_the_wait_for_the_preview_window() {
        let mut app = compiled_app(THREE_PAGES);
        send(&mut app, scrolled_to(1500.0));
        let _ = detach(&mut app);

        let main = app.main_window;
        send(&mut app, Message::LayoutShown(main));

        assert!(app.update(scrolled_to(0.0)).units() > 0);
    }

    #[test]
    fn the_frame_knows_when_a_window_is_maximized() {
        let mut app = app();
        let main = app.main_window;

        send(&mut app, Message::Maximized(main, true));
        assert!(app.frame(main).maximized);

        send(&mut app, Message::Maximized(main, false));
        assert!(!app.frame(main).maximized);
    }

    #[test]
    fn a_closed_window_forgets_that_it_was_maximized() {
        let mut app = app();
        let preview = detach(&mut app);
        send(&mut app, Message::Maximized(preview, true));

        send(&mut app, Message::WindowClosed(preview));

        assert!(!app.frame(preview).maximized);
    }

    #[test]
    fn a_click_on_the_mark_opens_the_presswork_menu() {
        let mut app = app();
        let mut ui = simulator(app.bar_content(1280.0, Controls::Custom));

        ui.click(iced_test::selector::id("presswork-menu"))
            .expect("the mark is in the top bar");
        for message in ui.into_messages() {
            send(&mut app, message);
        }

        let shows = |app: &App| simulator(app.view()).find("Typst packages").is_ok();
        assert!(shows(&app));
        send(&mut app, Message::CloseMenu);
        assert!(!shows(&app));
    }

    #[test]
    fn the_top_bar_of_macos_starts_with_the_tabs() {
        let app = app();
        let first = |controls| {
            let mut ui = simulator(app.bar_content(1280.0, controls));
            let has_menu = ui.find(iced_test::selector::id("presswork-menu")).is_ok();
            (has_menu, ui.find("Home").unwrap().bounds().x)
        };

        let (has_menu, home) = first(Controls::Native);
        assert!(!has_menu);
        assert!(home < 40.0, "{home}");

        let (has_menu, home) = first(Controls::Custom);
        assert!(has_menu);
        assert!(home > 120.0, "{home}");
    }

    #[test]
    fn menu_items_run_their_commands_and_close_the_menu() {
        let mut app = app();

        send(&mut app, Message::ToggleMenu);
        send(&mut app, Message::MenuItem(menu::Item::Logs));
        assert!(app.logs.is_open());
        assert_eq!(app.menu, None);

        send(&mut app, Message::ToggleMenu);
        send(&mut app, Message::MenuItem(menu::Item::Typst));
        assert!(app.toolchains.is_open());
        assert_eq!(app.menu, None);
    }

    #[test]
    fn save_in_the_menu_saves_the_file() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);
        send(&mut app, insert("x"));

        send(&mut app, Message::MenuItem(menu::Item::Save));

        assert!(app.is_saved());
    }

    fn sized(element: Element<'_, Message>, width: f32) -> iced_test::Simulator<'_, Message> {
        iced_test::Simulator::with_size(iced::Settings::default(), (width, 800.0), element)
    }

    #[test]
    fn a_narrow_window_shows_only_the_icons_of_the_tabs() {
        let app = app();
        let research = Workspace::Research.icon().unicode().to_string();

        let mut wide = sized(app.view(), 1280.0);
        assert!(wide.find("Research").is_ok());
        assert!(wide.find("Open folder…").is_ok());

        let mut narrow = sized(app.view(), 760.0);
        assert!(narrow.find("Research").is_err());
        assert!(narrow.find("Open folder…").is_err());
        assert!(narrow.find(research).is_ok());
    }

    #[test]
    fn the_bars_center_their_content_between_the_window_and_the_islands() {
        let app = app();
        let mut ui = sized(app.view(), 1280.0);

        let islands = ui.find(iced_test::selector::id(ISLANDS)).unwrap().bounds();
        let window = ui
            .find(iced_test::selector::id(chrome::STATUS_BAR))
            .unwrap()
            .bounds();
        let top = islands.y / 2.0;
        let bottom = f32::midpoint(islands.y + islands.height, window.y + window.height);
        for (label, middle) in [
            ("Write", top),
            ("Open folder…", top),
            ("Not connected", bottom),
        ] {
            let bounds = ui.find(label).unwrap().bounds();
            assert!(
                (bounds.center_y() - middle).abs() < 0.6,
                "{label}: {bounds:?}, not at {middle}"
            );
        }
    }

    #[test]
    fn a_tab_without_its_label_still_selects_its_workspace() {
        let mut app = app();
        let mut ui = sized(app.view(), 760.0);

        ui.click(Workspace::Plan.icon().unicode().to_string())
            .expect("the icon of the Plan tab is in the top bar");
        for message in ui.into_messages() {
            send(&mut app, message);
        }

        assert_eq!(app.workspace, Workspace::Plan);
    }

    fn remembering(app: &mut App) -> Arc<saved_session::tests::Memory> {
        let memory = Arc::new(saved_session::tests::Memory::default());
        app.sessions = memory.clone();
        memory
    }

    fn saved_at(server: &str) -> saved_session::SavedSession {
        saved_session::SavedSession {
            server: server.to_owned(),
            ..saved_session::tests::ann()
        }
    }

    #[test]
    fn a_sign_in_is_kept_for_the_next_start() {
        let mut app = app();
        let memory = remembering(&mut app);
        send(&mut app, Message::MenuItem(menu::Item::Connect));
        let connection = server_dialog::Connection {
            api: presswork_client::Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        };

        let _ = crate::testing::run_task(app.update(Message::Server(
            server_dialog::Message::SignedIn(Ok(connection)),
        )));

        assert_eq!(memory.load(), Some(saved_session::tests::ann()));
    }

    #[test]
    fn a_kept_session_connects_at_start() {
        let mut app = app();
        let memory = remembering(&mut app);
        memory.save(&saved_session::tests::ann());

        let loaded = crate::testing::run_task(app.resume_session());
        for message in loaded {
            send(&mut app, message);
        }

        assert!(app.live.is_some());
        assert!(!app.server_dialog.is_open());
    }

    #[test]
    fn without_a_kept_session_the_start_connects_to_nothing() {
        let mut app = app();
        let _memory = remembering(&mut app);

        let loaded = crate::testing::run_task(app.resume_session());
        for message in loaded {
            send(&mut app, message);
        }

        assert!(app.live.is_none());
    }

    #[test]
    fn sign_out_forgets_the_kept_session_and_the_connection() {
        let server = crate::testing::serve(vec![crate::testing::Route::new(
            "GET /api/v1/sessions",
            "[]",
        )]);
        let mut app = app();
        let memory = remembering(&mut app);
        memory.save(&saved_at(&server));
        send(&mut app, Message::SessionLoaded(memory.load()));
        send(&mut app, Message::MenuItem(menu::Item::Connect));
        assert!(app.admin.is_some());
        assert!(!app.server_dialog.is_open());

        let _ = crate::testing::run_task(app.update(Message::Admin(
            admin_panel::Message::Account(account_panel::Message::SignOut),
        )));

        assert!(app.live.is_none());
        assert_eq!(memory.load(), None);
        assert!(simulator(app.view()).find("Not connected").is_ok());
    }

    #[test]
    fn an_ended_session_is_forgotten() {
        let mut app = app();
        let memory = remembering(&mut app);
        memory.save(&saved_session::tests::ann());
        send(&mut app, Message::SessionLoaded(memory.load()));

        let _ = crate::testing::run_task(app.update(Message::Server(
            server_dialog::Message::Loaded(Err(server_dialog::Problem::Expired)),
        )));

        assert!(app.live.is_none());
        assert_eq!(memory.load(), None);
    }

    #[test]
    fn a_new_sign_in_after_an_ended_session_keeps_the_text_that_was_not_sent() {
        let mut app = app();
        let _first = open_server_document(&mut app);
        let mut server = server_with("One.");
        subscribed(&mut app, &server);
        send(&mut app, Message::Live(live_session::Event::SignedOut));
        let status = "press.example.com · Signed out";
        assert!(simulator(app.view()).find(status).is_ok());
        send(&mut app, move_to(4));
        send(&mut app, insert(" Two."));

        send(&mut app, Message::MenuItem(menu::Item::Connect));
        let ended = "The session ended. Sign in again.";
        assert!(simulator(app.view()).find(ended).is_ok());
        send(&mut app, Message::Live(live_session::Event::SignedOut));
        signed_in(&mut app);

        assert_eq!(app.editor.document().buffer().to_string(), "One. Two.");
        let (sender, mut receiver) = futures::channel::mpsc::unbounded();
        send(&mut app, Message::Live(live_session::Event::Ready(sender)));
        send(&mut app, Message::Live(live_session::Event::Connected(8)));
        subscribed(&mut app, &server);
        for message in updates_only(drained(&mut receiver)) {
            if let ClientMessage::Updates { data, .. } = message {
                server.import(&data).unwrap();
            }
        }
        assert_eq!(server.text(), "One. Two.");
    }

    #[test]
    fn the_end_of_the_session_without_a_server_project_is_the_same_as_a_sign_out() {
        let mut app = app();
        signed_in(&mut app);

        send(&mut app, Message::Live(live_session::Event::SignedOut));

        assert!(app.live.is_none());
        assert_eq!(app.server_items(), [menu::Item::Connect]);
    }

    #[test]
    fn a_different_person_starts_a_new_session_after_the_old_one_ended() {
        let mut app = app();
        let _first = open_server_document(&mut app);
        send(&mut app, Message::Live(live_session::Event::SignedOut));
        let connection = server_dialog::Connection {
            api: presswork_client::Api::new("https://press.example.com").unwrap(),
            token: "pws_bob".to_owned(),
            user_name: "Bob".to_owned(),
        };

        send(&mut app, Message::MenuItem(menu::Item::Connect));
        send(
            &mut app,
            Message::Server(server_dialog::Message::SignedIn(Ok(connection))),
        );

        assert!(app.live.as_ref().and_then(LiveSession::document).is_none());
    }

    #[test]
    fn sign_out_closes_an_open_server_document() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        assert!(app.live.as_ref().and_then(LiveSession::document).is_some());

        send(&mut app, Message::Server(server_dialog::Message::SignOut));

        assert!(app.live.is_none());
        assert_eq!(
            app.editor.document().buffer().to_string(),
            app.scratchpad.text()
        );
    }

    pub(super) const SERVER_DOCUMENT: uuid::Uuid = uuid::Uuid::from_u128(4);

    pub(super) fn signed_in(app: &mut App) {
        signed_in_at(app, "https://press.example.com");
    }

    pub(super) fn signed_in_at(app: &mut App, server: &str) {
        send(app, Message::MenuItem(menu::Item::Connect));
        let connection = server_dialog::Connection {
            api: presswork_client::Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        };
        send(
            app,
            Message::Server(server_dialog::Message::SignedIn(Ok(connection))),
        );
    }

    pub(super) fn open_server_document(
        app: &mut App,
    ) -> futures::channel::mpsc::UnboundedReceiver<ClientMessage> {
        signed_in(app);
        let document = presswork_api::Document {
            id: SERVER_DOCUMENT,
            project_id: uuid::Uuid::from_u128(2),
            path: "main.typ".to_owned(),
        };
        send(
            app,
            Message::Server(server_dialog::Message::Made(Ok(document))),
        );
        let (sender, receiver) = futures::channel::mpsc::unbounded();
        send(app, Message::Live(live_session::Event::Ready(sender)));
        send(app, Message::Live(live_session::Event::Connected(7)));
        receiver
    }

    pub(super) fn server_with(text: &str) -> TextDocument {
        let mut server = TextDocument::new();
        server
            .apply(
                &ChangeSet::new(0, [Edit::insert(Position::new(0), text)]).unwrap(),
                None,
            )
            .unwrap();
        server
    }

    pub(super) fn subscribed(app: &mut App, server: &TextDocument) {
        send(
            app,
            Message::Live(live_session::Event::Received(ServerMessage::Subscribed {
                document: SERVER_DOCUMENT,
                version: server.version(),
                data: server
                    .updates_since(&TextDocument::new().version())
                    .unwrap(),
            })),
        );
    }

    fn drained(
        receiver: &mut futures::channel::mpsc::UnboundedReceiver<ClientMessage>,
    ) -> Vec<ClientMessage> {
        let mut messages = Vec::new();
        while let Ok(message) = receiver.try_recv() {
            messages.push(message);
        }
        messages
    }

    fn updates_only(messages: Vec<ClientMessage>) -> Vec<ClientMessage> {
        messages
            .into_iter()
            .filter(|message| matches!(message, ClientMessage::Updates { .. }))
            .collect()
    }

    fn bob_at(server: &TextDocument, head: usize, top: usize, following: Option<u64>) -> Message {
        let cursor = server.cursor(Position::new(head)).unwrap();
        Message::Live(live_session::Event::Received(ServerMessage::Presence {
            document: SERVER_DOCUMENT,
            peer: presswork_api::live::Peer {
                connection: 9,
                user: uuid::Uuid::from_u128(2),
                name: "Bob".to_owned(),
            },
            presence: Box::new(presswork_api::live::Presence {
                selections: vec![presswork_api::live::Selection {
                    anchor: cursor.clone(),
                    head: cursor,
                }],
                view: server.cursor(Position::new(top)),
                following,
            }),
        }))
    }

    fn line_start(server: &TextDocument, line: usize) -> usize {
        presswork_text::Buffer::from(server.text().as_str())
            .line_start(line)
            .offset()
    }

    #[test]
    fn the_cursor_goes_to_the_others_and_their_cursors_show() {
        let mut app = app();
        let mut receiver = open_server_document(&mut app);
        let server = server_with("The press stopped.");
        subscribed(&mut app, &server);
        drained(&mut receiver);

        send(
            &mut app,
            Message::Editor(presswork_editor::Action::MoveTo {
                position: Position::new(4),
                extend: false,
                goal: None,
            }),
        );
        let sent = drained(&mut receiver);
        let Some(ClientMessage::Presence { presence, .. }) = sent.last() else {
            panic!("the cursor did not go to the server: {sent:?}");
        };
        assert_eq!(
            server.position(&presence.selections[0].head),
            Some(Position::new(4))
        );

        send(&mut app, bob_at(&server, 9, 0, None));
        let cursors = app.people.cursors();
        assert_eq!(cursors.len(), 1);
        assert_eq!(cursors[0].name, "Bob");
        assert_eq!(
            cursors[0].selections,
            [(Position::new(9), Position::new(9))]
        );
        assert!(
            ui_theme::colors(&app.theme())
                .people
                .contains(&cursors[0].color)
        );
        assert!(simulator(app.view()).find("Bob").is_ok());
    }

    #[test]
    fn more_than_three_persons_share_one_button_with_a_list() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let server = server_with("The press stopped.");
        subscribed(&mut app, &server);
        let arrives = |app: &mut App, connection: u64, name: &str| {
            let Message::Live(live_session::Event::Received(ServerMessage::Presence {
                document,
                mut peer,
                presence,
            })) = bob_at(&server, 4, 0, None)
            else {
                panic!("no presence");
            };
            peer.connection = connection;
            name.clone_into(&mut peer.name);
            let presence = ServerMessage::Presence {
                document,
                peer,
                presence,
            };
            send(app, Message::Live(live_session::Event::Received(presence)));
        };
        for (connection, name) in [(11, "Ann Lee"), (12, "Bo Moss"), (13, "Cy Hart")] {
            arrives(&mut app, connection, name);
        }
        assert!(simulator(app.view()).find("Ann Lee").is_ok());

        for connection in 14..30 {
            arrives(&mut app, connection, &format!("Reader {connection}"));
        }
        let mut ui = simulator(app.view());
        assert!(ui.find("Ann Lee").is_err());
        ui.click("+16").unwrap();
        for message in ui.into_messages() {
            send(&mut app, message);
        }

        let mut ui = simulator(app.view());
        assert!(ui.find("Ann Lee").is_ok());
        ui.click("Bo Moss").unwrap();
        for message in ui.into_messages() {
            send(&mut app, message);
        }

        assert_eq!(app.people.following(), Some(12));
        assert_eq!(app.menu, None);
        assert!(simulator(app.view()).find("Bo Moss").is_ok());
    }

    #[test]
    fn follow_mode_shows_the_view_of_the_person_until_you_act() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let server = server_with(&"A line of text.\n".repeat(200));
        subscribed(&mut app, &server);
        send(&mut app, bob_at(&server, 0, line_start(&server, 120), None));
        assert_eq!(app.people.scroll(), None);

        send(&mut app, Message::People(people::Message::Follow(9)));
        let first = app.people.scroll().unwrap();
        assert_eq!(first.1, 120);
        send(&mut app, bob_at(&server, 0, line_start(&server, 150), None));
        let second = app.people.scroll().unwrap();
        assert_eq!(second.1, 150);
        assert_ne!(first.0, second.0);
        assert_eq!(app.people.following(), Some(9));

        send(&mut app, insert("x"));
        assert_eq!(app.people.following(), None);
    }

    #[test]
    fn a_person_who_follows_you_shows_it_and_a_person_who_leaves_goes() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let server = server_with("The press stopped.");
        subscribed(&mut app, &server);

        send(&mut app, bob_at(&server, 1, 0, Some(7)));
        assert_eq!(app.people.followers(), ["Bob"]);
        send(&mut app, Message::People(people::Message::Follow(9)));

        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Left {
                document: SERVER_DOCUMENT,
                connection: 9,
            })),
        );
        assert_eq!(app.people.cursors(), []);
        assert_eq!(app.people.following(), None);
    }

    pub(super) fn ticket_with(anchor: presswork_api::Anchor, words: &str) -> presswork_api::Ticket {
        presswork_api::Ticket {
            id: uuid::Uuid::from_u128(40),
            document_id: SERVER_DOCUMENT,
            anchor,
            state: presswork_api::TicketState::Open,
            created_by: None,
            created_at: jiff::Timestamp::UNIX_EPOCH,
            updated_at: jiff::Timestamp::UNIX_EPOCH,
            comments: vec![presswork_api::Comment {
                id: uuid::Uuid::nil(),
                author_id: None,
                author_name: "Bob".to_owned(),
                text: words.to_owned(),
                created_at: jiff::Timestamp::UNIX_EPOCH,
            }],
            assignee: None,
            number: 40,
        }
    }

    fn ticket_marks(app: &App) -> Vec<std::ops::Range<Position>> {
        app.marks()
            .into_iter()
            .filter(|mark| mark.kind == MarkKind::Ticket)
            .map(|mark| mark.range)
            .collect()
    }

    fn select(app: &mut App, start: usize, end: usize) {
        for (position, extend) in [(start, false), (end, true)] {
            send(
                app,
                Message::Editor(presswork_editor::Action::MoveTo {
                    position: Position::new(position),
                    extend,
                    goal: None,
                }),
            );
        }
    }

    #[test]
    fn a_ticket_on_selected_text_gets_an_anchor_and_marks_the_text() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let server = server_with("The press prints four sheets.");
        subscribed(&mut app, &server);
        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Loaded(Ok(Vec::new()))),
        );

        send(&mut app, Message::Tickets(ticket_panel::Message::Start));
        assert_eq!(
            app.notice.as_deref(),
            Some("Select the text for the ticket first.")
        );
        select(&mut app, 17, 21);
        send(&mut app, Message::Tickets(ticket_panel::Message::Start));
        assert!(simulator(app.view()).find("“four”").is_ok());

        let anchor = app
            .live
            .as_ref()
            .unwrap()
            .anchor(Position::new(17)..Position::new(21), "four")
            .unwrap();
        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Created(Ok(ticket_with(
                anchor,
                "Four or twelve?",
            )))),
        );
        assert_eq!(ticket_marks(&app), [Position::new(17)..Position::new(21)]);
        assert!(simulator(app.view()).find("Four or twelve?").is_ok());
    }

    #[test]
    fn tab_goes_from_a_new_ticket_to_the_list_of_persons() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        subscribed(&mut app, &server_with("The press prints four sheets."));
        let live = app.live.as_ref().unwrap();
        let place = Position::new(4)..Position::new(9);
        let ticket = ticket_with(live.anchor(place, "press").unwrap(), "Which press?");
        let bob = presswork_api::Member {
            id: uuid::Uuid::from_u128(2),
            name: "Bob".to_owned(),
        };
        for message in [
            ticket_panel::Message::Loaded(Ok(vec![ticket.clone()])),
            ticket_panel::Message::MembersLoaded(Ok(vec![bob])),
            ticket_panel::Message::Select(ticket.id),
        ] {
            send(&mut app, Message::Tickets(message));
        }
        select(&mut app, 17, 21);
        let mut hands = crate::testing::Hands::on(app);
        hands.tell(Message::Tickets(ticket_panel::Message::Start));
        hands.types("Four or twelve?");

        let (new, reply) = (ticket_panel::DRAFT_INPUT, ticket_panel::REPLY_INPUT);
        let (add, cancel, persons) = ("control", "control", "control");
        for name in [new, add, cancel, reply, persons] {
            assert_eq!(hands.focused(), Some(iced::widget::Id::new(name)));
            hands.press(keyboard::key::Named::Tab, keyboard::Modifiers::empty());
        }
    }

    #[test]
    fn a_click_on_the_page_in_comment_mode_starts_a_ticket_on_the_word() {
        let text = "The press prints twelve sheets.";
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        subscribed(&mut app, &server_with(text));
        app.compile_now();
        send(
            &mut app,
            Message::Preview(presswork_preview::Action::Comments),
        );
        let point = page_point(&app, text.find("ints").unwrap());

        send(&mut app, click(point));

        assert_eq!(app.editor.selected_text(), "prints");
        assert!(app.tickets.is_open());
        assert!(simulator(app.view()).find("\u{201c}prints\u{201d}").is_ok());
        send(&mut app, Message::SelectWorkspace(Workspace::Typeset));
        assert!(simulator(app.view()).find("\u{201c}prints\u{201d}").is_ok());
    }

    #[test]
    fn the_hide_button_of_the_tickets_in_typeset_stops_comment_mode() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        subscribed(&mut app, &server_with("The press prints twelve sheets."));
        app.compile_now();
        send(
            &mut app,
            Message::Preview(presswork_preview::Action::Comments),
        );
        send(&mut app, Message::SelectWorkspace(Workspace::Typeset));
        assert!(app.preview.is_commenting());

        click_in(
            &mut app,
            iced_test::selector::id(tool_header::hide_id("tickets")),
        );

        assert!(!app.preview.is_commenting());
    }

    #[test]
    fn an_open_ticket_shows_on_the_page_in_comment_mode() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let server = server_with("The press prints twelve sheets.");
        subscribed(&mut app, &server);
        app.compile_now();
        let anchor = presswork_api::Anchor {
            start: server.cursor(Position::new(17)).unwrap(),
            end: server.end_cursor(Position::new(23)).unwrap(),
            quote: "twelve".to_owned(),
        };
        let ticket = ticket_with(anchor, "Which number?");
        let id = ticket.id.as_u128();
        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Loaded(Ok(vec![ticket.clone()]))),
        );
        assert_eq!(
            app.preview.comment_marks(),
            [] as [presswork_preview::CommentMark; 0]
        );

        send(
            &mut app,
            Message::Preview(presswork_preview::Action::Comments),
        );
        let marks = app.preview.comment_marks();
        assert_eq!(marks.len(), 1);
        assert_eq!((marks[0].id, marks[0].point.page), (id, 0));
        assert_eq!(marks[0].text, "Bob: Which number?");

        let open = presswork_preview::Action::OpenComment(id);
        send(&mut app, Message::Preview(open));
        assert!(app.tickets.is_open());
        assert_eq!(app.editor.selected_text(), "twelve");

        let resolved = presswork_api::Ticket {
            state: presswork_api::TicketState::Resolved,
            ..ticket
        };
        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Changed(Ok(resolved))),
        );
        assert_eq!(
            app.preview.comment_marks(),
            [] as [presswork_preview::CommentMark; 0]
        );
    }

    #[test]
    fn a_ticket_of_another_person_arrives_live_and_a_click_selects_its_text() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let server = server_with("The press prints four sheets.");
        subscribed(&mut app, &server);
        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Loaded(Ok(Vec::new()))),
        );
        let anchor = presswork_api::Anchor {
            start: server.cursor(Position::new(22)).unwrap(),
            end: server.end_cursor(Position::new(28)).unwrap(),
            quote: "sheets".to_owned(),
        };

        send(
            &mut app,
            Message::Live(live_session::Event::Received(
                ServerMessage::TicketChanged {
                    ticket: Box::new(ticket_with(anchor, "Plural?")),
                },
            )),
        );
        assert_eq!(ticket_marks(&app), [Position::new(22)..Position::new(28)]);

        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Select(uuid::Uuid::from_u128(40))),
        );
        let selection = app.editor.document().selection().primary();
        assert_eq!(
            (selection.start(), selection.end()),
            (Position::new(22), Position::new(28))
        );
    }

    #[test]
    fn a_live_notification_counts_in_the_inbox_and_opens_its_ticket() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let server = server_with("The press prints four sheets.");
        subscribed(&mut app, &server);
        let anchor = presswork_api::Anchor {
            start: server.cursor(Position::new(17)).unwrap(),
            end: server.end_cursor(Position::new(21)).unwrap(),
            quote: "four".to_owned(),
        };
        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Loaded(Ok(vec![ticket_with(
                anchor, "Which?",
            )]))),
        );
        let unread = || iced_test::selector::id(strip::mark_id(strip::INBOX));
        assert!(simulator(app.view()).find(unread()).is_err());

        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Notified {
                notification: Box::new(presswork_api::Notification {
                    id: uuid::Uuid::from_u128(90),
                    kind: presswork_api::NotificationKind::Assigned,
                    ticket_id: uuid::Uuid::from_u128(40),
                    document_id: SERVER_DOCUMENT,
                    project_id: uuid::Uuid::from_u128(2),
                    path: "main.typ".to_owned(),
                    quote: "four".to_owned(),
                    actor_id: None,
                    actor_name: "Bob".to_owned(),
                    excerpt: String::new(),
                    created_at: jiff::Timestamp::UNIX_EPOCH,
                    read: false,
                    chat: None,
                    task: None,
                    proof: None,
                    annotation: None,
                    permission: None,
                }),
            })),
        );
        assert!(simulator(app.view()).find(unread()).is_ok());
        send(&mut app, Message::Inbox(inbox_panel::Message::Toggle));
        assert!(
            simulator(app.view())
                .find("Bob gave a ticket to you")
                .is_ok()
        );

        send(
            &mut app,
            Message::Inbox(inbox_panel::Message::Open(uuid::Uuid::from_u128(90))),
        );

        assert!(!app.inbox.is_open());
        assert_eq!(app.inbox.unread(), 0);
        assert!(app.tickets.is_open());
        assert!(simulator(app.view()).find("Reply").is_ok());
    }

    #[test]
    fn a_number_in_a_typst_comment_shows_a_card_and_opens_its_ticket() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        let server = server_with("Four sheets. // #40\n");
        subscribed(&mut app, &server);
        let anchor = presswork_api::Anchor {
            start: server.cursor(Position::new(0)).unwrap(),
            end: server.end_cursor(Position::new(4)).unwrap(),
            quote: "Four".to_owned(),
        };
        let ticket = ticket_with(anchor, "Which number?");
        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Loaded(Ok(vec![ticket.clone()]))),
        );
        assert!(
            app.marks()
                .iter()
                .any(|mark| mark.kind == MarkKind::Reference
                    && mark.range == (Position::new(16)..Position::new(19)))
        );

        send(
            &mut app,
            Message::NumberFound(
                40,
                Ok(Some(presswork_api::Reference {
                    number: 40,
                    target: presswork_api::ReferenceTarget::Ticket {
                        ticket: Box::new(ticket),
                        project_id: uuid::Uuid::from_u128(2),
                        path: "main.typ".to_owned(),
                    },
                    backlinks: Vec::new(),
                    mentions: Vec::new(),
                })),
            ),
        );
        send(&mut app, Message::Hover(Some(Position::new(17))));

        let card = app
            .help
            .tooltip
            .as_ref()
            .map(|tooltip| tooltip.text.clone());
        assert_eq!(
            card.as_deref(),
            Some("#40 · Ticket · Open\n“Four” · main.typ\nBob: Which number?")
        );
        send(&mut app, Message::Definition(Position::new(17)));
        assert!(app.tickets.is_open());
        assert!(simulator(app.view()).find("Reply").is_ok());
    }

    #[test]
    fn the_related_panel_shows_the_tickets_references_and_citations_of_the_section() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        let text = "Intro.\n= Paper\nFour sheets. // #40\nAs @field-notes says.\n= Ink\nDry.\n";
        let server = server_with(text);
        subscribed(&mut app, &server);
        let four = text.find("Four").unwrap();
        let anchor = presswork_api::Anchor {
            start: server.cursor(Position::new(four)).unwrap(),
            end: server.end_cursor(Position::new(four + 4)).unwrap(),
            quote: "Four".to_owned(),
        };
        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Loaded(Ok(vec![ticket_with(
                anchor,
                "Which number?",
            )]))),
        );
        send(
            &mut app,
            Message::Library(library_view::Message::Loaded(Ok(vec![field_notes_work()]))),
        );
        assert!(
            simulator(app.view())
                .find(iced_test::selector::id(strip::RELATED))
                .is_ok()
        );

        send(&mut app, Message::Related(related_panel::Message::Toggle));
        select(&mut app, four + 1, four + 1);
        {
            let mut ui = simulator(app.view());
            for words in [
                "In Paper",
                "#40 “Four”",
                "Bob: Which number?",
                "Tasks and tickets in comments",
                "@field-notes",
            ] {
                assert!(ui.find(words).is_ok(), "{words} is not in the panel");
            }
        }
        assert!(crate::testing::waits(app.view()));
        select(
            &mut app,
            text.find("Dry").unwrap(),
            text.find("Dry").unwrap(),
        );
        assert!(
            simulator(app.view())
                .find("Nothing in this part relates to tickets, tasks, or sources yet.")
                .is_ok()
        );

        select(&mut app, four + 1, four + 1);
        send(
            &mut app,
            Message::Related(related_panel::Message::Ticket(uuid::Uuid::from_u128(40))),
        );
        assert!(app.tickets.is_open());
        let selection = app.editor.document().selection().primary();
        assert_eq!(
            (selection.start(), selection.end()),
            (Position::new(four), Position::new(four + 4))
        );
    }

    #[test]
    fn the_history_of_a_server_document_compares_a_revision_with_the_editor() {
        let mut app = app();
        let history = || iced_test::selector::id(strip::HISTORY);
        assert!(simulator(app.view()).find(history()).is_err());
        let _receiver = open_server_document(&mut app);
        let server = server_with("The press prints twelve sheets.");
        subscribed(&mut app, &server);
        assert!(simulator(app.view()).find(history()).is_ok());
        let proofs = uuid::Uuid::from_u128(60);

        send(&mut app, Message::Pane(Pane::History));
        send(
            &mut app,
            Message::History(history_view::Message::Loaded(Ok(vec![
                presswork_api::Revision {
                    id: proofs,
                    project_id: uuid::Uuid::from_u128(2),
                    message: "First proofs".to_owned(),
                    created_by: None,
                    author_name: "Ann".to_owned(),
                    created_at: jiff::Timestamp::UNIX_EPOCH,
                },
            ]))),
        );
        send(
            &mut app,
            Message::History(history_view::Message::Select(proofs)),
        );
        send(
            &mut app,
            Message::History(history_view::Message::TextLoaded(Ok(
                presswork_api::RevisionText {
                    revision_id: proofs,
                    document_id: SERVER_DOCUMENT,
                    text: "The press prints four sheets.".to_owned(),
                },
            ))),
        );

        {
            let mut ui = simulator(app.view());
            assert!(ui.find("Changes since First proofs").is_ok());
            assert!(ui.find("1 line added, 1 line removed").is_ok());
        }
        send(&mut app, Message::OpenScratchpad);
        send(&mut app, Message::Unsaved(unsaved::Answer::Discard));
        assert_eq!(app.pane, Pane::Preview);
        assert!(app.history.is_none());
    }

    fn settle(app: &mut App, task: Task<Message>) {
        let mut pending = crate::testing::run_task(task);
        for _ in 0..50 {
            let Some(message) = pending.pop() else {
                return;
            };
            pending.extend(crate::testing::run_task(app.update(message)));
        }
    }

    #[test]
    fn the_pages_of_a_revision_compare_with_the_typeset_pages() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let server = server_with("One.\n#pagebreak()\nThe press prints twelve sheets.");
        subscribed(&mut app, &server);
        let proofs = uuid::Uuid::from_u128(60);
        send(&mut app, Message::Pane(Pane::History));
        send(
            &mut app,
            Message::History(history_view::Message::Select(proofs)),
        );
        send(
            &mut app,
            Message::History(history_view::Message::TextLoaded(Ok(
                presswork_api::RevisionText {
                    revision_id: proofs,
                    document_id: SERVER_DOCUMENT,
                    text: "One.\n#pagebreak()\nThe press prints four sheets.".to_owned(),
                },
            ))),
        );

        let early = app.update(Message::History(history_view::Message::ShowPages(true)));
        settle(&mut app, early);
        assert!(
            simulator(app.view())
                .find("Page compare needs the built-in Typst engine and typeset pages of the document.")
                .is_ok()
        );
        send(
            &mut app,
            Message::History(history_view::Message::ShowPages(false)),
        );
        app.compile_now();
        let task = app.update(Message::History(history_view::Message::ShowPages(true)));
        settle(&mut app, task);

        let mut ui = simulator(app.view());
        assert!(ui.find("Different pages: 1").is_ok());
        assert!(ui.find("Page 2").is_ok());
        assert!(ui.find("Revision").is_ok());
        assert!(ui.find("Now").is_ok());
    }

    #[test]
    fn the_same_text_comes_back_without_new_suggestions() {
        let mut app = app();
        app.editor = Editor::with_suggestions("Old new text", vec![deletion(0..4)]);

        let _ = app.restore_as_suggestions("new text");

        assert_eq!(text_of(&app), "Old new text");
        assert_eq!(app.editor.document().suggestions(), [deletion(0..4)]);
    }

    #[test]
    fn the_text_of_an_edit_step_comes_back_as_suggestions() {
        let mut app = app();
        let mut receiver = open_server_document(&mut app);
        let server = server_with("The press prints twelve sheets.");
        subscribed(&mut app, &server);
        drained(&mut receiver);
        let history = |message| Message::History(message);
        let loaded = |sequence, text: &str| {
            history(history_view::Message::EditTextLoaded(Ok(
                presswork_api::EditText {
                    document_id: SERVER_DOCUMENT,
                    sequence,
                    text: text.to_owned(),
                },
            )))
        };

        send(&mut app, Message::Pane(Pane::History));
        send(&mut app, history(history_view::Message::OpenEdits));
        send(
            &mut app,
            history(history_view::Message::EditsLoaded(Ok(vec![
                presswork_api::EditStep {
                    first: 1,
                    last: 1,
                    created_by: None,
                    author_name: "Ann".to_owned(),
                    started_at: jiff::Timestamp::UNIX_EPOCH,
                    ended_at: jiff::Timestamp::UNIX_EPOCH,
                },
            ]))),
        );
        send(&mut app, loaded(0, ""));
        send(&mut app, loaded(1, "The press prints four sheets."));
        send(&mut app, history(history_view::Message::Restore));

        let suggested: Vec<presswork_text::SuggestionKind> = app
            .editor
            .document()
            .suggestions()
            .iter()
            .map(|suggestion| suggestion.kind)
            .collect();
        assert_eq!(
            suggested,
            [
                presswork_text::SuggestionKind::Deletion,
                presswork_text::SuggestionKind::Insertion
            ]
        );
        assert_eq!(app.edit_mode, EditMode::Change);
        assert_eq!(app.editor.suggesting(), None);
        assert!(
            drained(&mut receiver)
                .iter()
                .any(|message| matches!(message, ClientMessage::Updates { .. }))
        );
    }

    #[test]
    fn connect_in_the_menu_opens_the_server_dialog() {
        let mut app = app();

        send(&mut app, Message::MenuItem(menu::Item::Connect));

        assert!(simulator(app.view()).find("Connect to a server").is_ok());
    }

    #[test]
    fn the_table_builder_writes_a_table_and_opens_it_again() {
        let mut app = app();
        send(&mut app, Message::MenuItem(menu::Item::Table));
        assert!(simulator(app.view()).find("Insert a table").is_ok());

        let cell = |row, column, words: &str| {
            Message::Table(table_builder::Message::Cell(row, column, words.to_owned()))
        };
        send(&mut app, cell(0, 0, "Use"));
        send(&mut app, Message::Table(table_builder::Message::Save));
        assert!(text_of(&app).contains("table.header([Use], [], []),"));
        assert!(simulator(app.view()).find("Insert a table").is_err());

        send(&mut app, Message::MenuItem(menu::Item::Table));
        assert!(simulator(app.view()).find("Edit the table").is_ok());
        send(&mut app, cell(0, 0, "Weight"));
        send(&mut app, Message::Table(table_builder::Message::Save));
        assert!(text_of(&app).contains("table.header([Weight], [], []),"));
        assert_eq!(text_of(&app).matches("#table(").count(), 1);
    }

    #[test]
    fn the_page_design_changes_the_set_rules_of_the_open_file() {
        let mut app = app();
        send(&mut app, Message::MenuItem(menu::Item::Design));
        assert!(simulator(app.view()).find("Page design").is_ok());

        let columns = design_dialog::Message::Set(DesignField::Columns, "2".to_owned());
        send(&mut app, Message::Design(columns));
        send(&mut app, Message::Design(design_dialog::Message::Apply));
        assert!(text_of(&app).contains("columns: 2"));
        assert!(simulator(app.view()).find("Page design").is_ok());
        send(&mut app, Message::Design(design_dialog::Message::Save));

        assert!(text_of(&app).contains("columns: 2"));
        assert!(simulator(app.view()).find("Page design").is_err());
        send(&mut app, Message::MenuItem(menu::Item::Design));
        send(&mut app, Message::Escape);
        assert!(simulator(app.view()).find("Page design").is_err());
    }

    #[test]
    fn the_math_builder_writes_an_equation_and_opens_it_again() {
        let mut app = app();
        send(&mut app, Message::MenuItem(menu::Item::Math));
        assert!(simulator(app.view()).find("Insert an equation").is_ok());

        let symbol = math_builder::Message::Insert("alpha");
        send(&mut app, Message::Math(symbol));
        send(&mut app, Message::Math(math_builder::Message::Save));
        assert!(text_of(&app).contains("$alpha$"));

        send(&mut app, Message::MenuItem(menu::Item::Math));
        assert!(simulator(app.view()).find("Edit the equation").is_ok());
        send(&mut app, Message::Escape);
        assert!(simulator(app.view()).find("Edit the equation").is_err());
    }

    #[test]
    fn escape_closes_the_table_builder_without_a_change() {
        let mut app = app();
        let before = text_of(&app);
        send(&mut app, Message::MenuItem(menu::Item::Table));

        send(&mut app, Message::Escape);

        assert!(simulator(app.view()).find("Insert a table").is_err());
        assert_eq!(text_of(&app), before);
    }

    #[test]
    fn the_support_bundle_shows_its_content_and_cancel_closes_it() {
        let mut app = app();

        send(&mut app, Message::MenuItem(menu::Item::SupportBundle));

        let summary = format!("Presswork {}", env!("CARGO_PKG_VERSION"));
        assert!(simulator(app.view()).find("Make a support bundle").is_ok());
        assert!(app.support_facts().summary_text().starts_with(&summary));
        send(&mut app, Message::Support(support_bundle::Message::Cancel));
        assert!(simulator(app.view()).find("Make a support bundle").is_err());
    }

    #[test]
    fn a_saved_support_bundle_tells_where_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("bundle.zip");
        let mut app = app();
        send(&mut app, Message::MenuItem(menu::Item::SupportBundle));

        send(
            &mut app,
            Message::Support(support_bundle::Message::Picked(Some(path.clone()))),
        );

        assert!(path.is_file());
        assert!(
            simulator(app.view())
                .find(format!("The support bundle is in {}.", path.display()))
                .is_ok()
        );
    }

    #[test]
    fn escape_closes_the_support_bundle_then_administration() {
        let mut app = app();
        open_with_chat(&mut app);
        send(&mut app, Message::MenuItem(menu::Item::Admin));
        send(&mut app, Message::MenuItem(menu::Item::SupportBundle));

        send(&mut app, Message::Escape);
        assert!(simulator(app.view()).find("Make a support bundle").is_err());
        assert!(simulator(app.view()).find("Administration").is_ok());

        send(&mut app, Message::Escape);
        assert!(simulator(app.view()).find("Administration").is_err());
    }

    #[test]
    fn administration_is_in_the_menu_only_for_administrators_on_a_server() {
        let mut app = app();
        assert!(!app.can_administer());

        open_with_chat(&mut app);

        assert!(app.can_administer());
        send(&mut app, Message::ToggleMenu);
        assert!(simulator(app.view()).find("Administration…").is_ok());
    }

    #[test]
    fn account_opens_the_panel_at_the_sessions() {
        let mut app = app();
        send(&mut app, Message::MenuItem(menu::Item::Account));
        assert!(app.admin.is_none());

        open_with_chat(&mut app);
        send(&mut app, Message::ToggleMenu);
        assert!(simulator(app.view()).find("Account…").is_ok());
        send(&mut app, Message::MenuItem(menu::Item::Account));

        assert!(crate::testing::waits(app.view()));
        let mut ui = simulator(app.view());
        assert!(ui.find("Access tokens").is_ok());
    }

    #[test]
    fn administration_takes_the_main_area_until_it_closes_or_a_workspace_opens() {
        let mut app = app();
        open_with_chat(&mut app);

        send(&mut app, Message::MenuItem(menu::Item::Admin));
        assert!(simulator(app.view()).find("Administration").is_ok());
        assert!(!app.workspace_selected(Workspace::Write));
        send(&mut app, Message::Admin(admin_panel::Message::Close));
        assert!(simulator(app.view()).find("Administration").is_err());

        send(&mut app, Message::MenuItem(menu::Item::Admin));
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        assert!(simulator(app.view()).find("Administration").is_err());
    }

    #[test]
    fn the_strips_hide_the_panels_of_the_editor_during_administration() {
        let mut app = app();
        open_with_chat(&mut app);
        let shows = |app: &App, id: &'static str| {
            simulator(app.view())
                .find(iced_test::selector::id(id))
                .is_ok()
        };
        assert!(shows(&app, strip::OUTLINE) && shows(&app, strip::PREVIEW));

        send(&mut app, Message::MenuItem(menu::Item::Admin));

        assert!(!shows(&app, strip::OUTLINE) && !shows(&app, strip::PREVIEW));
        assert!(shows(&app, strip::LOGS) && shows(&app, strip::CHAT));
    }

    #[test]
    fn a_server_document_opens_live_in_the_editor() {
        let mut app = app();
        let mut receiver = open_server_document(&mut app);
        assert!(sized(app.view(), 1280.0).find("Syncing").is_ok());
        assert!(matches!(
            drained(&mut receiver).as_slice(),
            [ClientMessage::Subscribe {
                document: SERVER_DOCUMENT,
                ..
            }]
        ));

        let mut server = server_with("The press stopped.");
        subscribed(&mut app, &server);
        assert_eq!(
            app.editor.document().buffer().to_string(),
            "The press stopped."
        );
        assert!(sized(app.view(), 1280.0).find("Synced").is_ok());

        send(&mut app, insert("Late: "));
        let sent = updates_only(drained(&mut receiver));
        let [ClientMessage::Updates { data, .. }] = sent.as_slice() else {
            panic!("the edit did not go to the server: {sent:?}");
        };
        server.merge(data).unwrap();
        assert_eq!(server.text(), "Late: The press stopped.");
    }

    #[test]
    fn remote_changes_appear_in_the_editor_and_keep_the_cursor() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let mut server = server_with("Proof");
        subscribed(&mut app, &server);
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::MoveTo {
                position: Position::new(5),
                extend: false,
                goal: None,
            }),
        );

        let data = server
            .apply(
                &ChangeSet::new(5, [Edit::insert(Position::new(0), "The ")]).unwrap(),
                None,
            )
            .unwrap();
        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Updates {
                document: SERVER_DOCUMENT,
                data,
            })),
        );

        assert_eq!(app.editor.document().buffer().to_string(), "The Proof");
        assert_eq!(
            app.editor.document().selection().primary().head,
            Position::new(9)
        );
    }

    #[test]
    fn a_remote_suggestion_shows_in_a_server_document() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);
        let mut server = server_with("The press stopped.");
        subscribed(&mut app, &server);

        let data = server
            .apply(&ChangeSet::empty(18), Some(&[deletion(4..10)]))
            .unwrap();
        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Updates {
                document: SERVER_DOCUMENT,
                data,
            })),
        );

        assert_eq!(app.editor.document().suggestions(), [deletion(4..10)]);
    }

    #[test]
    fn a_local_edit_keeps_the_suggestions_of_the_server() {
        let mut app = app();
        let mut receiver = open_server_document(&mut app);
        let mut server = server_with("The press stopped.");
        server
            .apply(&ChangeSet::empty(18), Some(&[deletion(4..10)]))
            .unwrap();
        subscribed(&mut app, &server);
        drained(&mut receiver);

        send(&mut app, insert("Late: "));

        let sent = updates_only(drained(&mut receiver));
        let [ClientMessage::Updates { data, .. }] = sent.as_slice() else {
            panic!("the edit did not go to the server: {sent:?}");
        };
        server.merge(data).unwrap();
        assert_eq!(server.text(), "Late: The press stopped.");
        assert_eq!(server.suggestions(), [deletion(10..16)]);
    }

    const PRESS_ORGANIZATION: uuid::Uuid = uuid::Uuid::from_u128(1);
    const GENERAL_CHANNEL: uuid::Uuid = uuid::Uuid::from_u128(70);
    const PROOFS_CHANNEL: uuid::Uuid = uuid::Uuid::from_u128(71);

    fn chat_channel(id: uuid::Uuid, name: &str) -> presswork_api::Channel {
        presswork_api::Channel {
            id,
            organization_id: PRESS_ORGANIZATION,
            name: name.to_owned(),
            general: id == GENERAL_CHANNEL,
            created_at: jiff::Timestamp::UNIX_EPOCH,
            direct: false,
            private: false,
            members: Vec::new(),
        }
    }

    #[test]
    fn a_change_without_a_connection_waits_and_goes_when_the_server_answers() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        let reply = offline_queue::Change::Comment {
            ticket: uuid::Uuid::from_u128(40),
            text: "Twelve.".to_owned(),
        };
        assert!(simulator(app.view()).find("To send: 1").is_err());

        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Queued(reply.clone().into())),
        );
        send(
            &mut app,
            Message::Tasks(task_list::Message::Queued(
                offline_queue::Change::NewTask {
                    project: uuid::Uuid::from_u128(2),
                    task: presswork_api::NewTask {
                        title: "Print".to_owned(),
                        ..presswork_api::NewTask::default()
                    },
                }
                .into(),
            )),
        );
        assert!(simulator(app.view()).find("To send: 2").is_ok());
        send(&mut app, Message::Offline(offline_queue::Message::Toggle));
        assert!(simulator(app.view()).find("Reply: Twelve.").is_ok());

        send(
            &mut app,
            Message::QueueSent(
                1,
                Err(server_dialog::Problem::Refused(
                    "You do not have the permission for this function.".to_owned(),
                )),
            ),
        );
        assert!(
            simulator(app.view())
                .find("The server refused the change: You do not have the permission for this function.")
                .is_ok()
        );
        send(
            &mut app,
            Message::QueueSent(2, Err(server_dialog::Problem::Unreachable)),
        );
        assert!(simulator(app.view()).find("To send: 2").is_ok());
        send(
            &mut app,
            Message::Offline(offline_queue::Message::Discard(1)),
        );
        assert!(simulator(app.view()).find("To send: 1").is_ok());
    }

    #[test]
    fn the_chat_lists_the_channels_and_makes_a_new_channel() {
        let mut app = app();
        let mut receiver = open_with_chat(&mut app);
        send(
            &mut app,
            Message::ChannelsLoaded(
                PRESS_ORGANIZATION,
                Ok(vec![chat_channel(GENERAL_CHANNEL, "general")]),
            ),
        );
        drained(&mut receiver);
        send(&mut app, Message::Chat(chat_panel::Message::Toggle));
        assert!(simulator(app.view()).find("# general").is_ok());

        send(
            &mut app,
            Message::ChannelCreated(Ok(chat_channel(PROOFS_CHANNEL, "proofs"))),
        );

        assert!(
            simulator(app.view())
                .find("Chat · Field Press · #proofs")
                .is_ok()
        );
        assert_eq!(
            drained(&mut receiver),
            [ClientMessage::Join {
                organization: PRESS_ORGANIZATION,
                channel: Some(PROOFS_CHANNEL),
            }]
        );
        send(
            &mut app,
            Message::ChannelCreated(Err(server_dialog::Problem::Refused(
                "The organization has a channel with this name.".to_owned(),
            ))),
        );
        assert!(
            simulator(app.view())
                .find("The organization has a channel with this name.")
                .is_ok()
        );
        send(
            &mut app,
            Message::Chat(chat_panel::Message::Select(GENERAL_CHANNEL)),
        );
        assert!(
            simulator(app.view())
                .find("Chat · Field Press · #general")
                .is_ok()
        );
    }

    #[test]
    fn a_chat_file_problem_shows_in_the_chat_and_a_saved_file_gives_a_notice() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        send(&mut app, Message::Chat(chat_panel::Message::Toggle));

        send(
            &mut app,
            Message::ChatFile(chat_files::Event::Picked(Some(chat_files::PickedFile {
                name: "huge.pdf".to_owned(),
                content: std::sync::Arc::new(vec![0; chat_files::MAX_FILE_BYTES + 1]),
            }))),
        );
        assert!(
            simulator(app.view())
                .find("The file is larger than 64 MB. Presswork cannot send it.")
                .is_ok()
        );
        send(
            &mut app,
            Message::ChatFile(chat_files::Event::Shared(Err(
                server_dialog::Problem::Refused("The channel is not there.".to_owned()),
            ))),
        );
        assert!(
            simulator(app.view())
                .find("The channel is not there.")
                .is_ok()
        );
        send(
            &mut app,
            Message::ChatFile(chat_files::Event::Saved(
                "proofs.pdf".to_owned(),
                Err(chat_files::Failure::Disk("Access is denied.".to_owned())),
            )),
        );
        assert!(
            simulator(app.view())
                .find("Presswork cannot save the file: Access is denied.")
                .is_ok()
        );

        send(
            &mut app,
            Message::ChatFile(chat_files::Event::Saved("proofs.pdf".to_owned(), Ok(()))),
        );

        assert!(
            simulator(app.view())
                .find("Presswork saved proofs.pdf.")
                .is_ok()
        );
    }

    #[test]
    fn a_chat_mention_in_the_inbox_opens_its_channel() {
        let mut app = app();
        let mut receiver = open_with_chat(&mut app);
        send(
            &mut app,
            Message::ChannelCreated(Ok(chat_channel(PROOFS_CHANNEL, "proofs"))),
        );
        send(
            &mut app,
            Message::Chat(chat_panel::Message::Select(GENERAL_CHANNEL)),
        );
        drained(&mut receiver);
        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Notified {
                notification: Box::new(presswork_api::Notification {
                    id: uuid::Uuid::from_u128(91),
                    kind: presswork_api::NotificationKind::ChatMentioned,
                    ticket_id: uuid::Uuid::nil(),
                    document_id: uuid::Uuid::nil(),
                    project_id: uuid::Uuid::nil(),
                    path: String::new(),
                    quote: String::new(),
                    actor_id: None,
                    actor_name: "Bob".to_owned(),
                    excerpt: "@Ann the proofs are here.".to_owned(),
                    created_at: jiff::Timestamp::UNIX_EPOCH,
                    read: false,
                    chat: Some(presswork_api::ChatNotice {
                        organization: PRESS_ORGANIZATION,
                        channel: PROOFS_CHANNEL,
                        channel_name: "proofs".to_owned(),
                        message: uuid::Uuid::from_u128(92),
                        thread: Some(uuid::Uuid::from_u128(93)),
                    }),
                    task: None,
                    proof: None,
                    annotation: None,
                    permission: None,
                }),
            })),
        );
        send(&mut app, Message::Inbox(inbox_panel::Message::Toggle));
        assert!(
            simulator(app.view())
                .find("Bob wrote your name in the chat")
                .is_ok()
        );

        send(
            &mut app,
            Message::Inbox(inbox_panel::Message::Open(uuid::Uuid::from_u128(91))),
        );

        assert!(!app.inbox.is_open());
        assert!(app.chat.is_open());
        assert!(
            simulator(app.view())
                .find("Chat · Field Press · #proofs")
                .is_ok()
        );
        assert!(!app.tickets.is_open());
    }

    #[test]
    fn a_given_task_in_the_inbox_opens_in_the_plan_workspace() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        let project = uuid::Uuid::from_u128(77);
        let cover = uuid::Uuid::from_u128(5);
        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Notified {
                notification: Box::new(presswork_api::Notification {
                    id: uuid::Uuid::from_u128(93),
                    kind: presswork_api::NotificationKind::TaskAssigned,
                    ticket_id: uuid::Uuid::nil(),
                    document_id: uuid::Uuid::nil(),
                    project_id: project,
                    path: String::new(),
                    quote: String::new(),
                    actor_id: None,
                    actor_name: "Bob".to_owned(),
                    excerpt: String::new(),
                    created_at: jiff::Timestamp::UNIX_EPOCH,
                    read: false,
                    chat: None,
                    proof: None,
                    task: Some(presswork_api::TaskNotice {
                        organization: PRESS_ORGANIZATION,
                        project_name: "Spring List".to_owned(),
                        task: cover,
                        number: 7,
                        title: "Proof the cover".to_owned(),
                    }),
                    annotation: None,
                    permission: None,
                }),
            })),
        );

        send(
            &mut app,
            Message::Inbox(inbox_panel::Message::Open(uuid::Uuid::from_u128(93))),
        );
        assert!(
            simulator(app.view())
                .find(crate::testing::title("Spring List"))
                .is_ok()
        );
        send(
            &mut app,
            Message::Tasks(task_list::Message::Loaded(Ok(vec![presswork_api::Task {
                id: cover,
                project_id: project,
                title: "Proof the cover".to_owned(),
                description: String::new(),
                state: presswork_api::TaskState::ToDo,
                assignee_id: None,
                due_date: None,
                created_by: None,
                created_at: jiff::Timestamp::UNIX_EPOCH,
                updated_at: jiff::Timestamp::UNIX_EPOCH,
                number: 7,
                comment_count: 0,
                checklist: Some(Vec::new()),
            }]))),
        );

        assert!(!app.inbox.is_open());
        assert!(simulator(app.view()).find("Assign to").is_ok());
    }

    #[test]
    fn a_task_number_in_the_chat_opens_that_task() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        let cover = cover_for_ann().task;
        let link = chat_panel::Message::Link(crate::linked_text::TextLink::Number(7));
        send(&mut app, Message::Chat(link));

        send(
            &mut app,
            Message::NumberFound(
                7,
                Ok(Some(presswork_api::Reference {
                    number: 7,
                    target: presswork_api::ReferenceTarget::Task {
                        task: Box::new(cover.clone()),
                        project_name: "Spring List".to_owned(),
                    },
                    backlinks: Vec::new(),
                    mentions: Vec::new(),
                })),
            ),
        );
        assert_eq!(app.workspace, Workspace::Plan);
        assert!(
            simulator(app.view())
                .find(crate::testing::title("Spring List"))
                .is_ok()
        );
        send(
            &mut app,
            Message::Tasks(task_list::Message::Loaded(Ok(vec![cover]))),
        );
        assert!(simulator(app.view()).find("Assign to").is_ok());
    }

    fn cover_for_ann() -> presswork_api::AssignedTask {
        presswork_api::AssignedTask {
            organization_id: PRESS_ORGANIZATION,
            organization_name: "Field Press".to_owned(),
            project_name: "Spring List".to_owned(),
            task: presswork_api::Task {
                id: uuid::Uuid::from_u128(5),
                project_id: uuid::Uuid::from_u128(77),
                title: "Proof the cover".to_owned(),
                description: String::new(),
                state: presswork_api::TaskState::ToDo,
                assignee_id: Some(uuid::Uuid::from_u128(11)),
                due_date: None,
                created_by: None,
                created_at: jiff::Timestamp::UNIX_EPOCH,
                updated_at: jiff::Timestamp::UNIX_EPOCH,
                number: 7,
                comment_count: 0,
                checklist: Some(Vec::new()),
            },
        }
    }

    fn your_tasks_arrive(app: &mut App) {
        send(
            app,
            Message::YourTasks(your_tasks::Message::Loaded(
                jiff::civil::date(2026, 12, 1),
                Ok(your_tasks::Assigned {
                    tasks: vec![cover_for_ann()],
                    ..your_tasks::Assigned::default()
                }),
            )),
        );
    }

    #[test]
    fn the_plan_workspace_shows_your_tasks_without_a_document() {
        let mut app = app();
        signed_in(&mut app);
        send(&mut app, Message::Server(server_dialog::Message::Close));

        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        your_tasks_arrive(&mut app);

        assert!(simulator(app.view()).find("Your tasks").is_ok());
        assert!(simulator(app.view()).find("Project tasks").is_err());
        assert!(simulator(app.view()).find("Proof the cover").is_ok());
        send(&mut app, Message::Server(server_dialog::Message::SignOut));
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        assert!(simulator(app.view()).find("Proof the cover").is_err());
    }

    #[test]
    fn the_tasks_of_a_project_go_away_at_sign_out() {
        let mut app = app();
        signed_in(&mut app);
        send(&mut app, Message::Server(server_dialog::Message::Close));
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        your_tasks_arrive(&mut app);
        let cover = cover_for_ann().task.id;
        send(
            &mut app,
            Message::YourTasks(your_tasks::Message::Open(cover)),
        );
        assert!(
            simulator(app.view())
                .find(crate::testing::title("Spring List"))
                .is_ok()
        );

        send(&mut app, Message::Server(server_dialog::Message::SignOut));

        assert!(
            simulator(app.view())
                .find(crate::testing::title("Spring List"))
                .is_err()
        );
    }

    #[test]
    fn the_plan_workspace_changes_between_the_project_and_your_tasks() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        assert!(
            simulator(app.view())
                .find(crate::testing::title("Field Notes"))
                .is_ok()
        );

        let mut ui = simulator(app.view());
        ui.click("Your tasks").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(&mut app, message);
        }
        your_tasks_arrive(&mut app);

        assert!(simulator(app.view()).find("Spring List").is_ok());
        let mut ui = simulator(app.view());
        ui.click("Project tasks").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(&mut app, message);
        }
        assert!(
            simulator(app.view())
                .find(crate::testing::title("Field Notes"))
                .is_ok()
        );
    }

    #[test]
    fn one_of_your_tasks_opens_in_its_project() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        send(&mut app, Message::ShowPlan(PlanList::Yours));
        your_tasks_arrive(&mut app);

        let cover = cover_for_ann().task;
        send(
            &mut app,
            Message::YourTasks(your_tasks::Message::Open(cover.id)),
        );
        assert!(
            simulator(app.view())
                .find(crate::testing::title("Spring List"))
                .is_ok()
        );
        send(
            &mut app,
            Message::Tasks(task_list::Message::Loaded(Ok(vec![cover]))),
        );

        assert!(simulator(app.view()).find("Assign to").is_ok());
    }

    #[test]
    fn a_ticket_of_your_tasks_opens_beside_its_text() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        let server = server_with("The press prints four sheets.\n");
        subscribed(&mut app, &server);
        let anchor = presswork_api::Anchor {
            start: server.cursor(Position::new(17)).unwrap(),
            end: server.end_cursor(Position::new(21)).unwrap(),
            quote: "four".to_owned(),
        };
        let ticket = ticket_with(anchor, "Which?");
        send(
            &mut app,
            Message::Tickets(ticket_panel::Message::Loaded(Ok(vec![ticket.clone()]))),
        );
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        send(&mut app, Message::ShowPlan(PlanList::Yours));
        let assigned = your_tasks::Assigned {
            tasks: Vec::new(),
            lacks_tickets: false,
            tickets: vec![presswork_api::AssignedTicket {
                organization_id: uuid::Uuid::from_u128(1),
                organization_name: "Field Press".to_owned(),
                project_id: uuid::Uuid::from_u128(2),
                project_name: "Field Notes".to_owned(),
                path: "main.typ".to_owned(),
                ticket: ticket.clone(),
            }],
        };
        send(
            &mut app,
            Message::YourTasks(your_tasks::Message::Loaded(
                jiff::civil::date(2026, 12, 1),
                Ok(assigned),
            )),
        );

        send(
            &mut app,
            Message::YourTasks(your_tasks::Message::OpenTicket(ticket.id)),
        );

        assert_eq!(app.workspace, Workspace::Write);
        assert!(app.tickets.is_open());
        assert!(simulator(app.view()).find("Reply").is_ok());
    }

    #[test]
    fn a_notification_loads_the_comments_of_the_open_task_only() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        your_tasks_arrive(&mut app);
        let cover = cover_for_ann().task;
        send(
            &mut app,
            Message::YourTasks(your_tasks::Message::Open(cover.id)),
        );
        send(
            &mut app,
            Message::Tasks(task_list::Message::Loaded(Ok(vec![cover.clone()]))),
        );

        assert_eq!(app.refresh_task(cover.id).units(), 1);
        assert_eq!(app.refresh_task(uuid::Uuid::from_u128(99)).units(), 0);
        send(&mut app, Message::SelectWorkspace(Workspace::Write));
        assert_eq!(app.refresh_task(cover.id).units(), 0);
    }

    #[test]
    fn a_new_member_of_a_private_channel_shows_in_its_header() {
        let mut app = app();
        let mut receiver = open_with_chat(&mut app);
        drained(&mut receiver);
        send(&mut app, Message::Chat(chat_panel::Message::Toggle));
        let member = |id: u128, name: &str| presswork_api::Member {
            id: uuid::Uuid::from_u128(id),
            name: name.to_owned(),
        };
        let contracts = presswork_api::Channel {
            private: true,
            members: vec![member(1, "Ann")],
            ..chat_channel(PROOFS_CHANNEL, "contracts")
        };
        send(&mut app, Message::ChannelCreated(Ok(contracts.clone())));
        assert!(simulator(app.view()).find("Members: Ann").is_ok());

        send(
            &mut app,
            Message::ChannelGrown(Ok(presswork_api::Channel {
                members: vec![member(1, "Ann"), member(2, "Bob")],
                ..contracts
            })),
        );

        assert!(simulator(app.view()).find("Members: Ann, Bob").is_ok());
        send(
            &mut app,
            Message::MemberRemoved(PROOFS_CHANNEL, uuid::Uuid::from_u128(2), Ok(())),
        );
        assert!(simulator(app.view()).find("Members: Ann").is_ok());
        send(
            &mut app,
            Message::ChannelGrown(Err(server_dialog::Problem::Refused(
                "Each person must be a member of the organization.".to_owned(),
            ))),
        );
        assert!(
            simulator(app.view())
                .find("Each person must be a member of the organization.")
                .is_ok()
        );
    }

    fn open_with_chat(app: &mut App) -> futures::channel::mpsc::UnboundedReceiver<ClientMessage> {
        open_with_chat_at(app, "https://press.example.com")
    }

    fn open_with_chat_at(
        app: &mut App,
        server: &str,
    ) -> futures::channel::mpsc::UnboundedReceiver<ClientMessage> {
        signed_in_at(app, server);
        let project = uuid::Uuid::from_u128(2);
        let document = presswork_api::Document {
            id: SERVER_DOCUMENT,
            project_id: project,
            path: "main.typ".to_owned(),
        };
        let shelf = server_dialog::Shelf {
            organization: "Field Press".to_owned(),
            project: presswork_api::Project {
                id: project,
                organization_id: PRESS_ORGANIZATION,
                name: "Field Notes".to_owned(),
                draft: None,
            },
            documents: vec![document.clone()],
        };
        let listed = server_dialog::Listed {
            memberships: vec![presswork_api::Membership {
                organization_id: PRESS_ORGANIZATION,
                name: "Field Press".to_owned(),
                role: presswork_api::Role::Administrator,
                role_name: None,
                permissions: None,
            }],
            shelves: vec![shelf],
            me: None,
        };
        send(
            app,
            Message::Server(server_dialog::Message::Loaded(Ok(listed))),
        );
        send(
            app,
            Message::Server(server_dialog::Message::OpenProject(project)),
        );
        let (sender, receiver) = futures::channel::mpsc::unbounded();
        send(app, Message::Live(live_session::Event::Ready(sender)));
        send(app, Message::Live(live_session::Event::Connected(7)));
        receiver
    }

    #[test]
    fn the_chat_of_the_organization_opens_from_the_strip() {
        let mut app = app();
        let mut receiver = open_with_chat(&mut app);
        assert!(drained(&mut receiver).contains(&ClientMessage::Join {
            organization: PRESS_ORGANIZATION,
            channel: None,
        }));
        let message = presswork_api::live::ChatMessage {
            id: uuid::Uuid::from_u128(7),
            organization: PRESS_ORGANIZATION,
            author: uuid::Uuid::nil(),
            author_name: "Bob".to_owned(),
            text: "Are the proofs ready?".to_owned(),
            sent_at: jiff::Timestamp::UNIX_EPOCH,
            channel: GENERAL_CHANNEL,
            reply_to: None,
            replies: 0,
            file: None,
        };
        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS_ORGANIZATION,
                channel: GENERAL_CHANNEL,
                messages: vec![message],
            })),
        );

        click_in(&mut app, iced_test::selector::id(strip::CHAT));

        assert!(simulator(app.view()).find("Are the proofs ready?").is_ok());
    }

    #[test]
    fn the_chat_icon_has_a_mark_for_unread_messages_until_the_chat_opens() {
        let mut app = app();
        let unread = || iced_test::selector::id(strip::mark_id(strip::CHAT));
        let mut receiver = open_with_chat(&mut app);
        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Joined {
                unread: 37,
                organization: PRESS_ORGANIZATION,
                channel: GENERAL_CHANNEL,
                messages: Vec::new(),
            })),
        );
        drained(&mut receiver);
        assert!(simulator(app.view()).find(unread()).is_ok());

        send(&mut app, Message::Chat(chat_panel::Message::Toggle));

        assert!(drained(&mut receiver).contains(&ClientMessage::Read {
            organization: PRESS_ORGANIZATION,
            channel: GENERAL_CHANNEL,
        }));
        assert!(simulator(app.view()).find(unread()).is_err());
    }

    #[test]
    fn a_chat_message_without_a_connection_waits_in_the_queue() {
        let mut app = app();
        let mut receiver = open_with_chat(&mut app);
        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS_ORGANIZATION,
                channel: GENERAL_CHANNEL,
                messages: Vec::new(),
            })),
        );
        send(&mut app, Message::Chat(chat_panel::Message::Toggle));
        drained(&mut receiver);
        send(&mut app, Message::Live(live_session::Event::Disconnected));

        send(
            &mut app,
            Message::Chat(chat_panel::Message::Draft("Back soon.".to_owned())),
        );
        send(&mut app, Message::Chat(chat_panel::Message::Send));

        assert_eq!(drained(&mut receiver), [] as [ClientMessage; 0]);
        {
            let mut ui = simulator(app.view());
            assert!(ui.find("To send: 1").is_ok());
            assert!(ui.find("Back soon.").is_err());
        }
        assert_eq!(
            app.offline
                .next_waiting(app.live.as_ref().unwrap().connection())
                .map(|entry| entry.change.clone()),
            Some(offline_queue::Change::ChatMessage {
                channel: GENERAL_CHANNEL,
                text: "Back soon.".to_owned(),
                reply_to: None,
            })
        );
    }

    /// Opens the chat on a server, writes a text, and presses Send.
    fn say_at(server: &str, text: &str) -> App {
        let mut app = app();
        let _receiver = open_with_chat_at(&mut app, server);
        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS_ORGANIZATION,
                channel: GENERAL_CHANNEL,
                messages: Vec::new(),
            })),
        );
        send(&mut app, Message::Chat(chat_panel::Message::Toggle));
        send(
            &mut app,
            Message::Chat(chat_panel::Message::Draft(text.to_owned())),
        );
        let pressed = app.update(Message::Chat(chat_panel::Message::Send));
        for message in crate::testing::run_task(pressed) {
            send(&mut app, message);
        }
        app
    }

    #[test]
    fn send_in_the_chat_clears_the_field_after_the_server_has_the_text() {
        let said = serde_json::json!({
            "id": uuid::Uuid::from_u128(6),
            "organization": PRESS_ORGANIZATION,
            "author": uuid::Uuid::from_u128(8),
            "author_name": "Ann",
            "text": "Ready.",
            "sent_at": "2026-12-03T08:00:00Z",
            "channel": GENERAL_CHANNEL,
        });
        let route = format!("POST /api/v1/channels/{GENERAL_CHANNEL}/messages");
        let server =
            crate::testing::serve(vec![crate::testing::Route::json(&route, &said).status(201)]);

        let app = say_at(&server, "Ready.");

        let mut ui = simulator(app.view());
        assert!(ui.find("Ready.").is_err());
        assert!(ui.find("To send: 1").is_err());
    }

    #[test]
    fn a_refused_chat_message_stays_in_the_field_with_the_reason() {
        let refusal = serde_json::json!({
            "code": "invalid_request",
            "message": "The message answers a reply.",
        });
        let route = format!("POST /api/v1/channels/{GENERAL_CHANNEL}/messages");
        let server = crate::testing::serve(vec![
            crate::testing::Route::json(&route, &refusal).status(400),
        ]);

        let app = say_at(&server, "Ready.");

        let mut ui = simulator(app.view());
        assert!(ui.find("Ready.").is_ok());
        assert!(ui.find("The message answers a reply.").is_ok());
    }

    #[test]
    fn a_chat_message_without_an_answer_waits_in_the_queue() {
        let app = say_at("http://127.0.0.1:1", "Ready.");

        let mut ui = simulator(app.view());
        assert!(ui.find("Ready.").is_err());
        assert!(ui.find("To send: 1").is_ok());
    }

    #[test]
    fn reply_in_the_chat_opens_the_thread_and_back_closes_it() {
        let mut app = app();
        let mut receiver = open_with_chat(&mut app);
        drained(&mut receiver);
        let parent = uuid::Uuid::from_u128(7);
        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS_ORGANIZATION,
                channel: GENERAL_CHANNEL,
                messages: Vec::new(),
            })),
        );

        send(&mut app, Message::Chat(chat_panel::Message::Thread(parent)));
        let opened = drained(&mut receiver);
        send(&mut app, Message::Chat(chat_panel::Message::CloseThread));

        assert_eq!(
            opened,
            [ClientMessage::Thread {
                organization: PRESS_ORGANIZATION,
                message: parent,
            }]
        );
        assert!(
            app.live
                .as_ref()
                .and_then(LiveSession::chat)
                .is_some_and(|chat| chat.thread().is_none())
        );
    }

    fn field_notes_hit() -> presswork_api::SearchHit {
        presswork_api::SearchHit {
            work_id: uuid::Uuid::from_u128(10),
            edition_id: uuid::Uuid::from_u128(20),
            key: "field-notes".to_owned(),
            title: "Field Notes".to_owned(),
            page: 3,
            label: "iii".to_owned(),
            snippet: "The fine grain of the paper".to_owned(),
            standard: true,
        }
    }

    fn field_notes_work() -> presswork_api::Work {
        presswork_api::Work {
            id: uuid::Uuid::from_u128(10),
            organization_id: PRESS_ORGANIZATION,
            key: "field-notes".to_owned(),
            title: "Field Notes".to_owned(),
            creators: vec!["Gutenberg, Johannes".to_owned()],
            entry: String::new(),
            editions: vec![presswork_api::Edition {
                id: uuid::Uuid::from_u128(20),
                year: Some(1455),
                publisher: String::new(),
                language: String::new(),
                translators: Vec::new(),
                standard: true,
                corrections: Vec::new(),
                file: None,
            }],
        }
    }

    #[test]
    fn the_research_workspace_shows_the_library_of_the_organization() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);

        send(&mut app, Message::SelectWorkspace(Workspace::Research));

        assert!(simulator(app.view()).find("Library · Field Press").is_ok());
    }

    #[test]
    fn the_settings_start_and_stop_the_animations() {
        let mut app = app();
        assert!(!app.appearance.motion());

        send(&mut app, Message::MenuItem(menu::Item::Motion));
        assert!(app.appearance.motion());

        send(&mut app, Message::MenuItem(menu::Item::Motion));
        assert!(!app.appearance.motion());
    }

    #[test]
    fn escape_closes_the_reader_of_the_library() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Research));
        send(
            &mut app,
            Message::Library(library_view::Message::Loaded(Ok(vec![field_notes_work()]))),
        );
        let edition = uuid::Uuid::from_u128(20);
        send(
            &mut app,
            Message::Library(library_view::Message::Read(edition, None)),
        );
        assert!(crate::testing::waits(app.view()));

        let escape = app.escape();
        for message in crate::testing::run_task(escape) {
            send(&mut app, message);
        }

        assert!(simulator(app.view()).find("Library · Field Press").is_ok());
    }

    const FIELD_NOTES: uuid::Uuid = uuid::Uuid::from_u128(20);

    fn with_library(works: Vec<presswork_api::Work>) -> App {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Research));
        send(
            &mut app,
            Message::Library(library_view::Message::Loaded(Ok(works))),
        );
        app
    }

    fn notice_about(edition: uuid::Uuid) -> presswork_api::Notification {
        presswork_api::Notification {
            id: uuid::Uuid::from_u128(95),
            kind: presswork_api::NotificationKind::Replied,
            ticket_id: uuid::Uuid::nil(),
            document_id: uuid::Uuid::nil(),
            project_id: uuid::Uuid::nil(),
            path: String::new(),
            quote: "Good paper".to_owned(),
            actor_id: None,
            actor_name: "Dev Rao".to_owned(),
            excerpt: "It is dry.".to_owned(),
            created_at: jiff::Timestamp::UNIX_EPOCH,
            read: false,
            chat: None,
            task: None,
            proof: None,
            annotation: Some(presswork_api::AnnotationNotice {
                organization: PRESS_ORGANIZATION,
                work: uuid::Uuid::from_u128(10),
                edition,
                annotation: uuid::Uuid::from_u128(40),
                title: "Field Notes".to_owned(),
                page: 3,
            }),
            permission: None,
        }
    }

    #[test]
    fn a_notice_about_a_note_opens_its_source() {
        let mut app = with_library(vec![field_notes_work()]);
        send(&mut app, Message::SelectWorkspace(Workspace::Write));

        let _ = app.open_notification(&notice_about(FIELD_NOTES));

        assert_eq!(app.workspace, Workspace::Research);
        let place = app.library.as_ref().and_then(LibraryView::reading_place);
        assert_eq!(place.map(|(edition, _)| edition), Some(FIELD_NOTES));
    }

    #[test]
    fn a_notice_about_a_source_that_is_not_there_gives_a_message() {
        let mut app = with_library(vec![field_notes_work()]);

        let open = app.open_notification(&notice_about(uuid::Uuid::from_u128(21)));
        for message in crate::testing::run_task(open) {
            send(&mut app, message);
        }

        let words = "This source is not in the library now.";
        assert!(simulator(app.view()).find(words).is_ok());
    }

    #[test]
    fn a_file_opens_at_the_page_that_the_person_read_last() {
        let mut app = with_library(vec![field_notes_work()]);
        app.beside.reading.keep(FIELD_NOTES, 7);

        let read = |page| library_view::Message::Read(FIELD_NOTES, page);

        assert!(matches!(
            app.with_last_page(read(None)),
            library_view::Message::Read(_, Some(7))
        ));
        assert!(matches!(
            app.with_last_page(read(Some(2))),
            library_view::Message::Read(_, Some(2))
        ));
    }

    #[test]
    fn a_change_by_another_member_gets_the_notes_of_the_open_file_again() {
        let mut app = with_library(vec![field_notes_work()]);
        let changed = |edition| {
            Message::Live(live_session::Event::Received(
                ServerMessage::AnnotationsChanged { edition },
            ))
        };
        let read = library_view::Message::Read(FIELD_NOTES, None);
        send(&mut app, Message::Library(read));

        let other = app.update(changed(uuid::Uuid::from_u128(21)));
        assert_eq!(crate::testing::run_task(other).len(), 0);
        let same = crate::testing::run_task(app.update(changed(FIELD_NOTES)));

        assert!(same.iter().any(|message| matches!(
            message,
            Message::Library(library_view::Message::Reader(
                FIELD_NOTES,
                pdf_view::Message::Notes(_)
            ))
        )));
    }

    #[test]
    fn a_page_of_the_reader_goes_into_the_document_as_a_citation() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        subscribed(&mut app, &server_with("Paper matters."));
        send(&mut app, Message::SelectWorkspace(Workspace::Research));
        send(
            &mut app,
            Message::Library(library_view::Message::Loaded(Ok(vec![field_notes_work()]))),
        );
        let edition = uuid::Uuid::from_u128(20);
        send(
            &mut app,
            Message::Library(library_view::Message::Read(edition, Some(3))),
        );

        send(
            &mut app,
            Message::Library(library_view::Message::Reader(
                edition,
                pdf_view::Message::Cite,
            )),
        );

        assert_eq!(app.workspace, Workspace::Write);
        assert!(text_of(&app).contains("@field-notes[p. 3]"));
    }

    #[test]
    fn a_citation_needs_a_server_document() {
        let mut app = app();
        let before = text_of(&app);

        let _ = app.cite("@field-notes");

        assert_eq!(text_of(&app), before);
        assert!(app.notice.is_some());
    }

    fn cited_in(folder: &tempfile::TempDir, file: &str) -> App {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        open(&mut app, folder);
        open_file(&mut app, file);
        cite_field_notes(&mut app);
        app
    }

    fn cite_field_notes(app: &mut App) {
        send(app, Message::SelectWorkspace(Workspace::Research));
        send(
            app,
            Message::Library(library_view::Message::Loaded(Ok(vec![field_notes_work()]))),
        );
        send(
            app,
            Message::Library(library_view::Message::Cite(field_notes_hit())),
        );
    }

    fn titled(main: &str) -> tempfile::TempDir {
        project_folder(&[
            ("presswork.toml", "[project]\nname = \"Field Notes\"\n"),
            ("main.typ", main),
            (
                "refs.bib",
                "@book{plato, title={Republic}, author={Plato}, year={1900}}\n",
            ),
        ])
    }

    #[test]
    fn cite_in_a_local_project_makes_the_bibliography_file() {
        let folder = titled("Paper matters.");

        let mut app = cited_in(&folder, "main.typ");

        assert_eq!(app.workspace, Workspace::Write);
        assert_eq!(
            text_of(&app),
            "@field-notes[p. iii]Paper matters.\n#bibliography(\"library.yml\")\n"
        );
        assert!(disk_text(&folder, "library.yml").starts_with("field-notes:\n"));
        assert_eq!(app.cursor().offset(), "@field-notes[p. iii]".len());
        assert_eq!(app.notice, None);
        assert!(
            app.project
                .as_ref()
                .unwrap()
                .files()
                .contains(&PathBuf::from("library.yml"))
        );
        app.compile_now();
        assert_eq!(error_count(&app), 0);

        cite_field_notes(&mut app);
        assert_eq!(text_of(&app).matches("#bibliography").count(), 1);
    }

    #[test]
    fn cite_adds_the_library_to_the_bibliography_call_of_the_project() {
        let folder = titled("Paper matters.\n#bibliography(\"refs.bib\", title: none)\n@plato\n");

        let mut app = cited_in(&folder, "main.typ");

        assert_eq!(
            text_of(&app),
            "@field-notes[p. iii]Paper matters.\n#bibliography((\"refs.bib\", \"library.yml\"), title: none)\n@plato\n"
        );
        app.compile_now();
        assert_eq!(error_count(&app), 0);
    }

    #[test]
    fn cite_in_a_chapter_changes_the_bibliography_call_in_another_file() {
        let folder = chaptered();
        let main = format!("{CHAPTERED_MAIN}#include \"back.typ\"\n");
        fs::write(folder.path().join("main.typ"), &main).unwrap();
        fs::write(
            folder.path().join("back.typ"),
            "#bibliography((\"refs.bib\",))",
        )
        .unwrap();

        let app = cited_in(&folder, "chapters/one.typ");

        assert_eq!(text_of(&app), format!("@field-notes[p. iii]{CHAPTER}"));
        assert_eq!(disk_text(&folder, "main.typ"), main);
        assert_eq!(
            disk_text(&folder, "back.typ"),
            "#bibliography((\"refs.bib\", \"library.yml\",))"
        );
    }

    #[test]
    fn cite_in_a_chapter_adds_the_bibliography_to_the_main_file() {
        let folder = chaptered();

        let mut app = cited_in(&folder, "chapters/one.typ");

        assert_eq!(text_of(&app), format!("@field-notes[p. iii]{CHAPTER}"));
        open_file(&mut app, "main.typ");
        assert_eq!(
            text_of(&app),
            format!("{CHAPTERED_MAIN}\n#bibliography(\"library.yml\")\n")
        );
        app.compile_now();
        assert_eq!(error_count(&app), 0);
    }

    #[test]
    fn cite_keeps_the_other_entries_and_changes_its_own_entry() {
        let folder = titled("Paper matters.");
        let other = "# Mine\nplato:\n  type: Book\n  title: Republic\n";
        fs::write(
            folder.path().join("library.yml"),
            format!("{other}field-notes:\n  type: Book\n  title: Old notes\n"),
        )
        .unwrap();

        let app = cited_in(&folder, "main.typ");

        let library = disk_text(&folder, "library.yml");
        assert!(library.starts_with(other), "{library}");
        assert!(library.contains("title: Field Notes"), "{library}");
        assert!(!library.contains("Old notes"), "{library}");
        assert_eq!(app.notice, None);
    }

    #[test]
    fn cite_changes_nothing_if_presswork_cannot_read_the_bibliography_file() {
        let folder = titled("Paper matters.");
        fs::write(folder.path().join("library.yml"), "- not a library\n").unwrap();

        let app = cited_in(&folder, "main.typ");

        assert_eq!(text_of(&app), "Paper matters.");
        assert_eq!(disk_text(&folder, "library.yml"), "- not a library\n");
        assert!(app.notice.is_some());
    }

    #[test]
    fn cite_tells_a_person_to_change_a_bibliography_call_with_code() {
        let main = "#let files = \"refs.bib\"\n#bibliography(files)\n";
        let folder = titled(main);

        let app = cited_in(&folder, "main.typ");

        assert_eq!(text_of(&app), format!("@field-notes[p. iii]{main}"));
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.contains("main.typ"))
        );
        assert!(folder.path().join("library.yml").is_file());
    }

    #[test]
    fn cite_changes_an_open_bibliography_file_in_its_editor() {
        let folder = titled("Paper matters.");
        fs::write(folder.path().join("library.yml"), "# Mine\n").unwrap();
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        open(&mut app, &folder);
        open_file(&mut app, "library.yml");
        send(&mut app, insert("# New\n"));
        open_file(&mut app, "main.typ");

        cite_field_notes(&mut app);

        assert_eq!(disk_text(&folder, "library.yml"), "# Mine\n");
        open_file(&mut app, "library.yml");
        assert!(text_of(&app).starts_with("# New\n# Mine\nfield-notes:\n"));
        cite_field_notes(&mut app);
        assert!(app.notice.is_some());
        assert!(!text_of(&app).contains('@'));
    }

    #[test]
    fn cite_puts_the_citation_and_the_bibliography_into_the_document() {
        let mut app = app();
        let mut receiver = open_with_chat(&mut app);
        subscribed(&mut app, &server_with("Paper matters."));
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::Move {
                motion: presswork_editor::Motion::DocumentEnd,
                extend: false,
            }),
        );
        send(&mut app, Message::SelectWorkspace(Workspace::Research));
        let _ = drained(&mut receiver);

        send(
            &mut app,
            Message::Library(library_view::Message::Cite(field_notes_hit())),
        );

        assert_eq!(app.workspace, Workspace::Write);
        assert_eq!(
            app.editor.document().buffer().to_string(),
            "Paper matters.@field-notes[p. iii]\n#bibliography(\"library.yml\")\n"
        );
        assert!(
            drained(&mut receiver)
                .iter()
                .any(|message| matches!(message, ClientMessage::Updates { .. }))
        );

        send(
            &mut app,
            Message::Library(library_view::Message::Cite(field_notes_hit())),
        );
        assert_eq!(
            app.editor
                .document()
                .buffer()
                .to_string()
                .matches("#bibliography")
                .count(),
            1
        );
    }

    #[test]
    fn the_works_of_the_library_become_the_bibliography_of_the_document() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        subscribed(
            &mut app,
            &server_with(
                "#set page(width: 200pt, height: auto)\n\
                 See @field-notes[p. 3].\n\
                 #bibliography(\"library.yml\")\n",
            ),
        );

        send(
            &mut app,
            Message::Library(library_view::Message::Loaded(Ok(vec![field_notes_work()]))),
        );
        app.compile_now();

        let errors: Vec<&str> = app
            .compiled
            .as_ref()
            .unwrap()
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert_eq!(errors, Vec::<&str>::new());
        assert_eq!(app.preview.page_count(), 1);
    }

    #[test]
    fn a_live_change_of_a_work_reaches_the_library_and_the_bibliography() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        subscribed(
            &mut app,
            &server_with(
                "#set page(width: 200pt, height: auto)\n\
                 See @field-notes[p. 3].\n\
                 #bibliography(\"library.yml\")\n",
            ),
        );
        send(
            &mut app,
            Message::Library(library_view::Message::Loaded(Ok(Vec::new()))),
        );

        send(
            &mut app,
            Message::Live(live_session::Event::Received(ServerMessage::WorkChanged {
                work: Box::new(field_notes_work()),
            })),
        );
        app.compile_now();

        assert_eq!(app.library.as_ref().unwrap().works().unwrap().len(), 1);
        let errors = app
            .compiled
            .as_ref()
            .unwrap()
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .count();
        assert_eq!(errors, 0);
    }

    #[test]
    fn the_plan_workspace_shows_the_tasks_of_the_server_project() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);

        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        assert!(
            simulator(app.view())
                .find(crate::testing::title("Field Notes"))
                .is_ok()
        );
        assert!(crate::testing::waits(app.view()));
        let task = presswork_api::Task {
            id: uuid::Uuid::from_u128(5),
            project_id: uuid::Uuid::from_u128(2),
            title: "Proof the cover".to_owned(),
            description: String::new(),
            state: presswork_api::TaskState::ToDo,
            assignee_id: None,
            due_date: None,
            created_by: None,
            created_at: jiff::Timestamp::UNIX_EPOCH,
            updated_at: jiff::Timestamp::UNIX_EPOCH,
            number: 7,
            comment_count: 0,
            checklist: Some(Vec::new()),
        };
        send(
            &mut app,
            Message::Tasks(task_list::Message::Loaded(Ok(vec![task]))),
        );

        assert!(simulator(app.view()).find("Proof the cover").is_ok());
    }

    #[test]
    fn the_publish_workspace_makes_proof_links_for_a_server_document() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);

        send(&mut app, Message::SelectWorkspace(Workspace::Publish));
        assert!(simulator(app.view()).find("Proof links").is_ok());
        send(
            &mut app,
            Message::Proofs(proofs_view::Message::Loaded(Ok(Vec::new()))),
        );
        assert!(
            simulator(app.view())
                .find("This project has no proof links.")
                .is_ok()
        );

        let notice = presswork_api::ProofNotice {
            project_name: "Spring List".to_owned(),
            proof: uuid::Uuid::from_u128(70),
            title: "First proof".to_owned(),
            page: 2,
        };
        assert!(simulator(app.view()).find("Make a link").is_ok());
        let _ = app.open_proof(uuid::Uuid::from_u128(99), &notice);
        assert_eq!(app.workspace, Workspace::Publish);
        assert!(simulator(app.view()).find("Make a link").is_err());
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));
        assert!(simulator(app.view()).find("Make a link").is_ok());

        let folder = book();
        open(&mut app, &folder);
        assert!(app.proofs.is_none());
    }

    fn proof_notice() -> presswork_api::ProofNotice {
        presswork_api::ProofNotice {
            project_name: "Spring List".to_owned(),
            proof: uuid::Uuid::from_u128(70),
            title: "First proof".to_owned(),
            page: 2,
        }
    }

    #[test]
    fn a_server_project_shows_the_export_and_the_proof_links() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        let folder = book();
        app.project = Some(Project::open(folder.path()).unwrap());

        publish(&mut app);

        assert!(simulator(app.view()).find("main.pdf").is_ok());
        assert!(simulator(app.view()).find("Make a link").is_ok());
        publish(&mut app);
        assert!(app.proofs.is_some());
    }

    #[test]
    fn a_proof_from_the_inbox_shows_below_the_export_of_a_local_project() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        let folder = book();
        open(&mut app, &folder);
        assert!(app.proofs.is_none());

        let _ = app.open_proof(uuid::Uuid::from_u128(99), &proof_notice());

        assert!(simulator(app.view()).find("main.pdf").is_ok());
        let name = "Proof links of Spring List";
        assert!(simulator(app.view()).find(name).is_ok());
        assert!(simulator(app.view()).find("Make a link").is_err());
        publish(&mut app);
        assert!(app.proofs.is_none());
        assert!(simulator(app.view()).find("main.pdf").is_ok());
    }

    #[test]
    fn a_proof_without_an_open_project_shows_no_export() {
        let mut app = app();
        signed_in(&mut app);

        let _ = app.open_proof(uuid::Uuid::from_u128(99), &proof_notice());

        let name = crate::testing::title("Spring List");
        assert!(simulator(app.view()).find(name).is_ok());
        assert!(simulator(app.view()).find("Add profile").is_err());
    }

    #[test]
    fn a_local_project_takes_the_place_of_the_server_document_but_keeps_the_chat() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        let folder = book();

        open(&mut app, &folder);

        let live = app.live.as_ref().unwrap();
        assert!(live.document().is_none());
        assert!(live.chat().is_some());
        assert!(app.tasks.is_none());
        assert!(app.library.is_none());
        assert!(simulator(app.view()).find("main.typ").is_ok());
    }

    #[test]
    fn the_chat_and_the_log_panel_do_not_open_together() {
        let mut app = app();
        let _receiver = open_with_chat(&mut app);
        send(&mut app, Message::Chat(chat_panel::Message::Toggle));

        send(&mut app, Message::Logs(log_panel::Message::Toggle));
        assert!(!app.chat.is_open());

        send(&mut app, Message::Chat(chat_panel::Message::Toggle));
        assert!(app.chat.is_open());
        assert!(!app.logs.is_open());
    }

    #[test]
    fn a_lost_connection_shows_offline() {
        let mut app = app();
        let _receiver = open_server_document(&mut app);

        send(&mut app, Message::Live(live_session::Event::Disconnected));

        assert!(sized(app.view(), 1280.0).find("Offline").is_ok());
    }

    const UNSAVED_QUESTION: &str = "Save the changes to main.typ?";

    fn changed_book(app: &mut App) -> tempfile::TempDir {
        let folder = book();
        open(app, &folder);
        send(app, insert("x"));
        folder
    }

    fn control_key(letter: char) -> Message {
        let pressed = keyboard::Key::Character(letter.to_string().into());
        Message::Key(keyboard::Event::KeyPressed {
            key: pressed.clone(),
            modified_key: pressed,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::COMMAND,
            text: None,
            repeat: false,
        })
    }

    fn close_main(app: &mut App) {
        let main = app.main_window;
        send(app, Message::Window(main, chrome::Action::Close));
    }

    #[test]
    fn closing_with_changes_that_are_not_saved_asks_first() {
        let mut app = app();
        let _folder = changed_book(&mut app);

        close_main(&mut app);

        assert!(simulator(app.view()).find(UNSAVED_QUESTION).is_ok());
    }

    #[test]
    fn closing_without_changes_does_not_ask() {
        let folder = book();
        let mut app = app();
        open(&mut app, &folder);

        close_main(&mut app);

        assert!(simulator(app.view()).find(UNSAVED_QUESTION).is_err());
    }

    #[test]
    fn quit_and_control_q_ask_when_there_are_changes() {
        for message in [Message::MenuItem(menu::Item::Quit), control_key('q')] {
            let mut app = app();
            let _folder = changed_book(&mut app);

            send(&mut app, message);

            assert!(simulator(app.view()).find(UNSAVED_QUESTION).is_ok());
        }
    }

    #[test]
    fn cancel_keeps_presswork_open_with_the_changes() {
        let mut app = app();
        let _folder = changed_book(&mut app);
        close_main(&mut app);

        send(&mut app, Message::Unsaved(unsaved::Answer::Cancel));

        assert!(simulator(app.view()).find(UNSAVED_QUESTION).is_err());
        assert!(!app.is_saved());
        assert!(app.editor.document().buffer().to_string().starts_with('x'));
    }

    #[test]
    fn a_question_hides_the_open_form_until_its_answer() {
        const FORM: &str = "Light or dark";
        let mut app = app();
        let _folder = changed_book(&mut app);
        send(&mut app, Message::MenuItem(menu::Item::Settings));

        close_main(&mut app);
        assert!(simulator(app.view()).find(UNSAVED_QUESTION).is_ok());
        assert!(simulator(app.view()).find(FORM).is_err());
        send(&mut app, Message::Escape);

        assert!(simulator(app.view()).find(UNSAVED_QUESTION).is_err());
        assert!(simulator(app.view()).find(FORM).is_ok());
    }

    #[test]
    fn save_in_the_dialog_saves_the_file() {
        let mut app = app();
        let folder = changed_book(&mut app);
        close_main(&mut app);

        send(&mut app, Message::Unsaved(unsaved::Answer::Save));

        assert!(app.is_saved());
        let text = fs::read_to_string(folder.path().join("main.typ")).unwrap();
        assert_eq!(text, "x= Book");
    }

    #[test]
    fn do_not_save_leaves_the_file_as_it_was() {
        let mut app = app();
        let folder = changed_book(&mut app);
        close_main(&mut app);

        send(&mut app, Message::Unsaved(unsaved::Answer::Discard));

        let text = fs::read_to_string(folder.path().join("main.typ")).unwrap();
        assert_eq!(text, "= Book");
    }

    #[test]
    fn a_failed_save_keeps_presswork_open_and_shows_the_problem() {
        let mut app = app();
        let folder = changed_book(&mut app);
        close_main(&mut app);
        app.recovery.settle();
        fs::remove_dir_all(folder.path()).unwrap();

        send(&mut app, Message::Unsaved(unsaved::Answer::Save));

        assert!(!app.is_saved());
        let mut ui = simulator(app.view());
        assert!(ui.find(UNSAVED_QUESTION).is_err());
        assert!(app.notice.is_some());
    }

    #[test]
    fn the_editor_ignores_typing_while_the_dialog_is_open() {
        let mut app = app();
        let _folder = changed_book(&mut app);
        close_main(&mut app);

        send(&mut app, insert("y"));

        assert!(app.editor.document().buffer().to_string().starts_with("x="));
    }

    #[test]
    fn the_preview_window_closes_without_a_question() {
        let mut app = app();
        let _folder = changed_book(&mut app);
        let preview = detach(&mut app);

        send(&mut app, Message::Window(preview, chrome::Action::Close));

        assert!(simulator(app.view()).find(UNSAVED_QUESTION).is_err());
    }

    #[test]
    fn only_a_window_without_system_buttons_shows_window_buttons() {
        let app = app();
        let mut ui = simulator(app.view());

        let found = ui.find(iced_test::selector::id("window-close")).is_ok();

        assert_eq!(found, Controls::CURRENT == Controls::Custom);
    }
}
