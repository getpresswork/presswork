//! The facts about a package, the same for all kinds of packages.

use iced::Element;
use presswork_ui::page::{about, fact};
use presswork_ui::widget::text;

use crate::i18n::{FluentArgs, Localizer};

/// The name of a fact and its value.
pub(crate) type Fact = (String, String);

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 5] = [
    "packages-authors",
    "packages-license",
    "packages-compiler",
    "packages-compiler-version",
    "packages-versions",
];

/// The persons, the license, and the oldest Typst that a package works with.
pub(crate) fn of_package(
    authors: &[String],
    license: Option<&str>,
    compiler: Option<&str>,
    localizer: &Localizer,
) -> Vec<Fact> {
    let mut facts = Vec::new();
    if !authors.is_empty() {
        facts.push((localizer.text("packages-authors"), localizer.list(authors)));
    }
    if let Some(license) = license {
        facts.push((localizer.text("packages-license"), license.to_owned()));
    }
    if let Some(compiler) = compiler {
        let mut args = FluentArgs::new();
        args.set("version", compiler.to_owned());
        let version = localizer.format("packages-compiler-version", &args);
        facts.push((localizer.text("packages-compiler"), version));
    }
    facts
}

pub(crate) fn view<'a, Message: 'a>(facts: Vec<Fact>) -> Option<Element<'a, Message>> {
    if facts.is_empty() {
        return None;
    }
    let facts = facts
        .into_iter()
        .map(|(name, value)| fact(name, text(value)));
    Some(about(facts).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_shows_only_the_facts_that_it_has() {
        let localizer = Localizer::english();
        let authors = ["Ann Lee".to_owned(), "Bob Ito".to_owned()];

        let all = of_package(&authors, Some("MIT"), Some("0.13.1"), &localizer);
        let none = of_package(&[], None, None, &localizer);

        let all: Vec<(&str, &str)> = all
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        assert_eq!(
            all,
            [
                ("Authors", "Ann Lee and Bob Ito"),
                ("License", "MIT"),
                ("Typst", "0.13.1 or later"),
            ]
        );
        assert_eq!(none, []);
        assert!(view::<()>(none).is_none());
    }

    #[test]
    fn each_text_is_in_the_languages() {
        for localizer in [Localizer::english(), Localizer::spanish()] {
            for id in TEXT_IDS {
                assert_ne!(localizer.text(id), id);
            }
        }
    }
}
