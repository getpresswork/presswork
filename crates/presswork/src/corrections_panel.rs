//! The list of things to correct in the next edition of the book.

use std::path::{Path, PathBuf};

use iced::alignment::{Horizontal, Vertical};
use iced::keyboard::{self, key};
use iced::widget::text_editor::{self, Content};
use iced::widget::{Column, button, column, container, row, stack};
use iced::{Element, Event, Fill, event, padding, window};
use jiff::civil::Date;
use presswork_i18n::dates;
use presswork_project::{Correction, Corrections, Passage, Scope};
use presswork_ui::control::WithKeys as _;
use presswork_ui::icon::Icon;
use presswork_ui::line::{line, width_of};
use presswork_ui::status::trouble;
use presswork_ui::widget::{
    checkbox, list_title, note, scrollable, small_button, small_field, tab, text,
};
use presswork_ui::{font, font_size, form, size, space as gap, style};

use crate::i18n::{FluentArgs, Localizer};
use crate::task_row::{CHECK_PLACE, with_check_at_top};
use crate::{confirm, right_click, tool_header};

pub(crate) const PAGE_INPUT: &str = "correction-page";
pub(crate) const TEXT_INPUT: &str = "correction-text";
const TEXT_HEIGHT: f32 = 60.0;
const PAGE_WIDTH: f32 = 72.0;
/// The place for two icon buttons and the space before them.
const ACTIONS_WIDTH: f32 = 2.0 * (size::ICON_SMALL + 2.0 * gap::XXS) + gap::XS + gap::S;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 24] = [
    "menu-correction",
    "text-menu-correction",
    "corrections-title",
    "corrections-add",
    "corrections-empty",
    "corrections-reprint",
    "corrections-new-edition",
    "corrections-for-reprint",
    "corrections-for-new-edition",
    "corrections-to-reprint",
    "corrections-to-new-edition",
    "corrections-page",
    "corrections-page-label",
    "corrections-words-label",
    "corrections-text-label",
    "corrections-save",
    "corrections-save-change",
    "corrections-cancel",
    "corrections-edit",
    "corrections-delete",
    "corrections-done",
    "corrections-not-done",
    "corrections-hide-done",
    "corrections-open-file",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Toggle,
    Start,
    Page(String),
    Words(String),
    Text(text_editor::Action),
    Scope(Scope),
    Save,
    Cancel,
    Go(String),
    Edit(String),
    Done(String, bool),
    Move(String, Scope),
    Delete(String),
    Keep,
    HideDone(bool),
    Copy(String),
    OpenFile,
    /// Opens the errata sheet of the book.
    Errata,
}

/// Where the list on the screen comes from. The open editor of the file has a revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Source {
    pub(crate) root: PathBuf,
    pub(crate) revision: Option<u64>,
}

#[derive(Debug, Default)]
struct Form {
    /// The name of the entry that a person edits.
    id: Option<String>,
    page: String,
    words: String,
    passage: Option<Passage>,
    text: Content,
    scope: Scope,
}

impl Form {
    fn of(entry: &Correction) -> Self {
        Self {
            id: (!entry.id.is_empty()).then(|| entry.id.clone()),
            page: entry.page.clone().unwrap_or_default(),
            words: entry.words.clone().unwrap_or_default(),
            passage: entry.passage.clone(),
            text: Content::with_text(&entry.text),
            scope: entry.scope,
        }
    }

    fn correction(&self) -> Option<Correction> {
        let filled = |words: &str| {
            let words = words.trim();
            (!words.is_empty()).then(|| words.to_owned())
        };
        Some(Correction {
            page: filled(&self.page),
            words: filled(&self.words),
            passage: self.passage.clone(),
            text: filled(&self.text.text())?,
            scope: self.scope,
            ..Correction::default()
        })
    }
}

#[derive(Debug, Default)]
pub(crate) struct CorrectionsPanel {
    open: bool,
    source: Option<Source>,
    entries: Vec<Correction>,
    /// The line of the file that is not correct.
    wrong: Option<usize>,
    selected: Option<String>,
    deletes: bool,
    hides_done: bool,
    form: Option<Form>,
}

impl CorrectionsPanel {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
        self.deletes = false;
    }

    pub(crate) fn show(&mut self) {
        self.open = true;
    }

    pub(crate) fn is_from(&self, source: &Source) -> bool {
        self.source.as_ref() == Some(source)
    }

    pub(crate) fn expire(&mut self) {
        self.source = None;
    }

    pub(crate) fn read(&mut self, source: Source, text: &str) {
        let other_book = self.source.as_ref().map(|old| &old.root) != Some(&source.root);
        if self.source.is_some() && other_book {
            self.form = None;
            self.selected = None;
        }
        self.source = Some(source);
        self.wrong = None;
        self.entries = match Corrections::parse(text) {
            Ok(list) => list.into_entries(),
            Err(error) => {
                self.wrong = Some(error.line);
                Vec::new()
            }
        };
    }

    pub(crate) fn entries(&self) -> &[Correction] {
        &self.entries
    }

    /// If an entry is already for the same words at the same place.
    pub(crate) fn has(&self, entry: &Correction) -> bool {
        self.entries
            .iter()
            .any(|known| (&known.words, &known.passage) == (&entry.words, &entry.passage))
    }

    pub(crate) fn entry(&self, id: &str) -> Option<&Correction> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub(crate) fn select(&mut self, id: String) {
        self.deletes = false;
        self.selected = Some(id);
    }

    /// Opens the form for a new entry, with the facts that are known.
    pub(crate) fn start(&mut self, entry: &Correction) {
        self.open = true;
        self.selected = None;
        self.form = Some(Form::of(entry));
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.open && (self.form.is_some() || self.deletes)
    }

    /// The new state from the form, and the name of its entry if it is not new.
    pub(crate) fn written(&self) -> Option<(Option<String>, Correction)> {
        let form = self.form.as_ref()?;
        Some((form.id.clone(), form.correction()?))
    }

    pub(crate) fn close_form(&mut self) {
        self.form = None;
    }

    /// The first click asks, and the second click deletes.
    pub(crate) fn confirms_delete(&mut self, id: &str) -> bool {
        if self.deletes && self.selected.as_deref() == Some(id) {
            self.deletes = false;
            return true;
        }
        self.selected = Some(id.to_owned());
        self.deletes = true;
        false
    }

    /// Changes only what the panel shows.
    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Edit(id) => {
                self.form = self.entry(&id).map(Form::of);
                self.select(id);
            }
            Message::Cancel => {
                self.form = None;
                self.deletes = false;
            }
            Message::Keep => self.deletes = false,
            Message::HideDone(hides) => self.hides_done = hides,
            message => {
                if let Some(form) = &mut self.form {
                    match message {
                        Message::Page(page) => form.page = page,
                        Message::Words(words) => form.words = words,
                        Message::Text(action) => form.text.perform(action),
                        Message::Scope(scope) => form.scope = scope,
                        _ => {}
                    }
                }
            }
        }
    }

    fn of_scope(&self, scope: Scope) -> Vec<&Correction> {
        let mut entries: Vec<&Correction> = self
            .entries
            .iter()
            .filter(|entry| entry.scope == scope && !(self.hides_done && entry.done.is_some()))
            .collect();
        entries.sort_by_cached_key(|entry| page_order(entry.page.as_deref()));
        entries
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer, today: Date) -> Element<'a, Message> {
        let sheet = (!self.entries.is_empty()).then(|| {
            tool_header::action(
                Icon::ReceiptText,
                localizer.text("errata-open"),
                Message::Errata,
                "errata-open",
            )
        });
        let add = tool_header::action(
            Icon::Plus,
            localizer.text("corrections-add"),
            Message::Start,
            "corrections-add",
        );
        // The button to add stays at its place when the sheet appears.
        let actions = sheet.into_iter().chain([add]).collect();
        let header = tool_header::view(
            localizer,
            "corrections",
            localizer.text("corrections-title"),
            actions,
            Message::Toggle,
        );
        let mut content = column![tool_header::inset(header)].spacing(gap::S);
        if let Some(form) = self.form.as_ref().filter(|form| form.id.is_none()) {
            content = content.push(tool_header::inset(form_view(form, localizer)));
        }
        let has_done = self.entries.iter().any(|entry| entry.done.is_some());
        let hide = has_done.then(|| {
            tool_header::inset(
                checkbox(self.hides_done)
                    .label(localizer.text("corrections-hide-done"))
                    .text_size(font_size::SMALL)
                    .on_toggle(Message::HideDone)
                    .with_keys(),
            )
        });
        container(
            content
                .push(scrollable(self.list(localizer, today)).height(Fill))
                .push(hide),
        )
        .padding(tool_header::AROUND_LISTS)
        .width(Fill)
        .height(Fill)
        .style(style::panel)
        .into()
    }

    fn list<'a>(&'a self, localizer: &Localizer, today: Date) -> Element<'a, Message> {
        if let Some(number) = self.wrong {
            let open = small_button(localizer.text("corrections-open-file"), style::secondary)
                .on_press(Message::OpenFile)
                .with_keys();
            let wrong = trouble(wrong_file(number, localizer));
            return tool_header::inset(column![wrong, open].spacing(gap::S));
        }
        if self.entries.is_empty() {
            let empty = self
                .form
                .is_none()
                .then(|| note(localizer.text("corrections-empty")));
            return tool_header::inset(column![].push(empty));
        }
        let page_width = self
            .entries
            .iter()
            .filter_map(|entry| page_words(entry, localizer))
            .map(|words| width_of(&words, font_size::SMALL, font::UI).ceil() + gap::S)
            .fold(0.0, f32::max);
        let groups = [
            (Scope::Reprint, "corrections-for-reprint"),
            (Scope::NewEdition, "corrections-for-new-edition"),
        ];
        let groups = groups.into_iter().filter_map(|(scope, title)| {
            let entries = self.of_scope(scope);
            (!entries.is_empty()).then(|| {
                let title = container(list_title(localizer.text(title)))
                    .padding(padding::horizontal(gap::S).bottom(gap::XS));
                let rows = entries
                    .into_iter()
                    .map(|entry| self.entry_view(entry, page_width, localizer, today));
                column![title, column(rows)].into()
            })
        });
        Column::with_children(groups).spacing(gap::M).into()
    }

    fn entry_view<'a>(
        &'a self,
        entry: &'a Correction,
        page_width: f32,
        localizer: &Localizer,
        today: Date,
    ) -> Element<'a, Message> {
        let edited = self.form.as_ref();
        if let Some(form) = edited.filter(|form| form.id.as_ref() == Some(&entry.id)) {
            return tool_header::inset(form_view(form, localizer));
        }
        let is_done = entry.done.is_some();
        let is_selected = self.selected.as_deref() == Some(entry.id.as_str());
        let page = page_words(entry, localizer).map(note);
        let words = entry.words.as_deref().map(|words| {
            let words = line(quoted(words)).width(Fill);
            if is_done {
                words.style(style::muted)
            } else {
                words
            }
        });
        let correction = text(entry.text.as_str());
        let correction = if words.is_some() {
            correction.size(font_size::SMALL)
        } else {
            correction
        };
        let correction = if is_done {
            correction.style(style::muted)
        } else {
            correction
        };
        let end = is_selected.then(|| {
            container(self.actions(&entry.id, localizer))
                .height(size::ROW)
                .align_y(Vertical::Center)
        });
        // The question to delete takes the line.
        let about = (!(is_selected && self.deletes)).then(|| {
            line(byline(entry, localizer, today))
                .size(font_size::SMALL)
                .style(style::muted)
                .width(Fill)
        });
        let place_of_actions = if is_selected { ACTIONS_WIDTH } else { 0.0 };
        let about = container(column![].push(about))
            .padding(padding::right(place_of_actions))
            .align_y(Vertical::Center)
            .height(size::ROW);
        let content = row![
            container(column![].push(page)).width(page_width),
            column![].push(words).push(correction).push(about)
        ];
        let row = button(content)
            .padding(padding::top(gap::XS).left(CHECK_PLACE).right(gap::S))
            .width(Fill)
            .style(style::list_item(is_selected))
            .on_press(Message::Go(entry.id.clone()))
            .with_keys();
        let toggle = Message::Done(entry.id.clone(), !is_done);
        let row = with_check_at_top(row, check_id(&entry.id), is_done, toggle);
        let row = stack![row].push(end.map(|end| {
            container(end)
                .width(Fill)
                .height(Fill)
                .align_x(Horizontal::Right)
                .align_y(Vertical::Bottom)
                .padding(padding::right(gap::S))
        }));
        right_click::row_menu(row, &entry.id, localizer, |localizer| {
            menu(entry, localizer)
        })
    }

    /// The actions of the selected entry. They are in the line of the date, so nothing moves.
    fn actions<'a>(&self, id: &str, localizer: &Localizer) -> Element<'a, Message> {
        if self.deletes {
            return confirm::question(
                localizer,
                localizer.text("corrections-delete"),
                Message::Delete(id.to_owned()),
                Message::Keep,
            );
        }
        let action = |icon, words: &str, message| {
            tool_header::action(icon, localizer.text(words), message, words.to_owned())
        };
        row![
            action(
                Icon::Pencil,
                "corrections-edit",
                Message::Edit(id.to_owned())
            ),
            action(
                Icon::Trash2,
                "corrections-delete",
                Message::Delete(id.to_owned())
            ),
        ]
        .spacing(gap::XS)
        .into()
    }
}

fn menu(
    entry: &Correction,
    localizer: &Localizer,
) -> Vec<presswork_ui::context_menu::Entry<Message>> {
    let id = || entry.id.clone();
    let command = |icon, words, message| right_click::entry(localizer, icon, words, message);
    let is_done = entry.done.is_some();
    let (mark, words) = if is_done {
        (Icon::Undo2, "corrections-not-done")
    } else {
        (Icon::Check, "corrections-done")
    };
    let (other, move_to) = match entry.scope {
        Scope::Reprint => (Scope::NewEdition, "corrections-to-new-edition"),
        Scope::NewEdition => (Scope::Reprint, "corrections-to-reprint"),
    };
    vec![
        right_click::go(localizer, Message::Go(id()))
            .enabled(entry.page.is_some() || entry.passage.is_some()),
        command(mark, words, Message::Done(id(), !is_done)).group(),
        command(Icon::Pencil, "corrections-edit", Message::Edit(id())),
        command(Icon::ArrowRightLeft, move_to, Message::Move(id(), other)),
        right_click::copy(localizer, Message::Copy(entry.text.clone())).group(),
        command(Icon::Trash2, "corrections-delete", Message::Delete(id())).group(),
    ]
}

fn form_view<'a>(form: &'a Form, localizer: &Localizer) -> Element<'a, Message> {
    let save = form.correction().is_some().then_some(Message::Save);
    let page = small_field("", &form.page)
        .id(PAGE_INPUT)
        .on_input(Message::Page)
        .on_submit_maybe(save.clone());
    let words = small_field("", &form.words)
        .on_input(Message::Words)
        .on_submit_maybe(save.clone());
    let correction = right_click::text_area(
        iced::widget::text_editor(&form.text)
            .id(TEXT_INPUT)
            .on_action(Message::Text)
            .size(font_size::SMALL)
            .height(TEXT_HEIGHT)
            .padding([gap::XS, gap::S])
            .style(style::area_or_error(true)),
        &form.text,
    );
    let scopes = [
        (Scope::Reprint, "corrections-reprint"),
        (Scope::NewEdition, "corrections-new-edition"),
    ]
    .map(|(scope, words)| {
        tab(localizer.text(words), form.scope == scope)
            .on_press(Message::Scope(scope))
            .with_keys()
    });
    let save_words = if form.id.is_some() {
        "corrections-save-change"
    } else {
        "corrections-save"
    };
    let label = |id| localizer.text(id);
    let lines = column![
        row![
            container(form::stacked(label("corrections-page-label"), page)).width(PAGE_WIDTH),
            form::stacked(label("corrections-words-label"), words),
        ]
        .spacing(gap::S),
        form::stacked(label("corrections-text-label"), correction),
        row(scopes).spacing(gap::XS).wrap(),
        row![
            small_button(localizer.text(save_words), style::primary)
                .on_press_maybe(save)
                .with_keys(),
            small_button(localizer.text("corrections-cancel"), style::ghost)
                .on_press(Message::Cancel)
                .with_keys(),
        ]
        .spacing(gap::XS),
    ]
    .spacing(gap::S);
    container(lines)
        .padding(gap::S)
        .width(Fill)
        .style(style::card)
        .into()
}

fn check_id(entry: &str) -> String {
    format!("correction-done-{entry}")
}

/// The words in quotation marks, in one line.
pub(crate) fn quoted(words: &str) -> String {
    let words: Vec<&str> = words.split_whitespace().collect();
    format!("“{}”", words.join(" "))
}

pub(crate) fn page_words(entry: &Correction, localizer: &Localizer) -> Option<String> {
    let mut args = FluentArgs::new();
    args.set("page", entry.page.clone()?);
    Some(localizer.format("corrections-page", &args))
}

/// Who added the entry, and the day.
fn byline(entry: &Correction, localizer: &Localizer, today: Date) -> String {
    let day = entry
        .added
        .map(|added| dates::short_day(localizer, added, today));
    match (&entry.by, day) {
        (Some(name), Some(day)) => {
            let mut args = FluentArgs::new();
            args.set("name", name.clone());
            args.set("day", day);
            localizer.format("corrections-added", &args)
        }
        (Some(name), None) => name.clone(),
        (None, day) => day.unwrap_or_default(),
    }
}

/// The pages before the first chapter have Roman numbers. An entry without a page is at the end.
pub(crate) fn page_order(page: Option<&str>) -> (u8, u32, String) {
    let Some(page) = page else {
        return (3, 0, String::new());
    };
    let first = page
        .split(|character: char| !character.is_alphanumeric())
        .next()
        .unwrap_or_default();
    if let Ok(number) = first.parse() {
        return (1, number, page.to_owned());
    }
    match roman(first) {
        Some(number) => (0, number, page.to_owned()),
        None => (2, 0, page.to_owned()),
    }
}

fn roman(number: &str) -> Option<u32> {
    let values: Option<Vec<u32>> = number
        .chars()
        .map(|digit| match digit.to_ascii_lowercase() {
            'i' => Some(1),
            'v' => Some(5),
            'x' => Some(10),
            'l' => Some(50),
            'c' => Some(100),
            'd' => Some(500),
            'm' => Some(1000),
            _ => None,
        })
        .collect();
    let values = values.filter(|values| !values.is_empty())?;
    let mut sum = 0;
    for (index, value) in values.iter().enumerate() {
        if values.get(index + 1).is_some_and(|next| next > value) {
            sum -= i64::from(*value);
        } else {
            sum += i64::from(*value);
        }
    }
    u32::try_from(sum).ok()
}

pub(crate) fn panel_key(
    event: Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    let Event::Keyboard(keyboard::Event::KeyPressed { key: pressed, .. }) = event else {
        return None;
    };
    (pressed == keyboard::Key::Named(key::Named::Escape)).then_some(Message::Cancel)
}

/// The file of an entry, if its words are in the text.
/// The message for a file that is not a list.
pub(crate) fn wrong_file(line: usize, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("line", line);
    localizer.format("corrections-wrong", &args)
}

pub(crate) fn file_of(entry: &Correction) -> Option<&Path> {
    entry.passage.as_ref().map(|passage| passage.file.as_path())
}

#[cfg(test)]
mod tests {
    use iced_test::selector::id;
    use iced_test::simulator;

    use super::*;
    use crate::testing::from_menu;

    const TODAY: Date = Date::constant(2027, 1, 20);

    fn entry(id: &str, page: Option<&str>, words: Option<&str>, text: &str) -> Correction {
        Correction {
            id: id.to_owned(),
            page: page.map(str::to_owned),
            words: words.map(str::to_owned),
            text: text.to_owned(),
            by: Some("Ann Lee".to_owned()),
            added: Some(Date::constant(2027, 1, 1)),
            ..Correction::default()
        }
    }

    fn list() -> Vec<Correction> {
        let mut total = entry("b", Some("48"), None, "The total should be 140.");
        total.scope = Scope::NewEdition;
        let mut candle = entry("c", Some("51"), Some("tallow canlde"), "candle");
        candle.done = Some(TODAY);
        let wick = entry("a", Some("12"), Some("the the\nwick"), "Delete one “the”.");
        let preface = entry("d", Some("ix"), None, "Write the name in full.");
        vec![total, candle, wick, preface]
    }

    fn panel() -> CorrectionsPanel {
        CorrectionsPanel {
            open: true,
            entries: list(),
            ..CorrectionsPanel::default()
        }
    }

    fn view(panel: &CorrectionsPanel) -> Element<'_, Message> {
        panel.view(&Localizer::english(), TODAY)
    }

    fn shows(panel: &CorrectionsPanel, words: &str) -> bool {
        simulator(view(panel)).find(words).is_ok()
    }

    fn height(panel: &CorrectionsPanel, words: &str) -> f32 {
        simulator(view(panel)).find(words).unwrap().bounds().y
    }

    fn click(panel: &CorrectionsPanel, label: &str) -> Vec<Message> {
        let mut ui = simulator(view(panel));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn click_id(panel: &CorrectionsPanel, name: &str) -> Vec<Message> {
        let mut ui = simulator(view(panel));
        ui.click(id(name.to_owned())).unwrap();
        ui.into_messages().collect()
    }

    fn typed(panel: &mut CorrectionsPanel, words: &str) {
        let paste = text_editor::Edit::Paste(std::sync::Arc::new(words.to_owned()));
        panel.update(Message::Text(text_editor::Action::Edit(paste)));
    }

    #[test]
    fn each_text_of_the_list_is_in_the_english_messages() {
        for id in TEXT_IDS {
            assert_ne!(
                Localizer::english().text(id),
                id,
                "{id} has no English text"
            );
        }
    }

    #[test]
    fn the_entries_are_in_two_groups_and_in_the_order_of_the_pages() {
        let panel = panel();
        let order = [
            "For a reprint",
            "Write the name in full.",
            "“the the wick”",
            "Delete one “the”.",
            "“tallow canlde”",
            "For a new edition",
            "The total should be 140.",
        ];

        let places: Vec<f32> = order.iter().map(|words| height(&panel, words)).collect();

        assert!(places.is_sorted(), "{places:?}");
        assert!(shows(&panel, "p. 12"));
        assert!(shows(&panel, "Ann Lee, Jan 1"));
    }

    #[test]
    fn a_group_without_entries_has_no_title() {
        let mut panel = panel();
        panel.entries.remove(0);

        assert!(shows(&panel, "For a reprint"));
        assert!(!shows(&panel, "For a new edition"));
    }

    #[test]
    fn pages_sort_as_numbers_and_roman_numbers_come_first() {
        let mut pages = vec![
            None,
            Some("100"),
            Some("A-3"),
            Some("9"),
            Some("xiv"),
            Some("ix"),
        ];

        pages.sort_by_key(|page| page_order(*page));

        assert_eq!(
            pages,
            [
                Some("ix"),
                Some("xiv"),
                Some("9"),
                Some("100"),
                Some("A-3"),
                None
            ]
        );
        assert_eq!(page_order(Some("12-14")).1, 12);
    }

    #[test]
    fn a_click_on_a_row_goes_to_the_words() {
        assert!(matches!(
            click(&panel(), "“the the wick”")[..],
            [Message::Go(ref id)] if id == "a"
        ));
    }

    #[test]
    fn the_check_box_marks_an_entry_as_corrected() {
        assert!(matches!(
            click_id(&panel(), &check_id("a"))[..],
            [Message::Done(ref id, true)] if id == "a"
        ));
        assert!(matches!(
            click_id(&panel(), &check_id("c"))[..],
            [Message::Done(ref id, false)] if id == "c"
        ));
    }

    #[test]
    fn the_corrected_entries_can_hide() {
        let mut panel = panel();
        assert!(matches!(
            click(&panel, "Hide the corrected ones")[..],
            [Message::HideDone(true)]
        ));

        panel.update(Message::HideDone(true));

        assert!(!shows(&panel, "“tallow canlde”"));
        assert!(shows(&panel, "“the the wick”"));
        panel.entries.retain(|entry| entry.done.is_none());
        assert!(!shows(&panel, "Hide the corrected ones"));
    }

    #[test]
    fn a_selected_entry_shows_its_actions_and_no_row_moves() {
        let mut panel = panel();
        let before = height(&panel, "“tallow canlde”");

        panel.select("a".to_owned());

        assert!((height(&panel, "“tallow canlde”") - before).abs() < 0.1);
        assert!(matches!(
            click_id(&panel, "corrections-edit")[..],
            [Message::Edit(ref id)] if id == "a"
        ));
    }

    #[test]
    fn a_double_click_on_delete_keeps_the_entry() {
        let mut panel = panel();
        panel.select("a".to_owned());
        let mut ui = simulator(view(&panel));
        let first = ui.find(id("corrections-delete")).unwrap().bounds().center();
        drop(ui);

        assert!(!panel.confirms_delete("a"));

        let mut ui = simulator(view(&panel));
        let cancel = ui.find("Cancel").unwrap().bounds();
        assert!(
            cancel.expand(gap::S).contains(first),
            "{cancel:?} {first:?}"
        );
        drop(ui);
        assert!(matches!(
            click(&panel, "Delete")[..],
            [Message::Delete(ref id)] if id == "a"
        ));
        assert!(panel.confirms_delete("a"));
    }

    #[test]
    fn the_menu_of_an_entry_moves_it_to_the_other_group() {
        let panel = panel();

        let messages = from_menu(
            simulator(view(&panel)),
            "“the the wick”",
            "Move to the new edition",
        );

        assert!(matches!(
            messages[..],
            [Message::Move(ref id, Scope::NewEdition)] if id == "a"
        ));
    }

    #[test]
    fn a_new_entry_needs_only_the_correction() {
        let mut panel = CorrectionsPanel::default();
        panel.start(&Correction::default());
        assert!(click(&panel, "Add").is_empty());

        typed(&mut panel, " New cover photo \n");
        panel.update(Message::Scope(Scope::NewEdition));

        assert!(matches!(click(&panel, "Add")[..], [Message::Save]));
        let (id, written) = panel.written().unwrap();
        assert_eq!(id, None);
        assert_eq!(written.text, "New cover photo");
        assert_eq!(written.scope, Scope::NewEdition);
        assert_eq!((written.page, written.words), (None, None));
    }

    #[test]
    fn the_form_of_an_entry_takes_its_place_in_the_list() {
        let mut panel = panel();
        panel.update(Message::Edit("a".to_owned()));
        assert!(!shows(&panel, "“the the wick”"));
        assert!(height(&panel, "Save") > height(&panel, "Write the name in full."));

        panel.update(Message::Page("13".to_owned()));
        let (id, written) = panel.written().unwrap();

        assert_eq!(id.as_deref(), Some("a"));
        assert_eq!(written.page.as_deref(), Some("13"));
        assert_eq!(written.text, "Delete one “the”.");
        panel.update(Message::Cancel);
        assert!(shows(&panel, "“the the wick”"));
    }

    #[test]
    fn an_empty_list_has_one_sentence() {
        let mut panel = CorrectionsPanel::default();
        let empty = Localizer::english().text("corrections-empty");
        assert!(shows(&panel, &empty));

        panel.start(&Correction::default());

        assert!(!shows(&panel, &empty));
    }

    #[test]
    fn a_wrong_file_shows_its_line_and_opens() {
        let mut panel = panel();
        let source = Source {
            root: PathBuf::from("book"),
            revision: None,
        };

        panel.read(source.clone(), "[[correction]]\ntext = \n");

        assert!(panel.is_from(&source));
        assert!(shows(
            &panel,
            "Line 2 of next-edition.toml is not correct, so the list cannot show."
        ));
        assert!(matches!(
            click(&panel, "Open the file")[..],
            [Message::OpenFile]
        ));
    }

    #[test]
    fn escape_closes_the_form() {
        let window = window::Id::unique();
        let press = crate::testing::key_press;

        assert!(matches!(
            panel_key(press(key::Named::Escape), event::Status::Ignored, window),
            Some(Message::Cancel)
        ));
        assert!(panel_key(press(key::Named::Enter), event::Status::Ignored, window).is_none());
    }
}
