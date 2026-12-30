use std::ops::Range;
use std::path::{Path, PathBuf};

use iced::Task;
use iced::widget::operation;
use presswork_editor::Action;
use presswork_text::Position;
use presswork_typst::{
    INDEX_FILE, INDEX_SOURCE, IndexFunction, index_import, index_mark, renamed_index_terms,
};

use super::{App, Message};
use crate::index_panel::{self, NAME_INPUT};
use crate::page_comments::words_at;
use crate::workspace::Workspace;

const PRINT_CALL: &str = "#pagebreak(weak: true)\n#print-index()\n";
const OWN_MARK: &str = "<index-entry>";

impl App {
    pub(super) fn index_message(&mut self, message: index_panel::Message) -> Task<Message> {
        match message {
            index_panel::Message::Toggle => {
                if self.side_toggles(self.index.is_open()) {
                    self.index.toggle();
                }
                self.show_index();
            }
            index_panel::Message::Copy(words) => return iced::clipboard::write(words),
            index_panel::Message::Mark => return self.mark_for_index(),
            index_panel::Message::Print => return self.print_index(),
            index_panel::Message::Go(place) => {
                let source = self.index.go(place);
                return source.map_or_else(Task::none, |source| self.go_to(None, Some(source)));
            }
            index_panel::Message::Rename(place) => {
                self.index.start_rename(place);
                return Task::batch([
                    operation::focus(NAME_INPUT),
                    operation::select_all(NAME_INPUT),
                ]);
            }
            index_panel::Message::Name(name) => self.index.set_name(name),
            index_panel::Message::SubmitName => return self.rename_index_term(),
            index_panel::Message::CancelName => self.index.cancel_rename(),
        }
        Task::none()
    }

    pub(super) fn show_index(&mut self) {
        if self.index.is_open() {
            self.index.set_analysis(self.pages_analysis.as_ref());
        }
    }

    pub(super) fn mark_for_index(&mut self) -> Task<Message> {
        if !self.edits_typst() {
            return self.tell("design-needs-typst");
        }
        let Some((root, index)) = self.index_place() else {
            return self.tell("index-needs-project");
        };
        let text = self.editor.document().buffer().text();
        let Some((words, place)) = self.words_for_index(&text) else {
            return self.tell("index-needs-words");
        };
        let Some(file) = self.file.clone() else {
            return self.tell("index-needs-project");
        };
        let is_first = self.project_text(&root, &index).is_none();
        let made = match self.make_index_file(&root, &index) {
            Ok(made) => made,
            Err(problem) => {
                self.notice = Some(problem);
                return Task::none();
            }
        };
        if is_first {
            self.index.open();
        }
        let mark = index_mark(&[&words], &text[place..]);
        let import = index_import(&text, &file, &index, IndexFunction::Mark);
        let moved = import
            .as_ref()
            .filter(|(at, _)| *at <= place)
            .map_or(0, |(_, words)| words.len());
        let imported = import.map_or_else(Task::none, |(at, words)| self.put(at, &words));
        let workspace = self.select_workspace(Workspace::Write);
        let marked = self.put(place + moved, &mark);
        Task::batch([made, imported, workspace, marked, self.request_compile()])
    }

    fn put(&mut self, place: usize, words: &str) -> Task<Message> {
        let place = Position::new(place);
        let edited = self.edit(Action::Replace {
            range: place..place,
            text: words.to_owned(),
            select: words.len()..words.len(),
        });
        self.help.completions = None;
        edited
    }

    pub(super) fn has_words_for_index(&self) -> bool {
        let text = self.editor.document().buffer().text();
        self.words_for_index(&text).is_some()
    }

    fn words_for_index(&self, text: &str) -> Option<(String, usize)> {
        let selection = self.editor.document().selection().primary();
        let range = if selection.start() == selection.end() {
            let cursor = selection.start().offset();
            let near = |character: char| character.is_alphanumeric();
            let in_word = text[..cursor].chars().next_back().is_some_and(near)
                || text[cursor..].chars().next().is_some_and(near);
            if !in_word {
                return None;
            }
            words_at(text, cursor)
        } else {
            selection.start().offset()..selection.end().offset()
        };
        let words = text[range.clone()]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        (!words.is_empty()).then(|| (words, after_heading(text, range)))
    }

    fn index_place(&self) -> Option<(PathBuf, PathBuf)> {
        let project = self.project.as_ref()?;
        let folder = project.manifest().main.parent().unwrap_or(Path::new(""));
        Some((project.root().to_path_buf(), folder.join(INDEX_FILE)))
    }

    fn make_index_file(&mut self, root: &Path, index: &Path) -> Result<Task<Message>, String> {
        if let Some(text) = self.project_text(root, index) {
            return if text.contains(OWN_MARK) {
                Ok(Task::none())
            } else {
                Err(self.localizer.text("index-file-taken"))
            };
        }
        self.make_text_file(root, index, INDEX_SOURCE)
    }

    fn print_index(&mut self) -> Task<Message> {
        let Some((root, index)) = self.index_place() else {
            return self.tell("index-needs-project");
        };
        let Some(main) = self
            .project
            .as_ref()
            .map(|project| project.manifest().main.clone())
        else {
            return Task::none();
        };
        let made = match self.make_index_file(&root, &index) {
            Ok(made) => made,
            Err(problem) => {
                self.notice = Some(problem);
                return Task::none();
            }
        };
        if !self.open_file(&main) {
            return made;
        }
        let text = self.editor.document().buffer().text();
        let import = index_import(&text, &main, &index, IndexFunction::Print);
        let moved = import.as_ref().map_or(0, |(_, words)| words.len());
        let imported = import.map_or_else(Task::none, |(at, words)| self.put(at, &words));
        let gap = if text.is_empty() || text.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let printed = self.put(text.len() + moved, &format!("{gap}{PRINT_CALL}"));
        Task::batch([made, imported, printed, self.request_compile()])
    }

    fn rename_index_term(&mut self) -> Task<Message> {
        let (Some((path, name)), Some(project)) = (self.index.take_rename(), &self.project) else {
            return Task::none();
        };
        let root = project.root().to_path_buf();
        let sources: Vec<PathBuf> = project
            .files()
            .iter()
            .filter(|file| file.extension().is_some_and(|extension| extension == "typ"))
            .cloned()
            .collect();
        for file in sources {
            let Some(text) = self.project_text(&root, &file) else {
                continue;
            };
            let edits = renamed_index_terms(&text, &path, &name);
            if edits.is_empty() {
                continue;
            }
            if let Some(problem) = self.edit_project_ranges(&root, &file, edits) {
                self.notice = Some(problem);
                break;
            }
        }
        self.request_compile()
    }

    pub(super) fn tell(&mut self, id: &str) -> Task<Message> {
        self.notice = Some(self.localizer.text(id));
        Task::none()
    }
}

fn after_heading(text: &str, range: Range<usize>) -> usize {
    let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let line = &text[start..];
    let marks = line.len() - line.trim_start_matches('=').len();
    if marks == 0 || !line[marks..].starts_with([' ', '\t']) {
        return range.end;
    }
    text[range.end..]
        .find('\n')
        .map_or(range.end, |at| range.end + at + 1)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::send;
    use super::*;

    fn opened(text: &str) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), text).unwrap();
        fs::write(
            folder.path().join("two.typ"),
            "#import \"index.typ\": index, print-index\nMore.#index(\"papers\", \"grain\")\n",
        )
        .unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        (app, folder)
    }

    fn select(app: &mut App, start: usize, end: usize) {
        for (offset, extend) in [(start, false), (end, true)] {
            send(
                app,
                Message::Editor(Action::MoveTo {
                    position: Position::new(offset),
                    extend,
                    goal: None,
                }),
            );
        }
    }

    fn text(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    fn index(message: index_panel::Message) -> Message {
        Message::Index(message)
    }

    #[test]
    fn a_mark_goes_after_the_selected_words_with_the_import_and_the_file() {
        let (mut app, folder) = opened("Good paper has a grain.\n");
        select(&mut app, 5, 10);

        send(&mut app, index(index_panel::Message::Mark));

        assert_eq!(
            text(&app),
            "#import \"index.typ\": index\n\
             Good paper#index(\"paper\") has a grain.\n"
        );
        assert_eq!(
            fs::read_to_string(folder.path().join("index.typ")).unwrap(),
            INDEX_SOURCE
        );
        assert_eq!(app.notice, None);
        assert!(app.index.is_open());

        let grain = text(&app).find("grain").unwrap() + 2;
        select(&mut app, grain, grain);
        send(&mut app, index(index_panel::Message::Mark));
        assert!(text(&app).ends_with("has a grain#index(\"grain\").\n"));
        assert_eq!(text(&app).matches("#import").count(), 1);

        send(&mut app, index(index_panel::Message::Print));
        assert!(text(&app).starts_with("#import \"index.typ\": index, print-index\nGood"));
        assert!(text(&app).ends_with("\n#print-index()\n"));
    }

    #[test]
    fn a_mark_needs_a_project_and_words() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(&mut app, index(index_panel::Message::Mark));
        assert!(app.notice.is_some());

        let (mut app, folder) = opened("Good paper.\n\n  \n");
        select(&mut app, 13, 13);
        send(&mut app, index(index_panel::Message::Mark));
        assert_eq!(
            app.notice.as_deref(),
            Some("Select the words for the index first.")
        );
        assert!(!folder.path().join("index.typ").exists());
    }

    #[test]
    fn a_file_of_the_user_with_the_same_name_stays() {
        let (mut app, folder) = opened("Good paper.\n");
        fs::write(folder.path().join("index.typ"), "= My index\n").unwrap();
        select(&mut app, 5, 10);

        send(&mut app, index(index_panel::Message::Mark));

        assert_eq!(text(&app), "Good paper.\n");
        assert!(app.notice.is_some());
        assert_eq!(
            fs::read_to_string(folder.path().join("index.typ")).unwrap(),
            "= My index\n"
        );
    }

    #[test]
    fn the_printed_index_goes_to_the_end_of_the_main_file() {
        let (mut app, _folder) = opened("Good paper.");

        send(&mut app, index(index_panel::Message::Print));

        assert_eq!(
            text(&app),
            "#import \"index.typ\": print-index\nGood paper.\n\n\
             #pagebreak(weak: true)\n#print-index()\n"
        );
    }

    #[test]
    fn a_term_gets_a_new_name_in_each_file() {
        let (mut app, folder) = opened(
            "#import \"index.typ\": index, print-index\n\
             #include \"two.typ\"\nPapers#index(\"papers\") here.\n",
        );
        fs::write(folder.path().join("index.typ"), INDEX_SOURCE).unwrap();
        app.compile_now();
        send(&mut app, index(index_panel::Message::Toggle));

        send(&mut app, index(index_panel::Message::Rename(0)));
        send(
            &mut app,
            index(index_panel::Message::Name("paper".to_owned())),
        );
        send(&mut app, index(index_panel::Message::SubmitName));

        assert!(text(&app).contains("Papers#index(\"paper\") here."));
        assert!(
            app.project_text(folder.path(), Path::new("two.typ"))
                .unwrap()
                .contains("#index(\"paper\", \"grain\")")
        );
        assert_eq!(app.notice, None);
    }

    #[test]
    fn a_term_in_a_heading_gets_its_mark_below_the_heading() {
        let text = "= Good paper\nText\n";
        assert_eq!(after_heading(text, 7..12), 13);
        assert_eq!(after_heading("== Paper", 3..8), 8);
        assert_eq!(after_heading("a = paper\nb", 4..9), 9);
        assert_eq!(after_heading("=paper\nb", 1..6), 6);
    }
}
