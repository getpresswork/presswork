use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use iced::alignment::{Horizontal, Vertical};
use iced::futures::channel::oneshot;
use iced::widget::scrollable::{AbsoluteOffset, Direction, Viewport as ScrollView};
use iced::widget::{
    Column, button, column, container, image, operation, responsive, row, rule, space, stack,
    tooltip,
};
use iced::{Color, ContentFit, Element, Fill, FillPortion, Point, Rectangle, Size, Task, window};
use presswork_api::{Edition, PageArea, PageRange};
use presswork_library::page_labels;
use presswork_ocr::{Area, Ocrs, PageImage, PageText, PdfReader};
use presswork_preview::Zoom;
use presswork_typst::markup_text;
use presswork_ui::color::LIGHT;
use presswork_ui::confirm::confirms;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::scale::scale;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog_button, scrollable, scrollbar, small_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::pdf_notes::{self, Notes, place_of};
use crate::pdf_page::{self, Gesture};
use crate::server_dialog::{Connection, Problem, problem, problem_text};

const PAGES: &str = "pdf-pages";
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
const SELECTION_ALPHA: f32 = 0.3;
const MATCH: Color = Color::from_rgb(1.0, 0.6, 0.1);
const MATCH_ALPHA: f32 = 0.22;
const CURRENT_MATCH_ALPHA: f32 = 0.45;
const HIGHLIGHT: Color = Color::from_rgb(1.0, 0.84, 0.1);
const HIGHLIGHT_ALPHA: f32 = 0.22;
const SELECTED_HIGHLIGHT_ALPHA: f32 = 0.42;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 22] = [
    "reader-scan",
    "reader-recognize",
    "reader-recognize-files",
    "reader-recognizing",
    "reader-recognize-failed",
    "reader-beside",
    "reader-insert",
    "reader-insert-page",
    "reader-no-text",
    "library-read",
    "library-open-page",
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
    Scrolled(Viewport),
    Density(f32),
    ZoomIn,
    ZoomOut,
    FitWidth,
    PageInput(String),
    GoToPage,
    Gesture(usize, Gesture),
    Query(String),
    Find,
    NextMatch,
    PreviousMatch,
    Copy,
    Highlight,
    Notes(pdf_notes::Message),
    Cite,
    Insert,
    Beside,
    Recognize,
    Recognized(usize, Option<Arc<PageText>>),
    Close,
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
    pressed: Option<(usize, usize)>,
    selection: Option<Letters>,
    page_input: Option<String>,
    query: String,
    search: Option<Search>,
    notes: Notes,
    is_local: bool,
    engine: Option<Arc<Ocrs>>,
    recognition: Recognition,
    recognizing: Option<usize>,
    recognized: HashSet<usize>,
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
            pressed: None,
            selection: None,
            page_input: None,
            query: String::new(),
            search: None,
            notes: Notes::default(),
            is_local: false,
            engine: None,
            recognition: Recognition::Missing,
            recognizing: None,
            recognized: HashSet::new(),
        }
    }

    pub(crate) fn load(&mut self, connection: &Connection) -> Task<Message> {
        let notes = self
            .notes
            .load(self.edition, connection)
            .map(Message::Notes);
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
        Task::batch([window_density(), file, notes])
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
        if words.is_empty() {
            return Some(page);
        }
        Some(quotation(&words, &page))
    }

    pub(crate) fn set_engine(&mut self, engine: Arc<Ocrs>) -> Task<Message> {
        self.engine = Some(engine);
        self.recognize()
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
        let words = self.selected_text();
        if !words.is_empty() {
            return Some(Insertion {
                text: markup_text(&words),
                is_page: false,
                starts_paragraph: false,
            });
        }
        let page = self.current_page();
        let found = self.texts.get(&page)?.paragraphs();
        if found.paragraphs.is_empty() {
            return None;
        }
        let paragraphs: Vec<String> = found
            .paragraphs
            .iter()
            .map(|paragraph| markup_text(paragraph))
            .collect();
        Some(Insertion {
            text: format!(
                "// {}, p. {}\n{}\n",
                self.title,
                self.label(page),
                paragraphs.join("\n\n")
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

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        let task = match message {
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
            Message::Answer(file, _) if file != self.file => Task::none(),
            Message::Answer(_, message) => return self.update(*message),
            Message::Loaded(drawing) => {
                if drawing == self.drawings {
                    self.before.clear();
                }
                Task::none()
            }
            Message::TextRead(page, text) => {
                self.reading.remove(&page);
                self.texts.insert(page, text.unwrap_or_default());
                self.search_on()
            }
            Message::Scrolled(viewport) => self.scrolled(viewport),
            Message::Density(density) => {
                self.density = density.clamp(SMALLEST_DENSITY, LARGEST_DENSITY);
                Task::none()
            }
            Message::ZoomIn | Message::ZoomOut | Message::FitWidth => {
                self.set_zoom(&message);
                self.return_to_place().unwrap_or_else(Task::none)
            }
            Message::PageInput(page) => {
                self.page_input = Some(page);
                Task::none()
            }
            Message::GoToPage => self.go_to_page(),
            Message::Gesture(page, gesture) => {
                self.gesture(page, gesture);
                Task::none()
            }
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
            Message::Copy => match self.selected_text() {
                words if words.is_empty() => Task::none(),
                words => iced::clipboard::write(words),
            },
            Message::Highlight => self.highlight(),
            Message::Notes(message) => self.notes_message(message),
            Message::Recognized(page, text) => {
                self.recognizing = None;
                self.recognized.insert(page);
                if let Some(text) = text {
                    self.texts.insert(page, text);
                }
                Task::none()
            }
            Message::Cite
            | Message::Insert
            | Message::Beside
            | Message::Recognize
            | Message::Close => Task::none(),
        };
        Task::batch([task, self.fetch_near(), self.recognize()])
    }

    fn highlight(&mut self) -> Task<Message> {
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
            .add(self.edition, chosen.page, areas, quote)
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
        let Some((page, top)) = place else {
            return task;
        };
        let above = self
            .viewport
            .map_or(0.0, |viewport| viewport.height * READ_AT);
        let shown = self.show(page, top * self.known_scale() - above);
        Task::batch([task, shown])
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
        self.reading.clear();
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

    fn scale(&self, width: f32) -> f32 {
        let widest = self.widest();
        match self.zoom {
            Zoom::Percent(percent) => f32::from(percent) / f32::from(FULL_SIZE) * PX_PER_PT,
            Zoom::FitWidth if widest > 0.0 => ((width - SCROLLBAR_SPACE - 2.0 * PADDING) / widest)
                .clamp(SMALLEST_SCALE, LARGEST_SCALE),
            Zoom::FitWidth => PX_PER_PT,
        }
    }

    fn known_scale(&self) -> f32 {
        self.viewport
            .map_or(PX_PER_PT, |viewport| self.scale(viewport.width))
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
        Some(scroll_task(top))
    }

    fn show(&mut self, page: usize, below: f32) -> Task<Message> {
        self.place = Place { page, within: 0.0 };
        if self.viewport.is_none() {
            return Task::none();
        }
        let scale = self.known_scale();
        let top = (self.top_of(self.place, scale) + below).max(0.0);
        self.place = self.place_at(top, scale);
        scroll_task(top)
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

    fn gesture(&mut self, page: usize, gesture: Gesture) {
        if let Gesture::Press(place) = gesture {
            self.notes.select_at(page, place);
        }
        let Some(text) = self.texts.get(&page) else {
            return;
        };
        match gesture {
            Gesture::Press(place) => {
                self.selection = None;
                self.pressed = text.nearest(place.x, place.y).map(|letter| (page, letter));
            }
            Gesture::Word(place) => {
                self.pressed = None;
                self.selection = text
                    .nearest(place.x, place.y)
                    .and_then(|letter| text.word_at(letter))
                    .map(|(from, to)| Letters { page, from, to });
            }
            Gesture::Drag(place) => {
                let Some((pressed_page, from)) = self.pressed else {
                    return;
                };
                if pressed_page == page
                    && let Some(to) = text.nearest(place.x, place.y)
                    && (to != from || self.selection.is_some())
                {
                    self.selection = Some(Letters { page, from, to });
                }
            }
        }
    }

    fn selected_text(&self) -> String {
        self.selection
            .and_then(|chosen| {
                let text = self.texts.get(&chosen.page)?;
                Some(text.selected(chosen.from, chosen.to))
            })
            .unwrap_or_default()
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

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let tools = matches!(self.state, State::Ready(_)).then(|| self.tools(localizer));
        self.framed(
            column![self.header(localizer)].push(tools),
            false,
            localizer,
        )
    }

    pub(crate) fn view_beside<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let tools = matches!(self.state, State::Ready(_)).then(|| self.tools_beside(localizer));
        self.framed(column![].push(tools), true, localizer)
    }

    fn framed<'a>(
        &'a self,
        content: Column<'a, Message>,
        notes_below: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let body: Element<'a, Message> = match &self.state {
            State::Loading => container(skeleton(12).view()).padding(gap::XL).into(),
            State::Failed(Trouble::File) => {
                note(localizer.text("reader-not-pdf"), Some(Tone::Danger))
            }
            State::Failed(Trouble::Server(problem)) => {
                note(problem_text(problem, localizer), Some(Tone::Danger))
            }
            State::Ready(_) => {
                let pages = responsive(move |size| self.pages_view(size));
                let notes = self.notes.is_open().then(|| {
                    self.notes
                        .view(|page| self.label(page), self.key.is_some(), localizer)
                        .map(Message::Notes)
                });
                match notes {
                    None => pages.into(),
                    Some(notes) if notes_below => column![
                        container(pages).height(FillPortion(PAGES_SHARE)),
                        rule::horizontal(1).style(style::hairline),
                        container(notes).height(FillPortion(NOTES_SHARE)),
                    ]
                    .into(),
                    Some(notes) => row![
                        pages,
                        rule::vertical(1).style(style::hairline),
                        container(notes).width(pdf_notes::PANEL_WIDTH),
                    ]
                    .into(),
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
        let title = container(
            text(self.title.as_str())
                .font(font::UI_SEMIBOLD)
                .wrapping(iced::widget::text::Wrapping::None),
        )
        .width(Fill)
        .clip(true);
        let mut header = row![back, title]
            .spacing(gap::S)
            .padding([gap::S, gap::M])
            .align_y(Vertical::Center);
        if matches!(self.state, State::Ready(_)) {
            if self.selection.is_some() {
                header = header
                    .push(
                        dialog_button(localizer.text("reader-highlight"), style::secondary)
                            .on_press(Message::Highlight),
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

    fn tools_beside<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let action = |id: &str, message: Message| {
            small_button(localizer.text(id), style::secondary).on_press(message)
        };
        let mut actions = row![].spacing(gap::S).align_y(Vertical::Center);
        if self.selection.is_some() {
            let highlight =
                (!self.is_local).then(|| action("reader-highlight", Message::Highlight));
            actions = actions
                .push(action("reader-insert", Message::Insert))
                .push(highlight)
                .push(confirms(action("reader-copy", Message::Copy)));
        } else {
            actions = actions.push(action("reader-insert-page", Message::Insert));
        }
        if self.key.is_some() {
            let words = if self.selection.is_some() {
                "reader-cite-quotation"
            } else {
                "reader-cite-page"
            };
            actions = actions
                .push(small_button(localizer.text(words), style::primary).on_press(Message::Cite));
        }
        column![
            row![
                self.page_tools(localizer),
                self.zoom_tools(),
                space::horizontal(),
            ]
            .push((!self.is_local).then(|| self.notes_tool(localizer)))
            .spacing(gap::M)
            .align_y(Vertical::Center),
            self.find_tools(localizer),
            actions.wrap(),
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
        let words = if self.selection.is_some() {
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

    fn zoom_tools<'a>(&self) -> Element<'a, Message> {
        let percent = 100.0 * self.known_scale() / PX_PER_PT;
        row![
            tool(Icon::ZoomOut, false, Some(Message::ZoomOut)),
            text(format!("{percent:.0}%"))
                .size(font_size::SMALL)
                .font(font::MONO)
                .style(style::muted)
                .width(PERCENT_WIDTH)
                .align_x(Horizontal::Center),
            tool(Icon::ZoomIn, false, Some(Message::ZoomIn)),
            tool(
                Icon::MoveHorizontal,
                self.zoom == Zoom::FitWidth,
                Some(Message::FitWidth)
            ),
        ]
        .align_y(Vertical::Center)
        .into()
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

    fn tools<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let beside = chrome::tip(
            tool(Icon::PanelRight, false, Some(Message::Beside)),
            localizer.text("reader-beside"),
            tooltip::Position::Bottom,
        );
        row![
            self.page_tools(localizer),
            self.zoom_tools(),
            space::horizontal(),
            self.find_tools(localizer),
            self.notes_tool(localizer),
            beside,
        ]
        .spacing(gap::L)
        .padding([gap::XS, gap::M])
        .align_y(Vertical::Center)
        .into()
    }

    fn find_tools<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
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
                    .on_input(Message::Query)
                    .on_submit(Message::Find)
                    .size(font_size::SMALL)
                    .padding([gap::XS, gap::S])
                    .width(FIND_WIDTH)
                    .style(style::field),
            )
            .push(tool(
                Icon::ChevronUp,
                false,
                found.then_some(Message::PreviousMatch),
            ))
            .push(tool(
                Icon::ChevronDown,
                false,
                found.then_some(Message::NextMatch),
            ))
            .into()
    }

    fn pages_view(&self, size: Size) -> Element<'_, Message> {
        let scale = self.scale(size.width);
        let near = self.near_pages();
        let pages = self
            .sizes()
            .iter()
            .enumerate()
            .map(|(page, (width, height))| {
                let size = Size::new(width * scale, height * scale);
                if near.contains(&page) {
                    self.page_view(page, size, scale)
                } else {
                    paper(space(), size)
                }
            });
        let width = (size.width - SCROLLBAR_SPACE).max(self.widest() * scale + 2.0 * PADDING);
        scrollable(
            column(pages)
                .spacing(PAGE_GAP)
                .padding(PADDING)
                .align_x(Horizontal::Center)
                .width(width),
        )
        .id(PAGES)
        .direction(Direction::Both {
            vertical: scrollbar(),
            horizontal: scrollbar(),
        })
        .on_scroll(|viewport| Message::Scrolled(viewport.into()))
        .width(Fill)
        .height(Fill)
        .into()
    }

    fn page_view(&self, page: usize, size: Size, scale: f32) -> Element<'_, Message> {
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
            let in_points = |place: Point| Point::new(place.x / scale, place.y / scale);
            Message::Gesture(
                page,
                match gesture {
                    Gesture::Press(place) => Gesture::Press(in_points(place)),
                    Gesture::Word(place) => Gesture::Word(in_points(place)),
                    Gesture::Drag(place) => Gesture::Drag(in_points(place)),
                },
            )
        })
        .marks(self.marks(page, scale))
        .on_copy(selected.then_some(Message::Copy))
        .on_scale(Message::Density);
        let edge = container(space().width(size.width).height(size.height)).style(style::paper);
        stack![paper(picture, size), edge, letters].into()
    }

    fn highlights(&self, page: usize, scale: f32) -> Vec<(Rectangle, Color)> {
        self.notes
            .on_page(page)
            .map(|(area, selected)| {
                let alpha = if selected {
                    SELECTED_HIGHLIGHT_ALPHA
                } else {
                    HIGHLIGHT_ALPHA
                };
                let area = Rectangle {
                    x: area.x * scale,
                    y: area.y * scale,
                    width: area.width * scale,
                    height: area.height * scale,
                };
                (area, HIGHLIGHT.scale_alpha(alpha))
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

fn window_density() -> Task<Message> {
    let scale = scale();
    window::oldest()
        .and_then(window::scale_factor)
        .map(move |density| Message::Density(density * scale))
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

fn scaled(area: Area, scale: f32) -> Rectangle {
    Rectangle {
        x: area.x * scale,
        y: area.y * scale,
        width: area.width * scale,
        height: area.height * scale,
    }
}

fn scroll_task(top: f32) -> Task<Message> {
    operation::scroll_to(
        PAGES,
        AbsoluteOffset {
            x: None,
            y: Some(top),
        },
    )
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

fn tool<'a>(symbol: Icon, selected: bool, message: Option<Message>) -> Element<'a, Message> {
    button(icon(symbol))
        .padding(gap::XS)
        .style(style::tab(selected))
        .on_press_maybe(message)
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_api::{Annotation, LabelStyle};
    use presswork_client::Api;
    use presswork_ocr::testing::{lines, pdf};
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

        let sent = run_task(view.update(Message::Highlight));

        assert_eq!(view.selection, None);
        assert!(
            sent.iter()
                .any(|message| matches!(message, Message::Notes(pdf_notes::Message::Added(_)))),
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
        };
        let _ = view.update(Message::Notes(pdf_notes::Message::Added(Ok(note))));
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
    fn a_different_edition_gives_no_citation() {
        let mut view = PdfView::new(&edition(Vec::new()), "Atlas".to_owned(), None, None);
        settle(&mut view, Message::Opened(Ok(book())));

        assert_eq!(view.citation(), None);
        assert!(shows(&view, "Not the standard edition"));
    }
}
