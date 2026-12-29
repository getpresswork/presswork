pub(crate) use presswork_i18n::{FluentArgs, Localizer};
use presswork_i18n::{Language, Texts};

const TEXTS: Texts = Texts {
    english: include_str!("../locales/en-US/presswork-cli.ftl"),
    spanish: include_str!("../locales/es/presswork-cli.ftl"),
};

/// The messages in the language of the system.
pub(crate) fn of_system() -> Localizer {
    Localizer::new(Language::of_system(), TEXTS)
}

#[cfg(test)]
pub(crate) fn english() -> Localizer {
    Localizer::new(Language::English, TEXTS)
}

#[cfg(test)]
pub(crate) fn spanish() -> Localizer {
    Localizer::new(Language::Spanish, TEXTS)
}
