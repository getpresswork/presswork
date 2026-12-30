//! What is new in each version, in the words of a person. `news/` has one file for each
//! language, and the website shows the same news.

use std::sync::LazyLock;

use jiff::civil::Date;
use presswork_i18n::Language;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct Release {
    pub(crate) version: String,
    pub(crate) date: Date,
    pub(crate) news: Vec<News>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct News {
    pub(crate) title: String,
    pub(crate) text: String,
}

#[derive(Debug, Default, Deserialize)]
struct Releases {
    release: Vec<Release>,
}

/// The versions with their news, the newest first.
pub(crate) fn releases(language: Language) -> &'static [Release] {
    static ENGLISH: LazyLock<Releases> = LazyLock::new(|| read(include_str!("../news/en-US.toml")));
    static SPANISH: LazyLock<Releases> = LazyLock::new(|| read(include_str!("../news/es.toml")));

    match language {
        Language::English => &ENGLISH.release,
        Language::Spanish => &SPANISH.release,
    }
}

fn read(text: &str) -> Releases {
    toml::from_str(text).unwrap_or_else(|error| {
        tracing::error!(%error, "The news did not load");
        Releases::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_language_has_the_same_news() {
        let shape = |language| {
            releases(language)
                .iter()
                .map(|release| (release.version.as_str(), release.date, release.news.len()))
                .collect::<Vec<_>>()
        };

        assert_eq!(shape(Language::English), shape(Language::Spanish));
    }

    #[test]
    fn this_version_has_news() {
        let version = env!("CARGO_PKG_VERSION");
        let known: Vec<&str> = releases(Language::English)
            .iter()
            .map(|release| release.version.as_str())
            .collect();

        assert!(known.contains(&version), "{version} is not in {known:?}");
    }

    #[test]
    fn the_newest_version_is_first() {
        let dates: Vec<Date> = releases(Language::English)
            .iter()
            .map(|release| release.date)
            .collect();

        assert!(
            dates.is_sorted_by(|newer, older| newer >= older),
            "{dates:?}"
        );
    }
}
