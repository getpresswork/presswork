//! The corrections of the recognized text of a scan in the project folder (D530).

use std::path::Path;

use iced::Task;
use presswork_api::NewTextFix;
use presswork_project::{SCAN_FIXES, ScanFix, scan_fixes, with_scan_fix, without_scan_fix};

use super::{App, Message};
use crate::corrections_panel::Source;
use crate::pdf_view::PdfView;
use crate::scan_text::PageFix;

/// The scan that has the corrections on the screen, and where they come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Read {
    scan: String,
    source: Source,
}

impl App {
    /// Writes a correction into the project. Without new words, it takes the correction of these
    /// letters away.
    pub(super) fn keep_scan_fix(&mut self, new: NewTextFix) -> Task<Message> {
        let (Some(root), Some(scan)) = (self.book_folder(), self.beside.source.as_ref()) else {
            return Task::none();
        };
        let has_words = new.words.is_some();
        let fix = ScanFix {
            file: scan.title().to_owned(),
            page: new.page,
            start: new.start,
            was: new.was,
            words: new.words.unwrap_or_default(),
        };
        let file = Path::new(SCAN_FIXES);
        let before = self.project_text(&root, file);
        let text = before.as_deref().unwrap_or_default();
        let after = if has_words {
            with_scan_fix(text, &fix)
        } else {
            without_scan_fix(text, &fix)
        };
        let written = match after {
            Some(after) => self.write_list(&root, file, before.as_deref(), &after),
            None => Err(self.localizer.text("reader-text-wrong-file")),
        };
        // The panel shows what the file has, also if the file did not take the correction.
        self.beside.scan_fixes = None;
        written.unwrap_or_else(|problem| {
            self.notice = Some(problem);
            Task::none()
        })
    }

    /// Reads the corrections again if the scan or the file is a different one.
    pub(super) fn follow_scan_fixes(&mut self) {
        let Some(scan) = self.beside.source.as_ref().map(PdfView::title) else {
            self.beside.scan_fixes = None;
            return;
        };
        let scan = scan.to_owned();
        let file = Path::new(SCAN_FIXES);
        let Some(source) = self.list_source(file) else {
            return;
        };
        let read = Read { scan, source };
        if self.beside.scan_fixes.as_ref() == Some(&read) {
            return;
        }
        let text = self.project_text(&read.source.root, file);
        let fixes = scan_fixes(text.as_deref().unwrap_or_default());
        let of_scan = fixes.into_iter().filter(|fix| fix.file == read.scan);
        if let Some(view) = &mut self.beside.source {
            view.set_fixes(of_scan.map(PageFix::from).collect());
        }
        self.beside.scan_fixes = Some(read);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::super::send;
    use super::*;
    use crate::pdf_view;
    use crate::scan_text::Message as ScanMessage;

    fn run(app: &mut App, message: Message) {
        let mut waiting = vec![message];
        while let Some(message) = waiting.pop() {
            waiting.extend(crate::testing::run_task(app.update(message)));
        }
    }

    fn scan(app: &mut App, message: ScanMessage) {
        run(app, Message::Source(pdf_view::Message::Scan(message)));
    }

    /// A project with a scan that is open next to the text.
    fn opened(fixes: Option<&str>) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        fs::write(root.join("presswork.toml"), "[project]\nname = \"Book\"\n").unwrap();
        fs::write(root.join("main.typ"), "Text.").unwrap();
        let page = presswork_ocr::testing::lines(&["The rnelted wax and the wick."]);
        let page = page.replacen("Td\n", "Td 3 Tr\n", 1);
        fs::create_dir(root.join("sources")).unwrap();
        fs::write(
            root.join("sources").join("scan.pdf"),
            presswork_ocr::testing::pdf(&[page]),
        )
        .unwrap();
        if let Some(fixes) = fixes {
            fs::write(root.join(SCAN_FIXES), fixes).unwrap();
        }
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(&mut app, Message::FolderPicked(Some(root.to_path_buf())));
        let file = PathBuf::from("sources").join("scan.pdf");
        run(
            &mut app,
            Message::Files(crate::file_panel::Message::Open(file)),
        );
        (app, folder)
    }

    fn page(app: &App) -> String {
        let source = app.beside.source.as_ref().unwrap();
        source.page_words(0)
    }

    fn change(app: &mut App, from: &str, to: &str) {
        let at = page(app).find(from).unwrap();
        scan(app, ScanMessage::Select(at..at + from.len()));
        scan(app, ScanMessage::Input(to.to_owned()));
        scan(app, ScanMessage::Change);
    }

    #[test]
    fn a_correction_goes_into_the_file_of_the_project_and_comes_back() {
        let (mut app, folder) = opened(None);
        scan(&mut app, ScanMessage::Toggle);

        change(&mut app, "rnelted", "melted");

        assert_eq!(page(&app), "The melted wax and the wick.");
        let text = fs::read_to_string(folder.path().join(SCAN_FIXES)).unwrap();
        let found = scan_fixes(&text);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].file, "sources/scan.pdf");
        assert_eq!((found[0].page, found[0].start), (1, 4));
        let (again, _folder) = opened(Some(&text));
        assert_eq!(page(&again), "The melted wax and the wick.");

        let at = page(&app).find("melted").unwrap();
        scan(&mut app, ScanMessage::Select(at..at + 6));
        scan(&mut app, ScanMessage::PutBack);
        let text = fs::read_to_string(folder.path().join(SCAN_FIXES)).unwrap();
        assert_eq!(scan_fixes(&text), []);
        assert_eq!(page(&app), "The rnelted wax and the wick.");
    }

    #[test]
    fn the_panel_opens_the_list_of_the_dictionaries() {
        let (mut app, _folder) = opened(None);

        scan(&mut app, ScanMessage::Dictionaries);

        assert!(app.toolchains.is_open());
    }

    #[test]
    fn a_file_with_an_error_stays_and_the_page_gets_its_words_back() {
        let (mut app, folder) = opened(Some("[[fix]\n"));
        scan(&mut app, ScanMessage::Toggle);

        change(&mut app, "rnelted", "melted");

        let text = fs::read_to_string(folder.path().join(SCAN_FIXES)).unwrap();
        assert_eq!(text, "[[fix]\n");
        assert_eq!(
            app.notice,
            Some(app.localizer.text("reader-text-wrong-file"))
        );
        assert_eq!(page(&app), "The rnelted wax and the wick.");
    }

    #[test]
    fn a_change_of_the_file_from_outside_shows_on_the_page() {
        let (mut app, folder) = opened(None);
        let text = "[[fix]]\nfile = \"sources/scan.pdf\"\npage = 1\nstart = 4\nwas = \"rnelted\"\n\
                    words = \"melted\"\n\n[[fix]]\nfile = \"other.pdf\"\npage = 1\nstart = 12\n\
                    was = \"wax\"\nwords = \"tallow\"\n";
        fs::write(folder.path().join(SCAN_FIXES), text).unwrap();

        app.beside.scan_fixes = None;
        app.follow_scan_fixes();

        assert_eq!(page(&app), "The melted wax and the wick.");
    }
}
