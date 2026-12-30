//! Suggests the headings, captions, and labels of the book while an author writes a test.

use iced::Task;
use presswork_editor::{CompletionItem, CompletionList, Labels};
use presswork_i18n::fold;
use presswork_python_text::{Search, SearchKind, search_at};
use presswork_text::Position;
use presswork_typst::{LabelKind, LabelTarget};

use super::python_files::{PythonMessage, perform};
use super::{App, Message, label_detail};
use crate::assist;
use crate::test_examples::{in_quotes, short_words};

impl App {
    /// Suggests parts of the book, if the cursor is in a text that finds one.
    pub(super) fn suggest_book_words(&mut self, is_explicit: bool) -> Option<Task<Message>> {
        let text = self.editor.document().buffer().text();
        let offset = self.cursor().offset();
        let search = search_at(&text, offset)?;
        let revision = self.editor.revision();
        match search.kind {
            SearchKind::Words => {
                let headings = self.outline.headings().iter().map(|heading| LabelTarget {
                    name: heading.title.clone(),
                    kind: LabelKind::Heading,
                    text: None,
                    page: heading.page.clone(),
                });
                let figures = self.outline.figures().iter().map(|figure| LabelTarget {
                    name: figure.caption.clone(),
                    kind: figure.kind,
                    text: None,
                    page: figure.page.clone(),
                });
                let found = headings.chain(figures).collect();
                self.show_book_words(search, found, is_explicit);
                Some(Task::none())
            }
            SearchKind::Label => {
                let analysis = self.assist_analysis()?;
                let answer = assist::run(move || Some(analysis.labels()));
                Some(perform(Some(answer), move |found| PythonMessage::Labels {
                    revision,
                    offset,
                    is_explicit,
                    search,
                    found: found.unwrap_or_default(),
                }))
            }
        }
    }

    pub(super) fn show_book_words(
        &mut self,
        search: Search,
        found: Vec<LabelTarget>,
        is_explicit: bool,
    ) {
        let cursor = self.cursor();
        let from = Position::new(search.from);
        let typed = fold(&self.editor.document().buffer().slice(from..cursor));
        let mut items: Vec<CompletionItem> = Vec::new();
        for target in found {
            let words = match search.kind {
                SearchKind::Words => short_words(&target.name),
                SearchKind::Label => &target.name,
            };
            let is_same = items.iter().any(|item| item.label == target.name);
            let words = in_quotes(words, search.quote);
            if words.is_empty() || is_same || !fold(&target.name).contains(&typed) {
                continue;
            }
            let end = words.len();
            // The words of a heading are also in the table of contents.
            let text = if search.ends_call && target.kind == LabelKind::Heading {
                let quote = search.quote;
                format!("{words}{quote}, part={quote}heading")
            } else {
                words
            };
            if fold(&text) == typed {
                continue;
            }
            items.push(CompletionItem {
                detail: Some(label_detail(&self.localizer, &target)),
                select: end..end,
                label: target.name,
                text,
            });
        }
        items.sort_by_key(|item| !fold(&item.label).starts_with(&typed));
        self.help.completions = (!items.is_empty()).then_some(CompletionList {
            from,
            to: None,
            items,
            labels: Labels::Code,
            selected: 0,
        });
        self.help.is_explicit = is_explicit && self.help.completions.is_some();
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use presswork_editor::CompletionEvent;

    use super::super::data_files::tests::{app, labels, text, type_text};
    use super::super::send;
    use super::super::tests::move_to;
    use super::*;

    const FILE: &str = "test_book.py";
    const BOOK: &str = "= Ink and paper\n#figure[A press]<plate>\n#pagebreak()\n= Drying\n\
                        #figure([A], caption: [The \"flame\"])\n";

    /// The app with this book and an open test file. The cursor is at `|`.
    fn opened_in(book: &str, test: &str) -> (App, tempfile::TempDir) {
        let (mut app, folder) = app("main.typ", "|");
        type_text(&mut app, book);
        std::fs::write(folder.path().join(FILE), test.replace('|', "")).unwrap();
        app.refresh_files();
        app.compile_now();
        assert!(app.open_file(Path::new(FILE)));
        send(&mut app, move_to(test.find('|').unwrap()));
        (app, folder)
    }

    fn opened(test: &str) -> (App, tempfile::TempDir) {
        opened_in(BOOK, test)
    }

    fn typed(app: &mut App, text: &str) {
        type_text(app, text);
        app.help_now(true, false);
    }

    #[test]
    fn a_search_for_a_line_shows_the_headings_and_captions() {
        let (mut app, _folder) = opened("book.line(\"|\")");
        send(&mut app, Message::Complete(CompletionEvent::Request));
        assert_eq!(labels(&app), ["Ink and paper", "Drying", "The \"flame\""]);

        typed(&mut app, "paper");
        assert_eq!(labels(&app), ["Ink and paper"]);

        send(&mut app, Message::Complete(CompletionEvent::Accept));
        assert_eq!(
            text(&app),
            "book.line(\"Ink and paper|\", part=\"heading\")"
        );
    }

    #[test]
    fn quotation_marks_of_a_caption_stay_in_the_text() {
        let (mut app, _folder) = opened("book.line(\"|\")");

        typed(&mut app, "The");
        send(&mut app, Message::Complete(CompletionEvent::Accept));

        assert_eq!(text(&app), "book.line(\"The \\\"flame\\\"|\")");
    }

    #[test]
    fn a_search_for_a_label_shows_the_labels_with_their_page() {
        let (mut app, _folder) = opened("book.labels[\"|\"]");

        typed(&mut app, "p");

        assert_eq!(labels(&app), ["plate"]);
        let list = app.help.completions.as_ref().unwrap();
        assert!(list.items[0].detail.as_ref().unwrap().contains('1'));
    }

    #[test]
    fn complete_words_have_no_suggestion() {
        let (mut app, _folder) = opened("book.lines_with(\"Dryin|\")");

        typed(&mut app, "g");

        assert_eq!(labels(&app), [""; 0]);
    }

    #[test]
    fn a_long_heading_gives_words_that_fit_in_one_line() {
        let title = "The combustion of the hydrogen in the flame of the candle";
        let (mut app, _folder) =
            opened_in(&format!("= {title}\n"), "book.lines_with(\"The comb|\")");

        app.help_now(true, false);
        send(&mut app, Message::Complete(CompletionEvent::Accept));

        assert_eq!(
            text(&app),
            "book.lines_with(\"The combustion of the hydrogen in the|\")"
        );
    }
}
