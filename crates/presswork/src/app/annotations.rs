//! The notes in the files of the library: live changes, notices, and the last page.

use iced::Task;
use presswork_api::AnnotationNotice;
use uuid::Uuid;

use super::{App, Message};
use crate::library_view::{self, LibraryView};
use crate::workspace::Workspace;

impl App {
    /// Gets the notes again for the open file, or only if it is this one.
    pub(super) fn refresh_annotations(&self, edition: Option<Uuid>) -> Task<Message> {
        self.library
            .as_ref()
            .and_then(|library| library.reload_notes(edition))
            .map_or_else(Task::none, |task| task.map(Message::Library))
    }

    /// Gets the corrections of the recognized text again after a change by another person.
    pub(super) fn refresh_text_fixes(&self, edition: Uuid) -> Task<Message> {
        self.library
            .as_ref()
            .and_then(|library| library.reload_scan_text(edition))
            .map_or_else(Task::none, |task| task.map(Message::Library))
    }

    pub(super) fn open_annotation(&mut self, notice: &AnnotationNotice) -> Task<Message> {
        let shown = self.library.as_ref().map(LibraryView::organization);
        let other = self
            .server_dialog
            .organizations()
            .into_iter()
            .filter(|organization| Some(organization.id) != shown)
            .find(|organization| organization.id == notice.organization);
        let load = match other {
            Some(organization) => {
                self.admin = None;
                self.show_workspace(Workspace::Research);
                self.choose_organization(organization)
            }
            None => self.select_workspace(Workspace::Research),
        };
        let open = match (&mut self.library, &self.live) {
            (Some(library), Some(live)) => library
                .open_note(notice, live.connection())
                .map(Message::Library),
            _ => Task::none(),
        };
        Task::batch([load, open, self.focus_library_window()])
    }

    /// A file opens at the page that the person read last.
    pub(super) fn with_last_page(&self, message: library_view::Message) -> library_view::Message {
        match message {
            library_view::Message::Read(edition, None) => {
                library_view::Message::Read(edition, self.beside.reading.page(edition))
            }
            message => message,
        }
    }

    pub(super) fn keep_reading_place(&mut self) {
        let place = self.library.as_ref().and_then(LibraryView::reading_place);
        if let Some((edition, page)) = place {
            self.beside.reading.keep(edition, page);
        }
    }
}
