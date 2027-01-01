//! The facts about a package, the same for all kinds of packages.

use iced::Element;
use iced::widget::button;
use presswork_ui::page::{about, fact};
use presswork_ui::style;
use presswork_ui::widget::text;

use crate::i18n::{FluentArgs, Localizer};

/// The name of a fact and its value.
pub(crate) type Fact = (String, String);

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 6] = [
    "packages-authors",
    "packages-license",
    "packages-compiler",
    "packages-compiler-version",
    "packages-versions",
    "packages-repository",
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

/// The web page of a package. A click opens it.
pub(crate) fn repository<'a, Message: Clone + 'a>(
    address: &str,
    open: Message,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let link = button(text(short(address)))
        .padding(0)
        .style(style::link)
        .on_press(open);
    fact(localizer.text("packages-repository"), link)
}

/// An address as a person reads it, such as `github.com/ann/sketch`.
fn short(address: &str) -> String {
    let address = address
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .trim_end_matches('/');
    address.trim_end_matches(".git").to_owned()
}

/// The facts with their names. The last line can be the web page of the package.
pub(crate) fn view<'a, Message: 'a>(
    facts: Vec<Fact>,
    repository: Option<Element<'a, Message>>,
) -> Option<Element<'a, Message>> {
    if facts.is_empty() && repository.is_none() {
        return None;
    }
    let facts = facts
        .into_iter()
        .map(|(name, value)| fact(name, text(value)));
    Some(about(facts.chain(repository)).into())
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
        assert!(view::<()>(none, None).is_none());
    }

    #[test]
    fn an_address_shows_without_its_technical_parts() {
        let shown = [
            "https://github.com/ann/sketch.git",
            "https://www.example.org/sketch/",
            "http://example.org",
        ]
        .map(short);

        assert_eq!(
            shown,
            ["github.com/ann/sketch", "example.org/sketch", "example.org"]
        );
    }

    #[test]
    fn a_click_on_the_repository_opens_its_page() {
        let localizer = Localizer::english();
        let page = repository("https://github.com/ann/sketch", "open", &localizer);
        let mut ui = iced_test::simulator(view(Vec::new(), Some(page)).unwrap());

        ui.click("github.com/ann/sketch").unwrap();

        let messages: Vec<&str> = ui.into_messages().collect();
        assert_eq!(messages, ["open"]);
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
