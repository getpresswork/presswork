use jiff::Timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Level {
    Trace,
    Debug,
    #[default]
    Info,
    Warn,
    Error,
}

impl Level {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

impl From<tracing::Level> for Level {
    fn from(level: tracing::Level) -> Self {
        match level {
            tracing::Level::TRACE => Self::Trace,
            tracing::Level::DEBUG => Self::Debug,
            tracing::Level::INFO => Self::Info,
            tracing::Level::WARN => Self::Warn,
            _ => Self::Error,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogEntry {
    pub sequence: u64,
    pub time: Timestamp,
    pub level: Level,
    pub target: String,
    pub message: String,
    pub fields: Vec<(String, String)>,
    pub spans: Vec<String>,
    /// How many equal entries came directly before this one.
    pub repeats: usize,
}

impl LogEntry {
    #[must_use]
    pub fn times(&self) -> usize {
        self.repeats + 1
    }

    #[must_use]
    pub fn is_repeat_of(&self, earlier: &Self) -> bool {
        self.level == earlier.level
            && self.target == earlier.target
            && self.message == earlier.message
            && self.fields == earlier.fields
    }

    #[must_use]
    pub fn area(&self) -> &str {
        area_of(&self.target)
    }

    #[must_use]
    pub fn is_from_presswork(&self) -> bool {
        let krate = self.target.split("::").next().unwrap_or_default();
        krate == "presswork" || krate.starts_with("presswork_")
    }
}

#[must_use]
pub fn area_of(target: &str) -> &str {
    let krate = target.split_once("::").map_or(target, |(krate, _)| krate);
    match krate.strip_prefix("presswork_") {
        Some(area) => area,
        None if krate == "presswork" => "app",
        None => krate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_order_by_severity() {
        let levels = [
            Level::Trace,
            Level::Debug,
            Level::Info,
            Level::Warn,
            Level::Error,
        ];

        assert!(levels.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn level_names_are_the_tracing_names() {
        assert_eq!(Level::Warn.as_str(), "WARN");
        assert_eq!(Level::Error.as_str(), "ERROR");
    }

    #[test]
    fn level_comes_from_a_tracing_level() {
        assert_eq!(Level::from(tracing::Level::WARN), Level::Warn);
        assert_eq!(Level::from(tracing::Level::TRACE), Level::Trace);
    }

    #[test]
    fn area_of_a_presswork_crate_is_its_name_without_the_prefix() {
        assert_eq!(area_of("presswork_typst::world"), "typst");
    }

    #[test]
    fn area_of_the_application_crate_is_app() {
        assert_eq!(area_of("presswork::app"), "app");
        assert_eq!(area_of("presswork"), "app");
    }

    #[test]
    fn area_of_an_external_crate_is_the_crate_name() {
        assert_eq!(area_of("wgpu_core::device"), "wgpu_core");
    }

    #[test]
    fn only_the_entries_of_our_crates_are_from_presswork() {
        for (target, own) in [
            ("presswork::app", true),
            ("presswork_typst::world", true),
            ("wgpu_core::device", false),
            ("log", false),
        ] {
            let entry = LogEntry {
                target: target.to_owned(),
                ..LogEntry::default()
            };
            assert_eq!(entry.is_from_presswork(), own, "{target}");
        }
    }

    #[test]
    fn an_entry_repeats_an_entry_with_the_same_words_at_a_different_time() {
        let first = LogEntry {
            level: Level::Error,
            target: "loro_internal".to_owned(),
            message: "Cannot find id".to_owned(),
            fields: vec![("id".to_owned(), "44".to_owned())],
            ..LogEntry::default()
        };
        let later = LogEntry {
            sequence: 2,
            time: Timestamp::MAX,
            ..first.clone()
        };

        assert!(later.is_repeat_of(&first));
        for other in [
            LogEntry {
                level: Level::Warn,
                ..first.clone()
            },
            LogEntry {
                target: "loro".to_owned(),
                ..first.clone()
            },
            LogEntry {
                message: "Found id".to_owned(),
                ..first.clone()
            },
            LogEntry {
                fields: Vec::new(),
                ..first.clone()
            },
        ] {
            assert!(!other.is_repeat_of(&first), "{other:?}");
        }
    }

    #[test]
    fn entry_gives_the_area_of_its_target() {
        let entry = LogEntry {
            target: "presswork_sync::client".to_owned(),
            ..LogEntry::default()
        };

        assert_eq!(entry.area(), "sync");
    }
}
