use std::ops::Range;
use std::path::PathBuf;

use iced::Task;
use presswork_editor::{Mark, MarkKind};
use presswork_text::Position;
use presswork_typst::{Analysis, QuotedText, SourceRange};

use super::{App, Message};
use crate::background::background;
use crate::library_view::{self, LibraryView};
use crate::proofreading::{Correction, Revisions};
use crate::quotation_view;
use crate::workspace::Workspace;

#[derive(Debug, Default)]
pub(super) struct QuoteSearch {
    runs: bool,
    has_newer_pages: bool,
}

/// The quotations in the pages of one compilation.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    generation: u64,
    revisions: Revisions,
    quotations: Vec<QuotedText>,
}

impl App {
    pub(super) fn quotation_message(&mut self, message: quotation_view::Message) -> Task<Message> {
        let quotations = self.library.as_ref().map(LibraryView::quotations);
        match message {
            quotation_view::Message::Check => {
                self.forget_quotes();
                Task::batch([self.check_quotations(true), self.ask_quotes()])
            }
            quotation_view::Message::Go(place) => {
                let Some(source) = quotations.and_then(|found| found.source(place)) else {
                    return Task::none();
                };
                self.show_workspace(Workspace::Write);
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
            Task::batch([self.check_quotations(false), self.ask_quotes()])
        } else {
            Task::none()
        }
    }

    pub(super) fn follow_new_quotes(&mut self) -> Task<Message> {
        self.forget_quotes();
        self.follow_quotes()
    }

    fn forget_quotes(&mut self) {
        if let Some(library) = &mut self.library {
            library.forget_quotes();
        }
    }

    fn ask_quotes(&mut self) -> Task<Message> {
        match &mut self.library {
            Some(library) if self.live.is_some() => library.ask_quotes().map(Message::Library),
            _ => Task::none(),
        }
    }

    /// Finds the quotations in the pages. In a long book this takes longer than a person
    /// needs to type the next letter.
    pub(super) fn follow_quotes(&mut self) -> Task<Message> {
        let (Some(analysis), Some(revisions)) = (self.pages_analysis.clone(), self.revisions())
        else {
            return Task::none();
        };
        let Some(library) = self.library.as_mut().filter(|_| self.live.is_some()) else {
            return Task::none();
        };
        if !library.has_works() {
            library.place_quotes(Vec::new(), revisions);
            return Task::none();
        }
        let search = &mut self.beside.quote_search;
        if search.runs {
            search.has_newer_pages = true;
            return Task::none();
        }
        search.runs = true;
        let generation = self.compiler.generation();
        Task::perform(
            background("quotations", move || analysis.quotations()),
            move |quotations| {
                Message::QuotesFound(Found {
                    generation,
                    revisions: revisions.clone(),
                    quotations: quotations.unwrap_or_default(),
                })
            },
        )
    }

    pub(super) fn quotes_found(&mut self, found: Found) -> Task<Message> {
        self.beside.quote_search.runs = false;
        let is_current = found.generation == self.compiler.generation();
        if let Some(library) = self.library.as_mut().filter(|_| is_current) {
            library.place_quotes(found.quotations, found.revisions);
        }
        let asked = if self.server_project.is_some() {
            self.ask_quotes()
        } else {
            Task::none()
        };
        if std::mem::take(&mut self.beside.quote_search.has_newer_pages) {
            Task::batch([asked, self.follow_quotes()])
        } else {
            asked
        }
    }

    #[cfg(test)]
    pub(super) fn find_quotes_now(&mut self) {
        self.beside.quote_search = QuoteSearch::default();
        for message in crate::testing::run_task(self.follow_quotes()) {
            let _ = self.update(message);
        }
    }

    pub(super) fn quote_marks(&self) -> Vec<Mark> {
        let Some(library) = &self.library else {
            return Vec::new();
        };
        let map = self.pages_map_of_active();
        library
            .quotes()
            .ranges(self.active_file(), self.editor.revision())
            .into_iter()
            .map(|range| {
                let mark = Mark {
                    range: Position::new(range.start)..Position::new(range.end),
                    kind: MarkKind::Style,
                };
                Self::mapped_mark(&map, &mark)
            })
            .collect()
    }

    pub(super) fn quote_correction(&self, revision: u64, offset: usize) -> Option<Correction> {
        let quotes = self.library.as_ref()?.quotes();
        quotes.correction(self.active_file(), revision, offset)
    }

    pub(super) fn quote_tip(&self, offset: usize) -> Option<String> {
        self.library.as_ref()?.quotes().tooltip(
            &self.localizer,
            self.active_file(),
            self.editor.revision(),
            self.pages_map_of_active().to_compiled(offset),
        )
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
    pub(crate) fn ask_quotations(&mut self, quotations: Vec<QuotedText>) -> u64 {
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

    use super::super::{send, server_projects};
    use super::*;
    use crate::library_view::Part;
    use crate::live_session::LiveSession;
    use crate::quote_marks;
    use crate::server_dialog::Connection;
    use crate::testing::run_task;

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

    /// Ends the search for quotations, and gives the messages of the task after it.
    fn found(app: &mut App, search: Task<Message>) -> Vec<Message> {
        let mut next = Vec::new();
        for message in run_task(search) {
            if let Message::QuotesFound(found) = message {
                next.extend(run_task(app.quotes_found(found)));
            }
        }
        next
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
    fn a_local_project_sends_its_quotations_only_on_request() {
        let (mut app, _folder) = opened();
        send(&mut app, Message::SelectWorkspace(Workspace::Write));

        let task = app.follow_new_quotes();
        assert_eq!(found(&mut app, task).len(), 0);

        assert_eq!(app.library.as_ref().unwrap().quotes().unknown().len(), 1);
        assert_eq!(run_task(app.ask_quotes()).len(), 1);
    }

    #[test]
    fn a_server_project_sends_its_new_quotations() {
        let (mut app, _folder) = opened();
        let (mut team, _messages) = server_projects::tests::opened();
        app.server_project = team.server_project.take();
        assert!(app.server_project.is_some());

        let task = app.follow_quotes();
        assert_eq!(found(&mut app, task).len(), 1);
    }

    #[test]
    fn the_newest_pages_wait_for_the_search_that_runs() {
        let (mut app, _folder) = opened();
        let first = app.follow_quotes();

        assert_eq!(run_task(app.follow_quotes()).len(), 0);
        assert_eq!(run_task(app.follow_quotes()).len(), 0);

        let next = found(&mut app, first);
        assert!(matches!(next.as_slice(), [Message::QuotesFound(_)]));
    }

    #[test]
    fn the_quotations_of_a_closed_project_do_not_show() {
        let (mut app, _folder) = opened();
        let task = app.follow_new_quotes();
        app.compiler.scratch();
        app.library
            .as_mut()
            .unwrap()
            .place_quotes(Vec::new(), Revisions::default());

        found(&mut app, task);

        assert_eq!(app.library.as_ref().unwrap().quotes().unknown().len(), 0);
    }

    #[test]
    fn a_library_without_works_needs_no_search() {
        let (mut app, _folder) = opened();
        app.library = Some(LibraryView::new(PRESS, "Field Press".to_owned()));

        assert_eq!(run_task(app.follow_quotes()).len(), 0);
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
    fn a_wrong_quotation_has_a_mark_and_a_tooltip_in_the_editor() {
        let (mut app, _folder) = opened();
        send(&mut app, Message::SelectWorkspace(Workspace::Write));
        assert_eq!(app.quote_marks(), []);
        let mark_all = |app: &mut App| {
            let checks = vec![QuotationCheck {
                state: QuotationState::OtherPage,
                edition_id: Some(EDITION),
                page: Some(2),
                label: Some("2".to_owned()),
                text: None,
            }];
            let quotes = app.library.as_ref().unwrap().quotes();
            let message = quote_marks::Message::Checked(quotes.unknown(), Ok(checks));
            let message = library_view::Message::Quotes(message);
            send(app, Message::Library(message));
        };

        mark_all(&mut app);

        let marks = app.quote_marks();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].range, Position::new(10)..Position::new(28));
        assert!(app.marks().contains(&marks[0]));
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::MoveTo {
                position: Position::new(0),
                extend: false,
                goal: None,
            }),
        );
        let _ = app.hover(Some(Position::new(12)));
        assert_eq!(
            app.help.tooltip.as_ref().map(|tip| tip.text.as_str()),
            Some("The words are on page 2, not on the cited page.")
        );

        send(
            &mut app,
            Message::Editor(presswork_editor::Action::MoveTo {
                position: Position::new(14),
                extend: false,
                goal: None,
            }),
        );
        let _ = app.request_corrections();
        let list = app.help.completions.as_ref().unwrap();
        assert_eq!(list.items[0].text, "@field-notes[p. 2]");
        assert_eq!(list.from, Position::new(TEXT.find('@').unwrap()));

        send(&mut app, quotation(quotation_view::Message::Check));
        assert_eq!(app.quote_marks(), []);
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
