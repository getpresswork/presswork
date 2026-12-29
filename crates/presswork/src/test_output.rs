use std::time::Instant;

use iced::Element;
use presswork_editor::{Action, Editor, Language};
use presswork_text::{ChangeSet, Edit, Position};
use presswork_ui::color::Colors;

const MOST_LINES: usize = 5_000;

/// What the last run of the Python tests printed. It is an editor, so a long output is
/// fast and a person can select a part of it. But the text does not change.
#[derive(Debug)]
pub(crate) struct TestOutput {
    editor: Editor,
    /// Whether the view goes to each new line.
    follows: bool,
    /// The number of the last request to scroll, and its line.
    place: (u64, usize),
    /// The first line in view when the view was at the end.
    lowest: usize,
}

impl Default for TestOutput {
    fn default() -> Self {
        Self {
            editor: Editor::new(""),
            follows: true,
            place: (0, 0),
            lowest: 0,
        }
    }
}

impl TestOutput {
    pub(crate) fn clear(&mut self) {
        *self = Self {
            place: self.place,
            ..Self::default()
        };
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.editor.document().buffer().is_empty()
    }

    /// Adds complete lines. The first lines go if there are too many.
    pub(crate) fn add(&mut self, lines: &str) {
        let buffer = self.editor.document().buffer();
        let end = Position::new(buffer.len());
        let new = lines.lines().count();
        let skipped = new.saturating_sub(MOST_LINES);
        let lines: String = lines.split_inclusive('\n').skip(skipped).collect();
        // The last line of the buffer is the empty one after the last line break.
        let known = buffer.line_count() - 1;
        let removed = (known + new - skipped).saturating_sub(MOST_LINES);
        let start = buffer.line_start(removed);
        let edits = [
            (removed > 0).then(|| Edit::delete(Position::default()..start)),
            Some(Edit::insert(end, lines)),
        ];
        let changed = ChangeSet::new(buffer.len(), edits.into_iter().flatten())
            .and_then(|changes| self.editor.apply_remote(&changes, None));
        if let Err(error) = changed {
            tracing::warn!(%error, "The output of the tests was not added");
        }
        if self.follows {
            self.scroll_to(self.editor.document().buffer().line_count());
        }
    }

    fn scroll_to(&mut self, line: usize) {
        let last = self.editor.document().buffer().line_count() - 1;
        self.place = (self.place.0 + 1, line.min(last));
    }

    /// The view has a new first line. If a person scrolls up, the view stays there, until
    /// they scroll back to the end.
    pub(crate) fn scrolled(&mut self, top: usize) {
        self.follows = top >= self.lowest;
        if self.follows {
            self.lowest = top;
        }
    }

    /// Shows the part of the output about one test. Pytest writes the name of the test
    /// between low lines above it.
    pub(crate) fn show(&mut self, id: &str) {
        let name = id
            .split_once("::")
            .map_or_else(|| id.to_owned(), |(_, name)| name.replace("::", "."));
        let buffer = self.editor.document().buffer();
        let line = (0..buffer.line_count()).rev().find(|line| {
            buffer.line(*line).is_some_and(|line| {
                line.starts_with('_') && line.trim_matches(['_', ' ', '\n']).ends_with(&name)
            })
        });
        if let Some(line) = line {
            self.follows = false;
            self.lowest = usize::MAX;
            self.scroll_to(line);
        }
    }

    pub(crate) fn update(&mut self, action: Action) {
        if !action.changes_text()
            && let Err(error) = self.editor.perform(action, Instant::now())
        {
            tracing::warn!(%error, "The selection in the output of the tests did not change");
        }
    }

    /// The selection for the clipboard. Without a selection, it is all of the output.
    pub(crate) fn copied(&self) -> Option<String> {
        let selected = self.editor.selected_text();
        let words = if selected.is_empty() {
            self.editor.document().buffer().to_string()
        } else {
            selected
        };
        (!words.is_empty()).then_some(words)
    }

    pub(crate) fn view<'a, Message: 'a>(
        &'a self,
        colors: &'a Colors,
        on_action: impl Fn(Action) -> Message + 'a,
        on_scroll: impl Fn(usize) -> Message + 'a,
    ) -> Element<'a, Message> {
        presswork_editor::view(&self.editor, colors, on_action)
            .language(Some(Language::Plain))
            .without_line_numbers()
            .on_view(on_scroll)
            .scroll_to(Some(self.place))
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(lines: &str) -> TestOutput {
        let mut output = TestOutput::default();
        output.add(lines);
        output
    }

    fn numbers(range: std::ops::Range<usize>) -> String {
        let lines: Vec<String> = range.map(|number| number.to_string()).collect();
        lines.join("\n") + "\n"
    }

    #[test]
    fn the_output_keeps_only_its_last_lines() {
        let mut one_by_one = output(&numbers(0..MOST_LINES));
        one_by_one.add("a\nb\n");
        let at_once = output(&(numbers(0..MOST_LINES) + "a\nb\n"));

        let expected = numbers(2..MOST_LINES) + "a\nb\n";
        assert_eq!(one_by_one.copied(), Some(expected.clone()));
        assert_eq!(at_once.copied(), Some(expected));
    }

    #[test]
    fn the_view_follows_the_output_until_a_person_scrolls_up() {
        let mut output = output(&numbers(0..100));
        assert_eq!(output.place, (1, 100));
        output.scrolled(80);

        output.scrolled(40);
        output.add("a\n");
        assert_eq!(output.place, (1, 100));

        output.scrolled(80);
        output.add("b\n");
        assert_eq!(output.place, (2, 102));
    }

    #[test]
    fn the_view_goes_to_the_part_about_a_test() {
        let mut output = output(
            "tests/test_a.py::TestInk::test_ink PASSED\n\
             _____ TestInk.test_ink _____\nassert 1 == 2\n\
             _____ ERROR collecting tests/test_b.py _____\nno module\n",
        );

        output.show("tests/test_a.py::TestInk::test_ink");
        assert_eq!(output.place.1, 1);
        output.show("tests/test_b.py");
        assert_eq!(output.place.1, 3);

        output.show("tests/test_a.py::test_paper");
        assert_eq!(output.place.1, 3);
    }

    #[test]
    fn a_person_copies_the_selection_or_all_and_changes_nothing() {
        let mut output = output("one\ntwo\n");
        output.update(Action::Insert("x".to_owned()));
        assert_eq!(output.copied().as_deref(), Some("one\ntwo\n"));

        output.update(Action::SelectWord(Position::new(5)));
        assert_eq!(output.copied().as_deref(), Some("two"));

        assert_eq!(TestOutput::default().copied(), None);
    }

    #[test]
    fn a_new_run_starts_with_an_empty_output() {
        let mut output = output(&numbers(0..100));
        output.show("tests/test_a.py");

        output.clear();
        output.add("a\n");

        assert_eq!(output.copied().as_deref(), Some("a\n"));
        assert_eq!(output.place, (2, 1));
    }
}
