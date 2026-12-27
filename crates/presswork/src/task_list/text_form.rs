use iced::widget::text_editor::{self, Action, Content};
use iced::widget::{column, row};
use iced::{Element, Task};
use presswork_api::{Task as ProjectTask, TaskChange};
use presswork_ui::style;
use presswork_ui::widget::small_button;
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font_size, space as gap};
use uuid::Uuid;

use crate::i18n::Localizer;

const TITLE_INPUT: &str = "task-title";
const DESCRIPTION_HEIGHT: f32 = 120.0;

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Title(String),
    Description(Action),
    Save,
    Cancel,
}

#[derive(Debug)]
pub(super) struct TextForm {
    pub(super) task: Uuid,
    title: String,
    description: Content,
}

impl TextForm {
    pub(super) fn of(task: &ProjectTask) -> Self {
        Self {
            task: task.id,
            title: task.title.clone(),
            description: Content::with_text(&task.description),
        }
    }

    pub(super) fn focus() -> Task<super::Message> {
        iced::widget::operation::focus(TITLE_INPUT)
    }

    pub(super) fn update(&mut self, message: Message) {
        match message {
            Message::Title(title) => self.title = title,
            Message::Description(action) => self.description.perform(action),
            Message::Save | Message::Cancel => {}
        }
    }

    fn title(&self) -> Option<&str> {
        Some(self.title.trim()).filter(|title| !title.is_empty())
    }

    fn description(&self) -> String {
        self.description.text().trim_end().to_owned()
    }

    pub(super) fn change(&self, task: &ProjectTask) -> Option<TaskChange> {
        let title = self.title()?;
        let description = self.description();
        Some(TaskChange {
            title: (title != task.title).then(|| title.to_owned()),
            description: (description != task.description.trim_end()).then_some(description),
            ..TaskChange::default()
        })
    }

    pub(super) fn is_saved_in(&self, task: &ProjectTask) -> bool {
        self.task == task.id && self.change(task) == Some(TaskChange::default())
    }

    pub(super) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let title = text_input("", &self.title)
            .id(TITLE_INPUT)
            .on_input(Message::Title)
            .on_submit(Message::Save)
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field);
        let description = text_editor::TextEditor::new(&self.description)
            .on_action(Message::Description)
            .size(font_size::SMALL)
            .height(DESCRIPTION_HEIGHT)
            .padding(gap::S)
            .style(style::area_or_error(true));
        let buttons = row![
            small_button(localizer.text("tasks-text-cancel"), style::secondary)
                .on_press(Message::Cancel),
            small_button(localizer.text("tasks-text-save"), style::primary)
                .on_press_maybe(self.title().map(|_| Message::Save)),
        ]
        .spacing(gap::S);
        column![
            text(localizer.text("tasks-text-title"))
                .size(font_size::SMALL)
                .style(style::muted),
            title,
            text(localizer.text("tasks-text-description"))
                .size(font_size::SMALL)
                .style(style::muted),
            description,
            buttons,
        ]
        .spacing(gap::XS)
        .into()
    }
}
