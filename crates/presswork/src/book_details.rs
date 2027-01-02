use iced::Element;
use iced::widget::text_editor::{self, Content};
use presswork_i18n::dates;
use presswork_project::{Contributor, Publication, PublicationProblem};
use presswork_ui::dialog::{self, Dialog, Width};
use presswork_ui::widget::{self, problem};
use presswork_ui::{form, space as gap, style};

use crate::i18n::{FluentArgs, Localizer, Region};
use crate::right_click;

pub(crate) const PUBLISHER_INPUT: &str = "book-details-publisher";
const DESCRIPTION_HEIGHT: f32 = 110.0;
const PERSONS_HEIGHT: f32 = 70.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 35] = [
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
    "book-details-shops",
    "book-details-subtitle",
    "book-details-persons",
    "book-details-persons-hint",
    "book-details-thema",
    "book-details-thema-hint",
    "book-details-bisac",
    "book-details-bisac-hint",
    "book-details-prices",
    "book-details-prices-hint",
    "book-details-ebook-prices",
    "book-details-problem-thema",
    "book-details-problem-bisac",
    "book-details-problem-price",
    "book-details-problem-role",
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
    Subtitle,
    Thema,
    Bisac,
    Prices,
    EbookPrices,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Set(Field, String),
    Description(text_editor::Action),
    Persons(text_editor::Action),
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
    subtitle: String,
    /// One person in each line, with the role first for a person who is not an author.
    persons: Content,
    thema: String,
    bisac: String,
    prices: String,
    ebook_prices: String,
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
            subtitle: publication.subtitle.clone(),
            persons: Content::with_text(&lines_of(&publication.contributors)),
            thema: publication.thema.join(", "),
            bisac: publication.bisac.join(", "),
            prices: publication.prices.join(", "),
            ebook_prices: publication.ebook_prices.join(", "),
            other: publication.clone(),
            failure: None,
        }
    }

    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Set(field, text) => *self.place(field) = text,
            Message::Description(action) => self.description.perform(action),
            Message::Persons(action) => self.persons.perform(action),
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
            Field::Subtitle => &mut self.subtitle,
            Field::Thema => &mut self.thema,
            Field::Bisac => &mut self.bisac,
            Field::Prices => &mut self.prices,
            Field::EbookPrices => &mut self.ebook_prices,
        }
    }

    fn publication(&self) -> Publication {
        let trimmed = |text: &str| text.trim().to_owned();
        Publication {
            publisher: trimmed(&self.publisher),
            isbn: trimmed(&self.isbn),
            ebook_isbn: trimmed(&self.ebook_isbn),
            published: dates::read_part(self.region, &self.published),
            subjects: parts(&self.subjects),
            description: trimmed(&self.description.text()),
            rights: trimmed(&self.rights),
            subtitle: trimmed(&self.subtitle),
            thema: codes(&self.thema),
            bisac: codes(&self.bisac),
            prices: prices(&self.prices),
            ebook_prices: prices(&self.ebook_prices),
            contributors: persons(&self.persons.text()),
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
        let wrong = |field: Field| {
            let found = problems
                .iter()
                .find(|problem| field_of(**problem) == Some(field))
                .copied();
            found.map(|problem| {
                problem_words(problem, localizer, |date| {
                    dates::part_in_field(self.region, date)
                })
            })
        };
        let line = |field, value| line(field, value, wrong(field), localizer);
        let description = right_click::text_area(
            iced::widget::text_editor(&self.description)
                .on_action(Message::Description)
                .height(DESCRIPTION_HEIGHT)
                .padding(gap::S)
                .style(style::large_field),
            &self.description,
        );
        let hint = localizer.text("book-details-description-hint");
        let description = form::line(
            localizer.text("book-details-description"),
            form::with_note(description, Some(hint), None),
        );
        let persons = right_click::text_area(
            iced::widget::text_editor(&self.persons)
                .on_action(Message::Persons)
                .height(PERSONS_HEIGHT)
                .padding(gap::S)
                .style(style::large_field),
            &self.persons,
        );
        let wrong_role = problems
            .contains(&PublicationProblem::Role)
            .then(|| localizer.text("book-details-problem-role"));
        let hint = localizer.text("book-details-persons-hint");
        let persons = form::line(
            localizer.text("book-details-persons"),
            form::with_note(persons, Some(hint), wrong_role),
        );
        let form = form::lines([
            line(Field::Publisher, &self.publisher),
            line(Field::Isbn, &self.isbn),
            line(Field::EbookIsbn, &self.ebook_isbn),
            line(Field::Published, &self.published),
            line(Field::Subjects, &self.subjects),
            description,
            line(Field::Rights, &self.rights),
            form::group(localizer.text("book-details-shops")),
            line(Field::Subtitle, &self.subtitle),
            persons,
            line(Field::Thema, &self.thema),
            line(Field::Bisac, &self.bisac),
            line(Field::Prices, &self.prices),
            line(Field::EbookPrices, &self.ebook_prices),
        ]);
        Dialog::new(localizer.text("book-details-title"), Width::Form)
            .about(localizer.text("book-details-hint"))
            .scrolls(form, dialog::SCROLLS)
            .above_the_buttons(self.failure.clone().map(problem))
            .leave(localizer.text("book-details-cancel"), Message::Cancel)
            .main(localizer.text("book-details-save"), Message::Save)
            .view()
    }
}

fn line<'a>(
    field: Field,
    value: &str,
    wrong: Option<String>,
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
        Field::Subtitle => ("book-details-subtitle", "", None),
        Field::Thema => ("book-details-thema", "WFH", Some("book-details-thema-hint")),
        Field::Bisac => (
            "book-details-bisac",
            "CRA049000",
            Some("book-details-bisac-hint"),
        ),
        Field::Prices => (
            "book-details-prices",
            "24.00 EUR, 26.00 USD",
            Some("book-details-prices-hint"),
        ),
        Field::EbookPrices => ("book-details-ebook-prices", "", None),
    };
    let input = widget::field(placeholder, value)
        .on_input(move |text| Message::Set(field, text))
        .on_submit(Message::Save);
    let input = if field == Field::Publisher {
        input.id(PUBLISHER_INPUT)
    } else {
        input
    };
    let hint = hint.map(|id| localizer.text(id));
    form::line(localizer.text(label), form::with_note(input, hint, wrong))
}

fn field_of(problem: PublicationProblem) -> Option<Field> {
    Some(match problem {
        PublicationProblem::Isbn => Field::Isbn,
        PublicationProblem::EbookIsbn | PublicationProblem::SameIsbn => Field::EbookIsbn,
        PublicationProblem::Published => Field::Published,
        PublicationProblem::Thema => Field::Thema,
        PublicationProblem::Bisac => Field::Bisac,
        PublicationProblem::Prices => Field::Prices,
        PublicationProblem::EbookPrices => Field::EbookPrices,
        // The persons are in a text area.
        PublicationProblem::Role => return None,
    })
}

fn parts(text: &str) -> Vec<String> {
    text.split([',', ';'])
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}

/// The codes of a subject scheme have capital letters.
fn codes(text: &str) -> Vec<String> {
    let mut codes = parts(text);
    for code in &mut codes {
        code.make_ascii_uppercase();
    }
    codes
}

/// An amount can have a comma before its cents, so only a semicolon, or a comma with a space
/// after it, stands between two prices.
fn prices(text: &str) -> Vec<String> {
    text.split(';')
        .flat_map(|part| part.split(", "))
        .map(|price| price.trim().trim_end_matches(',').to_owned())
        .filter(|price| !price.is_empty())
        .collect()
}

/// A line is a name, or a role, a colon, and a name.
fn persons(text: &str) -> Vec<Contributor> {
    text.lines()
        .filter_map(|line| {
            let (role, name) = line.split_once(':').unwrap_or(("", line));
            let person = Contributor {
                name: name.trim().to_owned(),
                role: role.trim().to_lowercase(),
            };
            (!person.name.is_empty()).then_some(person)
        })
        .collect()
}

fn lines_of(persons: &[Contributor]) -> String {
    let lines: Vec<String> = persons
        .iter()
        .map(|person| {
            if person.role.trim().is_empty() {
                person.name.clone()
            } else {
                format!("{}: {}", person.role.trim(), person.name)
            }
        })
        .collect();
    lines.join("\n")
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
        PublicationProblem::Thema => "book-details-problem-thema",
        PublicationProblem::Bisac => "book-details-problem-bisac",
        PublicationProblem::Prices | PublicationProblem::EbookPrices => {
            "book-details-problem-price"
        }
        PublicationProblem::Role => "book-details-problem-role",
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
    fn the_fields_for_shops_give_codes_prices_and_persons() {
        let mut details = open(&Publication::default());
        for (field, text) in [
            (Field::Subtitle, " A handbook "),
            (Field::Thema, "wfh, 1DDU"),
            (Field::Bisac, "cra049000"),
            (Field::Prices, "24,00 EUR, 26.00 USD; 30 CAD"),
            (Field::EbookPrices, "9.99 USD"),
        ] {
            set(&mut details, field, text);
        }
        let paste = text_editor::Edit::Paste(Arc::new("Ann Lee\nEditor: Ben Cole\n\n".to_owned()));
        details.update(Message::Persons(text_editor::Action::Edit(paste)));

        let publication = details.finished().unwrap();

        assert_eq!(publication.subtitle, "A handbook");
        assert_eq!(publication.thema, ["WFH", "1DDU"]);
        assert_eq!(publication.bisac, ["CRA049000"]);
        assert_eq!(publication.prices, ["24,00 EUR", "26.00 USD", "30 CAD"]);
        assert_eq!(publication.ebook_prices, ["9.99 USD"]);
        let names: Vec<_> = (publication.contributors.iter())
            .map(|person| (person.name.as_str(), person.role.as_str()))
            .collect();
        assert_eq!(names, [("Ann Lee", ""), ("Ben Cole", "editor")]);
        assert_eq!(open(&publication).finished(), Some(publication));
    }

    #[test]
    fn a_wrong_code_price_or_role_shows_its_problem() {
        let mut details = open(&Publication::default());
        set(&mut details, Field::Bisac, "CRA");
        assert!(shows(&details, "A code has three letters and six digits."));
        set(&mut details, Field::Bisac, "");
        set(&mut details, Field::Prices, "24 euros");
        assert!(shows(
            &details,
            "Write each price as 24.00 EUR or 26.00 USD."
        ));
        set(&mut details, Field::Prices, "");
        let paste = text_editor::Edit::Paste(Arc::new("Printer: Ben Cole".to_owned()));
        details.update(Message::Persons(text_editor::Action::Edit(paste)));

        assert!(shows(
            &details,
            "The roles are author, editor, translator, illustrator, photographer, foreword, introduction, and afterword."
        ));
        assert_eq!(details.finished(), None);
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
        for localizer in [Localizer::english(), Localizer::spanish()] {
            let place = |details: &BookDetails| {
                let mut ui = simulator(details.view(&localizer));
                ui.find(localizer.text("book-details-ebook-prices"))
                    .unwrap()
                    .bounds()
            };
            let mut details = open(&Publication::default());
            let before = place(&details);

            for (field, text) in [
                (Field::Isbn, "123"),
                (Field::EbookIsbn, "123"),
                (Field::Published, "2026-13-45"),
                (Field::Thema, "?"),
                (Field::Bisac, "CRA"),
                (Field::Prices, "24"),
            ] {
                set(&mut details, field, text);
                assert_eq!(place(&details), before, "{field:?}");
            }
            let paste = text_editor::Edit::Paste(Arc::new("Printer: Ben Cole".to_owned()));
            details.update(Message::Persons(text_editor::Action::Edit(paste)));
            assert_eq!(place(&details), before, "persons");
        }
    }
}
