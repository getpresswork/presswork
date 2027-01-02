//! The data of a book for shops and distributors, as an ONIX for Books 3.0 message.

use std::collections::HashMap;

use jiff::Timestamp;
use jiff::civil::Date;
use presswork_project::Publication;
use presswork_trade::Isbn;
use presswork_trade::onix::{
    Contributor, Form, Price, Product, PublicationDate, Role, Sender, Size, Subjects, message,
};
use typst::layout::{Frame, FrameItem};
use typst::model::Document as _;
use typst_layout::PagedDocument;

use crate::ide::Analysis;

/// The language of a long book is clear after this count of pages.
const PAGES_FOR_LANGUAGE: usize = 40;

/// What the typeset pages say about the book.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookFacts {
    pub title: String,
    pub authors: Vec<String>,
    /// A language tag, for example `en` or `pt-BR`.
    pub language: String,
    pub pages: usize,
    /// The size of a page in millimeters.
    pub width: u32,
    pub height: u32,
}

/// A detail that each shop needs, and that the book does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopDataGap {
    Isbn,
    Title,
    Publisher,
    Published,
}

/// The message for the shops, and the name of its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopData {
    pub file: String,
    pub xml: String,
}

impl Analysis {
    /// Gives `None` before the first typesetting.
    #[must_use]
    pub fn book_facts(&self) -> Option<BookFacts> {
        let document = self.document()?;
        let info = document.info();
        let page = document.pages().first()?;
        Some(BookFacts {
            title: info
                .title
                .as_ref()
                .map_or_else(String::new, ToString::to_string),
            authors: info.author.iter().map(ToString::to_string).collect(),
            language: language(document),
            pages: document.pages().len(),
            width: whole(page.frame.width().to_mm()),
            height: whole(page.frame.height().to_mm()),
        })
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded and inside the range of the type"
)]
fn whole(value: f64) -> u32 {
    value.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// The language of most letters.
fn language(document: &PagedDocument) -> String {
    let mut counts = HashMap::new();
    for page in document.pages().iter().take(PAGES_FOR_LANGUAGE) {
        count_languages(&page.frame, &mut counts);
    }
    let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
    // The order of a hash map changes between two runs.
    counts.sort_by(|(tag, count), (other_tag, other_count)| {
        other_count.cmp(count).then_with(|| tag.cmp(other_tag))
    });
    counts
        .into_iter()
        .next()
        .map_or_else(String::new, |(tag, _)| tag)
}

fn count_languages(frame: &Frame, counts: &mut HashMap<String, usize>) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => count_languages(&group.frame, counts),
            FrameItem::Text(text) => {
                let tag = text.region.map_or_else(
                    || text.lang.as_str().to_owned(),
                    |region| format!("{}-{}", text.lang.as_str(), region.as_str()),
                );
                *counts.entry(tag).or_default() += text.glyphs.len();
            }
            _ => {}
        }
    }
}

/// Makes the message for the printed book and for the e-book, if each has its ISBN.
///
/// # Errors
///
/// Gives the details that are missing.
pub fn shop_data(
    facts: &BookFacts,
    publication: &Publication,
    now: Timestamp,
    today: Date,
) -> Result<ShopData, Vec<ShopDataGap>> {
    let printed = Isbn::parse(&publication.isbn);
    let ebook = Isbn::parse(&publication.ebook_isbn);
    let published = PublicationDate::parse(&publication.published);
    let gaps: Vec<ShopDataGap> = [
        (printed.is_none() && ebook.is_none(), ShopDataGap::Isbn),
        (facts.title.trim().is_empty(), ShopDataGap::Title),
        (
            publication.publisher.trim().is_empty(),
            ShopDataGap::Publisher,
        ),
        (published.is_none(), ShopDataGap::Published),
    ]
    .into_iter()
    .filter_map(|(is_missing, gap)| is_missing.then_some(gap))
    .collect();
    let (Some(published), true) = (published, gaps.is_empty()) else {
        return Err(gaps);
    };
    let form = if publication.binding.trim() == "hardcover" {
        Form::Hardcover
    } else {
        Form::Paperback
    };
    let product = |isbn: &Isbn, form: Form, other: Option<&Isbn>| {
        let is_printed = form != Form::Epub;
        let prices = if is_printed {
            &publication.prices
        } else {
            &publication.ebook_prices
        };
        Product {
            isbn: isbn.clone(),
            form,
            title: facts.title.trim().to_owned(),
            subtitle: publication.subtitle.trim().to_owned(),
            contributors: contributors(facts, publication),
            language: facts.language.clone(),
            pages: is_printed.then_some(facts.pages),
            size: is_printed.then_some(Size {
                height: facts.height,
                width: facts.width,
                thickness: None,
            }),
            subjects: Subjects {
                thema: publication.thema.clone(),
                bisac: publication.bisac.clone(),
                keywords: publication.subjects.clone(),
            },
            description: publication.description.clone(),
            publisher: publication.publisher.trim().to_owned(),
            published: published.clone(),
            prices: prices
                .iter()
                .filter_map(|price| Price::parse(price))
                .collect(),
            other_forms: other.into_iter().cloned().collect(),
        }
    };
    let mut products = Vec::new();
    if let Some(isbn) = &printed {
        products.push(product(isbn, form, ebook.as_ref()));
    }
    if let Some(isbn) = &ebook {
        products.push(product(isbn, Form::Epub, printed.as_ref()));
    }
    let sender = Sender {
        name: publication.publisher.trim().to_owned(),
        email: String::new(),
    };
    Ok(ShopData {
        file: shop_data_file(publication).unwrap_or_default(),
        xml: message(&sender, &products, now, today),
    })
}

/// The message with the time and the day of this computer.
///
/// # Errors
///
/// Gives the details that are missing.
pub fn shop_data_now(
    facts: &BookFacts,
    publication: &Publication,
) -> Result<ShopData, Vec<ShopDataGap>> {
    let now = jiff::ZonedDateTime::now();
    shop_data(facts, publication, now.timestamp(), now.date())
}

/// The name of the file with the message: the ISBN of the printed book, or that of the e-book.
#[must_use]
pub fn shop_data_file(publication: &Publication) -> Option<String> {
    let isbn = Isbn::parse(&publication.isbn).or_else(|| Isbn::parse(&publication.ebook_isbn))?;
    Some(format!("{}.xml", isbn.digits()))
}

/// The persons of the project file. Without them, the authors of the document.
fn contributors(facts: &BookFacts, publication: &Publication) -> Vec<Contributor> {
    let listed: Vec<Contributor> = publication
        .contributors
        .iter()
        .filter(|person| !person.name.trim().is_empty())
        .map(|person| Contributor {
            name: person.name.trim().to_owned(),
            role: Role::of_word(&person.role).unwrap_or_default(),
        })
        .collect();
    if !listed.is_empty() {
        return listed;
    }
    facts
        .authors
        .iter()
        .map(|name| Contributor {
            name: name.clone(),
            role: Role::Author,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use presswork_project::Contributor as Person;

    use super::*;

    fn facts() -> BookFacts {
        BookFacts {
            title: "Candle Making".to_owned(),
            authors: vec!["Ann Lee".to_owned()],
            language: "en".to_owned(),
            pages: 172,
            width: 140,
            height: 216,
        }
    }

    fn publication() -> Publication {
        Publication {
            publisher: "Field Press".to_owned(),
            isbn: "978-3-16-148410-0".to_owned(),
            published: "2027-03".to_owned(),
            ..Publication::default()
        }
    }

    fn analysis(text: &str) -> Analysis {
        let today = typst::foundations::Datetime::from_ymd(2026, 11, 20);
        let fonts = std::sync::Arc::new(crate::Fonts::embedded());
        let world = std::sync::Mutex::new(crate::World::new(fonts, today));
        crate::job::analyze(&world, text).analysis.unwrap()
    }

    fn made(facts: &BookFacts, publication: &Publication) -> Result<ShopData, Vec<ShopDataGap>> {
        let now: Timestamp = "2027-01-02T10:00:00Z".parse().unwrap();
        shop_data(facts, publication, now, "2027-01-02".parse().unwrap())
    }

    #[test]
    fn the_message_has_the_book_of_the_pages_and_of_the_project_file() {
        let data = made(&facts(), &publication()).unwrap();

        assert_eq!(data.file, "9783161484100.xml");
        for part in [
            "<IDValue>9783161484100</IDValue>",
            "<TitleText>Candle Making</TitleText>",
            "<PersonName>Ann Lee</PersonName>",
            "<LanguageCode>eng</LanguageCode>",
            "<ExtentValue>172</ExtentValue>",
            "<ImprintName>Field Press</ImprintName>",
        ] {
            assert!(data.xml.contains(part), "{part}\n{}", data.xml);
        }
    }

    #[test]
    fn a_book_with_two_numbers_has_two_products_that_name_each_other() {
        let publication = Publication {
            ebook_isbn: "978-0-306-40615-7".to_owned(),
            prices: vec!["24.00 EUR".to_owned()],
            ebook_prices: vec!["9.99 EUR".to_owned()],
            ..publication()
        };

        let data = made(&facts(), &publication).unwrap();

        assert_eq!(data.xml.matches("<Product>").count(), 2);
        assert_eq!(data.xml.matches("<RelatedProduct>").count(), 2);
        assert_eq!(
            data.xml.matches("<PriceAmount>24.00</PriceAmount>").count(),
            1
        );
        assert_eq!(
            data.xml.matches("<PriceAmount>9.99</PriceAmount>").count(),
            1
        );
        // An e-book does not have a count of pages.
        assert_eq!(data.xml.matches("<ExtentValue>").count(), 1);
    }

    #[test]
    fn the_persons_of_the_project_file_replace_the_authors_of_the_document() {
        let publication = Publication {
            contributors: vec![Person {
                name: "Ben Cole".to_owned(),
                role: "editor".to_owned(),
            }],
            ..publication()
        };

        let data = made(&facts(), &publication).unwrap();

        assert!(data.xml.contains("<PersonName>Ben Cole</PersonName>"));
        assert!(data.xml.contains("<ContributorRole>B01</ContributorRole>"));
        assert!(!data.xml.contains("Ann Lee"));
    }

    #[test]
    fn a_book_without_the_necessary_details_names_each_of_them() {
        let nameless = BookFacts {
            title: " ".to_owned(),
            ..facts()
        };

        let gaps = made(&nameless, &Publication::default()).unwrap_err();

        assert_eq!(
            gaps,
            [
                ShopDataGap::Isbn,
                ShopDataGap::Title,
                ShopDataGap::Publisher,
                ShopDataGap::Published
            ]
        );
    }

    #[test]
    fn the_facts_come_from_the_typeset_pages() {
        let text = "#set document(title: \"Candle Making\", author: \"Ann Lee\")\n\
            #set page(width: 140mm, height: 216mm)\n\
            #set text(lang: \"pt\", region: \"BR\")\nUma vela.\n#pagebreak()\n#text(lang: \"en\")[A]";

        let facts = analysis(text).book_facts().unwrap();

        assert_eq!(facts.title, "Candle Making");
        assert_eq!(facts.authors, ["Ann Lee"]);
        assert_eq!(facts.language, "pt-BR");
        assert_eq!((facts.pages, facts.width, facts.height), (2, 140, 216));
    }
}
