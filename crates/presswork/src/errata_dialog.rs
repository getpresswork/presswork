//! The errata sheet: the mistakes of the printed book, for a loose sheet or a website.

use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, row};
use iced::{Element, Fill, FillPortion, Task, padding, window};
use presswork_project::Correction;
use presswork_typst::{ErrataSheet, Erratum, PageSize, plain_words};
use presswork_ui::confirm::confirms;
use presswork_ui::control::WithKeys as _;
use presswork_ui::dialog::{Dialog, Width};
use presswork_ui::line::line;
use presswork_ui::status::trouble;
use presswork_ui::widget::{dialog_button, note, text};
use presswork_ui::{space as gap, style};
use rfd::AsyncFileDialog;

use crate::background::background;
use crate::corrections_panel::{page_order, quoted};
use crate::i18n::{FluentArgs, Localizer};
use crate::system_dialog;
use crate::task_row::{CHECK_PLACE, with_check_at_top};

const FILE_NAME: &str = "errata.pdf";
const HEIGHT: f32 = 360.0;
const PAGE_WIDTH: f32 = 40.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 6] = [
    "errata-open",
    "errata-title",
    "errata-words",
    "errata-copy",
    "errata-save",
    "errata-close",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Include(usize),
    Copy,
    Save,
    Target(Option<PathBuf>),
    Saved(PathBuf, Result<(), String>),
    Close,
}

#[derive(Debug)]
struct Entry {
    erratum: Erratum,
    is_included: bool,
}

#[derive(Debug)]
pub(crate) struct ErrataDialog {
    book: String,
    size: Option<PageSize>,
    entries: Vec<Entry>,
    is_busy: bool,
    failure: Option<String>,
}

impl ErrataDialog {
    pub(crate) fn new(book: String, size: Option<PageSize>, list: &[Correction]) -> Self {
        let mut list: Vec<&Correction> = list.iter().collect();
        list.sort_by_cached_key(|entry| page_order(entry.page.as_deref()));
        let entries = list.into_iter().map(|entry| Entry {
            erratum: Erratum {
                page: entry.page.clone().unwrap_or_default(),
                words: entry.words.as_deref().map_or_default(plain_words),
                correction: entry.text.clone(),
            },
            // A reader does not need a task such as a new cover.
            is_included: entry.page.is_some() || entry.words.is_some(),
        });
        Self {
            book,
            size,
            entries: entries.collect(),
            is_busy: false,
            failure: None,
        }
    }

    pub(crate) fn include(&mut self, index: usize) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.is_included = !entry.is_included;
        }
    }

    pub(crate) fn start(&mut self) {
        self.is_busy = true;
        self.failure = None;
    }

    pub(crate) fn stop(&mut self, failure: Option<String>) {
        self.is_busy = false;
        self.failure = failure;
    }

    fn included(&self) -> impl Iterator<Item = &Erratum> {
        self.entries
            .iter()
            .filter(|entry| entry.is_included)
            .map(|entry| &entry.erratum)
    }

    pub(crate) fn sheet(&self, localizer: &Localizer) -> ErrataSheet {
        ErrataSheet {
            title: localizer.text("errata-title"),
            book: self.book.clone(),
            columns: [
                "corrections-page-label",
                "errata-words",
                "corrections-text-label",
            ]
            .map(|id| localizer.text(id)),
            rows: self.included().cloned().collect(),
            language: localizer.text("errata-language"),
            size: self.size,
        }
    }

    /// The list for an email or a website.
    pub(crate) fn words(&self, localizer: &Localizer) -> String {
        let mut args = FluentArgs::new();
        args.set("book", self.book.clone());
        let mut lines = vec![localizer.format("errata-of-book", &args), String::new()];
        lines.extend(self.included().map(|erratum| sentence(erratum, localizer)));
        lines.join("\n") + "\n"
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let rows = self
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| entry_row(index, entry));
        let ready = !self.is_busy && self.included().next().is_some();
        let copy = dialog_button(localizer.text("errata-copy"), style::secondary)
            .on_press_maybe(ready.then_some(Message::Copy));
        Dialog::new(localizer.text("errata-title"), Width::Form)
            .rows(column(rows), HEIGHT)
            .problem(self.failure.as_deref().map(trouble))
            .leave(localizer.text("errata-close"), Message::Close)
            .push_button(confirms(copy))
            .main(
                localizer.text("errata-save"),
                ready.then_some(Message::Save),
            )
            .view()
    }
}

fn entry_row(index: usize, entry: &Entry) -> Element<'_, Message> {
    let Erratum {
        page,
        words,
        correction,
    } = &entry.erratum;
    let words = (!words.is_empty()).then(|| line(quoted(words)).width(Fill));
    let content = row![
        container(note(page.as_str())).width(PAGE_WIDTH),
        container(column![].push(words)).width(FillPortion(1)),
        container(text(correction.as_str())).width(FillPortion(1)),
    ]
    .spacing(gap::S);
    let row = button(content)
        .padding(padding::vertical(gap::XS).left(CHECK_PLACE).right(gap::S))
        .width(Fill)
        .style(style::list_item(false))
        .on_press(Message::Include(index))
        .with_keys();
    with_check_at_top(
        row,
        format!("erratum-{index}"),
        entry.is_included,
        Message::Include(index),
    )
}

fn sentence(erratum: &Erratum, localizer: &Localizer) -> String {
    let place = match (erratum.page.is_empty(), erratum.words.is_empty()) {
        (true, true) => return erratum.correction.clone(),
        (false, true) => "page",
        (true, false) => "words",
        (false, false) => "both",
    };
    let mut args = FluentArgs::new();
    args.set("place", place);
    args.set("page", erratum.page.clone());
    args.set("words", erratum.words.clone());
    args.set("text", erratum.correction.clone());
    localizer.format("errata-line", &args)
}

pub(crate) fn pick_target(window: window::Id, title: String, folder: &Path) -> Task<Message> {
    let dialog = AsyncFileDialog::new()
        .set_title(title)
        .set_directory(folder)
        .set_file_name(FILE_NAME)
        .add_filter("PDF", &["pdf"]);
    system_dialog::above(window, dialog, |dialog| async move {
        let file = dialog.save_file().await?;
        Some(file.path().to_path_buf())
    })
    .map(Message::Target)
}

/// Typesets the sheet and writes its PDF file.
pub(crate) fn save(sheet: ErrataSheet, path: PathBuf) -> Task<Message> {
    let target = path.clone();
    let work = move || {
        let pdf = sheet.pdf().map_err(|error| error.to_string())?;
        presswork_project::write_whole(&target, pdf).map_err(|error| error.to_string())
    };
    Task::future(async move {
        let result = background("errata", work).await;
        Message::Saved(path, result.unwrap_or_else(|| Err(String::new())))
    })
}

#[cfg(test)]
mod tests {
    use iced_test::selector::id;
    use iced_test::simulator;

    use super::*;
    use crate::testing::run_task;

    fn entry(page: Option<&str>, words: Option<&str>, text: &str) -> Correction {
        Correction {
            page: page.map(str::to_owned),
            words: words.map(str::to_owned),
            text: text.to_owned(),
            ..Correction::default()
        }
    }

    fn dialog() -> ErrataDialog {
        let list = [
            entry(None, None, "New cover photo"),
            entry(Some("48"), None, "The total should be 140."),
            entry(Some("12"), Some("the the *wick*"), "the wick"),
        ];
        ErrataDialog::new("Candle Making".to_owned(), None, &list)
    }

    fn click(dialog: &ErrataDialog, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(&localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_errata_sheet_is_in_the_english_messages() {
        for id in TEXT_IDS {
            assert_ne!(
                Localizer::english().text(id),
                id,
                "{id} has no English text"
            );
        }
    }

    #[test]
    fn the_sheet_has_the_mistakes_in_the_order_of_the_pages() {
        let sheet = dialog().sheet(&Localizer::english());

        let pages: Vec<&str> = sheet.rows.iter().map(|row| row.page.as_str()).collect();
        assert_eq!(pages, ["12", "48"]);
        assert_eq!(sheet.rows[0].words, "the the wick");
        assert_eq!(sheet.columns, ["Page", "In the book", "Correction"]);
        assert_eq!(sheet.language, "en");
    }

    #[test]
    fn the_copied_text_has_one_line_for_each_mistake() {
        let mut dialog = dialog();
        dialog.include(2);

        assert_eq!(
            dialog.words(&Localizer::english()),
            "Errata: Candle Making\n\n\
             Page 12, “the the wick”: the wick\n\
             Page 48: The total should be 140.\n\
             New cover photo\n"
        );
    }

    #[test]
    fn a_click_on_a_row_leaves_it_out() {
        let mut dialog = dialog();
        assert!(matches!(
            click(&dialog, "The total should be 140.")[..],
            [Message::Include(1)]
        ));

        dialog.include(0);
        dialog.include(1);

        assert!(click(&dialog, "Save PDF…").is_empty());
        assert!(click(&dialog, "Copy").is_empty());
        assert!(matches!(click(&dialog, "Close")[..], [Message::Close]));
    }

    #[test]
    fn the_check_box_shows_if_an_entry_is_on_the_sheet() {
        let dialog = dialog();
        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(&localizer));

        ui.click(id("erratum-2")).unwrap();

        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>()[..],
            [Message::Include(2)]
        ));
    }

    #[test]
    fn the_pdf_file_is_on_the_disk_or_the_reason_shows() {
        let folder = tempfile::tempdir().unwrap();
        let sheet = dialog().sheet(&Localizer::english());
        let path = folder.path().join("errata.pdf");

        let saved = run_task(save(sheet.clone(), path.clone()));
        assert!(matches!(saved[..], [Message::Saved(_, Ok(()))]));
        assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF-"));

        let wrong = run_task(save(sheet, folder.path().join("no").join("errata.pdf")));
        assert!(matches!(wrong[..], [Message::Saved(_, Err(_))]));
    }
}
