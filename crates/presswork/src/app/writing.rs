use iced::Task;
use iced::widget::operation;
use presswork_editor::{Action, Emphasis};

use super::{App, EDITOR, Message};
use crate::search_everywhere::{self, SearchEverywhere};
use crate::workspace::Workspace;

const TYPST_COMMENT: &str = "//";

impl App {
    pub(super) fn emphasize(&mut self, emphasis: Emphasis) -> Task<Message> {
        if !self.edits_typst() {
            return Task::none();
        }
        self.write_in_editor(Action::Surround(emphasis))
    }

    pub(super) fn comment_lines(&mut self) -> Task<Message> {
        self.write_in_editor(Action::Comment(TYPST_COMMENT.to_owned()))
    }

    pub(super) fn write_in_editor(&mut self, action: Action) -> Task<Message> {
        let shown = self.select_workspace(Workspace::Write);
        let edited = self.edit(action);
        Task::batch([shown, edited, operation::focus(EDITOR)])
    }

    pub(super) fn with_comment_sign(&self, action: Action) -> Action {
        if !matches!(action, Action::Comment(_)) {
            return action;
        }
        let extension = self
            .active_file()
            .and_then(|file| file.extension())
            .and_then(|extension| extension.to_str());
        let sign = match extension {
            None | Some("typ") => TYPST_COMMENT,
            Some("bib") => "%",
            Some(_) => "#",
        };
        Action::Comment(sign.to_owned())
    }

    pub(super) fn open_line_search(&mut self) -> Task<Message> {
        let _ = self.open_search();
        self.search = Some(SearchEverywhere::for_a_line());
        operation::focus(search_everywhere::INPUT)
    }

    pub(super) fn go_to_line(&mut self, line: usize) -> Task<Message> {
        let shown = self.select_workspace(Workspace::Write);
        let buffer = self.editor.document().buffer();
        let index = line.saturating_sub(1).min(buffer.line_count() - 1);
        let start = buffer.line_start(index).offset();
        let selected = self.select_range(start, start);
        Task::batch([shown, selected, operation::focus(EDITOR)])
    }
}

#[cfg(test)]
mod tests {
    use presswork_editor::Editor;

    use super::super::send;
    use super::*;
    use crate::menu::Item;
    use crate::search_everywhere::Message as Search;

    fn app(text: &str) -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        app.editor = Editor::new(text);
        app
    }

    fn text_of(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    #[test]
    fn the_commands_write_the_marks_in_the_text() {
        let mut app = app("Good paper.");
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));
        send(&mut app, Message::Editor(Action::SelectAll));

        send(&mut app, Message::MenuItem(Item::Bold));
        assert_eq!(text_of(&app), "*Good paper.*");
        assert_eq!(app.workspace, Workspace::Write);
        send(&mut app, Message::MenuItem(Item::Bold));
        send(&mut app, Message::MenuItem(Item::Italic));
        assert_eq!(text_of(&app), "_Good paper._");
        send(&mut app, Message::MenuItem(Item::Comment));
        assert_eq!(text_of(&app), "// _Good paper._");
    }

    #[test]
    fn a_comment_has_the_sign_of_its_file() {
        let mut app = app("a = 1");
        let comment = |app: &App| app.with_comment_sign(Action::Comment("//".to_owned()));
        assert_eq!(comment(&app), Action::Comment("//".to_owned()));

        app.project = Some(project().1);
        for (file, sign) in [("a.typ", "//"), ("presswork.toml", "#"), ("refs.bib", "%")] {
            app.file = Some(file.into());
            assert_eq!(comment(&app), Action::Comment(sign.to_owned()), "{file}");
        }
        assert_eq!(app.with_comment_sign(Action::Undo), Action::Undo);
    }

    fn project() -> (tempfile::TempDir, presswork_project::Project) {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        std::fs::write(folder.path().join("main.typ"), "Text.").unwrap();
        let project = presswork_project::Project::open(folder.path()).unwrap();
        (folder, project)
    }

    #[test]
    fn a_number_after_a_colon_goes_to_its_line() {
        let mut app = app("One\nTwo\nThree");

        for (query, offset) in [(":2", 4), (": 3", 8), (":99", 8), (":0", 0)] {
            let _ = app.open_line_search();
            send(&mut app, Message::Search(Search::Query(query.to_owned())));
            send(&mut app, Message::Search(Search::Submit));

            assert!(app.search.is_none(), "{query}");
            assert_eq!(app.cursor().offset(), offset, "{query}");
        }
    }

    #[test]
    fn a_colon_alone_asks_for_the_number() {
        let mut app = app("One");
        let _ = app.open_line_search();

        send(&mut app, Message::Search(Search::Submit));

        let mut ui = iced_test::simulator(app.view());
        assert!(ui.find("Type the number of a line.").is_ok());
    }
}
