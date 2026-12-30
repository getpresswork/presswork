use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, tooltip};
use iced::{Element, Fill, Task};
use presswork_api::{ChecklistItem, ChecklistItemChange, Task as ProjectTask};
use presswork_i18n::dates;
use presswork_ui::context_menu::context_menu;
use presswork_ui::icon::Icon;
use presswork_ui::style;
use presswork_ui::widget::{checkbox, small_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use super::TaskList;
use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::offline_queue::{self, Change, Sent};
use crate::right_click;
use crate::server_dialog::{Connection, Problem};

const ITEM_INPUT: &str = "checklist-item";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 9] = [
    "tasks-checklist",
    "tasks-checklist-count",
    "tasks-checklist-placeholder",
    "tasks-checklist-add",
    "tasks-checklist-change",
    "tasks-checklist-delete",
    "tasks-checklist-done",
    "tasks-checklist-not-done",
    "tasks-checklist-by",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Draft(String),
    Add,
    Check(Uuid, bool),
    /// Shows a field for the text of an item.
    Edit(Uuid),
    EditDraft(String),
    SaveEdit,
    CancelEdit,
    Delete(Uuid),
    Changed(Result<ProjectTask, Problem>),
    Added(String, Result<ProjectTask, Problem>),
}

#[derive(Debug, Default)]
pub(super) struct Checklist {
    draft: String,
    editing: Option<(Uuid, String)>,
    /// The number of the changes without an answer. The answer to a change does not have the
    /// changes after it, so only the last answer shows.
    waiting: usize,
}

impl Checklist {
    pub(super) fn close(&mut self) {
        self.draft.clear();
        self.editing = None;
    }

    pub(super) fn answered(&mut self) {
        self.waiting = self.waiting.saturating_sub(1);
    }
}

fn completed(items: &[ChecklistItem]) -> usize {
    items.iter().filter(|item| item.done_at.is_some()).count()
}

/// For example "2 of 5", if the task has a checklist.
pub(crate) fn progress(task: &ProjectTask, localizer: &Localizer) -> Option<String> {
    let items = task
        .checklist
        .as_deref()
        .filter(|items| !items.is_empty())?;
    let mut args = FluentArgs::new();
    args.set("done", completed(items));
    args.set("count", items.len());
    Some(localizer.format("tasks-checklist-count", &args))
}

impl TaskList {
    pub(super) fn checklist_message(
        &mut self,
        message: Message,
        connection: &Connection,
    ) -> Task<super::Message> {
        let message = match message {
            Message::Changed(result) => return self.checklist_changed(result, connection),
            Message::Added(text, result) => {
                if result.is_err() && self.checklist.draft.is_empty() {
                    self.checklist.draft = text;
                }
                return self.checklist_changed(result, connection);
            }
            message => message,
        };
        let Some(task) = self.editing else {
            return Task::none();
        };
        match message {
            Message::Draft(draft) => self.checklist.draft = draft,
            Message::Add => return self.add_item(task, connection),
            Message::Check(item, done) => {
                let (person, now) = (self.account.id, jiff::Timestamp::now());
                self.edit_item(task, item, |item| {
                    item.done_by = person.filter(|_| done);
                    item.done_at = done.then_some(now);
                });
                let change = ChecklistItemChange {
                    done: Some(done),
                    ..ChecklistItemChange::default()
                };
                return self.change_checklist(Change::EditItem { task, item, change }, connection);
            }
            Message::Edit(item) => {
                let text = self.items(task).find(|known| known.id == item);
                self.checklist.editing = text.map(|known| (item, known.text.clone()));
                return iced::widget::operation::focus(ITEM_INPUT);
            }
            Message::EditDraft(draft) => {
                if let Some((_, text)) = &mut self.checklist.editing {
                    *text = draft;
                }
            }
            Message::SaveEdit => return self.save_item(task, connection),
            Message::CancelEdit => self.checklist.editing = None,
            Message::Delete(item) => {
                if let Some(items) = self.items_mut(task) {
                    items.retain(|known| known.id != item);
                }
                return self.change_checklist(Change::DeleteItem { task, item }, connection);
            }
            Message::Changed(_) | Message::Added(..) => {}
        }
        Task::none()
    }

    fn checklist_changed(
        &mut self,
        result: Result<ProjectTask, Problem>,
        connection: &Connection,
    ) -> Task<super::Message> {
        self.checklist.answered();
        match result {
            Ok(task) if self.checklist.waiting == 0 => self.replace(task),
            Ok(_) => {}
            Err(problem) => {
                self.problem = Some(problem);
                return self.load(connection);
            }
        }
        Task::none()
    }

    fn save_item(&mut self, task: Uuid, connection: &Connection) -> Task<super::Message> {
        let Some((item, text)) = &self.checklist.editing else {
            return Task::none();
        };
        let (item, text) = (*item, text.trim().to_owned());
        if text.is_empty() {
            return Task::none();
        }
        self.checklist.editing = None;
        self.edit_item(task, item, |item| item.text.clone_from(&text));
        let change = ChecklistItemChange {
            text: Some(text),
            ..ChecklistItemChange::default()
        };
        self.change_checklist(Change::EditItem { task, item, change }, connection)
    }

    fn add_item(&mut self, task: Uuid, connection: &Connection) -> Task<super::Message> {
        // The field is free for the next item before the server answers.
        let draft = std::mem::take(&mut self.checklist.draft);
        let text = draft.trim().to_owned();
        if text.is_empty() {
            return Task::none();
        }
        self.checklist.waiting += 1;
        self.problem = None;
        offline_queue::request(
            connection,
            Change::AddItem { task, text },
            move |result| super::Message::Checklist(Message::Added(draft, Sent::task(result))),
            super::Message::Queued,
        )
    }

    fn change_checklist(
        &mut self,
        change: Change,
        connection: &Connection,
    ) -> Task<super::Message> {
        self.checklist.waiting += 1;
        self.problem = None;
        offline_queue::request(
            connection,
            change,
            |result| super::Message::Checklist(Message::Changed(Sent::task(result))),
            super::Message::Queued,
        )
    }

    fn items(&self, task: Uuid) -> impl Iterator<Item = &ChecklistItem> {
        self.task(task)
            .into_iter()
            .flat_map(|task| task.checklist.iter().flatten())
    }

    fn items_mut(&mut self, task: Uuid) -> Option<&mut Vec<ChecklistItem>> {
        self.tasks
            .iter_mut()
            .flatten()
            .find(|known| known.id == task)?
            .checklist
            .as_mut()
    }

    fn edit_item(&mut self, task: Uuid, item: Uuid, edit: impl FnOnce(&mut ChecklistItem)) {
        let known = self
            .items_mut(task)
            .and_then(|items| items.iter_mut().find(|known| known.id == item));
        if let Some(known) = known {
            edit(known);
        }
    }

    /// An older server gives no checklist, and then the task does not show one.
    pub(super) fn checklist_view<'a>(
        &'a self,
        task: &'a ProjectTask,
        localizer: &Localizer,
    ) -> Option<Element<'a, super::Message>> {
        let items = task.checklist.as_ref()?;
        let title = row![
            text(localizer.text("tasks-checklist"))
                .size(font_size::SMALL)
                .font(font::UI_SEMIBOLD)
        ]
        .push(
            progress(task, localizer)
                .map(|words| text(words).size(font_size::SMALL).style(style::muted)),
        )
        .spacing(gap::S);
        let rows = column(
            items
                .iter()
                .map(|item| self.checklist_item(item, localizer)),
        );
        let ready = !self.checklist.draft.trim().is_empty();
        let add = row![
            text_input(
                &localizer.text("tasks-checklist-placeholder"),
                &self.checklist.draft
            )
            .on_input(Message::Draft)
            .on_submit(Message::Add)
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field),
            small_button(localizer.text("tasks-checklist-add"), style::secondary)
                .on_press_maybe(ready.then_some(Message::Add)),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let section: Element<'a, Message> = column![title]
            .push((!items.is_empty()).then_some(rows))
            .push(add)
            .spacing(gap::S)
            .into();
        Some(section.map(super::Message::Checklist))
    }

    fn checklist_item<'a>(
        &'a self,
        item: &'a ChecklistItem,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let (id, done) = (item.id, item.done_at.is_some());
        if let Some((_, draft)) = self
            .checklist
            .editing
            .as_ref()
            .filter(|(editing, _)| *editing == id)
        {
            return item_form(draft, localizer);
        }
        let check = checkbox(done).on_toggle(move |done| Message::Check(id, done));
        let words = text(item.text.as_str()).size(font_size::SMALL);
        let words = button(if done {
            words.style(style::muted)
        } else {
            words
        })
        .padding([gap::XS, gap::S])
        .width(Fill)
        .style(style::list_item(false))
        .on_press(Message::Check(id, !done));
        let line = row![container(check).id(check_id(id)), words]
            .spacing(gap::XS)
            .align_y(Vertical::Center);
        let words = localizer.clone();
        let line = context_menu(line, id, move || {
            let command = |icon, text, message| right_click::entry(&words, icon, text, message);
            let (icon, text) = if done {
                (Icon::Circle, "tasks-checklist-not-done")
            } else {
                (Icon::CircleCheck, "tasks-checklist-done")
            };
            vec![
                command(icon, text, Message::Check(id, !done)),
                command(Icon::Pencil, "tasks-checklist-change", Message::Edit(id)).group(),
                command(Icon::Trash2, "tasks-checklist-delete", Message::Delete(id)),
            ]
        });
        match self.completed_by(item, localizer) {
            Some(words) => chrome::tip(line, words, tooltip::Position::Bottom),
            None => line.into(),
        }
    }

    fn completed_by(&self, item: &ChecklistItem, localizer: &Localizer) -> Option<String> {
        let at = item.done_at?;
        let time = dates::day_and_time(localizer, at, jiff::Timestamp::now(), &self.zone);
        let person = self
            .members
            .iter()
            .find(|member| Some(member.id) == item.done_by);
        let Some(person) = person else {
            return Some(time);
        };
        let mut args = FluentArgs::new();
        args.set("name", person.name.clone());
        args.set("time", time);
        Some(localizer.format("tasks-checklist-by", &args))
    }
}

fn item_form<'a>(draft: &'a str, localizer: &Localizer) -> Element<'a, Message> {
    let ready = !draft.trim().is_empty();
    row![
        text_input("", draft)
            .id(ITEM_INPUT)
            .on_input(Message::EditDraft)
            .on_submit(Message::SaveEdit)
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field),
        small_button(localizer.text("tasks-text-cancel"), style::secondary)
            .on_press(Message::CancelEdit),
        small_button(localizer.text("tasks-text-save"), style::primary)
            .on_press_maybe(ready.then_some(Message::SaveEdit)),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
    .into()
}

fn check_id(item: Uuid) -> String {
    format!("checklist-{item}")
}
