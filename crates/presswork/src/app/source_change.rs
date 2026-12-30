use std::ops::Range;

use iced::Task;
use presswork_editor::Action;
use presswork_text::Position;
use presswork_typst::{Resized, SourceRange};

use super::{App, Message, Positions};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refused {
    FileNotOpen,
    TextChanged,
}

impl App {
    /// Changes parts of a text that made something on a page, in one step. The text must be the
    /// same as on the page.
    pub(super) fn change_source(
        &mut self,
        source: SourceRange,
        before: &str,
        edits: impl IntoIterator<Item = (Range<usize>, String)>,
    ) -> Result<Task<Message>, Refused> {
        let (file, range) = match source {
            SourceRange::Main(range) => (None, range),
            SourceRange::File(path, range) => (Some(path), range),
        };
        if !self.open_source(file.as_deref()) {
            return Err(Refused::FileNotOpen);
        }
        let map = self.positions_map(Positions::Preview, file.is_none());
        let place = map.range_to_editor(range);
        let text = self.editor.document().buffer();
        let is_same = place.end <= text.len()
            && text.slice(Position::new(place.start)..Position::new(place.end)) == before;
        let start = if is_same {
            place.start
        } else {
            only_place(&text.to_string(), before).ok_or(Refused::TextChanged)?
        };
        let moved = |offset: usize| Position::new(offset + start - place.start);
        let edits = edits
            .into_iter()
            .map(|(range, words)| {
                let start = map.to_editor(range.start, true);
                let end = map.to_editor(range.end, false).max(start);
                (moved(start)..moved(end), words)
            })
            .collect();
        self.move_cursor(start);
        Ok(self.edit(Action::ReplaceAll(edits)))
    }

    pub(super) fn resize_picture(&mut self, resized: Resized) -> Task<Message> {
        self.change_source(resized.source, &resized.before, resized.edits)
            .unwrap_or_else(|refused| match refused {
                Refused::FileNotOpen => Task::none(),
                Refused::TextChanged => self.tell("picture-text-changed"),
            })
    }
}

/// The start of a part that moved after the last pages. Without a map of the later changes, two
/// equal parts are not clear.
fn only_place(text: &str, part: &str) -> Option<usize> {
    let mut places = text.match_indices(part).map(|(start, _)| start);
    places.next().filter(|_| places.next().is_none())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use presswork_log::LogStore;
    use presswork_preview::Action as Preview;

    use super::super::send;
    use super::*;

    const PLATE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40pt\" \
                         height=\"20pt\"><rect width=\"40\" height=\"20\"/></svg>";
    const MAIN: &str = "= Ink\n#image(\"plate.svg\", width: 50%)\n#include \"paper.typ\"\n";
    const PAPER: &str = "= Paper\n#image(\"plate.svg\", width: 20%)\n";

    struct Book {
        app: App,
        _folder: tempfile::TempDir,
    }

    impl Book {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            for (name, text) in [
                ("presswork.toml", "[project]\nname = \"The Book\"\n"),
                ("main.typ", MAIN),
                ("paper.typ", PAPER),
                ("plate.svg", PLATE),
            ] {
                std::fs::write(folder.path().join(name), text).unwrap();
            }
            let mut app = App::with_toolchains(LogStore::with_capacity(10), None);
            let root = folder.path().to_path_buf();
            send(&mut app, Message::FolderPicked(Some(root)));
            app.compile_now();
            Self {
                app,
                _folder: folder,
            }
        }

        /// The message of the page after a person made the picture twice as wide.
        fn doubled(&self, picture: usize) -> Message {
            let pictures = self.app.pages_analysis.as_ref().unwrap().pictures(0);
            let picture = &pictures[picture];
            Message::Preview(Preview::Resize(picture.resized(picture.area.width * 2.0)))
        }

        fn text(&self) -> String {
            self.app.editor.document().buffer().to_string()
        }
    }

    #[test]
    fn a_new_size_of_a_picture_changes_the_source_in_one_step() {
        let mut book = Book::new();
        let resize = book.doubled(0);

        send(&mut book.app, resize);

        assert_eq!(book.text(), MAIN.replace("50%", "100%"));
        send(&mut book.app, Message::Editor(Action::Undo));
        assert_eq!(book.text(), MAIN);
    }

    #[test]
    fn a_picture_of_a_chapter_changes_in_its_file() {
        let mut book = Book::new();
        let resize = book.doubled(1);

        send(&mut book.app, resize);

        assert_eq!(book.text(), PAPER.replace("20%", "40%"));
        assert_eq!(book.app.active_file(), Some(Path::new("paper.typ")));
    }

    #[test]
    fn words_before_the_picture_after_the_last_pages_do_not_matter() {
        let mut book = Book::new();
        let resize = book.doubled(0);
        book.app.move_cursor(0);
        send(
            &mut book.app,
            Message::Editor(Action::Insert("New words. ".to_owned())),
        );

        send(&mut book.app, resize);

        assert_eq!(
            book.text(),
            format!("New words. {}", MAIN.replace("50%", "100%"))
        );
    }

    #[test]
    fn one_of_two_equal_parts_that_moved_has_no_clear_place() {
        assert_eq!(only_place("ink, paper", "paper"), Some(5));
        assert_eq!(only_place("paper, paper", "paper"), None);
        assert_eq!(only_place("ink", "paper"), None);
    }

    #[test]
    fn a_picture_with_a_new_text_keeps_its_size() {
        let mut book = Book::new();
        let resize = book.doubled(0);
        book.app.move_cursor(MAIN.find("50%").unwrap());
        send(
            &mut book.app,
            Message::Editor(Action::Insert("1".to_owned())),
        );
        let text = book.text();

        send(&mut book.app, resize);

        assert_eq!(book.text(), text);
        assert_eq!(
            book.app.notice.as_deref(),
            Some("The text of the picture changed, so the picture keeps its size. Try again.")
        );
    }
}
