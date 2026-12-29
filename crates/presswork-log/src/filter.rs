use crate::{Level, LogEntry};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogFilter {
    /// The only level that agrees with the filter. `None` stands for all levels.
    pub level: Option<Level>,
    pub text: String,
}

impl LogFilter {
    #[must_use]
    pub fn matches(&self, entry: &LogEntry) -> bool {
        self.level.is_none_or(|level| entry.level == level) && self.matches_text(entry)
    }

    fn matches_text(&self, entry: &LogEntry) -> bool {
        let needle = self.text.trim().to_lowercase();
        if needle.is_empty() {
            return true;
        }
        let contains = |haystack: &str| haystack.to_lowercase().contains(&needle);
        contains(&entry.message)
            || contains(&entry.target)
            || entry
                .fields
                .iter()
                .any(|(name, value)| contains(name) || contains(value))
            || entry.spans.iter().any(|span| contains(span))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(level: Level, message: &str) -> LogEntry {
        LogEntry {
            level,
            message: message.to_owned(),
            target: "presswork_typst::world".to_owned(),
            ..LogEntry::default()
        }
    }

    fn text(text: &str) -> LogFilter {
        LogFilter {
            text: text.to_owned(),
            ..LogFilter::default()
        }
    }

    const LEVELS: [Level; 5] = [
        Level::Trace,
        Level::Debug,
        Level::Info,
        Level::Warn,
        Level::Error,
    ];

    #[test]
    fn the_default_filter_shows_the_entries_of_all_levels() {
        let filter = LogFilter::default();

        assert!(
            LEVELS
                .iter()
                .all(|level| filter.matches(&entry(*level, "a")))
        );
    }

    #[test]
    fn a_level_shows_only_the_entries_of_this_level() {
        for level in [Level::Warn, Level::Error] {
            let filter = LogFilter {
                level: Some(level),
                ..LogFilter::default()
            };

            let shown = LEVELS.map(|other| filter.matches(&entry(other, "a")));

            assert_eq!(shown, LEVELS.map(|other| other == level));
        }
    }

    #[test]
    fn text_finds_words_in_the_message_without_case() {
        let filter = text("COMPILED");

        assert!(filter.matches(&entry(Level::Info, "Project compiled")));
        assert!(!filter.matches(&entry(Level::Info, "Project opened")));
    }

    #[test]
    fn text_finds_words_in_the_area_the_fields_and_the_spans() {
        let mut entry = entry(Level::Info, "done");
        entry.fields = vec![("project".to_owned(), "Long Night".to_owned())];
        entry.spans = vec!["export".to_owned()];

        for words in ["typst", "long night", "export"] {
            assert!(text(words).matches(&entry), "{words} is not found");
        }
    }
}
