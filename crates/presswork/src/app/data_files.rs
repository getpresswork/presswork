use iced::Task;
use presswork_data::{Format, indent_after};
use presswork_editor::Action;

use super::{App, Message};
use crate::assist;
use crate::data_file::DataFile;

impl App {
    /// The format of the open file, if it is a data file and not Typst text.
    pub(super) fn data_format(&self) -> Option<Format> {
        Format::of(self.active_file()?)
    }

    /// Checks the text of a file that is not Typst in the background after each change.
    pub(super) fn check_file(&mut self) -> Task<Message> {
        self.stop_python();
        if self.edits_python() {
            return self.check_python_file();
        }
        let version = (self.editor.id(), self.editor.revision());
        let Some(path) = self.data_format().and(self.active_file()) else {
            self.beside.data.clear();
            return Task::none();
        };
        if self.beside.data.is_of(version) {
            return Task::none();
        }
        let path = path.to_path_buf();
        let text = self.editor.document().buffer().to_string();
        self.beside.data.start(version, &text);
        Task::perform(
            assist::run(move || Some(DataFile::read(&path, &text)?.problems(&text))),
            move |problems| Message::DataChecked {
                version,
                problems: problems.unwrap_or_default(),
            },
        )
    }

    /// The problem at the offset, or what its key does.
    pub(super) fn data_tip(&self, offset: usize) -> Option<String> {
        let path = self.active_file()?;
        self.beside
            .data
            .text_at(offset, &self.localizer)
            .or_else(|| {
                let text = self.editor.document().buffer().to_string();
                let id = DataFile::read(path, &text)?.text_at(offset)?;
                Some(self.localizer.text(id))
            })
    }

    pub(super) fn suggest_data(&mut self, is_explicit: bool) {
        let text = self.editor.document().buffer().to_string();
        let offset = self.cursor().offset();
        self.help.completions = self
            .active_file()
            .and_then(|path| DataFile::read(path, &text))
            .and_then(|file| file.suggestions(&text, offset, is_explicit, &self.localizer));
        self.help.is_explicit = is_explicit && self.help.completions.is_some();
    }

    /// A new line after a key of YAML gets the spaces of the table of the key, and a line
    /// after the head of a block of Python gets the spaces of the block.
    pub(super) fn with_block_indent(&self, action: Action) -> Action {
        let selection = self.editor.document().selection();
        let is_cursor = selection.ranges().len() == 1 && selection.primary().is_empty();
        if !matches!(action, Action::Newline) || !is_cursor {
            return action;
        }
        if let Some(newline) = self.python_newline() {
            return newline;
        }
        let Some(format) = self.data_format() else {
            return action;
        };
        let text = self.editor.document().buffer().to_string();
        match indent_after(format, &text, self.cursor().offset()) {
            Some(spaces) => Action::Insert(format!("\n{spaces}")),
            None => action,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::fs;
    use std::path::Path;

    use presswork_editor::{CompletionEvent, Editor, MarkKind};
    use presswork_text::Position;

    use super::super::send;
    use super::super::tests::move_to;
    use super::*;
    use crate::testing::run_task;

    /// A project with the text in the open file. The cursor is at `|`.
    pub(in crate::app) fn app(file: &str, text: &str) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        let manifest = "[project]\nname = \"The Book\"\n";
        fs::write(folder.path().join(file), "").unwrap();
        fs::write(folder.path().join("presswork.toml"), manifest).unwrap();
        fs::write(folder.path().join("main.typ"), "").unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        let root = Some(folder.path().to_path_buf());
        send(&mut app, Message::FolderPicked(root));
        assert!(app.open_file(Path::new(file)));
        app.editor = Editor::new(&text.replace('|', ""));
        send(&mut app, move_to(text.find('|').unwrap()));
        (app, folder)
    }

    pub(in crate::app) fn text(app: &App) -> String {
        let mut text = app.editor.document().buffer().to_string();
        text.insert(app.cursor().offset(), '|');
        text
    }

    pub(in crate::app) fn labels(app: &App) -> Vec<&str> {
        let list = app.help.completions.as_ref();
        list.map_or_else(Vec::new, |list| {
            list.items.iter().map(|item| item.label.as_str()).collect()
        })
    }

    pub(in crate::app) fn type_text(app: &mut App, text: &str) {
        send(app, Message::Editor(Action::Insert(text.to_owned())));
    }

    #[test]
    fn typing_a_key_shows_the_keys_and_then_their_values() {
        let (mut app, _folder) = app("presswork.toml", "[project]\nname = \"A\"\n\n[[export]]\n|");
        type_text(&mut app, "f");
        assert_eq!(labels(&app), ["format"]);

        send(&mut app, Message::Complete(CompletionEvent::Accept));

        assert!(text(&app).ends_with("[[export]]\nformat = \"|\""));
        assert_eq!(labels(&app), ["pdf", "png", "svg", "epub"]);

        type_text(&mut app, "e");
        send(&mut app, Message::Complete(CompletionEvent::Accept));

        assert!(text(&app).ends_with("format = \"epub|\""));
        assert_eq!(labels(&app), <[&str; 0]>::default());
    }

    #[test]
    fn a_file_without_known_keys_shows_no_typst_words() {
        for file in ["notes.csv", "data.yml"] {
            let (mut app, _folder) = app(file, "|");
            type_text(&mut app, "t");
            assert_eq!(run_task(app.request_completions(true)).len(), 0, "{file}");
            assert_eq!(labels(&app), <[&str; 0]>::default());
        }
    }

    #[test]
    fn a_problem_gets_a_mark_and_a_text() {
        let (mut app, _folder) = app("presswork.toml", "[project]\nnmae = \"A\"\n|");
        type_text(&mut app, "\n");
        app.beside.data = crate::data_file::Checks::default();
        let task = app.check_file();
        for message in run_task(task) {
            send(&mut app, message);
        }

        let marks: Vec<(usize, MarkKind)> = app
            .marks()
            .into_iter()
            .map(|mark| (mark.range.start.offset(), mark.kind))
            .collect();
        assert!(marks.contains(&(10, MarkKind::Warning)), "{marks:?}");

        send(&mut app, Message::Hover(Some(Position::new(11))));
        let tip = app.help.tooltip.as_ref().map(|tip| tip.text.clone());
        assert_eq!(
            tip.as_deref(),
            Some("Presswork does not know the key “nmae”. The key “name” is similar.")
        );
    }

    #[test]
    fn a_key_under_the_mouse_shows_what_it_does() {
        let (mut app, _folder) = app("library.yml", "knuth:\n  title: A\n|");

        send(&mut app, Message::Hover(Some(Position::new(10))));

        let tip = app.help.tooltip.as_ref().map(|tip| tip.text.clone());
        assert_eq!(tip, Some(app.localizer.text("key-work-title")));
    }

    #[test]
    fn a_new_line_after_a_key_starts_its_table() {
        let (mut app, _folder) = app("library.yml", "knuth:|");

        send(&mut app, Message::Editor(Action::Newline));

        assert_eq!(text(&app), "knuth:\n  |");
    }

    #[test]
    fn typst_text_keeps_its_new_line() {
        let (mut app, _folder) = app("part.typ", "knuth:|");

        send(&mut app, Message::Editor(Action::Newline));

        assert_eq!(text(&app), "knuth:\n|");
    }
}
