use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use iced::task::Handle;
use iced::{Element, Task};
use presswork_preview::{Action, Preview, Rendered};
use presswork_python_ide::Service;
use presswork_toolchain::PackageFolders;
use presswork_typst::{Analysis, Jump, Output, PagePoint, Resized, SourceRange};

use super::archive::Archiving;
use super::compiling::{first_error, lasting_problem, preview_words, problem_text};
use super::drafts::Drafting;
use super::editor_menu::TextMenu;
use super::git_packages::GitSource;
use super::lifting::Lifting;
use super::quotations::QuoteSearch;
use super::reader_window::ReaderWindow;
use super::scan_fixes::Read;
use super::team_packages::TeamSource;
use super::{App, Message, Pane, Positions};
use crate::compiler;
use crate::corrections_panel::CorrectionsPanel;
use crate::cover_panel::CoverPanel;
use crate::data_file::Checks;
use crate::files;
use crate::i18n::{FluentArgs, Localizer};
use crate::pace::Watch;
use crate::panes::Panes;
use crate::pdf_view::PdfView;
use crate::picture_view::PictureView;
use crate::price_view::PriceView;
use crate::reading_places::ReadingPlaces;
use crate::test_panel::TestPanel;
use crate::text_recognition::TextRecognition;
use crate::trusted::TrustedProjects;
use crate::versions::Versions;
use crate::word_count::WordCount;
use crate::workspace::Workspace;

use super::page_tests::WaitingExports;

#[derive(Debug, Clone)]
pub(crate) enum DocumentMessage {
    Compiled(u64, Option<Arc<Output>>),
    Preview(Action),
    Rendered(Rendered),
}

#[derive(Debug, Default)]
pub(super) struct Beside {
    pub(super) document: DocumentPreview,
    pub(super) source: Option<PdfView>,
    pub(super) picture: Option<PictureView>,
    /// The files that the Research workspace lists.
    pub(super) sources: Vec<PathBuf>,
    pub(super) recognition: TextRecognition,
    pub(super) versions: Versions,
    pub(super) words: WordCount,
    pub(super) data: Checks,
    pub(super) python: Service,
    /// The check that waits for a pause in the typing.
    pub(super) python_check: Option<Handle>,
    pub(super) tests: TestPanel,
    pub(super) cover: CoverPanel,
    pub(super) shops: crate::shop_panel::ShopPanel,
    pub(super) trusted: TrustedProjects,
    /// The folders with packages that the person works on.
    pub(super) package_folders: PackageFolders,
    pub(super) git: GitSource,
    pub(super) team: TeamSource,
    pub(super) waiting: WaitingExports,
    pub(super) price: PriceView,
    pub(super) lifting: Option<Lifting>,
    /// The notice about a save that failed.
    pub(super) save_problem: Option<String>,
    pub(super) panes: Panes,
    pub(super) text_menu: TextMenu,
    /// The time at which a person closed the notice about a busy computer.
    pub(super) busy_closed: Option<Instant>,
    /// The text that the person cut last.
    pub(super) last_cut: String,
    pub(super) quote_search: QuoteSearch,
    pub(super) reading: ReadingPlaces,
    /// The folder for the text changes that the server does not have.
    pub(super) unsent_texts: Option<PathBuf>,
    pub(super) reader_window: Option<ReaderWindow>,
    pub(super) pace: Watch,
    pub(super) archiving: Archiving,
    pub(super) drafting: Drafting,
    pub(super) corrections: CorrectionsPanel,
    pub(super) scan_fixes: Option<Read>,
}

#[derive(Debug, Default)]
pub(super) struct DocumentPreview {
    file: Option<PathBuf>,
    book: Option<Arc<Output>>,
    preview: Preview,
    analysis: Option<Analysis>,
    problem: Option<SourceRange>,
    run: u64,
    is_running: bool,
}

impl DocumentPreview {
    pub(super) fn keeps_position(&self) -> bool {
        self.preview.keeps_position()
    }

    pub(super) fn layout_shown(&mut self) {
        self.preview.layout_shown();
    }

    fn show(&mut self, output: &Output, localizer: &Localizer) -> Task<Action> {
        self.preview.show(output, compiler::SCALE);
        let error = first_error(output);
        let waits = self.preview.set_problem(
            error.map(|error| problem_text(localizer, error, self.file.as_deref(), error.line)),
        );
        self.problem = error.and_then(|error| self.source(error.source.clone()?));
        if output.has_pages() {
            self.analysis.clone_from(&output.analysis);
        }
        lasting_problem(waits)
    }

    fn source(&self, source: SourceRange) -> Option<SourceRange> {
        match source {
            SourceRange::Main(range) => Some(SourceRange::File(self.file.clone()?, range)),
            source @ SourceRange::File(..) => Some(source),
        }
    }

    fn render(&mut self) -> Task<Message> {
        self.preview
            .render(|rendered| Message::Document(DocumentMessage::Rendered(rendered)))
    }
}

impl App {
    fn open_document(&self) -> Option<PathBuf> {
        let file = self.file.as_ref()?;
        let manifest = self.project.as_ref()?.manifest();
        let is_document = manifest
            .exports
            .iter()
            .any(|profile| profile.main.as_ref() == Some(file));
        let is_seen = self.workspace == Workspace::Write && self.shows_pane(Pane::Preview);
        (is_document && is_seen && *file != manifest.main).then(|| file.clone())
    }

    pub(super) fn follow_document(&mut self) -> Task<Message> {
        let file = self.open_document();
        if file != self.beside.document.file {
            self.beside.document = DocumentPreview {
                file: file.clone(),
                run: self.beside.document.run + 1,
                ..DocumentPreview::default()
            };
        }
        let (Some(file), Some(book)) = (file, self.compiled.clone()) else {
            return Task::none();
        };
        let document = &mut self.beside.document;
        let is_current = document
            .book
            .as_ref()
            .is_some_and(|known| Arc::ptr_eq(known, &book));
        if is_current || document.is_running {
            return Task::none();
        }
        document.book = Some(Arc::clone(&book));
        document.run += 1;
        let run = document.run;
        let (sender, receiver) = futures::channel::oneshot::channel();
        let spawned = presswork_typst::thread("document").spawn(move || {
            let _ = sender.send(book.document_of(&file).map(Arc::new));
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "The document thread did not start");
            return Task::none();
        }
        document.is_running = true;
        Task::perform(
            async move { receiver.await.ok().flatten() },
            move |output| Message::Document(DocumentMessage::Compiled(run, output)),
        )
    }

    #[cfg(test)]
    pub(crate) fn draw_document_now(&mut self) {
        let made = self
            .beside
            .document
            .file
            .as_ref()
            .zip(self.compiled.as_ref())
            .and_then(|(file, book)| book.document_of(file));
        let message = DocumentMessage::Compiled(self.beside.document.run, made.map(Arc::new));
        super::send(self, Message::Document(message));
        self.beside.document.preview.render_now();
    }

    pub(super) fn document_message(&mut self, message: DocumentMessage) -> Task<Message> {
        match message {
            DocumentMessage::Compiled(run, output) => {
                if run != self.beside.document.run {
                    return Task::none();
                }
                self.beside.document.is_running = false;
                if let Some(output) = output {
                    let problem = self
                        .beside
                        .document
                        .show(&output, &self.localizer)
                        .map(|action| Message::Document(DocumentMessage::Preview(action)));
                    return Task::batch([problem, self.beside.document.render()]);
                }
            }
            DocumentMessage::Rendered(rendered) => self.beside.document.preview.rendered(rendered),
            DocumentMessage::Preview(action) => {
                let done = self.document_action(action);
                return Task::batch([done, self.beside.document.render()]);
            }
        }
        self.beside.document.render()
    }

    fn document_action(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::Click(point) | Action::GoToSource(point) => self.go_to_document_source(point),
            Action::ShowProblem => {
                let problem = self.beside.document.problem.clone();
                self.show_source(problem, Positions::Preview)
            }
            Action::Resize(resized) => match self.beside.document.source(resized.source) {
                Some(source) => self.resize_picture(Resized { source, ..resized }),
                None => Task::none(),
            },
            Action::GoToPage(page) => self.beside.document.preview.go_to_page(page),
            Action::Thumbnails => self.beside.document.preview.show_or_hide_thumbnails(),
            Action::Scrolled(viewport) => self.beside.document.preview.scrolled(viewport),
            Action::Detach => self.detach_preview(),
            Action::Attach | Action::Comments | Action::OpenComment(_) => Task::none(),
            action => {
                self.beside.document.preview.perform(&action);
                Task::none()
            }
        }
    }

    fn go_to_document_source(&mut self, point: PagePoint) -> Task<Message> {
        let jump = self
            .beside
            .document
            .analysis
            .as_ref()
            .and_then(|analysis| analysis.jump_from_click(point));
        let source = match jump {
            Some(Jump::Main(offset)) => self
                .beside
                .document
                .source(SourceRange::Main(offset..offset)),
            Some(Jump::File(file, offset)) => Some(SourceRange::File(file, offset..offset)),
            Some(Jump::Page(target)) => {
                return self
                    .beside
                    .document
                    .preview
                    .show_point(target, Instant::now());
            }
            None => None,
        };
        self.show_source(source, Positions::Preview)
    }

    pub(super) fn document_area(&self) -> Option<Element<'_, Message>> {
        self.beside.document.file.as_ref()?;
        let words = preview_words(&self.localizer, self.localizer.text("preview-empty"));
        Some(self.beside.document.preview.view(words, |action| {
            Message::Document(DocumentMessage::Preview(action))
        }))
    }

    pub(super) fn preview_title(&self) -> String {
        match &self.beside.document.file {
            Some(file) if self.pane == Pane::Preview => {
                let mut args = FluentArgs::new();
                args.set("file", files::display_path(file));
                self.localizer.format("pane-preview-of", &args)
            }
            _ => match self.source_title() {
                Some(title) if self.pane == Pane::Source => title.to_owned(),
                _ => self.localizer.text(self.pane.text_id()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::super::send;
    use super::*;

    const MANIFEST: &str = "[project]\nname = \"The Book\"\n\n[[export]]\nname = \"print\"\n\n\
                            [[export]]\nname = \"cover\"\nmain = \"cover.typ\"\n";
    const COVER: &str = "#set page(width: 40mm, height: 30mm)\nPages: #sys.inputs.pages\n";

    fn opened() -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("presswork.toml", MANIFEST),
            ("main.typ", "One.\n#pagebreak()\nTwo."),
            ("cover.typ", COVER),
            ("other.typ", "Not a document."),
        ] {
            fs::write(folder.path().join(name), text).unwrap();
        }
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        app.compile_now();
        (app, folder)
    }

    fn show(app: &mut App, file: &str) {
        assert!(app.open_file(Path::new(file)));
        send(app, Message::Escape);
    }

    fn act(app: &mut App, action: Action) {
        send(app, Message::Document(DocumentMessage::Preview(action)));
    }

    #[test]
    fn the_preview_shows_the_open_document_with_the_page_count() {
        let (mut app, _folder) = opened();
        assert!(app.document_area().is_none());
        assert_eq!(app.preview_title(), "Preview");

        show(&mut app, "cover.typ");
        app.draw_document_now();

        assert!(app.document_area().is_some());
        assert_eq!(app.preview_title(), "Preview of cover.typ");
        assert_eq!(app.beside.document.preview.page_count(), 1);
        assert!(app.beside.document.problem.is_none());
        assert_eq!(app.preview.page_count(), 2);

        show(&mut app, "other.typ");
        assert!(app.document_area().is_none());
    }

    #[test]
    fn a_new_compilation_draws_the_document_again() {
        let (mut app, _folder) = opened();
        show(&mut app, "cover.typ");
        assert!(app.beside.document.is_running);
        app.draw_document_now();
        assert!(!app.beside.document.is_running);
        let run = app.beside.document.run;

        app.compile_now();

        assert!(app.beside.document.is_running && app.beside.document.run > run);
        send(
            &mut app,
            Message::Document(DocumentMessage::Compiled(run, None)),
        );
        assert!(app.beside.document.is_running);
    }

    #[test]
    fn an_error_keeps_the_pages_and_goes_to_its_place() {
        let (mut app, _folder) = opened();
        show(&mut app, "cover.typ");
        app.draw_document_now();
        let end = COVER.len();
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::MoveTo {
                position: presswork_text::Position::new(end),
                extend: false,
                goal: None,
            }),
        );
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::Insert("#unknown".to_owned())),
        );
        app.compile_now();
        app.draw_document_now();

        assert_eq!(app.beside.document.preview.page_count(), 1);
        assert_eq!(
            app.beside.document.problem,
            Some(SourceRange::File(
                PathBuf::from("cover.typ"),
                end + 1..end + 8
            ))
        );
        act(&mut app, Action::ShowProblem);
        assert_eq!(app.file.as_deref(), Some(Path::new("cover.typ")));
        let selected = app.editor.document().selection().primary();
        assert_eq!(selected.start().offset(), end + 1);
    }

    #[test]
    fn a_click_on_the_document_goes_to_its_source() {
        let (mut app, _folder) = opened();
        show(&mut app, "cover.typ");
        app.draw_document_now();
        let points = app
            .beside
            .document
            .analysis
            .as_ref()
            .unwrap()
            .jump_from_cursor(None, COVER.find("Pages").unwrap() + 2);

        act(&mut app, Action::Click(points[0]));

        let cursor = app.cursor().offset();
        let line = COVER.find("Pages").unwrap();
        assert!((line..line + 8).contains(&cursor), "{cursor}");
        act(&mut app, Action::ZoomIn);
        act(&mut app, Action::GoToPage(0));
        act(&mut app, Action::Comments);
        assert!(app.document_area().is_some());
    }

    #[test]
    fn a_new_size_of_a_picture_changes_the_document() {
        let (mut app, folder) = opened();
        let cover = "#set page(width: 40mm, height: 30mm)\n#image(\"ink.svg\", width: 10mm)\n";
        let ink = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40pt\" height=\"20pt\">\
                   <rect width=\"40\" height=\"20\"/></svg>";
        fs::write(folder.path().join("cover.typ"), cover).unwrap();
        fs::write(folder.path().join("ink.svg"), ink).unwrap();
        show(&mut app, "cover.typ");
        app.compile_now();
        app.draw_document_now();
        let picture = &app.beside.document.analysis.as_ref().unwrap().pictures(0)[0];
        let resized = picture.resized(picture.area.width * 1.5);

        act(&mut app, Action::Resize(resized));

        assert_eq!(app.file.as_deref(), Some(Path::new("cover.typ")));
        let text = app.editor.document().buffer().to_string();
        assert_eq!(text, cover.replace("10mm", "15mm"));
    }
}
