use iced::alignment::Vertical;
use iced::widget::{column, container, responsive, row, rule, space, tooltip};
use iced::{Element, Fill, Length, Shrink, Task, Theme};
use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use presswork_api::{Patch, Task as ProjectTask, TaskChange, TaskState};
use presswork_i18n::dates;
use presswork_ui::avatar::{avatar, tint};
use presswork_ui::line::line;
use presswork_ui::style::{self, Tone};
use presswork_ui::theme::colors;
use presswork_ui::widget::{note, scrollable, small_button, text, title};
use presswork_ui::{font, font_size, line_height, size, space as gap, widget};
use uuid::Uuid;

use super::{Message, TaskList};
use crate::board::{Drag, card, cards};
use crate::chrome;
use crate::date_field::DateText;
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::Connection;
use crate::your_tasks::due_text;

const NO_DATE_HEIGHT: f32 = 72.0;
const DAY_LINE: f32 = font_size::SMALL * 1.3;
const DAY_ITEM: f32 = DAY_LINE + 2.0 * gap::XXS;
const DAYS_IN_A_WEEK: usize = 7;
const DAYS_IN_VIEW: usize = 42;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Layout {
    #[default]
    List,
    Board,
    Calendar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    State(TaskState),
    Day(Option<Date>),
}

#[derive(Debug, Default)]
pub(super) struct Board {
    pub(super) layout: Layout,
    pub(super) month: Option<Date>,
    drag: Drag<Place>,
}

/// A day of a different month.
fn other_month(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(colors(theme).panel.into()),
        ..container::Style::default()
    }
}

pub(super) fn weeks(month: Date, first_weekday: Weekday) -> Vec<Vec<Date>> {
    let offset = i64::from(month.weekday().since(first_weekday));
    let first = month.checked_sub(offset.days()).unwrap_or(month);
    let days: Vec<Date> = first.series(1.day()).take(DAYS_IN_VIEW).collect();
    days.chunks(DAYS_IN_A_WEEK)
        .take_while(|week| week[0] <= month.last_of_month())
        .map(<[Date]>::to_vec)
        .collect()
}

fn tasks_that_fit(height: f32, count: usize) -> usize {
    let first = DAY_LINE + gap::XXS + DAY_ITEM;
    std::iter::successors(Some(first), |used| Some(used + gap::XXS + DAY_ITEM))
        .take(count)
        .take_while(|used| *used <= height)
        .count()
        .max(1)
        .min(count)
}

impl TaskList {
    fn month(&self) -> Date {
        self.board.month.unwrap_or(self.today).first_of_month()
    }

    pub(super) fn board_message(
        &mut self,
        message: &Message,
        connection: &Connection,
    ) -> Task<Message> {
        match message {
            Message::Show(layout) => {
                self.board = Board {
                    layout: *layout,
                    month: self.board.month,
                    ..Board::default()
                };
            }
            Message::Month(step) => {
                self.board.month =
                    step.and_then(|step| self.month().checked_add(step.months()).ok());
            }
            Message::Hold(hold) => {
                if let Some((task, place)) = self.board.drag.update(*hold) {
                    return self.drop_on(task, place, connection);
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn drop_on(&mut self, id: Uuid, place: Place, connection: &Connection) -> Task<Message> {
        let Some((state, due)) = self.task(id).map(|task| (task.state, task.due_date)) else {
            return Task::none();
        };
        let mut change = TaskChange::default();
        match place {
            Place::State(new) if new != state => change.state = Some(new),
            Place::Day(new) if new != due => {
                change.due_date = new.map_or(Patch::Clear, Patch::Set);
                if self.is_open(id) {
                    self.due_draft = DateText::Date(new);
                    self.due_invalid = false;
                }
            }
            _ => return self.update(Message::Edit(id), connection),
        }
        self.change(id, change, connection)
    }

    pub(super) fn layouts<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        row([
            (Layout::List, "tasks-list"),
            (Layout::Board, "tasks-board"),
            (Layout::Calendar, "tasks-calendar"),
        ]
        .map(|(layout, name)| {
            widget::tab(localizer.text(name), self.board.layout == layout)
                .on_press(Message::Show(layout))
                .into()
        }))
        .spacing(gap::XS)
        .into()
    }

    pub(super) fn board_view<'a>(
        &'a self,
        tasks: &'a [ProjectTask],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let columns = [
            (TaskState::ToDo, "tasks-to-do"),
            (TaskState::InProgress, "tasks-in-progress"),
            (TaskState::Done, "tasks-done"),
        ]
        .map(|(state, name)| {
            let found: Vec<&ProjectTask> =
                tasks.iter().filter(|task| task.state == state).collect();
            let items = found.into_iter().map(|task| self.item(task, localizer));
            let content = cards(localizer.text(name), items.collect(), localizer);
            self.target(Place::State(state), content, Fill, style::area)
        });
        self.with_copy(row(columns).spacing(gap::M).height(Fill).into())
    }

    pub(super) fn calendar_view<'a>(
        &'a self,
        tasks: &'a [ProjectTask],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let month = self.month();
        let weeks = weeks(month, localizer.region().first_weekday());
        let header = row![
            title(dates::month(localizer, month)),
            space::horizontal(),
            small_button(localizer.text("tasks-month-before"), style::secondary)
                .on_press(Message::Month(Some(-1))),
            small_button(localizer.text("tasks-month-now"), style::secondary)
                .on_press(Message::Month(None)),
            small_button(localizer.text("tasks-month-after"), style::secondary)
                .on_press(Message::Month(Some(1))),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let names = weeks.first().into_iter().flatten().map(|date| {
            container(note(dates::weekday(localizer, *date)))
                .padding([gap::XS, gap::S])
                .width(Fill)
                .into()
        });
        let mut grid = column![row(names)].height(Fill);
        for week in weeks {
            let mut days = row![].height(Fill);
            for (index, date) in week.into_iter().enumerate() {
                let line = (index > 0).then(|| rule::vertical(1).style(style::hairline));
                days = days
                    .push(line)
                    .push(self.day(date, month, tasks, localizer));
            }
            grid = grid
                .push(rule::horizontal(1).style(style::hairline))
                .push(days);
        }
        let undated: Vec<&ProjectTask> = tasks
            .iter()
            .filter(|task| task.due_date.is_none())
            .collect();
        let items = row(undated
            .into_iter()
            .map(|task| self.day_item(task, Shrink, localizer)))
        .spacing(gap::XS)
        .wrap()
        .vertical_spacing(gap::XS);
        let content = column![
            note(localizer.text("tasks-no-date")),
            scrollable(items).height(Fill),
        ]
        .spacing(gap::XS);
        let content = container(content).padding(gap::S).width(Fill).into();
        let height = Length::Fixed(NO_DATE_HEIGHT);
        let undated = self.target(Place::Day(None), content, height, style::area);
        let main = column![header, grid, undated].spacing(gap::S);
        self.with_copy(main.into())
    }

    fn day<'a>(
        &'a self,
        date: Date,
        month: Date,
        tasks: &'a [ProjectTask],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let due: Vec<&ProjectTask> = tasks
            .iter()
            .filter(|task| task.due_date == Some(date))
            .collect();
        let more: Vec<String> = (1..due.len())
            .map(|hidden| {
                let mut args = FluentArgs::new();
                args.set("count", hidden);
                localizer.format("tasks-more", &args)
            })
            .collect();
        let localizer = localizer.clone();
        let content = responsive(move |size| {
            let number = text(date.day().to_string()).size(font_size::SMALL);
            let number = if date == self.today {
                number
                    .font(font::UI_SEMIBOLD)
                    .style(style::tone(Tone::Accent))
            } else if date.first_of_month() == month {
                number
            } else {
                number.style(style::muted)
            };
            let shown = tasks_that_fit(size.height, due.len());
            let hidden = (due.len() - shown)
                .checked_sub(1)
                .and_then(|last| more.get(last))
                .map(|words| {
                    text(words.clone())
                        .size(font_size::CAPTION)
                        .line_height(line_height::CAPTION)
                        .style(style::muted)
                });
            let heading = row![number, space::horizontal()]
                .push(hidden)
                .align_y(Vertical::Center);
            let items = due
                .iter()
                .take(shown)
                .map(|task| self.day_item(task, Fill, &localizer));
            column![heading].extend(items).spacing(gap::XXS).into()
        });
        let content = container(content).padding([gap::XS, gap::S]).into();
        let look = if date.first_of_month() == month {
            container::transparent
        } else {
            other_month
        };
        self.target(Place::Day(Some(date)), content, Fill, look)
    }

    fn day_item<'a>(
        &self,
        task: &'a ProjectTask,
        width: Length,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let done = task.state == TaskState::Done;
        let title = line(task.title.as_str()).size(font_size::SMALL);
        let title = if done || self.board.drag.drags(task.id) {
            title.style(style::muted)
        } else if task.due_date.is_some_and(|date| date < self.today) {
            title.style(style::tone(Tone::Danger))
        } else {
            title
        };
        let item = container(title)
            .padding([gap::XXS, gap::XS])
            .width(width)
            .style(tint(task.assignee_id.map(|person| person.as_u128())));
        let item = self.board.drag.item(task.id, item, Message::Hold);
        self.with_menu(item, task, localizer)
    }

    fn item<'a>(&'a self, task: &'a ProjectTask, localizer: &Localizer) -> Element<'a, Message> {
        let number = (task.number > 0).then(|| note(format!("#{}", task.number)));
        let due = due_text(task, self.today, localizer).map_or_else(
            || space::horizontal().into(),
            |(words, tone)| note(words).width(Fill).style(style::tone(tone)).into(),
        );
        let person = self.assignee(task).map_or_else(
            || space().height(size::AVATAR).into(),
            |person| {
                let mark = avatar(&person.name, Some(person.id.as_u128()));
                chrome::tip(mark, person.name.clone(), tooltip::Position::Bottom)
            },
        );
        let due: Element<'_, Message> = due;
        // A long date has more lines, and the card grows.
        let line = row![]
            .push(number)
            .push(due)
            .push(person)
            .spacing(gap::S)
            .align_y(Vertical::Center);
        let title = text(task.title.as_str());
        let title = if self.board.drag.drags(task.id) {
            title.style(style::muted)
        } else {
            title
        };
        let item = container(column![title, line].spacing(gap::XS))
            .padding(gap::S)
            .width(Fill)
            .style(card(self.is_open(task.id)));
        let item = self.board.drag.item(task.id, item, Message::Hold);
        self.with_menu(item, task, localizer)
    }

    fn target<'a>(
        &self,
        place: Place,
        content: Element<'a, Message>,
        height: Length,
        look: fn(&Theme) -> container::Style,
    ) -> Element<'a, Message> {
        let drag = &self.board.drag;
        drag.target(place, content, height, look, Message::Hold)
    }

    fn with_copy<'a>(&'a self, places: Element<'a, Message>) -> Element<'a, Message> {
        let title = |task| Some(self.task(task)?.title.as_str());
        self.board.drag.with_copy(places, title, Message::Hold)
    }
}
