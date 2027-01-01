use std::fs;
use std::path::{Path, PathBuf};

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{button, column, container, row, space};
use iced::{Element, Fill, FillPortion, Task};
use presswork_i18n::numbers;
use presswork_library::ImportFormat;
use presswork_project::Project;
use presswork_typst::Chapter;
use presswork_ui::avatar::fill_of_book;
use presswork_ui::cells::Cells;
use presswork_ui::columns::columns;
use presswork_ui::icon::icon;
use presswork_ui::page::{Page, Section, facts, rows};
use presswork_ui::widget::{dialog_button, note, text};
use presswork_ui::{size, space as gap, style};

use super::{App, Message, Positions, export_profiles};
use crate::data_file::DataFile;
use crate::file_panel::file_icon;
use crate::files::display_path;
use crate::i18n::FluentArgs;
use crate::menu;
use crate::word_count::word_text;
use crate::workspace::Workspace;

const SHARE_WIDTH: f32 = 160.0;
const SHARE_HEIGHT: f32 = 4.0;
/// The parts of the longest chapter.
const WHOLE: u16 = 1000;
const WORDS_WIDTH: f32 = 90.0;
const PAGE_WIDTH: f32 = 70.0;

#[cfg(test)]
const TEXT_IDS: [&str; 11] = [
    "local-book",
    "local-words",
    "local-pages",
    "local-chapter-count",
    "local-chapters",
    "local-no-chapters",
    "local-before",
    "local-page",
    "local-sources",
    "local-no-sources",
    "local-open-project",
];

impl App {
    pub(super) fn without_server(&self) -> Option<Element<'_, Message>> {
        let title = match self.workspace {
            Workspace::Plan => "local-chapters",
            Workspace::Research => "local-sources",
            _ => return None,
        };
        let action = |name: &str, item| {
            dialog_button(self.localizer.text(name), style::secondary)
                .on_press(Message::MenuItem(item))
        };
        let connect = action("menu-connect", menu::Item::Connect);
        if self.project.is_none() {
            let open = action("menu-open-folder", menu::Item::OpenFolder);
            let page = Page::new(self.localizer.text(self.workspace.text_id()))
                .push(text(self.localizer.text("local-open-project")))
                .push(row![open, connect].spacing(gap::S));
            return Some(page.view());
        }
        let list = Section::new(self.localizer.text(title));
        let content = if self.workspace == Workspace::Plan {
            self.chapter_page(list)
        } else {
            list.push(self.source_list()).into()
        };
        let page = self.page_of_the_book().control(connect);
        Some(page.push(content).view())
    }

    fn chapter_page<'a>(&'a self, chapters: Section<'a, Message>) -> Element<'a, Message> {
        let Some(words) = self.beside.words.document() else {
            return chapters.into();
        };
        let before = (words.before > 0).then(|| {
            let title = self.localizer.text("local-before");
            self.chapter_line(title, None, words.before, None)
        });
        let titled = words.chapters.iter().enumerate().map(|(index, chapter)| {
            let heading = &chapter.heading;
            let title = heading.number.as_ref().map_or_else(
                || heading.title.clone(),
                |number| format!("{number} {}", heading.title),
            );
            self.chapter_line(title, heading.page.as_deref(), chapter.words, Some(index))
        });
        let none = words.chapters.is_empty().then(|| {
            text(self.localizer.text("local-no-chapters"))
                .style(style::muted)
                .into()
        });
        let list = rows(before.into_iter().chain(titled).chain(none));
        let facts = self.book_facts(words.total(), words.chapters.len());
        columns(chapters.push(list), facts)
    }

    fn book_facts(&self, words: usize, chapters: usize) -> Section<'_, Message> {
        let number = |number| text(numbers::grouped(&self.localizer, number)).into();
        let known = [
            ("local-words", Some(words)),
            ("local-pages", self.page_count()),
            ("local-chapter-count", Some(chapters)),
        ];
        let known = known
            .into_iter()
            .filter_map(|(name, value)| Some((self.localizer.text(name), number(value?))));
        Section::new(self.localizer.text("local-book")).push(facts(known))
    }

    fn chapter_line(
        &self,
        title: String,
        page: Option<&str>,
        words: usize,
        chapter: Option<usize>,
    ) -> Element<'_, Message> {
        let page = page.map(|page| {
            let mut args = FluentArgs::new();
            args.set("page", page.to_owned());
            note(self.localizer.format("local-page", &args))
        });
        let at_the_end = |part| container(part).width(Fill).align_x(Horizontal::Right);
        let count = note(word_text(words, &self.localizer));
        let line = Cells::new(text(title))
            .cell(SHARE_WIDTH, 0, self.length_bar(words))
            .cell(WORDS_WIDTH, 2, at_the_end(column![count]))
            .cell(PAGE_WIDTH, 1, at_the_end(column![].push(page)));
        let padding = [gap::XS + gap::XXS, gap::S];
        let Some(chapter) = chapter else {
            return container(line).padding(padding).into();
        };
        button(Element::from(line))
            .width(Fill)
            .padding(padding)
            .style(style::list_item(false))
            .on_press(Message::ShowChapter(chapter))
            .into()
    }

    /// A bar with the length of a chapter. The bar of the longest chapter fills its cell.
    fn length_bar(&self, words: usize) -> Element<'_, Message> {
        let chapters: &[Chapter] = self
            .beside
            .words
            .document()
            .map_or(&[], |words| &words.chapters);
        let longest = chapters.iter().map(|chapter| chapter.words).max();
        let part = words * usize::from(WHOLE) / longest.unwrap_or_default().max(1);
        let part = u16::try_from(part).unwrap_or(WHOLE).clamp(1, WHOLE);
        let book = (self.project.as_ref()).map_or("", |project| project.manifest().name.as_str());
        let bar = container(space().width(FillPortion(part)).height(SHARE_HEIGHT))
            .style(fill_of_book(book));
        row![bar]
            .push((part < WHOLE).then(|| space().width(FillPortion(WHOLE - part))))
            .into()
    }

    pub(super) fn show_chapter(&mut self, index: usize) -> Task<Message> {
        let source = self
            .beside
            .words
            .document()
            .and_then(|words| words.chapters.get(index))
            .and_then(|chapter| chapter.heading.source.clone());
        self.show_source(source, Positions::Preview)
    }

    /// Finds the PDF files and the bibliographies of the project.
    pub(super) fn find_sources(&mut self) {
        self.beside.sources = self.project.as_ref().map_or_else(Vec::new, project_sources);
    }

    fn source_list(&self) -> Element<'_, Message> {
        let sources = &self.beside.sources;
        if sources.is_empty() {
            return text(self.localizer.text("local-no-sources"))
                .style(style::muted)
                .into();
        }
        rows(sources.iter().map(|file| {
            let shape = icon(file_icon(file)).size(size::ICON).style(style::muted);
            let line = row![shape, text(display_path(file)).width(Fill)]
                .spacing(gap::S)
                .align_y(Vertical::Center);
            button(line)
                .width(Fill)
                .padding([gap::XS + gap::XXS, gap::S])
                .style(style::list_item(false))
                .on_press(Message::ShowSource(file.clone()))
                .into()
        }))
    }

    pub(super) fn show_project_source(&mut self, file: PathBuf) -> Task<Message> {
        let workspace = self.select_workspace(Workspace::Write);
        let open = self.file_message(crate::file_panel::Message::Open(file));
        Task::batch([workspace, open])
    }
}

fn project_sources(project: &Project) -> Vec<PathBuf> {
    let main = &project.manifest().main;
    let (profiles, _) = export_profiles(project);
    let made: Vec<PathBuf> = profiles
        .iter()
        .map(|profile| profile.template(main))
        .collect();
    let is_source = |file: &&PathBuf| !made.contains(file) && is_source(project.root(), file);
    project.files().iter().filter(is_source).cloned().collect()
}

fn is_source(root: &Path, file: &Path) -> bool {
    let is_pdf = file
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
    let format = file
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(ImportFormat::of);
    match format {
        None => is_pdf,
        Some(ImportFormat::BibLatex) => true,
        // Most YAML files are not bibliographies.
        Some(ImportFormat::Hayagriva) => fs::read_to_string(root.join(file))
            .is_ok_and(|text| DataFile::read(file, &text).is_some_and(|data| data.has_works())),
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::super::send;
    use super::*;
    use crate::i18n::Localizer;

    fn app() -> App {
        App::with_toolchains(presswork_log::LogStore::with_capacity(10), None)
    }

    fn opened(text: &str, files: &[&str]) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        let manifest = "[project]\nname = \"The Book\"\n";
        fs::write(folder.path().join("presswork.toml"), manifest).unwrap();
        fs::write(folder.path().join("main.typ"), text).unwrap();
        for file in files {
            fs::write(folder.path().join(file), "").unwrap();
        }
        let mut app = app();
        let root = folder.path().to_path_buf();
        send(&mut app, Message::FolderPicked(Some(root)));
        app.compile_now();
        (app, folder)
    }

    fn shows(app: &App, words: &str) -> bool {
        simulator(app.view()).find(words).is_ok()
    }

    fn click(app: &mut App, words: &str) {
        let mut ui = simulator(app.view());
        ui.click(words).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(app, message);
        }
    }

    #[test]
    fn each_text_of_the_local_pages_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_plan_shows_the_chapters_with_their_words() {
        let text = "For Ann.\n#pagebreak()\n= Paper\nGood paper.\n#pagebreak()\n= Ink\nDry it.";
        let (mut app, _folder) = opened(text, &[]);
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));

        for words in [
            "The Book",
            "Chapters",
            "Before the first chapter",
            "2 words",
            "Paper",
            "3 words",
            "Page 2",
            "Ink",
            "Page 3",
            "Connect to a server\u{2026}",
        ] {
            assert!(shows(&app, words), "{words} is not in the plan");
        }
        click(&mut app, "Ink");

        assert_eq!(app.workspace, Workspace::Write);
        assert_eq!(app.cursor().offset(), text.rfind("= Ink").unwrap() + 5);
    }

    #[test]
    fn a_text_without_headings_has_no_chapters_in_the_plan() {
        let (mut app, _folder) = opened("Only two.", &[]);
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));

        assert!(shows(&app, "The document has no headings."));
    }

    #[test]
    fn research_lists_the_sources_of_the_project_and_not_its_exports() {
        let files = [
            "notes.PDF",
            "main.pdf",
            "works.bib",
            "image.png",
            "plates.yml",
        ];
        let (mut app, _folder) = opened("Text.", &files);
        send(&mut app, Message::SelectWorkspace(Workspace::Research));

        assert!(shows(&app, "Sources"));
        assert_eq!(
            app.beside.sources,
            [Path::new("notes.PDF"), Path::new("works.bib")]
        );
        click(&mut app, "works.bib");

        assert_eq!(app.workspace, Workspace::Write);
        assert_eq!(app.file.as_deref(), Some(Path::new("works.bib")));
        send(&mut app, Message::ShowSource(PathBuf::from("notes.PDF")));
        assert!(app.beside.source.is_some());
    }

    #[test]
    fn a_yaml_file_with_works_is_a_source() {
        let (mut app, folder) = opened("Text.", &[]);
        let work = "faraday:\n  type: book\n  title: The Chemical History of a Candle\n";
        fs::write(folder.path().join("works.yaml"), work).unwrap();
        fs::write(folder.path().join("plates.yml"), "- A lighted taper\n").unwrap();
        app.refresh_files();

        send(&mut app, Message::SelectWorkspace(Workspace::Research));

        assert_eq!(app.beside.sources, [Path::new("works.yaml")]);
    }

    #[test]
    fn a_picture_opens_beside_the_text() {
        let (mut app, _folder) = opened("Text.", &["taper.png", "notes.pdf"]);
        for file in ["taper.png", "notes.pdf", "taper.png"] {
            let open = crate::file_panel::Message::Open(PathBuf::from(file));
            send(&mut app, Message::Files(open));

            assert_eq!(app.source_title(), Some(file));
        }
        assert_eq!(app.file.as_deref(), Some(Path::new("main.typ")));
    }

    #[test]
    fn a_project_without_sources_tells_it() {
        let (mut app, _folder) = opened("Text.", &[]);
        send(&mut app, Message::SelectWorkspace(Workspace::Research));

        assert!(shows(
            &app,
            "The project has no PDF files and no bibliography."
        ));
    }

    #[test]
    fn without_a_project_both_pages_open_one() {
        let mut app = app();
        for workspace in [Workspace::Plan, Workspace::Research] {
            send(&mut app, Message::SelectWorkspace(workspace));

            let mut ui = simulator(app.without_server().unwrap());
            ui.click("Open folder\u{2026}").unwrap();
            assert!(
                ui.into_messages()
                    .any(|message| matches!(message, Message::MenuItem(menu::Item::OpenFolder)))
            );
        }
    }
    #[test]
    fn files_marks_a_picture_only_while_it_is_open() {
        let (mut app, _folder) = opened("Text.", &["taper.png"]);
        let open = crate::file_panel::Message::Open(PathBuf::from("taper.png"));
        send(&mut app, Message::Files(open));
        assert_eq!(app.file_panel.selected(), Some(Path::new("taper.png")));

        send(&mut app, Message::Pane(crate::app::Pane::Docs));

        assert_eq!(app.file_panel.selected(), None);
    }
}
