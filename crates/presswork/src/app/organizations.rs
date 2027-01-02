use iced::{Element, Task};
use presswork_ui::control::WithKeys as _;
use presswork_ui::widget::pick_list;
use presswork_ui::{font_size, space as gap, style};

use super::{App, Message};
use crate::library_view::LibraryView;
use crate::live_session::Chat;
use crate::server_dialog::{self, Organization};
use crate::workspace::Workspace;

impl App {
    pub(super) fn organizations_listed(&mut self) -> Task<Message> {
        let has_chat = self.live.as_ref().is_some_and(|live| live.chat().is_some());
        if has_chat {
            return if self.workspace == Workspace::Research {
                self.load_library()
            } else {
                Task::none()
            };
        }
        self.server_dialog
            .organizations()
            .into_iter()
            .next()
            .map_or_else(Task::none, |first| self.choose_organization(first))
    }

    pub(super) fn choose_organization(&mut self, organization: Organization) -> Task<Message> {
        let Some(live) = &mut self.live else {
            return Task::none();
        };
        live.join_chat(organization.id, organization.name.clone());
        let shown = self.library.as_ref().map(LibraryView::organization);
        if shown != Some(organization.id) {
            self.library = Some(LibraryView::new(organization.id, organization.name));
        }
        Task::batch([
            self.load_library(),
            self.load_channels(),
            self.load_chat_people(),
            self.reload_books(),
            self.reload_wiki(),
        ])
    }

    pub(super) fn organization_picker(&self) -> Option<Element<'_, Message>> {
        let live = self.live.as_ref()?;
        let organizations = self.server_dialog.organizations();
        if organizations.len() < 2 {
            return None;
        }
        let current = live.chat().map(Chat::organization);
        let selected = organizations
            .iter()
            .find(|organization| Some(organization.id) == current)
            .cloned();
        let picker = pick_list(organizations, selected, |organization| {
            Message::Server(server_dialog::Message::Choose(organization))
        })
        .text_size(font_size::SMALL)
        .padding([gap::XXS, gap::S])
        .style(style::choice)
        .menu_style(style::choices);
        Some(picker.with_keys())
    }
}

#[cfg(test)]
mod tests {
    use presswork_api::{Membership, Role};
    use presswork_client::Api;
    use uuid::Uuid;

    use super::super::send;
    use super::*;
    use crate::live_session::LiveSession;
    use crate::server_dialog::{Connection, Listed};

    const PRESS: Uuid = Uuid::from_u128(1);
    const HILL: Uuid = Uuid::from_u128(3);

    fn membership(organization_id: Uuid, name: &str) -> Membership {
        Membership {
            organization_id,
            name: name.to_owned(),
            role: Role::Member,
            role_name: None,
            permissions: None,
        }
    }

    fn listed_app(memberships: Vec<Membership>) -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        app.live = Some(LiveSession::new(Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }));
        let connection = app.connection().unwrap();
        let _ = app.server_dialog.resume(connection);
        let listed = Listed {
            memberships,
            shelves: Vec::new(),
            me: None,
        };
        send(
            &mut app,
            Message::Server(server_dialog::Message::Loaded(Ok(listed))),
        );
        app
    }

    fn chat_organization(app: &App) -> Option<Uuid> {
        app.live
            .as_ref()
            .and_then(LiveSession::chat)
            .map(Chat::organization)
    }

    #[test]
    fn chat_and_library_start_after_sign_in_without_a_project() {
        let app = listed_app(vec![
            membership(PRESS, "Field Press"),
            membership(HILL, "Hill Press"),
        ]);

        assert!(app.server_project.is_none());
        assert_eq!(chat_organization(&app), Some(PRESS));
        assert_eq!(
            app.library.as_ref().map(LibraryView::organization),
            Some(PRESS)
        );
        assert!(app.organization_picker().is_some());
    }

    #[test]
    fn another_organization_moves_the_chat_and_the_library() {
        let mut app = listed_app(vec![
            membership(PRESS, "Field Press"),
            membership(HILL, "Hill Press"),
        ]);
        let hill = Organization {
            id: HILL,
            name: "Hill Press".to_owned(),
        };

        send(
            &mut app,
            Message::Server(server_dialog::Message::Choose(hill)),
        );

        assert_eq!(chat_organization(&app), Some(HILL));
        assert_eq!(
            app.library.as_ref().map(LibraryView::organization),
            Some(HILL)
        );
    }

    #[test]
    fn a_new_listing_keeps_the_chosen_organization() {
        let memberships = vec![
            membership(PRESS, "Field Press"),
            membership(HILL, "Hill Press"),
        ];
        let mut app = listed_app(memberships.clone());
        let hill = Organization {
            id: HILL,
            name: "Hill Press".to_owned(),
        };
        send(
            &mut app,
            Message::Server(server_dialog::Message::Choose(hill)),
        );

        let listed = Listed {
            memberships,
            shelves: Vec::new(),
            me: None,
        };
        send(
            &mut app,
            Message::Server(server_dialog::Message::Loaded(Ok(listed))),
        );

        assert_eq!(chat_organization(&app), Some(HILL));
    }

    #[test]
    fn one_organization_shows_no_switch() {
        let app = listed_app(vec![membership(PRESS, "Field Press")]);

        assert_eq!(chat_organization(&app), Some(PRESS));
        assert!(app.organization_picker().is_none());
    }
}
