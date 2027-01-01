//! After a paste of text from a printed page, the editor offers to join its lines.

use iced::Task;
use presswork_editor::{Action, Deletion, Offer};
use presswork_language::{has_page_lines, paragraphs_of_lines};
use presswork_text::{Position, SelectionRange};
use presswork_typst::{has_markup, markup_text};

use super::{App, Message};
use crate::chrome::shortcut;

/// The text of the last paste, with the line breaks of a page. The cursor is at its end.
pub(super) struct PageLines {
    text: String,
    revision: u64,
}

impl App {
    /// The start of the text that a paste brings, if it has the line breaks of a page.
    pub(super) fn start_of_page_lines(&self, action: &Action) -> Option<usize> {
        let Action::Paste(text) = action else {
            return None;
        };
        let selection = self.editor.document().selection();
        let is_new = self.edits_typst()
            && selection.ranges().len() == 1
            && has_page_lines(text)
            && !self.is_own_text(text);
        is_new.then(|| selection.primary().start().offset())
    }

    /// The person moved or copied the text in the book, so its lines are as the person wants them.
    fn is_own_text(&self, text: &str) -> bool {
        let others = self.others.values().map(|open| &open.editor);
        self.beside.last_cut == text
            || others
                .chain([&self.editor])
                .any(|editor| editor.document().buffer().text().contains(text))
    }

    pub(super) fn keep_cut(&mut self, action: &Action) {
        if matches!(action, Action::Delete(Deletion::Backward)) {
            let words = self.editor.selected_text();
            if !words.is_empty() {
                self.beside.last_cut = words;
            }
        }
    }

    pub(super) fn offer_page_lines(&mut self, start: Option<usize>) {
        self.help.page_lines = start.map(|start| {
            let pasted = Position::new(start)..self.cursor();
            PageLines {
                text: self.editor.document().buffer().slice(pasted).into_owned(),
                revision: self.editor.revision(),
            }
        });
    }

    /// Another person changed the file. The offer stays while the text of the paste is the same.
    pub(super) fn keep_page_lines(&mut self) {
        let Some(lines) = self.help.page_lines.take() else {
            return;
        };
        let end = self.cursor().offset();
        let text = self.editor.document().buffer().text();
        let pasted = end
            .checked_sub(lines.text.len())
            .and_then(|start| text.get(start..end));
        if pasted == Some(lines.text.as_str()) {
            self.help.page_lines = Some(PageLines {
                revision: self.editor.revision(),
                ..lines
            });
        }
    }

    fn page_lines(&self) -> Option<&PageLines> {
        let lines = self.help.page_lines.as_ref()?;
        (lines.revision == self.editor.revision()).then_some(lines)
    }

    pub(super) fn page_lines_offer(&self) -> Option<Offer> {
        self.page_lines().map(|_| Offer {
            words: self.localizer.text("editor-join-lines"),
            keys: shortcut(&self.localizer, '.'),
        })
    }

    /// `None` if there is no offer.
    pub(super) fn join_page_lines(&mut self) -> Option<Task<Message>> {
        let dictionaries = self.proofreader.dictionaries();
        let lines = self.page_lines()?;
        let joined = in_one_line_each(&lines.text, |word| dictionaries.knows(word));
        let end = self.cursor();
        let start = Position::new(end.offset().checked_sub(lines.text.len())?);
        let select = self.edit(Action::Select(SelectionRange::new(start, end)));
        Some(Task::batch([select, self.edit(Action::Paste(joined))]))
    }
}

/// Each paragraph in one line, as Typst markup. The space around the text stays.
fn in_one_line_each(text: &str, knows: impl Fn(&str) -> bool) -> String {
    let is_markup = has_markup(text);
    let paragraphs: Vec<String> = paragraphs_of_lines(text, knows)
        .into_iter()
        .map(|paragraph| {
            if is_markup {
                paragraph
            } else {
                markup_text(&paragraph)
            }
        })
        .collect();
    let words = text.trim();
    let before = text.len() - text.trim_start().len();
    let after = before + words.len();
    format!(
        "{}{}{}",
        &text[..before],
        paragraphs.join("\n\n"),
        &text[after..]
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use presswork_editor::CompletionEvent;
    use presswork_text::{ChangeSet, Edit};

    use super::*;

    const PAGE: &str = "The wick of a candle draws the melted wax up-\n\
        ward, and the flame burns it. It costs $5 to make\n\
        one candle.";
    const JOINED: &str = "The wick of a candle draws the melted wax upward, and the flame \
        burns it. It costs \\$5 to make one candle.";

    fn app(text: &str) -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        app.editor = presswork_editor::Editor::new(text);
        app
    }

    fn paste(app: &mut App, text: &str) {
        let _ = app.edit(Action::Paste(text.to_owned()));
    }

    fn take(app: &mut App) {
        let _ = app.update(Message::Complete(CompletionEvent::Correct));
    }

    fn text(app: &App) -> String {
        app.editor.document().buffer().text().to_string()
    }

    #[test]
    fn a_paste_from_a_page_offers_to_join_its_lines() {
        let mut app = app("= Candles\n\n\n\nThe end.");
        let _ = app.edit(Action::MoveTo {
            position: Position::new(11),
            extend: false,
            goal: None,
        });
        paste(&mut app, PAGE);

        assert_eq!(text(&app), format!("= Candles\n\n{PAGE}\n\nThe end."));
        assert_eq!(app.page_lines_offer().unwrap().words, "Join the lines");
        take(&mut app);

        assert_eq!(text(&app), format!("= Candles\n\n{JOINED}\n\nThe end."));
        assert!(app.page_lines_offer().is_none());
        assert_eq!(
            app.cursor().offset(),
            text(&app).len() - "\n\nThe end.".len()
        );
    }

    #[test]
    fn undo_brings_the_lines_of_the_page_back() {
        let mut app = app("");
        paste(&mut app, PAGE);
        take(&mut app);

        let _ = app.edit(Action::Undo);
        assert_eq!(text(&app), PAGE);
        let _ = app.edit(Action::Undo);
        assert_eq!(text(&app), "");
    }

    #[test]
    fn the_offer_goes_away_with_the_next_change_the_cursor_or_escape() {
        let close = Message::Complete(CompletionEvent::Close);
        let start = Action::Move {
            motion: presswork_editor::Motion::LineStart,
            extend: false,
        };
        for message in [
            Message::Editor(Action::Insert("a".to_owned())),
            Message::Editor(start),
            close,
        ] {
            let mut app = app("");
            paste(&mut app, PAGE);
            let _ = app.update(message);
            assert!(app.page_lines_offer().is_none());
            assert!(app.help.page_lines.is_none());
        }
    }

    #[test]
    fn a_text_of_the_book_keeps_its_lines() {
        let mut app = app(PAGE);
        paste(&mut app, PAGE);
        assert!(app.page_lines_offer().is_none(), "copied");

        let _ = app.edit(Action::SelectAll);
        let _ = app.edit(Action::Delete(Deletion::Backward));
        paste(&mut app, &PAGE.repeat(2));
        assert!(app.page_lines_offer().is_none(), "moved");
    }

    #[test]
    fn only_a_typst_file_has_the_offer() {
        let folder = tempfile::tempdir().unwrap();
        for (file, text) in [
            ("presswork.toml", "[project]\nname = \"Paper\"\n"),
            ("main.typ", ""),
            ("notes.md", ""),
        ] {
            std::fs::write(folder.path().join(file), text).unwrap();
        }
        let mut app = app("");
        let _ = app.update(Message::FolderPicked(Some(folder.path().to_path_buf())));

        for (file, has_offer) in [("main.typ", true), ("notes.md", false)] {
            assert!(app.open_file(Path::new(file)), "{file}");
            paste(&mut app, &format!("{PAGE} It is in {file}."));
            assert_eq!(app.page_lines_offer().is_some(), has_offer, "{file}");
        }
    }

    #[test]
    fn a_change_of_another_person_keeps_the_offer() {
        let mut app = app("One.\n\n");
        let _ = app.edit(Action::Move {
            motion: presswork_editor::Motion::DocumentEnd,
            extend: false,
        });
        paste(&mut app, PAGE);
        let mut insert = |at: usize, words: &str| {
            let len = app.editor.document().buffer().len();
            let change = Edit::insert(Position::new(at), words);
            let changes = ChangeSet::new(len, [change]).unwrap();
            app.editor.apply_remote(&changes, None).unwrap();
            app.keep_page_lines();
            app.page_lines_offer().is_some()
        };

        assert!(insert(0, "Two. "));
        assert!(!insert(20, "in the paste"));
    }

    #[test]
    fn a_text_with_typst_signs_keeps_them() {
        let typst = "The *wick* of a candle draws the melted wax\n\
            and the flame burns it, as in #emph[each] lamp\n\
            with a wick.";

        let joined = in_one_line_each(&format!("\n{typst}\n"), |_| false);

        assert_eq!(
            joined,
            "\nThe *wick* of a candle draws the melted wax and the flame burns it, \
             as in #emph[each] lamp with a wick.\n"
        );
    }
}
