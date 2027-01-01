//! The links in the texts of the team: `#12`, and addresses of the web.

use iced::Task;
use presswork_api::{Reference, ReferenceTarget};
use uuid::Uuid;

use super::{App, Message};
use crate::i18n::FluentArgs;
use crate::linked_text::TextLink;
use crate::live_session::Chat;
use crate::number_links;
use crate::server_dialog::Problem;

impl App {
    pub(super) fn links_organization(&self) -> Option<Uuid> {
        self.numbers.organization().or_else(|| {
            let live = self.live.as_ref()?;
            live.chat().map(Chat::organization)
        })
    }

    /// Opens a link in the chat or in the wiki.
    pub(super) fn follow_team_link(&mut self, link: TextLink) -> Task<Message> {
        self.follow_link(self.wiki_organization(), link)
    }

    /// Opens a link in a text of this organization.
    pub(super) fn follow_link(
        &mut self,
        organization: Option<Uuid>,
        link: TextLink,
    ) -> Task<Message> {
        let number = match link {
            TextLink::Number(number) => number,
            TextLink::Web(url) => {
                (self.opener.link)(&url);
                return Task::none();
            }
        };
        if organization == self.links_organization() {
            return self.open_number(number);
        }
        let connection = self.live.as_ref().map(|live| live.connection().clone());
        let (Some(organization), Some(connection)) = (organization, connection) else {
            return Task::none();
        };
        let found = number_links::look_up(connection, organization, number);
        Task::perform(found, move |result| {
            Message::LinkFound(organization, number, result)
        })
    }

    pub(super) fn link_found(
        &mut self,
        organization: Uuid,
        number: i64,
        result: Result<Option<Reference>, Problem>,
    ) -> Task<Message> {
        match result {
            Ok(Some(reference)) => self.open_target(Some(organization), reference.target),
            Ok(None) => {
                self.tell_missing(number);
                Task::none()
            }
            Err(problem) => {
                tracing::warn!(?problem, "The link did not open");
                Task::none()
            }
        }
    }

    pub(super) fn tell_missing(&mut self, number: i64) {
        let mut args = FluentArgs::new();
        args.set("number", number);
        self.notice = Some(self.localizer.format("reference-missing", &args));
    }

    pub(super) fn open_target(
        &mut self,
        organization: Option<Uuid>,
        target: ReferenceTarget,
    ) -> Task<Message> {
        match target {
            ReferenceTarget::Page { page, .. } => self.open_page(organization, page),
            ReferenceTarget::Ticket {
                ticket,
                project_id,
                path,
            } => self.open_ticket(ticket.document_id, project_id, path, ticket.id),
            ReferenceTarget::Task { task, project_name } => {
                self.open_task(task.project_id, project_name, organization, task.id)
            }
        }
    }
}
