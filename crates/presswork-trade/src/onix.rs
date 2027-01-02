//! Product data for shops and distributors: a message in ONIX for Books 3.0.
//!
//! The codes come from the code lists of `EDItEUR`, issue 75. A comment gives the number of the
//! list where the name in the program does not explain a code.

use jiff::Timestamp;
use jiff::civil::Date;

use crate::Isbn;

const NAMESPACE: &str = "http://ns.editeur.org/onix/3.0/reference";

/// The publisher that sends the message, and an address for questions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sender {
    pub name: String,
    pub email: String,
}

/// One form of a book, because a shop sells each form with its own ISBN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub isbn: Isbn,
    pub form: Form,
    pub title: String,
    pub subtitle: String,
    pub contributors: Vec<Contributor>,
    /// A language tag, for example `en` or `pt-BR`.
    pub language: String,
    pub pages: Option<usize>,
    pub size: Option<Size>,
    pub subjects: Subjects,
    pub description: String,
    pub publisher: String,
    pub published: PublicationDate,
    pub prices: Vec<Price>,
    /// The ISBNs of the other forms of the same book.
    pub other_forms: Vec<Isbn>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Paperback,
    Hardcover,
    Epub,
}

impl Form {
    fn is_printed(self) -> bool {
        self != Self::Epub
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contributor {
    pub name: String,
    pub role: Role,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Author,
    Editor,
    Translator,
    Illustrator,
    Photographer,
    Foreword,
    Introduction,
    Afterword,
}

impl Role {
    pub const ALL: [Self; 8] = [
        Self::Author,
        Self::Editor,
        Self::Translator,
        Self::Illustrator,
        Self::Photographer,
        Self::Foreword,
        Self::Introduction,
        Self::Afterword,
    ];

    /// The word for the role in a project file.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Author => "author",
            Self::Editor => "editor",
            Self::Translator => "translator",
            Self::Illustrator => "illustrator",
            Self::Photographer => "photographer",
            Self::Foreword => "foreword",
            Self::Introduction => "introduction",
            Self::Afterword => "afterword",
        }
    }

    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|role| role.word().eq_ignore_ascii_case(word.trim()))
    }

    /// List 17.
    fn code(self) -> &'static str {
        match self {
            Self::Author => "A01",
            Self::Editor => "B01",
            Self::Translator => "B06",
            Self::Illustrator => "A12",
            Self::Photographer => "A13",
            Self::Foreword => "A23",
            Self::Introduction => "A24",
            Self::Afterword => "A19",
        }
    }
}

/// The size of the closed book in millimeters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub height: u32,
    pub width: u32,
    pub thickness: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Subjects {
    /// Codes of Thema, the subject scheme for all countries. The first code is the main subject.
    pub thema: Vec<String>,
    /// Codes of BISAC, the subject scheme of the United States and Canada.
    pub bisac: Vec<String>,
    pub keywords: Vec<String>,
}

/// A Thema code has a letter first. A qualifier, for example for a place, has a digit first.
#[must_use]
pub fn is_thema(code: &str) -> bool {
    let mut characters = code.chars();
    let is_first = characters
        .next()
        .is_some_and(|first| first.is_ascii_uppercase() || matches!(first, '1'..='6'));
    is_first
        && characters.all(|character| {
            character.is_ascii_uppercase() || character.is_ascii_digit() || character == '-'
        })
}

/// A BISAC code has three letters and six digits, for example `LAN027000`.
#[must_use]
pub fn is_bisac(code: &str) -> bool {
    code.len() == 9
        && code
            .chars()
            .enumerate()
            .all(|(index, character)| match index {
                0..3 => character.is_ascii_uppercase(),
                _ => character.is_ascii_digit(),
            })
}

/// A year, a month, or a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicationDate(String);

impl PublicationDate {
    /// Reads `2027`, `2027-03`, or `2027-03-01`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let day = match text.len() {
            4 => format!("{text}-01-01"),
            7 => format!("{text}-01"),
            10 => text.to_owned(),
            _ => return None,
        };
        let is_date = day.parse::<Date>().is_ok() && !text.contains(['T', ' ']);
        is_date.then(|| Self(text.to_owned()))
    }

    /// A month or a year that is not at its end can still be in front of the publication.
    fn is_after(&self, today: Date) -> bool {
        let today = today.to_string();
        let same = today.get(..self.0.len()).unwrap_or(&today);
        self.0.as_str() > same || (self.0.len() < 10 && self.0 == same)
    }

    /// List 55.
    fn format_code(&self) -> &'static str {
        match self.0.len() {
            4 => "05",
            7 => "01",
            _ => "00",
        }
    }
}

/// A price for the reader, with its currency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Price {
    amount: String,
    currency: String,
}

impl Price {
    /// Reads an amount and a currency code of ISO 4217, for example `24.00 EUR` or `EUR 24`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let (Some(first), Some(second), None) = (words.next(), words.next(), words.next()) else {
            return None;
        };
        let (amount, currency) = if first.starts_with(|first: char| first.is_ascii_digit()) {
            (first, second)
        } else {
            (second, first)
        };
        let is_currency = currency.len() == 3
            && currency
                .chars()
                .all(|character| character.is_ascii_uppercase());
        Some(Self {
            amount: amount_of(amount)?,
            currency: is_currency.then(|| currency.to_owned())?,
        })
    }

    /// Prices in the United States and Canada are without the tax. In other countries, the price
    /// on the book contains it.
    fn type_code(&self) -> &'static str {
        match self.currency.as_str() {
            "USD" | "CAD" => "01",
            _ => "02",
        }
    }
}

impl std::fmt::Display for Price {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} {}", self.amount, self.currency)
    }
}

/// The amount with a point and two digits after it.
fn amount_of(text: &str) -> Option<String> {
    let text = text.replace(',', ".");
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    let is_number = |digits: &str| digits.chars().all(|digit| digit.is_ascii_digit());
    let is_amount = !whole.is_empty() && whole.len() <= 9 && part.len() <= 2;
    (is_amount && is_number(whole) && is_number(part)).then(|| format!("{whole}.{part:0<2}"))
}

/// The message for a shop or a distributor.
#[must_use]
pub fn message(sender: &Sender, products: &[Product], now: Timestamp, today: Date) -> String {
    let mut xml = Xml::default();
    xml.text
        .push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let open = format!("ONIXMessage release=\"3.0\" xmlns=\"{NAMESPACE}\"");
    xml.element(&open, |xml| {
        xml.element("Header", |xml| {
            xml.element("Sender", |xml| {
                xml.value("SenderName", &sender.name);
                xml.some("EmailAddress", &sender.email);
            });
            xml.value("SentDateTime", &now.strftime("%Y%m%dT%H%M%SZ").to_string());
        });
        for product in products {
            xml.element("Product", |xml| write_product(xml, product, today));
        }
    });
    xml.text
}

fn write_product(xml: &mut Xml, product: &Product, today: Date) {
    let is_new = product.published.is_after(today);
    // The reference must be the same in each message about this product.
    xml.value(
        "RecordReference",
        &format!("presswork.{}", product.isbn.digits()),
    );
    xml.value("NotificationType", if is_new { "02" } else { "03" });
    xml.value("RecordSourceType", "01");
    write_isbn(xml, &product.isbn);
    xml.element("DescriptiveDetail", |xml| write_description(xml, product));
    if !product.description.trim().is_empty() {
        xml.element("CollateralDetail", |xml| {
            xml.element("TextContent", |xml| {
                xml.value("TextType", "03");
                xml.value("ContentAudience", "00");
                xml.value("Text", &one_line(&product.description));
            });
        });
    }
    xml.element("PublishingDetail", |xml| {
        xml.element("Imprint", |xml| {
            xml.value("ImprintName", &product.publisher);
        });
        xml.element("Publisher", |xml| {
            xml.value("PublishingRole", "01");
            xml.value("PublisherName", &product.publisher);
        });
        xml.value("PublishingStatus", if is_new { "02" } else { "04" });
        xml.element("PublishingDate", |xml| {
            xml.value("PublishingDateRole", "01");
            let date = &product.published;
            let open = format!("Date dateformat=\"{}\"", date.format_code());
            xml.value(&open, &date.0.replace('-', ""));
        });
        xml.element("SalesRights", |xml| {
            xml.value("SalesRightsType", "01");
            xml.element("Territory", |xml| xml.value("RegionsIncluded", "WORLD"));
        });
    });
    if !product.other_forms.is_empty() {
        xml.element("RelatedMaterial", |xml| {
            for isbn in &product.other_forms {
                xml.element("RelatedProduct", |xml| {
                    xml.value("ProductRelationCode", "06");
                    write_isbn(xml, isbn);
                });
            }
        });
    }
    xml.element("ProductSupply", |xml| {
        xml.element("SupplyDetail", |xml| write_supply(xml, product, is_new));
    });
}

fn write_isbn(xml: &mut Xml, isbn: &Isbn) {
    xml.element("ProductIdentifier", |xml| {
        xml.value("ProductIDType", "15");
        xml.value("IDValue", isbn.digits());
    });
}

fn write_description(xml: &mut Xml, product: &Product) {
    xml.value("ProductComposition", "00");
    match product.form {
        Form::Paperback => xml.value("ProductForm", "BC"),
        Form::Hardcover => xml.value("ProductForm", "BB"),
        Form::Epub => {
            xml.value("ProductForm", "ED");
            xml.value("ProductFormDetail", "E101");
            xml.value("PrimaryContentType", "10");
        }
    }
    if let Some(size) = product.size.filter(|_| product.form.is_printed()) {
        let mut measure = |kind: &str, millimeters: u32| {
            xml.element("Measure", |xml| {
                xml.value("MeasureType", kind);
                xml.value("Measurement", &millimeters.to_string());
                xml.value("MeasureUnitCode", "mm");
            });
        };
        measure("01", size.height);
        measure("02", size.width);
        if let Some(thickness) = size.thickness {
            measure("03", thickness);
        }
    }
    xml.element("TitleDetail", |xml| {
        xml.value("TitleType", "01");
        xml.element("TitleElement", |xml| {
            xml.value("TitleElementLevel", "01");
            xml.value("TitleText", &product.title);
            xml.some("Subtitle", &product.subtitle);
        });
    });
    for (number, contributor) in (1_u32..).zip(&product.contributors) {
        xml.element("Contributor", |xml| {
            xml.value("SequenceNumber", &number.to_string());
            xml.value("ContributorRole", contributor.role.code());
            xml.value("PersonName", &contributor.name);
        });
    }
    if product.contributors.is_empty() {
        xml.empty("NoContributor");
    }
    if let Some(code) = language_code(&product.language) {
        xml.element("Language", |xml| {
            xml.value("LanguageRole", "01");
            xml.value("LanguageCode", code);
        });
    }
    if let Some(pages) = product.pages.filter(|_| product.form.is_printed()) {
        xml.element("Extent", |xml| {
            xml.value("ExtentType", "00");
            xml.value("ExtentValue", &pages.to_string());
            xml.value("ExtentUnit", "03");
        });
    }
    write_subjects(xml, &product.subjects);
    xml.element("Audience", |xml| {
        xml.value("AudienceCodeType", "01");
        xml.value("AudienceCodeValue", "01");
    });
}

/// List 27 has the schemes. The qualifiers of Thema have their own schemes, 94 to 99.
fn write_subjects(xml: &mut Xml, subjects: &Subjects) {
    let mut is_main = true;
    let codes = subjects
        .thema
        .iter()
        .map(|code| (thema_scheme(code), code))
        .chain(subjects.bisac.iter().map(|code| ("10", code)));
    let mut has_bisac = false;
    for (scheme, code) in codes {
        xml.element("Subject", |xml| {
            let is_first = match scheme {
                "93" => std::mem::take(&mut is_main),
                "10" => !std::mem::replace(&mut has_bisac, true),
                _ => false,
            };
            if is_first {
                xml.empty("MainSubject");
            }
            xml.value("SubjectSchemeIdentifier", scheme);
            xml.value("SubjectCode", code);
        });
    }
    if !subjects.keywords.is_empty() {
        xml.element("Subject", |xml| {
            xml.value("SubjectSchemeIdentifier", "20");
            xml.value("SubjectHeadingText", &subjects.keywords.join("; "));
        });
    }
}

fn thema_scheme(code: &str) -> &'static str {
    match code.chars().next() {
        Some('1') => "94",
        Some('2') => "95",
        Some('3') => "96",
        Some('4') => "97",
        Some('5') => "98",
        Some('6') => "99",
        _ => "93",
    }
}

fn write_supply(xml: &mut Xml, product: &Product, is_new: bool) {
    xml.element("Supplier", |xml| {
        xml.value("SupplierRole", "01");
        xml.value("SupplierName", &product.publisher);
    });
    xml.value("ProductAvailability", if is_new { "10" } else { "20" });
    if product.prices.is_empty() {
        // The price comes later.
        xml.value("UnpricedItemType", "02");
    }
    for price in &product.prices {
        xml.element("Price", |xml| {
            xml.value("PriceType", price.type_code());
            xml.value("PriceAmount", &price.amount);
            xml.value("CurrencyCode", &price.currency);
        });
    }
}

/// A shop shows this text as one paragraph.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn language_code(tag: &str) -> Option<&'static str> {
    let language = tag.split(['-', '_']).next()?;
    LANGUAGES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(language))
        .map(|(_, code)| *code)
}

/// Writes elements with two spaces for each level.
#[derive(Default)]
struct Xml {
    text: String,
    depth: usize,
}

impl Xml {
    fn element(&mut self, open: &str, content: impl FnOnce(&mut Self)) {
        self.line(&format!("<{open}>"));
        self.depth += 1;
        content(self);
        self.depth -= 1;
        self.line(&format!("</{}>", name_of(open)));
    }

    fn value(&mut self, open: &str, value: &str) {
        let value = escaped(&one_line(value));
        self.line(&format!("<{open}>{value}</{}>", name_of(open)));
    }

    fn some(&mut self, name: &str, value: &str) {
        if !value.trim().is_empty() {
            self.value(name, value);
        }
    }

    fn empty(&mut self, name: &str) {
        self.line(&format!("<{name}/>"));
    }

    fn line(&mut self, line: &str) {
        self.text.extend(std::iter::repeat_n("  ", self.depth));
        self.text.push_str(line);
        self.text.push('\n');
    }
}

fn name_of(open: &str) -> &str {
    open.split(' ').next().unwrap_or(open)
}

/// XML 1.0 has no form for most control characters, so they go away.
fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars().filter(|character| !character.is_control()) {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            character => escaped.push(character),
        }
    }
    escaped
}

/// The codes of ISO 639-1 with the bibliographic codes of ISO 639-2, which ONIX uses.
const LANGUAGES: [(&str, &str); 183] = [
    ("aa", "aar"),
    ("ab", "abk"),
    ("ae", "ave"),
    ("af", "afr"),
    ("ak", "aka"),
    ("am", "amh"),
    ("an", "arg"),
    ("ar", "ara"),
    ("as", "asm"),
    ("av", "ava"),
    ("ay", "aym"),
    ("az", "aze"),
    ("ba", "bak"),
    ("be", "bel"),
    ("bg", "bul"),
    ("bi", "bis"),
    ("bm", "bam"),
    ("bn", "ben"),
    ("bo", "tib"),
    ("br", "bre"),
    ("bs", "bos"),
    ("ca", "cat"),
    ("ce", "che"),
    ("ch", "cha"),
    ("co", "cos"),
    ("cr", "cre"),
    ("cs", "cze"),
    ("cu", "chu"),
    ("cv", "chv"),
    ("cy", "wel"),
    ("da", "dan"),
    ("de", "ger"),
    ("dv", "div"),
    ("dz", "dzo"),
    ("ee", "ewe"),
    ("el", "gre"),
    ("en", "eng"),
    ("eo", "epo"),
    ("es", "spa"),
    ("et", "est"),
    ("eu", "baq"),
    ("fa", "per"),
    ("ff", "ful"),
    ("fi", "fin"),
    ("fj", "fij"),
    ("fo", "fao"),
    ("fr", "fre"),
    ("fy", "fry"),
    ("ga", "gle"),
    ("gd", "gla"),
    ("gl", "glg"),
    ("gn", "grn"),
    ("gu", "guj"),
    ("gv", "glv"),
    ("ha", "hau"),
    ("he", "heb"),
    ("hi", "hin"),
    ("ho", "hmo"),
    ("hr", "hrv"),
    ("ht", "hat"),
    ("hu", "hun"),
    ("hy", "arm"),
    ("hz", "her"),
    ("ia", "ina"),
    ("id", "ind"),
    ("ie", "ile"),
    ("ig", "ibo"),
    ("ii", "iii"),
    ("ik", "ipk"),
    ("io", "ido"),
    ("is", "ice"),
    ("it", "ita"),
    ("iu", "iku"),
    ("ja", "jpn"),
    ("jv", "jav"),
    ("ka", "geo"),
    ("kg", "kon"),
    ("ki", "kik"),
    ("kj", "kua"),
    ("kk", "kaz"),
    ("kl", "kal"),
    ("km", "khm"),
    ("kn", "kan"),
    ("ko", "kor"),
    ("kr", "kau"),
    ("ks", "kas"),
    ("ku", "kur"),
    ("kv", "kom"),
    ("kw", "cor"),
    ("ky", "kir"),
    ("la", "lat"),
    ("lb", "ltz"),
    ("lg", "lug"),
    ("li", "lim"),
    ("ln", "lin"),
    ("lo", "lao"),
    ("lt", "lit"),
    ("lu", "lub"),
    ("lv", "lav"),
    ("mg", "mlg"),
    ("mh", "mah"),
    ("mi", "mao"),
    ("mk", "mac"),
    ("ml", "mal"),
    ("mn", "mon"),
    ("mr", "mar"),
    ("ms", "may"),
    ("mt", "mlt"),
    ("my", "bur"),
    ("na", "nau"),
    ("nb", "nob"),
    ("nd", "nde"),
    ("ne", "nep"),
    ("ng", "ndo"),
    ("nl", "dut"),
    ("nn", "nno"),
    ("no", "nor"),
    ("nr", "nbl"),
    ("nv", "nav"),
    ("ny", "nya"),
    ("oc", "oci"),
    ("oj", "oji"),
    ("om", "orm"),
    ("or", "ori"),
    ("os", "oss"),
    ("pa", "pan"),
    ("pi", "pli"),
    ("pl", "pol"),
    ("ps", "pus"),
    ("pt", "por"),
    ("qu", "que"),
    ("rm", "roh"),
    ("rn", "run"),
    ("ro", "rum"),
    ("ru", "rus"),
    ("rw", "kin"),
    ("sa", "san"),
    ("sc", "srd"),
    ("sd", "snd"),
    ("se", "sme"),
    ("sg", "sag"),
    ("si", "sin"),
    ("sk", "slo"),
    ("sl", "slv"),
    ("sm", "smo"),
    ("sn", "sna"),
    ("so", "som"),
    ("sq", "alb"),
    ("sr", "srp"),
    ("ss", "ssw"),
    ("st", "sot"),
    ("su", "sun"),
    ("sv", "swe"),
    ("sw", "swa"),
    ("ta", "tam"),
    ("te", "tel"),
    ("tg", "tgk"),
    ("th", "tha"),
    ("ti", "tir"),
    ("tk", "tuk"),
    ("tl", "tgl"),
    ("tn", "tsn"),
    ("to", "ton"),
    ("tr", "tur"),
    ("ts", "tso"),
    ("tt", "tat"),
    ("tw", "twi"),
    ("ty", "tah"),
    ("ug", "uig"),
    ("uk", "ukr"),
    ("ur", "urd"),
    ("uz", "uzb"),
    ("ve", "ven"),
    ("vi", "vie"),
    ("vo", "vol"),
    ("wa", "wln"),
    ("wo", "wol"),
    ("xh", "xho"),
    ("yi", "yid"),
    ("yo", "yor"),
    ("za", "zha"),
    ("zh", "chi"),
    ("zu", "zul"),
];

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const PRINT: &str = "978-0-306-40615-7";
    const EBOOK: &str = "978-3-16-148410-0";

    fn book() -> Product {
        Product {
            isbn: Isbn::parse(PRINT).unwrap(),
            form: Form::Paperback,
            title: "Ink & Paper".to_owned(),
            subtitle: "A handbook".to_owned(),
            contributors: vec![
                Contributor {
                    name: "Ann Field".to_owned(),
                    role: Role::Author,
                },
                Contributor {
                    name: "Bob Miles".to_owned(),
                    role: Role::Translator,
                },
            ],
            language: "en-GB".to_owned(),
            pages: Some(120),
            size: Some(Size {
                height: 210,
                width: 148,
                thickness: Some(9),
            }),
            subjects: Subjects {
                thema: vec!["KNTP1".to_owned(), "1DDU".to_owned()],
                bisac: vec!["LAN027000".to_owned()],
                keywords: vec!["Printing".to_owned(), "Paper".to_owned()],
            },
            description: "Which paper?\nWhich ink?".to_owned(),
            publisher: "Field Press".to_owned(),
            published: PublicationDate::parse("2027-05-14").unwrap(),
            prices: vec![
                Price::parse("24 EUR").unwrap(),
                Price::parse("USD 26.5").unwrap(),
            ],
            other_forms: vec![Isbn::parse(EBOOK).unwrap()],
        }
    }

    fn ebook() -> Product {
        Product {
            isbn: Isbn::parse(EBOOK).unwrap(),
            form: Form::Epub,
            subtitle: String::new(),
            contributors: Vec::new(),
            language: "x-unknown".to_owned(),
            subjects: Subjects::default(),
            description: " ".to_owned(),
            published: PublicationDate::parse("2026").unwrap(),
            prices: Vec::new(),
            other_forms: Vec::new(),
            ..book()
        }
    }

    fn written(products: &[Product], today: Date) -> String {
        let sender = Sender {
            name: "Field Press".to_owned(),
            email: "ann@fieldpress.example".to_owned(),
        };
        let now = "2026-12-30T09:05:00Z".parse().unwrap();
        message(&sender, products, now, today)
    }

    #[test]
    fn a_message_has_each_form_of_the_book() {
        let text = written(&[book(), ebook()], date(2026, 12, 30));

        assert_eq!(text, include_str!("../tests/book.xml"));
    }

    #[test]
    fn a_book_is_new_until_its_date() {
        let status = |published: &str, today: Date| {
            let product = Product {
                published: PublicationDate::parse(published).unwrap(),
                ..book()
            };
            let text = written(&[product], today);
            text.contains("<PublishingStatus>02</PublishingStatus>")
                && text.contains("<ProductAvailability>10</ProductAvailability>")
        };

        assert!(status("2027-05-14", date(2027, 5, 13)));
        assert!(!status("2027-05-14", date(2027, 5, 14)));
        assert!(status("2027-05", date(2027, 5, 31)));
        assert!(!status("2027-05", date(2027, 6, 1)));
        assert!(status("2027", date(2026, 12, 30)));
        assert!(!status("2026", date(2027, 1, 1)));
    }

    #[test]
    fn a_price_has_an_amount_and_a_currency() {
        let read = |text: &str| Price::parse(text).map(|price| price.to_string());

        assert_eq!(read("24 EUR").as_deref(), Some("24.00 EUR"));
        assert_eq!(read(" EUR  24,5 ").as_deref(), Some("24.50 EUR"));
        assert_eq!(read("0.99 USD").as_deref(), Some("0.99 USD"));
        for wrong in [
            "",
            "24",
            "EUR",
            "24 eur",
            "24.999 EUR",
            "-3 EUR",
            "1.000,00 EUR",
            "a EUR",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_date_can_be_a_year_a_month_or_a_day() {
        for text in ["2027", "2027-03", " 2027-03-31 "] {
            assert!(PublicationDate::parse(text).is_some(), "{text}");
        }
        for text in [
            "",
            "27",
            "2027-13",
            "2027-02-30",
            "2027-3-1",
            "20270301",
            "March",
        ] {
            assert!(PublicationDate::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn the_codes_of_the_subjects_have_a_form() {
        assert!(is_thema("KNTP1"));
        assert!(is_thema("1DDU-GB-E"));
        assert!(!is_thema("kntp"));
        assert!(!is_thema("7A"));
        assert!(!is_thema(""));
        assert!(is_bisac("LAN027000"));
        assert!(!is_bisac("LAN27000"));
        assert!(!is_bisac("lan027000"));
        assert!(!is_bisac("LAN02700é"));
    }

    #[test]
    fn each_role_has_a_word_and_its_own_code() {
        for role in Role::ALL {
            assert_eq!(Role::of_word(role.word()), Some(role));
        }
        let codes: std::collections::BTreeSet<_> = Role::ALL.map(Role::code).into();
        assert_eq!(codes.len(), Role::ALL.len());
        assert_eq!(Role::of_word(" Editor "), Some(Role::Editor));
        assert_eq!(Role::of_word("boss"), None);
    }

    #[test]
    fn a_language_tag_has_the_code_of_the_book_trade() {
        assert_eq!(language_code("de"), Some("ger"));
        assert_eq!(language_code("pt-BR"), Some("por"));
        assert_eq!(language_code("zz"), None);
    }

    #[test]
    fn a_text_does_not_break_the_file() {
        assert_eq!(
            escaped("a < b & \"c\" > d\u{b}"),
            "a &lt; b &amp; \"c\" &gt; d"
        );
    }
}
