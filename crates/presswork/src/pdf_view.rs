use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use iced::alignment::{Horizontal, Vertical};
use iced::futures::channel::oneshot;
use iced::widget::scrollable::{AbsoluteOffset, Direction, Viewport as ScrollView};
use iced::widget::{
    Column, Id, Row, button, column, container, image, operation, pin, responsive, row, rule,
    space, stack, tooltip,
};
use iced::{
    Color, ContentFit, Element, Fill, FillPortion, Length, Padding, Point, Rectangle, Size, Task,
    window,
};
use presswork_api::{Edition, NewTextFix, PageArea, PageRange};
use presswork_i18n::numbers;
use presswork_language::{Dictionaries, joined_lines};
use presswork_library::page_labels;
use presswork_ocr::{Area, Destination, Link, Ocrs, PageImage, PageText, PdfReader, Target};
use presswork_typst::markup_text;
use presswork_ui::color::LIGHT;
use presswork_ui::confirm::confirms;
use presswork_ui::context_menu::{Entry, context_menu};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::middle::keeps_the_middle;
use presswork_ui::number_field::number_field;
use presswork_ui::scale::scale;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog_button, scrollable, scrollbar, small_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::zoom::{percent, zoom as zoom_area};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::pdf_contents::{self, Contents};
use crate::pdf_frame::{Cutout, Framing};
use crate::pdf_keys::{ReaderKey, reader_keys};
use crate::pdf_notes::{self, Notes, place_of};
use crate::pdf_page::{self, Gesture};
use crate::right_click::entry;
use crate::scan_text::{self, ScanText};
use crate::server_dialog::{Connection, Problem, problem, problem_text};

mod scan;

const PX_PER_PT: f32 = 96.0 / 72.0;
const DENSITY: f32 = 2.0;
const SMALLEST_DENSITY: f32 = 1.5;
const LARGEST_DENSITY: f32 = 3.0;
const STEPS: [u16; 11] = [25, 50, 67, 75, 90, 100, 125, 150, 200, 300, 400];
const FULL_SIZE: u16 = 100;
const PADDING: f32 = 32.0;
const PAGE_GAP: f32 = 24.0;
const SCROLLBAR_SPACE: f32 = 12.0;
const SMALLEST_SCALE: f32 = 0.2;
const LARGEST_SCALE: f32 = 6.0;
const SCAN_SCALE: f32 = 200.0 / 72.0;
const FIRST_PAGES: usize = 3;
const PAGES_SHARE: u16 = 3;
const NOTES_SHARE: u16 = 2;
const KEPT_AROUND: usize = 2;
const READ_AT: f32 = 1.0 / 3.0;
const SAME: f32 = 0.5;
const PAGE_INPUT_WIDTH: f32 = 64.0;
const PERCENT_WIDTH: f32 = 48.0;
const FIND_WIDTH: f32 = 220.0;
/// The width that all tools need in one row.
const ONE_ROW: f32 = 920.0;
const LINE: f32 = 48.0;
/// The part of the window that a key for a page moves the text. The last lines stay in view.
const PAGE_STEP: f32 = 0.9;
const MOST_PLACES: usize = 100;
const SELECTION_ALPHA: f32 = 0.3;
const MATCH: Color = Color::from_rgb(1.0, 0.6, 0.1);
const MATCH_ALPHA: f32 = 0.22;
const CURRENT_MATCH_ALPHA: f32 = 0.45;
const HIGHLIGHT: Color = Color::from_rgb(1.0, 0.84, 0.1);
const HIGHLIGHT_ALPHA: f32 = 0.22;
const SELECTED_HIGHLIGHT_ALPHA: f32 = 0.42;
/// The sign on a highlight with a comment.
const SIGN: f32 = 14.0;
const SIGN_GROUND: Color = Color::from_rgb(1.0, 0.84, 0.1);

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 36] = [
    "reader-scan",
    "reader-recognize",
    "reader-recognize-files",
    "reader-recognizing",
    "reader-recognize-failed",
    "reader-beside",
    "reader-detach",
    "reader-insert",
    "reader-insert-page",
    "reader-no-text",
    "library-read",
    "reader-back",
    "reader-not-pdf",
    "reader-page-count",
    "reader-page-place",
    "reader-find",
    "reader-matches",
    "reader-no-matches",
    "reader-searching",
    "reader-copy",
    "reader-cite-page",
    "reader-cite-quotation",
    "reader-contents",
    "reader-go-back",
    "reader-zoom-in",
    "reader-zoom-out",
    "reader-fit-width",
    "reader-fit-page",
    "reader-previous-match",
    "reader-next-match",
    "reader-open-link",
    "reader-copy-link",
    "reader-go-to-page",
    "reader-lift",
    "reader-lift-hint",
    "reader-lift-failed",
];

#[derive(Debug, Clone)]
pub(crate) enum Trouble {
    Server(Problem),
    File,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Viewport {
    top: f32,
    height: f32,
    width: f32,
    content: Size,
}

impl From<ScrollView> for Viewport {
    fn from(view: ScrollView) -> Self {
        let bounds = view.bounds();
        Self {
            top: view.absolute_offset().y,
            height: bounds.height,
            width: bounds.width,
            content: view.content_bounds().size(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Opened(Result<PdfReader, Trouble>),
    Drawn(usize, f32, Option<image::Handle>),
    Loaded(u64),
    /// An answer about the file with this number. The file can change before it comes.
    Answer(u64, Box<Message>),
    TextRead(usize, Option<Arc<PageText>>),
    LinksRead(usize, Option<Vec<Link>>),
    Scrolled(Viewport),
    Density(f32),
    ZoomIn,
    ZoomOut,
    ZoomTo(u16),
    ZoomBy(f32),
    FitWidth,
    FitPage,
    PageInput(String),
    GoToPage,
    Gesture(usize, Gesture),
    Query(String),
    Find,
    NextMatch,
    PreviousMatch,
    Copy,
    CopyText(String),
    Highlight,
    Comment,
    Contents(pdf_contents::Message),
    Follow(Target),
    Back,
    Key(ReaderKey),
    /// Escape beside the text does not close the file.
    Cancel,
    /// The app opens this address in the browser.
    OpenAddress(String),
    Notes(pdf_notes::Message),
    Scan(scan_text::Message),
    /// The app writes this correction of a scan into the project.
    KeepFix(NewTextFix),
    /// The app shows the list of the dictionaries.
    Dictionaries,
    Cite,
    Insert,
    /// Starts or stops the frame around a table.
    Lift,
    Cut(Option<Arc<Cutout>>),
    /// The app reads the table in this part of a page.
    Lifted(Arc<Cutout>),
    /// Moves the pages to a different place of the application.
    Show(Spot),
    Recognize,
    Recognized(usize, Option<Arc<PageText>>),
    Escape,
    Close,
}

/// Where the pages of a source show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spot {
    Research,
    /// The pane next to the text.
    Beside,
    Window,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zoom {
    FitWidth,
    FitPage,
    Percent(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Recognition {
    Missing,
    Loading,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Insertion {
    pub(crate) text: String,
    pub(crate) is_page: bool,
    pub(crate) starts_paragraph: bool,
}

#[derive(Debug)]
enum State {
    Loading,
    Ready(PdfReader),
    Failed(Trouble),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    page: usize,
    within: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Letters {
    page: usize,
    from: usize,
    to: usize,
}

#[derive(Debug)]
struct Search {
    words: String,
    from_page: usize,
    next_page: usize,
    found: Vec<Letters>,
    current: Option<usize>,
}

#[derive(Debug)]
pub(crate) struct PdfView {
    edition: Uuid,
    title: String,
    key: Option<String>,
    corrections: Vec<PageRange>,
    state: State,
    labels: Vec<String>,
    zoom: Zoom,
    density: f32,
    viewport: Option<Viewport>,
    /// Two files can be open at the same time, so each has its own identifiers.
    pages: Id,
    find_input: Id,
    place: Place,
    images: HashMap<usize, (f32, image::Handle)>,
    /// The last image stays below the new one until that one is loaded.
    before: HashMap<usize, image::Handle>,
    file: u64,
    drawings: u64,
    drawing: HashSet<usize>,
    blank: HashSet<usize>,
    texts: HashMap<usize, Arc<PageText>>,
    reading: HashSet<usize>,
    links: HashMap<usize, Vec<Link>>,
    finding_links: HashSet<usize>,
    /// The places that the person left through a link or the table of contents.
    left: Vec<Place>,
    contents: Contents,
    menu_at: Option<(usize, Point)>,
    pressed: Option<(usize, usize)>,
    selection: Option<Letters>,
    /// The selection that comes from the check of the recognized text. It is not a quotation.
    to_check: Option<Letters>,
    framing: Framing,
    page_input: Option<String>,
    query: String,
    search: Option<Search>,
    notes: Notes,
    scan: ScanText,
    wanted: Option<scan::Wanted>,
    is_local: bool,
    engine: Option<Arc<Ocrs>>,
    recognition: Recognition,
    recognizing: Option<usize>,
    recognized: HashSet<usize>,
    dictionaries: Arc<Dictionaries>,
}

impl PdfView {
    pub(crate) fn local(title: String) -> Self {
        Self {
            is_local: true,
            ..Self::empty(Uuid::nil(), title)
        }
    }

    pub(crate) fn read_file(file: PathBuf) -> Task<Message> {
        let read = move || {
            let bytes = std::fs::read(&file).map_err(|error| {
                tracing::warn!(%error, "The PDF file was not read");
                Trouble::File
            })?;
            open_reader(bytes)
        };
        Task::batch([
            window_density(),
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(read)
                        .await
                        .unwrap_or(Err(Trouble::File))
                },
                Message::Opened,
            ),
        ])
    }

    pub(crate) fn new(
        edition: &Edition,
        title: String,
        key: Option<String>,
        page: Option<u32>,
    ) -> Self {
        let page = page
            .and_then(|page| usize::try_from(page).ok())
            .map_or(0, |page| page.saturating_sub(1));
        Self {
            key,
            corrections: edition.corrections.clone(),
            place: Place { page, within: 0.0 },
            ..Self::empty(edition.id, title)
        }
    }

    fn empty(edition: Uuid, title: String) -> Self {
        Self {
            edition,
            title,
            key: None,
            corrections: Vec::new(),
            state: State::Loading,
            labels: Vec::new(),
            zoom: Zoom::FitWidth,
            pages: Id::unique(),
            find_input: Id::unique(),
            density: DENSITY,
            viewport: None,
            place: Place {
                page: 0,
                within: 0.0,
            },
            images: HashMap::new(),
            before: HashMap::new(),
            file: 0,
            drawings: 0,
            drawing: HashSet::new(),
            blank: HashSet::new(),
            texts: HashMap::new(),
            reading: HashSet::new(),
            links: HashMap::new(),
            finding_links: HashSet::new(),
            left: Vec::new(),
            contents: Contents::default(),
            menu_at: None,
            pressed: None,
            selection: None,
            to_check: None,
            framing: Framing::Off,
            page_input: None,
            query: String::new(),
            search: None,
            notes: Notes::default(),
            scan: ScanText::default(),
            wanted: None,
            is_local: false,
            engine: None,
            recognition: Recognition::Missing,
            dictionaries: Arc::default(),
            recognizing: None,
            recognized: HashSet::new(),
        }
    }

    pub(crate) fn load(&mut self, connection: &Connection) -> Task<Message> {
        let notes = self
            .notes
            .load(self.edition, connection)
            .map(Message::Notes);
        let fixes = self.scan.load(self.edition, connection).map(Message::Scan);
        let Connection { api, token, .. } = connection.clone();
        let edition = self.edition;
        let file = Task::perform(
            async move {
                let file = api
                    .library_file(&token, edition)
                    .await
                    .map_err(|error| Trouble::Server(problem(error)))?;
                tokio::task::spawn_blocking(move || open_reader(file))
                    .await
                    .unwrap_or(Err(Trouble::File))
            },
            Message::Opened,
        );
        Task::batch([window_density(), file, notes, fixes])
    }

    pub(crate) fn edition(&self) -> Uuid {
        self.edition
    }

    pub(crate) fn citation(&self) -> Option<String> {
        let key = self.key.as_ref()?;
        let page = self
            .selection
            .map_or_else(|| self.current_page(), |selection| selection.page);
        let page = format!("@{key}[p. {}]", self.label(page));
        let words = self.selected_text();
        if words.is_empty() || self.quoted().is_none() {
            return Some(page);
        }
        Some(quotation(&words, &page))
    }

    pub(crate) fn set_engine(&mut self, engine: Arc<Ocrs>) -> Task<Message> {
        self.engine = Some(engine);
        self.recognize()
    }

    /// The words that decide if a hyphen at the end of a line stays.
    pub(crate) fn set_dictionaries(&mut self, dictionaries: Arc<Dictionaries>) {
        if Arc::ptr_eq(&self.dictionaries, &dictionaries) {
            return;
        }
        self.dictionaries = dictionaries;
        self.check_scan_text_again();
    }

    pub(crate) fn set_recognition(&mut self, recognition: Recognition) {
        self.recognition = recognition;
    }

    fn is_scan(&self, page: usize) -> bool {
        self.is_local && self.texts.get(&page).is_some_and(|text| text.is_empty())
    }

    fn recognize(&mut self) -> Task<Message> {
        let page = self.current_page();
        let (Some(engine), State::Ready(reader)) = (&self.engine, &self.state) else {
            return Task::none();
        };
        let is_open = self.recognizing.is_none() && !self.recognized.contains(&page);
        if !is_open || !self.is_scan(page) {
            return Task::none();
        }
        let width = self.sizes().get(page).map_or(0.0, |(width, _)| *width);
        let (sender, receiver) = oneshot::channel();
        reader.image(page, SCAN_SCALE, move |image| {
            let _ = sender.send(image);
        });
        let engine = Arc::clone(engine);
        self.recognizing = Some(page);
        self.ask(
            async move {
                let image = receiver.await.ok()?;
                let read = move || engine.read_page(&image, width);
                match tokio::task::spawn_blocking(read).await {
                    Ok(Ok(text)) => Some(Arc::new(text)),
                    Ok(Err(error)) => {
                        tracing::warn!(%error, "The text of the scan was not read");
                        None
                    }
                    Err(error) => {
                        tracing::error!(%error, "The text recognition stopped");
                        None
                    }
                }
            },
            move |text| Message::Recognized(page, text),
        )
    }

    fn scan_line<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let page = self.current_page();
        if !self.is_scan(page) || self.recognized.contains(&page) {
            return None;
        }
        let note = |words: String| {
            text(words)
                .size(font_size::SMALL)
                .style(style::muted)
                .width(Fill)
        };
        if self.recognizing.is_some() || self.engine.is_some() {
            return Some(note(localizer.text("reader-recognizing")).into());
        }
        let words = match &self.recognition {
            Recognition::Loading => {
                return Some(note(localizer.text("reader-recognize-files")).into());
            }
            Recognition::Missing => localizer.text("reader-scan"),
            Recognition::Failed(reason) => {
                let mut args = FluentArgs::new();
                args.set("reason", reason.clone());
                localizer.format("reader-recognize-failed", &args)
            }
        };
        let start = small_button(localizer.text("reader-recognize"), style::secondary)
            .on_press(Message::Recognize);
        Some(
            row![note(words), start]
                .spacing(gap::S)
                .align_y(Vertical::Center)
                .into(),
        )
    }

    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn insertion(&self) -> Option<Insertion> {
        let selected = self.selected_paragraphs();
        if !selected.is_empty() && self.quoted().is_some() {
            return Some(Insertion {
                text: in_markup(&selected),
                is_page: false,
                starts_paragraph: false,
            });
        }
        let page = self.current_page();
        let text = self.texts.get(&page)?;
        let found = text.paragraphs();
        if found.paragraphs.is_empty() {
            return None;
        }
        let paragraphs = self.joined(&found.paragraphs, text);
        Some(Insertion {
            text: format!(
                "// {}, p. {}\n{}\n",
                self.title,
                self.label(page),
                in_markup(&paragraphs)
            ),
            is_page: true,
            starts_paragraph: !found.continues,
        })
    }

    pub(crate) fn show_next_page(&mut self) -> Task<Message> {
        let next = self.current_page() + 1;
        if next >= self.sizes().len() {
            return Task::none();
        }
        let shown = self.show(next, 0.0);
        Task::batch([shown, self.fetch_near()])
    }

    pub(crate) fn note_citation(&self, note: Uuid) -> Option<String> {
        let key = self.key.as_ref()?;
        let note = self.notes.find(note)?;
        let page = format!("@{key}[p. {}]", self.label(place_of(note)));
        Some(quotation(&note.quote, &page))
    }

    /// The page in view, counted from 1.
    pub(crate) fn page(&self) -> u32 {
        u32::try_from(self.current_page() + 1).unwrap_or(u32::MAX)
    }

    pub(crate) fn reload_notes(&self) -> Task<Message> {
        self.notes.reload().map(Message::Notes)
    }

    pub(crate) fn open_note(&mut self, note: Uuid) -> Task<Message> {
        match self.notes.want(note) {
            Some(select) => self.notes_message(select),
            None if self.notes.is_loaded() => self.reload_notes(),
            None => Task::none(),
        }
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        let task = match message {
            Message::Answer(file, _) if file != self.file => Task::none(),
            Message::Answer(_, message) => return self.update(*message),
            Message::Scrolled(viewport) => self.scrolled(viewport),
            Message::Density(density) => {
                self.density = density.clamp(SMALLEST_DENSITY, LARGEST_DENSITY);
                Task::none()
            }
            Message::ZoomIn
            | Message::ZoomOut
            | Message::ZoomTo(_)
            | Message::ZoomBy(_)
            | Message::FitWidth => {
                self.set_zoom(&message);
                self.return_to_place().unwrap_or_else(Task::none)
            }
            Message::FitPage => {
                let page = self.current_page();
                self.zoom = Zoom::FitPage;
                self.show(page, 0.0)
            }
            Message::PageInput(page) => {
                self.page_input = Some(page);
                Task::none()
            }
            Message::GoToPage => self.go_to_page(),
            Message::Gesture(page, gesture) => self.gesture(page, gesture),
            Message::Query(query) => {
                self.query = query;
                if self.query.trim().is_empty() {
                    self.search = None;
                }
                Task::none()
            }
            Message::Find => self.find(),
            Message::NextMatch => self.step(1),
            Message::PreviousMatch => self.step(-1),
            Message::Copy => match self.selected_paragraphs() {
                paragraphs if paragraphs.is_empty() => Task::none(),
                paragraphs => iced::clipboard::write(paragraphs.join("\n\n")),
            },
            Message::CopyText(words) => iced::clipboard::write(words),
            Message::Highlight => self.mark(false),
            Message::Comment => self.mark(true),
            Message::Notes(message) => self.notes_message(message),
            Message::Scan(message) => self.scan_message(message),
            Message::Contents(message) => self.contents_message(message),
            Message::Follow(Target::Place(place)) => self.follow(place),
            Message::Follow(Target::Address(address)) => Task::done(Message::OpenAddress(address)),
            Message::Back => match self.left.pop() {
                Some(place) => self.show_place(place),
                None => Task::none(),
            },
            Message::Key(key) => self.key(key),
            Message::Cancel => {
                self.cancel_one();
                Task::none()
            }
            Message::Escape => {
                if self.cancel_one() {
                    Task::none()
                } else {
                    Task::done(Message::Close)
                }
            }
            Message::Cite
            | Message::Insert
            | Message::Show(_)
            | Message::KeepFix(_)
            | Message::Dictionaries
            | Message::Recognize
            | Message::OpenAddress(_)
            | Message::Lifted(_)
            | Message::Close => Task::none(),
            read => self.read(read),
        };
        Task::batch([
            task,
            self.follow_contents(),
            self.follow_scan_text(),
            self.fetch_near(),
            self.recognize(),
        ])
    }

    /// Takes a part of the file that a thread read.
    fn read(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Lift => {
                self.framing = if self.framing.is_on() {
                    Framing::Off
                } else {
                    Framing::Waits
                };
                self.selection = None;
                Task::none()
            }
            Message::Cut(cutout) => {
                if let Some(cutout) = cutout {
                    self.framing = Framing::Off;
                    return Task::done(Message::Lifted(cutout));
                }
                self.framing = Framing::Failed;
                Task::none()
            }
            Message::Opened(Ok(reader)) => {
                self.opened(reader);
                Task::none()
            }
            Message::Opened(Err(trouble)) => {
                self.state = State::Failed(trouble);
                Task::none()
            }
            Message::Drawn(page, resolution, drawn) => {
                self.drawing.remove(&page);
                match drawn {
                    Some(image) => {
                        if let Some((_, last)) = self.images.insert(page, (resolution, image)) {
                            self.before.insert(page, last);
                        }
                    }
                    None => {
                        self.blank.insert(page);
                    }
                }
                self.forget_before()
            }
            Message::Loaded(drawing) => {
                if drawing == self.drawings {
                    self.before.clear();
                }
                Task::none()
            }
            Message::TextRead(page, text) => {
                self.reading.remove(&page);
                self.put_text(page, text.unwrap_or_default());
                self.search_on()
            }
            Message::LinksRead(page, links) => {
                self.finding_links.remove(&page);
                self.links.insert(page, links.unwrap_or_default());
                Task::none()
            }
            Message::Recognized(page, text) => {
                self.recognizing = None;
                self.recognized.insert(page);
                if let Some(text) = text {
                    self.put_text(page, text);
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    /// Escape ends the last thing that the person started. After that, it closes the file.
    fn cancel_one(&mut self) -> bool {
        if self.framing.is_on() {
            self.framing = Framing::Off;
        } else if self.notes.is_editing() {
            let _ = self.notes.update(pdf_notes::Message::Cancel);
        } else if self.search.take().is_some() {
            self.query.clear();
        } else if self.selection.take().is_none() {
            return false;
        }
        true
    }

    fn key(&mut self, key: ReaderKey) -> Task<Message> {
        let height = self.viewport.map_or(0.0, |viewport| viewport.height);
        match key {
            ReaderKey::Up => self.move_by(-LINE),
            ReaderKey::Down => self.move_by(LINE),
            ReaderKey::PageUp if self.zoom == Zoom::FitPage => self.turn_page(false),
            ReaderKey::PageDown if self.zoom == Zoom::FitPage => self.turn_page(true),
            ReaderKey::PageUp => self.move_by(-height * PAGE_STEP),
            ReaderKey::PageDown => self.move_by(height * PAGE_STEP),
            ReaderKey::Start => self.move_by(f32::NEG_INFINITY),
            ReaderKey::End => self.move_by(f32::INFINITY),
            ReaderKey::Find => {
                let field = self.find_input.clone();
                operation::focus(field.clone()).chain(operation::select_all(field))
            }
            ReaderKey::ZoomIn => self.update(Message::ZoomIn),
            ReaderKey::ZoomOut => self.update(Message::ZoomOut),
            ReaderKey::FitWidth => self.update(Message::FitWidth),
            ReaderKey::Back => self.update(Message::Back),
            ReaderKey::Escape => self.update(Message::Escape),
            ReaderKey::Delete => match self.notes.selected().filter(|note| note.own) {
                Some(note) => self.notes_message(pdf_notes::Message::Delete(note.id)),
                None => Task::none(),
            },
        }
    }

    fn move_by(&mut self, distance: f32) -> Task<Message> {
        let scale = self.known_scale();
        let Some(viewport) = &mut self.viewport else {
            return Task::none();
        };
        let last = (viewport.content.height - viewport.height).max(0.0);
        let top = (viewport.top + distance).clamp(0.0, last);
        viewport.top = top;
        self.place = self.place_at(top, scale);
        self.scroll_task(top)
    }

    fn turn_page(&mut self, forward: bool) -> Task<Message> {
        let page = self.current_page();
        let next = if forward {
            (page + 1).min(self.sizes().len().saturating_sub(1))
        } else {
            page.saturating_sub(1)
        };
        self.show(next, 0.0)
    }

    fn contents_message(&mut self, message: pdf_contents::Message) -> Task<Message> {
        match message {
            pdf_contents::Message::Toggle => self.contents.toggle().map(Message::Contents),
            pdf_contents::Message::Scrolled(top) => {
                self.contents.scrolled(top);
                Task::none()
            }
            pdf_contents::Message::Go(place) => self.follow(place),
        }
    }

    fn follow_contents(&mut self) -> Task<Message> {
        let State::Ready(reader) = &self.state else {
            return Task::none();
        };
        let entries = reader.contents();
        if entries.is_empty() {
            return Task::none();
        }
        let page = self.current_page();
        let scale = self.known_scale();
        let above = Place { page, within: 0.0 };
        let read = self.viewport.map_or(0.0, |viewport| {
            viewport.top + viewport.height * READ_AT - self.top_of(above, scale)
        });
        let read = Destination {
            page,
            top: read / scale,
        };
        self.contents.follow(entries, read).map(Message::Contents)
    }

    /// Goes to a place, and remembers this one for the way back.
    fn follow(&mut self, place: Destination) -> Task<Message> {
        self.left.push(self.place);
        if self.left.len() > MOST_PLACES {
            self.left.remove(0);
        }
        let top = place.top * self.known_scale() - gap::L;
        self.show(place.page, if place.top > 0.0 { top } else { 0.0 })
    }

    fn show_place(&mut self, place: Place) -> Task<Message> {
        self.place = place;
        self.return_to_place().unwrap_or_else(Task::none)
    }

    fn mark(&mut self, is_comment: bool) -> Task<Message> {
        let quote = self.selected_text();
        let Some(chosen) = self.selection.take() else {
            return Task::none();
        };
        let areas = self.texts.get(&chosen.page).map_or_else(Vec::new, |text| {
            text.areas(chosen.from, chosen.to)
                .into_iter()
                .map(|area| PageArea {
                    x: area.x,
                    y: area.y,
                    width: area.width,
                    height: area.height,
                })
                .collect()
        });
        self.notes
            .add(chosen.page, areas, quote, is_comment)
            .map(Message::Notes)
    }

    fn notes_message(&mut self, message: pdf_notes::Message) -> Task<Message> {
        let place = match &message {
            pdf_notes::Message::Select(id) => self.notes.find(*id).map(|note| {
                let top = note.areas.first().map_or(0.0, |area| area.y);
                (place_of(note), top)
            }),
            _ => None,
        };
        let task = self.notes.update(message).map(Message::Notes);
        if self.notes.is_open() {
            self.scan.set_open(false);
        }
        let wanted = self.notes.take_wanted();
        if let Some(select) = wanted {
            return Task::batch([task, self.notes_message(select)]);
        }
        let Some((page, top)) = place.filter(|(page, top)| !self.is_in_view(*page, *top)) else {
            return task;
        };
        let above = self
            .viewport
            .map_or(0.0, |viewport| viewport.height * READ_AT);
        let shown = self.show(page, top * self.known_scale() - above);
        Task::batch([task, shown])
    }

    /// A click on a mark must not move the page under the pointer.
    fn is_in_view(&self, page: usize, top: f32) -> bool {
        let Some(viewport) = self.viewport else {
            return false;
        };
        let scale = self.known_scale();
        let top = self.top_of(Place { page, within: 0.0 }, scale) + top * scale;
        (viewport.top..viewport.top + viewport.height - PADDING).contains(&top)
    }

    fn opened(&mut self, reader: PdfReader) {
        let pages = reader.sizes().len();
        self.labels = page_labels(
            reader.labels(),
            &self.corrections,
            u32::try_from(pages).unwrap_or(u32::MAX),
        );
        self.place.page = self.place.page.min(pages.saturating_sub(1));
        self.state = State::Ready(reader);
        self.file += 1;
        let last = self.images.drain().map(|(page, (_, image))| (page, image));
        self.before.extend(last);
        self.drawing.clear();
        self.blank.clear();
        self.texts.clear();
        self.scan.forget_pages();
        self.reading.clear();
        self.links.clear();
        self.finding_links.clear();
        self.menu_at = None;
        self.recognizing = None;
        self.recognized.clear();
        self.pressed = None;
        self.selection = None;
        self.search = None;
    }

    fn sizes(&self) -> &[(f32, f32)] {
        match &self.state {
            State::Ready(reader) => reader.sizes(),
            State::Loading | State::Failed(_) => &[],
        }
    }

    fn label(&self, page: usize) -> String {
        self.labels
            .get(page)
            .filter(|label| !label.is_empty())
            .cloned()
            .unwrap_or_else(|| (page + 1).to_string())
    }

    fn widest(&self) -> f32 {
        self.sizes()
            .iter()
            .map(|(width, _)| *width)
            .fold(0.0, f32::max)
    }

    fn tallest(&self) -> f32 {
        self.sizes()
            .iter()
            .map(|(_, height)| *height)
            .fold(0.0, f32::max)
    }

    fn scale(&self, area: Size) -> f32 {
        let (widest, tallest) = (self.widest(), self.tallest());
        if let Zoom::Percent(percent) = self.zoom {
            return f32::from(percent) / f32::from(FULL_SIZE) * PX_PER_PT;
        }
        if widest <= 0.0 || tallest <= 0.0 {
            return PX_PER_PT;
        }
        let across = (area.width - SCROLLBAR_SPACE - 2.0 * PADDING) / widest;
        let along = (area.height - 2.0 * PADDING) / tallest;
        let fitted = if self.zoom == Zoom::FitPage {
            across.min(along)
        } else {
            across
        };
        fitted.clamp(SMALLEST_SCALE, LARGEST_SCALE)
    }

    fn known_scale(&self) -> f32 {
        self.viewport.map_or(PX_PER_PT, |viewport| {
            self.scale(Size::new(viewport.width, viewport.height))
        })
    }

    fn resolution(&self) -> f32 {
        self.known_scale() * self.density
    }

    fn top_of(&self, place: Place, scale: f32) -> f32 {
        let above: f32 = self
            .sizes()
            .iter()
            .take(place.page)
            .map(|(_, height)| height * scale + PAGE_GAP)
            .sum();
        let height = self
            .sizes()
            .get(place.page)
            .map_or(0.0, |(_, height)| height * scale + PAGE_GAP);
        let first = if place.page == 0 && place.within <= 0.0 {
            0.0
        } else {
            PADDING
        };
        first + above + place.within * height
    }

    fn place_at(&self, top: f32, scale: f32) -> Place {
        let mut start = PADDING;
        for (page, (_, height)) in self.sizes().iter().enumerate() {
            let height = height * scale + PAGE_GAP;
            if top < start + height {
                return Place {
                    page,
                    within: ((top - start) / height).max(0.0),
                };
            }
            start += height;
        }
        Place {
            page: self.sizes().len().saturating_sub(1),
            within: 1.0,
        }
    }

    fn current_page(&self) -> usize {
        match self.viewport {
            Some(viewport) => {
                let read = viewport.top + viewport.height * READ_AT;
                self.place_at(read, self.known_scale()).page
            }
            None => self.place.page,
        }
    }

    fn near_pages(&self) -> Range<usize> {
        let pages = self.sizes().len();
        let Some(viewport) = self.viewport else {
            return self.place.page..(self.place.page + FIRST_PAGES).min(pages);
        };
        let scale = self.known_scale();
        let first = self.place_at(viewport.top - viewport.height, scale).page;
        let last = self
            .place_at(viewport.top + 2.0 * viewport.height, scale)
            .page;
        first..(last + 1).min(pages)
    }

    fn scrolled(&mut self, viewport: Viewport) -> Task<Message> {
        let previous = self.viewport.replace(viewport);
        let resized = previous.is_none_or(|previous| {
            (previous.width - viewport.width).abs() > SAME
                || (previous.content.height - viewport.content.height).abs() > SAME
        });
        if resized && let Some(back) = self.return_to_place() {
            return back;
        }
        self.place = self.place_at(viewport.top, self.known_scale());
        Task::none()
    }

    /// The new position applies at once. With the old position, the reader draws the pages near
    /// a different page and drops the image of the page on the screen.
    fn return_to_place(&mut self) -> Option<Task<Message>> {
        let top = self.top_of(self.place, self.known_scale());
        let viewport = self.viewport.as_mut()?;
        if (top - viewport.top).abs() <= SAME {
            return None;
        }
        viewport.top = top;
        Some(self.scroll_task(top))
    }

    fn scroll_task(&self, top: f32) -> Task<Message> {
        operation::scroll_to(
            self.pages.clone(),
            AbsoluteOffset {
                x: None,
                y: Some(top),
            },
        )
    }

    /// The pages move to a different window or pane. There they open at the same place.
    pub(crate) fn keep_place(&mut self) {
        self.viewport = None;
    }

    fn show(&mut self, page: usize, below: f32) -> Task<Message> {
        self.place = Place { page, within: 0.0 };
        if self.viewport.is_none() {
            return Task::none();
        }
        let scale = self.known_scale();
        let top = (self.top_of(self.place, scale) + below).max(0.0);
        self.place = self.place_at(top, scale);
        self.scroll_task(top)
    }

    fn set_zoom(&mut self, message: &Message) {
        let current = 100.0 * self.known_scale() / PX_PER_PT;
        self.zoom = match message {
            Message::ZoomIn => Zoom::Percent(
                STEPS
                    .into_iter()
                    .find(|step| f32::from(*step) > current + SAME)
                    .unwrap_or(STEPS[STEPS.len() - 1]),
            ),
            Message::ZoomOut => Zoom::Percent(
                STEPS
                    .into_iter()
                    .rev()
                    .find(|step| f32::from(*step) < current - SAME)
                    .unwrap_or(STEPS[0]),
            ),
            Message::ZoomTo(percent) => Zoom::Percent(*percent),
            Message::ZoomBy(factor) => Zoom::Percent(percent(current, *factor)),
            _ => Zoom::FitWidth,
        };
    }

    fn go_to_page(&mut self) -> Task<Message> {
        let Some(wanted) = self.page_input.take() else {
            return Task::none();
        };
        let wanted = wanted.trim();
        let labeled = (0..self.sizes().len())
            .find(|page| !wanted.is_empty() && self.label(*page).eq_ignore_ascii_case(wanted));
        let numbered = || {
            wanted
                .parse::<usize>()
                .ok()
                .and_then(|page| page.checked_sub(1))
                .filter(|page| *page < self.sizes().len())
        };
        match labeled.or_else(numbered) {
            Some(page) => self.show(page, 0.0),
            None => Task::none(),
        }
    }

    pub(crate) fn is_framing(&self) -> bool {
        self.framing.is_on()
    }

    fn page_size(&self, page: usize) -> Size {
        self.sizes()
            .get(page)
            .map_or(Size::ZERO, |(width, height)| Size::new(*width, *height))
    }

    fn draw_frame(&mut self, page: usize, gesture: Gesture) -> Task<Message> {
        match gesture {
            Gesture::Press(place) | Gesture::Word(place) => self.framing.press(page, place),
            Gesture::Drag(place) => self.framing.drag(page, place),
            Gesture::Click(_) | Gesture::Release => {
                let size = self.page_size(page);
                if let Some((page, area)) = self.framing.release(size) {
                    return self.cut(page, area);
                }
            }
            Gesture::Menu(_) => {}
        }
        Task::none()
    }

    fn cut(&self, page: usize, area: Area) -> Task<Message> {
        let State::Ready(reader) = &self.state else {
            return Task::none();
        };
        let scale = presswork_lift::scale(area);
        let (sender, receiver) = oneshot::channel();
        reader.image(page, scale, move |drawn: PageImage| {
            let _ = sender.send(drawn);
        });
        let text = self.texts.get(&page).cloned();
        let key = self.key.as_ref();
        let citation = key.map(|key| format!("@{key}[p. {}]", self.label(page)));
        self.ask(
            async move {
                let image = receiver.await.ok()?;
                let cut = move || Cutout::new(&image, scale, area, text.as_deref(), citation);
                tokio::task::spawn_blocking(cut).await.ok()?.map(Arc::new)
            },
            Message::Cut,
        )
    }

    fn gesture(&mut self, page: usize, gesture: Gesture) -> Task<Message> {
        if self.framing.is_on() {
            return self.draw_frame(page, gesture);
        }
        match gesture {
            Gesture::Click(place) => {
                self.pressed = None;
                return self.click(page, place);
            }
            Gesture::Release => self.pressed = None,
            Gesture::Menu(place) => self.menu_at = Some((page, place)),
            Gesture::Press(place) => {
                self.selection = None;
                self.to_check = None;
                self.pressed = self
                    .texts
                    .get(&page)
                    .and_then(|text| text.nearest(place.x, place.y))
                    .map(|letter| (page, letter));
            }
            Gesture::Word(place) => {
                self.pressed = None;
                self.to_check = None;
                self.selection = self.texts.get(&page).and_then(|text| {
                    let letter = text.nearest(place.x, place.y)?;
                    let (from, to) = text.word_at(letter)?;
                    Some(Letters { page, from, to })
                });
            }
            Gesture::Drag(place) => self.drag(page, place),
        }
        Task::none()
    }

    fn drag(&mut self, page: usize, place: Point) {
        let Some((_, from)) = self.pressed.filter(|(pressed, _)| *pressed == page) else {
            return;
        };
        let text = self.texts.get(&page);
        if let Some(to) = text.and_then(|text| text.nearest(place.x, place.y))
            && (to != from || self.selection.is_some())
        {
            self.selection = Some(Letters { page, from, to });
        }
    }

    /// The mark of a person is more important than a link of the file below it.
    fn click(&mut self, page: usize, place: Point) -> Task<Message> {
        if let Some(note) = self.notes.note_at(page, place) {
            return self.notes_message(pdf_notes::Message::Select(note));
        }
        self.notes.deselect();
        match self.link_at(page, place).cloned() {
            Some(target) => Task::done(Message::Follow(target)),
            None => Task::none(),
        }
    }

    fn link_at(&self, page: usize, place: Point) -> Option<&Target> {
        self.links
            .get(&page)?
            .iter()
            .find(|link| scaled(link.area, 1.0).contains(place))
            .map(|link| &link.target)
    }

    /// The words that the person selected on a page.
    fn quoted(&self) -> Option<Letters> {
        self.selection
            .filter(|chosen| self.to_check != Some(*chosen))
    }

    fn has_selection_at(&self, page: usize, place: Point) -> bool {
        self.quoted()
            .filter(|chosen| chosen.page == page)
            .zip(self.texts.get(&page))
            .is_some_and(|(chosen, text)| {
                text.areas(chosen.from, chosen.to)
                    .into_iter()
                    .any(|area| scaled(area, 1.0).contains(place))
            })
    }

    /// The selected words in one line.
    fn selected_text(&self) -> String {
        self.selection
            .and_then(|chosen| {
                let text = self.texts.get(&chosen.page)?;
                let lines = text.selected(chosen.from, chosen.to);
                Some(joined_lines(lines, text.text(), |word| {
                    self.dictionaries.knows(word)
                }))
            })
            .unwrap_or_default()
    }

    fn selected_paragraphs(&self) -> Vec<String> {
        self.selection
            .and_then(|chosen| {
                let text = self.texts.get(&chosen.page)?;
                Some(self.joined(&text.selected_paragraphs(chosen.from, chosen.to), text))
            })
            .unwrap_or_default()
    }

    /// Each paragraph in one line.
    fn joined(&self, paragraphs: &[String], page: &PageText) -> Vec<String> {
        let knows = |word: &str| self.dictionaries.knows(word);
        paragraphs
            .iter()
            .map(|lines| joined_lines(lines, page.text(), knows))
            .filter(|paragraph| !paragraph.is_empty())
            .collect()
    }

    fn find(&mut self) -> Task<Message> {
        let words = self.query.trim();
        if words.is_empty() {
            return Task::none();
        }
        if self
            .search
            .as_ref()
            .is_some_and(|search| search.words == words)
        {
            return self.step(1);
        }
        self.search = Some(Search {
            words: words.to_owned(),
            from_page: self.current_page(),
            next_page: 0,
            found: Vec::new(),
            current: None,
        });
        self.search_on()
    }

    fn search_on(&mut self) -> Task<Message> {
        let pages = self.sizes().len();
        let Some(mut search) = self.search.take() else {
            return Task::none();
        };
        let had_match = search.current.is_some();
        while search.next_page < pages {
            let page = search.next_page;
            let Some(text) = self.texts.get(&page) else {
                break;
            };
            if search.current.is_none() && page >= search.from_page {
                let first = search.found.len();
                search.found.extend(matches_on(page, text, &search.words));
                search.current = (search.found.len() > first).then_some(first);
            } else {
                search.found.extend(matches_on(page, text, &search.words));
            }
            search.next_page += 1;
        }
        let ended = search.next_page >= pages;
        if ended && search.current.is_none() && !search.found.is_empty() {
            search.current = Some(0);
        }
        let shows = !had_match && search.current.is_some();
        let next_page = search.next_page;
        self.search = Some(search);
        let read = if ended {
            Task::none()
        } else {
            self.read_text(next_page)
        };
        if shows {
            return Task::batch([read, self.show_match()]);
        }
        read
    }

    /// A correction changes the matches of its page.
    fn search_page_again(&mut self, page: usize) {
        let (Some(search), Some(text)) = (&mut self.search, self.texts.get(&page)) else {
            return;
        };
        if page >= search.next_page {
            return;
        }
        let first = search.found.partition_point(|found| found.page < page);
        let end = search.found.partition_point(|found| found.page <= page);
        let new = matches_on(page, text, &search.words);
        let (before, after) = (end - first, new.len());
        search.found.splice(first..end, new);
        let current = search.current.map(|current| {
            if current >= end {
                current + after - before
            } else {
                current.min(
                    (first + after)
                        .saturating_sub(1)
                        .max(first.saturating_sub(1)),
                )
            }
        });
        search.current = current.filter(|current| *current < search.found.len());
    }

    fn step(&mut self, by: isize) -> Task<Message> {
        if let Some(search) = &mut self.search
            && let Some(current) = search.current
        {
            let count = search.found.len();
            search.current = Some(if by < 0 {
                current.checked_sub(1).unwrap_or(count - 1)
            } else {
                (current + 1) % count
            });
        }
        self.show_match()
    }

    fn current_match(&self) -> Option<Letters> {
        let search = self.search.as_ref()?;
        search.found.get(search.current?).copied()
    }

    fn show_match(&mut self) -> Task<Message> {
        let Some(found) = self.current_match() else {
            return Task::none();
        };
        let top = self
            .texts
            .get(&found.page)
            .and_then(|text| text.areas(found.from, found.to).first().copied())
            .map_or(0.0, |area| area.y);
        let above = self
            .viewport
            .map_or(0.0, |viewport| viewport.height * READ_AT);
        self.show(found.page, top * self.known_scale() - above)
    }

    fn fetch_near(&mut self) -> Task<Message> {
        let near = self.near_pages();
        let resolution = self.resolution();
        let kept = near.start.saturating_sub(KEPT_AROUND)..near.end + KEPT_AROUND;
        self.images.retain(|page, _| kept.contains(page));
        let mut tasks = Vec::new();
        for page in near {
            let drawn = self
                .images
                .get(&page)
                .is_some_and(|(drawn, _)| (drawn - resolution).abs() < f32::EPSILON);
            if !drawn && !self.blank.contains(&page) && self.drawing.insert(page) {
                tasks.push(self.draw(page, resolution));
            }
            tasks.push(self.read_text(page));
            tasks.push(self.find_links(page));
        }
        Task::batch(tasks)
    }

    fn draw(&self, page: usize, resolution: f32) -> Task<Message> {
        let State::Ready(reader) = &self.state else {
            return Task::none();
        };
        let (sender, receiver) = oneshot::channel();
        reader.image(page, resolution, move |drawn: PageImage| {
            let _ = sender.send(image::Handle::from_rgba(
                drawn.width,
                drawn.height,
                drawn.rgba,
            ));
        });
        self.ask(receiver, move |drawn| {
            Message::Drawn(page, resolution, drawn.ok())
        })
    }

    fn forget_before(&mut self) -> Task<Message> {
        if self.before.is_empty() {
            return Task::none();
        }
        self.drawings += 1;
        let drawing = self.drawings;
        let new = self.before.keys().filter_map(|page| self.images.get(page));
        presswork_preview::loaded(new.map(|(_, image)| image.clone()))
            .map(move |()| Message::Loaded(drawing))
    }

    fn read_text(&mut self, page: usize) -> Task<Message> {
        let State::Ready(reader) = &self.state else {
            return Task::none();
        };
        if self.texts.contains_key(&page) || !self.reading.insert(page) {
            return Task::none();
        }
        let (sender, receiver) = oneshot::channel();
        reader.text(page, move |text| {
            let _ = sender.send(Arc::new(text));
        });
        self.ask(receiver, move |text| Message::TextRead(page, text.ok()))
    }

    fn find_links(&mut self, page: usize) -> Task<Message> {
        let State::Ready(reader) = &self.state else {
            return Task::none();
        };
        if self.links.contains_key(&page) || !self.finding_links.insert(page) {
            return Task::none();
        }
        let (sender, receiver) = oneshot::channel();
        reader.links(page, move |links| {
            let _ = sender.send(links);
        });
        self.ask(receiver, move |links| Message::LinksRead(page, links.ok()))
    }

    fn ask<T: Send + 'static>(
        &self,
        answer: impl Future<Output = T> + Send + 'static,
        message: impl Fn(T) -> Message + Send + 'static,
    ) -> Task<Message> {
        let file = self.file;
        Task::perform(answer, move |answer| {
            Message::Answer(file, Box::new(message(answer)))
        })
    }

    pub(crate) fn view<'a>(&'a self, localizer: &'a Localizer) -> Element<'a, Message> {
        let content = responsive(move |size| {
            let tools = matches!(self.state, State::Ready(_))
                .then(|| self.tools(size.width, Spot::Research, localizer));
            let top = column![self.header(localizer)].push(tools);
            self.framed(top, Spot::Research, localizer)
        });
        reader_keys(content, true, Message::Key)
    }

    pub(crate) fn view_at<'a>(
        &'a self,
        spot: Spot,
        localizer: &'a Localizer,
    ) -> Element<'a, Message> {
        match spot {
            Spot::Research => self.view(localizer),
            Spot::Beside => self.view_beside(localizer),
            Spot::Window => self.view_in_window(localizer),
        }
    }

    fn view_beside<'a>(&'a self, localizer: &'a Localizer) -> Element<'a, Message> {
        let tools = matches!(self.state, State::Ready(_)).then(|| self.tools_beside(localizer));
        let content = self.framed(column![].push(tools), Spot::Beside, localizer);
        reader_keys(content, false, key_without_close)
    }

    fn view_in_window<'a>(&'a self, localizer: &'a Localizer) -> Element<'a, Message> {
        let content = responsive(move |size| {
            let tools = matches!(self.state, State::Ready(_)).then(|| {
                let tools = self.tools(size.width, Spot::Window, localizer);
                let actions = self.actions(localizer).wrap();
                let actions = column![actions].push(self.scan_line(localizer));
                column![
                    tools,
                    actions
                        .spacing(gap::S)
                        .padding(Padding::from([0.0, gap::M]).bottom(gap::S))
                ]
            });
            self.framed(column![].push(tools), Spot::Window, localizer)
        });
        reader_keys(content, true, key_without_close)
    }

    fn framed<'a>(
        &'a self,
        content: Column<'a, Message>,
        spot: Spot,
        localizer: &'a Localizer,
    ) -> Element<'a, Message> {
        let body: Element<'a, Message> = match &self.state {
            State::Loading => container(skeleton(12).view()).padding(gap::XL).into(),
            State::Failed(Trouble::File) => {
                note(localizer.text("reader-not-pdf"), Some(Tone::Danger))
            }
            State::Failed(Trouble::Server(problem)) => {
                note(problem_text(problem, localizer), Some(Tone::Danger))
            }
            State::Ready(reader) => {
                let pages = responsive(move |size| self.pages_view(size, spot, localizer));
                let hint = self
                    .framing
                    .is_on()
                    .then(|| frame_hint(self.framing == Framing::Failed, localizer));
                let pages = stack![pages].push(hint);
                let contents = self
                    .contents
                    .is_open()
                    .then(|| self.contents.view(reader.contents()).map(Message::Contents));
                let notes = self.notes.is_open().then(|| {
                    self.notes
                        .view(|page| self.label(page), self.key.is_some(), localizer)
                        .map(Message::Notes)
                });
                let text = self.scan.is_open().then(|| {
                    let label = self.label(self.current_page());
                    self.scan.view(label, localizer).map(Message::Scan)
                });
                if spot == Spot::Beside {
                    let line = || rule::horizontal(1).style(style::hairline);
                    // The pages keep their place in the column, and with it the scroll position,
                    // when the table of contents opens.
                    let contents = contents.map_or_else(
                        || column![],
                        |contents| column![contents, line()].height(FillPortion(NOTES_SHARE)),
                    );
                    column![contents]
                        .push(container(pages).height(FillPortion(PAGES_SHARE)))
                        .push(
                            notes.map(|notes| {
                                column![line(), notes].height(FillPortion(NOTES_SHARE))
                            }),
                        )
                        .push(
                            text.map(|text| column![line(), text].height(FillPortion(PAGES_SHARE))),
                        )
                        .into()
                } else {
                    let line = || rule::vertical(1).style(style::hairline);
                    let contents = contents.map_or_else(
                        || row![],
                        |contents| row![contents, line()].width(pdf_contents::PANEL_WIDTH),
                    );
                    row![contents]
                        .push(pages)
                        .push(notes.map(|notes| row![line(), notes].width(pdf_notes::PANEL_WIDTH)))
                        .push(text.map(|text| row![line(), text].width(Fill)))
                        .into()
                }
            }
        };
        container(
            content
                .push(rule::horizontal(1).style(style::hairline))
                .push(body),
        )
        .width(Fill)
        .height(Fill)
        .style(style::page)
        .into()
    }

    fn header<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let back = button(
            row![
                icon(Icon::ArrowLeft),
                text(localizer.text("reader-back")).size(font_size::SMALL)
            ]
            .spacing(gap::XS)
            .align_y(Vertical::Center),
        )
        .padding([gap::XS, gap::S])
        .style(style::ghost)
        .on_press(Message::Close);
        let title = line(self.title.as_str())
            .font(font::UI_SEMIBOLD)
            .width(Fill);
        let mut header = row![back, title]
            .spacing(gap::S)
            .padding([gap::S, gap::M])
            .align_y(Vertical::Center);
        if matches!(self.state, State::Ready(_)) {
            if self.quoted().is_some() {
                header = header
                    .push(
                        dialog_button(localizer.text("reader-highlight"), style::secondary)
                            .on_press(Message::Highlight),
                    )
                    .push(
                        dialog_button(localizer.text("reader-comment"), style::secondary)
                            .on_press(Message::Comment),
                    )
                    .push(confirms(
                        dialog_button(localizer.text("reader-copy"), style::secondary)
                            .on_press(Message::Copy),
                    ));
            }
            header = header.push(self.cite_button(localizer));
        }
        header.into()
    }

    fn actions<'a>(&'a self, localizer: &Localizer) -> Row<'a, Message> {
        let action = |id: &str, message: Message| {
            small_button(localizer.text(id), style::secondary).on_press(message)
        };
        let mut actions = row![].spacing(gap::S).align_y(Vertical::Center);
        if self.quoted().is_some() {
            let highlight =
                (!self.is_local).then(|| action("reader-highlight", Message::Highlight));
            let comment = (!self.is_local).then(|| action("reader-comment", Message::Comment));
            actions = actions
                .push(action("reader-insert", Message::Insert))
                .push(highlight)
                .push(comment)
                .push(confirms(action("reader-copy", Message::Copy)));
        } else {
            actions = actions.push(action("reader-insert-page", Message::Insert));
        }
        if self.key.is_some() {
            let words = if self.quoted().is_some() {
                "reader-cite-quotation"
            } else {
                "reader-cite-page"
            };
            actions = actions
                .push(small_button(localizer.text(words), style::primary).on_press(Message::Cite));
        }
        actions
    }

    fn tools_beside<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        column![
            row![
                self.place_tools(localizer),
                self.page_tools(localizer),
                self.zoom_tools(localizer),
            ]
            .spacing(gap::M)
            .align_y(Vertical::Center),
            row![
                self.find_tools(Fill, localizer),
                self.scan_tool(localizer),
                self.lift_tool(localizer),
            ]
            .push((!self.is_local).then(|| self.notes_tool(localizer)))
            .push(detach_tool(localizer))
            .spacing(gap::XS)
            .align_y(Vertical::Center),
            self.actions(localizer).wrap(),
        ]
        .push(self.scan_line(localizer))
        .spacing(gap::S)
        .padding([gap::S, gap::M])
        .into()
    }

    fn cite_button<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        if self.key.is_none() {
            return text(localizer.text("library-other-edition"))
                .size(font_size::SMALL)
                .style(style::muted)
                .into();
        }
        let words = if self.quoted().is_some() {
            "reader-cite-quotation"
        } else {
            "reader-cite-page"
        };
        dialog_button(localizer.text(words), style::primary)
            .on_press(Message::Cite)
            .into()
    }

    fn page_tools<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let page = self.current_page();
        let label = self.label(page);
        let number = page + 1;
        let mut args = FluentArgs::new();
        args.set("page", number);
        args.set("pages", self.sizes().len());
        let place = if label == number.to_string() {
            "reader-page-count"
        } else {
            "reader-page-place"
        };
        let shown = self.page_input.clone().unwrap_or(label);
        row![
            text_input("", &shown)
                .on_input(Message::PageInput)
                .on_submit(Message::GoToPage)
                .align_x(Horizontal::Center)
                .size(font_size::SMALL)
                .padding([gap::XS, gap::S])
                .width(PAGE_INPUT_WIDTH)
                .style(style::field),
            text(localizer.format(place, &args))
                .size(font_size::SMALL)
                .style(style::muted),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
    }

    /// The table of contents, and the way back after a link.
    fn place_tools<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let has_contents =
            matches!(&self.state, State::Ready(reader) if !reader.contents().is_empty());
        let mut args = FluentArgs::new();
        let back = self.left.last().map_or(self.place.page, |place| place.page);
        args.set("page", self.label(back));
        row![
            tool(
                Icon::TableOfContents,
                self.contents.is_open(),
                has_contents.then_some(Message::Contents(pdf_contents::Message::Toggle)),
                localizer.text("reader-contents"),
            ),
            tool(
                Icon::CornerUpLeft,
                false,
                (!self.left.is_empty()).then_some(Message::Back),
                localizer.format("reader-go-back", &args),
            ),
        ]
        .align_y(Vertical::Center)
        .into()
    }

    fn zoom_tools<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let percent = 100.0 * self.known_scale() / PX_PER_PT;
        row![
            tool(
                Icon::ZoomOut,
                false,
                Some(Message::ZoomOut),
                localizer.text("reader-zoom-out")
            ),
            number_field(
                numbers::percent(localizer, format!("{percent:.0}")),
                STEPS[0]..=STEPS[STEPS.len() - 1],
                PERCENT_WIDTH,
                style::quiet_field,
                Message::ZoomTo,
            ),
            tool(
                Icon::ZoomIn,
                false,
                Some(Message::ZoomIn),
                localizer.text("reader-zoom-in")
            ),
            tool(
                Icon::MoveHorizontal,
                self.zoom == Zoom::FitWidth,
                Some(Message::FitWidth),
                localizer.text("reader-fit-width")
            ),
            tool(
                Icon::MoveVertical,
                self.zoom == Zoom::FitPage,
                Some(Message::FitPage),
                localizer.text("reader-fit-page")
            ),
        ]
        .align_y(Vertical::Center)
        .into()
    }

    fn lift_tool<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        tool(
            Icon::Table,
            self.framing.is_on(),
            Some(Message::Lift),
            localizer.text("reader-lift"),
        )
    }

    /// The tool keeps its place for a page with printed text, where it has no function.
    fn scan_tool<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let is_open = self.scan.is_open();
        let tool = tool(
            Icon::ScanText,
            is_open,
            (is_open || self.has_scan_text()).then_some(Message::Scan(scan_text::Message::Toggle)),
            localizer.text("reader-text"),
        );
        container(tool).id("reader-text").into()
    }

    fn notes_tool<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let mut notes = row![icon(Icon::StickyNote)].spacing(gap::XS);
        if self.notes.count() > 0 {
            notes = notes.push(text(self.notes.count()).size(font_size::SMALL));
        }
        chrome::tip(
            button(notes.align_y(Vertical::Center))
                .padding(gap::XS)
                .style(style::tab(self.notes.is_open()))
                .on_press(Message::Notes(pdf_notes::Message::Toggle)),
            localizer.text("reader-notes"),
            tooltip::Position::Bottom,
        )
    }

    fn tools<'a>(&'a self, width: f32, spot: Spot, localizer: &Localizer) -> Element<'a, Message> {
        let beside = tool(
            Icon::PanelRight,
            false,
            Some(Message::Show(Spot::Beside)),
            localizer.text("reader-beside"),
        );
        let detach = (spot != Spot::Window).then(|| detach_tool(localizer));
        let is_wide = width >= ONE_ROW;
        let first = row![
            self.place_tools(localizer),
            self.page_tools(localizer),
            self.zoom_tools(localizer),
            space::horizontal(),
        ]
        .push(is_wide.then(|| self.find_tools(FIND_WIDTH.into(), localizer)))
        .push(self.scan_tool(localizer))
        .push(self.lift_tool(localizer))
        .push((!self.is_local).then(|| self.notes_tool(localizer)))
        .push(row![beside].push(detach))
        .spacing(gap::L)
        .align_y(Vertical::Center);
        let second = (!is_wide).then(|| {
            let find = self.find_tools(FIND_WIDTH.into(), localizer);
            row![space::horizontal(), find]
        });
        column![first]
            .push(second)
            .spacing(gap::XS)
            .padding([gap::XS, gap::M])
            .into()
    }

    fn find_tools<'a>(&'a self, field: Length, localizer: &Localizer) -> Element<'a, Message> {
        let mut tools = row![].spacing(gap::XS).align_y(Vertical::Center);
        if let Some(search) = &self.search {
            let words = match search.current {
                Some(current) => {
                    let mut args = FluentArgs::new();
                    args.set("current", current + 1);
                    args.set("count", search.found.len());
                    localizer.format("reader-matches", &args)
                }
                None if search.next_page < self.sizes().len() => localizer.text("reader-searching"),
                None => localizer.text("reader-no-matches"),
            };
            tools = tools.push(text(words).size(font_size::SMALL).style(style::muted));
        }
        let found = self.current_match().is_some();
        tools
            .push(
                text_input(&localizer.text("reader-find"), &self.query)
                    .id(self.find_input.clone())
                    .on_input(Message::Query)
                    .on_submit(Message::Find)
                    .size(font_size::SMALL)
                    .padding([gap::XS, gap::S])
                    .width(field)
                    .style(style::field),
            )
            .push(tool(
                Icon::ChevronUp,
                false,
                found.then_some(Message::PreviousMatch),
                localizer.text("reader-previous-match"),
            ))
            .push(tool(
                Icon::ChevronDown,
                false,
                found.then_some(Message::NextMatch),
                localizer.text("reader-next-match"),
            ))
            .into()
    }

    fn pages_view<'a>(
        &'a self,
        size: Size,
        spot: Spot,
        localizer: &'a Localizer,
    ) -> Element<'a, Message> {
        let scale = self.scale(size);
        let near = self.near_pages();
        let pages = self
            .sizes()
            .iter()
            .enumerate()
            .map(|(page, (width, height))| {
                let size = Size::new(width * scale, height * scale);
                if near.contains(&page) {
                    let entries = move || self.page_entries(page, spot, localizer);
                    let view = self.page_view(page, size, scale, localizer);
                    context_menu(view, ("page", page), entries)
                        .without_mark()
                        .into()
                } else {
                    paper(space(), size)
                }
            });
        let width = (size.width - SCROLLBAR_SPACE).max(self.widest() * scale + 2.0 * PADDING);
        let pages = scrollable(
            column(pages)
                .spacing(PAGE_GAP)
                .padding(PADDING)
                .align_x(Horizontal::Center)
                .width(width),
        )
        .id(self.pages.clone())
        .direction(Direction::Both {
            vertical: scrollbar(),
            horizontal: scrollbar(),
        })
        .on_scroll(|viewport| Message::Scrolled(viewport.into()))
        .width(Fill)
        .height(Fill);
        zoom_area(keeps_the_middle(pages), Message::ZoomBy)
    }

    fn page_entries(&self, page: usize, spot: Spot, localizer: &Localizer) -> Vec<Entry<Message>> {
        let item = |icon, id, message| entry(localizer, icon, id, message);
        let place = self.menu_at.filter(|(at, _)| *at == page);
        let place = place.map(|(_, place)| place);
        let can_cite = self.key.is_some();
        let mut entries = Vec::new();
        if place.is_some_and(|place| self.has_selection_at(page, place)) {
            entries.push(
                item(Icon::Copy, "reader-copy", Message::Copy)
                    .keys(chrome::shortcut(localizer, 'C')),
            );
            if !self.is_local {
                entries.push(item(
                    Icon::Highlighter,
                    "reader-highlight",
                    Message::Highlight,
                ));
                entries.push(item(
                    Icon::MessageSquarePlus,
                    "reader-comment",
                    Message::Comment,
                ));
            }
            if spot != Spot::Research {
                entries.push(item(
                    Icon::TextCursorInput,
                    "reader-insert",
                    Message::Insert,
                ));
            }
            if can_cite {
                entries.push(item(Icon::Quote, "reader-cite-quotation", Message::Cite));
            }
        } else if let Some(place) = place {
            if let Some(note) = self.notes.note_at(page, place) {
                let commands = self.notes.entries(note, can_cite, localizer);
                entries.extend(commands.into_iter().map(|entry| entry.map(Message::Notes)));
            }
            if let Some(target) = self.link_at(page, place) {
                entries.extend(self.link_entries(target, localizer));
            }
        }
        let mut of_page = Vec::new();
        if self.quoted().is_none() {
            if spot != Spot::Research {
                of_page.push(item(
                    Icon::TextCursorInput,
                    "reader-insert-page",
                    Message::Insert,
                ));
            }
            if can_cite {
                of_page.push(item(Icon::Quote, "reader-cite-page", Message::Cite));
            }
            of_page.push(item(Icon::Table, "reader-lift", Message::Lift));
        }
        let views = [
            item(Icon::MoveHorizontal, "reader-fit-width", Message::FitWidth)
                .keys(chrome::shortcut(localizer, '0')),
            item(Icon::MoveVertical, "reader-fit-page", Message::FitPage),
        ];
        for group in [of_page, views.into()] {
            let mut group = group.into_iter();
            entries.extend(group.next().map(Entry::group));
            entries.extend(group);
        }
        entries
    }

    fn link_entries(&self, target: &Target, localizer: &Localizer) -> Vec<Entry<Message>> {
        let follow = Message::Follow(target.clone());
        match target {
            Target::Place(place) => {
                let mut args = FluentArgs::new();
                args.set("page", self.label(place.page));
                let words = localizer.format("reader-go-to-page", &args);
                vec![Entry::new(Icon::ArrowRight, words, follow).group()]
            }
            Target::Address(address) => vec![
                entry(localizer, Icon::ExternalLink, "reader-open-link", follow).group(),
                entry(
                    localizer,
                    Icon::Copy,
                    "reader-copy-link",
                    Message::CopyText(address.clone()),
                ),
            ],
        }
    }

    /// The signs of the comments, and the small windows that show below the pointer.
    fn hints<'a>(
        &'a self,
        page: usize,
        scale: f32,
        localizer: &Localizer,
    ) -> Vec<Element<'a, Message>> {
        let mut hints = Vec::new();
        for note in self.notes.on_page(page) {
            if pdf_notes::card::<Message>(note, localizer).is_none() {
                continue;
            }
            if let Some(last) = note.areas.last() {
                let area = scaled(area_of(last), scale);
                let at = Point::new(area.x + area.width - SIGN / 2.0, area.y - SIGN / 2.0);
                hints.push(pin(sign()).position(at).into());
            }
            if self.pressed.is_some() {
                continue;
            }
            for area in &note.areas {
                if let Some(card) = pdf_notes::card(note, localizer) {
                    hints.push(hint(scaled(area_of(area), scale), card));
                }
            }
        }
        for link in self.links.get(&page).into_iter().flatten() {
            if let Target::Address(address) = &link.target
                && self.pressed.is_none()
            {
                let words = container(text(address.as_str()).size(font_size::CAPTION))
                    .padding([gap::XXS, gap::S])
                    .style(style::popup);
                hints.push(hint(scaled(link.area, scale), words.into()));
            }
        }
        hints
    }

    /// The areas of a page where a click opens a comment or a link.
    fn hands(&self, page: usize, scale: f32) -> Vec<Rectangle> {
        let notes = self.notes.on_page(page).flat_map(|note| &note.areas);
        let links = self.links.get(&page).into_iter().flatten();
        notes
            .map(area_of)
            .chain(links.map(|link| link.area))
            .map(|area| scaled(area, scale))
            .collect()
    }

    fn page_view<'a>(
        &'a self,
        page: usize,
        size: Size,
        scale: f32,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let draw = |picture: &image::Handle| {
            image(picture.clone())
                .content_fit(ContentFit::Fill)
                .width(size.width)
                .height(size.height)
        };
        let new = self.images.get(&page).map(|(_, picture)| draw(picture));
        let picture = stack![space().width(size.width).height(size.height)]
            .push(self.before.get(&page).map(draw))
            .push(new);
        let selected = self
            .selection
            .is_some_and(|selection| selection.page == page);
        let letters = pdf_page::PageText::new(size, move |gesture| {
            Message::Gesture(page, gesture.scaled(1.0 / scale))
        })
        .frames(self.framing.is_on(), self.frame_on(page, scale))
        .marks(self.marks(page, scale))
        .hands(self.hands(page, scale))
        .on_copy(selected.then_some(Message::Copy))
        .on_scale(Message::Density);
        let edge = container(space().width(size.width).height(size.height)).style(style::paper);
        stack![paper(picture, size), edge, letters]
            .extend(self.hints(page, scale, localizer))
            .into()
    }

    fn frame_on(&self, page: usize, scale: f32) -> Option<Rectangle> {
        let frame = self.framing.frame().filter(|frame| frame.page == page)?;
        Some(scaled(frame.area(self.page_size(page)), scale))
    }

    fn highlights(&self, page: usize, scale: f32) -> Vec<(Rectangle, Color)> {
        self.notes
            .on_page(page)
            .flat_map(|note| {
                let alpha = if self.notes.is_selected(note) {
                    SELECTED_HIGHLIGHT_ALPHA
                } else {
                    HIGHLIGHT_ALPHA
                };
                note.areas.iter().map(move |area| {
                    let area = scaled(area_of(area), scale);
                    (area, HIGHLIGHT.scale_alpha(alpha))
                })
            })
            .collect()
    }

    fn marks(&self, page: usize, scale: f32) -> Vec<(Rectangle, Color)> {
        let mut marks = self.highlights(page, scale);
        let Some(text) = self.texts.get(&page) else {
            return marks;
        };
        let current = self.current_match();
        let found = self
            .search
            .iter()
            .flat_map(|search| &search.found)
            .filter(|found| found.page == page)
            .map(|found| {
                let alpha = if current == Some(*found) {
                    CURRENT_MATCH_ALPHA
                } else {
                    MATCH_ALPHA
                };
                (*found, MATCH.scale_alpha(alpha))
            });
        let selected = self
            .selection
            .filter(|selection| selection.page == page)
            .map(|selection| (selection, LIGHT.accent.scale_alpha(SELECTION_ALPHA)));
        marks.extend(found.chain(selected).flat_map(|(letters, color)| {
            text.areas(letters.from, letters.to)
                .into_iter()
                .map(move |area| (scaled(area, scale), color))
        }));
        marks
    }
}

fn open_reader(file: Vec<u8>) -> Result<PdfReader, Trouble> {
    PdfReader::open(file).map_err(|error| {
        tracing::warn!(%error, "The PDF file did not open");
        Trouble::File
    })
}

fn frame_hint<'a>(failed: bool, localizer: &Localizer) -> Element<'a, Message> {
    let id = if failed {
        "reader-lift-failed"
    } else {
        "reader-lift-hint"
    };
    let hint = row![
        text(localizer.text(id)).size(font_size::SMALL),
        small_button(localizer.text("table-cancel"), style::secondary).on_press(Message::Lift),
    ]
    .spacing(gap::M)
    .align_y(Vertical::Center);
    container(
        container(hint)
            .padding([gap::S, gap::M])
            .style(style::popup),
    )
    .center_x(Fill)
    .padding(gap::S)
    .into()
}

fn detach_tool<'a>(localizer: &Localizer) -> Element<'a, Message> {
    tool(
        Icon::ExternalLink,
        false,
        Some(Message::Show(Spot::Window)),
        localizer.text("reader-detach"),
    )
}

fn key_without_close(key: ReaderKey) -> Message {
    match key {
        ReaderKey::Escape => Message::Cancel,
        key => Message::Key(key),
    }
}

fn window_density() -> Task<Message> {
    let scale = scale();
    window::oldest()
        .and_then(window::scale_factor)
        .map(move |density| Message::Density(density * scale))
}

fn in_markup(paragraphs: &[String]) -> String {
    let paragraphs: Vec<String> = paragraphs
        .iter()
        .map(|paragraph| markup_text(paragraph))
        .collect();
    paragraphs.join("\n\n")
}

fn quotation(words: &str, citation: &str) -> String {
    let words = words.replace('\\', "\\\\").replace('"', "\\\"");
    format!("#quote(\"{words}\") {citation}")
}

fn matches_on(page: usize, text: &PageText, words: &str) -> Vec<Letters> {
    text.find(words)
        .into_iter()
        .map(|(from, to)| Letters { page, from, to })
        .collect()
}

fn area_of(area: &PageArea) -> Area {
    Area {
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height,
    }
}

/// A small window that shows while the pointer is over the area. A click goes through it.
fn hint(area: Rectangle, card: Element<'_, Message>) -> Element<'_, Message> {
    let place = space().width(area.width).height(area.height);
    let hint = tooltip(place, card, tooltip::Position::Bottom)
        .gap(gap::XS)
        .delay(chrome::TIP_DELAY);
    pin(hint).position(area.position()).into()
}

fn sign<'a>() -> Element<'a, Message> {
    container(
        icon(Icon::MessageSquareText)
            .size(size::ICON_SMALL - 4.0)
            .color(Color::BLACK),
    )
    .center(SIGN)
    .style(|_| container::Style {
        background: Some(SIGN_GROUND.into()),
        border: iced::border::rounded(3.0),
        ..container::Style::default()
    })
    .into()
}

fn scaled(area: Area, scale: f32) -> Rectangle {
    Rectangle {
        x: area.x * scale,
        y: area.y * scale,
        width: area.width * scale,
        height: area.height * scale,
    }
}

fn paper<'a>(content: impl Into<Element<'a, Message>>, size: Size) -> Element<'a, Message> {
    container(content)
        .width(size.width)
        .height(size.height)
        .style(|theme: &iced::Theme| container::Style {
            background: Some(Color::WHITE.into()),
            ..style::paper(theme)
        })
        .into()
}

fn note<'a>(words: String, tone: Option<Tone>) -> Element<'a, Message> {
    let words = text(words);
    container(match tone {
        Some(tone) => words.style(style::tone(tone)),
        None => words.style(style::muted),
    })
    .center(Fill)
    .padding(gap::XL)
    .into()
}

fn tool<'a>(
    symbol: Icon,
    selected: bool,
    message: Option<Message>,
    words: String,
) -> Element<'a, Message> {
    let tool = button(icon(symbol))
        .padding(gap::XS)
        .style(style::tab(selected))
        .on_press_maybe(message);
    chrome::tip(tool, words, tooltip::Position::Bottom)
}

#[cfg(test)]
mod tests {
    use iced_test::{Simulator, simulator};
    use presswork_api::{Annotation, LabelStyle};
    use presswork_client::Api;
    use presswork_ocr::testing::{TestPage, lines, pdf, pdf_of};
    use presswork_ui::color::{contrast, mix};

    use super::*;
    use crate::testing::{Route, run_task, serve, waits};

    fn edition(corrections: Vec<PageRange>) -> Edition {
        Edition {
            id: Uuid::from_u128(20),
            year: Some(1455),
            publisher: String::new(),
            language: String::new(),
            translators: Vec::new(),
            standard: true,
            corrections,
            file: None,
        }
    }

    fn settle(view: &mut PdfView, message: Message) {
        let mut waiting = vec![message];
        while let Some(message) = waiting.pop() {
            waiting.extend(run_task(view.update(message)));
        }
    }

    fn book() -> PdfReader {
        PdfReader::open(pdf(&[
            lines(&["Good \"paper\" matters."]),
            lines(&["The ink must dry."]),
            lines(&["Fold the paper."]),
        ]))
        .unwrap()
    }

    fn reading_at(page: Option<u32>) -> PdfView {
        let roman = PageRange {
            first_page: 1,
            style: LabelStyle::LowerRoman,
            prefix: String::new(),
            start: 3,
        };
        let mut view = PdfView::new(
            &edition(vec![roman]),
            "Field Notes".to_owned(),
            Some("field-notes".to_owned()),
            page,
        );
        settle(&mut view, Message::Opened(Ok(book())));
        view
    }

    fn reading() -> PdfView {
        reading_at(None)
    }

    fn viewport(top: f32) -> Message {
        Message::Scrolled(Viewport {
            top,
            height: 600.0,
            width: 800.0,
            content: Size::new(788.0, 3200.0),
        })
    }

    fn shows(view: &PdfView, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(view.view(&localizer)).find(words).is_ok()
    }

    fn select(view: &mut PdfView, page: usize, words: &str) {
        let (from, to) = view.texts[&page].find(words)[0];
        view.selection = Some(Letters { page, from, to });
    }

    #[test]
    fn each_text_id_has_english_text() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_reader_opens_the_file_and_draws_the_first_pages() {
        let view = reading();

        assert_eq!(view.images.len(), 3);
        assert_eq!((view.drawing.len(), view.blank.len()), (0, 0));
        assert!(shows(&view, "Field Notes"));
        assert!(shows(&view, "(1 of 3)"));
        assert!(shows(&view, "Cite this page"));
        assert_eq!(view.citation().as_deref(), Some("@field-notes[p. iii]"));
    }

    #[test]
    fn a_narrow_reader_has_the_search_below_the_other_tools() {
        let view = reading();
        let localizer = Localizer::english();
        let rows = |width: f32| {
            let area = Size::new(width, 600.0);
            let mut ui =
                Simulator::with_size(iced::Settings::default(), area, view.view(&localizer));
            let mut bounds = |icon: Icon| {
                let sign = ui.find(icon.unicode().to_string()).unwrap();
                sign.visible_bounds().unwrap()
            };
            let (zoom, next) = (bounds(Icon::ZoomIn), bounds(Icon::ChevronDown));
            assert!(bounds(Icon::PanelRight).width > 0.0);
            (zoom.center_y(), next.center_y())
        };

        let (zoom, next) = rows(1000.0);
        assert_eq!(zoom, next);
        let (zoom, next) = rows(680.0);
        assert!(next > zoom);
    }

    #[test]
    fn a_file_that_does_not_open_shows_the_reason() {
        let mut view = PdfView::new(&edition(Vec::new()), "Atlas".to_owned(), None, None);
        assert!(waits(view.view(&Localizer::english())));

        settle(&mut view, Message::Opened(Err(Trouble::File)));

        assert!(shows(&view, "Presswork cannot read this PDF file."));
        assert!(!shows(&view, "Cite this page"));
    }

    #[test]
    fn the_reader_starts_at_the_wanted_page() {
        let mut view = reading_at(Some(2));
        assert_eq!(view.current_page(), 1);

        settle(&mut view, viewport(0.0));
        let top = view.top_of(
            Place {
                page: 1,
                within: 0.0,
            },
            view.known_scale(),
        );
        assert_eq!(view.place.page, 1, "the view waits for the scroll");
        settle(&mut view, viewport(top));

        assert_eq!(view.current_page(), 1);
        assert_eq!(view.citation().as_deref(), Some("@field-notes[p. iv]"));
    }

    #[test]
    fn a_printed_label_shows_with_the_place_of_the_page() {
        let mut view = reading();
        settle(&mut view, Message::PageInput("iv".to_owned()));
        settle(&mut view, Message::GoToPage);

        assert_eq!(view.label(view.current_page()), "iv");
        assert!(shows(&view, "(2 of 3)"));
        assert!(!shows(&view, "of 3"));
    }

    #[test]
    fn a_label_that_is_the_number_of_the_page_shows_the_count_only() {
        let mut view = reading();
        view.labels.clear();

        assert!(shows(&view, "of 3"));
        assert!(!shows(&view, "(1 of 3)"));
    }

    #[test]
    fn a_page_opens_by_its_printed_label_or_its_number() {
        let mut view = reading();

        for (typed, page) in [("V", 2), ("2", 1), ("99", 1), ("", 1)] {
            settle(&mut view, Message::PageInput(typed.to_owned()));
            settle(&mut view, Message::GoToPage);
            assert_eq!(view.current_page(), page, "{typed}");
        }
        assert_eq!(view.page_input, None);
    }

    #[test]
    fn a_selection_gives_a_quotation_with_its_page() {
        let mut view = reading();
        select(&mut view, 0, "good \"paper\"");

        assert_eq!(view.selected_text(), "Good \"paper\"");
        assert_eq!(
            view.citation().as_deref(),
            Some("#quote(\"Good \\\"paper\\\"\") @field-notes[p. iii]")
        );
        assert!(shows(&view, "Copy"));
        assert!(shows(&view, "Cite the quotation"));
    }

    #[test]
    fn the_text_under_each_mark_stays_readable() {
        for (color, alpha) in [
            (HIGHLIGHT, HIGHLIGHT_ALPHA),
            (HIGHLIGHT, SELECTED_HIGHLIGHT_ALPHA),
            (MATCH, MATCH_ALPHA),
            (MATCH, CURRENT_MATCH_ALPHA),
            (LIGHT.accent, SELECTION_ALPHA),
        ] {
            let page = mix(Color::WHITE, color, alpha);
            let ink = mix(Color::BLACK, color, alpha);
            let ratio = contrast(ink, page);
            assert!(ratio >= 4.5, "{color:?} at {alpha}: {ratio}");
        }
    }

    #[test]
    fn a_selection_becomes_a_highlight_with_a_note() {
        let base = serve(vec![Route::new(
            &format!("POST /api/v1/editions/{}/annotations", Uuid::from_u128(20)),
            "{}",
        )]);
        let connection = Connection {
            api: Api::new(&base).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        };
        let mut view = reading();
        let _ = view.load(&connection);
        select(&mut view, 1, "ink must");
        assert!(shows(&view, "Highlight"));

        let sent = run_task(view.update(Message::Comment));

        assert_eq!(view.selection, None);
        assert!(
            sent.iter().any(|message| matches!(
                message,
                Message::Notes(pdf_notes::Message::Added(_, true))
            )),
            "{sent:?}"
        );
        let area = view.texts[&1].areas(4, 6)[0];
        let note = Annotation {
            id: Uuid::from_u128(1),
            edition_id: Uuid::from_u128(20),
            page: 2,
            areas: vec![PageArea {
                x: area.x,
                y: area.y,
                width: area.width,
                height: area.height,
            }],
            quote: "ink must".to_owned(),
            note: String::new(),
            shared: false,
            own: true,
            author_id: None,
            author_name: "Ann".to_owned(),
            created_at: jiff::Timestamp::UNIX_EPOCH,
            replies: Vec::new(),
        };
        give(&mut view, Vec::new());
        let _ = view.update(Message::Notes(pdf_notes::Message::Added(Ok(note), true)));
        assert!(shows(&view, "Page iv"));
        assert_eq!(view.highlights(1, 1.0).len(), 1);
        assert_eq!(view.highlights(0, 1.0).len(), 0);
        assert_eq!(
            view.note_citation(Uuid::from_u128(1)).as_deref(),
            Some("#quote(\"ink must\") @field-notes[p. iv]")
        );
        assert_eq!(view.note_citation(Uuid::from_u128(9)), None);

        let _ = view.update(viewport(0.0));
        let start = view.place;
        let select = pdf_notes::Message::Select(Uuid::from_u128(1));
        let _ = view.update(Message::Notes(select));
        assert_ne!(view.place, start);
        let _ = view.update(Message::Highlight);
        assert_eq!(view.notes.count(), 1);
    }

    #[test]
    fn the_pointer_selects_words_on_a_page() {
        let mut view = reading();
        let (from, to) = view.texts[&1].find("ink")[0];
        let middle = |letter: usize| {
            let area = view.texts[&1].areas(letter, letter)[0];
            Point::new(area.x + area.width / 2.0, area.y + area.height / 2.0)
        };
        let (start, end) = (middle(from), middle(to));

        settle(&mut view, Message::Gesture(1, Gesture::Press(start)));
        settle(&mut view, Message::Gesture(1, Gesture::Drag(start)));
        assert_eq!(view.selection, None, "a click selects nothing");
        settle(&mut view, Message::Gesture(1, Gesture::Drag(end)));
        assert_eq!(view.selected_text(), "ink");
        settle(&mut view, Message::Gesture(1, Gesture::Press(start)));
        assert_eq!(view.selection, None);
        settle(&mut view, Message::Gesture(1, Gesture::Word(end)));
        assert_eq!(view.selected_text(), "ink");
        assert_eq!(view.marks(1, 1.0).len(), 1);
        assert_eq!(view.marks(0, 1.0).len(), 0);
    }

    #[test]
    fn a_search_finds_the_words_in_all_pages() {
        let mut view = reading();

        settle(&mut view, Message::Query("PAPER".to_owned()));
        settle(&mut view, Message::Find);
        assert!(shows(&view, "1 of 2"));
        assert_eq!(view.current_match().unwrap().page, 0);

        settle(&mut view, Message::Find);
        assert_eq!(view.current_match().unwrap().page, 2);
        settle(&mut view, Message::NextMatch);
        assert_eq!(view.current_match().unwrap().page, 0);
        settle(&mut view, Message::PreviousMatch);
        assert_eq!(view.current_match().unwrap().page, 2);
        assert_eq!(view.current_page(), 2);

        settle(&mut view, Message::Query("lead".to_owned()));
        settle(&mut view, Message::Find);
        assert!(shows(&view, "No matches"));
        settle(&mut view, Message::Query(String::new()));
        assert!(view.search.is_none());
    }

    #[test]
    fn a_search_starts_at_the_shown_page() {
        let mut view = reading_at(Some(2));

        settle(&mut view, Message::Query("paper".to_owned()));
        settle(&mut view, Message::Find);

        assert_eq!(view.current_match().unwrap().page, 2);
        assert!(shows(&view, "2 of 2"));
    }

    #[test]
    fn zoom_goes_through_the_steps_and_draws_again() {
        let mut view = reading();
        settle(&mut view, viewport(0.0));
        let fitted = view.known_scale();

        settle(&mut view, Message::ZoomIn);
        assert!(view.known_scale() > fitted);
        assert!((view.images[&0].0 - view.resolution()).abs() < f32::EPSILON);
        settle(&mut view, Message::ZoomOut);
        settle(&mut view, Message::ZoomOut);
        assert!(view.known_scale() < fitted);
        settle(&mut view, Message::FitWidth);
        assert!((view.known_scale() - fitted).abs() < f32::EPSILON);
        settle(&mut view, Message::ZoomTo(137));
        assert!((view.known_scale() - 1.37 * PX_PER_PT).abs() < 0.001);
        settle(&mut view, Message::ZoomBy(2.0));
        assert!((view.known_scale() - 2.74 * PX_PER_PT).abs() < 0.001);
    }

    #[test]
    fn a_page_keeps_its_last_image_until_the_new_one_is_loaded() {
        let mut view = reading();
        settle(&mut view, viewport(0.0));
        let last = view.images[&0].1.id();

        let mut tasks = vec![view.update(Message::ZoomIn)];
        while let Some(task) = tasks.pop() {
            for message in run_task(task) {
                if !matches!(message, Message::Loaded(_)) {
                    tasks.push(view.update(message));
                }
            }
        }
        assert_eq!(view.before[&0].id(), last);

        let _ = view.update(Message::Loaded(view.drawings - 1));
        assert!(!view.before.is_empty());
        let _ = view.update(Message::Loaded(view.drawings));
        assert!(view.before.is_empty());
    }

    #[test]
    fn a_zoom_far_into_a_file_keeps_the_image_of_the_page_on_the_screen() {
        const PAGE: usize = 50;
        let pages: Vec<_> = (0..60).map(|_| lines(&["Fold the paper."])).collect();
        let mut view = reading();
        let _ = view.update(Message::Opened(Ok(PdfReader::open(pdf(&pages)).unwrap())));
        settle(&mut view, viewport(0.0));
        let place = Place {
            page: PAGE,
            within: 0.0,
        };
        let top = view.top_of(place, view.known_scale());
        settle(&mut view, viewport(top));
        let shown = view.images[&PAGE].1.id();

        let _ = view.update(Message::ZoomIn);

        assert_eq!(view.images[&PAGE].1.id(), shown);
    }

    #[test]
    fn a_file_that_opens_again_keeps_the_page_and_its_image() {
        let mut view = reading();
        settle(&mut view, viewport(900.0));
        settle(&mut view, Message::ZoomIn);
        let (page, zoom) = (view.current_page(), view.zoom);
        let last = view.images[&page].1.id();
        let old_answer = Message::Answer(view.file, Box::new(Message::TextRead(0, None)));

        let _ = view.update(Message::Opened(Ok(book())));

        assert_eq!((view.current_page(), view.zoom), (page, zoom));
        assert!(view.images.is_empty());
        assert_eq!(view.before[&page].id(), last);
        let _ = view.update(old_answer);
        assert!(view.texts.is_empty());
    }

    #[test]
    fn the_pages_follow_the_scale_of_the_display() {
        let mut view = reading();
        settle(&mut view, viewport(0.0));
        let scale = view.known_scale();
        assert!((view.images[&0].0 - 2.0 * scale).abs() < f32::EPSILON);

        for (display, density) in [(3.0, 3.0), (1.0, SMALLEST_DENSITY), (8.0, LARGEST_DENSITY)] {
            settle(&mut view, Message::Density(display));

            assert!((view.images[&0].0 - density * scale).abs() < f32::EPSILON);
            assert!((view.known_scale() - scale).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn a_window_on_another_display_draws_the_pages_again() {
        let view = reading();
        let localizer = Localizer::english();
        let mut ui = simulator(view.view(&localizer));

        let _ = ui.simulate([iced::Event::Window(window::Event::Rescaled(2.5))]);

        assert!(
            ui.into_messages()
                .any(|message| matches!(message, Message::Density(scale) if scale > 2.0))
        );
    }

    #[test]
    fn the_place_stays_when_the_size_of_the_pages_changes() {
        let mut view = reading();
        settle(&mut view, viewport(0.0));
        settle(&mut view, viewport(1500.0));
        let place = view.place;

        settle(&mut view, Message::ZoomIn);
        settle(
            &mut view,
            Message::Scrolled(Viewport {
                top: 1500.0,
                height: 600.0,
                width: 800.0,
                content: Size::new(900.0, 3600.0),
            }),
        );

        assert_eq!(view.place, place);
    }

    #[test]
    fn the_place_stays_in_a_different_window_of_the_same_size() {
        let mut view = reading();
        settle(&mut view, viewport(0.0));
        settle(&mut view, viewport(1500.0));
        let place = view.place;

        view.keep_place();
        let back = view.update(viewport(0.0));

        assert_eq!(view.place, place);
        assert!(back.units() > 0);
    }

    #[test]
    fn two_open_files_do_not_share_their_identifiers() {
        let (one, other) = (reading(), reading());

        assert_ne!(one.pages, other.pages);
        assert_ne!(one.find_input, other.find_input);
    }

    #[test]
    fn the_reader_offers_its_own_window_only_outside_of_it() {
        let view = reading();
        let localizer = Localizer::english();
        let clicked = |spot: Spot| {
            let mut ui = simulator(view.view_at(spot, &localizer));
            let found = ui.click(Icon::ExternalLink.unicode().to_string()).is_ok();
            (found, ui.into_messages().collect::<Vec<_>>())
        };

        for spot in [Spot::Research, Spot::Beside] {
            let (found, messages) = clicked(spot);
            assert!(found, "{spot:?}");
            assert!(
                messages
                    .iter()
                    .any(|message| matches!(message, Message::Show(Spot::Window))),
                "{spot:?}"
            );
        }
        assert!(!clicked(Spot::Window).0);
    }

    #[test]
    fn a_different_edition_gives_no_citation() {
        let mut view = PdfView::new(&edition(Vec::new()), "Atlas".to_owned(), None, None);
        settle(&mut view, Message::Opened(Ok(book())));

        assert_eq!(view.citation(), None);
        assert!(shows(&view, "Not the standard edition"));
    }

    const LINKS: &str = "<< /Subtype /Link /Rect [72 742 172 756] /Dest [6 0 R /XYZ 0 642 0] >> \
        << /Subtype /Link /Rect [72 700 172 714] /A << /S /URI /URI (https://example.com/ink) >> >>";
    const TO_INK: Point = Point::new(100.0, 90.0);
    const TO_THE_WEB: Point = Point::new(100.0, 135.0);

    /// A file with a table of contents and with links on its first page.
    fn linked() -> PdfView {
        let pages = [
            TestPage::Linked {
                content: lines(&["Good paper."]),
                annotations: LINKS,
            },
            TestPage::Text(lines(&["The ink must dry."])),
            TestPage::Text(lines(&["Fold the paper."])),
        ];
        let outline = "/Outlines << /First << /Title (Paper) /Dest [4 0 R /Fit] \
            /Next << /Title (Ink) /Dest [6 0 R /Fit] >> >> >>";
        let reader = PdfReader::open(pdf_of(&pages, outline)).unwrap();
        let mut view = PdfView::new(
            &edition(Vec::new()),
            "Field Notes".to_owned(),
            Some("field-notes".to_owned()),
            None,
        );
        settle(&mut view, Message::Opened(Ok(reader)));
        settle(&mut view, viewport(0.0));
        view
    }

    fn mark(id: u128, page: u32, own: bool) -> Annotation {
        Annotation {
            id: Uuid::from_u128(id),
            edition_id: Uuid::from_u128(20),
            page,
            areas: vec![PageArea {
                x: 72.0,
                y: 85.0,
                width: 60.0,
                height: 14.0,
            }],
            quote: "Good paper".to_owned(),
            note: "Order more of it.".to_owned(),
            shared: true,
            own,
            author_id: None,
            author_name: "Bob".to_owned(),
            created_at: jiff::Timestamp::UNIX_EPOCH,
            replies: Vec::new(),
        }
    }

    fn give(view: &mut PdfView, marks: Vec<Annotation>) {
        let loaded = pdf_notes::Message::Loaded(Ok(marks));
        settle(view, Message::Notes(loaded));
    }

    fn click(view: &mut PdfView, page: usize, place: Point) -> Vec<Message> {
        run_task(view.update(Message::Gesture(page, Gesture::Click(place))))
    }

    fn words_of(view: &PdfView, page: usize, spot: Spot) -> Vec<String> {
        view.page_entries(page, spot, &Localizer::english())
            .iter()
            .map(|entry| entry.words().to_owned())
            .collect()
    }

    #[test]
    fn a_click_on_a_mark_opens_its_comment_without_a_jump() {
        let mut view = linked();
        give(&mut view, vec![mark(1, 1, false), mark(2, 3, false)]);
        let place = view.place;

        let _ = click(&mut view, 0, Point::new(100.0, 90.0));

        assert!(view.notes.is_open());
        let selected = view.notes.selected().map(|note| note.id);
        assert_eq!(selected, Some(Uuid::from_u128(1)));
        assert!(shows(&view, "Order more of it."));
        assert_eq!(view.place, place);
        assert!(view.left.is_empty(), "the mark is above the link");

        let _ = click(&mut view, 0, Point::new(400.0, 400.0));
        assert!(view.notes.selected().is_none());
    }

    #[test]
    fn a_link_goes_to_its_page_and_the_way_back_stays() {
        let mut view = linked();
        let start = view.place;

        for message in click(&mut view, 0, TO_INK) {
            settle(&mut view, message);
        }
        assert_eq!(view.place.page, 1);

        settle(&mut view, Message::Back);
        assert_eq!(view.place, start);
        assert_eq!(view.left, []);
    }

    #[test]
    fn a_link_to_the_web_opens_in_the_browser() {
        let mut view = linked();

        let sent = click(&mut view, 0, TO_THE_WEB);
        let [follow] = sent.as_slice() else {
            panic!("{sent:?}");
        };
        let opened = run_task(view.update(follow.clone()));

        assert!(
            matches!(opened.as_slice(), [Message::OpenAddress(address)]
                if address == "https://example.com/ink"),
            "{opened:?}"
        );
    }

    #[test]
    fn the_table_of_contents_opens_and_goes_to_a_chapter() {
        let mut view = linked();
        assert!(!shows(&view, "Ink"));

        settle(&mut view, Message::Contents(pdf_contents::Message::Toggle));
        assert!(shows(&view, "Ink"));
        let go = pdf_contents::Message::Go(Destination { page: 1, top: 0.0 });
        settle(&mut view, Message::Contents(go));

        assert_eq!(view.place.page, 1);
        settle(&mut view, Message::Back);
        assert_eq!(view.place.page, 0);
    }

    #[test]
    fn a_right_click_has_the_commands_for_the_thing_below_the_pointer() {
        let mut view = linked();
        give(&mut view, vec![mark(1, 2, true)]);
        let menu = |view: &mut PdfView, page, place| {
            settle(view, Message::Gesture(page, Gesture::Menu(place)));
        };

        menu(&mut view, 0, Point::new(400.0, 400.0));
        let page = [
            "Cite this page",
            "Lift a table",
            "Fit the width",
            "Fit the page",
        ];
        assert_eq!(words_of(&view, 0, Spot::Research), page);
        assert_eq!(
            words_of(&view, 1, Spot::Research),
            page,
            "the pointer is on page 1"
        );
        assert_eq!(words_of(&view, 0, Spot::Beside)[0], "Insert the page");

        menu(&mut view, 0, TO_INK);
        assert_eq!(words_of(&view, 0, Spot::Research)[0], "Go to page 2");
        menu(&mut view, 0, TO_THE_WEB);
        assert_eq!(
            words_of(&view, 0, Spot::Research)[..2],
            ["Open the link", "Copy the address"]
        );
        menu(&mut view, 1, Point::new(100.0, 90.0));
        assert_eq!(
            words_of(&view, 1, Spot::Research)[..5],
            ["Open the comment", "Cite", "Edit", "Make private", "Delete"]
        );

        select(&mut view, 0, "good paper");
        menu(&mut view, 0, Point::new(100.0, 78.0));
        let area = view.texts[&0].areas(0, 3)[0];
        menu(&mut view, 0, Point::new(area.x + 5.0, area.y + 5.0));
        assert_eq!(
            words_of(&view, 0, Spot::Research)[..4],
            ["Copy", "Highlight", "Comment", "Cite the quotation"]
        );
    }

    #[test]
    fn the_keys_move_the_text_and_change_its_size() {
        let mut view = linked();

        settle(&mut view, Message::Key(ReaderKey::Down));
        assert!((view.viewport.unwrap().top - LINE).abs() < 0.01);
        settle(&mut view, Message::Key(ReaderKey::PageDown));
        assert!((view.viewport.unwrap().top - LINE - 540.0).abs() < 0.01);
        settle(&mut view, Message::Key(ReaderKey::End));
        assert!((view.viewport.unwrap().top - 2600.0).abs() < 0.01);
        settle(&mut view, Message::Key(ReaderKey::Start));
        assert!(view.viewport.unwrap().top.abs() < 0.01);

        let width = view.known_scale();
        settle(&mut view, Message::Key(ReaderKey::ZoomIn));
        assert!(view.known_scale() > width);
        settle(&mut view, Message::Key(ReaderKey::FitWidth));
        assert!((view.known_scale() - width).abs() < 0.001);
    }

    #[test]
    fn a_page_that_fits_is_complete_and_the_keys_turn_the_pages() {
        let mut view = linked();

        settle(&mut view, Message::FitPage);
        let height = view.sizes()[0].1 * view.known_scale();
        assert!(height <= 600.0 - 2.0 * PADDING + 0.01, "{height}");
        settle(&mut view, Message::Key(ReaderKey::PageDown));
        assert_eq!(
            view.place,
            Place {
                page: 1,
                within: 0.0
            }
        );
        settle(&mut view, Message::Key(ReaderKey::PageUp));
        assert_eq!(
            view.place,
            Place {
                page: 0,
                within: 0.0
            }
        );
    }

    #[test]
    fn escape_ends_one_thing_at_a_time_and_then_closes_the_file() {
        let mut view = linked();
        give(&mut view, vec![mark(1, 1, true)]);
        settle(&mut view, Message::Query("ink".to_owned()));
        settle(&mut view, Message::Find);
        select(&mut view, 0, "good");
        let edit = pdf_notes::Message::Edit(Uuid::from_u128(1));
        settle(&mut view, Message::Notes(edit));
        let escape = |view: &mut PdfView| {
            let sent = run_task(view.update(Message::Escape));
            sent.iter().any(|message| matches!(message, Message::Close))
        };

        assert!(!escape(&mut view));
        assert!(!view.notes.is_editing());
        assert!(!escape(&mut view));
        assert!(view.search.is_none());
        assert!(!escape(&mut view));
        assert_eq!(view.selection, None);
        assert!(escape(&mut view));
    }

    #[test]
    fn a_mark_with_a_comment_has_a_sign_and_a_card() {
        let mut view = linked();
        let mut plain = mark(2, 1, false);
        plain.note.clear();
        give(&mut view, vec![mark(1, 1, false), plain]);
        let localizer = Localizer::english();

        // The sign and the card of one mark, and the address of one link.
        assert_eq!(view.hints(0, 1.0, &localizer).len(), 3);
        assert_eq!(view.hands(0, 1.0).len(), 4);

        let place = view.texts[&0].areas(0, 0)[0];
        let press = Gesture::Press(Point::new(place.x + 1.0, place.y + 1.0));
        settle(&mut view, Message::Gesture(0, press));
        assert_eq!(
            view.hints(0, 1.0, &localizer).len(),
            1,
            "a drag hides cards"
        );
        settle(&mut view, Message::Gesture(0, Gesture::Release));
        assert_eq!(view.hints(0, 1.0, &localizer).len(), 3);
    }

    #[test]
    fn a_click_with_the_mouse_goes_through_the_card_to_the_mark() {
        let mut view = linked();
        settle(&mut view, Message::FitPage);
        give(&mut view, vec![mark(1, 1, false)]);
        let localizer = Localizer::english();
        let mut ui = simulator(view.view(&localizer));
        for (across, down) in (0..20_u16).flat_map(|x| (0..25_u16).map(move |y| (x, y))) {
            let place = (
                300.0 + f32::from(across) * 20.0,
                80.0 + f32::from(down) * 8.0,
            );
            ui.point_at(Point::from(place));
            let _ = ui.simulate(iced_test::simulator::click());
        }
        let clicked = ui.into_messages().any(|message| match message {
            Message::Gesture(0, Gesture::Click(place)) => view.notes.note_at(0, place).is_some(),
            _ => false,
        });
        assert!(clicked);
    }
}
