use std::path::Path;
use std::time::Duration;

use iced::Task;
use iced::advanced::widget::{Id, operate};
use iced::widget::operation;
use presswork_ui::icon::Icon;
use presswork_ui::reveal::reveal;

use super::{App, Message};
use crate::chrome;
use crate::file_panel;
use crate::files;
use crate::i18n::FluentArgs;
use crate::menu::Item;
use crate::outline_panel;
use crate::page_titles::PageTitle;
use crate::search_everywhere::{self, Entry, Kind, Outcome, SearchEverywhere, Target};
use crate::server_dialog::Connection;
use crate::workspace::Workspace;

/// The server gets no question for each letter.
const PAUSE: Duration = Duration::from_millis(250);

const COMMANDS: [Item; 32] = [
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
    Item::Tests,
    Item::PersonalWords,
    Item::Table,
    Item::Design,
    Item::Math,
    Item::Index,
    Item::RenameLabel,
    Item::Format,
    Item::LockPages,
    Item::Details,
    Item::Cover,
    Item::PythonCover,
    Item::Correction,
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
            return vec![Entry::new(
                Kind::Structure,
                Icon::TextCursor,
                self.localizer.format("search-line", &args),
                String::new(),
                Target::Line(line),
            )];
        }
        let mut entries = Vec::new();
        if let Some(project) = &self.project {
            entries.extend(
                project
                    .files()
                    .iter()
                    .map(|path| file_entry(Kind::Files, path)),
            );
        }
        entries.extend(self.structure_entries());
        let place = self.localizer.text("search-workspace");
        entries.extend(Workspace::shown().map(|workspace| {
            Entry::new(
                Kind::Commands,
                workspace.icon(),
                self.localizer.text(workspace.text_id()),
                place.clone(),
                Target::Workspace(workspace),
            )
        }));
        entries.extend(self.search_items().into_iter().map(|item| Entry {
            keys: item.keys(&self.localizer),
            is_on: self.is_switched_on(item),
            ..Entry::new(
                Kind::Commands,
                item.icon(),
                self.localizer.text(item.text_id()),
                String::new(),
                Target::Action(item),
            )
        }));
        entries.extend(self.recent.projects().iter().map(|recent| {
            Entry::new(
                Kind::Projects,
                Icon::FolderOpen,
                recent.name.clone(),
                files::folder_text(&recent.folder),
                Target::Project(recent.folder.clone()),
            )
        }));
        entries.extend(self.page_entries());
        entries
    }

    fn page_entries(&self) -> impl Iterator<Item = Entry> {
        let titles = self.wiki.titles();
        let entry = |kind, page: &PageTitle, detail| {
            Entry::new(
                kind,
                Icon::NotebookText,
                page.title.clone(),
                detail,
                Target::Page(page.page),
            )
        };
        let found = self.search.iter().flat_map(SearchEverywhere::found);
        let texts = found.filter_map(move |found| {
            let page = titles.iter().find(|page| page.page == found.page)?;
            Some(entry(Kind::PageTexts, page, found.excerpt.clone()))
        });
        titles
            .iter()
            .map(move |page| entry(Kind::Pages, page, format!("#{}", page.number)))
            .chain(texts)
    }

    fn is_switched_on(&self, item: Item) -> bool {
        match item {
            Item::Vim => self.vim.is_some(),
            Item::Motion => self.appearance.motion(),
            Item::Autosave => self.appearance.autosave(),
            _ => false,
        }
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
            .map(move |(index, heading)| {
                Entry::new(
                    Kind::Structure,
                    Icon::TableOfContents,
                    outline_panel::heading_text(heading),
                    page(heading.page.as_ref()),
                    Target::Heading(index),
                )
            })
            .chain(figures.map(move |(index, figure)| {
                let (icon, label) = outline_panel::figure_text(figure, &self.localizer);
                Entry::new(
                    Kind::Structure,
                    icon,
                    label,
                    page(figure.page.as_ref()),
                    Target::Figure(index),
                )
            }))
    }

    fn recent_entries(&self) -> Vec<Entry> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        self.tabs
            .recent(self.file.as_deref(), project.files())
            .iter()
            .map(|path| file_entry(Kind::Recent, path))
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
        self.menu = None;
        self.search = Some(SearchEverywhere::default());
        operation::focus(search_everywhere::INPUT)
    }

    pub(super) fn search_tip(&self) -> String {
        let mut args = FluentArgs::new();
        args.set("shortcut", chrome::shortcut(&self.localizer, 'K'));
        self.localizer.format("search-everywhere-tip", &args)
    }

    pub(super) fn search_message(&mut self, message: search_everywhere::Message) -> Task<Message> {
        let entries = self.search_entries();
        let asked = match &message {
            search_everywhere::Message::Query(_) => self.has_wiki(),
            search_everywhere::Message::Ask(words) => return self.search_wiki(words.clone()),
            _ => false,
        };
        let Some(search) = &mut self.search else {
            return Task::none();
        };
        match search.update(message, &entries) {
            Outcome::Stay => {
                let shown = operate(reveal(
                    Id::new(search_everywhere::LIST),
                    Id::new(search_everywhere::SELECTED),
                ));
                let words = search.words().filter(|_| asked).map(str::to_owned);
                Task::batch([shown, words.map_or_else(Task::none, ask_soon)])
            }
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

    /// Looks for the words in the texts of the wiki.
    fn search_wiki(&self, words: String) -> Task<Message> {
        let search = self.search.as_ref().and_then(SearchEverywhere::words);
        let live = self.live.as_ref().filter(|_| self.has_wiki());
        let (Some(live), Some(organization)) = (live, self.wiki_organization()) else {
            return Task::none();
        };
        if search != Some(&words) {
            return Task::none();
        }
        let Connection { api, token, .. } = live.connection().clone();
        Task::perform(
            async move {
                let found = api.search_wiki(&token, organization, &words).await;
                let found = found.unwrap_or_else(|error| {
                    tracing::warn!(%error, "The search in the wiki did not work");
                    Vec::new()
                });
                search_everywhere::Message::Found(words, found)
            },
            Message::Search,
        )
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
            Target::Page(page) => self.open_page(self.wiki_organization(), page),
            Target::Heading(index) => self.show_structure(outline_panel::Message::Select(index)),
            Target::Figure(index) => {
                self.show_structure(outline_panel::Message::SelectFigure(index))
            }
        }
    }
}

fn ask_soon(words: String) -> Task<Message> {
    Task::perform(async { tokio::time::sleep(PAUSE).await }, move |()| {
        Message::Search(search_everywhere::Message::Ask(words.clone()))
    })
}

fn file_entry(kind: Kind, path: &Path) -> Entry {
    Entry::new(
        kind,
        Icon::FileText,
        path.file_name().map_or_else(
            || files::display_path(path),
            |name| name.to_string_lossy().into_owned(),
        ),
        path.parent().map_or_default(files::display_path),
        Target::File(path.to_path_buf()),
    )
}

#[cfg(test)]
mod tests {
    use iced::keyboard::Modifiers;

    use super::super::send;
    use super::*;
    use crate::search_everywhere::Message as Search;
    use crate::testing::Hands;

    fn app() -> App {
        App::with_toolchains(presswork_log::LogStore::with_capacity(10), None)
    }

    #[test]
    fn the_list_scrolls_to_the_selected_result() {
        let mut hands = Hands::on(app());
        hands.tell(Message::DoubleShift);
        for _ in 0..12 {
            hands.tell(Message::Search(Search::Down));
        }

        assert!(hands.visible_part(search_everywhere::SELECTED) > 0.9);

        for _ in 0..12 {
            hands.tell(Message::Search(Search::Up));
        }
        assert!(hands.visible_part(search_everywhere::SELECTED) > 0.9);
    }

    #[test]
    fn a_switch_in_the_search_tells_that_it_is_on() {
        let mut app = app();
        let is_on = |app: &App| {
            let entries = app.search_entries();
            let vim = Target::Action(Item::Vim);
            entries
                .iter()
                .any(|entry| entry.target == vim && entry.is_on)
        };
        assert!(!is_on(&app));

        let _ = app.choose(Item::Vim);

        assert!(is_on(&app));
    }

    #[test]
    fn control_k_opens_the_search_and_control_comma_the_settings() {
        let mut hands = Hands::on(app());

        hands.press_letter("k", Modifiers::COMMAND);
        assert!(hands.app.search.is_some());
        hands.tell(Message::Search(Search::Close));
        hands.press_letter(",", Modifiers::COMMAND);

        assert!(hands.app.settings.is_open());
    }

    #[test]
    fn a_double_shift_opens_the_search() {
        let mut app = app();

        send(&mut app, Message::DoubleShift);

        assert!(app.search.is_some());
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
