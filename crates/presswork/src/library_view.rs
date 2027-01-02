use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use iced::alignment::Vertical;
use iced::widget::{
    Column, button, column, container, mouse_area, opaque, operation, responsive, row, rule, space,
    stack,
};
use iced::{Element, Fill, Size, Task, padding, window};
use presswork_api::{AnnotationNotice, Edition, LabelStyle, NewWork, SearchHit, Work};
use presswork_client::ClientError;
use presswork_language::Dictionaries;
use presswork_library::{Identifier, Import, ImportFormat, import, propose_key};
use presswork_typst::QuotedText;
use presswork_ui::entrance::{Ground, entrance};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::island::{island, panel};
use presswork_ui::line::line;
use presswork_ui::page::Page;
use presswork_ui::skeleton::skeleton;
use presswork_ui::status::status;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{small_button, small_field, text};
use presswork_ui::{font, font_size, size, space as gap};
use rfd::AsyncFileDialog;
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::library_details;
use crate::library_forms::{Draft, LOOKUP_INPUT, Lookup, PageForm};
pub(crate) use crate::library_forms::{PickedFile, Target};
use crate::library_keys::{Key, keys};
use crate::library_list::{self, LIST, Sort, WorkList, clipped, hint, icon_button, readable};
use crate::newest::Newest;
use crate::pdf_view::{self, Insertion, PdfView, Spot};
use crate::proofreading::Revisions;
use crate::quotation_view::{self, Quotations};
use crate::quote_marks::{self, QuoteMarks};
use crate::server_dialog::{Connection, Problem, problem, problem_text};
use crate::system_dialog;

pub(crate) const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
const SHOWN_KEYS: usize = 10;
const SIDE_BY_SIDE: f32 = 720.0;
const LIST_SHARE: f32 = 0.38;
const SMALLEST_LIST: f32 = 300.0;
const LARGEST_LIST: f32 = 440.0;
const FORM_WIDTH: f32 = 520.0;
const FILTER_INPUT: &str = "library-filter-input";
pub(crate) const SEARCH_INPUT: &str = "library-search-input";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 86] = [
    "library-all-quotations",
    "library-title",
    "library-add-source",
    "library-add",
    "library-lookup",
    "library-import",
    "library-sort",
    "library-sort-title",
    "library-sort-creator",
    "library-sort-year",
    "library-works",
    "library-find-pages",
    "library-filter",
    "library-count",
    "library-no-match",
    "library-filter-pages",
    "library-pages-hint",
    "library-searching",
    "library-search-placeholder",
    "library-search",
    "library-no-hits",
    "library-hit-page",
    "library-show-work",
    "library-cite",
    "library-other-edition",
    "library-try-again",
    "library-empty",
    "library-dismiss",
    "library-select-hint",
    "library-back",
    "library-has-file",
    "library-cite-work",
    "library-read",
    "library-copy-key",
    "library-editions",
    "library-edition-plain",
    "library-lookup-title",
    "library-lookup-placeholder",
    "library-lookup-note",
    "library-lookup-add",
    "library-lookup-wait",
    "library-lookup-invalid",
    "library-lookup-missing",
    "library-lookup-failed",
    "library-importing",
    "library-imported",
    "library-import-problem",
    "library-import-unread",
    "library-add-edition",
    "library-add-file",
    "library-standard",
    "library-make-standard",
    "library-translators",
    "library-pages",
    "library-page-count",
    "library-reading",
    "library-recognizing",
    "library-failed",
    "library-no-file",
    "library-page-numbers",
    "library-page-map-title",
    "library-page-map-empty",
    "library-page-map-save",
    "library-correction",
    "library-correction-page",
    "library-correction-start",
    "library-correction-add",
    "library-correction-remove",
    "library-style-arabic",
    "library-style-lower-roman",
    "library-style-upper-roman",
    "library-form-title",
    "library-form-creators",
    "library-form-creators-example",
    "library-form-year",
    "library-form-publisher",
    "library-form-language",
    "library-form-translators",
    "library-form-translators-example",
    "library-form-key",
    "library-form-new-edition",
    "library-form-new-work",
    "library-form-add",
    "library-form-cancel",
    "library-uploading",
    "library-too-large",
];

#[derive(Debug, Clone, Default)]
pub(crate) struct Imported {
    pub(crate) added: Vec<Work>,
    pub(crate) skipped: usize,
    pub(crate) unread: Vec<String>,
    pub(crate) problem: Option<Problem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Part {
    #[default]
    Works,
    Pages,
    Quotations,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Menu {
    Add,
    Sort,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Vec<Work>, Problem>),
    Reload,
    Filter(String),
    Type(String),
    Sort(Sort),
    Scrolled(f32, f32),
    Select(Uuid),
    Step(Uuid),
    Back,
    Show(Part),
    Menu(Menu),
    CloseMenu,
    CopyKey(String),
    Dismiss,
    SearchPages,
    Query(String),
    Search,
    Found(Result<Vec<SearchHit>, Problem>),
    Pick(Target),
    Picked(Target, Option<PickedFile>),
    Title(String),
    Creators(String),
    Key(String),
    Year(String),
    Publisher(String),
    Language(String),
    Translators(String),
    Upload,
    Created(Result<Work, Problem>),
    EditionAdded(Result<Edition, Problem>),
    Uploaded(Result<Work, Problem>),
    MakeStandard(Uuid),
    Changed(Result<Work, Problem>),
    EditPageMap(Uuid),
    CorrectionPage(String),
    CorrectionStart(String),
    CorrectionStyle(LabelStyle),
    AddCorrection,
    RemoveCorrection(usize),
    SavePageMap,
    PageMapSaved(Result<Work, Problem>),
    Cancel,
    Cite(SearchHit),
    CiteWork(String),
    Read(Uuid, Option<u32>),
    /// A notice of the inbox is about a source that is not in the library.
    Gone,
    Reader(Uuid, pdf_view::Message),
    Quotations(quotation_view::Message),
    Quotes(quote_marks::Message),
    PickImport,
    ImportRead(Option<Result<Import, String>>),
    Imported(Imported),
    OpenLookup,
    LookupText(String),
    LookUp,
    LookedUp(Result<Box<NewWork>, LookupProblem>),
}

impl Message {
    /// The dialog of the operating system that this message opens above `window`.
    pub(crate) fn dialog(&self, window: window::Id) -> Task<Self> {
        match self {
            Self::Pick(target) => pick(window, *target),
            Self::PickImport => pick_import(window),
            _ => Task::none(),
        }
    }

    fn closes_menu(&self) -> bool {
        matches!(
            self,
            Self::CloseMenu
                | Self::Sort(_)
                | Self::Show(_)
                | Self::Select(_)
                | Self::Pick(_)
                | Self::PickImport
                | Self::OpenLookup
                | Self::Read(..)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LookupProblem {
    Invalid,
    Missing,
    Failed,
}

#[derive(Debug, Clone)]
enum Trouble {
    Server(Problem),
    TooLarge,
    Import(String),
    Lookup(LookupProblem),
}

#[derive(Debug)]
pub(crate) struct LibraryView {
    organization: Uuid,
    name: String,
    works: Option<Vec<Work>>,
    loads: Newest,
    list: WorkList,
    selected: Option<Uuid>,
    opened: bool,
    part: Part,
    menu: Option<Menu>,
    query: String,
    searching: bool,
    searches: Newest,
    hits: Option<Vec<SearchHit>>,
    quotations: Quotations,
    quotes: QuoteMarks,
    draft: Option<Draft>,
    page_form: Option<PageForm>,
    lookup: Option<Lookup>,
    importing: bool,
    imported: Option<(usize, usize)>,
    unread: Vec<String>,
    trouble: Option<Trouble>,
    reader: Option<PdfView>,
    /// A notice of the inbox that waits for the list of the works.
    notice: Option<AnnotationNotice>,
}

impl LibraryView {
    pub(crate) fn new(organization: Uuid, name: String) -> Self {
        Self {
            organization,
            name,
            works: None,
            loads: Newest::default(),
            list: WorkList::default(),
            selected: None,
            opened: false,
            part: Part::default(),
            menu: None,
            query: String::new(),
            searching: false,
            searches: Newest::default(),
            hits: None,
            quotations: Quotations::default(),
            quotes: QuoteMarks::default(),
            draft: None,
            page_form: None,
            lookup: None,
            importing: false,
            imported: None,
            unread: Vec::new(),
            trouble: None,
            reader: None,
            notice: None,
        }
    }

    fn form_is_open(&self) -> bool {
        self.draft.is_some() || self.page_form.is_some() || self.lookup.is_some()
    }

    fn free(&self) -> bool {
        !self.form_is_open() && !self.importing
    }

    pub(crate) fn organization(&self) -> Uuid {
        self.organization
    }

    pub(crate) fn works(&self) -> Option<&[Work]> {
        self.works.as_deref()
    }

    pub(crate) fn quotations(&self) -> &Quotations {
        &self.quotations
    }

    pub(crate) fn shows_quotations(&self) -> bool {
        self.part == Part::Quotations && self.works.is_some()
    }

    pub(crate) fn quotes(&self) -> &QuoteMarks {
        &self.quotes
    }

    pub(crate) fn forget_quotes(&mut self) {
        self.quotes.forget();
    }

    pub(crate) fn place_quotes(&mut self, quotations: Vec<QuotedText>, revisions: Revisions) {
        let quotations = self.of_known_works(quotations);
        self.quotes.place(quotations, revisions);
    }

    pub(crate) fn ask_quotes(&mut self) -> Task<Message> {
        self.quotes.ask_soon().map(Message::Quotes)
    }

    fn of_known_works(&self, mut quotations: Vec<QuotedText>) -> Vec<QuotedText> {
        quotations.retain(|quotation| {
            self.known_works()
                .iter()
                .any(|work| work.key == quotation.key)
        });
        quotations
    }

    pub(crate) fn check_quotations(
        &mut self,
        quotations: Vec<QuotedText>,
        again: bool,
        connection: &Connection,
    ) -> Task<Message> {
        let quotations = self.of_known_works(quotations);
        if !again && self.quotations.has(&quotations) {
            return Task::none();
        }
        self.trouble = None;
        self.quotations
            .check(quotations, self.organization, connection)
            .map(Message::Quotations)
    }

    fn quotation_message(&mut self, message: quotation_view::Message) {
        self.opened |= matches!(message, quotation_view::Message::Select(_));
        if let Some(problem) = self.quotations.update(message) {
            self.trouble = Some(Trouble::Server(problem));
        }
    }

    fn known_works(&self) -> &[Work] {
        self.works.as_deref().unwrap_or_default()
    }

    pub(crate) fn has_works(&self) -> bool {
        !self.known_works().is_empty()
    }

    /// Returns `true` if the library has works, or can still get them.
    fn can_have_works(&self) -> bool {
        self.works
            .as_ref()
            .map_or(self.trouble.is_none(), |works| !works.is_empty())
    }

    fn selected_work(&self) -> Option<&Work> {
        let selected = self.selected?;
        self.known_works().iter().find(|work| work.id == selected)
    }

    #[cfg(test)]
    pub(crate) fn proposal(&self) -> Option<NewWork> {
        self.draft.as_ref()?.new_work()
    }

    #[cfg(test)]
    pub(crate) fn edition_proposal(&self) -> Option<presswork_api::NewEdition> {
        self.draft.as_ref()?.new_edition()
    }

    pub(crate) fn load(&mut self, connection: &Connection) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        let organization = self.organization;
        self.loads.only(Task::perform(
            async move { api.works(&token, organization).await.map_err(problem) },
            Message::Loaded,
        ))
    }

    pub(crate) fn changed(&mut self, work: Work) -> bool {
        if work.organization_id != self.organization {
            return false;
        }
        self.keep(work);
        true
    }

    pub(crate) fn update(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        if message.closes_menu() {
            self.menu = None;
        }
        match message {
            Message::Loaded(Ok(works)) => {
                if self.works.replace(works).is_none() {
                    self.trouble = None;
                }
                self.arrange();
                return self.follow_notice(connection);
            }
            Message::Loaded(Err(problem)) | Message::Changed(Err(problem)) => {
                self.trouble = Some(Trouble::Server(problem));
            }
            Message::Reload => {
                self.trouble = None;
                return self.load(connection);
            }
            Message::Query(_) | Message::Search | Message::SearchPages | Message::Found(_) => {
                return self.search_message(message, connection);
            }
            Message::Picked(target, Some(file)) => {
                self.take(target, file);
                if matches!(target, Target::File(_)) {
                    return self.send_file(connection);
                }
            }
            Message::Pick(_)
            | Message::PickImport
            | Message::Picked(_, None)
            | Message::ImportRead(None)
            | Message::Gone
            | Message::Cite(_)
            | Message::CiteWork(_) => {}
            Message::Quotations(message) => self.quotation_message(message),
            Message::Quotes(message) => {
                return self
                    .quotes
                    .update(message, self.organization, connection)
                    .map(Message::Quotes);
            }
            Message::Read(..) | Message::Reader(..) => {
                return self.reader_message(message, connection);
            }
            Message::ImportRead(Some(Ok(read))) => return self.send_import(read, connection),
            Message::ImportRead(Some(Err(reason))) => {
                self.trouble = Some(Trouble::Import(reason));
            }
            Message::Imported(outcome) => return self.end_import(outcome),
            Message::OpenLookup
            | Message::LookupText(_)
            | Message::LookUp
            | Message::LookedUp(_) => return self.lookup_message(message, connection),
            Message::Upload
            | Message::Created(_)
            | Message::EditionAdded(_)
            | Message::Uploaded(_) => return self.upload_message(message, connection),
            Message::MakeStandard(edition) => return self.make_standard(edition, connection),
            Message::Changed(Ok(work)) => self.keep(work),
            Message::SavePageMap => return self.save_page_map(connection),
            Message::PageMapSaved(Ok(work)) => {
                self.page_form = None;
                self.keep(work);
                return self.show_selected();
            }
            Message::PageMapSaved(Err(problem)) => {
                if let Some(form) = &mut self.page_form {
                    form.sending = false;
                }
                self.trouble = Some(Trouble::Server(problem));
            }
            Message::EditPageMap(_)
            | Message::CorrectionPage(_)
            | Message::CorrectionStart(_)
            | Message::CorrectionStyle(_)
            | Message::AddCorrection
            | Message::RemoveCorrection(_)
            | Message::Title(_)
            | Message::Creators(_)
            | Message::Key(_)
            | Message::Year(_)
            | Message::Publisher(_)
            | Message::Language(_)
            | Message::Translators(_) => self.edit_form(message),
            message => return self.browse(message),
        }
        Task::none()
    }

    fn browse(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Filter(filter) => self.set_filter(filter),
            Message::Type(words) => {
                self.set_filter(format!("{}{words}", self.list.filter()));
                return Task::batch([
                    self.show_selected(),
                    operation::focus(FILTER_INPUT),
                    operation::move_cursor_to_end(FILTER_INPUT),
                ]);
            }
            Message::Sort(sort) => {
                let works = self.works.as_deref().unwrap_or_default();
                self.list.set_sort(sort, works);
            }
            Message::Scrolled(top, height) => {
                self.list.scrolled(top, height);
                return Task::none();
            }
            Message::Select(work) if !self.form_is_open() => {
                self.select(work);
                self.opened = true;
                return Task::none();
            }
            Message::Step(work) => self.select(work),
            Message::Back => self.opened = false,
            Message::Show(part) => {
                self.part = part;
                let input = match part {
                    Part::Works => FILTER_INPUT,
                    Part::Pages => SEARCH_INPUT,
                    Part::Quotations => {
                        self.opened = false;
                        return Task::none();
                    }
                };
                return Task::batch([self.show_selected(), operation::focus(input)]);
            }
            Message::Menu(menu) => {
                self.menu = (self.menu != Some(menu)).then_some(menu);
                return Task::none();
            }
            Message::CopyKey(key) => return iced::clipboard::write(key),
            Message::Dismiss => {
                self.trouble = None;
                self.imported = None;
                self.unread.clear();
                return Task::none();
            }
            Message::Cancel => {
                self.draft = None;
                self.page_form = None;
                self.lookup = None;
                self.trouble = None;
            }
            _ => return Task::none(),
        }
        self.show_selected()
    }

    fn select(&mut self, work: Uuid) {
        self.selected = Some(work);
    }

    fn set_filter(&mut self, filter: String) {
        let works = self.works.as_deref().unwrap_or_default();
        self.list.set_filter(filter, works);
        if let Some(work) = self.list.selection(works, self.selected) {
            self.select(work);
        }
    }

    fn arrange(&mut self) {
        let works = self.works.as_deref().unwrap_or_default();
        self.list.arrange(works);
        if self.selected_work().is_none() {
            self.selected = self.list.selection(self.known_works(), None);
        }
    }

    fn show_selected(&mut self) -> Task<Message> {
        let works = self.works.as_deref().unwrap_or_default();
        self.list.reveal(works, self.selected);
        self.scroll_to_place()
    }

    fn scroll_to_place(&self) -> Task<Message> {
        operation::scroll_to(
            LIST,
            operation::AbsoluteOffset {
                x: None,
                y: Some(self.list.top()),
            },
        )
    }

    fn show_new(&mut self, work: Uuid) -> Task<Message> {
        self.select(work);
        if self.list.selection(self.known_works(), Some(work)) != Some(work) {
            self.set_filter(String::new());
        }
        self.part = Part::Works;
        self.show_selected()
    }

    fn on_key(&self, key: Key, narrow: bool) -> Option<Message> {
        let details = narrow && self.opened;
        match key {
            Key::Escape => self.on_escape(details),
            Key::Open if self.form_is_open() => self.submit(),
            _ if self.form_is_open() || self.menu.is_some() || self.part == Part::Pages => None,
            key if self.part == Part::Quotations => {
                let message = match key {
                    Key::Open => quotation_view::Message::Go(self.quotations.selected()?),
                    Key::Move(by) => quotation_view::Message::Select(self.quotations.step(by)?),
                    _ => return None,
                };
                Some(Message::Quotations(message))
            }
            Key::Open => {
                let edition = self.selected_work().and_then(readable)?;
                Some(Message::Read(edition.id, None))
            }
            Key::Move(by) => self
                .list
                .step(self.known_works(), self.selected, by)
                .map(Message::Step),
            Key::Words(words) => (!details).then_some(Message::Type(words)),
            Key::Side(_) => None,
        }
    }

    fn on_escape(&self, details: bool) -> Option<Message> {
        if self.menu.is_some() {
            Some(Message::CloseMenu)
        } else if self.form_is_open() {
            let sending = self.draft.as_ref().is_some_and(|draft| draft.sending);
            (!sending).then_some(Message::Cancel)
        } else if details {
            Some(Message::Back)
        } else if self.part != Part::Works {
            Some(Message::Show(Part::Works))
        } else {
            (!self.list.filter().is_empty()).then(|| Message::Filter(String::new()))
        }
    }

    fn submit(&self) -> Option<Message> {
        if let Some(draft) = &self.draft {
            return draft.ready().then_some(Message::Upload);
        }
        self.page_form
            .as_ref()?
            .correction()
            .map(|_| Message::AddCorrection)
    }

    fn reader_message(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::Read(edition, page) => self.read(edition, page, connection),
            Message::Reader(edition, message) => {
                let Some(reader) = self
                    .reader
                    .as_mut()
                    .filter(|reader| reader.edition() == edition)
                else {
                    return Task::none();
                };
                if matches!(message, pdf_view::Message::Close) {
                    self.reader = None;
                    return self.scroll_to_place();
                }
                reader
                    .update(message)
                    .map(move |message| Message::Reader(edition, message))
            }
            _ => Task::none(),
        }
    }

    fn read(&mut self, id: Uuid, page: Option<u32>, connection: &Connection) -> Task<Message> {
        let found = self.works.iter().flatten().find_map(|work| {
            let edition = work.editions.iter().find(|edition| edition.id == id)?;
            Some((work, edition))
        });
        let Some((work, edition)) = found else {
            return Task::none();
        };
        let key = edition.standard.then(|| work.key.clone());
        let mut reader = PdfView::new(edition, work.title.clone(), key, page);
        let load = reader
            .load(connection)
            .map(move |message| Message::Reader(id, message));
        self.reader = Some(reader);
        load
    }

    /// The file that is open and the page in view.
    pub(crate) fn reading_place(&self) -> Option<(Uuid, u32)> {
        let reader = self.reader.as_ref()?;
        Some((reader.edition(), reader.page()))
    }

    pub(crate) fn reload_notes(&self, edition: Option<Uuid>) -> Option<Task<Message>> {
        let reader = self.reader.as_ref()?;
        let open = reader.edition();
        edition.is_none_or(|edition| edition == open).then(|| {
            reader
                .reload_notes()
                .map(move |note| Message::Reader(open, note))
        })
    }

    pub(crate) fn reload_scan_text(&self, edition: Uuid) -> Option<Task<Message>> {
        let reader = self.reader.as_ref()?;
        (reader.edition() == edition).then(|| {
            reader
                .reload_scan_text()
                .map(move |fixes| Message::Reader(edition, fixes))
        })
    }

    pub(crate) fn open_note(
        &mut self,
        notice: &AnnotationNotice,
        connection: &Connection,
    ) -> Task<Message> {
        self.notice = Some(notice.clone());
        self.follow_notice(connection)
    }

    fn follow_notice(&mut self, connection: &Connection) -> Task<Message> {
        let Some(notice) = self.notice.take_if(|_| self.works.is_some()) else {
            return Task::none();
        };
        let edition = notice.edition;
        let is_open = |reader: &Option<PdfView>| {
            reader
                .as_ref()
                .is_some_and(|reader| reader.edition() == edition)
        };
        let read = if is_open(&self.reader) {
            Task::none()
        } else {
            self.read(edition, Some(notice.page), connection)
        };
        match self
            .reader
            .as_mut()
            .filter(|reader| reader.edition() == edition)
        {
            Some(reader) => {
                let open = reader.open_note(notice.annotation);
                Task::batch([
                    read,
                    open.map(move |message| Message::Reader(edition, message)),
                ])
            }
            None => Task::done(Message::Gone),
        }
    }

    pub(crate) fn is_framing(&self) -> bool {
        self.reader.as_ref().is_some_and(PdfView::is_framing)
    }

    pub(crate) fn has_reader(&self) -> bool {
        self.reader.is_some()
    }

    pub(crate) fn reader_title(&self) -> Option<&str> {
        self.reader.as_ref().map(PdfView::title)
    }

    pub(crate) fn set_dictionaries(&mut self, dictionaries: Arc<Dictionaries>) {
        if let Some(reader) = &mut self.reader {
            reader.set_dictionaries(dictionaries);
        }
    }

    pub(crate) fn insertion(&self) -> Option<Insertion> {
        self.reader.as_ref()?.insertion()
    }

    pub(crate) fn show_next_page(&mut self) -> Task<Message> {
        let Some(reader) = &mut self.reader else {
            return Task::none();
        };
        let edition = reader.edition();
        reader
            .show_next_page()
            .map(move |message| Message::Reader(edition, message))
    }

    pub(crate) fn keep_place(&mut self) {
        if let Some(reader) = &mut self.reader {
            reader.keep_place();
        }
    }

    /// The pages of the open file, outside of the list of the works.
    pub(crate) fn view_pages<'a>(
        &'a self,
        spot: Spot,
        localizer: &'a Localizer,
    ) -> Option<Element<'a, Message>> {
        let reader = self.reader.as_ref()?;
        let edition = reader.edition();
        let pages = reader.view_at(spot, localizer);
        Some(pages.map(move |message| Message::Reader(edition, message)))
    }

    pub(crate) fn reader_citation(&self) -> Option<String> {
        self.reader.as_ref()?.citation()
    }

    pub(crate) fn note_citation(&self, note: Uuid) -> Option<String> {
        self.reader.as_ref()?.note_citation(note)
    }

    pub(crate) fn close_reader(&self) -> Option<Message> {
        let edition = self.reader.as_ref()?.edition();
        Some(Message::Reader(edition, pdf_view::Message::Escape))
    }

    fn lookup_message(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::OpenLookup => {
                self.lookup = Some(Lookup::default());
                self.trouble = None;
                return operation::focus(LOOKUP_INPUT);
            }
            Message::LookupText(text) => {
                if let Some(lookup) = &mut self.lookup {
                    lookup.text = text;
                }
            }
            Message::LookUp => return self.look_up(),
            Message::LookedUp(Ok(work)) if self.lookup.is_some() => {
                self.lookup = None;
                let read = Import {
                    works: vec![self.with_free_key(*work)],
                    unread: Vec::new(),
                };
                return self.send_import(read, connection);
            }
            Message::LookedUp(Err(problem)) => {
                if let Some(lookup) = &mut self.lookup {
                    lookup.sending = false;
                    self.trouble = Some(Trouble::Lookup(problem));
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn look_up(&mut self) -> Task<Message> {
        let Some(lookup) = self.lookup.as_mut().filter(|lookup| !lookup.sending) else {
            return Task::none();
        };
        let Some(identifier) = Identifier::parse(&lookup.text) else {
            self.trouble = Some(Trouble::Lookup(LookupProblem::Invalid));
            return Task::none();
        };
        lookup.sending = true;
        self.trouble = None;
        Task::perform(
            async move {
                match presswork_client::look_up(&identifier.url(), identifier.accept()).await {
                    Ok(answer) => read_lookup(&identifier, answer.as_deref()),
                    Err(error) => {
                        tracing::warn!(%error, "The lookup of a work failed");
                        Err(LookupProblem::Failed)
                    }
                }
            },
            Message::LookedUp,
        )
    }

    fn with_free_key(&self, mut work: NewWork) -> NewWork {
        let known = self.known_works();
        let first = work.key.clone();
        let mut number = 2;
        while known
            .iter()
            .any(|other| other.key == work.key && other.title != work.title)
        {
            work.key = propose_key(&format!("{first} {number}"));
            number += 1;
        }
        work
    }

    fn send_import(&mut self, read: Import, connection: &Connection) -> Task<Message> {
        self.importing = true;
        self.imported = None;
        self.unread.clear();
        self.trouble = None;
        let known = self.known_works();
        let (skipped, new): (Vec<NewWork>, Vec<NewWork>) = read
            .works
            .into_iter()
            .partition(|work| known.iter().any(|other| other.key == work.key));
        let mut outcome = Imported {
            skipped: skipped.len(),
            unread: read.unread,
            ..Imported::default()
        };
        let Connection { api, token, .. } = connection.clone();
        let organization = self.organization;
        Task::perform(
            async move {
                for work in new {
                    match api.create_work(&token, organization, &work).await {
                        Ok(work) => outcome.added.push(work),
                        Err(ClientError::Refused { code, .. }) if code == "conflict" => {
                            outcome.skipped += 1;
                        }
                        Err(error) => {
                            outcome.problem = Some(problem(error));
                            break;
                        }
                    }
                }
                outcome
            },
            Message::Imported,
        )
    }

    fn end_import(&mut self, outcome: Imported) -> Task<Message> {
        self.importing = false;
        self.imported = Some((outcome.added.len(), outcome.skipped));
        self.unread = outcome.unread;
        self.trouble = outcome.problem.map(Trouble::Server);
        let first = outcome.added.first().map(|work| work.id);
        for work in outcome.added {
            self.put(work);
        }
        self.arrange();
        first.map_or_else(Task::none, |work| self.show_new(work))
    }

    fn open_page_form(&mut self, id: Uuid) {
        let form = self.known_works().iter().find_map(|work| {
            let edition = work.editions.iter().find(|edition| edition.id == id)?;
            Some(PageForm::new(work.title.clone(), edition))
        });
        if form.is_some() {
            self.draft = None;
            self.trouble = None;
            self.page_form = form;
        }
    }

    fn edit_form(&mut self, message: Message) {
        if let Message::EditPageMap(edition) = message {
            self.open_page_form(edition);
        } else if let Some(form) = &mut self.page_form {
            form.edit(message);
        } else if let Some(draft) = &mut self.draft {
            draft.edit(message);
        }
    }

    fn save_page_map(&mut self, connection: &Connection) -> Task<Message> {
        let Some(form) = &mut self.page_form else {
            return Task::none();
        };
        form.sending = true;
        self.trouble = None;
        let Connection { api, token, .. } = connection.clone();
        let edition = form.edition;
        let corrections = form.corrections.clone();
        Task::perform(
            async move {
                api.set_page_map(&token, edition, corrections)
                    .await
                    .map_err(problem)
            },
            Message::PageMapSaved,
        )
    }

    fn take(&mut self, target: Target, file: PickedFile) {
        if file.bytes.len() > MAX_FILE_BYTES {
            self.draft = None;
            self.trouble = Some(Trouble::TooLarge);
        } else {
            self.draft = Some(Draft::new(target, file));
            self.trouble = None;
        }
    }

    fn put(&mut self, work: Work) {
        let works = self.works.get_or_insert_with(Vec::new);
        match works.iter_mut().find(|known| known.id == work.id) {
            Some(known) => *known = work,
            None => works.push(work),
        }
    }

    fn keep(&mut self, work: Work) {
        self.put(work);
        self.arrange();
    }

    fn add_edition_to(&mut self, work: Uuid, edition: Edition) {
        if let Some(known) = self
            .works
            .as_mut()
            .and_then(|works| works.iter_mut().find(|known| known.id == work))
        {
            known.editions.push(edition);
        }
        self.arrange();
    }

    fn search_message(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::Query(query) => self.query = query,
            Message::SearchPages => {
                self.part = Part::Pages;
                self.query = self.list.filter().to_owned();
                return self.search(connection);
            }
            Message::Search => return self.search(connection),
            Message::Found(Ok(hits)) => {
                self.searching = false;
                self.hits = Some(hits);
            }
            Message::Found(Err(problem)) => {
                self.searching = false;
                self.trouble = Some(Trouble::Server(problem));
            }
            _ => {}
        }
        Task::none()
    }

    fn search(&mut self, connection: &Connection) -> Task<Message> {
        let words = self.query.trim().to_owned();
        if words.is_empty() {
            self.searches = Newest::default();
            self.searching = false;
            self.hits = None;
            return Task::none();
        }
        self.searching = true;
        self.trouble = None;
        let Connection { api, token, .. } = connection.clone();
        let organization = self.organization;
        self.searches.only(Task::perform(
            async move {
                api.search(&token, organization, &words)
                    .await
                    .map_err(problem)
            },
            Message::Found,
        ))
    }

    fn upload_message(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::Upload => self.upload(connection),
            Message::Created(Ok(work)) => {
                if let Some(draft) = &mut self.draft {
                    draft.edition = work.editions.first().map(|edition| edition.id);
                }
                self.keep(work);
                self.send_file(connection)
            }
            Message::EditionAdded(Ok(edition)) => {
                if let Some(draft) = &mut self.draft {
                    draft.edition = Some(edition.id);
                    if let Target::Edition(work) = draft.target {
                        self.add_edition_to(work, edition);
                    }
                }
                self.send_file(connection)
            }
            Message::Uploaded(Ok(work)) => {
                let id = work.id;
                self.draft = None;
                self.keep(work);
                self.show_new(id)
            }
            Message::Created(Err(problem))
            | Message::EditionAdded(Err(problem))
            | Message::Uploaded(Err(problem)) => {
                if let Some(draft) = &mut self.draft {
                    draft.sending = false;
                }
                self.trouble = Some(Trouble::Server(problem));
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn upload(&mut self, connection: &Connection) -> Task<Message> {
        let Some(draft) = &mut self.draft else {
            return Task::none();
        };
        if draft.sending {
            return Task::none();
        }
        if draft.edition.is_some() {
            return self.send_file(connection);
        }
        let Connection { api, token, .. } = connection.clone();
        let task = match draft.target {
            Target::Work => {
                let Some(new) = draft.new_work() else {
                    return Task::none();
                };
                let organization = self.organization;
                Task::perform(
                    async move {
                        api.create_work(&token, organization, &new)
                            .await
                            .map_err(problem)
                    },
                    Message::Created,
                )
            }
            Target::File(_) => return Task::none(),
            Target::Edition(work) => {
                let Some(new) = draft.new_edition() else {
                    return Task::none();
                };
                Task::perform(
                    async move { api.add_edition(&token, work, &new).await.map_err(problem) },
                    Message::EditionAdded,
                )
            }
        };
        draft.sending = true;
        self.trouble = None;
        task
    }

    fn send_file(&mut self, connection: &Connection) -> Task<Message> {
        let Some(draft) = &mut self.draft else {
            return Task::none();
        };
        let Some(edition) = draft.edition else {
            return Task::none();
        };
        draft.sending = true;
        self.trouble = None;
        let Connection { api, token, .. } = connection.clone();
        let bytes = std::sync::Arc::clone(&draft.file.bytes);
        Task::perform(
            async move {
                api.upload_file(&token, edition, bytes.as_ref().clone())
                    .await
                    .map_err(problem)
            },
            Message::Uploaded,
        )
    }

    fn make_standard(&mut self, edition: Uuid, connection: &Connection) -> Task<Message> {
        self.trouble = None;
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.set_standard(&token, edition).await.map_err(problem) },
            Message::Changed,
        )
    }

    pub(crate) fn view<'a>(&'a self, localizer: &'a Localizer) -> Element<'a, Message> {
        if let Some(reader) = &self.reader {
            let edition = reader.edition();
            let reader = reader.view(localizer);
            return island(reader.map(move |message| Message::Reader(edition, message)));
        }
        self.view_works(localizer)
    }

    /// The list of the works, also while a file is open in its own window.
    pub(crate) fn view_works<'a>(&'a self, localizer: &'a Localizer) -> Element<'a, Message> {
        let narrow = Rc::new(Cell::new(false));
        let seen = Rc::clone(&narrow);
        let panels = responsive(move |size| {
            seen.set(size.width < SIDE_BY_SIDE);
            self.panels(size, localizer)
        });
        keys(panels, move |key| self.on_key(key, narrow.get())).into()
    }

    fn panels<'a>(&'a self, size: Size, localizer: &'a Localizer) -> Element<'a, Message> {
        let narrow = size.width < SIDE_BY_SIDE;
        let no_works = !self.can_have_works();
        let selected = if self.part == Part::Quotations {
            self.quotations.selected().is_some()
        } else {
            self.selected_work().is_some()
        };
        let details = self.form_is_open() || (self.opened && selected);
        let mut list_width = size.width;
        let content = if narrow && details {
            island(self.side_panel(narrow, localizer))
        } else if narrow || (no_works && !self.form_is_open()) {
            island(self.list_panel(size.height, localizer))
        } else {
            list_width = (size.width * LIST_SHARE).clamp(SMALLEST_LIST, LARGEST_LIST);
            let details = container(self.side_panel(narrow, localizer));
            row![
                panel(container(self.list_panel(size.height, localizer)).width(list_width)),
                island(details.width(Fill).height(Fill)),
            ]
            .spacing(size::ISLAND_GAP)
            .into()
        };
        let layers = stack![container(content).width(Fill).height(Fill)];
        let Some(menu) = self.menu else {
            return layers.into();
        };
        layers
            .push(mouse_area(space().width(Fill).height(Fill)).on_press(Message::CloseMenu))
            .push(
                container(self.menu_card(menu, localizer))
                    .align_right(list_width)
                    .padding(padding::top(size::HEADER).right(gap::S)),
            )
            .into()
    }

    fn list_panel<'a>(&'a self, height: f32, localizer: &Localizer) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("organization", self.name.clone());
        let title = line(localizer.format("library-title", &args)).font(font::UI_SEMIBOLD);
        let sort = (self.part == Part::Works && self.can_have_works()).then(|| {
            icon_button(
                Icon::ArrowUpDown,
                "library-sort",
                Some(Message::Menu(Menu::Sort)),
                localizer,
            )
        });
        let add = icon_button(
            Icon::Plus,
            "library-add-source",
            Some(Message::Menu(Menu::Add)),
            localizer,
        );
        let header = header(row![clipped(title)].push(sort).push(add));
        let notices = (!self.form_is_open())
            .then(|| self.notices(localizer))
            .flatten();
        let mut content = column![
            header,
            rule::horizontal(1).style(style::hairline),
            container(notices),
        ];
        if self.can_have_works() {
            content = content.push(self.tabs(localizer));
        }
        let body = match self.part {
            Part::Pages if !self.known_works().is_empty() => self.pages_body(localizer),
            Part::Quotations if !self.known_works().is_empty() => {
                self.quotations.list(localizer).map(Message::Quotations)
            }
            _ => self.works_body(height, localizer),
        };
        content
            .push(container(body).padding(gap::XS).height(Fill))
            .into()
    }

    fn tabs<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let tab = |label: &str, part: Part| {
            presswork_ui::widget::tab(localizer.text(label), self.part == part)
                .on_press(Message::Show(part))
        };
        let mut tabs = row![
            tab("library-works", Part::Works),
            tab("library-find-pages", Part::Pages),
            tab("library-quotations", Part::Quotations),
            space::horizontal(),
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        let field: Element<'a, Message> = match self.part {
            Part::Works => {
                let mut args = FluentArgs::new();
                args.set("shown", self.list.count());
                args.set("all", self.known_works().len());
                tabs = tabs.push(self.works.is_some().then(|| {
                    text(localizer.format("library-count", &args))
                        .size(font_size::SMALL)
                        .style(style::muted)
                }));
                small_field(&localizer.text("library-filter"), self.list.filter())
                    .id(FILTER_INPUT)
                    .on_input(Message::Filter)
                    .into()
            }
            Part::Pages => {
                let ready = !self.query.trim().is_empty() && !self.searching;
                row![
                    small_field(&localizer.text("library-search-placeholder"), &self.query)
                        .id(SEARCH_INPUT)
                        .on_input(Message::Query)
                        .on_submit(Message::Search),
                    icon_button(
                        Icon::Search,
                        "library-search",
                        ready.then_some(Message::Search),
                        localizer,
                    ),
                ]
                .spacing(gap::XS)
                .align_y(Vertical::Center)
                .into()
            }
            Part::Quotations => {
                let check = (!self.quotations.is_checking())
                    .then_some(Message::Quotations(quotation_view::Message::Check));
                let count = self.quotations.count_text(localizer).unwrap_or_default();
                row![
                    text(count)
                        .size(font_size::SMALL)
                        .style(style::muted)
                        .width(Fill),
                    icon_button(Icon::RefreshCw, "quotations-check-again", check, localizer),
                ]
                .align_y(Vertical::Center)
                .into()
            }
        };
        column![tabs, field]
            .spacing(gap::S)
            .padding(padding::all(gap::S).horizontal(gap::M).bottom(gap::XS))
            .into()
    }

    fn works_body<'a>(&'a self, height: f32, localizer: &Localizer) -> Element<'a, Message> {
        let Some(works) = &self.works else {
            return self.missing_works(localizer);
        };
        if works.is_empty() {
            let add = small_button(localizer.text("library-add"), style::primary)
                .on_press_maybe(self.free().then_some(Message::Pick(Target::Work)));
            let empty = localizer.text("library-empty");
            return hint(empty, Tone::Neutral, Some(add.into()));
        }
        if self.list.count() == 0 {
            let search = small_button(localizer.text("library-filter-pages"), style::secondary)
                .on_press(Message::SearchPages);
            let no_match = localizer.text("library-no-match");
            return hint(no_match, Tone::Neutral, Some(search.into()));
        }
        self.list.view(
            works,
            self.selected,
            !self.form_is_open(),
            height,
            localizer,
        )
    }

    fn missing_works<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let Some(trouble) = &self.trouble else {
            return skeleton(8)
                .lines(2)
                .padding([gap::XS + 1.0, gap::S])
                .gap(0.0)
                .view();
        };
        let again = small_button(localizer.text("library-try-again"), style::secondary)
            .on_press(Message::Reload);
        hint(
            trouble_text(trouble, localizer),
            Tone::Danger,
            Some(again.into()),
        )
    }

    fn pages_body<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let words = if self.searching {
            "library-searching"
        } else {
            match &self.hits {
                Some(hits) if hits.is_empty() => "library-no-hits",
                Some(hits) => return library_list::hits(hits, !self.form_is_open(), localizer),
                None => "library-pages-hint",
            }
        };
        hint(localizer.text(words), Tone::Neutral, None)
    }

    fn side_panel<'a>(&'a self, narrow: bool, localizer: &Localizer) -> Element<'a, Message> {
        if let Some(form) = self.form_panel(localizer) {
            return form;
        }
        if self.part == Part::Quotations {
            let details = self.quotations.details(localizer).map(Message::Quotations);
            let Some(back) = narrow.then(|| back_button("library-all-quotations", localizer))
            else {
                return details;
            };
            return column![
                header(row![back]),
                rule::horizontal(1).style(style::hairline),
                details
            ]
            .into();
        }
        if self.works.is_none() {
            return space().into();
        }
        let Some(work) = self.selected_work() else {
            let words = localizer.text("library-select-hint");
            return hint(words, Tone::Neutral, None);
        };
        let notices = narrow.then(|| self.notices(localizer)).flatten();
        let details = library_details::view(work, notices, self.free(), localizer);
        if !narrow {
            return details;
        }
        column![
            header(row![back_button("library-back", localizer)]),
            rule::horizontal(1).style(style::hairline),
            details
        ]
        .into()
    }

    fn form_panel<'a>(&'a self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let (heading, form) = if let Some(draft) = &self.draft {
            let heading = draft.heading(self.known_works(), localizer);
            (heading, draft.view(localizer))
        } else if let Some(form) = &self.page_form {
            (form.heading(localizer), form.view(localizer))
        } else {
            let lookup = self.lookup.as_ref()?;
            let heading = localizer.text("library-lookup-title");
            (heading, lookup.view(localizer))
        };
        let notices = self.notices(localizer);
        let page = Page::new(heading)
            .push_maybe(notices)
            .push(container(form).max_width(FORM_WIDTH));
        Some(page.view())
    }

    fn menu_card<'a>(&self, menu: Menu, localizer: &Localizer) -> Element<'a, Message> {
        let items: Column<'a, Message> = match menu {
            Menu::Add => {
                let free = self.free();
                column![
                    menu_item(
                        Some(Icon::FilePlus),
                        localizer.text("library-add"),
                        free.then_some(Message::Pick(Target::Work)),
                    ),
                    menu_item(
                        Some(Icon::Barcode),
                        localizer.text("library-lookup"),
                        free.then_some(Message::OpenLookup),
                    ),
                    menu_item(
                        Some(Icon::FileInput),
                        localizer.text("library-import"),
                        free.then_some(Message::PickImport),
                    ),
                ]
            }
            Menu::Sort => column(Sort::ALL.map(|sort| {
                menu_item(
                    (self.list.sort() == sort).then_some(Icon::Check),
                    localizer.text(sort.text_id()),
                    Some(Message::Sort(sort)),
                )
            })),
        };
        let card = container(items)
            .padding(gap::XS)
            .width(size::MENU)
            .style(style::popup);
        opaque(entrance(card, Ground::Dialog))
    }

    fn notices<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let mut lines = Vec::new();
        if self.importing {
            lines.push((localizer.text("library-importing"), Tone::Neutral));
        } else if let Some((added, skipped)) = self.imported {
            let mut args = FluentArgs::new();
            args.set("added", added);
            args.set("skipped", skipped);
            lines.push((localizer.format("library-imported", &args), Tone::Neutral));
        }
        if !self.unread.is_empty() {
            lines.push((self.unread_text(localizer), Tone::Warning));
        }
        let in_the_list = self.works.is_none() && !self.form_is_open();
        if let Some(trouble) = self.trouble.as_ref().filter(|_| !in_the_list) {
            lines.push((trouble_text(trouble, localizer), Tone::Danger));
        }
        if lines.is_empty() {
            return None;
        }
        let words = column(lines.into_iter().map(|(words, tone)| status(tone, words)))
            .spacing(gap::XXS)
            .width(Fill);
        let dismiss = icon_button(
            Icon::X,
            "library-dismiss",
            (!self.importing).then_some(Message::Dismiss),
            localizer,
        );
        let card = container(row![words, dismiss].align_y(Vertical::Center))
            .padding([gap::XS, gap::S])
            .style(style::card);
        Some(
            container(card)
                .padding(padding::all(gap::S).bottom(0.0))
                .into(),
        )
    }

    fn unread_text(&self, localizer: &Localizer) -> String {
        let mut keys = self.unread[..self.unread.len().min(SHOWN_KEYS)].join(", ");
        if self.unread.len() > SHOWN_KEYS {
            keys.push_str(", …");
        }
        let mut args = FluentArgs::new();
        args.set("count", self.unread.len());
        args.set("keys", keys);
        localizer.format("library-import-unread", &args)
    }
}

fn header(content: iced::widget::Row<'_, Message>) -> Element<'_, Message> {
    container(content.spacing(gap::XXS).align_y(Vertical::Center))
        .height(size::HEADER)
        .align_y(Vertical::Center)
        .padding([0.0, gap::M])
        .into()
}

fn back_button<'a>(words: &str, localizer: &Localizer) -> Element<'a, Message> {
    let label = row![
        icon(Icon::ArrowLeft),
        text(localizer.text(words)).size(font_size::SMALL)
    ]
    .spacing(gap::XS)
    .align_y(Vertical::Center);
    button(label)
        .padding([gap::XS, gap::S])
        .style(style::ghost)
        .on_press(Message::Back)
        .into()
}

fn menu_item<'a>(
    symbol: Option<Icon>,
    words: String,
    message: Option<Message>,
) -> Element<'a, Message> {
    let sign =
        container(symbol.map(|symbol| icon(symbol).size(size::ICON_SMALL))).width(size::ICON_SMALL);
    button(
        row![sign, text(words)]
            .spacing(gap::S)
            .align_y(Vertical::Center),
    )
    .width(Fill)
    .padding([gap::XS + gap::XXS, gap::S])
    .style(style::menu_item)
    .on_press_maybe(message)
    .into()
}

fn trouble_text(trouble: &Trouble, localizer: &Localizer) -> String {
    match trouble {
        Trouble::Server(problem) => problem_text(problem, localizer),
        Trouble::TooLarge => localizer.text("library-too-large"),
        Trouble::Import(reason) => {
            let mut args = FluentArgs::new();
            args.set("reason", reason.clone());
            localizer.format("library-import-problem", &args)
        }
        Trouble::Lookup(problem) => localizer.text(match problem {
            LookupProblem::Invalid => "library-lookup-invalid",
            LookupProblem::Missing => "library-lookup-missing",
            LookupProblem::Failed => "library-lookup-failed",
        }),
    }
}

fn read_lookup(
    identifier: &Identifier,
    answer: Option<&str>,
) -> Result<Box<NewWork>, LookupProblem> {
    let Some(answer) = answer else {
        return Err(LookupProblem::Missing);
    };
    match identifier.read(answer) {
        Ok(Some(work)) => Ok(Box::new(work)),
        Ok(None) => Err(LookupProblem::Missing),
        Err(error) => {
            tracing::warn!(%error, "The answer of a lookup was not read");
            Err(LookupProblem::Failed)
        }
    }
}

fn read_import(name: &str, bytes: &[u8]) -> Result<Import, String> {
    let format = ImportFormat::of(name).unwrap_or(ImportFormat::BibLatex);
    import(&String::from_utf8_lossy(bytes), format).map_err(|error| error.to_string())
}

fn pick_import(window: window::Id) -> Task<Message> {
    let dialog = AsyncFileDialog::new().add_filter("BibTeX, Hayagriva", &["bib", "yml", "yaml"]);
    system_dialog::above(window, dialog, |dialog| async move {
        let file = dialog.pick_file().await?;
        let bytes = file.read().await;
        Some(read_import(&file.file_name(), &bytes))
    })
    .map(Message::ImportRead)
}

fn pick(window: window::Id, target: Target) -> Task<Message> {
    let dialog = AsyncFileDialog::new().add_filter("PDF", &["pdf"]);
    system_dialog::above(window, dialog, |dialog| async move {
        let file = dialog.pick_file().await?;
        let bytes = file.read().await;
        Some(PickedFile::new(&file.file_name(), bytes))
    })
    .map(move |file| Message::Picked(target, file))
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key::Named;
    use iced_test::{selector, simulator};
    use presswork_api::{FileState, LibraryFile, NewEdition, PageRange};
    use presswork_api::{QuotationCheck, QuotationState};
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, from_menu, key_press, right_click, run_task, serve, waits};

    const PRESS: Uuid = Uuid::from_u128(1);
    const NOTES: Uuid = Uuid::from_u128(10);
    const NOTES_1455: Uuid = Uuid::from_u128(20);
    const NOTES_1922: Uuid = Uuid::from_u128(21);

    fn connection() -> Connection {
        Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn ready_file() -> LibraryFile {
        LibraryFile {
            size: 12_470,
            pages: 2,
            pages_with_text: 2,
            state: FileState::Ready,
            problem: None,
        }
    }

    fn edition(id: Uuid, year: i32, standard: bool, file: Option<LibraryFile>) -> Edition {
        Edition {
            id,
            year: Some(year),
            publisher: String::new(),
            language: String::new(),
            translators: Vec::new(),
            standard,
            corrections: Vec::new(),
            file,
        }
    }

    fn work(id: Uuid, key: &str, title: &str) -> Work {
        Work {
            id,
            organization_id: PRESS,
            key: key.to_owned(),
            title: title.to_owned(),
            creators: vec!["Gutenberg, Johannes".to_owned()],
            entry: String::new(),
            editions: vec![edition(NOTES_1455, 1455, true, Some(ready_file()))],
        }
    }

    fn in_state(state: FileState, problem: Option<&str>) -> Work {
        let mut work = work(NOTES, "field-notes", "Field Notes");
        if let Some(file) = &mut work.editions[0].file {
            file.state = state;
            file.pages_with_text = 0;
            file.problem = problem.map(str::to_owned);
        }
        work
    }

    fn loaded() -> LibraryView {
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let _ = view.update(
            Message::Loaded(Ok(vec![work(NOTES, "field-notes", "Field Notes")])),
            &connection(),
        );
        view
    }

    fn picked(target: Target, name: &str, size: usize) -> Message {
        Message::Picked(target, Some(PickedFile::new(name, vec![0; size])))
    }

    fn shows(view: &LibraryView, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(view.view(&localizer)).find(words).is_ok()
    }

    fn clicks(view: &LibraryView, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(view.view(&localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn clicks_on(view: &LibraryView, id: &'static str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(view.view(&localizer));
        ui.click(selector::id(id)).unwrap();
        ui.into_messages().collect()
    }

    fn chooses(view: &mut LibraryView, menu: Menu, label: &str) -> Vec<Message> {
        let _ = view.update(Message::Menu(menu), &connection());
        let messages = clicks(view, label);
        let _ = view.update(Message::CloseMenu, &connection());
        messages
    }

    fn hit(standard: bool) -> SearchHit {
        SearchHit {
            work_id: NOTES,
            edition_id: if standard { NOTES_1455 } else { NOTES_1922 },
            key: "field-notes".to_owned(),
            title: "Field Notes".to_owned(),
            page: 3,
            label: "iii".to_owned(),
            snippet: "The fine grain of the paper".to_owned(),
            standard,
        }
    }

    #[test]
    fn each_text_of_the_view_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_view_shows_the_works_and_their_editions() {
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        assert!(waits(view.view(&Localizer::english())));
        let _ = view.update(Message::Loaded(Ok(Vec::new())), &connection());
        assert!(shows(
            &view,
            "The library has no works. Add the first PDF file."
        ));
        let mut notes = work(NOTES, "field-notes", "Field Notes");
        notes.editions[0].publisher = "Field Press".to_owned();
        let mut translation = edition(NOTES_1922, 1922, false, None);
        translation.language = "de".to_owned();
        translation.translators = vec!["Mann, Erika".to_owned()];
        notes.editions.push(translation);

        let _ = view.update(Message::Loaded(Ok(vec![notes])), &connection());

        for words in [
            "Library · Field Press",
            "Field Notes",
            "Gutenberg, Johannes",
            "@field-notes",
            "1455 · Field Press",
            "2 pages, 2 with text",
            "Standard edition",
            "1922 · de",
            "Translated by Mann, Erika",
            "No file",
        ] {
            assert!(shows(&view, words), "{words} is not in the view");
        }
        assert!(matches!(
            clicks(&view, "Make standard").as_slice(),
            [Message::MakeStandard(NOTES_1922)]
        ));
    }

    #[test]
    fn a_picked_file_gives_a_form_with_a_title_and_a_key() {
        let mut view = loaded();
        assert!(matches!(
            chooses(&mut view, Menu::Add, "Add PDF…").as_slice(),
            [Message::Pick(Target::Work)]
        ));

        let _ = view.update(
            picked(Target::Work, "field_notes-2019.pdf", 10),
            &connection(),
        );

        assert!(shows(&view, "Add field_notes-2019.pdf"));
        assert_eq!(
            view.proposal(),
            Some(NewWork {
                key: "field-notes-2019".to_owned(),
                title: "field notes 2019".to_owned(),
                creators: Vec::new(),
                edition: NewEdition::default(),
                entry: String::new(),
            })
        );
    }

    #[test]
    fn a_picked_file_with_a_title_and_an_author_fills_the_form() {
        let mut view = loaded();
        let file = presswork_ocr::testing::pdf_about(b"What Is Art?", b"Leo Tolstoy");

        let picked = PickedFile::new("scan0042.pdf", file);
        let _ = view.update(Message::Picked(Target::Work, Some(picked)), &connection());

        let work = view.proposal().unwrap();
        assert_eq!(work.title, "What Is Art?");
        assert_eq!(work.creators, ["Tolstoy, Leo"]);
        assert_eq!(work.key, "what-is-art");
    }

    #[test]
    fn the_key_follows_the_title_until_the_key_changes() {
        let mut view = loaded();
        let _ = view.update(picked(Target::Work, "scan.pdf", 10), &connection());

        let _ = view.update(Message::Title("War and Peace".to_owned()), &connection());
        assert_eq!(view.proposal().unwrap().key, "war-and-peace");

        let _ = view.update(Message::Key("tolstoy".to_owned()), &connection());
        let _ = view.update(
            Message::Title("War and Peace, Volume 1".to_owned()),
            &connection(),
        );
        assert_eq!(view.proposal().unwrap().key, "tolstoy");
    }

    #[test]
    fn the_form_reads_the_creators_and_the_edition() {
        let mut view = loaded();
        let _ = view.update(picked(Target::Work, "scan.pdf", 10), &connection());

        for message in [
            Message::Creators(" Tolstoy, Leo; Maude, Louise ;".to_owned()),
            Message::Year(" 1869 ".to_owned()),
            Message::Publisher(" Russky Vestnik ".to_owned()),
            Message::Language(" ru ".to_owned()),
            Message::Translators("Maude, Louise;".to_owned()),
        ] {
            let _ = view.update(message, &connection());
        }

        let proposal = view.proposal().unwrap();
        assert_eq!(proposal.creators, ["Tolstoy, Leo", "Maude, Louise"]);
        assert_eq!(
            proposal.edition,
            NewEdition {
                year: Some(1869),
                publisher: "Russky Vestnik".to_owned(),
                language: "ru".to_owned(),
                translators: vec!["Maude, Louise".to_owned()],
            }
        );
    }

    #[test]
    fn add_waits_for_a_valid_form() {
        for message in [
            Message::Year("soon".to_owned()),
            Message::Key("War".to_owned()),
            Message::Title("  ".to_owned()),
        ] {
            let mut view = loaded();
            let _ = view.update(picked(Target::Work, "scan.pdf", 10), &connection());
            let _ = view.update(message, &connection());
            assert_eq!(view.proposal(), None);
            assert!(clicks(&view, "Add").is_empty());
        }
        let mut view = loaded();
        let _ = view.update(picked(Target::Work, "scan.pdf", 10), &connection());
        assert!(matches!(clicks(&view, "Add").as_slice(), [Message::Upload]));
    }

    #[test]
    fn a_file_larger_than_the_limit_is_refused_at_once() {
        let mut view = loaded();

        let _ = view.update(
            picked(Target::Work, "big.pdf", MAX_FILE_BYTES + 1),
            &connection(),
        );

        assert_eq!(view.proposal(), None);
        assert!(shows(
            &view,
            "The file is larger than 64 MiB. Select a smaller file."
        ));
    }

    #[test]
    fn an_added_work_joins_the_list_and_closes_the_form() {
        let mut view = loaded();
        let _ = view.update(picked(Target::Work, "atlas.pdf", 10), &connection());

        let _ = view.update(Message::Upload, &connection());
        assert!(shows(
            &view,
            "Presswork uploads the file and reads its pages."
        ));
        let atlas = work(Uuid::from_u128(11), "atlas", "Atlas");
        let _ = view.update(Message::Created(Ok(atlas.clone())), &connection());
        let _ = view.update(Message::Uploaded(Ok(atlas)), &connection());

        assert_eq!(view.proposal(), None);
        assert!(shows(&view, "Atlas"));
        assert_eq!(view.works().unwrap().len(), 2);
    }

    #[test]
    fn a_failed_upload_keeps_the_form_and_shows_the_problem() {
        let mut view = loaded();
        let _ = view.update(picked(Target::Work, "atlas.pdf", 10), &connection());
        let _ = view.update(Message::Upload, &connection());
        let atlas = work(Uuid::from_u128(11), "atlas", "Atlas");
        let _ = view.update(Message::Created(Ok(atlas)), &connection());

        let _ = view.update(
            Message::Uploaded(Err(Problem::Refused(
                "The file is not a PDF file that Presswork can read.".to_owned(),
            ))),
            &connection(),
        );

        assert!(shows(
            &view,
            "The file is not a PDF file that Presswork can read."
        ));
        assert!(view.proposal().is_some());
        assert!(matches!(clicks(&view, "Add").as_slice(), [Message::Upload]));
    }

    #[test]
    fn a_new_edition_gets_its_own_form_and_joins_its_work() {
        let mut view = loaded();
        assert!(matches!(
            clicks(&view, "Add edition…").as_slice(),
            [Message::Pick(Target::Edition(NOTES))]
        ));

        let _ = view.update(
            picked(Target::Edition(NOTES), "notes-1922.pdf", 10),
            &connection(),
        );
        assert!(shows(&view, "New edition of Field Notes: notes-1922.pdf"));
        let _ = view.update(Message::Year("1922".to_owned()), &connection());
        assert_eq!(
            view.edition_proposal(),
            Some(NewEdition {
                year: Some(1922),
                ..NewEdition::default()
            })
        );
        let _ = view.update(Message::Upload, &connection());
        let _ = view.update(
            Message::EditionAdded(Ok(edition(NOTES_1922, 1922, false, None))),
            &connection(),
        );

        assert_eq!(view.works().unwrap()[0].editions.len(), 2);
        assert!(shows(
            &view,
            "Presswork uploads the file and reads its pages."
        ));
    }

    #[test]
    fn a_search_cites_only_pages_of_the_standard_edition() {
        let mut view = loaded();
        let _ = view.update(Message::Show(Part::Pages), &connection());
        assert!(clicks_on(&view, "library-search").is_empty());
        let _ = view.update(Message::Query("fine grain".to_owned()), &connection());
        assert!(matches!(
            clicks_on(&view, "library-search").as_slice(),
            [Message::Search]
        ));

        let _ = view.update(Message::Found(Ok(vec![hit(true)])), &connection());

        assert!(shows(&view, "The fine grain of the paper"));
        let messages = clicks_on(&view, "library-cite");
        assert!(
            matches!(messages.as_slice(), [Message::Cite(cited)] if *cited == hit(true)),
            "{messages:?}"
        );
        let _ = view.update(Message::Found(Ok(vec![hit(false)])), &connection());
        assert!(shows(&view, "Not the standard edition"));
        let localizer = Localizer::english();
        let cite = selector::id("library-cite");
        assert!(simulator(view.view(&localizer)).find(cite).is_err());
        let _ = view.update(Message::Found(Ok(Vec::new())), &connection());
        assert!(shows(&view, "No page has all these words."));
    }

    #[test]
    fn an_import_reads_a_file_and_adds_its_works() {
        let mut view = loaded();
        assert!(matches!(
            chooses(&mut view, Menu::Add, "Import…").as_slice(),
            [Message::PickImport]
        ));
        let read = read_import("sources.bib", b"@book{atlas, title = {Atlas of Presses}}");
        assert_eq!(read.as_ref().unwrap().works[0].key, "atlas");

        let _ = view.update(Message::ImportRead(Some(read)), &connection());
        assert!(shows(&view, "Presswork adds the works to the library."));
        assert!(chooses(&mut view, Menu::Add, "Import…").is_empty());

        let outcome = Imported {
            added: vec![work(Uuid::from_u128(12), "atlas", "Atlas of Presses")],
            skipped: 1,
            unread: vec!["bad key".to_owned()],
            problem: None,
        };
        let _ = view.update(Message::Imported(outcome), &connection());
        assert_eq!(view.works().unwrap().len(), 2);
        assert!(shows(
            &view,
            "Works added: 1. Works that the library already has: 1."
        ));
        assert!(shows(
            &view,
            "Entries that Presswork cannot read: 1 (bad key)."
        ));
    }

    #[test]
    fn a_number_that_is_not_valid_is_not_sent() {
        let mut view = loaded();
        assert!(matches!(
            chooses(&mut view, Menu::Add, "Add by DOI or ISBN…").as_slice(),
            [Message::OpenLookup]
        ));
        let _ = view.update(Message::OpenLookup, &connection());
        let _ = view.update(
            Message::LookupText("978-0-88179-206-6".to_owned()),
            &connection(),
        );

        let task = view.update(Message::LookUp, &connection());

        assert_eq!(task.units(), 0);
        assert!(shows(
            &view,
            "This is not a valid DOI or ISBN. Examine the number, then try again."
        ));
        let _ = view.update(Message::Cancel, &connection());
        assert!(view.free());
    }

    #[test]
    fn a_found_work_goes_into_the_library_with_a_free_key() {
        let mut view = loaded();
        let known = view.works().unwrap()[0].clone();
        let identifier = Identifier::parse("0881792063").unwrap();
        let answer = r#"{"ISBN:0881792063": {"title": "A different book"}}"#;
        let mut found = read_lookup(&identifier, Some(answer)).unwrap();
        found.key.clone_from(&known.key);
        let _ = view.update(Message::OpenLookup, &connection());

        let free = view.with_free_key(*found.clone());
        let task = view.update(Message::LookedUp(Ok(found)), &connection());

        assert_eq!(free.key, format!("{}-2", known.key));
        assert!(task.units() > 0);
        assert!(shows(&view, "Presswork adds the works to the library."));
    }

    #[test]
    fn a_lookup_tells_why_it_found_no_work() {
        let identifier = Identifier::parse("0881792063").unwrap();
        assert_eq!(
            read_lookup(&identifier, None).unwrap_err(),
            LookupProblem::Missing
        );
        assert_eq!(
            read_lookup(&identifier, Some("{}")).unwrap_err(),
            LookupProblem::Missing
        );
        assert_eq!(
            read_lookup(&identifier, Some("<html>")).unwrap_err(),
            LookupProblem::Failed
        );
        let mut view = loaded();
        let _ = view.update(Message::OpenLookup, &connection());

        let _ = view.update(
            Message::LookedUp(Err(LookupProblem::Missing)),
            &connection(),
        );

        assert!(shows(
            &view,
            "The service does not know this number. Examine the number, or add the work yourself."
        ));
    }

    #[test]
    fn a_lookup_asks_the_service_and_reads_its_answer() {
        let base = crate::testing::serve(vec![
            crate::testing::Route::new("GET /book", "found"),
            crate::testing::Route::new("GET /broken", "").status(500),
        ]);
        let ask = |path: &str| {
            let url = format!("{base}{path}");
            crate::testing::run_task(Task::perform(
                async move {
                    presswork_client::look_up(&url, "application/json")
                        .await
                        .ok()
                },
                std::convert::identity,
            ))
        };

        assert_eq!(ask("/book"), [Some(Some("found".to_owned()))]);
        assert_eq!(ask("/none"), [Some(None)]);
        assert_eq!(ask("/broken"), [None]);
    }

    #[test]
    fn an_import_shows_the_problem_of_a_file() {
        let mut view = loaded();
        let read = read_import("sources.bib", b"@book{atlas, title = {Atlas");

        let _ = view.update(Message::ImportRead(Some(read)), &connection());

        assert!(view.free());
        assert!(matches!(view.trouble, Some(Trouble::Import(_))));
    }

    #[test]
    fn a_work_without_a_file_gets_a_citation_and_a_file() {
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let mut imported = work(NOTES, "field-notes", "Field Notes");
        imported.editions[0].file = None;
        let _ = view.update(Message::Loaded(Ok(vec![imported])), &connection());

        assert!(matches!(
            clicks(&view, "Cite work").as_slice(),
            [Message::CiteWork(key)] if key == "field-notes"
        ));
        let target = Target::File(NOTES_1455);
        assert!(matches!(
            clicks(&view, "Add its PDF…").as_slice(),
            [Message::Pick(found)] if *found == target
        ));
        let _ = view.update(picked(target, "notes.pdf", 10), &connection());
        assert!(shows(&view, "Add notes.pdf"));
        assert!(shows(
            &view,
            "Presswork uploads the file and reads its pages."
        ));
    }

    #[test]
    fn page_numbers_of_an_edition_get_corrections() {
        let mut view = loaded();
        assert!(matches!(
            clicks(&view, "Page numbers…").as_slice(),
            [Message::EditPageMap(NOTES_1455)]
        ));
        let _ = view.update(Message::EditPageMap(NOTES_1455), &connection());
        assert!(shows(&view, "Page numbers of Field Notes"));
        assert!(shows(&view, "The page numbers come from the PDF file."));

        for message in [
            Message::CorrectionPage("2".to_owned()),
            Message::CorrectionStart("1".to_owned()),
            Message::CorrectionStyle(LabelStyle::LowerRoman),
            Message::AddCorrection,
        ] {
            let _ = view.update(message, &connection());
        }

        assert!(shows(&view, "PDF page 2 is printed page i"));
        assert!(matches!(
            clicks(&view, "Save").as_slice(),
            [Message::SavePageMap]
        ));
        let mut corrected = work(NOTES, "field-notes", "Field Notes");
        corrected.editions[0].corrections = vec![PageRange {
            first_page: 2,
            style: LabelStyle::LowerRoman,
            prefix: String::new(),
            start: 1,
        }];
        let _ = view.update(Message::SavePageMap, &connection());
        let _ = view.update(Message::PageMapSaved(Ok(corrected)), &connection());
        assert!(!shows(&view, "Page numbers of Field Notes"));
        assert_eq!(view.works().unwrap()[0].editions[0].corrections.len(), 1);
    }

    #[test]
    fn a_correction_needs_page_numbers() {
        let mut view = loaded();
        let _ = view.update(Message::EditPageMap(NOTES_1455), &connection());

        let _ = view.update(Message::CorrectionPage("two".to_owned()), &connection());
        let _ = view.update(Message::CorrectionStart("1".to_owned()), &connection());

        assert!(clicks(&view, "Add correction").is_empty());
        let _ = view.update(Message::CorrectionPage("3".to_owned()), &connection());
        assert!(matches!(
            clicks(&view, "Add correction").as_slice(),
            [Message::AddCorrection]
        ));
    }

    #[test]
    fn a_file_that_the_server_reads_shows_its_state() {
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());

        let _ = view.update(
            Message::Loaded(Ok(vec![in_state(FileState::Reading, None)])),
            &connection(),
        );

        assert!(shows(&view, "2 pages"));
        assert!(shows(&view, "The server reads the text of the pages."));
    }

    #[test]
    fn a_file_in_ocr_shows_its_state_and_lets_a_member_correct_the_page_numbers() {
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let mut recognizing = in_state(FileState::Recognizing, None);
        if let Some(file) = &mut recognizing.editions[0].file {
            file.pages_with_text = 1;
        }

        let _ = view.update(Message::Loaded(Ok(vec![recognizing])), &connection());

        assert!(shows(&view, "2 pages, 1 with text"));
        assert!(shows(
            &view,
            "The server finds the text of the scanned pages with OCR."
        ));
        assert!(matches!(
            clicks(&view, "Page numbers…").as_slice(),
            [Message::EditPageMap(NOTES_1455)]
        ));
    }

    #[test]
    fn a_ready_file_shows_the_problem_of_its_ocr() {
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let problem = "OCR did not complete. The pages without a text layer have no text.";

        let _ = view.update(
            Message::Loaded(Ok(vec![in_state(FileState::Ready, Some(problem))])),
            &connection(),
        );

        assert!(shows(&view, "2 pages, 0 with text"));
        assert!(shows(&view, problem));
    }

    #[test]
    fn a_failed_file_shows_the_problem() {
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let problem = "Presswork cannot read the pages of the file. Upload the file again.";

        let _ = view.update(
            Message::Loaded(Ok(vec![
                in_state(FileState::Failed, Some(problem)),
                Work {
                    id: Uuid::from_u128(11),
                    key: "atlas".to_owned(),
                    title: "Atlas".to_owned(),
                    ..in_state(FileState::Failed, None)
                },
            ])),
            &connection(),
        );

        assert!(shows(&view, "The server cannot read the text of the file."));
        let _ = view.update(Message::Select(NOTES), &connection());
        assert!(shows(&view, problem));
    }

    #[test]
    fn a_changed_work_takes_the_place_of_the_old_one() {
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let _ = view.update(
            Message::Loaded(Ok(vec![in_state(FileState::Reading, None)])),
            &connection(),
        );

        assert!(view.changed(work(NOTES, "field-notes", "Field Notes")));
        assert!(shows(&view, "2 pages, 2 with text"));
        assert!(!shows(&view, "The server reads the text of the pages."));
        let elsewhere = Work {
            organization_id: Uuid::from_u128(99),
            ..work(Uuid::from_u128(12), "atlas", "Atlas")
        };
        assert!(!view.changed(elsewhere));
        assert_eq!(view.works().unwrap().len(), 1);
    }

    fn shelf() -> LibraryView {
        let mut atlas = work(Uuid::from_u128(11), "atlas", "Atlas of Presses");
        atlas.creators = vec!["Moxon, Joseph".to_owned()];
        atlas.editions[0].id = Uuid::from_u128(30);
        atlas.editions[0].year = Some(1683);
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let works = vec![work(NOTES, "field-notes", "Field Notes"), atlas];
        let _ = view.update(Message::Loaded(Ok(works)), &connection());
        view
    }

    fn in_size<'a>(
        view: &'a LibraryView,
        size: (f32, f32),
        localizer: &'a Localizer,
    ) -> iced_test::Simulator<'a, Message> {
        iced_test::Simulator::with_size(iced::Settings::default(), size, view.view(localizer))
    }

    fn sends(view: &LibraryView, title: &str, key: Named) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(view.view(&localizer));
        ui.click(title).unwrap();
        let _ = ui.simulate([key_press(key)]);
        ui.into_messages()
            .filter(|message| !matches!(message, Message::Select(_)))
            .collect()
    }

    const NARROW: (f32, f32) = (560.0, 600.0);

    #[test]
    fn a_filter_and_a_sort_change_the_list_and_the_selection() {
        let mut view = shelf();
        assert_eq!(view.selected, Some(Uuid::from_u128(11)));
        assert!(shows(&view, "2 of 2"));
        assert!(matches!(
            chooses(&mut view, Menu::Sort, "By year").as_slice(),
            [Message::Sort(Sort::Year)]
        ));
        let _ = view.update(Message::Sort(Sort::Year), &connection());
        assert_eq!(view.list.sort(), Sort::Year);

        let _ = view.update(Message::Filter("gutenberg".to_owned()), &connection());

        assert!(shows(&view, "1 of 2"));
        assert!(!shows(&view, "Atlas of Presses"));
        assert_eq!(view.selected, Some(NOTES));
        let _ = view.update(Message::Filter("grain".to_owned()), &connection());
        assert!(shows(&view, "No work has all these words."));
        let search = clicks(&view, "Find the words in the pages");
        assert!(matches!(search.as_slice(), [Message::SearchPages]));
        let _ = view.update(Message::SearchPages, &connection());
        assert_eq!((view.part, view.query.as_str()), (Part::Pages, "grain"));
        assert!(shows(&view, "The server looks for the words in the pages."));
    }

    #[test]
    fn a_click_selects_a_work_and_shows_its_details() {
        let mut view = shelf();
        assert!(!shows(&view, "@field-notes"));

        for message in clicks(&view, "Field Notes") {
            let _ = view.update(message, &connection());
        }

        assert_eq!(view.selected, Some(NOTES));
        assert!(shows(&view, "@field-notes"));
        assert!(matches!(
            clicks_on(&view, "library-copy-key").as_slice(),
            [Message::CopyKey(key)] if key == "@field-notes"
        ));
    }

    #[test]
    fn a_right_click_on_a_work_cites_it_or_copies_its_key() {
        for command in ["Cite", "Copy the citation key"] {
            let view = shelf();
            let localizer = Localizer::english();
            let mut ui = simulator(view.view(&localizer));
            assert!(right_click(&mut ui, "Field Notes"));

            ui.click(command).unwrap();

            let messages: Vec<Message> = ui.into_messages().collect();
            assert!(
                match messages.as_slice() {
                    [Message::CiteWork(key)] => command == "Cite" && key == "field-notes",
                    [Message::CopyKey(key)] => command != "Cite" && key == "@field-notes",
                    _ => false,
                },
                "{messages:?}"
            );
        }
    }

    #[test]
    fn the_keys_move_the_selection_open_the_file_and_write_a_filter() {
        let mut view = shelf();
        let first = "Atlas of Presses";

        assert!(matches!(
            sends(&view, first, Named::ArrowDown).as_slice(),
            [Message::Step(NOTES)]
        ));
        assert!(matches!(
            sends(&view, first, Named::Enter).as_slice(),
            [Message::Read(edition, None)] if *edition == Uuid::from_u128(30)
        ));
        assert!(matches!(
            view.on_key(Key::Words("f".to_owned()), false),
            Some(Message::Type(words)) if words == "f"
        ));
        let _ = view.update(Message::Type("f".to_owned()), &connection());
        let _ = view.update(Message::Type("i".to_owned()), &connection());
        assert_eq!(view.list.filter(), "fi");
        assert!(matches!(
            view.on_key(Key::Escape, false),
            Some(Message::Filter(filter)) if filter.is_empty()
        ));
    }

    #[test]
    fn escape_closes_the_nearest_thing_first() {
        let mut view = shelf();
        assert!(view.on_key(Key::Escape, false).is_none());
        let _ = view.update(Message::Show(Part::Pages), &connection());
        assert!(matches!(
            view.on_key(Key::Escape, false),
            Some(Message::Show(Part::Works))
        ));
        let _ = view.update(Message::Select(NOTES), &connection());
        assert!(matches!(
            view.on_key(Key::Escape, true),
            Some(Message::Back)
        ));
        let _ = view.update(Message::OpenLookup, &connection());
        assert!(matches!(
            view.on_key(Key::Escape, true),
            Some(Message::Cancel)
        ));
        let _ = view.update(Message::Menu(Menu::Add), &connection());
        assert!(matches!(
            view.on_key(Key::Escape, true),
            Some(Message::CloseMenu)
        ));
    }

    #[test]
    fn a_form_keeps_the_keys_until_the_upload_starts() {
        let mut view = shelf();
        let _ = view.update(picked(Target::Work, "scan.pdf", 10), &connection());
        assert!(view.on_key(Key::Move(1), false).is_none());
        assert!(view.on_key(Key::Words("a".to_owned()), false).is_none());
        assert!(matches!(
            view.on_key(Key::Open, false),
            Some(Message::Upload)
        ));

        let _ = view.update(Message::Upload, &connection());

        assert!(view.on_key(Key::Open, false).is_none());
        assert!(view.on_key(Key::Escape, false).is_none());
    }

    #[test]
    fn a_form_stays_beside_the_list_in_a_wide_window() {
        let mut view = shelf();

        let _ = view.update(picked(Target::Work, "scan.pdf", 10), &connection());

        assert!(shows(&view, "Add scan.pdf"));
        assert!(shows(&view, "Field Notes"));
        assert!(clicks(&view, "Field Notes").is_empty());
    }

    #[test]
    fn the_details_replace_the_list_in_a_narrow_window() {
        let localizer = Localizer::english();
        let mut view = shelf();
        let mut list = in_size(&view, NARROW, &localizer);
        assert!(list.find("Atlas of Presses").is_ok());
        assert!(list.find("Editions").is_err());
        drop(list);

        let _ = view.update(Message::Select(NOTES), &connection());

        let mut details = in_size(&view, NARROW, &localizer);
        assert!(details.find("Editions").is_ok());
        assert!(details.find("Atlas of Presses").is_err());
        details.click("All works").unwrap();
        let messages: Vec<Message> = details.into_messages().collect();
        assert!(matches!(messages.as_slice(), [Message::Back]));
        let _ = view.update(Message::Back, &connection());
        let mut list = in_size(&view, NARROW, &localizer);
        assert!(list.find("Atlas of Presses").is_ok());
    }

    #[test]
    fn a_list_of_500_works_builds_only_the_rows_that_show() {
        let works = (0..500)
            .map(|number| {
                let id = Uuid::from_u128(1000 + number);
                work(id, &format!("work-{number}"), &format!("Work {number:03}"))
            })
            .collect();
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());

        let _ = view.update(Message::Loaded(Ok(works)), &connection());

        assert!(shows(&view, "500 of 500"));
        assert!(shows(&view, "Work 001"));
        assert!(!shows(&view, "Work 100"));
        let _ = view.update(Message::Scrolled(4400.0, 440.0), &connection());
        assert!(shows(&view, "Work 100"));
        assert!(!shows(&view, "Work 001"));
    }

    #[test]
    fn a_library_that_does_not_load_can_try_again() {
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let _ = view.update(Message::Loaded(Err(Problem::Status(503))), &connection());
        assert!(shows(&view, "The server answered with the status 503."));

        let messages = clicks(&view, "Try again");

        assert!(matches!(messages.as_slice(), [Message::Reload]));
        let task = view.update(Message::Reload, &connection());
        assert!(task.units() > 0);
        assert!(waits(view.view(&Localizer::english())));
    }

    #[test]
    fn the_first_works_move_nothing_in_the_library() {
        fn place(view: &LibraryView, id: &'static str) -> iced::Rectangle {
            let localizer = Localizer::english();
            let mut ui = iced_test::Simulator::with_size(
                iced::Settings::default(),
                Size::new(1280.0, 800.0),
                view.view(&localizer),
            );
            ui.find(iced_test::selector::id(id)).unwrap().bounds()
        }
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let before = place(&view, FILTER_INPUT);

        let works = vec![work(NOTES, "field-notes", "Field Notes")];
        let _ = view.update(Message::Loaded(Ok(works)), &connection());

        assert_eq!(place(&view, FILTER_INPUT), before);
    }

    #[test]
    fn a_new_work_is_selected_when_the_filter_hides_it() {
        let mut view = shelf();
        let _ = view.update(Message::Filter("atlas".to_owned()), &connection());
        let paper = work(Uuid::from_u128(12), "paper", "Paper");

        let _ = view.update(Message::Uploaded(Ok(paper)), &connection());

        assert_eq!(view.selected, Some(Uuid::from_u128(12)));
        assert_eq!(view.list.filter(), "");
    }

    #[test]
    fn a_message_of_the_library_closes_on_request() {
        let mut view = loaded();
        let _ = view.update(Message::Changed(Err(Problem::Status(409))), &connection());

        assert!(matches!(
            clicks_on(&view, "library-dismiss").as_slice(),
            [Message::Dismiss]
        ));
        let _ = view.update(Message::Dismiss, &connection());

        assert!(!shows(&view, "The server answered with the status 409."));
    }

    fn json(value: impl serde::Serialize) -> serde_json::Value {
        serde_json::to_value(value).unwrap()
    }

    fn both_editions() -> Work {
        let mut notes = work(NOTES, "field-notes", "Field Notes");
        notes
            .editions
            .push(edition(NOTES_1922, 1922, false, Some(ready_file())));
        notes
    }

    fn server() -> Connection {
        let notes = || work(NOTES, "field-notes", "Field Notes");
        let base = serve(vec![
            Route::json(
                &format!("GET /api/v1/organizations/{PRESS}/works"),
                &json([notes()]),
            ),
            Route::json(
                &format!("GET /api/v1/organizations/{PRESS}/library/search"),
                &json([hit(true)]),
            ),
            Route::json(
                &format!("POST /api/v1/organizations/{PRESS}/works"),
                &json(notes()),
            ),
            Route::json(
                &format!("POST /api/v1/works/{NOTES}/editions"),
                &json(edition(NOTES_1922, 1922, false, None)),
            ),
            Route::new(
                &format!("GET /api/v1/editions/{NOTES_1455}/file"),
                presswork_ocr::testing::pdf(&[presswork_ocr::testing::lines(&["Good paper."])]),
            ),
            Route::json(
                &format!("PUT /api/v1/editions/{NOTES_1455}/file"),
                &json(notes()),
            ),
            Route::json(
                &format!("PUT /api/v1/editions/{NOTES_1922}/file"),
                &json(both_editions()),
            ),
            Route::json(
                &format!("POST /api/v1/editions/{NOTES_1922}/standard"),
                &json(both_editions()),
            ),
            Route::json(
                &format!("PUT /api/v1/editions/{NOTES_1455}/page-map"),
                &json(notes()),
            ),
        ]);
        Connection {
            api: Api::new(&base).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    #[test]
    fn the_works_come_from_the_server() {
        let connection = server();
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());

        let loaded = run_task(view.load(&connection));

        assert!(
            matches!(loaded.as_slice(), [Message::Loaded(Ok(works))] if works.len() == 1),
            "{loaded:?}"
        );
    }

    /// The notes and the corrections of the text come from the server with the file.
    fn comes_with_the_file(message: &Message) -> bool {
        use pdf_view::Message::{Notes, Scan};
        matches!(message, Message::Reader(_, Notes(_) | Scan(_)))
    }

    fn quotation(key: &str) -> QuotedText {
        QuotedText {
            key: key.to_owned(),
            citation: Some("p. 1".to_owned()),
            text: "Good paper".to_owned(),
            source: presswork_typst::SourceRange::Main(0..12),
            citation_text: format!("@{key}[p. 1]"),
            citation_source: presswork_typst::SourceRange::Main(13..30),
        }
    }

    fn with_quotations(state: QuotationState) -> LibraryView {
        let connection = connection();
        let mut view = loaded();
        let _ = view.update(Message::Show(Part::Quotations), &connection);
        let known = vec![quotation("field-notes"), quotation("lost")];
        let _ = view.check_quotations(known, false, &connection);
        assert!(shows(
            &view,
            "The server compares the quotations with the library."
        ));
        let checks = vec![QuotationCheck {
            state,
            edition_id: Some(NOTES_1455),
            page: Some(2),
            label: Some("2".to_owned()),
            text: None,
        }];
        let checked = quotation_view::Message::Checked(view.quotations().run(), Ok(checks));
        let _ = view.update(Message::Quotations(checked), &connection);
        view
    }

    #[test]
    fn the_quotations_have_their_own_list_in_the_library() {
        let mut view = with_quotations(QuotationState::OtherPage);

        assert!(view.shows_quotations());
        assert!(shows(&view, "1 of 1 need a check"));
        assert!(shows(
            &view,
            "Select a quotation to compare it with the page."
        ));
        assert!(matches!(
            clicks(&view, "Good paper").as_slice(),
            [Message::Quotations(quotation_view::Message::Select(0))]
        ));
        assert!(matches!(
            clicks_on(&view, "quotations-check-again").as_slice(),
            [Message::Quotations(quotation_view::Message::Check)]
        ));
        let same = view.check_quotations(vec![quotation("field-notes")], false, &connection());
        assert_eq!(run_task(same).len(), 0);

        let checked = quotation_view::Message::Checked(
            view.quotations().run(),
            Err(Problem::Refused("The server is busy.".to_owned())),
        );
        let _ = view.update(Message::Quotations(checked), &connection());
        assert!(shows(&view, "The server is busy."));
    }

    #[test]
    fn the_keys_move_through_the_quotations() {
        let mut view = with_quotations(QuotationState::NotFound);

        assert!(view.on_key(Key::Open, false).is_none());
        assert!(view.on_key(Key::Words("a".to_owned()), false).is_none());
        let Some(select) = view.on_key(Key::Move(1), false) else {
            panic!("the arrow selects the quotation");
        };
        let _ = view.update(select, &connection());
        assert!(matches!(
            view.on_key(Key::Open, false),
            Some(Message::Quotations(quotation_view::Message::Go(0)))
        ));
        assert!(matches!(
            view.on_key(Key::Escape, false),
            Some(Message::Show(Part::Works))
        ));
    }

    #[test]
    fn a_narrow_window_shows_the_quotation_in_place_of_the_list() {
        let localizer = Localizer::english();
        let mut view = with_quotations(QuotationState::NotFound);
        let select = Message::Quotations(quotation_view::Message::Select(0));
        let _ = view.update(select, &connection());

        let mut ui = in_size(&view, NARROW, &localizer);
        assert!(ui.find("In the document").is_ok());
        ui.click("All quotations").unwrap();
        let back: Vec<Message> = ui.into_messages().collect();
        assert!(matches!(back.as_slice(), [Message::Back]), "{back:?}");

        let _ = view.update(Message::Back, &connection());
        assert!(
            in_size(&view, NARROW, &localizer)
                .find("In the document")
                .is_err()
        );
    }

    #[test]
    fn a_file_opens_in_the_reader_and_closes_again() {
        let connection = server();
        let mut view = loaded();
        assert!(matches!(
            clicks(&view, "Read").as_slice(),
            [Message::Read(NOTES_1455, None)]
        ));

        let task = view.update(Message::Read(NOTES_1455, None), &connection);
        assert!(waits(view.view(&Localizer::english())));
        let mut opened = run_task(task);
        opened.retain(|message| !comes_with_the_file(message));
        assert!(
            matches!(
                opened.as_slice(),
                [Message::Reader(
                    NOTES_1455,
                    pdf_view::Message::Opened(Ok(_))
                )]
            ),
            "{opened:?}"
        );
        for message in opened {
            let _ = view.update(message, &connection);
        }
        assert!(shows(&view, "Cite this page"));
        assert_eq!(
            view.reader_citation().as_deref(),
            Some("@field-notes[p. 1]")
        );

        let other = Message::Reader(NOTES_1922, pdf_view::Message::Close);
        let _ = view.update(other, &connection);
        assert!(view.close_reader().is_some());
        let close = clicks(&view, "Library");
        for message in close {
            let _ = view.update(message, &connection);
        }
        assert!(view.close_reader().is_none());
        assert!(shows(&view, "Library · Field Press"));
    }

    #[test]
    fn a_search_result_opens_its_page() {
        let connection = server();
        let mut view = loaded();
        let _ = view.update(Message::Show(Part::Pages), &connection);
        let _ = view.update(Message::Found(Ok(vec![hit(true)])), &connection);

        for place in ["Field Notes", "p. iii", "The fine grain of the paper"] {
            assert!(matches!(
                clicks(&view, place).as_slice(),
                [Message::Read(NOTES_1455, Some(3))]
            ));
        }
    }

    #[test]
    fn the_menu_of_a_result_shows_its_work() {
        let connection = server();
        let mut view = loaded();
        let _ = view.update(Message::Show(Part::Pages), &connection);
        let _ = view.update(Message::Found(Ok(vec![hit(true)])), &connection);

        let localizer = Localizer::english();
        let ui = simulator(view.view(&localizer));
        let asked = from_menu(ui, "The fine grain of the paper", "Show the work");

        assert!(matches!(asked.as_slice(), [Message::Select(NOTES)]));
    }

    #[test]
    fn a_file_that_the_server_does_not_give_shows_the_problem() {
        let connection = server();
        let mut view = loaded();
        let _ = view.update(Message::Changed(Ok(both_editions())), &connection);

        let mut failed = run_task(view.update(Message::Read(NOTES_1922, None), &connection));
        failed.retain(|message| !comes_with_the_file(message));

        assert!(matches!(
            failed.as_slice(),
            [Message::Reader(
                NOTES_1922,
                pdf_view::Message::Opened(Err(pdf_view::Trouble::Server(_)))
            )]
        ));
        assert_eq!(view.reader_citation(), None);
    }

    #[test]
    fn the_hits_belong_to_the_last_search() {
        let connection = server();
        let mut view = loaded();
        let _ = view.update(Message::Query("paper".to_owned()), &connection);
        let slow = view.update(Message::Search, &connection);
        let _ = view.update(Message::Query("grain".to_owned()), &connection);
        let last = view.update(Message::Search, &connection);

        assert!(run_task(slow).is_empty());
        assert!(matches!(
            run_task(last).as_slice(),
            [Message::Found(Ok(hits))] if *hits == [hit(true)]
        ));
    }

    #[test]
    fn a_search_stops_with_the_library_of_its_organization() {
        let connection = server();
        let mut view = loaded();
        let _ = view.update(Message::Query("grain".to_owned()), &connection);
        let search = view.update(Message::Search, &connection);
        let list = view.load(&connection);
        drop(view);

        assert!(run_task(search).is_empty());
        assert!(run_task(list).is_empty());
    }

    #[test]
    fn a_search_asks_the_server_and_an_empty_search_clears_the_hits() {
        let connection = server();
        let mut view = loaded();
        let _ = view.update(Message::Query("grain".to_owned()), &connection);

        let found = run_task(view.update(Message::Search, &connection));
        let [Message::Found(Ok(hits))] = found.as_slice() else {
            panic!("{found:?}");
        };
        assert_eq!(*hits, [hit(true)]);
        let _ = view.update(Message::Found(Ok(hits.clone())), &connection);
        let _ = view.update(Message::Query("  ".to_owned()), &connection);
        let cleared = run_task(view.update(Message::Search, &connection));

        assert_eq!(cleared.len(), 0);
        assert!(view.hits.is_none());
    }

    #[test]
    fn a_new_work_goes_to_the_server_and_then_its_file() {
        let connection = server();
        let mut view = LibraryView::new(PRESS, "Field Press".to_owned());
        let _ = view.update(picked(Target::Work, "Field_Notes.PDF", 10), &connection);
        let _ = view.update(Message::Year("1455".to_owned()), &connection);

        let created = run_task(view.update(Message::Upload, &connection));
        let [Message::Created(Ok(work))] = created.as_slice() else {
            panic!("{created:?}");
        };
        assert_eq!(run_task(view.update(Message::Upload, &connection)).len(), 0);
        let uploaded = run_task(view.update(Message::Created(Ok(work.clone())), &connection));
        let [Message::Uploaded(Ok(work))] = uploaded.as_slice() else {
            panic!("{uploaded:?}");
        };
        let _ = view.update(Message::Uploaded(Ok(work.clone())), &connection);

        assert!(view.draft.is_none());
        assert_eq!(view.works().map(<[Work]>::len), Some(1));
    }

    #[test]
    fn a_new_edition_goes_to_the_server_and_then_its_file() {
        let connection = server();
        let mut view = loaded();
        let _ = view.update(
            picked(Target::Edition(NOTES), "notes-1922.pdf", 10),
            &connection,
        );
        let _ = view.update(Message::Year("1922".to_owned()), &connection);

        let added = run_task(view.update(Message::Upload, &connection));
        let [Message::EditionAdded(Ok(added))] = added.as_slice() else {
            panic!("{added:?}");
        };
        let uploaded = run_task(view.update(Message::EditionAdded(Ok(added.clone())), &connection));

        assert_eq!(view.works().unwrap()[0].editions.len(), 2);
        assert!(
            matches!(uploaded.as_slice(), [Message::Uploaded(Ok(work))] if *work == both_editions()),
            "{uploaded:?}"
        );
    }

    #[test]
    fn a_failed_file_can_go_again_without_a_new_work() {
        let connection = server();
        let mut view = loaded();
        let _ = view.update(picked(Target::Work, "Field_Notes.pdf", 10), &connection);
        let _ = view.update(Message::Year("1455".to_owned()), &connection);
        let _ = view.update(
            Message::Created(Ok(work(NOTES, "field-notes", "Field Notes"))),
            &connection,
        );
        let _ = view.update(Message::Uploaded(Err(Problem::Unreachable)), &connection);

        let again = run_task(view.update(Message::Upload, &connection));

        assert!(
            matches!(again.as_slice(), [Message::Uploaded(Ok(_))]),
            "{again:?}"
        );
    }

    #[test]
    fn make_standard_asks_the_server() {
        let connection = server();
        let mut view = loaded();

        let changed = run_task(view.update(Message::MakeStandard(NOTES_1922), &connection));
        let [Message::Changed(Ok(work))] = changed.as_slice() else {
            panic!("{changed:?}");
        };
        let _ = view.update(Message::Changed(Ok(work.clone())), &connection);

        assert_eq!(view.works().unwrap()[0].editions.len(), 2);
    }

    #[test]
    fn the_page_map_goes_to_the_server() {
        let connection = server();
        let mut view = loaded();
        let _ = view.update(Message::EditPageMap(NOTES_1455), &connection);
        let _ = view.update(Message::CorrectionPage("3".to_owned()), &connection);
        let _ = view.update(Message::AddCorrection, &connection);

        let saved = run_task(view.update(Message::SavePageMap, &connection));
        let [Message::PageMapSaved(Ok(work))] = saved.as_slice() else {
            panic!("{saved:?}");
        };
        let _ = view.update(Message::PageMapSaved(Ok(work.clone())), &connection);

        assert!(view.page_form.is_none());
        assert_eq!(
            run_task(view.update(Message::SavePageMap, &connection)).len(),
            0
        );
    }

    #[test]
    fn a_failed_page_map_keeps_the_form_and_shows_the_problem() {
        let mut view = loaded();
        let _ = view.update(Message::EditPageMap(NOTES_1455), &connection());
        let _ = view.update(Message::SavePageMap, &connection());

        let _ = view.update(
            Message::PageMapSaved(Err(Problem::Status(500))),
            &connection(),
        );

        assert!(view.page_form.as_ref().is_some_and(|form| !form.sending));
        assert!(shows(&view, "The server answered with the status 500."));
        let _ = view.update(Message::Cancel, &connection());
        assert!(view.page_form.is_none());
    }

    #[test]
    fn a_correction_can_be_removed() {
        let mut view = loaded();
        let _ = view.update(Message::EditPageMap(NOTES_1455), &connection());
        let _ = view.update(Message::CorrectionPage("3".to_owned()), &connection());
        let _ = view.update(Message::AddCorrection, &connection());

        let _ = view.update(Message::RemoveCorrection(5), &connection());
        assert_eq!(view.page_form.as_ref().unwrap().corrections.len(), 1);
        let _ = view.update(Message::RemoveCorrection(0), &connection());

        assert_eq!(view.page_form.as_ref().unwrap().corrections.len(), 0);
    }

    #[test]
    fn an_unknown_edition_opens_no_page_form() {
        let mut view = loaded();

        let _ = view.update(Message::EditPageMap(Uuid::nil()), &connection());
        let _ = view.update(Message::AddCorrection, &connection());

        assert!(view.page_form.is_none());
    }

    #[test]
    fn a_failed_list_and_a_failed_change_show_the_problem() {
        let mut view = loaded();

        let _ = view.update(Message::Changed(Err(Problem::Status(409))), &connection());
        assert!(shows(&view, "The server answered with the status 409."));
        let _ = view.update(Message::Loaded(Err(Problem::Status(503))), &connection());

        assert!(shows(&view, "The server answered with the status 503."));
    }

    #[test]
    fn a_work_of_another_organization_is_not_kept() {
        let mut view = loaded();
        let mut other = work(Uuid::from_u128(99), "other", "Other");
        other.organization_id = Uuid::nil();

        assert!(!view.changed(other));
        assert_eq!(view.works().map(<[Work]>::len), Some(1));
    }

    #[test]
    fn a_cancelled_pick_and_a_citation_change_nothing() {
        let mut view = loaded();

        let _ = view.update(Message::Picked(Target::Work, None), &connection());
        let _ = view.update(Message::Cite(hit(true)), &connection());
        let _ = view.update(Message::Title("Ignored".to_owned()), &connection());

        assert!(view.draft.is_none());
        assert!(view.free());
    }
}
