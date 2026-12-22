use std::ops::Range;
use std::path::PathBuf;

use iced::Task;
use presswork_typst::{Analysis, SourceRange};

use super::{App, Message};
use crate::library_view::{self, LibraryView};
use crate::quotation_view;
use crate::workspace::Workspace;

impl App {
    pub(super) fn quotation_message(&mut self, message: quotation_view::Message) -> Task<Message> {
        let quotations = self.library.as_ref().map(LibraryView::quotations);
        match message {
            quotation_view::Message::Check => self.check_quotations(true),
            quotation_view::Message::Go(place) => {
                let Some(source) = quotations.and_then(|found| found.source(place)) else {
                    return Task::none();
                };
                self.workspace = Workspace::Write;
                self.go_to(None, Some(source))
            }
            quotation_view::Message::Read(place) => {
                let page = quotations.and_then(|found| found.page(place));
                page.map_or_else(Task::none, |(edition, page)| {
                    self.library_message(library_view::Message::Read(edition, Some(page)))
                })
            }
            quotation_view::Message::UsePage(place) => self.use_page(place),
            message => self.update_library(library_view::Message::Quotations(message)),
        }
    }

    pub(super) fn refresh_quotations(&mut self) -> Task<Message> {
        let shown = self.workspace == Workspace::Research
            && self
                .library
                .as_ref()
                .is_some_and(LibraryView::shows_quotations);
        if shown {
            self.check_quotations(false)
        } else {
            Task::none()
        }
    }

    fn check_quotations(&mut self, again: bool) -> Task<Message> {
        let (Some(library), Some(live)) = (&mut self.library, &self.live) else {
            return Task::none();
        };
        let quotations = self
            .pages_analysis
            .as_ref()
            .map_or_else(Vec::new, Analysis::quotations);
        library
            .check_quotations(quotations, again, live.connection())
            .map(Message::Library)
    }

    #[cfg(test)]
    pub(crate) fn ask_quotations(&mut self, quotations: Vec<presswork_typst::QuotedText>) -> u64 {
        let (Some(library), Some(live)) = (&mut self.library, &self.live) else {
            return 0;
        };
        let _ = library.check_quotations(quotations, true, live.connection());
        library.quotations().run()
    }

    fn use_page(&mut self, place: usize) -> Task<Message> {
        let change = self
            .library
            .as_ref()
            .and_then(|library| library.quotations().new_citation(place));
        let (Some(change), Some(project)) = (change, &self.project) else {
            return Task::none();
        };
        let root = project.root().to_path_buf();
        let (file, range): (PathBuf, Range<usize>) = match change.source {
            SourceRange::Main(range) => (project.manifest().main.clone(), range),
            SourceRange::File(file, range) => (file, range),
        };
        let place = self
            .project_text(&root, &file)
            .and_then(|text| place_of(&text, &change.old, range));
        let Some(place) = place else {
            self.notice = Some(self.localizer.text("quotation-changed"));
            return Task::none();
        };
        if let Some(problem) = self.edit_project_file(&root, &file, place, change.new) {
            self.notice = Some(problem);
            return Task::none();
        }
        self.request_compile()
    }
}

fn place_of(text: &str, words: &str, expected: Range<usize>) -> Option<Range<usize>> {
    if text.get(expected.clone()) == Some(words) {
        return Some(expected);
    }
    let mut places = text.match_indices(words);
    let (start, _) = places.next()?;
    places.next().is_none().then(|| start..start + words.len())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use presswork_api::{Edition, QuotationCheck, QuotationState, Work};
    use presswork_client::Api;
    use uuid::Uuid;

    use super::super::send;
    use super::*;
    use crate::library_view::Part;
    use crate::live_session::LiveSession;
    use crate::server_dialog::Connection;

    const PRESS: Uuid = Uuid::from_u128(1);
    const EDITION: Uuid = Uuid::from_u128(5);
    const TEXT: &str = "He writes \"The ink must dry\" @field-notes[p. 1] and \"no\" @other.\n\n\
        #bibliography(\"library.yml\")\n";

    fn work() -> Work {
        Work {
            id: Uuid::from_u128(4),
            organization_id: PRESS,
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

    fn opened() -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), TEXT).unwrap();
        fs::write(
            folder.path().join("library.yml"),
            "field-notes:\n  type: book\n  title: Field Notes\n\
             other:\n  type: book\n  title: Other\n",
        )
        .unwrap();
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
        app.library = Some(LibraryView::new(PRESS, "Field Press".to_owned()));
        send(
            &mut app,
            Message::Library(library_view::Message::Loaded(Ok(vec![work()]))),
        );
        app.compile_now();
        send(&mut app, Message::SelectWorkspace(Workspace::Research));
        send(
            &mut app,
            Message::Library(library_view::Message::Show(Part::Quotations)),
        );
        (app, folder)
    }

    fn quotation(message: quotation_view::Message) -> Message {
        Message::Library(library_view::Message::Quotations(message))
    }

    fn answer(app: &mut App, state: QuotationState, page: u32) {
        let run = app.library.as_ref().unwrap().quotations().run();
        let check = QuotationCheck {
            state,
            edition_id: Some(EDITION),
            page: Some(page),
            label: Some(page.to_string()),
            text: None,
        };
        send(
            app,
            quotation(quotation_view::Message::Checked(run, Ok(vec![check]))),
        );
    }

    fn text(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    #[test]
    fn the_quotations_of_known_works_go_to_the_server() {
        let (mut app, _folder) = opened();
        let library = app.library.as_ref().unwrap();
        assert!(library.quotations().is_checking());

        answer(&mut app, QuotationState::Correct, 1);

        let quotations = app.library.as_ref().unwrap().quotations();
        assert!(!quotations.is_checking());
        assert_eq!(quotations.source(0), Some(SourceRange::Main(10..28)));
        assert_eq!(quotations.source(1), None);
    }

    #[test]
    fn the_same_quotations_are_checked_again_only_on_request() {
        let (mut app, _folder) = opened();
        answer(&mut app, QuotationState::Correct, 1);
        let run = app.library.as_ref().unwrap().quotations().run();

        send(&mut app, Message::SelectWorkspace(Workspace::Write));
        send(&mut app, Message::SelectWorkspace(Workspace::Research));
        let _ = app.refresh_quotations();
        assert_eq!(app.library.as_ref().unwrap().quotations().run(), run);

        send(&mut app, quotation(quotation_view::Message::Check));
        assert_eq!(app.library.as_ref().unwrap().quotations().run(), run + 1);
    }

    #[test]
    fn use_page_changes_the_citation_in_the_document() {
        let (mut app, _folder) = opened();
        answer(&mut app, QuotationState::OtherPage, 2);

        send(&mut app, quotation(quotation_view::Message::UsePage(0)));

        assert_eq!(text(&app), TEXT.replace("[p. 1]", "[p. 2]"));
        assert_eq!(app.workspace, Workspace::Research);
        assert_eq!(app.notice, None);

        send(&mut app, quotation(quotation_view::Message::UsePage(0)));
        assert_eq!(
            app.notice.as_deref(),
            Some("The citation changed after the check. Check the quotations again.")
        );
    }

    #[test]
    fn go_shows_the_quotation_in_the_editor() {
        let (mut app, _folder) = opened();
        answer(&mut app, QuotationState::NotFound, 1);

        send(&mut app, quotation(quotation_view::Message::Go(0)));

        assert_eq!(app.workspace, Workspace::Write);
        assert_eq!(app.cursor().offset(), 10);
        send(&mut app, quotation(quotation_view::Message::Go(7)));
        send(&mut app, quotation(quotation_view::Message::Read(7)));
    }

    #[test]
    fn a_moved_citation_is_found_again_if_it_is_there_one_time() {
        assert_eq!(place_of("a @b[1]", "@b[1]", 2..7), Some(2..7));
        assert_eq!(place_of("a new @b[1]", "@b[1]", 2..7), Some(6..11));
        assert_eq!(place_of("@b[1] and @b[1]", "@b[1]", 2..7), None);
        assert_eq!(place_of("nothing", "@b[1]", 2..7), None);
    }
}
