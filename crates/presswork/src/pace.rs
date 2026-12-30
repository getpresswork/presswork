//! The time limit of each action.
//!
//! The window cannot draw while the app handles an action. So each action must end within one
//! frame of the screen. A slower action needs an entry with a reason in `SLOWER`.

use std::collections::HashMap;
use std::fmt::{self, Debug, Write};
use std::time::Duration;

pub(crate) const FRAME: Duration = Duration::from_millis(16);
/// A person sees an answer within this time as immediate.
pub(crate) const ANSWER: Duration = Duration::from_millis(100);
const LEVELS: usize = 3;

struct Slower {
    action: &'static str,
    limit: Duration,
    reason: &'static str,
}

const SLOWER: [Slower; 1] = [Slower {
    action: "Live Received Subscribed",
    limit: ANSWER,
    reason: "the full text and the history of a file arrive when it opens",
}];

/// The name of an action: the variants at the start of its message, without the content.
pub(crate) fn name(message: &impl Debug) -> String {
    let mut name = Name::default();
    let _ = write!(name, "{message:?}");
    name.text.truncate(name.text.trim_end().len());
    name.text
}

pub(crate) fn limit(action: &str) -> Duration {
    slower(action).map_or(FRAME, |slower| slower.limit)
}

fn slower(action: &str) -> Option<&'static Slower> {
    SLOWER.iter().find(|slower| {
        action
            .strip_prefix(slower.action)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// Stops at the first character that is not a part of a name, so it never reads a long content.
#[derive(Default)]
struct Name {
    text: String,
    inside: bool,
    levels: usize,
}

impl Write for Name {
    fn write_str(&mut self, part: &str) -> fmt::Result {
        for letter in part.chars() {
            if letter.is_ascii_uppercase() || (self.inside && letter.is_ascii_alphanumeric()) {
                self.inside = true;
                self.text.push(letter);
            } else if letter == '(' && self.inside && self.levels + 1 < LEVELS {
                self.inside = false;
                self.levels += 1;
                self.text.push(' ');
            } else {
                return Err(fmt::Error);
            }
        }
        Ok(())
    }
}

/// Writes a line in the log for an action over its limit. The next line for the same action
/// comes only after it takes two times as long.
#[derive(Debug, Default)]
pub(crate) struct Watch {
    logged: HashMap<String, Duration>,
}

impl Watch {
    pub(crate) fn end(&mut self, action: String, time: Duration) {
        #[cfg(test)]
        record(&action, time);
        let limit = limit(&action);
        if self.is_news(&action, time, limit) {
            let reason = slower(&action).map(|slower| slower.reason);
            tracing::info!(
                action,
                milliseconds = time.as_millis(),
                limit = limit.as_millis(),
                reason,
                "An action took longer than its limit"
            );
            self.logged.insert(action, time);
        }
    }

    fn is_news(&self, action: &str, time: Duration, limit: Duration) -> bool {
        time > limit
            && self
                .logged
                .get(action)
                .is_none_or(|logged| time >= *logged * 2)
    }
}

/// Adds the time of an action to the file in `PRESSWORK_ACTION_TIMES`, for the CI job
/// Performance.
#[cfg(test)]
fn record(action: &str, time: Duration) {
    use std::fs::File;
    use std::io::Write as _;
    use std::sync::{LazyLock, Mutex};

    static FILE: LazyLock<Option<Mutex<File>>> = LazyLock::new(|| {
        let path = std::env::var_os("PRESSWORK_ACTION_TIMES")?;
        let file = File::options().create(true).append(true).open(path);
        Some(Mutex::new(file.unwrap()))
    });
    if let Some(file) = &*FILE {
        let line = format!(
            "{}\t{}\t{action}\n",
            time.as_micros(),
            limit(action).as_micros()
        );
        file.lock().unwrap().write_all(line.as_bytes()).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    #[expect(dead_code, reason = "only the Debug text uses the content")]
    enum Message {
        Save,
        Editor(Action),
        Open { path: &'static str },
        Loaded(Result<Vec<u8>, &'static str>),
    }

    #[derive(Debug)]
    #[expect(dead_code, reason = "only the Debug text uses the content")]
    enum Action {
        Insert(&'static str),
        Scroll(f32),
        Menu(Option<Item>),
    }

    #[derive(Debug)]
    #[expect(dead_code, reason = "only the Debug text uses the content")]
    enum Item {
        Copy(u8),
    }

    #[test]
    fn the_name_of_an_action_has_no_content() {
        for (message, expected) in [
            (Message::Save, "Save"),
            (Message::Editor(Action::Insert("Secret")), "Editor Insert"),
            (Message::Editor(Action::Scroll(-1.5)), "Editor Scroll"),
            (
                Message::Editor(Action::Menu(Some(Item::Copy(1)))),
                "Editor Menu Some",
            ),
            (Message::Open { path: "Secret" }, "Open"),
            (Message::Loaded(Ok(vec![1])), "Loaded Ok"),
            (Message::Loaded(Err("Secret")), "Loaded Err"),
        ] {
            assert_eq!(name(&message), expected);
        }
    }

    #[test]
    fn an_action_without_an_entry_has_the_limit_of_one_frame() {
        assert_eq!(limit("Editor Insert"), FRAME);
    }

    #[test]
    fn each_slower_action_has_a_reason_and_a_limit_over_one_frame() {
        for slower in &SLOWER {
            assert!(!slower.reason.is_empty(), "{}", slower.action);
            assert!(slower.limit > FRAME, "{}", slower.action);
            assert_eq!(limit(slower.action), slower.limit);
        }
    }

    #[test]
    fn the_log_gets_a_slow_action_again_only_when_it_takes_two_times_as_long() {
        let mut watch = Watch::default();
        let milliseconds = Duration::from_millis;
        assert!(!watch.is_news("Save", FRAME, FRAME));
        assert!(watch.is_news("Save", milliseconds(20), FRAME));

        watch.end("Save".to_owned(), milliseconds(20));

        assert!(!watch.is_news("Save", milliseconds(39), FRAME));
        assert!(watch.is_news("Save", milliseconds(40), FRAME));
        assert!(watch.is_news("Undo", milliseconds(20), FRAME));
    }
}
