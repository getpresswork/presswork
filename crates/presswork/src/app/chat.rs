//! The chat of an organization.

use iced::Task;
use iced::widget::operation;
use uuid::Uuid;

use super::{App, Message, direct_channel};
use crate::live_session::Chat;
use crate::offline_queue::{self, Change};
use crate::{chat_files, chat_panel, log_panel, server_dialog};

impl App {
    /// Opens the chat at a message, if the chat is the one of the organization.
    pub(super) fn show_chat(
        &mut self,
        organization: Option<Uuid>,
        channel: Uuid,
        thread: Option<Uuid>,
    ) -> Task<Message> {
        if let Some(live) = &mut self.live
            && live.chat().map(Chat::organization) == organization
        {
            live.show_message(channel, thread);
        }
        if self.chat.is_open() {
            Task::none()
        } else {
            self.chat_message(chat_panel::Message::Toggle)
        }
    }

    pub(super) fn chat_message(&mut self, message: chat_panel::Message) -> Task<Message> {
        let opening = matches!(message, chat_panel::Message::Toggle) && !self.chat.is_open();
        if matches!(message, chat_panel::Message::NewChannel) {
            self.chat.update(message);
            return if self.chat.asks_for_a_name() {
                operation::focus(chat_panel::CHANNEL_INPUT)
            } else {
                Task::none()
            };
        }
        let action = match message {
            chat_panel::Message::Queued(unsent) => {
                self.queue_change(unsent);
                self.chat.sent();
                None
            }
            chat_panel::Message::Copy(words) => return iced::clipboard::write(words),
            chat_panel::Message::Sent(Ok(())) => {
                self.chat.sent();
                None
            }
            chat_panel::Message::Sent(Err(problem)) => {
                let problem = server_dialog::problem_text(&problem, &self.localizer);
                self.chat.refused(problem);
                None
            }
            message => self.chat.update(message),
        };
        let mut task = Task::none();
        if let Some(live) = &mut self.live {
            match action {
                Some(chat_panel::Action::Send(text)) => return self.say(text),
                Some(chat_panel::Action::Select(channel)) => live.select_channel(channel),
                Some(chat_panel::Action::Attach) => {
                    task = chat_files::pick(self.main_window)
                        .map(|picked| Message::ChatFile(chat_files::Event::Picked(picked)));
                }
                Some(chat_panel::Action::SaveFile(file)) => {
                    let title = self.localizer.text("chat-save-file");
                    task = chat_files::target(self.main_window, &file, title).map(move |path| {
                        Message::ChatFile(chat_files::Event::Target(file.clone(), path))
                    });
                }
                Some(chat_panel::Action::Thread(message)) => live.open_thread(message),
                Some(chat_panel::Action::CloseThread) => live.close_thread(),
                Some(chat_panel::Action::Direct(person)) => task = direct_channel(live, person),
                Some(chat_panel::Action::Link(link)) => return self.follow_team_link(link),
                Some(chat_panel::Action::AddMember(person)) => {
                    if let Some(channel) = live.chat().and_then(Chat::selected) {
                        let server_dialog::Connection { api, token, .. } =
                            live.connection().clone();
                        task = Task::perform(
                            async move {
                                api.add_channel_members(&token, channel, &[person])
                                    .await
                                    .map_err(server_dialog::problem)
                            },
                            Message::ChannelGrown,
                        );
                    }
                }
                Some(chat_panel::Action::RemoveMember(person)) => {
                    if let Some(channel) = live.chat().and_then(Chat::selected) {
                        let server_dialog::Connection { api, token, .. } =
                            live.connection().clone();
                        task = Task::perform(
                            async move {
                                api.remove_channel_member(&token, channel, person)
                                    .await
                                    .map_err(server_dialog::problem)
                            },
                            move |result| Message::MemberRemoved(channel, person, result),
                        );
                    }
                }
                Some(chat_panel::Action::Create { name, private }) => {
                    if let Some(organization) = live.chat().map(Chat::organization) {
                        let server_dialog::Connection { api, token, .. } =
                            live.connection().clone();
                        task = Task::perform(
                            async move {
                                api.create_channel(&token, organization, &name, private)
                                    .await
                                    .map_err(server_dialog::problem)
                            },
                            Message::ChannelCreated,
                        );
                    }
                }
                None => {}
            }
        }
        if opening {
            self.logs.update(log_panel::Message::Close);
            self.toolchains.close();
            self.inbox.close();
            self.offline.close();
            return Task::batch([task, self.load_channels(), self.load_chat_people()]);
        }
        task
    }

    /// Sends a message with a request of its own. The live connection does not report if the
    /// server got a message or refused it.
    fn say(&mut self, text: String) -> Task<Message> {
        let Some(live) = &self.live else {
            return Task::none();
        };
        let Some((channel, reply_to)) = live.chat_target() else {
            return Task::none();
        };
        let change = Change::ChatMessage {
            channel,
            text: text.clone(),
            reply_to,
        };
        self.chat.sending(text);
        if !live.is_connected() {
            self.offline.push(live.connection(), change);
            self.chat.sent();
            return Task::none();
        }
        offline_queue::request(
            live.connection(),
            change,
            |result| chat_panel::Message::Sent(result.map(drop)),
            chat_panel::Message::Queued,
        )
        .map(Message::Chat)
    }
}
