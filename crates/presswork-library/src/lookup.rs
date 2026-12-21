use std::fmt::Write as _;

use presswork_api::NewWork;
use serde_json::{Map, Value, json};

use crate::import::{ImportError, ImportFormat, import};
use crate::key::propose_key;

const DOI_PREFIXES: [&str; 8] = [
    "https://doi.org/",
    "http://doi.org/",
    "https://dx.doi.org/",
    "http://dx.doi.org/",
    "dx.doi.org/",
    "doi.org/",
    "doi:",
    "doi ",
];
const ISBN_PREFIXES: [&str; 3] = ["isbn-13", "isbn-10", "isbn"];
const TAGS: [&str; 7] = ["i", "b", "em", "strong", "sub", "sup", "scp"];
const TITLE_WORDS: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Identifier {
    Doi(String),
    Isbn(String),
}

impl Identifier {
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        doi(text)
            .map(Self::Doi)
            .or_else(|| isbn(text).map(Self::Isbn))
    }

    #[must_use]
    pub fn url(&self) -> String {
        match self {
            Self::Doi(doi) => format!("https://doi.org/{}", encoded(doi)),
            Self::Isbn(isbn) => format!(
                "https://openlibrary.org/api/books?bibkeys=ISBN:{isbn}&format=json&jscmd=data"
            ),
        }
    }

    #[must_use]
    pub fn accept(&self) -> &'static str {
        match self {
            Self::Doi(_) => "application/x-bibtex",
            Self::Isbn(_) => "application/json",
        }
    }

    pub fn read(&self, answer: &str) -> Result<Option<NewWork>, ImportError> {
        let read = match self {
            Self::Doi(_) => import(&readable_bibtex(answer), ImportFormat::BibLatex)?,
            Self::Isbn(isbn) => match book(isbn, answer)? {
                Some(entry) => import(&entry, ImportFormat::Hayagriva)?,
                None => return Ok(None),
            },
        };
        Ok(read.works.into_iter().next().map(|mut work| {
            work.key = key_of(&work);
            work
        }))
    }
}

fn without_prefix<'a>(text: &'a str, prefixes: &[&str]) -> &'a str {
    prefixes
        .iter()
        .find(|prefix| {
            text.get(..prefix.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
        })
        .map_or(text, |prefix| &text[prefix.len()..])
}

fn doi(text: &str) -> Option<String> {
    let doi = without_prefix(text, &DOI_PREFIXES)
        .trim()
        .trim_end_matches(['.', ',', ';']);
    let (registrant, suffix) = doi.split_once('/')?;
    let valid = registrant.starts_with("10.")
        && registrant.len() > 3
        && !suffix.is_empty()
        && !doi.contains(char::is_whitespace);
    valid.then(|| doi.to_owned())
}

fn isbn(text: &str) -> Option<String> {
    let number: String = without_prefix(text, &ISBN_PREFIXES)
        .trim_start_matches([':', ' '])
        .chars()
        .filter(|character| !matches!(character, '-' | ' ' | '\u{2010}'..='\u{2013}'))
        .map(|character| character.to_ascii_uppercase())
        .collect();
    let digits: Vec<u32> = number
        .chars()
        .enumerate()
        .map(|(index, character)| match character {
            'X' if index == 9 && number.len() == 10 => Some(10),
            character => character.to_digit(10),
        })
        .collect::<Option<_>>()?;
    let valid = match digits.len() {
        10 => {
            let sum: u32 = digits
                .iter()
                .zip((1_u32..=10).rev())
                .map(|(digit, weight)| digit * weight)
                .sum();
            sum.is_multiple_of(11)
        }
        13 => {
            let sum: u32 = digits
                .iter()
                .zip([1_u32, 3].into_iter().cycle())
                .map(|(digit, weight)| digit * weight)
                .sum();
            (number.starts_with("978") || number.starts_with("979")) && sum.is_multiple_of(10)
        }
        _ => false,
    };
    valid.then_some(number)
}

fn encoded(doi: &str) -> String {
    let mut url = String::with_capacity(doi.len());
    for byte in doi.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/:;()".contains(&byte) {
            url.push(char::from(byte));
        } else {
            let _ = write!(url, "%{byte:02X}");
        }
    }
    url
}

fn readable_bibtex(answer: &str) -> String {
    let mut text = answer.replace("&amp;", "&");
    for tag in TAGS {
        text = text
            .replace(&format!("<{tag}>"), "")
            .replace(&format!("</{tag}>"), "");
    }
    if let Some(at) = text.find("month=") {
        let start = at + "month=".len();
        let name: String = text[start..]
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect();
        if let Some(short) = name.get(..3) {
            text.replace_range(start..start + name.len(), &short.to_ascii_lowercase());
        }
    }
    if let Some(open) = text.find('{')
        && let Some(comma) = text[open..].find(',')
    {
        text.replace_range(open + 1..open + comma, "work");
    }
    text
}

fn book(isbn: &str, answer: &str) -> Result<Option<String>, ImportError> {
    let answer: Value =
        serde_json::from_str(answer).map_err(|error| ImportError(error.to_string()))?;
    let Some(book) = answer.as_object().and_then(|books| books.values().next()) else {
        return Ok(None);
    };
    let Some(title) = book["title"].as_str() else {
        return Ok(None);
    };
    let title = match book["subtitle"].as_str() {
        Some(subtitle) => format!("{title}: {subtitle}"),
        None => title.to_owned(),
    };
    let mut fields = Map::new();
    fields.insert("type".to_owned(), json!("Book"));
    fields.insert("title".to_owned(), json!(title));
    fields.insert("serial-number".to_owned(), json!({ "isbn": isbn }));
    let mut authors: Vec<String> = Vec::new();
    for name in names(&book["authors"]) {
        let name = family_first(name);
        if !authors.contains(&name) {
            authors.push(name);
        }
    }
    if !authors.is_empty() {
        fields.insert("author".to_owned(), json!(authors));
    }
    if let Some(publisher) = names(&book["publishers"]).next() {
        fields.insert("publisher".to_owned(), json!(publisher));
    }
    if let Some(year) = book["publish_date"].as_str().and_then(year_in) {
        fields.insert("date".to_owned(), json!(year));
    }
    serde_json::to_string_pretty(&json!({ "work": fields }))
        .map(Some)
        .map_err(|error| ImportError(error.to_string()))
}

fn names(list: &Value) -> impl Iterator<Item = &str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["name"].as_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

fn family_first(name: &str) -> String {
    match name.rsplit_once(' ') {
        Some((given, family)) if !name.contains(',') => format!("{family}, {given}"),
        _ => name.to_owned(),
    }
}

fn year_in(date: &str) -> Option<String> {
    date.split(|character: char| !character.is_ascii_digit())
        .find(|part| part.len() == 4)
        .map(str::to_owned)
}

fn key_of(work: &NewWork) -> String {
    let name = match work.creators.first() {
        Some(creator) => creator.split(',').next().unwrap_or(creator).to_owned(),
        None => work
            .title
            .split_whitespace()
            .take(TITLE_WORDS)
            .collect::<Vec<_>>()
            .join(" "),
    };
    match work.edition.year {
        Some(year) => propose_key(&format!("{name} {year}")),
        None => propose_key(&name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::read_entry;

    const ARTICLE: &str = " @article{Shi_2010, title={An Analysis of <i>Traits</i> in the Corn &amp; Seed Market}, volume={92}, ISSN={1467-8276}, url={http://dx.doi.org/10.1093/ajae/aaq063}, DOI={10.1093/ajae/aaq063}, number={5}, journal={American Journal of Agricultural Economics}, publisher={Wiley}, author={Shi, Guanming and Chavas, Jean-paul}, year={2010}, month=July, pages={1324\u{2013}1338} }\n";
    const DATASET: &str = "@misc{https://doi.org/10.5281/zenodo.3242074,
  doi = {10.5281/ZENODO.3242074},
  url = {https://zenodo.org/record/3242074},
  author = {Binder, Project},
  title = {Simple example for repo2docker},
  publisher = {Zenodo},
  year = {2019},
  copyright = {BSD 3-Clause \"New\" License}
}
";
    const BOOK: &str = r#"{"ISBN:9780881792065": {
  "url": "http://openlibrary.org/books/OL3307819M",
  "title": "The elements of typographic style",
  "authors": [{"name": "Robert Bringhurst"}, {"name": "Robert Bringhurst"}],
  "publishers": [{"name": "Hartley & Marks, Publishers"}, {"name": "Hartley"}],
  "publish_date": "June 1, 2004"
}}"#;

    fn doi(text: &str) -> Option<Identifier> {
        Some(Identifier::Doi(text.to_owned()))
    }

    fn isbn(text: &str) -> Option<Identifier> {
        Some(Identifier::Isbn(text.to_owned()))
    }

    #[test]
    fn a_doi_can_have_an_address_or_a_name_before_it() {
        for text in [
            "10.1093/ajae/aaq063",
            " https://doi.org/10.1093/ajae/aaq063 ",
            "HTTPS://DX.DOI.ORG/10.1093/ajae/aaq063",
            "doi:10.1093/ajae/aaq063.",
            "DOI: 10.1093/ajae/aaq063",
        ] {
            assert_eq!(
                Identifier::parse(text),
                doi("10.1093/ajae/aaq063"),
                "{text}"
            );
        }
    }

    #[test]
    fn an_isbn_needs_a_correct_check_digit() {
        for (text, number) in [
            ("978-0-88179-206-5", "9780881792065"),
            ("ISBN 0-88179-206-3", "0881792063"),
            ("ISBN-13: 978 0 88179 206 5", "9780881792065"),
            ("080442957x", "080442957X"),
        ] {
            assert_eq!(Identifier::parse(text), isbn(number), "{text}");
        }
        for text in [
            "",
            "978-0-88179-206-6",
            "0881792064",
            "1230881792065",
            "atlas",
            "10.1093",
            "10./a",
            "10.1093/a b",
        ] {
            assert_eq!(Identifier::parse(text), None, "{text}");
        }
    }

    #[test]
    fn the_address_of_a_doi_is_encoded() {
        let found = Identifier::parse("10.1002/(SICI)1097<1::AID>3.0.CO;2-#").unwrap();

        assert_eq!(
            found.url(),
            "https://doi.org/10.1002/(SICI)1097%3C1::AID%3E3.0.CO;2-%23"
        );
    }

    #[test]
    fn an_article_from_a_doi_has_its_journal_and_a_short_key() {
        let found = doi("10.1093/ajae/aaq063").unwrap();

        let work = found.read(ARTICLE).unwrap().unwrap();

        assert_eq!(work.key, "shi-2010");
        assert_eq!(
            work.title,
            "An Analysis of Traits in the Corn & Seed Market"
        );
        assert_eq!(work.creators, ["Shi, Guanming", "Chavas, Jean-paul"]);
        let entry = read_entry(&work.key, &work.entry).unwrap();
        assert_eq!(
            entry.parents()[0].title().unwrap().to_string(),
            "American Journal of Agricultural Economics"
        );
        assert_eq!(entry.date_any().unwrap().month, Some(6));
    }

    #[test]
    fn the_address_in_a_key_of_a_dataset_is_not_a_problem() {
        let found = doi("10.5281/zenodo.3242074").unwrap();

        let work = found.read(DATASET).unwrap().unwrap();

        assert_eq!(work.key, "binder-2019");
        assert_eq!(work.edition.publisher, "Zenodo");
    }

    #[test]
    fn a_book_from_an_isbn_has_its_edition() {
        let found = isbn("9780881792065").unwrap();

        let work = found.read(BOOK).unwrap().unwrap();

        assert_eq!(work.key, "bringhurst-2004");
        assert_eq!(work.title, "The elements of typographic style");
        assert_eq!(work.creators, ["Bringhurst, Robert"]);
        assert_eq!(work.edition.publisher, "Hartley & Marks, Publishers");
        assert_eq!(work.edition.year, Some(2004));
        assert!(work.entry.contains("9780881792065"));
    }

    #[test]
    fn a_book_without_an_author_gets_a_key_from_its_title() {
        let found = isbn("9780881792065").unwrap();
        let answer = r#"{"ISBN:1": {"title": "The three voices of poetry", "publish_date": ""}}"#;

        let work = found.read(answer).unwrap().unwrap();

        assert_eq!(work.key, "the-three-voices");
        assert_eq!(work.edition.year, None);
    }

    #[test]
    fn an_answer_without_a_book_is_no_work() {
        let found = isbn("9780881792065").unwrap();

        assert_eq!(found.read("{}"), Ok(None));
        assert!(found.read("<html>").is_err());
    }
}
