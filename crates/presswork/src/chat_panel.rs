use iced::alignment::Vertical;
use iced::widget::scrollable::Direction;
use iced::widget::{button, column, container, row, space, tooltip};
use iced::{Element, Fill};
use jiff::tz::TimeZone;
use presswork_api::MAX_CHAT_CHARACTERS;
use presswork_api::live::{ChatFile, ChatMessage};
use presswork_i18n::{dates, numbers};
use presswork_ui::control::WithKeys as _;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::message_field::message_field;
use presswork_ui::style::Tone;
use presswork_ui::widget::{self, checkbox, dialog_button, scrollable, scrollbar, small_button};
use presswork_ui::widget::{pick_list, text, text_input};
use presswork_ui::{font, font_size, line_height, size, space as gap, style};
use uuid::Uuid;

use crate::author::byline;
use crate::i18n::{FluentArgs, Localizer};
use crate::linked_text::{TextLink, linked_text};
use crate::live_session::Chat;
use crate::mentions::{self, Names};
use crate::offline_queue::Unsent;
use crate::page_titles::PageTitles;
use crate::server_dialog::Problem;
use crate::{chrome, right_click, tool_header};

const CHANNELS_WIDTH: f32 = 200.0;
/// The scroll bar of the channels is in the margin, so their width stays the same.
const SCROLL_ROOM: f32 = size::SCROLLBAR + 2.0 * gap::XXS;
const BACK: &str = "chat-thread-back-button";
const ADD_CHANNEL: &str = "chat-add-channel-button";
const ATTACH: &str = "chat-attach-button";
pub(crate) const CHANNEL_INPUT: &str = "chat-channel-name";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 26] = [
    "chat-make-channel",
    "chat-cancel",
    "chat-attach",
    "chat-save-file",
    "chat-leave",
    "chat-remove-member",
    "chat-private",
    "chat-members",
    "chat-add-member",
    "chat-title-direct",
    "chat-channels",
    "chat-direct",
    "chat-message-person",
    "chat-toggle",
    "chat-title",
    "chat-empty",
    "chat-placeholder",
    "chat-send",
    "chat-too-long",
    "chat-new-channel",
    "chat-add-channel",
    "chat-reply",
    "chat-replies",
    "chat-thread-title",
    "chat-thread-back",
    "chat-thread-placeholder",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Toggle,
    Close,
    Draft(String),
    /// A number from the list above the field.
    Mention(String),
    /// Enter in the field completes a page, or it sends the message.
    Enter,
    Send,
    Select(Uuid),
    ChannelDraft(String),
    /// Opens or closes the form for a new channel.
    NewChannel,
    AddChannel,
    Private(bool),
    AddMember(Person),
    RemoveMember(Person),
    Leave(Uuid),
    Direct(Person),
    Thread(Uuid),
    CloseThread,
    Attach,
    SaveFile(ChatFile),
    Copy(String),
    Link(TextLink),
    Sent(Result<(), Problem>),
    Queued(Unsent),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Person {
    pub(crate) id: Uuid,
    pub(crate) name: String,
}

impl std::fmt::Display for Person {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    Send(String),
    Select(Uuid),
    Create { name: String, private: bool },
    AddMember(Uuid),
    RemoveMember(Uuid),
    Direct(Uuid),
    Thread(Uuid),
    CloseThread,
    Attach,
    SaveFile(ChatFile),
    Link(TextLink),
}

#[derive(Debug, Default)]
pub(crate) struct ChatPanel {
    open: bool,
    draft: String,
    /// The text that has no answer from the server yet. It stays in the field until then.
    sending: Option<String>,
    refused: Option<String>,
    /// A problem with the channels or with the persons in one.
    problem: Option<String>,
    /// The form for a new channel, if it is open.
    new_channel: Option<NewChannel>,
    people: Vec<Person>,
    /// The pages of the wiki.
    pages: PageTitles,
}

#[derive(Debug, Default)]
struct NewChannel {
    name: String,
    private: bool,
    problem: Option<String>,
}

impl NewChannel {
    fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let ready = !self.name.trim().is_empty();
        let form = column![
            text_input(&localizer.text("chat-new-channel"), &self.name)
                .id(CHANNEL_INPUT)
                .on_input(Message::ChannelDraft)
                .on_submit(Message::AddChannel)
                .size(font_size::SMALL)
                .padding([gap::XS, gap::S])
                .style(style::field),
            checkbox(self.private)
                .label(localizer.text("chat-private"))
                .text_size(font_size::SMALL)
                .on_toggle(Message::Private),
        ]
        .push(self.problem.as_deref().map(widget::problem))
        .push(
            row![
                small_button(localizer.text("chat-make-channel"), style::primary)
                    .on_press_maybe(ready.then_some(Message::AddChannel)),
                small_button(localizer.text("chat-cancel"), style::ghost)
                    .on_press(Message::NewChannel),
            ]
            .spacing(gap::XS),
        )
        .spacing(gap::S);
        container(form)
            .padding(gap::S)
            .width(Fill)
            .style(style::card)
            .into()
    }
}

impl ChatPanel {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    pub(crate) fn sending(&mut self, text: String) {
        self.sending = Some(text);
        self.refused = None;
    }

    pub(crate) fn sent(&mut self) {
        if let Some(text) = self.sending.take()
            && let Some(rest) = self.draft.trim_start().strip_prefix(&text)
        {
            self.draft = rest.trim_start().to_owned();
        }
    }

    pub(crate) fn refused(&mut self, problem: String) {
        self.sending = None;
        self.refused = Some(problem);
    }

    fn send(&self) -> Option<Action> {
        self.is_ready()
            .then(|| Action::Send(self.draft.trim().to_owned()))
    }

    pub(crate) fn set_pages(&mut self, pages: PageTitles) {
        self.pages = pages;
    }

    /// The number of characters that a message has too many.
    fn excess(&self) -> usize {
        let length = self.draft.trim().chars().count();
        length.saturating_sub(MAX_CHAT_CHARACTERS)
    }

    fn is_ready(&self) -> bool {
        !self.draft.trim().is_empty() && self.excess() == 0 && self.sending.is_none()
    }

    pub(crate) fn channel_made(&mut self) {
        self.new_channel = None;
    }

    pub(crate) fn set_people(&mut self, people: Vec<Person>) {
        self.people = people;
    }

    pub(crate) fn set_problem(&mut self, problem: String) {
        self.problem = Some(problem);
    }

    /// The server did not make the channel. An open form stays open with the reason.
    pub(crate) fn channel_refused(&mut self, problem: String) {
        match &mut self.new_channel {
            Some(new) => new.problem = Some(problem),
            None => self.problem = Some(problem),
        }
    }

    /// The name field gets the focus when the form opens.
    pub(crate) fn asks_for_a_name(&self) -> bool {
        self.new_channel.is_some()
    }

    pub(crate) fn update(&mut self, message: Message) -> Option<Action> {
        if matches!(
            message,
            Message::Select(_)
                | Message::AddMember(_)
                | Message::RemoveMember(_)
                | Message::Leave(_)
                | Message::Direct(_)
                | Message::Toggle
        ) {
            self.problem = None;
        }
        match message {
            Message::Toggle => self.open = !self.open,
            Message::Close => self.open = false,
            Message::Draft(draft) => {
                self.draft = draft;
                self.refused = None;
            }
            Message::Mention(words) => mentions::complete(&mut self.draft, &words),
            Message::Enter => {
                let names = Names {
                    members: &[],
                    pages: &self.pages,
                };
                if !mentions::complete_first(&mut self.draft, names) {
                    return self.send();
                }
            }
            Message::Send => return self.send(),
            Message::Sent(_) | Message::Queued(_) | Message::Copy(_) => {}
            Message::Select(channel) => return Some(Action::Select(channel)),
            Message::NewChannel => {
                self.new_channel = match self.new_channel {
                    Some(_) => None,
                    None => Some(NewChannel::default()),
                };
            }
            Message::ChannelDraft(draft) => {
                if let Some(new) = &mut self.new_channel {
                    new.name = draft;
                    new.problem = None;
                }
            }
            Message::AddChannel => {
                let new = self.new_channel.as_ref()?;
                let name = new.name.trim();
                return (!name.is_empty()).then(|| Action::Create {
                    name: name.to_owned(),
                    private: new.private,
                });
            }
            Message::Private(private) => {
                if let Some(new) = &mut self.new_channel {
                    new.private = private;
                }
            }
            Message::AddMember(person) => return Some(Action::AddMember(person.id)),
            Message::RemoveMember(person) => return Some(Action::RemoveMember(person.id)),
            Message::Leave(me) => return Some(Action::RemoveMember(me)),
            Message::Direct(person) => return Some(Action::Direct(person.id)),
            Message::Thread(message) => return Some(Action::Thread(message)),
            Message::CloseThread => return Some(Action::CloseThread),
            Message::Attach => return Some(Action::Attach),
            Message::SaveFile(file) => return Some(Action::SaveFile(file)),
            Message::Link(link) => return Some(Action::Link(link)),
        }
        None
    }

    pub(crate) fn view<'a>(
        &'a self,
        chat: &'a Chat,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let thread = chat.thread();
        let header = heading(chat, localizer);
        let entries: Vec<Element<'a, Message>> = match thread {
            Some((parent, replies)) => std::iter::once(parent)
                .chain(replies)
                .map(|message| entry(message, &self.pages, localizer, false))
                .collect(),
            None => chat
                .messages()
                .iter()
                .map(|message| entry(message, &self.pages, localizer, true))
                .collect(),
        };
        let list: Element<'a, Message> = if entries.is_empty() {
            container(text(localizer.text("chat-empty")).style(style::muted))
                .center(Fill)
                .into()
        } else {
            scrollable(column(entries).spacing(gap::S).padding([0.0, gap::S]))
                .anchor_bottom()
                .height(Fill)
                .into()
        };
        let placeholder = if thread.is_some() {
            "chat-thread-placeholder"
        } else {
            "chat-placeholder"
        };
        let attach = button(icon(Icon::Paperclip).size(size::ICON))
            .padding(gap::XS + gap::XXS + 1.0)
            .style(style::ghost)
            .on_press(Message::Attach);
        let attach = chrome::tip(
            attach,
            localizer.text("chat-attach"),
            tooltip::Position::Top,
        );
        let input = row![
            container(attach).id(ATTACH),
            message_field(localizer.text(placeholder), &self.draft, Message::Draft)
                .large()
                .on_send(Message::Enter),
            dialog_button(localizer.text("chat-send"), style::primary)
                .on_press_maybe(self.is_ready().then_some(Message::Send))
                .with_keys(),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Bottom);
        let names = Names {
            members: &[],
            pages: &self.pages,
        };
        let mut conversation = column![].spacing(gap::S).width(Fill);
        if let Some(members) = self.members(chat, localizer) {
            conversation = conversation.push(members);
        }
        let conversation = conversation
            .push(list)
            .push(self.why_not_sent(localizer))
            .push(mentions::list(&self.draft, names, Message::Mention))
            .push(input);
        container(
            column![
                header,
                row![self.channels(chat, localizer), conversation]
                    .spacing(gap::L - SCROLL_ROOM)
                    .height(Fill)
            ]
            .spacing(gap::S),
        )
        .padding([gap::S, gap::M])
        .width(Fill)
        .height(size::PANEL)
        .style(style::panel)
        .into()
    }

    fn members<'a>(&self, chat: &Chat, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let channel = shown(chat).filter(|channel| channel.private && chat.thread().is_none())?;
        let names: Vec<&str> = channel
            .members
            .iter()
            .map(|member| member.name.as_str())
            .collect();
        let mut args = FluentArgs::new();
        args.set("names", names.join(", "));
        Some(
            row![
                icon(Icon::LockKeyhole).size(size::ICON_SMALL),
                text(localizer.format("chat-members", &args))
                    .size(font_size::SMALL)
                    .style(style::muted),
                space::horizontal(),
                self.member_controls(chat, channel, localizer),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center)
            .into(),
        )
    }

    fn member_controls<'a>(
        &self,
        chat: &Chat,
        channel: &presswork_api::Channel,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut controls = row![].spacing(gap::S).align_y(Vertical::Center);
        let others: Vec<Person> = self
            .people
            .iter()
            .filter(|person| !channel.members.iter().any(|member| member.id == person.id))
            .cloned()
            .collect();
        if !others.is_empty() {
            controls = controls.push(person_choice(
                others,
                localizer.text("chat-add-member"),
                Message::AddMember,
            ));
        }
        let removable: Vec<Person> = channel
            .members
            .iter()
            .filter(|member| Some(member.id) != chat.me())
            .map(|member| Person {
                id: member.id,
                name: member.name.clone(),
            })
            .collect();
        if !removable.is_empty() {
            controls = controls.push(person_choice(
                removable,
                localizer.text("chat-remove-member"),
                Message::RemoveMember,
            ));
        }
        if let Some(me) = chat.me() {
            controls = controls.push(
                small_button(localizer.text("chat-leave"), style::secondary)
                    .on_press(Message::Leave(me)),
            );
        }
        controls.into()
    }

    fn channels<'a>(&'a self, chat: &'a Chat, localizer: &Localizer) -> Element<'a, Message> {
        let mut list = column![].spacing(gap::XXS);
        for (direct, title) in [(false, "chat-channels"), (true, "chat-direct")] {
            let shown: Vec<_> = chat
                .channels()
                .iter()
                .filter(|channel| channel.direct == direct)
                .collect();
            if shown.is_empty() && !direct {
                continue;
            }
            let title = text(localizer.text(title))
                .size(font_size::CAPTION)
                .line_height(line_height::CAPTION)
                .font(font::UI_SEMIBOLD)
                .style(style::muted);
            let add = (!direct).then(|| {
                tool_header::action(
                    Icon::Plus,
                    localizer.text("chat-add-channel"),
                    Message::NewChannel,
                    ADD_CHANNEL,
                )
            });
            if direct && !chat.channels().is_empty() {
                list = list.push(space().height(gap::S));
            }
            list = list.push(
                row![container(title).width(Fill)]
                    .push(add)
                    .align_y(Vertical::Center),
            );
            for channel in shown {
                list = list.push(channel_line(chat, channel));
            }
            if !direct {
                list = list.push(self.new_channel.as_ref().map(|new| new.view(localizer)));
            }
        }
        if !self.people.is_empty() {
            list = list.push(
                pick_list(self.people.as_slice(), None::<Person>, Message::Direct)
                    .placeholder(localizer.text("chat-message-person"))
                    .text_size(font_size::SMALL)
                    .padding([gap::XXS, gap::S])
                    .width(Fill)
                    .style(style::choice)
                    .menu_style(style::choices)
                    .with_keys(),
            );
        }
        let list = scrollable(container(list).width(CHANNELS_WIDTH))
            .direction(Direction::Vertical(scrollbar()))
            .height(Fill);
        column![list]
            .push(self.problem.as_deref().map(widget::problem))
            .spacing(gap::S)
            .width(CHANNELS_WIDTH + SCROLL_ROOM)
            .into()
    }

    fn why_not_sent<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let excess = self.excess();
        let reason = if excess > 0 {
            let mut args = FluentArgs::new();
            args.set("count", excess);
            localizer.format("chat-too-long", &args)
        } else {
            self.refused.clone()?
        };
        Some(
            text(reason)
                .size(font_size::SMALL)
                .style(style::tone(Tone::Danger))
                .into(),
        )
    }
}

fn shown(chat: &Chat) -> Option<&presswork_api::Channel> {
    chat.channels()
        .iter()
        .find(|channel| Some(channel.id) == chat.selected())
}

fn heading<'a>(chat: &Chat, localizer: &Localizer) -> Element<'a, Message> {
    let shown = shown(chat);
    let thread = chat.thread().is_some();
    let title = if thread {
        "chat-thread-title"
    } else if shown.is_some_and(|channel| channel.direct) {
        "chat-title-direct"
    } else {
        "chat-title"
    };
    let mut args = FluentArgs::new();
    args.set("organization", chat.name().to_owned());
    args.set(
        "channel",
        shown
            .map_or("general", |channel| channel.name.as_str())
            .to_owned(),
    );
    let mut actions = Vec::new();
    if thread {
        actions.push(tool_header::action(
            Icon::ArrowLeft,
            localizer.text("chat-thread-back"),
            Message::CloseThread,
            BACK,
        ));
    }
    tool_header::view(
        localizer,
        "chat",
        localizer.format(title, &args),
        actions,
        Message::Close,
    )
}

fn person_choice<'a>(
    people: Vec<Person>,
    placeholder: String,
    on_select: fn(Person) -> Message,
) -> Element<'a, Message> {
    pick_list(people, None::<Person>, on_select)
        .placeholder(placeholder)
        .text_size(font_size::SMALL)
        .padding([gap::XXS, gap::S])
        .style(style::choice)
        .menu_style(style::choices)
        .with_keys()
}

fn channel_line<'a>(chat: &Chat, channel: &'a presswork_api::Channel) -> Element<'a, Message> {
    let unread = chat.unread(channel.id);
    let selected = chat.selected() == Some(channel.id);
    let label = if channel.direct {
        channel.name.clone()
    } else {
        format!("# {}", channel.name)
    };
    let mut line = row![].spacing(gap::XS).align_y(Vertical::Center);
    if channel.private {
        line = line.push(icon(Icon::LockKeyhole).size(size::ICON_SMALL));
    }
    line = line.push(text(label).size(font_size::SMALL));
    if unread > 0 {
        line = line.push(space::horizontal()).push(
            text(unread.to_string())
                .size(font_size::CAPTION)
                .line_height(line_height::CAPTION)
                .font(font::UI_SEMIBOLD)
                .style(style::tone(Tone::Accent)),
        );
    }
    button(line)
        .padding([gap::XXS, gap::S])
        .width(Fill)
        .style(style::list_item(selected))
        .on_press(Message::Select(channel.id))
        .into()
}

pub(crate) fn media_type(name: &str) -> &'static str {
    let extension = name
        .rsplit_once('.')
        .map_or_default(|(_, extension)| extension.to_ascii_lowercase());
    match extension.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" | "typ" | "bib" | "yml" | "yaml" | "toml" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "zip" => "application/zip",
        "epub" => "application/epub+zip",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        _ => "application/octet-stream",
    }
}

fn file_line<'a>(file: &'a ChatFile, localizer: &Localizer) -> Element<'a, Message> {
    row![
        icon(Icon::File).size(size::ICON_SMALL),
        text(format!(
            "{} · {}",
            file.name,
            numbers::size(localizer, file.size)
        )),
        small_button(localizer.text("chat-save-file"), style::secondary)
            .on_press(Message::SaveFile(file.clone())),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
    .into()
}

fn sent_text(
    localizer: &Localizer,
    sent: jiff::Timestamp,
    now: jiff::Timestamp,
    zone: &TimeZone,
) -> String {
    let day = |time: jiff::Timestamp| time.to_zoned_datetime(zone.clone()).date();
    if day(sent) == day(now) {
        dates::time(localizer, sent, zone)
    } else {
        dates::day_and_time(localizer, sent, now, zone)
    }
}

fn entry<'a>(
    message: &'a ChatMessage,
    pages: &PageTitles,
    localizer: &Localizer,
    replies: bool,
) -> Element<'a, Message> {
    let time = sent_text(
        localizer,
        message.sent_at,
        jiff::Timestamp::now(),
        &TimeZone::system(),
    );
    let mut lines = column![
        byline(Some(message.author), &message.author_name, time),
        match &message.file {
            Some(file) => file_line(file, localizer),
            None => linked_text(&message.text, font_size::BODY, pages, Message::Link),
        },
    ]
    .spacing(gap::XXS);
    if replies {
        let label = if message.replies == 0 {
            localizer.text("chat-reply")
        } else {
            let mut args = FluentArgs::new();
            args.set("count", message.replies);
            localizer.format("chat-replies", &args)
        };
        lines = lines.push(
            button(
                text(label)
                    .size(font_size::CAPTION)
                    .line_height(line_height::CAPTION)
                    .style(style::tone(Tone::Accent)),
            )
            .padding(0)
            .style(style::ghost)
            .on_press(Message::Thread(message.id)),
        );
    }
    right_click::row_menu(lines.width(Fill), message.id, localizer, move |localizer| {
        let reply = replies.then(|| {
            let open = Message::Thread(message.id);
            right_click::entry(localizer, Icon::Reply, "chat-reply", open)
        });
        let save = message.file.clone().map(|file| {
            let save = Message::SaveFile(file);
            right_click::entry(localizer, Icon::Download, "chat-save-file", save)
        });
        let copy = message
            .file
            .is_none()
            .then(|| right_click::copy(localizer, Message::Copy(message.text.clone())));
        reply.into_iter().chain(save).chain(copy).collect()
    })
}

#[cfg(test)]
mod tests {
    use iced_test::{selector::id, simulator};

    use super::*;
    use crate::i18n::Localizer;
    use crate::page_titles::titles;
    use crate::testing::from_menu;

    #[test]
    fn each_text_of_the_panel_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    fn proofs() -> ChatFile {
        ChatFile {
            id: Uuid::from_u128(60),
            name: "proofs.pdf".to_owned(),
            media_type: "application/pdf".to_owned(),
            size: 12_470,
        }
    }

    #[test]
    fn attach_and_save_go_to_the_app() {
        let mut panel = ChatPanel::default();

        assert_eq!(panel.update(Message::Attach), Some(Action::Attach));
        assert_eq!(
            panel.update(Message::SaveFile(proofs())),
            Some(Action::SaveFile(proofs()))
        );
    }

    fn message(text: &str) -> ChatMessage {
        ChatMessage {
            id: Uuid::from_u128(9),
            organization: Uuid::from_u128(1),
            author: Uuid::from_u128(2),
            author_name: "Bob".to_owned(),
            text: text.to_owned(),
            sent_at: jiff::Timestamp::UNIX_EPOCH,
            channel: Uuid::from_u128(4),
            reply_to: None,
            replies: 0,
            file: None,
        }
    }

    #[test]
    fn a_file_message_shows_the_name_the_size_and_save() {
        let localizer = Localizer::english();
        let message = ChatMessage {
            file: Some(proofs()),
            ..message("proofs.pdf")
        };

        let mut ui = simulator(entry(&message, &PageTitles::default(), &localizer, true));

        assert!(ui.find("proofs.pdf · 12 KB").is_ok());
        ui.click("Save…").unwrap();
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::SaveFile(file)] if *file == proofs()
        ));
    }

    #[test]
    fn a_message_from_another_day_shows_its_date() {
        let now: jiff::Timestamp = "2026-12-21T10:00:00Z".parse().unwrap();
        let shown = |sent: &str| {
            sent_text(
                &Localizer::english(),
                sent.parse().unwrap(),
                now,
                &TimeZone::UTC,
            )
        };

        assert_eq!(shown("2026-12-21T09:33:00Z"), "9:33\u{a0}AM");
        assert_eq!(shown("2026-12-20T09:33:00Z"), "December 20, 9:33\u{a0}AM");
        assert_eq!(
            shown("2025-12-21T09:33:00Z"),
            "December 21, 2025, 9:33\u{a0}AM"
        );
    }

    #[test]
    fn the_media_type_comes_from_the_extension() {
        assert_eq!(media_type("Proofs.PDF"), "application/pdf");
        assert_eq!(media_type("cover.jpeg"), "image/jpeg");
        assert_eq!(media_type("main.typ"), "text/plain");
        assert_eq!(media_type("notes"), "application/octet-stream");
    }

    #[test]
    fn send_waits_for_some_text() {
        let mut panel = ChatPanel::default();
        assert_eq!(panel.update(Message::Send), None);

        panel.update(Message::Draft("  Ready?  ".to_owned()));

        assert_eq!(
            panel.update(Message::Send),
            Some(Action::Send("Ready?".to_owned()))
        );
    }

    fn shows(panel: &ChatPanel, words: &str) -> bool {
        let localizer = Localizer::english();
        panel
            .why_not_sent(&localizer)
            .is_some_and(|reason| simulator(reason).find(words).is_ok())
    }

    #[test]
    fn enter_completes_a_page_first_and_then_sends_the_message() {
        let mut panel = ChatPanel::default();
        panel.set_pages(titles(&[(12, "House rules")]));
        panel.update(Message::Draft("See #hou".to_owned()));

        assert!(panel.update(Message::Enter).is_none());
        assert_eq!(panel.draft, "See #12 ");
        assert!(matches!(
            panel.update(Message::Enter),
            Some(Action::Send(text)) if text == "See #12"
        ));
    }

    fn sending(text: &str) -> ChatPanel {
        let mut panel = ChatPanel::default();
        panel.update(Message::Draft(text.to_owned()));
        assert!(panel.update(Message::Send).is_some());
        panel.sending(text.trim().to_owned());
        panel
    }

    #[test]
    fn a_text_stays_in_the_field_until_the_server_has_it() {
        let mut panel = sending("Ready?");
        assert_eq!(panel.draft, "Ready?");
        assert_eq!(panel.update(Message::Send), None);

        panel.sent();

        assert_eq!(panel.draft, "");
    }

    #[test]
    fn the_words_after_a_sent_text_stay() {
        let mut panel = sending(" Ready?");
        panel.update(Message::Draft(" Ready? Page 4".to_owned()));

        panel.sent();

        assert_eq!(panel.draft, "Page 4");
    }

    #[test]
    fn a_refused_text_stays_with_the_reason() {
        let mut panel = sending("Ready?");

        panel.refused("You are not a member of the channel.".to_owned());

        assert_eq!(panel.draft, "Ready?");
        assert!(panel.is_ready());
        assert!(shows(&panel, "You are not a member of the channel."));
    }

    #[test]
    fn a_text_that_is_too_long_is_not_sent_and_tells_how_much() {
        let mut panel = ChatPanel::default();
        panel.update(Message::Draft("a".repeat(MAX_CHAT_CHARACTERS + 12)));

        assert_eq!(panel.update(Message::Send), None);
        assert!(shows(
            &panel,
            "The message is too long. Remove 12 characters."
        ));
        panel.update(Message::Draft("a".repeat(MAX_CHAT_CHARACTERS)));
        assert!(panel.update(Message::Send).is_some());
    }

    #[test]
    fn a_new_channel_needs_a_name_and_the_draft_goes_after_it_is_made() {
        let mut panel = ChatPanel::default();
        panel.update(Message::NewChannel);
        assert_eq!(panel.update(Message::AddChannel), None);

        panel.update(Message::ChannelDraft(" proofs ".to_owned()));
        assert_eq!(
            panel.update(Message::AddChannel),
            Some(Action::Create {
                name: "proofs".to_owned(),
                private: false,
            })
        );
        panel.channel_refused("The organization has a channel with this name.".to_owned());
        panel.channel_made();

        assert!(panel.new_channel.is_none());
        assert_eq!(
            panel.update(Message::Select(Uuid::from_u128(4))),
            Some(Action::Select(Uuid::from_u128(4)))
        );
    }

    #[test]
    fn toggle_opens_and_closes_the_panel() {
        let mut panel = ChatPanel::default();

        panel.update(Message::Toggle);
        assert!(panel.is_open());
        panel.update(Message::Toggle);
        assert!(!panel.is_open());
    }

    #[test]
    fn direct_conversations_have_their_own_group_and_a_person_starts_one() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_channels();
        let mut panel = ChatPanel::default();
        assert!(
            simulator(panel.view(&chat, &localizer))
                .find("Message a person")
                .is_err()
        );

        panel.set_people(vec![Person {
            id: Uuid::from_u128(2),
            name: "Bob".to_owned(),
        }]);

        {
            let mut ui = simulator(panel.view(&chat, &localizer));
            for words in ["Channels", "Direct messages", "# general", "# proofs"] {
                assert!(ui.find(words).is_ok(), "{words} is not shown");
            }
        }
        assert_eq!(
            panel.update(Message::Direct(Person {
                id: Uuid::from_u128(2),
                name: "Bob".to_owned(),
            })),
            Some(Action::Direct(Uuid::from_u128(2)))
        );
    }

    #[test]
    fn the_add_button_waits_for_a_name() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_channels();
        let mut panel = ChatPanel::default();
        panel.update(Message::NewChannel);
        let clicks = |panel: &ChatPanel| {
            let mut ui = simulator(panel.view(&chat, &localizer));
            ui.click("Add").unwrap();
            ui.into_messages().count()
        };
        assert_eq!(clicks(&panel), 0);

        panel.update(Message::ChannelDraft("cover".to_owned()));

        assert_eq!(clicks(&panel), 1);
    }

    #[test]
    fn a_message_opens_its_thread_with_reply() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_channels();
        let mut panel = ChatPanel::default();

        let clicked: Vec<Message> = {
            let mut ui = simulator(panel.view(&chat, &localizer));
            ui.click("Reply").unwrap();
            ui.into_messages().collect()
        };

        assert!(
            matches!(clicked.as_slice(), [Message::Thread(id)] if *id == Uuid::from_u128(1)),
            "{clicked:?}"
        );
        assert_eq!(
            panel.update(Message::Thread(Uuid::from_u128(1))),
            Some(Action::Thread(Uuid::from_u128(1)))
        );
        assert_eq!(
            panel.update(Message::CloseThread),
            Some(Action::CloseThread)
        );
    }

    #[test]
    fn an_open_thread_shows_its_message_its_replies_and_back() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_thread();
        let panel = ChatPanel::default();
        let mut ui = simulator(panel.view(&chat, &localizer));

        for words in ["Thread in #general", "Ready?", "Page 4 has a widow."] {
            assert!(ui.find(words).is_ok(), "{words} is not shown");
        }
        assert!(ui.find("1 reply").is_err());
        ui.click(iced_test::selector::id(BACK)).unwrap();
        let clicked: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(clicked.as_slice(), [Message::CloseThread]),
            "{clicked:?}"
        );
    }

    #[test]
    fn the_hide_button_closes_the_panel() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_channels();
        let panel = ChatPanel::default();
        let mut ui = simulator(panel.view(&chat, &localizer));

        ui.click(iced_test::selector::id(tool_header::hide_id("chat")))
            .unwrap();

        let clicked: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(clicked.as_slice(), [Message::Close]),
            "{clicked:?}"
        );
    }

    #[test]
    fn the_form_for_a_channel_is_there_only_after_a_click() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_channels();
        let mut panel = ChatPanel::default();
        let has_form = |panel: &ChatPanel| {
            let mut ui = simulator(panel.view(&chat, &localizer));
            ui.find("Private").is_ok()
        };
        assert!(!has_form(&panel));

        let mut ui = simulator(panel.view(&chat, &localizer));
        ui.click(id(ADD_CHANNEL)).unwrap();
        let clicked: Vec<Message> = ui.into_messages().collect();
        for message in clicked {
            panel.update(message);
        }
        assert!(has_form(&panel));

        let mut ui = simulator(panel.view(&chat, &localizer));
        ui.click("Cancel").unwrap();
        let clicked: Vec<Message> = ui.into_messages().collect();
        for message in clicked {
            panel.update(message);
        }
        assert!(!has_form(&panel));
    }

    #[test]
    fn the_form_for_a_channel_keeps_its_width_when_the_list_scrolls() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_channels();
        let mut panel = ChatPanel::default();
        panel.update(Message::NewChannel);
        let field = |panel: &ChatPanel| {
            let mut ui = simulator(panel.view(&chat, &localizer));
            ui.find(id(CHANNEL_INPUT)).unwrap().bounds()
        };
        let before = field(&panel);

        panel.channel_refused("The organization has a channel with this name. ".repeat(9));

        assert_eq!(field(&panel), before);
    }

    #[test]
    fn a_problem_with_the_name_of_a_channel_goes_when_the_name_changes() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_channels();
        let mut panel = ChatPanel::default();
        panel.update(Message::NewChannel);
        panel.update(Message::ChannelDraft("cover".to_owned()));
        let problem = "The organization has a channel with this name.";
        panel.channel_refused(problem.to_owned());
        let has_problem = |panel: &ChatPanel| {
            let mut ui = simulator(panel.view(&chat, &localizer));
            ui.find(problem).is_ok()
        };
        assert!(has_problem(&panel));

        panel.update(Message::ChannelDraft("covers".to_owned()));

        assert!(!has_problem(&panel));
    }

    #[test]
    fn a_new_channel_can_be_private_until_it_is_made() {
        let mut panel = ChatPanel::default();
        panel.update(Message::NewChannel);
        panel.update(Message::ChannelDraft("contracts".to_owned()));

        panel.update(Message::Private(true));

        assert_eq!(
            panel.update(Message::AddChannel),
            Some(Action::Create {
                name: "contracts".to_owned(),
                private: true,
            })
        );
        panel.channel_made();
        panel.update(Message::NewChannel);
        panel.update(Message::ChannelDraft("cover".to_owned()));
        assert_eq!(
            panel.update(Message::AddChannel),
            Some(Action::Create {
                name: "cover".to_owned(),
                private: false,
            })
        );
    }

    #[test]
    fn a_private_channel_shows_its_members_and_a_member_adds_a_person() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_private();
        let mut panel = ChatPanel::default();
        let bob = Person {
            id: Uuid::from_u128(2),
            name: "Bob".to_owned(),
        };
        panel.set_people(vec![bob.clone()]);

        {
            let mut ui = simulator(panel.view(&chat, &localizer));
            for words in ["Chat · Field Press · #contracts", "Members: Ann"] {
                assert!(ui.find(words).is_ok(), "{words} is not shown");
            }
        }

        assert_eq!(
            panel.update(Message::AddMember(bob)),
            Some(Action::AddMember(Uuid::from_u128(2)))
        );
    }

    #[test]
    fn leave_removes_the_user_from_a_private_channel() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_private();
        let mut panel = ChatPanel::default();

        let clicked: Vec<Message> = {
            let mut ui = simulator(panel.view(&chat, &localizer));
            ui.click("Leave").unwrap();
            ui.into_messages().collect()
        };

        assert!(
            matches!(clicked.as_slice(), [Message::Leave(id)] if *id == Uuid::from_u128(1)),
            "{clicked:?}"
        );
        assert_eq!(
            panel.update(Message::Leave(Uuid::from_u128(1))),
            Some(Action::RemoveMember(Uuid::from_u128(1)))
        );
        assert_eq!(
            panel.update(Message::RemoveMember(Person {
                id: Uuid::from_u128(2),
                name: "Bob".to_owned(),
            })),
            Some(Action::RemoveMember(Uuid::from_u128(2)))
        );
    }

    #[test]
    fn a_message_with_replies_tells_how_many() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_thread();

        let mut args = FluentArgs::new();
        args.set("count", 1);
        assert_eq!(localizer.format("chat-replies", &args), "1 reply");
        args.set("count", 3);
        assert_eq!(localizer.format("chat-replies", &args), "3 replies");
        assert_eq!(chat.messages()[0].replies, 1);
    }

    #[test]
    fn the_menu_of_a_message_opens_the_thread_and_copies_the_words() {
        let localizer = Localizer::english();
        let chat = crate::live_session::tests::chat_with_channels();
        let panel = ChatPanel::default();
        let message = &chat.messages()[0];
        let chosen = |command| {
            let ui = simulator(panel.view(&chat, &localizer));
            from_menu(ui, &message.author_name, command)
        };

        assert!(matches!(chosen("Reply")[..], [Message::Thread(id)] if id == message.id));
        assert!(matches!(
            &chosen("Copy the text")[..],
            [Message::Copy(words)] if *words == message.text
        ));
    }
}
