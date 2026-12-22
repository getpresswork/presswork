use std::time::Instant;

use iced::Task;
use iced::widget::operation;
use presswork_ui::icon::Icon;

use super::{App, Message};
use crate::file_panel;
use crate::files;
use crate::i18n::FluentArgs;
use crate::menu::Item;
use crate::outline_panel;
use crate::search_everywhere::{
    self, DOUBLE_SHIFT, Entry, Kind, Outcome, SearchEverywhere, Target,
};
use crate::workspace::Workspace;

const COMMANDS: [Item; 27] = [
    Item::Larger,
    Item::Smaller,
    Item::UsualSize,
    Item::Image,
    Item::Bold,
    Item::Italic,
    Item::Comment,
    Item::NewWindow,
    Item::Typst,
    Item::Documentation,
    Item::Packages,
    Item::PersonalWords,
    Item::Table,
    Item::Design,
    Item::Math,
    Item::Index,
    Item::RenameLabel,
    Item::Details,
    Item::Cover,
    Item::Focus,
    Item::Settings,
    Item::Vim,
    Item::Motion,
    Item::Autosave,
    Item::Logs,
    Item::SupportBundle,
    Item::Quit,
];

impl App {
    pub(super) fn search_entries(&self) -> Vec<Entry> {
        if self
            .search
            .as_ref()
            .is_some_and(SearchEverywhere::is_recent)
        {
            return self.recent_entries();
        }
        if let Some(line) = self.search.as_ref().and_then(SearchEverywhere::line) {
            let mut args = FluentArgs::new();
            args.set("line", line);
            return vec![Entry {
                kind: Kind::Structure,
                icon: Icon::TextCursor,
                label: self.localizer.format("search-line", &args),
                detail: String::new(),
                target: Target::Line(line),
            }];
        }
        let mut entries = Vec::new();
        if let Some(project) = &self.project {
            entries.extend(project.files().iter().map(|path| Entry {
                kind: Kind::Files,
                icon: Icon::FileText,
                label: path.file_name().map_or_else(
                    || files::display_path(path),
                    |name| name.to_string_lossy().into_owned(),
                ),
                detail: path.parent().map_or_default(files::display_path),
                target: Target::File(path.clone()),
            }));
        }
        entries.extend(self.structure_entries());
        let place = self.localizer.text("search-workspace");
        entries.extend(Workspace::shown().map(|workspace| Entry {
            kind: Kind::Commands,
            icon: workspace.icon(),
            label: self.localizer.text(workspace.text_id()),
            detail: place.clone(),
            target: Target::Workspace(workspace),
        }));
        entries.extend(self.search_items().into_iter().map(|item| Entry {
            kind: Kind::Commands,
            icon: item.icon(),
            label: self.localizer.text(item.text_id()),
            detail: String::new(),
            target: Target::Action(item),
        }));
        entries.extend(self.recent.projects().iter().map(|recent| Entry {
            kind: Kind::Projects,
            icon: Icon::FolderOpen,
            label: recent.name.clone(),
            detail: crate::files::folder_text(&recent.folder),
            target: Target::Project(recent.folder.clone()),
        }));
        entries
    }

    fn structure_entries(&self) -> impl Iterator<Item = Entry> {
        let page = |page: Option<&String>| {
            page.map_or_else(String::new, |page| {
                let mut args = FluentArgs::new();
                args.set("page", page.clone());
                self.localizer.format("search-page", &args)
            })
        };
        let headings = self.outline.headings().iter().enumerate();
        let figures = self.outline.figures().iter().enumerate();
        headings
            .map(move |(index, heading)| Entry {
                kind: Kind::Structure,
                icon: Icon::TableOfContents,
                label: outline_panel::heading_text(heading),
                detail: page(heading.page.as_ref()),
                target: Target::Heading(index),
            })
            .chain(figures.map(move |(index, figure)| {
                let (icon, label) = outline_panel::figure_text(figure, &self.localizer);
                Entry {
                    kind: Kind::Structure,
                    icon,
                    label,
                    detail: page(figure.page.as_ref()),
                    target: Target::Figure(index),
                }
            }))
    }

    fn recent_entries(&self) -> Vec<Entry> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        self.tabs
            .recent(self.file.as_deref(), project.files())
            .into_iter()
            .map(|path| Entry {
                kind: Kind::Recent,
                icon: Icon::FileText,
                label: path.file_name().map_or_else(
                    || files::display_path(&path),
                    |name| name.to_string_lossy().into_owned(),
                ),
                detail: path.parent().map_or_default(files::display_path),
                target: Target::File(path),
            })
            .collect()
    }

    pub(super) fn open_recent_files(&mut self) -> Task<Message> {
        if self.project.is_none() {
            return self.open_search();
        }
        let _ = self.open_search();
        let count = self.recent_entries().len();
        self.search = Some(SearchEverywhere::recent_files(count));
        operation::focus(search_everywhere::INPUT)
    }

    fn search_items(&self) -> Vec<Item> {
        let mut items = vec![Item::NewProject, Item::OpenFolder];
        if self.project.is_some() {
            items.push(Item::Save);
        }
        items.extend(self.server_items());
        items.extend(COMMANDS);
        items
    }

    pub(super) fn open_search(&mut self) -> Task<Message> {
        self.menu_open = false;
        self.last_shift = None;
        self.search = Some(SearchEverywhere::default());
        operation::focus(search_everywhere::INPUT)
    }

    pub(super) fn shift_released(&mut self, now: Instant) -> Task<Message> {
        match self.last_shift.take() {
            Some(before) if now.duration_since(before) <= DOUBLE_SHIFT => self.open_search(),
            _ => {
                self.last_shift = Some(now);
                Task::none()
            }
        }
    }

    pub(super) fn search_message(&mut self, message: search_everywhere::Message) -> Task<Message> {
        let entries = self.search_entries();
        let Some(search) = &mut self.search else {
            return Task::none();
        };
        match search.update(message, &entries) {
            Outcome::Stay => Task::none(),
            Outcome::Close => {
                self.search = None;
                Task::none()
            }
            Outcome::Run(target) => {
                self.search = None;
                self.run_target(target)
            }
        }
    }

    fn show_structure(&mut self, message: outline_panel::Message) -> Task<Message> {
        let shown = self.select_workspace(Workspace::Write);
        Task::batch([shown, self.outline_message(message)])
    }

    fn run_target(&mut self, target: Target) -> Task<Message> {
        match target {
            Target::File(path) => {
                let shown = self.select_workspace(Workspace::Write);
                Task::batch([shown, self.file_message(file_panel::Message::Open(path))])
            }
            Target::Action(item) => self.choose(item),
            Target::Workspace(workspace) => self.select_workspace(workspace),
            Target::Project(folder) => self.open_recent(folder),
            Target::Line(line) => self.go_to_line(line),
            Target::Heading(index) => self.show_structure(outline_panel::Message::Select(index)),
            Target::Figure(index) => {
                self.show_structure(outline_panel::Message::SelectFigure(index))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::send;
    use super::*;
    use crate::search_everywhere::Message as Search;

    fn app() -> App {
        App::with_toolchains(presswork_log::LogStore::with_capacity(10), None)
    }

    fn released() -> Message {
        Message::Key(iced::keyboard::Event::KeyReleased {
            key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Shift),
            modified_key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Shift),
            physical_key: iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::ShiftLeft),
            location: iced::keyboard::Location::Left,
            modifiers: iced::keyboard::Modifiers::empty(),
        })
    }

    fn pressed(named: iced::keyboard::key::Named) -> Message {
        let iced::Event::Keyboard(event) = crate::testing::key_press(named) else {
            unreachable!("a key press is a keyboard event");
        };
        Message::Key(event)
    }

    #[test]
    fn shift_two_times_opens_the_search() {
        let mut app = app();

        for _ in 0..2 {
            assert!(app.search.is_none());
            send(&mut app, pressed(iced::keyboard::key::Named::Shift));
            send(&mut app, released());
        }

        assert!(app.search.is_some());
    }

    #[test]
    fn another_key_between_the_shifts_does_not_open_the_search() {
        let mut app = app();

        send(&mut app, released());
        send(&mut app, pressed(iced::keyboard::key::Named::Tab));
        send(&mut app, released());

        assert!(app.search.is_none());
    }

    #[test]
    fn two_slow_shifts_do_not_open_the_search() {
        let mut app = app();
        let start = Instant::now();

        let _ = app.shift_released(start);
        let _ = app.shift_released(start + DOUBLE_SHIFT + Duration::from_millis(1));

        assert!(app.search.is_none());
    }

    #[test]
    fn a_command_from_the_search_runs_and_closes_it() {
        let mut app = app();
        let _ = app.open_search();

        send(&mut app, Message::Search(Search::Query("logs".to_owned())));
        send(&mut app, Message::Search(Search::Submit));

        assert!(app.search.is_none());
        assert!(app.logs.is_open());
    }

    #[test]
    fn a_heading_or_a_figure_from_the_search_opens_its_text() {
        let mut app = app();
        let text = "= Paper\n\nText.\n\n= Ink\n\n#figure(table[A], caption: [Weights])";
        app.editor = presswork_editor::Editor::new(text);
        app.compile_now();
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));

        for (query, place) in [("ink", "Ink"), ("weights", "#figure")] {
            let _ = app.open_search();
            send(&mut app, Message::Search(Search::Query(query.to_owned())));
            send(&mut app, Message::Search(Search::Submit));

            assert_eq!(app.workspace, Workspace::Write);
            let at = app.cursor().offset();
            let line = text[..at].matches('\n').count();
            assert!(
                text.lines().nth(line).unwrap().contains(place),
                "{query} {at}"
            );
        }
    }

    #[test]
    fn a_workspace_from_the_search_opens() {
        let mut app = app();
        let _ = app.open_search();

        send(
            &mut app,
            Message::Search(Search::Query("publish".to_owned())),
        );
        send(&mut app, Message::Search(Search::Submit));

        assert_eq!(app.workspace, Workspace::Publish);
    }

    #[test]
    fn control_e_goes_back_to_the_file_before() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        std::fs::write(folder.path().join("main.typ"), "= Paper\n").unwrap();
        std::fs::write(folder.path().join("notes.typ"), "Ink.\n").unwrap();
        let mut app = app();
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        send(
            &mut app,
            Message::Files(file_panel::Message::Open("notes.typ".into())),
        );

        let _ = app.open_recent_files();
        send(&mut app, Message::Search(Search::Submit));

        assert_eq!(app.file.as_deref(), Some(std::path::Path::new("main.typ")));
    }

    #[test]
    fn escape_closes_the_search() {
        let mut app = app();
        let _ = app.open_search();

        let _ = app.escape();

        assert!(app.search.is_none());
    }

    #[test]
    fn the_files_of_the_open_project_are_in_the_search() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        std::fs::write(folder.path().join("main.typ"), "= Paper\n").unwrap();
        std::fs::create_dir(folder.path().join("chapters")).unwrap();
        std::fs::write(folder.path().join("chapters/press.typ"), "Ink.\n").unwrap();
        let mut app = app();
        app.project = Some(presswork_project::Project::open(folder.path()).unwrap());

        let entries = app.search_entries();

        assert!(entries.iter().any(|entry| entry.label == "press.typ"
            && entry.detail == "chapters"
            && entry.target == Target::File("chapters/press.typ".into())));
    }
}
