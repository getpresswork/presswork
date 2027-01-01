//! The wiki in the Plan workspace (D526).

use iced::{Element, Task, event, window};
use presswork_api::{MentionPlace, Permission};
use presswork_ui::color::Colors;
use presswork_ui::theme as ui_theme;
use uuid::Uuid;

use super::{App, Menu, Message, PlanList, escape_key};
use crate::archive::{Message as ArchiveMessage, Question};
use crate::linked_text::TextLink;
use crate::live_session::{Arrived, Chat};
use crate::page_titles::PageTitles;
use crate::people::{self, People};
use crate::server_dialog::Organization;
use crate::wiki;
use crate::workspace::Workspace;

type FromPeople = fn(people::Message) -> Message;
type KeyFilter = fn(iced::Event, event::Status, window::Id) -> Option<Message>;

impl App {
    pub(super) fn wiki_organization(&self) -> Option<Uuid> {
        self.live.as_ref()?.chat().map(Chat::organization)
    }

    /// A page can name each project, so a person who does not see all projects has no wiki.
    /// Nothing before the server gives the rights.
    fn wiki_right(&self) -> Option<bool> {
        let rights = self.server_dialog.rights(self.wiki_organization()?)?;
        Some(rights.contains(Permission::SeeAllProjects))
    }

    pub(super) fn has_wiki(&self) -> bool {
        self.wiki_right() == Some(true)
    }

    pub(super) fn shows_wiki(&self) -> bool {
        self.plan == PlanList::Wiki && self.has_wiki()
    }

    fn is_at_the_wiki(&self) -> bool {
        self.workspace == Workspace::Plan && self.shows_wiki() && self.admin.is_none()
    }

    pub(super) fn load_wiki(&mut self) -> Task<Message> {
        let organization = self.wiki_organization();
        let (Some(organization), Some(live)) = (organization, &mut self.live) else {
            return Task::none();
        };
        self.wiki.load(organization, live).map(Message::Wiki)
    }

    /// The chat, the tasks, and the tickets show the titles of the pages, so the list is always
    /// there.
    pub(super) fn reload_wiki(&mut self) -> Task<Message> {
        if self.has_wiki() {
            self.load_wiki()
        } else {
            Task::none()
        }
    }

    pub(super) fn wiki_changed(&mut self, organization: Uuid) -> Task<Message> {
        self.numbers.forget_pages();
        let pages = if self.wiki_organization() == Some(organization) {
            self.reload_wiki()
        } else {
            Task::none()
        };
        Task::batch([pages, self.refresh_archive(organization)])
    }

    pub(super) fn wiki_message(&mut self, message: wiki::Message) -> Task<Message> {
        match message {
            wiki::Message::Delete(page) => self.ask_page_delete(page),
            wiki::Message::Archive => match self.wiki_press() {
                Some(press) => self.archive_message(ArchiveMessage::Open(press)),
                None => Task::none(),
            },
            wiki::Message::People(people::Message::ToggleList) => {
                self.toggle_menu(Menu::People);
                Task::none()
            }
            wiki::Message::Follow(link) => self.follow_team_link(link),
            wiki::Message::Mentioned(place) => self.open_mention(&place),
            message => match &mut self.live {
                Some(live) => self.wiki.update(message, live).map(Message::Wiki),
                None => Task::none(),
            },
        }
    }

    /// The titles for the links in the chat, the tasks, and the tickets. An open project can be
    /// from a different organization, and then its numbers are not for these pages.
    fn share_titles(&mut self) {
        let (wiki, titles) = (self.wiki.organization(), self.wiki.titles().clone());
        let of = |organization: Option<Uuid>| {
            let is_same = organization.is_some() && organization == wiki;
            if is_same {
                titles.clone()
            } else {
                PageTitles::default()
            }
        };
        self.tickets.set_pages(of(self.tickets.organization()));
        if let Some(tasks) = &mut self.tasks {
            tasks.set_pages(of(tasks.organization()));
        }
        self.chat.set_pages(titles);
    }

    /// Opens the place that mentions a page.
    fn open_mention(&mut self, place: &MentionPlace) -> Task<Message> {
        match place {
            MentionPlace::Page { page, .. } => self.wiki_message(wiki::Message::Open(*page)),
            MentionPlace::Task { number, .. } | MentionPlace::Ticket { number, .. } => {
                self.follow_team_link(TextLink::Number(*number))
            }
            MentionPlace::Message {
                channel, thread, ..
            } => self.show_chat(self.wiki_organization(), *channel, *thread),
        }
    }

    /// Opens a page of the wiki from a different place.
    pub(super) fn open_page(&mut self, organization: Option<Uuid>, page: Uuid) -> Task<Message> {
        let mut organizations = self.server_dialog.organizations().into_iter();
        let other = organizations.find(|press| {
            Some(press.id) == organization && Some(press.id) != self.wiki_organization()
        });
        let chosen = other.map_or_else(Task::none, |press| self.choose_organization(press));
        self.plan = PlanList::Wiki;
        let shown = self.select_workspace(Workspace::Plan);
        let opened = self.wiki_message(wiki::Message::Open(page));
        Task::batch([chosen, shown, opened])
    }

    fn wiki_press(&self) -> Option<Organization> {
        let id = self.wiki_organization()?;
        let organizations = self.server_dialog.organizations();
        organizations.into_iter().find(|press| press.id == id)
    }

    fn ask_page_delete(&mut self, page: Uuid) -> Task<Message> {
        let title = self.wiki.find(page).map(|page| page.title.clone());
        let (Some(organization), Some(name)) = (self.wiki_press(), title) else {
            return Task::none();
        };
        self.archive_message(ArchiveMessage::Ask(Question::Page {
            organization,
            id: page,
            name,
            has_below: self.wiki.has_below(page),
        }))
    }

    /// A text from the server that is for the open page does not go to the files.
    pub(super) fn arrived_in_the_wiki(&mut self, arrived: Arrived) -> Option<Arrived> {
        match &self.live {
            Some(live) => self.wiki.arrived(arrived, live),
            None => Some(arrived),
        }
    }

    pub(super) fn refresh_wiki(&mut self, colors: &Colors) -> Task<Message> {
        if self.wiki_right() == Some(false) {
            self.wiki = wiki::Wiki::default();
            return Task::none();
        }
        let is_new = self.has_wiki() && self.wiki.organization() != self.wiki_organization();
        let loaded = if is_new {
            self.load_wiki()
        } else {
            Task::none()
        };
        self.share_titles();
        let is_shown = self.is_at_the_wiki();
        let Some(live) = &mut self.live else {
            return Task::none();
        };
        let wiki = self.wiki.refresh(live, is_shown, colors).map(Message::Wiki);
        Task::batch([loaded, wiki])
    }

    pub(super) fn wiki_view(&self) -> (Element<'_, Message>, Option<Element<'_, Message>>) {
        let colors = ui_theme::colors(&self.theme());
        let account = self.server_dialog.account(self.wiki_organization());
        let page = self.wiki.view(&self.localizer, colors, account);
        let history = self.wiki.history(&self.localizer, colors);
        (
            page.map(Message::Wiki),
            history.map(|panel| panel.map(Message::Wiki)),
        )
    }

    /// The other persons in the text that shows, and the message for a click on one of them.
    pub(super) fn people_here(&self) -> Option<(&People, FromPeople)> {
        if self.shows_write() {
            return Some((&self.people, Message::People));
        }
        let people = self.wiki.people().filter(|_| self.is_at_the_wiki())?;
        Some((people, |message| {
            Message::Wiki(wiki::Message::People(message))
        }))
    }

    /// The function that finds Escape, while Escape closes something in the wiki.
    pub(super) fn wiki_escape(&self) -> Option<KeyFilter> {
        self.wiki_key(WikiKey::Escape)?;
        // The field of a name uses Escape to lose the focus.
        let names = self.wiki.is_naming();
        self.menu.is_none().then_some(if names {
            escape_key as KeyFilter
        } else {
            free_escape_key
        })
    }

    /// The message for F2, F4, or Escape in the wiki.
    pub(super) fn wiki_key(&self, key: WikiKey) -> Option<Message> {
        if !self.is_at_the_wiki() {
            return None;
        }
        let message = match key {
            WikiKey::Rename => self.wiki.rename_open(),
            WikiKey::Edit => self.wiki.edit_or_read(),
            WikiKey::Escape => self.wiki.escape(),
        };
        message.map(Message::Wiki)
    }
}

/// A menu and several cursors in the text use Escape first.
fn free_escape_key(
    event: iced::Event,
    status: event::Status,
    window: window::Id,
) -> Option<Message> {
    let is_free = status == event::Status::Ignored;
    escape_key(event, status, window).filter(|_| is_free)
}

#[cfg(test)]
impl App {
    /// The pictures of the tests do not wait for the background.
    pub(crate) fn draw_wiki_now(&mut self) {
        let colors = ui_theme::colors(&self.theme());
        self.wiki.draw_now(colors);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WikiKey {
    Rename,
    Edit,
    Escape,
}

#[cfg(test)]
pub(super) mod tests {
    use iced::keyboard::{Modifiers, key::Named};
    use iced_test::simulator;
    use presswork_api::live::{ClientMessage, Peer, Presence, ServerMessage};
    use presswork_api::{Me, Membership, Permissions, Role, WikiPage};
    use presswork_editor::Action;
    use presswork_sync::TextDocument;
    use presswork_text::Position;

    use std::path::Path;

    use super::super::send;
    use super::super::server_projects::tests::{arrives, connected, sent, server_text};
    use super::*;
    use crate::live_session::Event;
    use crate::server_dialog::{self, Connection, Listed};
    use crate::testing::{Hands, key_press};

    pub(crate) const PRESS: Uuid = Uuid::from_u128(1);
    const RULES: Uuid = Uuid::from_u128(11);
    const ANN: Uuid = Uuid::from_u128(0xa1);

    /// The app of a person who is at the Plan workspace.
    pub(crate) fn app(sees_all_projects: bool) -> App {
        app_in(None, sees_all_projects)
    }

    /// The folder keeps the unsent texts.
    pub(crate) fn app_in(folder: Option<&Path>, sees_all_projects: bool) -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        app.beside.unsent_texts = folder.map(Path::to_path_buf);
        send(&mut app, Message::MenuItem(crate::menu::Item::Connect));
        let connection = Connection {
            api: presswork_client::Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann Lee".to_owned(),
        };
        let signed_in = server_dialog::Message::SignedIn(Ok(connection));
        send(&mut app, Message::Server(signed_in));
        list(&mut app, sees_all_projects);
        send(&mut app, Message::Server(server_dialog::Message::Close));
        send(&mut app, Message::SelectWorkspace(Workspace::Plan));
        app
    }

    fn list(app: &mut App, sees_all_projects: bool) {
        let permissions = if sees_all_projects {
            Permissions::of_an_editor()
        } else {
            Permissions::from_iter([Permission::EditText])
        };
        let listed = Listed {
            memberships: vec![Membership {
                organization_id: PRESS,
                name: "Field Press".to_owned(),
                role: Role::Member,
                role_name: None,
                permissions: Some(permissions),
            }],
            shelves: Vec::new(),
            me: Some(Me {
                id: ANN,
                name: "Ann Lee".to_owned(),
                email: "ann@example.com".to_owned(),
                server_admin: false,
                summary_email: None,
                two_factor: false,
            }),
        };
        let loaded = server_dialog::Message::Loaded(Ok(listed));
        send(app, Message::Server(loaded));
    }

    fn with_pages() -> App {
        with_pages_in(None)
    }

    fn with_pages_in(folder: Option<&Path>) -> App {
        let mut app = app_in(folder, true);
        send(&mut app, Message::ShowPlan(PlanList::Wiki));
        let page = WikiPage {
            id: RULES,
            parent: None,
            title: "House rules".to_owned(),
            number: 12,
            created_by: Some(ANN),
            changed_at: jiff::Timestamp::UNIX_EPOCH,
            changed_by_name: None,
        };
        let loaded = wiki::Message::Loaded(PRESS, Ok(vec![page]));
        send(&mut app, Message::Wiki(loaded));
        app
    }

    #[test]
    fn words_without_a_connection_are_on_the_page_after_a_close() {
        let folder = tempfile::tempdir().unwrap();
        let server = server_text("Use the serial comma.");
        let mut last = with_pages_in(Some(folder.path()));
        let _receiver = connected(&mut last);
        arrives(&mut last, RULES, &server);
        send(&mut last, Message::Live(Event::Disconnected));
        send(&mut last, Message::Wiki(wiki::Message::Edit(RULES)));
        let words = Action::Insert("Always. ".to_owned());
        send(&mut last, Message::Wiki(wiki::Message::Editor(words)));
        drop(last);

        let mut app = with_pages_in(Some(folder.path()));
        let mut receiver = connected(&mut app);
        arrives(&mut app, RULES, &server);

        assert_eq!(app.wiki.text(), "Always. Use the serial comma.");
        let messages = sent(&mut receiver);
        let is_change = |message: &ClientMessage| {
            matches!(
                message,
                ClientMessage::Updates {
                    document: RULES,
                    ..
                }
            )
        };
        assert!(messages.iter().any(is_change), "{messages:?}");
    }

    #[test]
    fn the_plan_workspace_has_the_wiki() {
        let mut app = app(true);

        let mut ui = simulator(app.view());
        ui.click("Wiki").unwrap();
        for message in ui.into_messages().collect::<Vec<_>>() {
            send(&mut app, message);
        }

        assert!(app.shows_wiki());
        assert!(!app.shows_your_tasks());
        assert!(simulator(app.view()).find("Pages").is_ok());
    }

    #[test]
    fn a_person_who_does_not_see_all_projects_has_no_wiki() {
        let app = app(false);

        assert!(simulator(app.view()).find("Books").is_ok());
        assert!(simulator(app.view()).find("Wiki").is_err());
    }

    #[test]
    fn the_wiki_goes_away_with_the_right() {
        let mut app = with_pages();
        assert!(simulator(app.view()).find("Pages").is_ok());

        list(&mut app, false);

        assert!(!app.shows_wiki());
        assert!(app.wiki.find(RULES).is_none());
        assert!(simulator(app.view()).find("Pages").is_err());
    }

    #[test]
    fn the_keys_start_and_close_the_editor() {
        let mut hands = Hands::on(with_pages());

        hands.press(Named::F4, Modifiers::empty());
        assert!(hands.shows("Done"));
        hands.tell(Message::Escape);
        assert!(hands.shows("Edit"));
        hands.press(Named::F2, Modifiers::empty());
        hands.types("Rules of the press");
        hands.press(Named::Enter, Modifiers::empty());

        let title = &hands.app.wiki.find(RULES).unwrap().title;
        assert_eq!(title, "Rules of the press");
    }

    #[test]
    fn escape_goes_to_the_wiki_only_if_nothing_else_uses_it() {
        let closes = |app: &App, status| {
            let escape = app.wiki_escape()?;
            escape(key_press(Named::Escape), status, window::Id::unique())
        };
        let mut app = with_pages();
        assert!(app.wiki_escape().is_none());

        send(&mut app, Message::Wiki(wiki::Message::Edit(RULES)));
        assert!(closes(&app, event::Status::Ignored).is_some());
        assert!(closes(&app, event::Status::Captured).is_none());

        send(&mut app, Message::Wiki(wiki::Message::Rename(RULES)));
        assert!(closes(&app, event::Status::Captured).is_some());
    }

    #[test]
    fn the_question_before_a_delete_names_the_page() {
        let mut app = with_pages();

        send(&mut app, Message::Wiki(wiki::Message::Delete(RULES)));

        let question = "Delete the page “House rules”?";
        assert!(simulator(app.view()).find(question).is_ok());
        send(&mut app, Message::Escape);
        assert!(simulator(app.view()).find(question).is_err());
    }

    #[test]
    fn a_link_to_a_page_opens_it_from_a_different_place() {
        let mut app = with_pages();
        send(&mut app, Message::ShowPlan(PlanList::Yours));
        send(&mut app, Message::SelectWorkspace(Workspace::Home));
        let _ = app.chat_message(crate::chat_panel::Message::Link(TextLink::Number(12)));
        let reference = presswork_api::Reference {
            number: 12,
            target: presswork_api::ReferenceTarget::Page {
                page: RULES,
                title: "House rules".to_owned(),
            },
            backlinks: Vec::new(),
            mentions: Vec::new(),
        };

        send(&mut app, Message::LinkFound(PRESS, 12, Ok(Some(reference))));

        assert!(app.is_at_the_wiki());
        assert!(simulator(app.view()).find("House rules").is_ok());
        send(&mut app, Message::LinkFound(PRESS, 99, Ok(None)));
        let notice = "#99 is not a ticket, a task, or a page of this organization.";
        assert_eq!(app.notice.as_deref(), Some(notice));
    }

    #[test]
    fn the_search_opens_a_page_by_its_title_and_by_its_text() {
        use crate::search_everywhere::Message as Search;
        let hit = presswork_api::WikiMatch {
            page: RULES,
            excerpt: "Use the serial comma.".to_owned(),
        };
        for (words, hits) in [("house", Vec::new()), ("serial", vec![hit])] {
            let mut app = with_pages();
            send(&mut app, Message::SelectWorkspace(Workspace::Home));
            send(&mut app, Message::DoubleShift);
            send(&mut app, Message::Search(Search::Query(words.to_owned())));
            send(
                &mut app,
                Message::Search(Search::Found(words.to_owned(), hits)),
            );

            send(&mut app, Message::Search(Search::Submit));

            assert!(app.is_at_the_wiki(), "{words}");
        }
    }

    #[test]
    fn the_archive_opens_from_the_wiki() {
        let mut app = with_pages();

        send(&mut app, Message::Wiki(wiki::Message::Archive));

        assert!(simulator(app.view()).find("Archive of Field Press").is_ok());
    }

    #[test]
    fn a_change_of_another_person_loads_the_pages_again() {
        let mut app = with_pages();
        let changed = |organization| {
            Message::Live(Event::Received(ServerMessage::WikiChanged { organization }))
        };

        assert!(app.update(changed(PRESS)).units() > 0);
        send(&mut app, Message::SelectWorkspace(Workspace::Write));
        assert!(!app.is_at_the_wiki());
    }

    #[test]
    fn a_click_on_a_person_in_the_status_bar_opens_the_editor() {
        let mut app = with_pages();
        let text = TextDocument::new();
        let subscribed = ServerMessage::Subscribed {
            document: RULES,
            version: text.version(),
            data: text.updates_since(&text.version()).unwrap(),
        };
        send(&mut app, Message::Live(Event::Received(subscribed)));
        let peer = Peer {
            connection: 9,
            user: Uuid::from_u128(0xb1),
            name: "Ben Cole".to_owned(),
        };
        let presence = Box::new(Presence {
            view: text.cursor(Position::new(0)),
            ..Presence::default()
        });
        let ben = ServerMessage::Presence {
            document: RULES,
            peer,
            presence,
        };
        send(&mut app, Message::Live(Event::Received(ben)));

        let mut ui = simulator(app.view());
        ui.click("Ben Cole").unwrap();
        for message in ui.into_messages().collect::<Vec<_>>() {
            send(&mut app, message);
        }

        assert!(simulator(app.view()).find("Done").is_ok());
        send(&mut app, Message::SelectWorkspace(Workspace::Home));
        assert!(simulator(app.view()).find("Ben Cole").is_err());
    }

    #[test]
    fn a_person_without_a_server_has_no_wiki() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);

        send(&mut app, Message::SelectWorkspace(Workspace::Plan));

        assert!(simulator(app.view()).find("Wiki").is_err());
        let task = app.update(Message::Wiki(wiki::Message::Archive));
        assert_eq!(task.units(), 0);
    }
}
