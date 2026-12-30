use iced::alignment::Vertical;
use iced::widget::text_editor::{self, Content};
use iced::widget::{column, container, row, space};
use iced::{Element, Fill, padding};
use presswork_i18n::dates;
use presswork_project::{Publication, PublicationProblem};
use presswork_ui::control::WithKeys as _;
use presswork_ui::footer::with_footer;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog, dialog_button, scrollable};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap};

use crate::i18n::{FluentArgs, Localizer, Region};
use crate::right_click;

pub(crate) const PUBLISHER_INPUT: &str = "book-details-publisher";
const DIALOG_WIDTH: f32 = 560.0;
const LABEL_WIDTH: f32 = 170.0;
const FORM_HEIGHT: f32 = 480.0;
const DESCRIPTION_HEIGHT: f32 = 110.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 20] = [
    "book-details-open",
    "book-details-title",
    "book-details-hint",
    "book-details-publisher",
    "book-details-isbn",
    "book-details-isbn-hint",
    "book-details-ebook-isbn",
    "book-details-ebook-isbn-hint",
    "book-details-published",
    "book-details-published-hint",
    "book-details-subjects",
    "book-details-subjects-hint",
    "book-details-description",
    "book-details-description-hint",
    "book-details-rights",
    "book-details-problem-isbn",
    "book-details-problem-same",
    "book-details-problem-date",
    "book-details-cancel",
    "book-details-save",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Publisher,
    Isbn,
    EbookIsbn,
    Published,
    Subjects,
    Rights,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Set(Field, String),
    Description(text_editor::Action),
    Save,
    Cancel,
}

#[derive(Debug)]
pub(crate) struct BookDetails {
    region: Region,
    publisher: String,
    isbn: String,
    ebook_isbn: String,
    /// In the form of the country, not in the form of the file.
    published: String,
    subjects: String,
    rights: String,
    description: Content,
    /// The values that the dialog does not show.
    other: Publication,
    failure: Option<String>,
}

impl BookDetails {
    pub(crate) fn open(publication: &Publication, region: Region) -> Self {
        Self {
            region,
            publisher: publication.publisher.clone(),
            isbn: publication.isbn.clone(),
            ebook_isbn: publication.ebook_isbn.clone(),
            published: dates::part_in_field(region, &publication.published),
            subjects: publication.subjects.join(", "),
            rights: publication.rights.clone(),
            description: Content::with_text(&publication.description),
            other: publication.clone(),
            failure: None,
        }
    }

    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Set(field, text) => *self.place(field) = text,
            Message::Description(action) => self.description.perform(action),
            Message::Save | Message::Cancel => {}
        }
    }

    fn place(&mut self, field: Field) -> &mut String {
        match field {
            Field::Publisher => &mut self.publisher,
            Field::Isbn => &mut self.isbn,
            Field::EbookIsbn => &mut self.ebook_isbn,
            Field::Published => &mut self.published,
            Field::Subjects => &mut self.subjects,
            Field::Rights => &mut self.rights,
        }
    }

    fn publication(&self) -> Publication {
        let trimmed = |text: &str| text.trim().to_owned();
        Publication {
            publisher: trimmed(&self.publisher),
            isbn: trimmed(&self.isbn),
            ebook_isbn: trimmed(&self.ebook_isbn),
            published: dates::read_part(self.region, &self.published),
            subjects: self
                .subjects
                .split([',', ';'])
                .map(trimmed)
                .filter(|subject| !subject.is_empty())
                .collect(),
            description: trimmed(&self.description.text()),
            rights: trimmed(&self.rights),
            ..self.other.clone()
        }
    }

    pub(crate) fn finished(&self) -> Option<Publication> {
        let publication = self.publication();
        publication.problems().is_empty().then_some(publication)
    }

    pub(crate) fn refuse(&mut self, words: String) {
        self.failure = Some(words);
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let problems = self.publication().problems();
        let problem = |field: Field| {
            let found = problems
                .iter()
                .find(|problem| field_of(**problem) == field)
                .copied();
            found.map(|problem| {
                problem_words(problem, localizer, |date| {
                    dates::part_in_field(self.region, date)
                })
            })
        };
        let line = |field, value| line(field, value, problem(field), localizer);
        let description = labelled(
            localizer.text("book-details-description"),
            column![
                right_click::text_area(
                    iced::widget::text_editor(&self.description)
                        .on_action(Message::Description)
                        .height(DESCRIPTION_HEIGHT)
                        .padding(gap::S)
                        .style(style::area_or_error(true)),
                    &self.description
                ),
                muted(localizer.text("book-details-description-hint")),
            ]
            .spacing(gap::XXS)
            .into(),
        );
        let form = column![
            line(Field::Publisher, &self.publisher),
            line(Field::Isbn, &self.isbn),
            line(Field::EbookIsbn, &self.ebook_isbn),
            line(Field::Published, &self.published),
            line(Field::Subjects, &self.subjects),
            description,
            line(Field::Rights, &self.rights),
        ]
        .spacing(gap::S);
        let buttons = row![
            space::horizontal(),
            dialog_button(localizer.text("book-details-cancel"), style::secondary)
                .on_press(Message::Cancel)
                .with_keys(),
            dialog_button(localizer.text("book-details-save"), style::primary)
                .on_press(Message::Save)
                .with_keys(),
        ]
        .spacing(gap::S);
        let body = column![
            text(localizer.text("book-details-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            muted(localizer.text("book-details-hint")),
            container(scrollable(form)).max_height(FORM_HEIGHT),
        ]
        .spacing(gap::M);
        let footer = column![]
            .push(self.failure.clone().map(danger))
            .push(buttons)
            .spacing(gap::M);
        let card = container(with_footer(body, footer))
            .padding(gap::L)
            .width(DIALOG_WIDTH)
            .style(style::popup);
        dialog(card)
    }
}

fn line<'a>(
    field: Field,
    value: &str,
    problem: Option<String>,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let date = dates::part_in_field(localizer.region(), "2027-12-24");
    let (label, placeholder, hint) = match field {
        Field::Publisher => ("book-details-publisher", "", None),
        Field::Isbn => (
            "book-details-isbn",
            "978-0-306-40615-7",
            Some("book-details-isbn-hint"),
        ),
        Field::EbookIsbn => (
            "book-details-ebook-isbn",
            "",
            Some("book-details-ebook-isbn-hint"),
        ),
        Field::Published => (
            "book-details-published",
            date.as_str(),
            Some("book-details-published-hint"),
        ),
        Field::Subjects => (
            "book-details-subjects",
            "",
            Some("book-details-subjects-hint"),
        ),
        Field::Rights => ("book-details-rights", "© 2027 Ann Field", None),
    };
    let input = text_input(placeholder, value)
        .on_input(move |text| Message::Set(field, text))
        .on_submit(Message::Save)
        .padding([gap::XS, gap::S])
        .style(style::field_or_error(problem.is_none()));
    let input = if field == Field::Publisher {
        input.id(PUBLISHER_INPUT)
    } else {
        input
    };
    labelled(
        localizer.text(label),
        column![input]
            .push(
                problem
                    .map(danger)
                    .or_else(|| hint.map(|id| muted(localizer.text(id)))),
            )
            .spacing(gap::XXS)
            .into(),
    )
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

fn field_of(problem: PublicationProblem) -> Field {
    match problem {
        PublicationProblem::Isbn => Field::Isbn,
        PublicationProblem::EbookIsbn | PublicationProblem::SameIsbn => Field::EbookIsbn,
        PublicationProblem::Published => Field::Published,
    }
}

/// The text about a problem. A date has a different form in the dialog than in a file.
pub(crate) fn problem_words(
    problem: PublicationProblem,
    localizer: &Localizer,
    form: impl Fn(&str) -> String,
) -> String {
    let mut args = FluentArgs::new();
    args.set("month", form("2027-12"));
    args.set("day", form("2027-12-24"));
    let id = match problem {
        PublicationProblem::Isbn | PublicationProblem::EbookIsbn => "book-details-problem-isbn",
        PublicationProblem::SameIsbn => "book-details-problem-same",
        PublicationProblem::Published => "book-details-problem-date",
    };
    localizer.format(id, &args)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use iced_test::simulator;

    use super::*;
    use crate::chrome::fits_smallest_window;

    fn open(publication: &Publication) -> BookDetails {
        BookDetails::open(publication, Localizer::english().region())
    }

    fn set(details: &mut BookDetails, field: Field, text: &str) {
        details.update(Message::Set(field, text.to_owned()));
    }

    fn shows(details: &BookDetails, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(details.view(&localizer)).find(words).is_ok()
    }

    #[test]
    fn each_text_of_the_details_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_fields_give_the_details_of_the_book() {
        let mut details = open(&Publication::default());
        for (field, text) in [
            (Field::Publisher, " Field Press "),
            (Field::Isbn, "978-0-306-40615-7"),
            (Field::EbookIsbn, "978-3-16-148410-0"),
            (Field::Published, "3/2027"),
            (Field::Subjects, "Printing, Paper; , Ink"),
            (Field::Rights, "© 2027 Ann Field"),
        ] {
            set(&mut details, field, text);
        }
        let paste = text_editor::Edit::Paste(Arc::new("A handbook.\n".to_owned()));
        details.update(Message::Description(text_editor::Action::Edit(paste)));

        let publication = details.finished().unwrap();

        assert_eq!(publication.publisher, "Field Press");
        assert_eq!(publication.published, "2027-03");
        assert_eq!(publication.subjects, ["Printing", "Paper", "Ink"]);
        assert_eq!(publication.description, "A handbook.");
        let again = open(&publication);
        assert_eq!(again.published, "03/2027");
        assert_eq!(again.finished(), Some(publication));
    }

    #[test]
    fn a_wrong_value_shows_its_problem_and_stops_the_save() {
        let mut details = open(&Publication::default());
        set(&mut details, Field::Isbn, "978-0-306-40615-8");
        assert!(shows(
            &details,
            "This ISBN is not correct. Compare its 13 digits."
        ));
        assert_eq!(details.finished(), None);

        set(&mut details, Field::Isbn, "978-0-306-40615-7");
        set(&mut details, Field::EbookIsbn, "9780306406157");
        assert!(shows(
            &details,
            "The e-book needs its own number. Use a different ISBN."
        ));

        set(&mut details, Field::EbookIsbn, "");
        set(&mut details, Field::Published, "soon");
        assert!(shows(
            &details,
            "Write the date as 2027, 12/2027, or 12/24/2027."
        ));
    }

    #[test]
    fn a_failed_save_keeps_the_dialog_with_the_reason() {
        let mut details = open(&Publication::default());

        details.refuse("The disk is full.".to_owned());

        assert!(shows(&details, "The disk is full."));
    }

    #[test]
    fn the_smallest_window_shows_the_buttons() {
        let localizer = Localizer::english();
        let mut details = open(&Publication::default());
        details.refuse("The disk is full.".to_owned());

        for words in ["The disk is full.", "Cancel", "Save"] {
            assert!(
                fits_smallest_window(details.view(&localizer), words),
                "{words}"
            );
        }
    }
    #[test]
    fn a_wrong_value_does_not_move_the_fields_below() {
        let localizer = Localizer::english();
        let place = |details: &BookDetails| {
            let mut ui = simulator(details.view(&localizer));
            ui.find("Rights").unwrap().bounds()
        };
        let mut details = open(&Publication::default());
        let before = place(&details);

        for (field, text) in [
            (Field::Isbn, "123"),
            (Field::EbookIsbn, "123"),
            (Field::Published, "2026-13-45"),
        ] {
            set(&mut details, field, text);
            assert_eq!(place(&details), before, "{field:?}");
        }
    }
}
