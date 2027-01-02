use std::ops::Deref;

use presswork_i18n::Texts;
pub(crate) use presswork_i18n::{FluentArgs, Language, Region};

const TEXTS: Texts = Texts {
    english: include_str!("../locales/en-US/presswork.ftl"),
    spanish: include_str!("../locales/es/presswork.ftl"),
};

/// The messages of the application.
#[derive(Clone)]
pub(crate) struct Localizer(presswork_i18n::Localizer);

impl Localizer {
    pub(crate) fn new(language: Language) -> Self {
        Self(presswork_i18n::Localizer::new(language, TEXTS))
    }

    pub(crate) fn in_region(self, region: Option<Region>) -> Self {
        Self(self.0.in_region(region))
    }

    pub(crate) fn english() -> Self {
        Self::new(Language::English)
    }

    #[cfg(test)]
    pub(crate) fn spanish() -> Self {
        Self::new(Language::Spanish)
    }
}

impl Deref for Localizer {
    type Target = presswork_i18n::Localizer;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_count_of_one_sentence_has_the_marks_of_the_language() {
        let mut args = presswork_i18n::FluentArgs::new();
        args.set("added", 1200);
        args.set("removed", 1200);

        let counts = Localizer::english().format("history-counts", &args);

        assert_eq!(counts, "1,200 lines added, 1,200 lines removed");
    }

    #[test]
    fn a_long_time_for_the_pages_has_the_mark_of_the_language() {
        let mut args = presswork_i18n::FluentArgs::new();
        args.set("milliseconds", 4792);

        let time = Localizer::english().format("status-compiled", &args);

        assert_eq!(time, "Compiled in 4,792 ms");
    }

    /// A time in Spanish can end with a period, for example "2:50 p. m.".
    #[test]
    fn no_spanish_sentence_ends_with_a_time() {
        let faults: Vec<&str> = TEXTS
            .spanish
            .lines()
            .filter(|line| line.contains("{ $time }."))
            .collect();

        assert!(faults.is_empty(), "{faults:?}");
    }

    #[test]
    fn text_gives_the_english_message() {
        assert_eq!(Localizer::english().text("app-title"), "Presswork");
    }

    #[test]
    fn format_puts_the_arguments_into_the_message() {
        let mut args = FluentArgs::new();
        args.set("line", 3);
        args.set("column", 14);

        assert_eq!(
            Localizer::english().format("status-position", &args),
            "Line 3, column 14"
        );
    }

    #[test]
    fn a_language_has_its_own_messages() {
        assert_eq!(
            Localizer::new(Language::Spanish).text("settings-dark"),
            "Oscuro"
        );
        assert_eq!(Localizer::english().text("settings-dark"), "Dark");
    }
}
