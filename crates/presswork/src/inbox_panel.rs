use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, space};
use iced::{Element, Fill, Task};
use jiff::tz::TimeZone;
use presswork_api::{Notification, NotificationKind, PermissionAnswer};
use presswork_i18n::dates;
use presswork_ui::avatar::large_avatar;
use presswork_ui::icon::Icon;
use presswork_ui::skeleton::{Mark, skeleton};
use presswork_ui::status::status;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{scrollable, small_button, text};
use presswork_ui::{font, font_size, line_height, size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{Connection, Problem, problem, problem_text};
use crate::{right_click, strip, tool_header};

const QUOTE_CHARACTERS: usize = 80;
const READ_ALL: &str = "inbox-read-all-button";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 27] = [
    "inbox-proof-commented",
    "inbox-proof-place",
    "inbox-task-mentioned",
    "inbox-task-commented",
    "inbox-toggle",
    "inbox-title",
    "inbox-empty",
    "inbox-read-all",
    "inbox-assigned",
    "inbox-mentioned",
    "inbox-replied",
    "inbox-note-replied",
    "inbox-note-mentioned",
    "inbox-chat-mentioned",
    "inbox-chat-replied",
    "inbox-task-assigned",
    "inbox-permission-requested",
    "inbox-permission-day",
    "inbox-permission-week",
    "inbox-permission-refused",
    "inbox-allow-day",
    "inbox-allow-week",
    "inbox-refuse",
    "inbox-answered-day",
    "inbox-answered-week",
    "inbox-answered-refused",
    "inbox-project-gone",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Toggle,
    Close,
    Loaded(Result<Vec<Notification>, Problem>),
    Open(Uuid),
    ReadAll,
    Copy(String),
    Marked(Result<(), Problem>),
    /// The answer of an administrator to the request in a notice.
    Answer(Uuid, PermissionAnswer),
    Answered(Uuid, PermissionAnswer, Result<(), Problem>),
}

#[derive(Debug)]
pub(crate) struct InboxPanel {
    open: bool,
    notifications: Option<Vec<Notification>>,
    problem: Option<Problem>,
    /// The notice whose answer is on its way to the server.
    answering: Option<Uuid>,
    zone: TimeZone,
}

impl Default for InboxPanel {
    fn default() -> Self {
        Self::new(TimeZone::system())
    }
}

impl InboxPanel {
    pub(crate) fn new(zone: TimeZone) -> Self {
        Self {
            open: false,
            notifications: None,
            problem: None,
            answering: None,
            zone,
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    pub(crate) fn unread(&self) -> usize {
        self.notifications
            .iter()
            .flatten()
            .filter(|notification| !notification.read)
            .count()
    }

    pub(crate) fn load(connection: &Connection) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.notifications(&token).await.map_err(problem) },
            Message::Loaded,
        )
    }

    pub(crate) fn arrived(&mut self, notification: Notification) {
        let notifications = self.notifications.get_or_insert_with(Vec::new);
        if !notifications
            .iter()
            .any(|known| known.id == notification.id)
        {
            notifications.insert(0, notification);
        }
    }

    pub(crate) fn update(
        &mut self,
        message: Message,
        connection: &Connection,
    ) -> (Task<Message>, Option<Notification>) {
        match message {
            Message::Toggle => self.open = !self.open,
            Message::Close => self.open = false,
            Message::Loaded(Ok(notifications)) => {
                self.problem = None;
                let arrived: Vec<Notification> = self
                    .notifications
                    .take()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|known| !notifications.iter().any(|loaded| loaded.id == known.id))
                    .collect();
                self.notifications = Some(notifications);
                for notification in arrived.into_iter().rev() {
                    self.arrived(notification);
                }
            }
            Message::Loaded(Err(problem)) | Message::Marked(Err(problem)) => {
                self.problem = Some(problem);
            }
            Message::Copy(words) => return (iced::clipboard::write(words), None),
            Message::Marked(Ok(())) => {}
            Message::Answer(id, given) => return (self.answer(id, given, connection), None),
            Message::Answered(id, given, Ok(())) => {
                self.problem = None;
                self.settle(id, given);
                return (mark(connection, vec![id]), None);
            }
            Message::Answered(_, _, Err(problem)) => {
                // A different administrator can be faster. The list then has that answer.
                self.answering = None;
                self.problem = Some(problem);
                return (Self::load(connection), None);
            }
            Message::Open(id) => {
                let opened = self
                    .notifications
                    .iter_mut()
                    .flatten()
                    .find(|notification| notification.id == id)
                    .map(|notification| {
                        let unread = !notification.read;
                        notification.read = true;
                        (unread, notification.clone())
                    });
                let Some((unread, notification)) = opened else {
                    return (Task::none(), None);
                };
                self.open = false;
                let task = if unread {
                    mark(connection, vec![id])
                } else {
                    Task::none()
                };
                return (task, Some(notification));
            }
            Message::ReadAll => {
                let ids: Vec<Uuid> = self
                    .notifications
                    .iter_mut()
                    .flatten()
                    .filter(|notification| !notification.read)
                    .map(|notification| {
                        notification.read = true;
                        notification.id
                    })
                    .collect();
                if !ids.is_empty() {
                    return (mark(connection, ids), None);
                }
            }
        }
        (Task::none(), None)
    }

    fn answer(
        &mut self,
        id: Uuid,
        given: PermissionAnswer,
        connection: &Connection,
    ) -> Task<Message> {
        let request = self
            .notifications
            .iter()
            .flatten()
            .find(|notification| notification.id == id)
            .and_then(|notification| Some(notification.permission.as_ref()?.request));
        let Some(request) = request.filter(|_| self.answering.is_none()) else {
            return Task::none();
        };
        self.answering = Some(id);
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                api.answer_permission_request(&token, request, given)
                    .await
                    .map_err(problem)
            },
            move |result| Message::Answered(id, given, result),
        )
    }

    fn settle(&mut self, id: Uuid, given: PermissionAnswer) {
        self.answering = None;
        let notice = self
            .notifications
            .iter_mut()
            .flatten()
            .find(|notification| notification.id == id);
        if let Some(notification) = notice {
            notification.read = true;
            if let Some(permission) = &mut notification.permission {
                permission.answer = Some(given);
            }
        }
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let mut actions = Vec::new();
        if self.unread() > 0 {
            actions.push(tool_header::action(
                Icon::CheckCheck,
                localizer.text("inbox-read-all"),
                Message::ReadAll,
                READ_ALL,
            ));
        }
        let header = tool_header::view(
            localizer,
            "inbox",
            localizer.text("inbox-title"),
            actions,
            Message::Close,
        );
        let mut content = column![header].spacing(gap::S);
        if let Some(problem) = &self.problem {
            content = content.push(status(Tone::Danger, problem_text(problem, localizer)));
        }
        let body: Element<'_, Message> = match &self.notifications {
            None if self.problem.is_some() => column![].into(),
            None => skeleton(5)
                .lines(2)
                .mark(Mark::Person)
                .padding([gap::XS, gap::S])
                .gap(gap::XS)
                .view(),
            Some(notifications) if notifications.is_empty() => {
                tool_header::inset(muted(localizer.text("inbox-empty")))
            }
            Some(notifications) => scrollable(
                column(
                    notifications
                        .iter()
                        .map(|notification| self.entry(notification, localizer)),
                )
                .spacing(gap::XS),
            )
            .height(Fill)
            .into(),
        };
        container(column![tool_header::inset(content), body].spacing(gap::S))
            .padding(tool_header::AROUND_LISTS)
            .width(Fill)
            .height(size::PANEL)
            .style(style::panel)
            .into()
    }

    fn entry<'a>(
        &self,
        notification: &'a Notification,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("name", notification.actor_name.clone());
        if let Some(notice) = &notification.permission {
            args.set("permission", notice.permission.as_str());
        }
        let what = localizer.format(kind_text(notification), &args);
        let headline = text(what)
            .size(font_size::SMALL)
            .font(if notification.read {
                font::UI
            } else {
                font::UI_SEMIBOLD
            });
        let mark = (!notification.read).then(|| strip::unread_mark(&notification.id.to_string()));
        let mut short: String = notification.quote.chars().take(QUOTE_CHARACTERS).collect();
        if notification.quote.chars().count() > QUOTE_CHARACTERS {
            short.push('…');
        }
        let mut lines = column![
            row![headline]
                .push(mark)
                .push(space::horizontal())
                .push(
                    text(self.time(notification.created_at, localizer))
                        .size(font_size::CAPTION)
                        .line_height(line_height::CAPTION)
                        .style(style::muted),
                )
                .spacing(gap::S)
                .align_y(Vertical::Center),
            text(match (&notification.chat, &notification.task) {
                _ if notification.proof.is_some() => proof_place(notification, localizer),
                _ if notification.annotation.is_some() => note_place(notification, &short),
                _ if notification.permission.is_some() => permission_place(notification),
                (Some(chat), _) => format!("#{}", chat.channel_name),
                (None, Some(task)) => {
                    format!("{} · #{} {}", task.project_name, task.number, task.title)
                }
                (None, None) => format!("{} · “{short}”", notification.path),
            })
            .size(font_size::SMALL)
            .style(style::muted),
        ]
        .spacing(gap::XXS);
        if !notification.excerpt.is_empty() {
            lines = lines.push(text(notification.excerpt.as_str()).size(font_size::SMALL));
        }
        let person = notification.actor_id.map(|id| id.as_u128());
        let content = row![large_avatar(&notification.actor_name, person), lines].spacing(gap::M);
        let row = button(content)
            .padding([gap::XS, gap::S])
            .width(Fill)
            .style(style::list_item(false))
            .on_press(Message::Open(notification.id));
        let row = right_click::row_menu(row, notification.id, localizer, move |localizer| {
            let words = notification.excerpt.clone();
            vec![
                right_click::open(localizer, Message::Open(notification.id)),
                right_click::copy(localizer, Message::Copy(words))
                    .enabled(!notification.excerpt.is_empty()),
            ]
        });
        match self.answers(notification, localizer) {
            Some(answers) => column![row, answers].into(),
            None => row,
        }
    }

    /// The buttons below a request, or the answer that it has.
    fn answers<'a>(
        &self,
        notification: &Notification,
        localizer: &Localizer,
    ) -> Option<Element<'a, Message>> {
        let notice = notification
            .permission
            .as_ref()
            .filter(|_| notification.kind == NotificationKind::PermissionRequested)?;
        let body: Element<'a, Message> = if let Some(answer) = notice.answer {
            muted(localizer.text(match answer {
                PermissionAnswer::Day => "inbox-answered-day",
                PermissionAnswer::Week => "inbox-answered-week",
                PermissionAnswer::Refused => "inbox-answered-refused",
            }))
        } else {
            let id = notification.id;
            let buttons = [
                ("inbox-allow-day", PermissionAnswer::Day),
                ("inbox-allow-week", PermissionAnswer::Week),
                ("inbox-refuse", PermissionAnswer::Refused),
            ]
            .map(|(label, given)| {
                small_button(localizer.text(label), style::secondary)
                    .on_press_maybe(
                        self.answering
                            .is_none()
                            .then_some(Message::Answer(id, given)),
                    )
                    .into()
            });
            row(buttons).spacing(gap::S).into()
        };
        let in_line_with_the_text = gap::S + size::AVATAR_LARGE + gap::M;
        let around = iced::Padding::from([gap::XXS, gap::S]).left(in_line_with_the_text);
        Some(container(body).padding(around).into())
    }

    fn time(&self, at: jiff::Timestamp, localizer: &Localizer) -> String {
        dates::day_and_time(localizer, at, jiff::Timestamp::now(), &self.zone)
    }
}

fn proof_place(notification: &Notification, localizer: &Localizer) -> String {
    notification
        .proof
        .as_ref()
        .map_or_else(String::new, |proof| {
            let mut args = FluentArgs::new();
            args.set("project", proof.project_name.clone());
            args.set("proof", proof.title.clone());
            args.set("page", proof.page);
            localizer.format("inbox-proof-place", &args)
        })
}

fn permission_place(notification: &Notification) -> String {
    notification
        .permission
        .as_ref()
        .map_or_else(String::new, |notice| notice.project_name.clone())
}

fn note_place(notification: &Notification, quote: &str) -> String {
    notification
        .annotation
        .as_ref()
        .map_or_else(String::new, |note| format!("{} · “{quote}”", note.title))
}

fn kind_text(notification: &Notification) -> &'static str {
    let task = notification.task.is_some();
    match notification.kind {
        NotificationKind::Replied if notification.proof.is_some() => "inbox-proof-commented",
        NotificationKind::Replied if notification.annotation.is_some() => "inbox-note-replied",
        NotificationKind::Mentioned if notification.annotation.is_some() => "inbox-note-mentioned",
        NotificationKind::Mentioned if task => "inbox-task-mentioned",
        NotificationKind::Replied if task => "inbox-task-commented",
        NotificationKind::Assigned => "inbox-assigned",
        NotificationKind::Mentioned => "inbox-mentioned",
        NotificationKind::Replied if notification.chat.is_some() => "inbox-chat-replied",
        NotificationKind::Replied => "inbox-replied",
        NotificationKind::ChatMentioned => "inbox-chat-mentioned",
        NotificationKind::TaskAssigned => "inbox-task-assigned",
        NotificationKind::PermissionRequested => "inbox-permission-requested",
        NotificationKind::PermissionAnswered => {
            match notification
                .permission
                .as_ref()
                .and_then(|notice| notice.answer)
            {
                Some(PermissionAnswer::Day) => "inbox-permission-day",
                Some(PermissionAnswer::Week) => "inbox-permission-week",
                Some(PermissionAnswer::Refused) | None => "inbox-permission-refused",
            }
        }
    }
}

fn muted<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

fn mark(connection: &Connection, ids: Vec<Uuid>) -> Task<Message> {
    let Connection { api, token, .. } = connection.clone();
    Task::perform(
        async move { api.read_notifications(&token, &ids).await.map_err(problem) },
        Message::Marked,
    )
}

#[cfg(test)]
mod tests {
    use iced_test::{selector, simulator};
    use presswork_api::{Permission, PermissionNotice};
    use presswork_client::Api;

    use super::*;
    use crate::testing::from_menu;

    const MAIN: Uuid = Uuid::from_u128(3);
    const NOTES: Uuid = Uuid::from_u128(4);

    fn connection() -> Connection {
        Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn notification(id: u128, kind: NotificationKind, excerpt: &str) -> Notification {
        Notification {
            id: Uuid::from_u128(id),
            kind,
            ticket_id: Uuid::from_u128(8),
            document_id: MAIN,
            project_id: NOTES,
            path: "chapters/one.typ".to_owned(),
            quote: "fourtwelve".to_owned(),
            actor_id: None,
            actor_name: "Bob".to_owned(),
            excerpt: excerpt.to_owned(),
            created_at: "2026-11-29T09:30:00Z".parse().unwrap(),
            read: false,
            chat: None,
            task: None,
            proof: None,
            annotation: None,
            permission: None,
        }
    }

    fn loaded() -> InboxPanel {
        let mut panel = InboxPanel::new(TimeZone::UTC);
        let _ = panel.update(
            Message::Loaded(Ok(vec![
                notification(2, NotificationKind::Mentioned, "@Ann which number?"),
                notification(1, NotificationKind::Assigned, ""),
            ])),
            &connection(),
        );
        panel
    }

    fn shows(panel: &InboxPanel, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(panel.view(&localizer)).find(words).is_ok()
    }

    fn clicks(panel: &InboxPanel, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn asks_for_the_price(answer: Option<PermissionAnswer>) -> InboxPanel {
        let mut panel = InboxPanel::new(TimeZone::UTC);
        panel.arrived(Notification {
            permission: Some(PermissionNotice {
                organization: Uuid::from_u128(1),
                project_name: "Field Notes".to_owned(),
                request: Uuid::from_u128(70),
                permission: Permission::SeePrice,
                answer,
            }),
            ..notification(3, NotificationKind::PermissionRequested, "For the offer")
        });
        panel
    }

    #[test]
    fn an_administrator_answers_a_request_in_the_inbox() {
        let mut panel = asks_for_the_price(None);

        assert!(shows(&panel, "Bob wants to see the price of one copy"));
        assert!(shows(&panel, "Field Notes"));
        assert!(shows(&panel, "For the offer"));
        let sent = clicks(&panel, "Allow for a week");
        let id = Uuid::from_u128(3);
        assert!(matches!(
            sent[..],
            [Message::Answer(notice, PermissionAnswer::Week)] if notice == id
        ));
        let (first, _) = panel.update(sent[0].clone(), &connection());
        assert_eq!(first.units(), 1);
        let (second, _) = panel.update(sent[0].clone(), &connection());
        assert_eq!(second.units(), 0);

        let done = Message::Answered(id, PermissionAnswer::Week, Ok(()));
        let _ = panel.update(done, &connection());

        assert!(shows(&panel, "Allowed for a week."));
        assert!(!shows(&panel, "Allow for a week"));
        assert_eq!(panel.unread(), 0);
    }

    #[test]
    fn a_request_with_an_answer_of_a_different_administrator_has_no_buttons() {
        let panel = asks_for_the_price(Some(PermissionAnswer::Refused));

        assert!(!shows(&panel, "Refuse"));
    }

    #[test]
    fn a_failed_answer_shows_the_problem_and_keeps_the_buttons() {
        let mut panel = asks_for_the_price(None);
        let failed = Err(Problem::Refused("An administrator answered.".to_owned()));

        let (load, _) = panel.update(
            Message::Answered(Uuid::from_u128(3), PermissionAnswer::Day, failed),
            &connection(),
        );

        assert_eq!(load.units(), 1);
        assert!(shows(&panel, "An administrator answered."));
        assert!(shows(&panel, "Allow for a day"));
    }

    #[test]
    fn an_answer_shows_how_long_the_permission_is() {
        let with = |answer| {
            let mut panel = asks_for_the_price(Some(answer));
            for notification in panel.notifications.iter_mut().flatten() {
                notification.kind = NotificationKind::PermissionAnswered;
            }
            panel
        };

        assert!(shows(
            &with(PermissionAnswer::Day),
            "Bob lets you see the price of one copy for a day"
        ));
        assert!(shows(
            &with(PermissionAnswer::Refused),
            "Bob does not let you see the price of one copy"
        ));
    }

    fn shows_read_all(panel: &InboxPanel) -> bool {
        let localizer = Localizer::english();
        simulator(panel.view(&localizer))
            .find(selector::id(READ_ALL))
            .is_ok()
    }

    fn clicks_button(panel: &InboxPanel, id: String) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer));
        ui.click(selector::id(id)).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_panel_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_inbox_shows_who_did_what_where_and_when() {
        let panel = loaded();
        let sent = "2026-11-29T09:30:00Z".parse().unwrap();
        let sent = panel.time(sent, &Localizer::english());

        for words in [
            "Bob wrote your name in a ticket",
            "Bob gave a ticket to you",
            "chapters/one.typ · “fourtwelve”",
            "@Ann which number?",
            &sent,
        ] {
            assert!(shows(&panel, words), "{words} is not in the inbox");
        }
        assert!(shows_read_all(&panel));
        assert_eq!(panel.unread(), 2);
    }

    #[test]
    fn a_notification_starts_below_the_title() {
        let panel = loaded();
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer));

        let [title, mark] = ["Inbox", "B"].map(|words| ui.find(words).unwrap().bounds());

        let circle = mark.center_x() - size::AVATAR_LARGE / 2.0;
        assert!((circle - title.x).abs() < 1.0, "{title:?} {mark:?}");
    }

    #[test]
    fn a_chat_mention_shows_its_channel() {
        let mut panel = InboxPanel::new(TimeZone::UTC);
        let mention = Notification {
            path: String::new(),
            quote: String::new(),
            chat: Some(presswork_api::ChatNotice {
                organization: Uuid::from_u128(1),
                channel: Uuid::from_u128(5),
                channel_name: "proofs".to_owned(),
                message: Uuid::from_u128(6),
                thread: None,
            }),
            ..notification(
                9,
                NotificationKind::ChatMentioned,
                "@Ann the proofs are here.",
            )
        };
        let reply = Notification {
            chat: mention.chat.clone(),
            ..notification(10, NotificationKind::Replied, "The cream one.")
        };

        let _ = panel.update(Message::Loaded(Ok(vec![mention, reply])), &connection());

        for words in [
            "Bob wrote your name in the chat",
            "#proofs",
            "@Ann the proofs are here.",
            "Bob answered in a thread of the chat",
        ] {
            assert!(shows(&panel, words), "{words} is not in the inbox");
        }
    }

    #[test]
    fn a_task_shows_its_project_number_and_title_and_the_comment() {
        let mut panel = InboxPanel::new(TimeZone::UTC);
        let on_task = |id: u128, kind: NotificationKind, excerpt: &str| Notification {
            path: String::new(),
            quote: String::new(),
            task: Some(presswork_api::TaskNotice {
                organization: Uuid::from_u128(1),
                project_name: "Field Notes".to_owned(),
                task: Uuid::from_u128(5),
                number: 12,
                title: "Proof the cover".to_owned(),
            }),
            ..notification(id, kind, excerpt)
        };
        let told = vec![
            on_task(9, NotificationKind::TaskAssigned, ""),
            on_task(10, NotificationKind::Mentioned, "@Ann which width?"),
            on_task(11, NotificationKind::Replied, "Nine."),
        ];

        let _ = panel.update(Message::Loaded(Ok(told)), &connection());

        for words in [
            "Bob gave a task to you",
            "Bob wrote your name in a task",
            "@Ann which width?",
            "Bob wrote a comment on a task",
            "Nine.",
        ] {
            assert!(shows(&panel, words), "{words} is not in the inbox");
        }
        assert!(shows(&panel, "Field Notes · #12 Proof the cover"));
    }

    #[test]
    fn a_comment_on_a_proof_shows_the_reader_and_the_page() {
        let mut panel = InboxPanel::new(TimeZone::UTC);
        let told = Notification {
            proof: Some(presswork_api::ProofNotice {
                project_name: "Field Notes".to_owned(),
                proof: Uuid::from_u128(5),
                title: "First proof".to_owned(),
                page: 3,
            }),
            ..notification(9, NotificationKind::Replied, "A wide space.")
        };

        let _ = panel.update(Message::Loaded(Ok(vec![told])), &connection());

        assert!(shows(&panel, "Bob wrote a comment on a proof"));
        assert!(shows(&panel, "Field Notes · First proof, page 3"));
        assert!(shows(&panel, "A wide space."));
    }

    #[test]
    fn an_empty_inbox_says_so_and_a_new_inbox_waits() {
        let mut panel = InboxPanel::new(TimeZone::UTC);
        assert!(crate::testing::waits(panel.view(&Localizer::english())));

        let _ = panel.update(Message::Loaded(Ok(Vec::new())), &connection());

        assert!(shows(&panel, "You have no notifications."));
        assert!(!shows_read_all(&panel));
    }

    #[test]
    fn only_an_unread_notification_has_a_mark() {
        let mut panel = loaded();
        let has_mark = |panel: &InboxPanel, id: u128| {
            let localizer = Localizer::english();
            simulator(panel.view(&localizer))
                .find(selector::id(strip::mark_id(
                    &Uuid::from_u128(id).to_string(),
                )))
                .is_ok()
        };

        let _ = panel.update(Message::Open(Uuid::from_u128(2)), &connection());

        assert!(!has_mark(&panel, 2));
        assert!(has_mark(&panel, 1));
    }

    #[test]
    fn opening_a_notification_marks_it_read_and_gives_it_to_the_app() {
        let mut panel = loaded();
        let _ = panel.update(Message::Toggle, &connection());
        assert!(matches!(
            clicks(&panel, "@Ann which number?").as_slice(),
            [Message::Open(id)] if *id == Uuid::from_u128(2)
        ));

        let (_, opened) = panel.update(Message::Open(Uuid::from_u128(2)), &connection());

        assert_eq!(opened.map(|found| found.document_id), Some(MAIN));
        assert_eq!(panel.unread(), 1);
        assert!(!panel.is_open());
        let (_, missing) = panel.update(Message::Open(Uuid::from_u128(99)), &connection());
        assert_eq!(missing, None);
    }

    #[test]
    fn mark_all_as_read_clears_the_count() {
        let mut panel = loaded();
        assert!(matches!(
            clicks_button(&panel, READ_ALL.to_owned()).as_slice(),
            [Message::ReadAll]
        ));

        let _ = panel.update(Message::ReadAll, &connection());

        assert_eq!(panel.unread(), 0);
        assert!(!shows_read_all(&panel));
    }

    #[test]
    fn the_hide_button_closes_the_panel() {
        let panel = loaded();

        assert!(matches!(
            clicks_button(&panel, tool_header::hide_id("inbox")).as_slice(),
            [Message::Close]
        ));
    }

    #[test]
    fn a_live_notification_comes_first_one_time_and_stays_after_a_load() {
        let mut panel = InboxPanel::new(TimeZone::UTC);
        let late = notification(3, NotificationKind::Replied, "Twelve.");

        panel.arrived(late.clone());
        panel.arrived(late.clone());
        let _ = panel.update(
            Message::Loaded(Ok(vec![notification(1, NotificationKind::Assigned, "")])),
            &connection(),
        );

        let ids: Vec<u128> = panel
            .notifications
            .iter()
            .flatten()
            .map(|found| found.id.as_u128())
            .collect();
        assert_eq!(ids, [3, 1]);
        assert!(shows(&panel, "Bob wrote a reply"));
    }

    #[test]
    fn the_panel_counts_the_unread_notifications() {
        assert_eq!(loaded().unread(), 2);
        assert_eq!(InboxPanel::new(TimeZone::UTC).unread(), 0);
    }

    #[test]
    fn a_failed_load_shows_the_problem() {
        let mut panel = InboxPanel::new(TimeZone::UTC);

        let _ = panel.update(
            Message::Loaded(Err(Problem::Refused(
                "Sign in to use this function.".to_owned(),
            ))),
            &connection(),
        );

        assert!(shows(&panel, "Sign in to use this function."));
    }

    #[test]
    fn the_menu_of_a_notification_opens_it_and_copies_the_words() {
        let panel = loaded();
        let localizer = Localizer::english();
        let chosen = |command| {
            let ui = simulator(panel.view(&localizer));
            from_menu(ui, "@Ann which number?", command)
        };

        assert!(matches!(chosen("Open")[..], [Message::Open(id)] if id == Uuid::from_u128(2)));
        assert!(matches!(
            &chosen("Copy the text")[..],
            [Message::Copy(words)] if words == "@Ann which number?"
        ));
    }
}
