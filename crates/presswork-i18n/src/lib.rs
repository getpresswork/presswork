//! The languages of Presswork.
//!
//! Each program has its own messages in [Fluent] files. This crate loads them, and it writes
//! dates, numbers, and lists in the form of the language.
//!
//! [Fluent]: https://projectfluent.org

pub mod dates;
mod fold;
pub mod numbers;
mod region;

use std::rc::Rc;

pub use fluent_bundle::FluentArgs;
use fluent_bundle::{FluentBundle, FluentResource, FluentValue};
pub use fold::fold;
pub use region::Region;
use unic_langid::{LanguageIdentifier, langid};

const FORMATS: Texts = Texts {
    english: include_str!("../locales/en-US/formats.ftl"),
    spanish: include_str!("../locales/es/formats.ftl"),
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    English,
    Spanish,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Spanish];

    /// The first language of the system that Presswork has.
    #[must_use]
    pub fn of_system() -> Self {
        Self::first_of(sys_locale::get_locales())
    }

    fn first_of(tags: impl IntoIterator<Item = String>) -> Self {
        tags.into_iter()
            .find_map(|tag| match tag.split(['-', '_']).next()? {
                "en" => Some(Self::English),
                "es" => Some(Self::Spanish),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The tag of the language, for example `en-US`.
    #[must_use]
    pub fn tag(self) -> String {
        self.id().to_string()
    }

    fn id(self) -> LanguageIdentifier {
        match self {
            Self::English => langid!("en-US"),
            Self::Spanish => langid!("es"),
        }
    }
}

/// The messages of one program in each language.
#[derive(Debug, Clone, Copy)]
pub struct Texts {
    pub english: &'static str,
    pub spanish: &'static str,
}

impl Texts {
    fn of(self, language: Language) -> &'static str {
        match language {
            Language::English => self.english,
            Language::Spanish => self.spanish,
        }
    }
}

type Bundle = Rc<FluentBundle<FluentResource>>;

/// The names of the values that are quantities. A message writes a large quantity with the
/// mark of the language between the thousands. The number of a page, a line, or a ticket is
/// not a quantity.
const QUANTITIES: [&str; 32] = [
    "added",
    "all",
    "characters",
    "count",
    "current",
    "done",
    "failed",
    "files",
    "found",
    "left",
    "limit",
    "members",
    "milliseconds",
    "more",
    "most",
    "now",
    "organizations",
    "packages",
    "pages",
    "places",
    "problems",
    "projects",
    "recorded",
    "removed",
    "selected",
    "shown",
    "skipped",
    "tables",
    "total",
    "used",
    "versions",
    "words",
];
/// A number below this one has no mark in any language.
const MARKED_DIGITS: usize = 4;

#[derive(Clone)]
pub struct Localizer {
    language: Language,
    region: Region,
    bundle: Bundle,
    /// Has the text for a message that the language does not have.
    english: Option<Bundle>,
}

impl Localizer {
    #[must_use]
    pub fn new(language: Language, texts: Texts) -> Self {
        Self {
            language,
            region: Region::of_language(language),
            bundle: bundle(language, texts),
            english: (language != Language::English).then(|| bundle(Language::English, texts)),
        }
    }

    /// Writes dates and times as this country does. Without a country, nothing changes.
    #[must_use]
    pub fn in_region(mut self, region: Option<Region>) -> Self {
        self.region = region.unwrap_or(self.region);
        self
    }

    #[must_use]
    pub fn language(&self) -> Language {
        self.language
    }

    #[must_use]
    pub fn region(&self) -> Region {
        self.region
    }

    #[must_use]
    pub fn text(&self, id: &str) -> String {
        self.message(id, None)
    }

    #[must_use]
    pub fn format(&self, id: &str, args: &FluentArgs<'_>) -> String {
        self.message(id, Some(args))
    }

    fn message(&self, id: &str, args: Option<&FluentArgs<'_>>) -> String {
        let marked = args.and_then(|args| self.with_marks(args));
        let args = marked.as_ref().or(args);
        std::iter::once(&self.bundle)
            .chain(&self.english)
            .find_map(|bundle| {
                let pattern = bundle.get_message(id)?.value()?;
                let mut errors = Vec::new();
                let text = bundle.format_pattern(pattern, args, &mut errors);
                Some(text.into_owned())
            })
            .unwrap_or_else(|| id.to_owned())
    }

    /// Gives the values again, with each large quantity as a text with marks. A large quantity
    /// has the plural form `other` in English and in Spanish, and a text selects this form.
    fn with_marks(&self, args: &FluentArgs<'_>) -> Option<FluentArgs<'static>> {
        let digits = |name: &str, value: &FluentValue<'_>| {
            let FluentValue::Number(number) = value else {
                return None;
            };
            let digits = number.as_string();
            let is_large = digits.len() >= MARKED_DIGITS
                && digits.bytes().all(|digit| digit.is_ascii_digit())
                && QUANTITIES.contains(&name);
            is_large.then(|| digits.into_owned())
        };
        if !args
            .iter()
            .any(|(name, value)| digits(name, value).is_some())
        {
            return None;
        }
        let mut marked = FluentArgs::new();
        for (name, value) in args.iter() {
            match digits(name, value) {
                Some(digits) => marked.set(name.to_owned(), numbers::marked(self, &digits)),
                None => marked.set(name.to_owned(), value.into_owned()),
            }
        }
        Some(marked)
    }

    /// Writes "a, b and c".
    #[must_use]
    pub fn list(&self, items: &[String]) -> String {
        let Some((last, others)) = items.split_last().filter(|(_, others)| !others.is_empty())
        else {
            return items.concat();
        };
        let mut args = FluentArgs::new();
        args.set("items", others.join(", "));
        args.set("last", last.as_str());
        let id = if starts_with_i(last) {
            "list-and-before-i"
        } else {
            "list-and"
        };
        self.format(id, &args)
    }
}

/// In Spanish, "y" changes to "e" before the sound of an "i", but not before "hie" and "hia".
fn starts_with_i(word: &str) -> bool {
    let word = fold(word);
    let sound = word.strip_prefix('h').unwrap_or(&word);
    let is_glide = word.starts_with('h') && (sound.starts_with("ie") || sound.starts_with("ia"));
    sound.starts_with('i') && !is_glide
}

fn bundle(language: Language, texts: Texts) -> Bundle {
    let mut bundle = FluentBundle::new(vec![language.id()]);
    bundle.set_use_isolating(false);
    for messages in [FORMATS.of(language), texts.of(language)] {
        let resource =
            FluentResource::try_new(messages.to_owned()).unwrap_or_else(|(partial, _)| partial);
        bundle.add_resource_overriding(resource);
    }
    Rc::new(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXTS: Texts = Texts {
        english: "hello = Hello, { $name }\nonly-english = Not translated\n\
                  faults = { $count ->\n    [one] 1 fault\n   *[other] { $count } faults\n}\n\
                  place = Page { $page } of { $pages }\n",
        spanish: "hello = Hola, { $name }\n\
                  faults = { $count ->\n    [one] 1 error\n   *[other] { $count } errores\n}\n",
    };

    fn faults(language: Language, count: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("count", count);
        Localizer::new(language, TEXTS).format("faults", &args)
    }

    #[test]
    fn a_large_quantity_in_a_message_has_the_marks_of_the_language() {
        assert_eq!(faults(Language::English, 1), "1 fault");
        assert_eq!(faults(Language::English, 999), "999 faults");
        assert_eq!(faults(Language::English, 3965), "3,965 faults");
        assert_eq!(faults(Language::Spanish, 3965), "3965 errores");
        assert_eq!(faults(Language::Spanish, 13_965), "13\u{a0}965 errores");
    }

    #[test]
    fn the_number_of_a_page_has_no_mark() {
        let mut args = FluentArgs::new();
        args.set("page", 1070);
        args.set("pages", 1204);

        let place = Localizer::new(Language::English, TEXTS).format("place", &args);

        assert_eq!(place, "Page 1070 of 1,204");
    }

    fn first_of(tags: &[&str]) -> Language {
        Language::first_of(tags.iter().map(|tag| (*tag).to_owned()))
    }

    #[test]
    fn the_first_language_of_the_system_that_presswork_has_wins() {
        assert_eq!(first_of(&["fr-FR", "es-MX", "en-US"]), Language::Spanish);
        assert_eq!(first_of(&["en", "es"]), Language::English);
        assert_eq!(first_of(&["es_419"]), Language::Spanish);
    }

    #[test]
    fn a_system_without_a_known_language_gets_english() {
        assert_eq!(first_of(&[]), Language::English);
        assert_eq!(first_of(&["C", "de-DE", "est"]), Language::English);
    }

    #[test]
    fn a_message_has_the_text_of_the_language_and_its_arguments() {
        let mut args = FluentArgs::new();
        args.set("name", "Ann");

        let words = |language| Localizer::new(language, TEXTS).format("hello", &args);

        assert_eq!(words(Language::English), "Hello, Ann");
        assert_eq!(words(Language::Spanish), "Hola, Ann");
    }

    #[test]
    fn a_message_without_a_translation_is_in_english() {
        let localizer = Localizer::new(Language::Spanish, TEXTS);

        assert_eq!(localizer.text("only-english"), "Not translated");
    }

    #[test]
    fn an_unknown_message_shows_its_id() {
        let localizer = Localizer::new(Language::Spanish, TEXTS);

        assert_eq!(localizer.text("no-such-message"), "no-such-message");
    }

    #[test]
    fn a_language_has_a_tag() {
        assert_eq!(Language::English.tag(), "en-US");
        assert_eq!(Language::Spanish.tag(), "es");
    }

    fn list(language: Language, items: &[&str]) -> String {
        let items: Vec<String> = items.iter().map(|item| (*item).to_owned()).collect();
        Localizer::new(language, TEXTS).list(&items)
    }

    #[test]
    fn a_list_has_a_word_before_its_last_item() {
        assert_eq!(list(Language::English, &["a", "b", "c"]), "a, b and c");
        assert_eq!(list(Language::Spanish, &["a", "b", "c"]), "a, b y c");
        assert_eq!(list(Language::English, &["a"]), "a");
        assert_eq!(list(Language::English, &[]), "");
    }

    #[test]
    fn the_spanish_and_changes_before_the_sound_of_an_i() {
        for (last, words) in [
            ("índice.typ", "main.typ e índice.typ"),
            ("Historia", "main.typ e Historia"),
            ("hierro.typ", "main.typ y hierro.typ"),
            ("notas.typ", "main.typ y notas.typ"),
        ] {
            assert_eq!(list(Language::Spanish, &["main.typ", last]), words);
        }
    }
}
