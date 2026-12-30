use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use iced::alignment::Vertical;
use iced::futures::channel::oneshot;
use iced::widget::text_editor::{self, Content};
use iced::widget::{column, container, image, row, space};
use iced::{ContentFit, Element, Fill, Task, padding};
use presswork_i18n::numbers;
use presswork_project::Length;
use presswork_typst::{Cover, CoverField, PageImage, cover_picture};
use presswork_ui::control::WithKeys as _;
use presswork_ui::footer::with_footer;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog, dialog_button, scrollable};
use presswork_ui::widget::{pick_list, text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap};

use crate::admin_panel::Choice;
use crate::files::display_path;
use crate::i18n::{FluentArgs, Localizer};
use crate::right_click;

pub(crate) const TITLE_INPUT: &str = "cover-title-input";
const DIALOG_WIDTH: f32 = 940.0;
const FORM_WIDTH: f32 = 440.0;
const LABEL_WIDTH: f32 = 130.0;
const VALUE_WIDTH: f32 = 128.0;
const FORM_HEIGHT: f32 = 480.0;
const BLURB_HEIGHT: f32 = 110.0;
const PICTURE_HEIGHT: f32 = 340.0;
const PIXEL_PER_PT: f32 = 1.5;

const PAPERS: [(&str, &str, &str); 4] = [
    ("cover-paper-kdp-white", "0.004504in", "0mm"),
    ("cover-paper-kdp-cream", "0.005in", "0mm"),
    ("cover-paper-kdp-color", "0.004694in", "0mm"),
    ("cover-paper-lulu", "0.0045045in", "0.06in"),
];
const WHITE: &str = "cmyk(0%, 0%, 0%, 0%)";
const BLACK: &str = "cmyk(0%, 0%, 0%, 100%)";
const COLORS: [(&str, &str, &str); 6] = [
    ("cover-colors-blue", "cmyk(85%, 60%, 35%, 30%)", WHITE),
    ("cover-colors-green", "cmyk(75%, 40%, 70%, 40%)", WHITE),
    ("cover-colors-red", "cmyk(25%, 90%, 80%, 20%)", WHITE),
    ("cover-colors-yellow", "cmyk(5%, 25%, 85%, 0%)", BLACK),
    ("cover-colors-black", "cmyk(50%, 40%, 40%, 100%)", WHITE),
    ("cover-colors-white", WHITE, BLACK),
];

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 45] = [
    "cover-paper-lulu",
    "cover-extra",
    "cover-extra-hint",
    "cover-dialog-title",
    "cover-dialog-hint",
    "cover-title",
    "cover-subtitle",
    "cover-author",
    "cover-blurb",
    "cover-blurb-hint",
    "cover-isbn",
    "cover-isbn-hint",
    "cover-price",
    "cover-price-hint",
    "cover-width",
    "cover-height",
    "cover-bleed",
    "cover-paper",
    "cover-paper-own",
    "cover-paper-kdp-white",
    "cover-paper-kdp-cream",
    "cover-paper-kdp-color",
    "cover-sheet",
    "cover-sheet-hint",
    "cover-colors",
    "cover-colors-own",
    "cover-colors-blue",
    "cover-colors-green",
    "cover-colors-red",
    "cover-colors-yellow",
    "cover-colors-black",
    "cover-colors-white",
    "cover-problem-title",
    "cover-problem-blurb",
    "cover-problem-isbn",
    "cover-problem-price",
    "cover-problem-length",
    "cover-problem-file",
    "cover-spine",
    "cover-pages",
    "cover-cancel",
    "cover-save",
    "cover-profile-name",
    "cover-needs-project",
    "cover-file-taken",
];

static RUNS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Set(CoverField, String),
    Blurb(text_editor::Action),
    Paper(usize),
    Colors(usize),
    Drawn(u64, Option<image::Handle>),
    Save,
    Cancel,
}

#[derive(Debug)]
pub(crate) struct CoverDialog {
    root: PathBuf,
    file: PathBuf,
    original: Option<String>,
    cover: Cover,
    blurb: Content,
    tried: bool,
    picture: Option<image::Handle>,
    failed: bool,
    run: Option<u64>,
    stale: bool,
}

impl CoverDialog {
    pub(crate) fn open(
        root: PathBuf,
        file: PathBuf,
        original: Option<&str>,
        book: Cover,
    ) -> Option<Self> {
        let cover = match original {
            Some(text) => Cover {
                pages: book.pages,
                ..Cover::read(text)?
            },
            None => book,
        };
        Some(Self {
            root,
            file,
            original: original.map(str::to_owned),
            blurb: Content::with_text(&cover.blurb),
            cover,
            tried: false,
            picture: None,
            failed: false,
            run: None,
            stale: false,
        })
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn file(&self) -> &Path {
        &self.file
    }

    pub(crate) fn bleed(&self) -> Option<Length> {
        Length::parse(self.cover.bleed.trim()).ok()
    }

    fn text(&self) -> String {
        match &self.original {
            Some(text) => self.cover.write(text),
            None => self.cover.source(),
        }
    }

    pub(crate) fn finished(&mut self) -> Option<String> {
        self.tried = true;
        self.cover.problems().is_empty().then(|| self.text())
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Set(field, text) => *self.place(field) = text,
            Message::Blurb(action) => {
                let is_edit = action.is_edit();
                self.blurb.perform(action);
                if !is_edit {
                    return Task::none();
                }
                let text = self.blurb.text();
                text.trim().clone_into(&mut self.cover.blurb);
            }
            Message::Paper(index) => {
                if let Some((_, sheet, extra)) = PAPERS.get(index) {
                    (*sheet).clone_into(&mut self.cover.sheet);
                    (*extra).clone_into(&mut self.cover.extra);
                }
            }
            Message::Colors(index) => {
                if let Some((_, background, ink)) = COLORS.get(index) {
                    (*background).clone_into(&mut self.cover.background);
                    (*ink).clone_into(&mut self.cover.ink);
                }
            }
            Message::Drawn(run, picture) => {
                if self.run != Some(run) {
                    return Task::none();
                }
                self.run = None;
                self.failed = picture.is_none();
                self.picture = picture.or_else(|| self.picture.take());
                if !std::mem::take(&mut self.stale) {
                    return Task::none();
                }
            }
            Message::Save | Message::Cancel => return Task::none(),
        }
        self.draw()
    }

    fn place(&mut self, field: CoverField) -> &mut String {
        let cover = &mut self.cover;
        match field {
            CoverField::Title => &mut cover.title,
            CoverField::Subtitle => &mut cover.subtitle,
            CoverField::Author => &mut cover.author,
            CoverField::Blurb => &mut cover.blurb,
            CoverField::Isbn => &mut cover.isbn,
            CoverField::Price => &mut cover.price,
            CoverField::Width => &mut cover.width,
            CoverField::Height => &mut cover.height,
            CoverField::Bleed => &mut cover.bleed,
            CoverField::Sheet => &mut cover.sheet,
            CoverField::Extra => &mut cover.extra,
        }
    }

    fn can_draw(&self) -> bool {
        self.cover
            .problems()
            .iter()
            .all(|field| *field == CoverField::Title)
    }

    pub(crate) fn draw(&mut self) -> Task<Message> {
        if !self.can_draw() {
            return Task::none();
        }
        if self.run.is_some() {
            self.stale = true;
            return Task::none();
        }
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let (root, file) = (self.root.clone(), self.file.clone());
        let (text, pages) = (self.text(), self.cover.pages);
        let (sender, receiver) = oneshot::channel();
        let spawned = presswork_typst::thread("cover").spawn(move || {
            let _ = sender.send(cover_picture(&root, &file, &text, pages, PIXEL_PER_PT));
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "The cover thread did not start");
            return Task::none();
        }
        self.run = Some(run);
        Task::perform(
            async move { receiver.await.ok().flatten().map(handle) },
            move |picture| Message::Drawn(run, picture),
        )
    }

    #[cfg(test)]
    pub(crate) fn draw_now(&mut self, pages: usize) {
        self.cover.pages = pages;
        let text = self.text();
        self.picture = cover_picture(
            &self.root,
            &self.file,
            &text,
            self.cover.pages,
            PIXEL_PER_PT,
        )
        .map(handle);
        self.failed = self.picture.is_none();
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let mut args = FluentArgs::new();
        args.set("file", display_path(&self.file));
        let buttons = row![
            space::horizontal(),
            dialog_button(localizer.text("cover-cancel"), style::secondary)
                .on_press(Message::Cancel)
                .with_keys(),
            dialog_button(localizer.text("cover-save"), style::primary)
                .on_press(Message::Save)
                .with_keys(),
        ]
        .spacing(gap::S);
        let body = column![
            text(localizer.text("cover-dialog-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            muted(localizer.format("cover-dialog-hint", &args)),
            row![
                container(scrollable(self.form(localizer)))
                    .width(FORM_WIDTH)
                    .max_height(FORM_HEIGHT),
                self.preview(localizer),
            ]
            .spacing(gap::L),
        ]
        .spacing(gap::M);
        let card = container(with_footer(body, buttons))
            .padding(gap::L)
            .width(DIALOG_WIDTH)
            .style(style::popup);
        dialog(card)
    }

    fn form(&self, localizer: &Localizer) -> Element<'_, Message> {
        let problems = self.cover.problems();
        let line = |field, hint| self.line(field, hint, &problems, localizer);
        let blurb = labelled(
            localizer.text("cover-blurb"),
            column![right_click::text_area(
                iced::widget::text_editor(&self.blurb)
                    .on_action(Message::Blurb)
                    .height(BLURB_HEIGHT)
                    .padding(gap::S)
                    .style(style::area_or_error(!problems.contains(&CoverField::Blurb))),
                &self.blurb
            ),]
            .push(if problems.contains(&CoverField::Blurb) {
                danger(localizer.text("cover-problem-blurb"))
            } else {
                muted(localizer.text("cover-blurb-hint"))
            })
            .spacing(gap::XXS)
            .into(),
        );
        column![
            line(CoverField::Title, None),
            line(CoverField::Subtitle, None),
            line(CoverField::Author, None),
            blurb,
            line(CoverField::Isbn, Some("cover-isbn-hint")),
            line(CoverField::Price, Some("cover-price-hint")),
            labelled(localizer.text("cover-colors"), self.colors(localizer)),
            line(CoverField::Width, None),
            line(CoverField::Height, None),
            line(CoverField::Bleed, None),
            labelled(localizer.text("cover-paper"), self.papers(localizer)),
            line(CoverField::Sheet, Some("cover-sheet-hint")),
            line(CoverField::Extra, Some("cover-extra-hint")),
        ]
        .spacing(gap::S)
        .into()
    }

    fn line<'a>(
        &self,
        field: CoverField,
        hint: Option<&str>,
        problems: &[CoverField],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let is_wrong = problems.contains(&field) && (self.tried || field != CoverField::Title);
        let (label, placeholder, value, problem) = self.field(field);
        let input = text_input(placeholder, value)
            .on_input(move |text| Message::Set(field, text))
            .on_submit(Message::Save)
            .padding([gap::XS, gap::S])
            .style(style::field_or_error(!is_wrong));
        let input = if field == CoverField::Title {
            input.id(TITLE_INPUT)
        } else {
            input
        };
        let trouble = is_wrong.then(|| danger(localizer.text(problem)));
        // The problem takes the place of the hint, or it is at the side of a
        // short field. So the fields below stay where they are.
        let is_short = matches!(
            field,
            CoverField::Width | CoverField::Height | CoverField::Bleed
        );
        let control: Element<'a, Message> = if is_short {
            row![input.width(VALUE_WIDTH)]
                .push(trouble)
                .spacing(gap::S)
                .align_y(Vertical::Center)
                .into()
        } else {
            column![input]
                .push(trouble.or_else(|| hint.map(|id| muted(localizer.text(id)))))
                .spacing(gap::XXS)
                .into()
        };
        labelled(localizer.text(label), control)
    }

    fn field(&self, field: CoverField) -> (&'static str, &'static str, &str, &'static str) {
        let cover = &self.cover;
        let length = "cover-problem-length";
        match field {
            CoverField::Title => ("cover-title", "", &cover.title, "cover-problem-title"),
            CoverField::Subtitle => ("cover-subtitle", "", &cover.subtitle, length),
            CoverField::Author => ("cover-author", "", &cover.author, length),
            CoverField::Blurb => ("cover-blurb", "", &cover.blurb, "cover-problem-blurb"),
            CoverField::Isbn => (
                "cover-isbn",
                "978-0-306-40615-7",
                &cover.isbn,
                "cover-problem-isbn",
            ),
            CoverField::Price => ("cover-price", "", &cover.price, "cover-problem-price"),
            CoverField::Width => ("cover-width", "148mm", &cover.width, length),
            CoverField::Height => ("cover-height", "210mm", &cover.height, length),
            CoverField::Bleed => ("cover-bleed", "3mm", &cover.bleed, length),
            CoverField::Sheet => ("cover-sheet", "0.11mm", &cover.sheet, length),
            CoverField::Extra => ("cover-extra", "0mm", &cover.extra, length),
        }
    }

    fn papers<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let choices: Vec<Choice<usize>> = PAPERS
            .iter()
            .enumerate()
            .map(|(value, (id, ..))| Choice {
                value,
                name: localizer.text(id),
            })
            .collect();
        let now = (self.cover.sheet.trim(), self.cover.extra.trim());
        let selected = choices
            .iter()
            .find(|choice| (PAPERS[choice.value].1, PAPERS[choice.value].2) == now)
            .cloned();
        pick_list(choices, selected, |choice| Message::Paper(choice.value))
            .placeholder(localizer.text("cover-paper-own"))
            .padding([gap::XS, gap::S])
            .width(Fill)
            .style(style::choice)
            .menu_style(style::choices)
            .with_keys()
    }

    fn colors<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let choices: Vec<Choice<usize>> = COLORS
            .iter()
            .enumerate()
            .map(|(value, (id, ..))| Choice {
                value,
                name: localizer.text(id),
            })
            .collect();
        let now = (self.cover.background.as_str(), self.cover.ink.as_str());
        let selected = choices
            .iter()
            .find(|choice| (COLORS[choice.value].1, COLORS[choice.value].2) == now)
            .cloned();
        pick_list(choices, selected, |choice| Message::Colors(choice.value))
            .placeholder(localizer.text("cover-colors-own"))
            .padding([gap::XS, gap::S])
            .width(Fill)
            .style(style::choice)
            .menu_style(style::choices)
            .with_keys()
    }

    fn preview(&self, localizer: &Localizer) -> Element<'_, Message> {
        let picture: Element<'_, Message> = match &self.picture {
            Some(picture) => image(picture.clone())
                .content_fit(ContentFit::Contain)
                .width(Fill)
                .into(),
            None => space().height(PICTURE_HEIGHT).into(),
        };
        let mut facts =
            column![container(picture).max_height(PICTURE_HEIGHT).center_x(Fill)].spacing(gap::S);
        if self.failed {
            facts = facts.push(danger(localizer.text("cover-problem-file")));
        }
        if let Some(width) = self.cover.spine_millimeters() {
            let mut args = FluentArgs::new();
            args.set("width", numbers::decimal(localizer, &format!("{width:.1}")));
            facts = facts.push(text(localizer.format("cover-spine", &args)));
        }
        let mut args = FluentArgs::new();
        args.set("pages", self.cover.pages);
        facts
            .push(muted(localizer.format("cover-pages", &args)))
            .width(Fill)
            .into()
    }
}

fn handle(picture: PageImage) -> image::Handle {
    image::Handle::from_rgba(picture.width, picture.height, picture.rgba)
}

fn labelled(label: String, control: Element<'_, Message>) -> Element<'_, Message> {
    row![
        container(text(label))
            .padding(padding::top(gap::XS))
            .width(LABEL_WIDTH),
        container(control).width(Fill)
    ]
    .align_y(Vertical::Top)
    .into()
}

fn muted<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

fn danger<'a>(words: String) -> Element<'a, Message> {
    let words = text(words)
        .size(font_size::SMALL)
        .style(style::tone(Tone::Danger));
    presswork_ui::focus::problem(words)
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::chrome::fits_smallest_window;

    fn book() -> Cover {
        Cover {
            title: "Paper and Ink".to_owned(),
            author: "Ann Field".to_owned(),
            pages: 248,
            ..Cover::default()
        }
    }

    fn dialog(original: Option<&str>) -> Option<CoverDialog> {
        CoverDialog::open(
            PathBuf::from("."),
            PathBuf::from("cover.typ"),
            original,
            book(),
        )
    }

    fn set(dialog: &mut CoverDialog, field: CoverField, text: &str) {
        let _ = dialog.update(Message::Set(field, text.to_owned()));
    }

    fn shows(dialog: &CoverDialog, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(dialog.view(&localizer)).find(words).is_ok()
    }

    #[test]
    fn every_text_of_the_dialog_exists() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_new_cover_starts_with_the_values_of_the_book() {
        let mut dialog = dialog(None).unwrap();

        assert!(shows(&dialog, "The spine is 13.6 mm wide."));
        let text = dialog.finished().unwrap();
        let cover = Cover::read(&text).unwrap();
        assert_eq!((cover.title.as_str(), cover.pages), ("Paper and Ink", 248));
    }

    #[test]
    fn a_saved_cover_opens_with_its_values_and_the_new_page_count() {
        let saved = Cover {
            subtitle: "A Handbook".to_owned(),
            pages: 100,
            ..book()
        };
        let mut dialog = dialog(Some(&saved.source())).unwrap();
        set(&mut dialog, CoverField::Author, "Bob");

        let cover = Cover::read(&dialog.finished().unwrap()).unwrap();

        assert_eq!(cover.subtitle, "A Handbook");
        assert_eq!((cover.author.as_str(), cover.pages), ("Bob", 248));
    }

    #[test]
    fn a_different_file_does_not_open() {
        assert!(dialog(Some("= A chapter")).is_none());
    }

    #[test]
    fn a_wrong_value_shows_its_problem_and_stops_the_save() {
        let mut dialog = dialog(None).unwrap();
        for (field, text, problem) in [
            (
                CoverField::Isbn,
                "123",
                "This ISBN is not correct. Compare its 13 digits.",
            ),
            (
                CoverField::Price,
                "19.99",
                "The price code has five digits.",
            ),
            (CoverField::Width, "wide", "Write it as 3mm or 0.125in."),
        ] {
            let before = dialog.place(field).clone();
            set(&mut dialog, field, text);

            assert!(shows(&dialog, problem), "{field:?}");
            assert_eq!(dialog.finished(), None);
            set(&mut dialog, field, &before);
        }
        assert!(dialog.finished().is_some());
    }

    #[test]
    fn a_title_is_necessary_only_when_the_user_saves() {
        let mut dialog = dialog(None).unwrap();
        set(&mut dialog, CoverField::Title, "");
        assert!(!shows(&dialog, "The cover needs a title."));

        assert_eq!(dialog.finished(), None);

        assert!(shows(&dialog, "The cover needs a title."));
    }

    #[test]
    fn the_text_on_the_back_can_have_markup() {
        let mut dialog = dialog(None).unwrap();
        let write = |text: &str| {
            Message::Blurb(text_editor::Action::Edit(text_editor::Edit::Paste(
                std::sync::Arc::new(text.to_owned()),
            )))
        };
        let _ = dialog.update(write("Good *paper*"));
        assert_eq!(
            Cover::read(&dialog.finished().unwrap()).unwrap().blurb,
            "Good *paper*"
        );

        let _ = dialog.update(write(" ]"));

        assert!(shows(
            &dialog,
            "A bracket or a mark in this text has no partner."
        ));
        assert_eq!(dialog.finished(), None);
    }

    #[test]
    fn a_paper_and_colors_come_from_lists() {
        let mut dialog = dialog(None).unwrap();

        let _ = dialog.update(Message::Paper(1));
        let _ = dialog.update(Message::Paper(99));
        let _ = dialog.update(Message::Colors(3));
        let _ = dialog.update(Message::Colors(99));

        assert!(shows(&dialog, "The spine is 15.7 mm wide."));
        let cover = Cover::read(&dialog.finished().unwrap()).unwrap();
        assert_eq!(
            (cover.background.as_str(), cover.ink.as_str()),
            (COLORS[3].1, COLORS[3].2)
        );
        let _ = dialog.update(Message::Paper(3));
        assert!(shows(&dialog, "The spine is 15.7 mm wide."));
        assert_eq!(dialog.cover.extra, "0.06in");
    }

    #[test]
    fn the_picture_follows_the_last_change() {
        let mut dialog = dialog(None).unwrap();
        let _ = dialog.draw();
        let first = dialog.run.unwrap();
        set(&mut dialog, CoverField::Title, "Ink");
        assert!(dialog.stale);

        let picture = image::Handle::from_rgba(1, 1, vec![0; 4]);
        let _ = dialog.update(Message::Drawn(first, Some(picture)));

        assert!(dialog.picture.is_some() && !dialog.stale);
        let second = dialog.run.unwrap();
        assert_ne!(first, second);
        let _ = dialog.update(Message::Drawn(first, None));
        assert!(!dialog.failed);
        let _ = dialog.update(Message::Drawn(second, None));
        assert!(dialog.failed && dialog.picture.is_some());
        assert!(shows(
            &dialog,
            "The cover file has an error. Close this dialog and correct the file in the editor."
        ));
    }

    #[test]
    fn the_cover_draws_with_its_text() {
        let mut dialog = dialog(None).unwrap();

        dialog.draw_now(120);

        assert!(dialog.picture.is_some() && !dialog.failed);
    }

    #[test]
    fn the_smallest_window_shows_the_buttons() {
        let localizer = Localizer::english();
        let dialog = dialog(None).unwrap();

        for words in ["Cancel", "Save"] {
            assert!(
                fits_smallest_window(dialog.view(&localizer), words),
                "{words}"
            );
        }
    }

    #[test]
    fn only_the_lengths_have_short_fields() {
        let localizer = Localizer::english();
        let mut dialog = dialog(None).unwrap();
        set(&mut dialog, CoverField::Subtitle, "A Small Handbook");
        set(&mut dialog, CoverField::Width, "150mm");
        let mut ui = simulator(dialog.view(&localizer));
        let mut width = |value: &str| ui.find(value).unwrap().bounds().width;

        let title = width("Paper and Ink");

        assert!(title > VALUE_WIDTH);
        for value in ["A Small Handbook", "Ann Field"] {
            assert!((width(value) - title).abs() < 0.1, "{value}");
        }
        assert!((width("150mm") - VALUE_WIDTH).abs() < 0.1);
    }

    #[test]
    fn a_wrong_value_does_not_move_the_fields_below() {
        let localizer = Localizer::english();
        let place = |dialog: &CoverDialog| {
            let mut ui = simulator(dialog.view(&localizer));
            ui.find("Paper").unwrap().bounds()
        };
        let mut dialog = dialog(None).unwrap();
        let before = place(&dialog);

        for (field, text) in [
            (CoverField::Isbn, "123"),
            (CoverField::Price, "19.99"),
            (CoverField::Width, "wide"),
        ] {
            set(&mut dialog, field, text);
            assert_eq!(place(&dialog), before, "{field:?}");
        }
    }
}
