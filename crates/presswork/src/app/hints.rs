use std::path::Path;

use iced::Task;
use presswork_editor::{Hint, HintPart, VimMode};
use presswork_text::Position;
use presswork_typst::{Signature, SignatureParam};

use super::{App, Message};
use crate::assist;
use crate::number_links::{self, Card};

/// The list of completions shows all named parameters.
const MOST_PARAMETERS: usize = 8;

impl App {
    /// The text of the box for the number of a ticket or a task.
    pub(super) fn card_text(&self, number: i64, card: &Card) -> String {
        let today = jiff::ZonedDateTime::now().date();
        number_links::card_text(number, card, today, &self.localizer)
    }

    pub(super) fn request_hint(&self) -> Task<Message> {
        if self.edits_python() {
            return self.request_python_hint();
        }
        if !self.edits_typst() {
            return Task::none();
        }
        let Some(analysis) = self.assist_analysis() else {
            return Task::none();
        };
        let (text, map) = self.compile_text();
        let revision = self.editor.revision();
        let offset = self.cursor().offset();
        let file = self.active_file().map(Path::to_path_buf);
        Task::perform(
            assist::signature(analysis, file, text, map.to_compiled(offset)),
            move |signature| Message::HintFound {
                revision,
                offset,
                signature,
            },
        )
    }

    pub(super) fn show_hint(&mut self) -> Task<Message> {
        self.help.closed_hint = None;
        self.request_hint()
    }

    pub(super) fn hint_found(
        &mut self,
        revision: u64,
        offset: usize,
        signature: Option<Signature>,
    ) {
        let hint = signature.map(|signature| {
            let map = self.preview_map();
            let open = map.to_editor(signature.open, true);
            let start = map.to_editor(signature.argument, true);
            (open, hint(&signature, self.cursor(), Position::new(start)))
        });
        self.show_found_hint(revision, offset, hint);
    }

    /// Shows a hint with the position of the parenthesis of its call.
    pub(super) fn show_found_hint(
        &mut self,
        revision: u64,
        offset: usize,
        hint: Option<(usize, Hint)>,
    ) {
        if revision != self.editor.revision() || offset != self.cursor().offset() {
            return;
        }
        let writes = self
            .vim
            .as_ref()
            .is_none_or(|vim| vim.mode() == VimMode::Insert);
        let Some((open, hint)) = hint.filter(|_| writes) else {
            self.help.hint = None;
            self.help.closed_hint = None;
            return;
        };
        if self.help.closed_hint == Some(open) {
            return;
        }
        self.help.closed_hint = None;
        self.help.hint = Some((open, hint));
    }

    /// The hint stays closed until the cursor leaves the call.
    pub(super) fn close_hint(&mut self) {
        if let Some((open, _)) = self.help.hint.take() {
            self.help.closed_hint = Some(open);
        }
    }
}

fn hint(signature: &Signature, line: Position, start: Position) -> Hint {
    let shown = shown_params(signature.params.len(), signature.current, |index| {
        signature.params[index].positional
    });
    let words = shown.iter().map(|index| {
        let words = param_text(&signature.params[*index]);
        (words, signature.current == Some(*index))
    });
    let is_short = shown.len() < signature.params.len();
    let current = signature
        .current
        .and_then(|index| signature.params.get(index));
    Hint {
        line,
        start,
        parts: call_parts(&signature.name, words.collect(), is_short),
        values: current.and_then(|param| {
            let types = param.types.as_ref()?;
            Some(format!("{}: {types}", param.name))
        }),
        docs: current.and_then(|param| param.docs.clone()),
    }
}

/// The parts of a call from the words of its parameters. The current parameter has
/// `true`.
pub(super) fn call_parts(
    name: &str,
    mut words: Vec<(String, bool)>,
    is_short: bool,
) -> Vec<HintPart> {
    if is_short {
        words.push(("…".to_owned(), false));
    }
    let last = words.len().saturating_sub(1);
    let mut parts = vec![part(format!("{name}("), false)];
    parts.extend(
        words
            .into_iter()
            .enumerate()
            .map(|(index, (words, current))| {
                let sign = if index == last { "" } else { ", " };
                part(format!("{words}{sign}"), current)
            }),
    );
    parts.push(part(")".to_owned(), false));
    parts
}

fn part(text: String, current: bool) -> HintPart {
    HintPart { text, current }
}

fn param_text(param: &SignatureParam) -> String {
    match &param.default {
        _ if param.variadic => format!("..{}", param.name),
        _ if param.positional => param.name.clone(),
        Some(default) => format!("{}: {default}", param.name),
        None => format!("{}:", param.name),
    }
}

/// All parameters that a call needs, the current one, and as many others as there
/// is place for.
pub(super) fn shown_params(
    count: usize,
    current: Option<usize>,
    is_needed: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let is_needed = |index: usize| is_needed(index) || current == Some(index);
    let needed = (0..count).filter(|index| is_needed(*index)).count();
    let mut places = MOST_PARAMETERS.saturating_sub(needed);
    (0..count)
        .filter(|index| {
            is_needed(*index) || {
                let fits = places > 0;
                places = places.saturating_sub(1);
                fits
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use presswork_editor::CompletionEvent;

    use super::super::tests::{compiled_app, insert, move_to};
    use super::super::{Message, send};
    use super::*;
    use crate::testing::run_task;

    /// Types the words at the end and gives the app its hint.
    fn typed(text: &str, words: &str) -> App {
        let mut app = compiled_app(text);
        send(&mut app, move_to(text.len()));
        send(&mut app, insert(words));
        arrive(&mut app);
        app
    }

    fn arrive(app: &mut App) {
        for message in run_task(app.request_hint()) {
            send(app, message);
        }
    }

    fn words(app: &App) -> Option<String> {
        let (_, hint) = app.help.hint.as_ref()?;
        Some(hint.parts.iter().map(|part| part.text.as_str()).collect())
    }

    fn current(app: &App) -> Option<&str> {
        let (_, hint) = app.help.hint.as_ref()?;
        let part = hint.parts.iter().find(|part| part.current)?;
        Some(part.text.trim_end_matches([',', ' ']))
    }

    #[test]
    fn a_call_shows_its_function_and_the_current_parameter() {
        let app = typed("", "#figure(");

        assert_eq!(current(&app), Some("body"));
        let (_, hint) = app.help.hint.as_ref().unwrap();
        assert_eq!(hint.values.as_deref(), Some("body: content"));
        assert!(hint.docs.is_some());
        assert!(words(&app).unwrap().starts_with("figure(body, "));
        assert_eq!(hint.start, Position::new(8));
    }

    #[test]
    fn the_next_argument_marks_the_next_parameter() {
        let mut app = typed("", "#align(center");
        assert_eq!(current(&app), Some("alignment"));

        send(&mut app, insert(", "));
        arrive(&mut app);

        assert_eq!(current(&app), Some("body"));
    }

    #[test]
    fn a_function_with_many_parameters_shows_some_of_them() {
        let app = typed("", "#text(lang: ");

        assert_eq!(current(&app), Some("lang: \"en\""));
        let words = words(&app).unwrap();
        assert!(words.ends_with(", …)"), "{words}");
        assert!(words.len() < 200, "{words}");
    }

    #[test]
    fn the_hint_goes_away_at_the_end_of_the_call() {
        let mut app = typed("", "#v(1em");
        assert!(app.help.hint.is_some());

        send(&mut app, insert(")"));
        arrive(&mut app);

        assert_eq!(app.help.hint, None);
    }

    #[test]
    fn a_closed_hint_stays_closed_in_the_same_call() {
        let mut app = typed("", "#v(");
        send(&mut app, Message::Complete(CompletionEvent::Close));
        assert_eq!(app.help.hint, None);

        send(&mut app, insert("1"));
        arrive(&mut app);
        assert_eq!(app.help.hint, None);

        for message in run_task(app.update(Message::Complete(CompletionEvent::Hint))) {
            send(&mut app, message);
        }
        assert_eq!(current(&app), Some("amount"));
    }

    #[test]
    fn a_hint_for_other_text_is_dropped() {
        let mut app = compiled_app("");
        send(&mut app, insert("#v("));
        let messages = run_task(app.request_hint());
        send(&mut app, insert("1"));

        for message in messages {
            send(&mut app, message);
        }

        assert_eq!(app.help.hint, None);
    }
}
