use presswork_editor::Editor;
use presswork_typst::{Words, count_words};

use crate::i18n::{FluentArgs, Localizer};

#[derive(Debug, Default)]
pub(crate) struct WordCount {
    document: Option<Words>,
    selected: Option<usize>,
    seen: Option<(u64, u64)>,
}

impl WordCount {
    pub(crate) fn set_document(&mut self, words: Option<Words>) {
        self.document = words;
    }

    pub(crate) fn document(&self) -> Option<&Words> {
        self.document.as_ref()
    }

    pub(crate) fn refresh(&mut self, editor: &Editor) {
        let now = Some((editor.id(), editor.local_revision()));
        if self.seen == now {
            return;
        }
        self.seen = now;
        let document = editor.document();
        let counts: Vec<usize> = document
            .selection()
            .ranges()
            .iter()
            .filter(|range| !range.is_empty())
            .map(|range| count_words(&document.buffer().slice(range.start()..range.end())))
            .collect();
        self.selected = (!counts.is_empty()).then(|| counts.iter().sum());
    }

    pub(crate) fn text(&self, localizer: &Localizer) -> Option<String> {
        let words = self.document.as_ref()?.total();
        let Some(selected) = self.selected else {
            return Some(word_text(words, localizer));
        };
        let mut args = FluentArgs::new();
        args.set("words", grouped(words));
        args.set("selected", grouped(selected));
        Some(localizer.format("status-words-selected", &args))
    }
}

pub(crate) fn word_text(words: usize, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("count", words);
    args.set("words", grouped(words));
    localizer.format("status-words", &args)
}

fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use presswork_editor::Action;
    use presswork_text::{Position, SelectionRange};

    use super::*;

    #[test]
    fn long_numbers_have_groups_of_three_digits() {
        for (count, text) in [
            (0, "0"),
            (999, "999"),
            (1000, "1,000"),
            (1_234_567, "1,234,567"),
        ] {
            assert_eq!(grouped(count), text);
        }
    }

    #[test]
    fn the_count_shows_the_document_and_the_selection() {
        let localizer = Localizer::english();
        let mut editor = Editor::new("Good *paper* and ink.");
        let mut count = WordCount::default();
        count.refresh(&editor);
        assert_eq!(count.text(&localizer), None);

        let document = |before| {
            Some(Words {
                before,
                chapters: Vec::new(),
            })
        };
        count.set_document(document(1));
        assert_eq!(count.text(&localizer).as_deref(), Some("1 word"));
        count.set_document(document(1204));
        assert_eq!(count.text(&localizer).as_deref(), Some("1,204 words"));

        let range = SelectionRange::new(Position::new(0), Position::new(12));
        editor
            .perform(Action::Select(range), Instant::now())
            .unwrap();
        count.refresh(&editor);
        assert_eq!(count.text(&localizer).as_deref(), Some("2 of 1,204 words"));
    }
}
