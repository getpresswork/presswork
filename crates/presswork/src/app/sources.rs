use std::path::Path;

use iced::{Element, Task};
use presswork_editor::Action;

use super::reader_window::Reader;
use super::{App, Message, Pane};
use crate::files::display_path;
use crate::library_view::LibraryView;
use crate::pdf_view::{self, PdfView, Recognition, Spot};
use crate::picture_view::PictureView;
use crate::text_recognition;
use crate::toolchain_panel::sentence;
use crate::workspace::Workspace;

impl App {
    pub(super) fn has_source(&self) -> bool {
        self.beside.picture.is_some()
            || self.beside.source.is_some()
            || self.library.as_ref().is_some_and(LibraryView::has_reader)
    }

    pub(super) fn source_title(&self) -> Option<&str> {
        if let Some(picture) = &self.beside.picture {
            return Some(picture.title());
        }
        self.reader_title(self.reader_in_pane()?)
    }

    pub(super) fn source_area(&self) -> Option<Element<'_, Message>> {
        if let Some(picture) = &self.beside.picture {
            return Some(picture.view(&self.localizer));
        }
        if let Some(reader) = self.reader_in_pane() {
            return self.reader_pages(reader, Spot::Beside);
        }
        None
    }

    pub(super) fn open_picture(&mut self, file: &Path) -> Task<Message> {
        let Some(project) = &self.project else {
            return Task::none();
        };
        let (picture, draw) = PictureView::open(display_path(file), project.root().join(file));
        self.beside.picture = Some(picture);
        Task::batch([
            draw.map(Message::PictureDrawn),
            self.show_pane(Pane::Source),
        ])
    }

    pub(super) fn open_pdf(&mut self, file: &Path) -> Task<Message> {
        let Some(project) = &self.project else {
            return Task::none();
        };
        let read = PdfView::read_file(project.root().join(file)).map(Message::Source);
        let title = display_path(file);
        self.beside.picture = None;
        let shown = self.beside.source.as_ref().map(PdfView::title);
        if shown == Some(title.as_str()) {
            return Task::batch([read, self.show_project_file()]);
        }
        let mut source = PdfView::local(title);
        self.beside
            .recognition
            .set_data_folder(self.toolchains.data_folder());
        let recognition = &mut self.beside.recognition;
        let engine = match recognition.engine() {
            Some(engine) => source.set_engine(engine).map(Message::Source),
            None if recognition.has_files() => {
                source.set_recognition(Recognition::Loading);
                recognition.load().map(Message::Recognition)
            }
            None => Task::none(),
        };
        self.beside.source = Some(source);
        self.beside.scan_fixes = None;
        Task::batch([read, engine, self.show_project_file()])
    }

    fn load_recognition(&mut self) -> Task<Message> {
        if let Some(source) = &mut self.beside.source {
            source.set_recognition(Recognition::Loading);
        }
        self.beside.recognition.load().map(Message::Recognition)
    }

    pub(super) fn recognition_message(
        &mut self,
        message: text_recognition::Message,
    ) -> Task<Message> {
        let text_recognition::Message::Loaded(loaded) = message;
        if let Err(error) = &loaded {
            tracing::warn!(%error, "The text recognition did not start");
        }
        self.beside
            .recognition
            .finish(loaded.as_ref().ok().cloned());
        let Some(source) = &mut self.beside.source else {
            return Task::none();
        };
        match loaded {
            Ok(engine) => source.set_engine(engine).map(Message::Source),
            Err(error) => {
                source.set_recognition(Recognition::Failed(sentence(&error)));
                Task::none()
            }
        }
    }

    pub(super) fn source_message(&mut self, message: pdf_view::Message) -> Task<Message> {
        if let Some(source) = &mut self.beside.source {
            source.set_dictionaries(self.proofreader.dictionaries());
        }
        match message {
            pdf_view::Message::Insert => return self.insert_from_source(Reader::Project),
            pdf_view::Message::Lift => return self.start_lift(Reader::Project),
            pdf_view::Message::Lifted(cutout) => return self.open_lift(Reader::Project, cutout),
            pdf_view::Message::Show(spot) => return self.move_reader(Reader::Project, spot),
            pdf_view::Message::KeepFix(fix) => return self.keep_scan_fix(fix),
            pdf_view::Message::Dictionaries => return self.open_dictionaries(),
            pdf_view::Message::Recognize => return self.load_recognition(),
            pdf_view::Message::OpenAddress(address) => {
                (self.opener.link)(&address);
                return Task::none();
            }
            _ => {}
        }
        match &mut self.beside.source {
            Some(source) => source.update(message).map(Message::Source),
            None => Task::none(),
        }
    }

    pub(super) fn insert_from_source(&mut self, reader: Reader) -> Task<Message> {
        let found = match reader {
            Reader::Project => self.beside.source.as_ref().and_then(PdfView::insertion),
            Reader::Library => self.library.as_ref().and_then(LibraryView::insertion),
        };
        let Some(found) = found else {
            return self.tell("reader-no-text");
        };
        if !self.edits_typst() {
            return self.tell("design-needs-typst");
        }
        let mut words = found.text;
        if found.is_page {
            words.insert_str(0, self.new_lines(found.starts_paragraph));
        }
        self.show_workspace(Workspace::Write);
        let inserted = self.edit(Action::Insert(words));
        let next = if found.is_page {
            self.show_next_page(reader)
        } else {
            Task::none()
        };
        Task::batch([inserted, next, self.request_compile()])
    }

    /// The line ends that a text needs before it, to start on its own line at the cursor.
    pub(super) fn new_lines(&self, starts_paragraph: bool) -> &'static str {
        let document = self.editor.document();
        let text = document.buffer().text();
        let before = &text[..document.selection().primary().start().offset()];
        if before.trim().is_empty() || before.ends_with("\n\n") {
            ""
        } else if starts_paragraph && !before.ends_with('\n') {
            "\n\n"
        } else if starts_paragraph || !before.ends_with('\n') {
            "\n"
        } else {
            ""
        }
    }

    fn show_next_page(&mut self, reader: Reader) -> Task<Message> {
        let next = match reader {
            Reader::Project => {
                let source = self.beside.source.as_mut();
                source.map(|source| source.show_next_page().map(Message::Source))
            }
            Reader::Library => {
                let library = self.library.as_mut();
                library.map(|library| library.show_next_page().map(Message::Library))
            }
        };
        next.unwrap_or_else(Task::none)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::fs;

    use presswork_api::{Edition, Work};
    use presswork_client::Api;
    use uuid::Uuid;

    use super::super::send;
    use super::*;
    use crate::library_view;
    use crate::live_session::LiveSession;
    use crate::server_dialog::Connection;

    const EDITION: Uuid = Uuid::from_u128(5);

    fn work() -> Work {
        Work {
            id: Uuid::from_u128(4),
            organization_id: Uuid::from_u128(1),
            key: "field-notes".to_owned(),
            title: "Field Notes".to_owned(),
            creators: Vec::new(),
            entry: String::new(),
            editions: vec![Edition {
                id: EDITION,
                year: Some(1455),
                publisher: String::new(),
                language: String::new(),
                translators: Vec::new(),
                standard: true,
                corrections: Vec::new(),
                file: None,
            }],
        }
    }

    pub(in crate::app) fn reader(app: &mut App, message: pdf_view::Message) {
        let mut waiting = vec![Message::Library(library_view::Message::Reader(
            EDITION, message,
        ))];
        while let Some(message) = waiting.pop() {
            waiting.extend(crate::testing::run_task(app.update(message)));
        }
    }

    pub(in crate::app) fn opened(text: &str) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), text).unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        app.live = Some(LiveSession::new(Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }));
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        app.library = Some(LibraryView::new(
            Uuid::from_u128(1),
            "Field Press".to_owned(),
        ));
        for message in [
            library_view::Message::Loaded(Ok(vec![work()])),
            library_view::Message::Read(EDITION, None),
        ] {
            send(&mut app, Message::Library(message));
        }
        (app, folder)
    }

    pub(in crate::app) fn with_pages(app: &mut App) {
        let page = |lines: &[&str]| presswork_ocr::testing::lines(lines);
        let file = presswork_ocr::testing::pdf(&[
            page(&["Good books cost $5 and", "start with good paper."]),
            page(&["The ink must dry."]),
        ]);
        let reading = presswork_ocr::PdfReader::open(file).unwrap();
        reader(app, pdf_view::Message::Opened(Ok(reading)));
    }

    pub(in crate::app) fn text(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    #[test]
    fn the_source_shows_next_to_the_text_until_the_reader_closes() {
        let (mut app, _folder) = opened("");
        assert!(app.has_source());

        reader(&mut app, pdf_view::Message::Show(Spot::Beside));

        assert_eq!((app.workspace, app.pane), (Workspace::Write, Pane::Source));
        assert_eq!(app.preview_title(), "Field Notes");
        reader(&mut app, pdf_view::Message::Close);
        assert!(!app.has_source());
        assert_eq!(app.pane, Pane::Preview);
    }

    #[test]
    fn the_text_of_each_page_goes_into_the_document() {
        let (mut app, _folder) = opened("");
        reader(&mut app, pdf_view::Message::Insert);
        assert_eq!(app.notice, Some(app.localizer.text("reader-no-text")));
        with_pages(&mut app);

        reader(&mut app, pdf_view::Message::Insert);
        reader(&mut app, pdf_view::Message::Insert);

        assert_eq!(
            text(&app),
            "// Field Notes, p. 1\nGood books cost \\$5 and start with good paper.\n\n\
             // Field Notes, p. 2\nThe ink must dry.\n"
        );
        assert_eq!(app.workspace, Workspace::Write);
    }

    fn run(app: &mut App, message: Message) {
        let mut waiting = vec![message];
        while let Some(message) = waiting.pop() {
            waiting.extend(crate::testing::run_task(app.update(message)));
        }
    }

    #[test]
    fn a_pdf_file_of_the_project_opens_next_to_the_text() {
        let (mut app, folder) = opened("Text.");
        app.library = None;
        let pages = [presswork_ocr::testing::lines(&["Good paper."])];
        let file = presswork_ocr::testing::pdf(&pages);
        fs::create_dir(folder.path().join("sources")).unwrap();
        fs::write(folder.path().join("sources").join("scan.pdf"), file).unwrap();
        let open = crate::file_panel::Message::Open(Path::new("sources").join("scan.pdf"));

        let _ = app.update(Message::Files(open));

        assert_eq!(app.pane, Pane::Source);
        assert_eq!(app.preview_title(), "sources/scan.pdf");
        let bytes = fs::read(folder.path().join("sources").join("scan.pdf")).unwrap();
        let reading = presswork_ocr::PdfReader::open(bytes).unwrap();
        run(
            &mut app,
            Message::Source(pdf_view::Message::Opened(Ok(reading))),
        );
        run(&mut app, Message::Source(pdf_view::Message::Insert));
        assert!(text(&app).contains("// sources/scan.pdf, p. 1\nGood paper.\n"));

        app.beside.source = None;
        assert!(!app.has_source());
        run(&mut app, Message::Source(pdf_view::Message::ZoomIn));
    }

    #[test]
    fn the_table_of_contents_keeps_the_page_in_view() {
        let (mut app, folder) = opened("Text.");
        app.library = None;
        let pages: Vec<String> = (1..=6)
            .map(|page| presswork_ocr::testing::lines(&[&format!("Page {page} of the notes.")]))
            .collect();
        let outline = "/Outlines << /First << /Title (Ink) /Dest [6 0 R /Fit] >> >>";
        let file = presswork_ocr::testing::pdf_with_catalog(&pages, outline);
        fs::write(folder.path().join("scan.pdf"), &file).unwrap();
        let open = crate::file_panel::Message::Open(Path::new("scan.pdf").to_path_buf());
        let _ = app.update(Message::Files(open));
        let reading = presswork_ocr::PdfReader::open(file).unwrap();
        let source = |message| Message::Source(message);
        run(&mut app, source(pdf_view::Message::Opened(Ok(reading))));
        let mut hands = crate::testing::Hands::on(app);
        hands.redraw();
        hands.tell(source(pdf_view::Message::PageInput("4".to_owned())));
        hands.tell(source(pdf_view::Message::GoToPage));
        hands.redraw();
        hands.redraw();
        let page = |hands: &crate::testing::Hands| hands.app.beside.source.as_ref().unwrap().page();
        assert_eq!(page(&hands), 4);

        let toggle = crate::pdf_contents::Message::Toggle;
        hands.does(source(pdf_view::Message::Contents(toggle)));
        hands.redraw();
        hands.redraw();

        assert_eq!(page(&hands), 4);
    }

    fn shows(app: &App, words: &str) -> bool {
        iced_test::simulator(app.source_area().unwrap())
            .find(words)
            .is_ok()
    }

    #[test]
    fn a_pdf_file_that_opens_again_stays_on_the_screen() {
        let (mut app, folder) = opened("");
        let file = Path::new("proof.pdf");
        let pages = presswork_ocr::testing::pdf(&[presswork_ocr::testing::lines(&["Paper."])]);
        fs::write(folder.path().join(file), &pages).unwrap();
        let _ = app.open_pdf(file);
        assert!(crate::testing::waits(app.source_area().unwrap()));
        let reading = presswork_ocr::PdfReader::open(pages).unwrap();
        run(
            &mut app,
            Message::Source(pdf_view::Message::Opened(Ok(reading))),
        );

        let _ = app.open_pdf(file);

        assert!(!crate::testing::waits(app.source_area().unwrap()));
        assert!(shows(&app, "of 1"));
    }

    #[test]
    fn a_scan_offers_the_text_recognition() {
        let (mut app, folder) = opened("");
        let scan = presswork_ocr::testing::pdf(&[String::new()]);
        fs::write(folder.path().join("scan.pdf"), &scan).unwrap();
        let _ = app.open_pdf(Path::new("scan.pdf"));
        let reading = presswork_ocr::PdfReader::open(scan).unwrap();
        run(
            &mut app,
            Message::Source(pdf_view::Message::Opened(Ok(reading))),
        );
        assert!(shows(&app, "This page is a picture without text."));

        let _ = app.update(Message::Source(pdf_view::Message::Recognize));
        assert!(shows(
            &app,
            "Presswork gets the files for the text recognition (12 MB)…"
        ));
        let failed = text_recognition::Message::Loaded(Err("no network".to_owned()));
        let _ = app.update(Message::Recognition(failed));
        assert!(shows(
            &app,
            "The text recognition did not start. No network."
        ));

        let text = pdf_view::Message::Recognized(0, None);
        let _ = app.update(Message::Source(text));
        assert!(!shows(&app, "Read the text"));
    }

    #[test]
    fn a_source_of_the_library_takes_the_place_of_a_file() {
        let (mut app, _folder) = opened("");
        app.beside.source = Some(PdfView::local("scan.pdf".to_owned()));
        assert_eq!(app.source_title(), Some("scan.pdf"));

        reader(&mut app, pdf_view::Message::Show(Spot::Beside));

        assert_eq!(app.source_title(), Some("Field Notes"));
    }

    const PARAGRAPHS: [&str; 4] = [
        "Good books start with good paper. The fine grain of the paper gives the page its color, \
         and the ink follows the grain. Examine each sheet in the light of the window before the \
         first proof, and put the sheets with marks aside.",
        "A damp sheet takes less ink. Keep the paper in the press room for one day, so that it \
         has the same moisture as the room. Then print ten sheets and compare them.",
        "Fold a sheet two times, one time in each direction. The fold with the grain is clean. \
         The fold against the grain breaks the fibers, and the reader sees a rough edge.",
        "In a bound book, the grain must go from the head to the foot. Otherwise the pages do \
         not open flat, and the binding becomes weak after some years of use.",
    ];

    #[test]
    fn a_typeset_book_gives_its_paragraphs_again() {
        let source = format!(
            "#set page(width: 90mm, height: 75mm, margin: 11mm, numbering: \"1\")\n\
             #set par(justify: true, first-line-indent: 1.2em, spacing: 0.65em)\n\
             #set text(lang: \"en\", hyphenate: true, size: 10pt)\n{}",
            PARAGRAPHS.join("\n\n")
        );
        let output = crate::compiler::Compiler::new()
            .run_now(source.as_str())
            .unwrap();
        let file = output
            .analysis
            .unwrap()
            .export(&presswork_typst::ExportSettings {
                print_profile: None,
                format: presswork_typst::Format::Pdf,
                standards: Vec::new(),
                pixel_per_pt: 1.0,
                date: None,
                pages: None,
            })
            .unwrap()
            .remove(0);
        let reading = presswork_ocr::PdfReader::open(file).unwrap();
        let pages = reading.sizes().len();
        assert!(pages > 1);
        let (mut app, _folder) = opened("");
        reader(&mut app, pdf_view::Message::Opened(Ok(reading)));

        for _ in 0..pages {
            reader(&mut app, pdf_view::Message::Insert);
        }

        let text = text(&app);
        let found: Vec<String> = text
            .split("\n\n")
            .map(|paragraph| {
                let lines = paragraph.lines().filter(|line| !line.starts_with("//"));
                lines.collect::<Vec<_>>().join(" ")
            })
            .collect();
        assert_eq!(found, PARAGRAPHS, "{text}");
        assert_eq!(text.matches("// Field Notes, p. ").count(), pages);
    }
}
