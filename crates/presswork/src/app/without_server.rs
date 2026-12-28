use std::fs;
use std::path::{Path, PathBuf};

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row};
use iced::{Element, Fill, Task};
use presswork_library::ImportFormat;
use presswork_project::Project;
use presswork_typst::Chapter;
use presswork_ui::style;
use presswork_ui::widget::text;
use presswork_ui::widget::{scrollable, small_button};
use presswork_ui::{font, font_size, line_height, space as gap};

use super::{App, Message, Positions, export_profiles};
use crate::data_file::DataFile;
use crate::files::display_path;
use crate::i18n::FluentArgs;
use crate::menu;
use crate::task_list::LIST_WIDTH;
use crate::word_count::word_text;
use crate::workspace::Workspace;

const PAGE_WIDTH: f32 = 80.0;
const WORDS_WIDTH: f32 = 110.0;

#[cfg(test)]
const TEXT_IDS: [&str; 7] = [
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
        let (title, list, about) = match self.workspace {
            Workspace::Plan => (
                "local-chapters",
                self.chapter_list(),
                "workspace-plan-description",
            ),
            Workspace::Research => (
                "local-sources",
                self.source_list(),
                "workspace-research-description",
            ),
            _ => return None,
        };
        let action = |name: &str, item| {
            small_button(self.localizer.text(name), style::secondary)
                .on_press(Message::MenuItem(item))
        };
        let connect = action("menu-connect", menu::Item::Connect);
        let about = text(self.localizer.text(about)).style(style::muted);
        let mut content = column![].spacing(gap::M).width(LIST_WIDTH);
        if let Some(project) = &self.project {
            let mut args = FluentArgs::new();
            args.set("project", project.manifest().name.clone());
            let title = text(self.localizer.format(title, &args))
                .font(font::UI_SEMIBOLD)
                .size(font_size::TITLE)
                .line_height(line_height::TITLE);
            content = content
                .push(title)
                .push(scrollable(list).height(Fill))
                .push(row![container(about).width(Fill), connect].align_y(Vertical::Center));
        } else {
            let open = action("menu-open-folder", menu::Item::OpenFolder);
            content = content
                .push(text(self.localizer.text("local-open-project")))
                .push(about)
                .push(row![open, connect].spacing(gap::S));
        }
        Some(
            container(content)
                .center_x(Fill)
                .padding(gap::XL)
                .height(Fill)
                .style(style::page)
                .into(),
        )
    }

    fn chapter_list(&self) -> Element<'_, Message> {
        let words = self.beside.words.document();
        let before = words.filter(|words| words.before > 0).map(|words| {
            self.chapter_line(
                self.localizer.text("local-before"),
                None,
                words.before,
                None,
            )
        });
        let chapters: &[Chapter] = words.map_or(&[], |words| &words.chapters);
        if chapters.is_empty() {
            let mut list = column![].push(before);
            if words.is_some() {
                list =
                    list.push(text(self.localizer.text("local-no-chapters")).style(style::muted));
            }
            return list.spacing(gap::S).into();
        }
        let rows = chapters.iter().enumerate().map(|(index, chapter)| {
            let heading = &chapter.heading;
            let title = heading.number.as_ref().map_or_else(
                || heading.title.clone(),
                |number| format!("{number} {}", heading.title),
            );
            self.chapter_line(title, heading.page.as_deref(), chapter.words, Some(index))
        });
        column![].push(before).extend(rows).into()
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
            text(self.localizer.format("local-page", &args))
                .size(font_size::SMALL)
                .style(style::muted)
        });
        let line = row![
            text(title).width(Fill),
            container(text(word_text(words, &self.localizer)).size(font_size::SMALL))
                .align_right(WORDS_WIDTH),
            container(column![].push(page)).align_right(PAGE_WIDTH),
        ]
        .align_y(Vertical::Center);
        let padding = [gap::XS, gap::S];
        let Some(chapter) = chapter else {
            return container(line).padding(padding).into();
        };
        button(line)
            .width(Fill)
            .padding(padding)
            .style(style::list_item(false))
            .on_press(Message::ShowChapter(chapter))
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
        column(sources.iter().map(|file| {
            button(text(display_path(file)))
                .width(Fill)
                .padding([gap::XS, gap::S])
                .style(style::list_item(false))
                .on_press(Message::ShowSource(file.clone()))
                .into()
        }))
        .into()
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
            "Chapters · The Book",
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

        assert!(shows(&app, "Sources · The Book"));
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
