use std::ops::Range;
use std::path::{Path, PathBuf};

use iced::widget::operation;
use iced::{Task, clipboard};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use presswork_api::{ProofComment, TicketState};
use presswork_project::{Correction, Corrections, NEXT_EDITION};
use presswork_text::Position;
use presswork_typst::page_sizes;
use uuid::Uuid;

use super::{App, Message};
use crate::corrections_panel::{self, Message as PanelMessage, PAGE_INPUT, Source, TEXT_INPUT};
use crate::design_dialog::difference;
use crate::errata_dialog::{self, ErrataDialog};
use crate::i18n::FluentArgs;
use crate::live_session::LiveSession;
use crate::ticket_panel;

pub(super) fn today() -> Date {
    day_of(Timestamp::now())
}

fn day_of(at: Timestamp) -> Date {
    at.to_zoned_datetime(TimeZone::system()).date()
}

fn new_name() -> String {
    let name = Uuid::now_v7().simple().to_string();
    name[name.len() - 8..].to_owned()
}

impl App {
    pub(super) fn book_folder(&self) -> Option<PathBuf> {
        Some(self.project.as_ref()?.root().to_path_buf())
    }

    pub(super) fn corrections_message(&mut self, message: PanelMessage) -> Task<Message> {
        match message {
            PanelMessage::Toggle => {
                if self.side_toggles(self.beside.corrections.is_open()) {
                    self.beside.corrections.toggle();
                }
                Task::none()
            }
            PanelMessage::Start => {
                // A click on an entry selects its words. They are not for a second entry.
                let selected = self.selected_correction();
                let entry = selected.filter(|entry| !self.beside.corrections.has(entry));
                self.show_correction_form(entry)
            }
            PanelMessage::Edit(_) => {
                self.beside.corrections.update(message);
                operation::focus(TEXT_INPUT)
            }
            PanelMessage::Save => self.save_correction(),
            PanelMessage::Go(id) => self.go_to_correction(id),
            PanelMessage::Done(id, is_done) => {
                let done = is_done.then(today);
                self.change_correction(&id, |entry| entry.done = done)
                    .unwrap_or_else(Task::none)
            }
            PanelMessage::Move(id, scope) => self
                .change_correction(&id, |entry| entry.scope = scope)
                .unwrap_or_else(Task::none),
            PanelMessage::Delete(id) => {
                if self.beside.corrections.confirms_delete(&id) {
                    self.change_corrections(|list| {
                        list.remove(&id);
                    })
                    .unwrap_or_else(Task::none)
                } else {
                    Task::none()
                }
            }
            PanelMessage::Copy(text) => clipboard::write(text),
            PanelMessage::Errata => self.open_errata(),
            PanelMessage::OpenFile => {
                self.open_file(Path::new(NEXT_EDITION));
                Task::none()
            }
            message => {
                self.beside.corrections.update(message);
                Task::none()
            }
        }
    }

    /// Opens the form. It starts with the selected words and their page.
    pub(super) fn start_correction(&mut self) -> Task<Message> {
        let entry = self.selected_correction();
        self.show_correction_form(entry)
    }

    fn show_correction_form(&mut self, entry: Option<Correction>) -> Task<Message> {
        if self.project.is_none() {
            return self.tell("corrections-needs-project");
        }
        self.side_toggles(false);
        let entry = entry.unwrap_or_default();
        let field = if entry.words.is_some() {
            TEXT_INPUT
        } else {
            PAGE_INPUT
        };
        self.beside.corrections.start(&entry);
        operation::focus(field)
    }

    fn selected_correction(&self) -> Option<Correction> {
        let file = self.file.as_deref()?;
        if !self.shows_write() || file == Path::new(NEXT_EDITION) {
            return None;
        }
        let selection = self.editor.document().selection().primary();
        let range = selection.start().offset()..selection.end().offset();
        if range.is_empty() {
            return None;
        }
        Some(self.correction_at(file, range))
    }

    /// A correction of these words of the open file, with the number of their page.
    fn correction_at(&self, file: &Path, range: Range<usize>) -> Correction {
        let text = self.editor.document().buffer().text();
        Correction {
            page: self.page_name_at(range.clone()),
            ..Correction::at(file, &text, range)
        }
    }

    fn page_name_at(&self, range: Range<usize>) -> Option<String> {
        let map = self.pages_map_of_active();
        let place = map.to_compiled(range.start)..map.to_compiled(range.end);
        let analysis = self.pages_analysis.as_ref()?;
        let point = analysis.points_of(&[(self.active_file(), place)])[0]?;
        Some(self.approved.locks.names().name(point.page))
    }

    fn save_correction(&mut self) -> Task<Message> {
        let Some((id, written)) = self.beside.corrections.written() else {
            return Task::none();
        };
        let saved = match id {
            None => self.add_correction(written),
            Some(id) => self.change_correction(&id, |entry| {
                *entry = Correction {
                    id: entry.id.clone(),
                    by: entry.by.clone(),
                    added: entry.added,
                    done: entry.done,
                    ..written
                };
            }),
        };
        // The form keeps its words if the file did not change.
        if saved.is_some() {
            self.beside.corrections.close_form();
        }
        saved.unwrap_or_else(Task::none)
    }

    fn add_correction(&mut self, entry: Correction) -> Option<Task<Message>> {
        let account = self.live.as_ref().map(LiveSession::connection);
        let entry = Correction {
            id: new_name(),
            by: entry
                .by
                .or_else(|| account.map(|account| account.user_name.clone())),
            added: entry.added.or_else(|| Some(today())),
            ..entry
        };
        self.beside.corrections.select(entry.id.clone());
        self.change_corrections(|list| list.add(entry))
    }

    fn change_correction(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Correction),
    ) -> Option<Task<Message>> {
        self.change_corrections(|list| {
            let entry = list.entries().iter().find(|entry| entry.id == id);
            if let Some(mut entry) = entry.cloned() {
                change(&mut entry);
                list.change(entry);
            }
        })
    }

    /// Changes only the lines of an entry in the file. So two persons can change the list at the
    /// same time. `None` if the file cannot change.
    fn change_corrections(
        &mut self,
        change: impl FnOnce(&mut Corrections),
    ) -> Option<Task<Message>> {
        let root = self.book_folder()?;
        let file = Path::new(NEXT_EDITION);
        let before = self.project_text(&root, file);
        let mut list = match Corrections::parse(before.as_deref().unwrap_or_default()) {
            Ok(list) => list,
            Err(error) => {
                self.beside.corrections.expire();
                if !self.beside.corrections.is_open() {
                    self.notice = Some(corrections_panel::wrong_file(error.line, &self.localizer));
                }
                return None;
            }
        };
        change(&mut list);
        let after = list.text();
        let result = self.write_list(&root, file, before.as_deref(), &after);
        self.beside.corrections.expire();
        result.map_err(|problem| self.notice = Some(problem)).ok()
    }

    /// Writes only the different part of a list, or makes its file.
    pub(super) fn write_list(
        &mut self,
        root: &Path,
        file: &Path,
        before: Option<&str>,
        after: &str,
    ) -> Result<Task<Message>, String> {
        let Some(before) = before else {
            return self.make_text_file(root, file, after);
        };
        let edits = difference(before, after).into_iter().collect();
        match self.edit_project_ranges(root, file, edits) {
            Some(problem) => Err(problem),
            None => Ok(Task::none()),
        }
    }

    fn open_errata(&mut self) -> Task<Message> {
        let size = self
            .typeset_document()
            .and_then(|document| page_sizes(&document, false).first().copied());
        let list = self.beside.corrections.entries();
        let errata = ErrataDialog::new(self.book_for_cover().title, size, list);
        self.dialogs.errata = Some(errata);
        Task::none()
    }

    pub(super) fn errata_message(&mut self, message: errata_dialog::Message) -> Task<Message> {
        let Some(errata) = &mut self.dialogs.errata else {
            return Task::none();
        };
        match message {
            errata_dialog::Message::Include(index) => errata.include(index),
            errata_dialog::Message::Copy => return clipboard::write(errata.words(&self.localizer)),
            errata_dialog::Message::Save => {
                errata.start();
                let Some(root) = self.book_folder() else {
                    return Task::none();
                };
                let title = self.localizer.text("errata-save");
                return errata_dialog::pick_target(self.main_window, title, &root)
                    .map(Message::Errata);
            }
            errata_dialog::Message::Target(None) => errata.stop(None),
            errata_dialog::Message::Target(Some(path)) => {
                let sheet = errata.sheet(&self.localizer);
                return errata_dialog::save(sheet, path).map(Message::Errata);
            }
            errata_dialog::Message::Saved(path, Ok(())) => {
                self.dialogs.errata = None;
                let mut args = FluentArgs::new();
                let name = path.file_name().unwrap_or_default();
                args.set("file", name.to_string_lossy().into_owned());
                self.notice = Some(self.localizer.format("errata-saved", &args));
            }
            errata_dialog::Message::Saved(_, Err(reason)) => {
                let mut args = FluentArgs::new();
                args.set("reason", reason);
                errata.stop(Some(self.localizer.format("errata-failed", &args)));
            }
            errata_dialog::Message::Close => self.dialogs.errata = None,
        }
        Task::none()
    }

    /// Where the text of a list in the project folder comes from now.
    pub(super) fn list_source(&self, file: &Path) -> Option<Source> {
        let revision = if self.file.as_deref() == Some(file) {
            Some(self.editor.revision())
        } else {
            self.others.get(file).map(|open| open.editor.revision())
        };
        let root = self.book_folder()?;
        Some(Source { root, revision })
    }

    /// Reads the list again if its file is different from the list on the screen.
    pub(super) fn follow_corrections(&mut self) {
        if !self.beside.corrections.is_open() {
            return;
        }
        let file = Path::new(NEXT_EDITION);
        let Some(source) = self.list_source(file) else {
            return;
        };
        if !self.beside.corrections.is_from(&source) {
            let text = self.project_text(&source.root, file);
            let text = text.as_deref().unwrap_or_default();
            self.beside.corrections.read(source, text);
        }
    }

    /// Shows the words in the text and on the page. An entry without words shows its page.
    fn go_to_correction(&mut self, id: String) -> Task<Message> {
        let entry = self.beside.corrections.entry(&id).cloned();
        self.beside.corrections.select(id);
        let Some(entry) = entry else {
            return Task::none();
        };
        if let Some(file) = corrections_panel::file_of(&entry)
            && self.open_source(Some(file))
        {
            let text = self.editor.document().buffer().text();
            if let Some(place) = entry.place_in(&text) {
                let place = Position::new(place.start)..Position::new(place.end);
                return self.show_commented(&place);
            }
        }
        let locks = &self.approved.locks;
        let page = entry
            .page
            .and_then(|page| locks.names().parse(&page, locks.page_count()))
            .and_then(|pages| pages.first().copied());
        page.map_or_else(Task::none, |page| self.show_page(page))
    }

    /// Moves a ticket to the list. Its first comment is the correction.
    pub(super) fn correct_ticket_later(&mut self, id: Uuid) -> Task<Message> {
        let Some(ticket) = self.tickets.ticket(id).cloned() else {
            return Task::none();
        };
        let Some(first) = ticket.comments.first() else {
            return Task::none();
        };
        let live = self.live.as_ref();
        let place = live.and_then(|live| live.place(&ticket.anchor));
        let place = place.filter(|place| !place.is_empty());
        let passage = match (self.file.as_deref(), place) {
            (Some(file), Some(place)) => {
                self.correction_at(file, place.start.offset()..place.end.offset())
            }
            _ => Correction {
                words: Some(ticket.anchor.quote.clone()),
                ..Correction::default()
            },
        };
        let entry = Correction {
            text: first.text.clone(),
            by: Some(first.author_name.clone()),
            added: Some(day_of(first.created_at)),
            ..passage
        };
        self.beside.corrections.show();
        // The ticket stays open if its words are not in the list.
        let Some(add) = self.add_correction(entry) else {
            return Task::none();
        };
        let resolve = ticket_panel::Message::SetState(id, TicketState::Resolved);
        Task::batch([add, self.ticket_message(resolve)])
    }

    /// Copies the comment of a reader to the list.
    pub(super) fn correct_comment_later(&mut self, comment: &ProofComment) -> Task<Message> {
        let page = usize::try_from(comment.page).unwrap_or(1).saturating_sub(1);
        let entry = Correction {
            page: Some(self.approved.locks.names().name(page)),
            text: comment.text.clone(),
            by: Some(comment.author_name.clone()),
            added: Some(day_of(comment.created_at)),
            ..Correction::default()
        };
        let Some(task) = self.add_correction(entry) else {
            return Task::none();
        };
        self.report(self.localizer.text("corrections-copied"));
        task
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced::widget::text_editor;
    use presswork_api::{Anchor, Comment, Ticket};
    use presswork_project::Scope;
    use presswork_sync::TextDocument;
    use tempfile::TempDir;

    use super::super::send;
    use super::super::server_projects::tests::{MAIN, arrives, opened, server_text};
    use super::*;
    use crate::testing::Hands;

    const CHAPTER: &str = "Hold the wick.\n#pagebreak()\nThen light the the candle.\n";

    fn book() -> (App, TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"Candles\"\n",
        )
        .unwrap();
        fs::write(
            folder.path().join("main.typ"),
            "#set page(\"a5\", numbering: \"1\")\n#include \"one.typ\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("one.typ"), CHAPTER).unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        app.compile_now();
        (app, folder)
    }

    fn act(app: &mut App, message: PanelMessage) {
        send(app, Message::Corrections(message));
    }

    fn select(app: &mut App, words: &str) {
        let text = app.editor.document().buffer().text();
        let start = text.find(words).unwrap();
        let _ = app.select_range(start, start + words.len());
    }

    fn writes(app: &mut App, words: &str) {
        let paste = text_editor::Edit::Paste(std::sync::Arc::new(words.to_owned()));
        act(app, PanelMessage::Text(text_editor::Action::Edit(paste)));
        act(app, PanelMessage::Save);
    }

    fn file_text(folder: &TempDir) -> String {
        fs::read_to_string(folder.path().join(NEXT_EDITION)).unwrap()
    }

    fn entries(folder: &TempDir) -> Vec<Correction> {
        Corrections::parse(&file_text(folder))
            .unwrap()
            .into_entries()
    }

    /// The list has the words "the the" of the second page.
    fn with_entry() -> (App, TempDir, String) {
        let (mut app, folder) = book();
        app.open_file(Path::new("one.typ"));
        select(&mut app, "the the");
        act(&mut app, PanelMessage::Start);
        writes(&mut app, "Delete one.");
        let id = entries(&folder)[0].id.clone();
        (app, folder, id)
    }

    fn selected_words(app: &App) -> String {
        app.editor.selected_text()
    }

    #[test]
    fn the_selected_words_go_into_the_list_with_their_page() {
        let (app, folder, id) = with_entry();

        let entries = entries(&folder);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].page.as_deref(), Some("2"));
        assert_eq!(entries[0].words.as_deref(), Some("the the"));
        assert_eq!(entries[0].text, "Delete one.");
        assert_eq!(entries[0].added, Some(today()));
        assert_eq!(entries[0].by, None);
        let panel = &app.beside.corrections;
        assert!(panel.is_open() && !panel.is_busy());
        assert_eq!(panel.entry(&id), Some(&entries[0]));
    }

    #[test]
    fn a_page_of_the_printed_book_is_sufficient() {
        let (mut app, folder) = book();
        act(&mut app, PanelMessage::Start);
        act(&mut app, PanelMessage::Page("48".to_owned()));
        act(&mut app, PanelMessage::Scope(Scope::NewEdition));

        writes(&mut app, "The total should be 140.");

        let entries = entries(&folder);
        assert_eq!(entries[0].page.as_deref(), Some("48"));
        assert_eq!(entries[0].scope, Scope::NewEdition);
        assert_eq!((&entries[0].words, &entries[0].passage), (&None, &None));
    }

    #[test]
    fn a_click_shows_the_words_in_their_file() {
        let (mut app, _folder, id) = with_entry();
        app.open_file(Path::new("main.typ"));

        act(&mut app, PanelMessage::Go(id));

        assert_eq!(app.file.as_deref(), Some(Path::new("one.typ")));
        assert_eq!(selected_words(&app), "the the");
    }

    #[test]
    fn the_form_is_empty_after_a_click_on_an_entry() {
        let (mut app, folder, id) = with_entry();
        act(&mut app, PanelMessage::Go(id));

        act(&mut app, PanelMessage::Start);
        writes(&mut app, "A new cover.");

        let entries = entries(&folder);
        assert_eq!(entries[1].text, "A new cover.");
        assert_eq!((&entries[1].words, &entries[1].page), (&None, &None));
    }

    #[test]
    fn a_click_finds_the_place_of_corrected_words() {
        let (mut app, _folder, id) = with_entry();
        select(&mut app, "the the");
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::Insert("the".to_owned())),
        );

        act(&mut app, PanelMessage::Go(id));

        assert_eq!(selected_words(&app), "");
        let place = app.cursor().offset();
        let text = app.editor.document().buffer().text();
        assert!(text[..place].ends_with("Then light "), "{place}");
    }

    #[test]
    fn a_click_on_an_entry_without_words_shows_its_page() {
        let (mut app, folder) = book();
        act(&mut app, PanelMessage::Start);
        act(&mut app, PanelMessage::Page("2".to_owned()));
        writes(&mut app, "A larger picture.");
        let id = entries(&folder)[0].id.clone();
        let mut hands = Hands::on(app);
        hands.redraw();

        hands.tell(Message::Corrections(PanelMessage::Go(id)));
        hands.redraw();

        assert_eq!(hands.app.preview.current_page(), Some(1));
    }

    #[test]
    fn an_entry_can_change_and_a_second_click_deletes_it() {
        let (mut app, folder, id) = with_entry();

        act(&mut app, PanelMessage::Done(id.clone(), true));
        assert_eq!(entries(&folder)[0].done, Some(today()));
        act(&mut app, PanelMessage::Move(id.clone(), Scope::NewEdition));
        act(&mut app, PanelMessage::Edit(id.clone()));
        act(&mut app, PanelMessage::Page("3".to_owned()));
        act(&mut app, PanelMessage::Save);

        let changed = &entries(&folder)[0];
        assert_eq!((&changed.id, changed.scope), (&id, Scope::NewEdition));
        assert_eq!(changed.page.as_deref(), Some("3"));
        assert_eq!(
            (changed.done, changed.added),
            (Some(today()), Some(today()))
        );

        act(&mut app, PanelMessage::Delete(id.clone()));
        assert_eq!(entries(&folder).len(), 1);
        act(&mut app, PanelMessage::Delete(id));
        assert_eq!(entries(&folder), []);
    }

    #[test]
    fn the_list_follows_its_file_in_the_editor() {
        let (mut app, folder, id) = with_entry();
        app.open_file(Path::new(NEXT_EDITION));
        act(&mut app, PanelMessage::Done(id.clone(), true));
        let text = app.editor.document().buffer().text();
        assert!(text.contains("done = "), "{text}");

        select(&mut app, "Delete one.");
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::Insert("Delete it.".to_owned())),
        );

        let entry = app.beside.corrections.entry(&id).unwrap();
        assert_eq!(entry.text, "Delete it.");
        drop(folder);
    }

    #[test]
    fn the_list_follows_a_change_of_another_program() {
        let (mut app, folder, id) = with_entry();
        let text = file_text(&folder).replace("Delete one.", "Delete the second one.");
        fs::write(folder.path().join(NEXT_EDITION), text).unwrap();

        send(&mut app, Message::Focused);

        let entry = app.beside.corrections.entry(&id).unwrap();
        assert_eq!(entry.text, "Delete the second one.");
    }

    #[test]
    fn a_wrong_file_stays_as_it_is() {
        let (mut app, folder) = book();
        fs::write(folder.path().join(NEXT_EDITION), "[[correction]\n").unwrap();
        act(&mut app, PanelMessage::Start);

        writes(&mut app, "A new word.");

        assert_eq!(file_text(&folder), "[[correction]\n");
        assert!(app.beside.corrections.is_busy());
    }

    #[test]
    fn a_text_without_a_project_has_no_list() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);

        send(&mut app, Message::MenuItem(crate::menu::Item::Correction));

        assert!(!app.beside.corrections.is_open());
        assert_eq!(
            app.notice,
            Some(app.localizer.text("corrections-needs-project"))
        );
    }

    fn ticket(server: &TextDocument, words: &str) -> Ticket {
        let start = server.text().find(words).unwrap();
        let at = |offset| server.cursor(Position::new(offset)).unwrap();
        Ticket {
            id: Uuid::from_u128(40),
            document_id: MAIN,
            anchor: Anchor {
                start: at(start),
                end: at(start + words.len()),
                quote: words.to_owned(),
            },
            state: TicketState::Open,
            created_by: None,
            comments: vec![Comment {
                id: Uuid::from_u128(41),
                author_id: None,
                author_name: "Ann Lee".to_owned(),
                text: "Delete one.".to_owned(),
                created_at: Timestamp::UNIX_EPOCH,
            }],
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            assignee: None,
            number: 7,
        }
    }

    #[test]
    fn a_ticket_moves_to_the_list() {
        let (mut app, _receiver) = opened();
        let server = server_text("First words of the the book.");
        arrives(&mut app, MAIN, &server);
        app.compile_now();
        let ticket = ticket(&server, "the the");
        let loaded = ticket_panel::Message::Loaded(Ok(vec![ticket.clone()]));
        send(&mut app, Message::Tickets(loaded));

        let later = ticket_panel::Message::CorrectLater(ticket.id);
        send(&mut app, Message::Tickets(later));

        let root = app.book_folder().unwrap();
        let text = fs::read_to_string(root.join(NEXT_EDITION)).unwrap();
        let entries = Corrections::parse(&text).unwrap().into_entries();
        assert_eq!(entries[0].words.as_deref(), Some("the the"));
        assert_eq!(entries[0].page.as_deref(), Some("1"));
        assert_eq!(entries[0].text, "Delete one.");
        assert_eq!(entries[0].by.as_deref(), Some("Ann Lee"));
        assert!(entries[0].passage.is_some());
        assert!(app.beside.corrections.is_open() && !app.tickets.is_open());
    }

    #[test]
    fn a_ticket_stays_open_if_the_list_cannot_change() {
        let (mut app, _receiver) = opened();
        let server = server_text("First words of the the book.");
        arrives(&mut app, MAIN, &server);
        let ticket = ticket(&server, "the the");
        let loaded = ticket_panel::Message::Loaded(Ok(vec![ticket.clone()]));
        send(&mut app, Message::Tickets(loaded));
        let root = app.book_folder().unwrap();
        fs::write(root.join(NEXT_EDITION), "[[correction]\n").unwrap();

        let task = app.correct_ticket_later(ticket.id);

        assert_eq!(task.units(), 0);
        assert!(app.beside.corrections.is_open());
    }

    #[test]
    fn a_comment_of_a_reader_goes_into_the_list() {
        let (mut app, _receiver) = opened();
        arrives(&mut app, MAIN, &server_text("First words."));
        app.compile_now();
        let comment = ProofComment {
            id: Uuid::from_u128(1),
            page: 1,
            x: None,
            y: None,
            author_name: "Cleo".to_owned(),
            text: "A wide space.".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
        };

        let _ = app.correct_comment_later(&comment);

        let root = app.book_folder().unwrap();
        let text = fs::read_to_string(root.join(NEXT_EDITION)).unwrap();
        let entries = Corrections::parse(&text).unwrap().into_entries();
        assert_eq!(entries[0].page.as_deref(), Some("1"));
        assert_eq!(entries[0].by.as_deref(), Some("Cleo"));
        assert_eq!(app.notice, Some(app.localizer.text("corrections-copied")));
    }
}
