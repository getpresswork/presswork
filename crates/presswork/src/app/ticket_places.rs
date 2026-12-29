//! The place of a ticket: from a point on a page to the source, and back.

use std::ops::Range;
use std::path::Path;
use std::time::Instant;

use iced::Task;
use iced::widget::operation;
use presswork_api::Ticket;
use presswork_preview::CommentMark;
use presswork_text::{Position, SuggestionKind};
use presswork_typst::{PagePoint, Quote};
use uuid::Uuid;

use super::{App, Message, Positions, removed};
use crate::compiler::Backend;
use crate::source_map::SourceMap;
use crate::workspace::Workspace;
use crate::{page_comments, ticket_panel};

/// A file and a range in the text that made the pages. The main file has no path.
type Place<'a> = (Option<&'a Path>, Range<usize>);

impl App {
    pub(super) fn start_ticket(&mut self) -> Task<Message> {
        let selection = self.editor.document().selection().primary();
        let range = selection.start()..selection.end();
        if self.workspace == Workspace::Typeset {
            self.notice = Some(self.localizer.text("tickets-click-page"));
            return Task::none();
        }
        if range.is_empty() {
            self.notice = Some(self.localizer.text("tickets-select-text"));
            return Task::none();
        }
        let quote = self.words(&range);
        self.begin_ticket(range, &quote)
    }

    fn words(&self, range: &Range<Position>) -> String {
        let buffer = self.editor.document().buffer();
        buffer.slice(range.clone()).into_owned()
    }

    fn begin_ticket(&mut self, range: Range<Position>, quote: &str) -> Task<Message> {
        if let Some(anchor) = self
            .live
            .as_ref()
            .and_then(|live| live.anchor(range, quote))
        {
            self.tickets.begin(anchor);
        }
        operation::focus(ticket_panel::DRAFT_INPUT)
    }

    pub(super) fn comment_on_page(&mut self, point: PagePoint) -> Task<Message> {
        if matches!(self.compiler.backend(), Backend::Program(_)) {
            self.notice = Some(self.localizer.text("preview-jump-needs-engine"));
            return Task::none();
        }
        let found = self
            .pages_analysis
            .as_ref()
            .and_then(|analysis| analysis.remark_at(point));
        let Some(remark) = found else {
            self.notice = Some(self.localizer.text("preview-comment-no-text"));
            return Task::none();
        };
        if !self.open_source(remark.file.as_deref()) {
            return Task::none();
        }
        // The ticket belongs to the document that shows now.
        let follow = self.follow_server_project();
        let map = self.positions_map(Positions::Preview, remark.file.is_none());
        let range = if remark.range.is_empty() {
            let offset = map.to_editor(remark.range.start, true);
            let text = self.editor.document().buffer().to_string();
            page_comments::words_at(&text, self.snapped(offset).offset())
        } else {
            map.range_to_editor(remark.range)
        };
        let range = self.snapped(range.start)..self.snapped(range.end);
        let quote = match remark.quote {
            Quote::Source => self.words(&range),
            Quote::Page(words) => words,
            Quote::Picture(description) => {
                description.unwrap_or_else(|| self.localizer.text("preview-comment-picture"))
            }
        };
        self.select_words(&range);
        self.side_toggles(false);
        Task::batch([follow, self.begin_ticket(range, &quote)])
    }

    fn select_words(&mut self, range: &Range<Position>) {
        self.set_cursor(range.start, false);
        self.set_cursor(range.end, true);
    }

    pub(super) fn open_page_comment(&mut self, id: Uuid) -> Task<Message> {
        self.tickets.show();
        self.side_toggles(false);
        if self.tickets.ticket(id).is_some() {
            return self.ticket_message(ticket_panel::Message::Select(id));
        }
        let document = self
            .open_tickets()
            .find(|ticket| ticket.id == id)
            .map(|ticket| ticket.document_id);
        document.map_or_else(Task::none, |document| {
            self.open_project_ticket(document, id)
        })
    }

    /// Selects the text of a ticket and shows its place on the pages.
    pub(super) fn show_commented(&mut self, range: &Range<Position>) -> Task<Message> {
        self.select_words(range);
        let map = self.pages_map_of_active();
        let place = map.to_compiled(range.start.offset())..map.to_compiled(range.end.offset());
        let point = self
            .pages_analysis
            .as_ref()
            .and_then(|analysis| analysis.points_of(&[(self.active_file(), place)])[0]);
        point.map_or_else(Task::none, |point| {
            self.preview.show_point(point, Instant::now())
        })
    }

    /// The open tickets of all files of the project.
    fn open_tickets(&self) -> impl Iterator<Item = &Ticket> {
        let shown = self.tickets.document();
        let of_project = self
            .server_project
            .as_ref()
            .map_or(&[][..], |server| self.tickets.of_project(server.id()));
        self.tickets.open_tickets().chain(
            of_project
                .iter()
                .filter(move |ticket| Some(ticket.document_id) != shown),
        )
    }

    pub(super) fn refresh_page_comments(&mut self) {
        let available = self.tickets.document().is_some();
        if available != self.preview.has_comment_tool() {
            let words = available.then(|| self.localizer.text("preview-comment"));
            self.preview.set_comment_tool(words);
            self.page_comments = None;
        }
        if !self.preview.is_commenting() {
            return;
        }
        let open: Vec<Uuid> = self.open_tickets().map(|ticket| ticket.id).collect();
        if self.page_comments.as_ref() != Some(&open) {
            self.preview.set_comment_marks(self.comment_marks());
            self.page_comments = Some(open);
        }
    }

    fn comment_marks(&self) -> Vec<CommentMark> {
        let Some(analysis) = &self.pages_analysis else {
            return Vec::new();
        };
        let (tickets, places): (Vec<&Ticket>, Vec<Place<'_>>) = self
            .open_tickets()
            .filter_map(|ticket| Some((ticket, self.place_of(ticket)?)))
            .unzip();
        analysis
            .points_of(&places)
            .into_iter()
            .zip(tickets)
            .filter_map(|(point, ticket)| {
                Some(CommentMark {
                    id: ticket.id.as_u128(),
                    point: point?,
                    text: page_comments::summary(ticket),
                })
            })
            .collect()
    }

    fn place_of(&self, ticket: &Ticket) -> Option<Place<'_>> {
        let range = self
            .live
            .as_ref()?
            .place_in(ticket.document_id, &ticket.anchor)
            .filter(|range| !range.is_empty())?;
        let (file, map) = if self.tickets.document() == Some(ticket.document_id) {
            (self.active_file(), self.pages_map_of_active().into_owned())
        } else {
            self.file_with_map(ticket.document_id)?
        };
        let place = map.to_compiled(range.start.offset())..map.to_compiled(range.end.offset());
        Some((file, place))
    }

    fn file_with_map(&self, document: Uuid) -> Option<(Option<&Path>, SourceMap)> {
        let path = self.server_project.as_ref()?.path_of(document)?;
        let main = self
            .project
            .as_ref()
            .is_some_and(|project| project.manifest().main == path);
        if main {
            return Some((None, self.pages_map.clone()));
        }
        let open = self.others.get(path)?;
        Some((Some(path), removed(&open.editor, SuggestionKind::Deletion)))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use presswork_api::{Anchor, Comment, TicketState};
    use presswork_preview::Action;
    use presswork_sync::TextDocument;

    use super::super::send;
    use super::super::server_projects::tests::{
        CHAPTER, MAIN, PROJECT, arrives, opened, server_text,
    };
    use super::*;

    const THIN: Uuid = Uuid::from_u128(31);
    const NOTES: Uuid = Uuid::from_u128(32);
    const TITLE: &str = "#let title = \"The Notes\"\n#title\n\nFirst words.\n";
    const PAPER: &str = "= On paper\nThe sheet is thin.";

    fn chapter() -> PathBuf {
        Path::new("chapters").join("one.typ")
    }

    /// A project with its pages. The main file is in the editor.
    fn typeset() -> (App, TextDocument, TextDocument) {
        let (mut app, _receiver) = opened();
        let main = server_text(&format!("{TITLE}#include \"chapters/one.typ\""));
        let paper = server_text(PAPER);
        arrives(&mut app, MAIN, &main);
        arrives(&mut app, CHAPTER, &paper);
        app.compile_now();
        send(&mut app, Message::Preview(Action::Comments));
        (app, main, paper)
    }

    fn point(app: &App, file: Option<&Path>, offset: usize) -> PagePoint {
        let analysis = app.pages_analysis.as_ref().unwrap();
        let point = analysis.points_of(&[(file, offset..offset + 1)])[0].unwrap();
        PagePoint {
            x: point.x + 0.5,
            ..point
        }
    }

    fn click(app: &mut App, point: PagePoint) {
        send(app, Message::Preview(Action::Click(point)));
    }

    fn at(server: &TextDocument, words: &str) -> Anchor {
        let start = server.text().find(words).unwrap();
        Anchor {
            start: server.cursor(Position::new(start)).unwrap(),
            end: server
                .end_cursor(Position::new(start + words.len()))
                .unwrap(),
            quote: words.to_owned(),
        }
    }

    fn ticket(id: Uuid, document: Uuid, anchor: Anchor) -> Ticket {
        Ticket {
            id,
            document_id: document,
            anchor,
            state: TicketState::Open,
            created_by: None,
            created_at: jiff::Timestamp::UNIX_EPOCH,
            updated_at: jiff::Timestamp::UNIX_EPOCH,
            comments: vec![Comment {
                id: Uuid::nil(),
                author_id: None,
                author_name: "Bob".to_owned(),
                text: "Is this correct?".to_owned(),
                created_at: jiff::Timestamp::UNIX_EPOCH,
            }],
            assignee: None,
            number: 1,
        }
    }

    fn with_tickets() -> App {
        let (mut app, main, paper) = typeset();
        let notes = ticket(NOTES, MAIN, at(&main, "First"));
        let thin = ticket(THIN, CHAPTER, at(&paper, "thin"));
        for message in [
            ticket_panel::Message::Loaded(Ok(vec![notes.clone()])),
            ticket_panel::Message::ProjectLoaded(PROJECT, Ok(vec![notes, thin])),
        ] {
            send(&mut app, Message::Tickets(message));
        }
        app
    }

    #[test]
    fn a_click_on_the_text_of_a_different_file_starts_a_ticket_in_that_file() {
        let (mut app, _, _) = typeset();
        let sheet = PAPER.find("sheet").unwrap();
        let place = point(&app, Some(&chapter()), sheet);

        click(&mut app, place);

        assert_eq!(app.file, Some(chapter()));
        let (document, anchor) = app.tickets.waiting().unwrap();
        assert_eq!((document, anchor.quote.as_str()), (CHAPTER, "sheet"));
        let range = app
            .live
            .as_ref()
            .unwrap()
            .place_in(CHAPTER, anchor)
            .unwrap();
        assert_eq!(range, Position::new(sheet)..Position::new(sheet + 5));
    }

    #[test]
    fn the_pages_stay_in_their_place_after_a_click_for_a_ticket() {
        let mut app = typeset().0;
        let view = presswork_preview::Viewport::new(400.0, 600.0, 640.0);
        send(&mut app, Message::Preview(Action::Scrolled(view)));
        let first = point(&app, None, TITLE.find("First").unwrap());

        click(&mut app, first);

        assert!(app.tickets.waiting().is_some());
        assert_eq!(app.editor.selected_text(), "First");
        assert_eq!(app.preview.marked(), None);
    }

    #[test]
    fn a_ticket_on_a_value_shows_the_words_of_the_page() {
        let (mut app, _, _) = typeset();
        let first = point(&app, None, TITLE.find("First").unwrap());
        let above = PagePoint {
            y: first.y - 20.0,
            ..first
        };

        click(&mut app, above);

        let (document, anchor) = app.tickets.waiting().unwrap();
        assert_eq!((document, anchor.quote.as_str()), (MAIN, "The Notes"));
    }

    #[test]
    fn a_page_without_text_of_the_files_shows_a_notice() {
        let (mut app, _, _) = typeset();
        let far = PagePoint {
            page: 90,
            x: 0.0,
            y: 0.0,
        };

        click(&mut app, far);

        assert_eq!(app.tickets.waiting(), None);
        assert_eq!(
            app.notice.as_deref(),
            Some("This page has no text or picture from your files.")
        );
    }

    #[test]
    fn the_pages_have_the_marks_of_the_tickets_of_all_files() {
        let app = with_tickets();

        let marks: Vec<u128> = app
            .preview
            .comment_marks()
            .iter()
            .map(|mark| mark.id)
            .collect();

        assert_eq!(marks, [NOTES.as_u128(), THIN.as_u128()]);
    }

    #[test]
    fn a_click_on_the_mark_of_a_different_file_opens_its_text() {
        let mut app = with_tickets();

        send(
            &mut app,
            Message::Preview(Action::OpenComment(THIN.as_u128())),
        );

        assert_eq!(app.file, Some(chapter()));
        assert_eq!(app.workspace, Workspace::Write);
        assert!(app.tickets.is_open());
    }

    #[test]
    fn the_typeset_workspace_stays_when_a_ticket_of_a_different_file_opens() {
        let mut app = with_tickets();
        send(&mut app, Message::SelectWorkspace(Workspace::Typeset));

        send(
            &mut app,
            Message::Preview(Action::OpenComment(THIN.as_u128())),
        );

        assert_eq!(app.workspace, Workspace::Typeset);
        assert_eq!(app.file, Some(chapter()));
    }

    #[test]
    fn a_new_ticket_in_the_typeset_workspace_asks_for_a_place_on_the_page() {
        let mut app = with_tickets();
        send(&mut app, Message::SelectWorkspace(Workspace::Typeset));

        send(&mut app, Message::Tickets(ticket_panel::Message::Start));

        assert_eq!(app.notice.as_deref(), Some("Click a place on the page."));
        assert_eq!(app.tickets.waiting(), None);
    }
}
