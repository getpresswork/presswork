use std::time::Instant;

use iced::Task;
use presswork_api::{ProofComment, ProofNotice};
use presswork_preview::PageNote;
use presswork_typst::{Area, PagePoint};
use uuid::Uuid;

use super::{App, Message};
use crate::proofs_view::{self, ProofsView};
use crate::workspace::Workspace;

/// The half of the side of the box at the place of a comment, in points.
const MARK: f64 = 7.0;
const SHOWN_CHARACTERS: usize = 240;

impl App {
    pub(super) fn proofs_message(&mut self, message: proofs_view::Message) -> Task<Message> {
        if matches!(message, proofs_view::Message::Make) && self.tried_package().is_some() {
            return self.tell("draft-no-export");
        }
        if let proofs_view::Message::CorrectLater(id) = message {
            let proofs = self.proofs.as_ref();
            let comment = proofs.and_then(|proofs| proofs.comment(id)).cloned();
            return comment.map_or_else(Task::none, |comment| self.correct_comment_later(&comment));
        }
        let shown = match &message {
            proofs_view::Message::Show(id) => self
                .proofs
                .as_ref()
                .and_then(|proofs| proofs.comment(*id))
                .cloned(),
            _ => None,
        };
        let document = matches!(message, proofs_view::Message::Make)
            .then(|| self.typeset_document())
            .flatten();
        let task = match (&mut self.proofs, &self.live) {
            (Some(proofs), Some(live)) => proofs
                .update(message, live.connection(), document)
                .map(Message::Proofs),
            _ => Task::none(),
        };
        match shown {
            Some(comment) => Task::batch([task, self.show_proof_comment(&comment)]),
            None => task,
        }
    }

    /// Shows the page of a comment, with its words at the place that the reader selected.
    fn show_proof_comment(&mut self, comment: &ProofComment) -> Task<Message> {
        let open = self.select_workspace(Workspace::Typeset);
        let page = usize::try_from(comment.page).unwrap_or(1).saturating_sub(1);
        let place = comment
            .x
            .zip(comment.y)
            .and_then(|(across, down)| self.preview.point_at(page, across, down));
        let show = match place {
            Some(point) => {
                self.preview.set_note(Some(note(comment, point)));
                self.preview.show_point(point, Instant::now())
            }
            None => self.preview.go_to_page(page),
        };
        let pages = self.preview.render(Message::PagesRendered);
        Task::batch([open, show, pages])
    }

    pub(super) fn load_proofs(&mut self) -> Task<Message> {
        match (&mut self.proofs, &self.live) {
            (Some(proofs), Some(live)) => proofs.load(live.connection()).map(Message::Proofs),
            _ => Task::none(),
        }
    }

    /// Gets the new comments while the proofs are on the screen.
    pub(super) fn refresh_proof(&mut self, project: Uuid, proof: Uuid) -> Task<Message> {
        match (&mut self.proofs, &self.live) {
            (Some(proofs), Some(live)) if proofs.project() == project => proofs
                .refresh(proof, live.connection())
                .map(Message::Proofs),
            _ => Task::none(),
        }
    }

    pub(super) fn open_proof(&mut self, project: Uuid, notice: &ProofNotice) -> Task<Message> {
        let mut proofs = self
            .proofs
            .take()
            .filter(|proofs| proofs.project() == project)
            .unwrap_or_else(|| ProofsView::new(project, notice.project_name.clone()));
        let load = self.live.as_ref().map_or_else(Task::none, |live| {
            proofs
                .reveal(notice.proof, notice.page, live.connection())
                .map(Message::Proofs)
        });
        self.proofs = Some(proofs);
        self.admin = None;
        self.show_workspace(Workspace::Publish);
        load
    }

    pub(super) fn show_own_proofs(&mut self) {
        self.publish.forget_trouble();
        if let Some(server) = &self.server_project {
            if !self.can_make_proofs() {
                let project = server.id();
                let name = self.server_dialog.project_name(project).unwrap_or_default();
                self.proofs = Some(ProofsView::new(project, name));
            }
        } else if self.project.is_some() {
            self.proofs = None;
        }
    }

    pub(super) fn can_make_proofs(&self) -> bool {
        let shown = self.proofs.as_ref().map(ProofsView::project);
        self.server_project
            .as_ref()
            .is_some_and(|server| shown == Some(server.id()))
    }
}

fn note(comment: &ProofComment, point: PagePoint) -> PageNote {
    let mut words: String = comment.text.chars().take(SHOWN_CHARACTERS).collect();
    if words.len() < comment.text.len() {
        words.push('…');
    }
    PageNote {
        page: point.page,
        area: Area {
            x: point.x - MARK,
            y: point.y - MARK,
            width: 2.0 * MARK,
            height: 2.0 * MARK,
        },
        text: format!("{}: {words}", comment.author_name),
        show: None,
    }
}

#[cfg(test)]
mod tests {
    use presswork_api::live::ServerMessage;

    use super::super::send;
    use super::super::server_projects::tests::{MAIN, PROJECT, arrives, opened, server_text};
    use super::*;
    use crate::live_session;

    const PROOF: Uuid = Uuid::from_u128(70);

    fn comment(id: u128, x: Option<f64>, text: &str) -> ProofComment {
        ProofComment {
            id: Uuid::from_u128(id),
            page: 1,
            x,
            y: x,
            author_name: "Cleo".to_owned(),
            text: text.to_owned(),
            created_at: jiff::Timestamp::UNIX_EPOCH,
        }
    }

    fn with_comments(comments: Vec<ProofComment>) -> App {
        let (mut app, _receiver) = opened();
        arrives(&mut app, MAIN, &server_text("First words."));
        app.compile_now();
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));
        for message in [
            proofs_view::Message::Open(PROOF),
            proofs_view::Message::CommentsLoaded(PROOF, Ok(comments)),
        ] {
            send(&mut app, Message::Proofs(message));
        }
        app
    }

    fn show(app: &mut App, id: u128) {
        let message = proofs_view::Message::Show(Uuid::from_u128(id));
        send(app, Message::Proofs(message));
    }

    #[test]
    fn a_comment_of_a_reader_shows_at_its_place_with_its_words() {
        let mut app = with_comments(vec![comment(1, Some(0.5), "A wide space.")]);

        show(&mut app, 1);

        assert_eq!(app.workspace, Workspace::Typeset);
        let middle = app.preview.point_at(0, 0.5, 0.5).unwrap();
        let note = app.preview.note().unwrap();
        assert_eq!((note.page, note.text.as_str()), (0, "Cleo: A wide space."));
        assert_eq!(note.area.x + note.area.width / 2.0, middle.x);
        assert_eq!(note.area.y + note.area.height / 2.0, middle.y);
    }

    #[test]
    fn a_comment_on_a_full_page_shows_the_page() {
        let mut app = with_comments(vec![comment(1, None, "All good.")]);

        show(&mut app, 1);

        assert_eq!(app.workspace, Workspace::Typeset);
        assert_eq!(app.preview.note(), None);
    }

    #[test]
    fn a_long_comment_is_short_in_the_note() {
        let long = "é".repeat(SHOWN_CHARACTERS + 1);
        let place = PagePoint {
            page: 0,
            x: 10.0,
            y: 10.0,
        };

        let short = note(&comment(1, None, &long), place).text;

        assert_eq!(
            short.chars().count(),
            "Cleo: …".chars().count() + SHOWN_CHARACTERS
        );
        assert_eq!(
            note(&comment(1, None, "Short."), place).text,
            "Cleo: Short."
        );
    }

    #[test]
    fn a_change_of_a_proof_of_this_project_gets_the_list_and_its_comments_again() {
        let mut app = with_comments(Vec::new());
        let mut changed = |project: Uuid, proof: Uuid| {
            let message = ServerMessage::ProofChanged { project, proof };
            app.update(Message::Live(live_session::Event::Received(message)))
                .units()
        };

        let elsewhere = changed(Uuid::from_u128(90), PROOF);

        assert_eq!(changed(PROJECT, Uuid::from_u128(71)), elsewhere + 1);
        assert_eq!(changed(PROJECT, PROOF), elsewhere + 2);
    }
}
