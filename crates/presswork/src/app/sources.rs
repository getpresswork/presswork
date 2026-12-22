use iced::Task;
use presswork_editor::Action;

use super::{App, Message};
use crate::library_view::LibraryView;
use crate::workspace::Workspace;

impl App {
    pub(super) fn has_source(&self) -> bool {
        self.library.as_ref().is_some_and(LibraryView::has_reader)
    }

    pub(super) fn insert_from_source(&mut self) -> Task<Message> {
        let found = self.library.as_ref().and_then(LibraryView::insertion);
        let Some(found) = found else {
            return self.tell("reader-no-text");
        };
        if !self.edits_typst() {
            return self.tell("design-needs-typst");
        }
        let text = self.editor.document().buffer().to_string();
        let cursor = self
            .editor
            .document()
            .selection()
            .primary()
            .start()
            .offset();
        let before = &text[..cursor];
        let mut words = String::new();
        if found.is_page && !before.trim().is_empty() {
            if !before.ends_with('\n') {
                words.push('\n');
            }
            if found.starts_paragraph && !before.ends_with("\n\n") {
                words.push('\n');
            }
        }
        words.push_str(&found.text);
        self.workspace = Workspace::Write;
        let inserted = self.edit(Action::Insert(words));
        let next = match &mut self.library {
            Some(library) if found.is_page => library.show_next_page().map(Message::Library),
            _ => Task::none(),
        };
        Task::batch([inserted, next, self.request_compile()])
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use presswork_api::{Edition, Work};
    use presswork_client::Api;
    use uuid::Uuid;

    use super::super::{Pane, send};
    use super::*;
    use crate::library_view;
    use crate::live_session::LiveSession;
    use crate::pdf_view;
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

    fn reader(app: &mut App, message: pdf_view::Message) {
        let mut waiting = vec![Message::Library(library_view::Message::Reader(
            EDITION, message,
        ))];
        while let Some(message) = waiting.pop() {
            waiting.extend(crate::testing::run_task(app.update(message)));
        }
    }

    fn opened(text: &str) -> (App, tempfile::TempDir) {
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

    fn with_pages(app: &mut App) {
        let page = |lines: &[&str]| presswork_ocr::testing::lines(lines);
        let file = presswork_ocr::testing::pdf(&[
            page(&["Good books cost $5 and", "start with good paper."]),
            page(&["The ink must dry."]),
        ]);
        let reading = presswork_ocr::PdfReader::open(file).unwrap();
        reader(app, pdf_view::Message::Opened(Ok(reading)));
    }

    fn text(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    #[test]
    fn the_source_shows_next_to_the_text_until_the_reader_closes() {
        let (mut app, _folder) = opened("");
        assert!(app.has_source());

        reader(&mut app, pdf_view::Message::Beside);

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
        let output = crate::compiler::Compiler::new().run_now(source).unwrap();
        let file = output
            .analysis
            .unwrap()
            .export(&presswork_typst::ExportSettings {
                format: presswork_typst::Format::Pdf,
                standards: Vec::new(),
                pixel_per_pt: 1.0,
                date: None,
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
