use iced::alignment::Vertical;
use iced::widget::{column, container, mouse_area, pin, responsive, row, space, stack};
use iced::{Border, Element, Fill, Length, Point, Shrink, Size, Task, Theme, mouse};
use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use presswork_api::{Patch, Task as ProjectTask, TaskChange, TaskState};
use presswork_i18n::dates;
use presswork_ui::line::line;
use presswork_ui::style::{self, Tone};
use presswork_ui::theme::colors;
use presswork_ui::widget::text;
use presswork_ui::widget::{scrollable, small_button};
use presswork_ui::{font, font_size, line_height, space as gap};
use uuid::Uuid;

use super::{Message, TaskList};
use crate::date_field::DateText;
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::Connection;
use crate::your_tasks::due_text;

const DETAILS_WIDTH: f32 = 360.0;
const NO_DATE_HEIGHT: f32 = 72.0;
const DAY_LINE: f32 = font_size::SMALL * 1.3;
const DAY_ITEM: f32 = DAY_LINE + 2.0 * gap::XXS;
const COPY_WIDTH: f32 = 200.0;
const COPY_HEIGHT: f32 = 24.0;
const COPY_FROM_POINTER: f32 = 12.0;
/// A hand that clicks also moves the pointer a little.
const DRAG_START: f32 = 4.0;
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

#[derive(Debug, Clone, Copy)]
pub(super) struct Grabbed {
    task: Uuid,
    from: Option<Point>,
    pub(super) at: Option<Point>,
}

impl Grabbed {
    fn new(task: Uuid) -> Self {
        Self {
            task,
            from: None,
            at: None,
        }
    }

    fn move_to(&mut self, point: Point) {
        let from = *self.from.get_or_insert(point);
        if self.at.is_some() || from.distance(point) >= DRAG_START {
            self.at = Some(point);
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Board {
    pub(super) layout: Layout,
    pub(super) month: Option<Date>,
    pub(super) grabbed: Option<Grabbed>,
    pub(super) over: Option<Place>,
}

impl Board {
    /// The task that moves with the pointer, and the position of the pointer.
    fn dragged(&self) -> Option<(Uuid, Point)> {
        let grabbed = self.grabbed?;
        Some((grabbed.task, grabbed.at?))
    }

    fn drags(&self, task: Uuid) -> bool {
        self.dragged().is_some_and(|(dragged, _)| dragged == task)
    }

    fn hand(&self) -> mouse::Interaction {
        if self.dragged().is_some() {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::Grab
        }
    }
}

fn copy_position(pointer: Point, view: Size) -> Point {
    let inside =
        |at: f32, length: f32, limit: f32| (at + COPY_FROM_POINTER).min(limit - length).max(0.0);
    Point::new(
        inside(pointer.x, COPY_WIDTH, view.width),
        inside(pointer.y, COPY_HEIGHT, view.height),
    )
}

fn landing(theme: &Theme) -> container::Style {
    let colors = colors(theme);
    let frame = style::frame(theme);
    container::Style {
        background: Some(colors.accent_soft.into()),
        border: Border {
            color: colors.accent,
            ..frame.border
        },
        ..frame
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
            Message::Grab(id) => self.board.grabbed = Some(Grabbed::new(*id)),
            Message::Move(point) => {
                if let Some(grabbed) = &mut self.board.grabbed {
                    grabbed.move_to(*point);
                }
            }
            Message::Over(place) => self.board.over = Some(*place),
            Message::LetGo => {
                self.board.grabbed = None;
                self.board.over = None;
            }
            Message::Drop(place) => return self.drop_on(*place, connection),
            // The pointer can be between two places, but the mark shows only one.
            Message::Release => match self.board.over {
                Some(place) => return self.drop_on(place, connection),
                None => self.board.grabbed = None,
            },
            _ => {}
        }
        Task::none()
    }

    fn drop_on(&mut self, place: Place, connection: &Connection) -> Task<Message> {
        self.board.over = None;
        let Some(id) = self.board.grabbed.take().map(|grabbed| grabbed.task) else {
            return Task::none();
        };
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
            iced::widget::button(text(localizer.text(name)).size(font_size::SMALL))
                .padding([gap::XXS, gap::S])
                .style(style::tab(self.board.layout == layout))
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
            let title = row![
                text(localizer.text(name))
                    .font(font::UI_SEMIBOLD)
                    .size(font_size::SMALL),
                text(found.len().to_string())
                    .size(font_size::SMALL)
                    .style(style::muted),
            ]
            .spacing(gap::S);
            let items =
                column(found.into_iter().map(|task| self.item(task, localizer))).spacing(gap::XS);
            let content = column![title, scrollable(items).height(Fill)].spacing(gap::S);
            self.target(Place::State(state), content.into(), Fill)
        });
        self.with_details(row(columns).spacing(gap::S).height(Fill).into(), localizer)
    }

    pub(super) fn calendar_view<'a>(
        &'a self,
        tasks: &'a [ProjectTask],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let month = self.month();
        let weeks = weeks(month, localizer.region().first_weekday());
        let header = row![
            text(dates::month(localizer, month)).font(font::UI_SEMIBOLD),
            space::horizontal(),
            small_button(localizer.text("tasks-month-before"), style::link)
                .on_press(Message::Month(Some(-1))),
            small_button(localizer.text("tasks-month-now"), style::link)
                .on_press(Message::Month(None)),
            small_button(localizer.text("tasks-month-after"), style::link)
                .on_press(Message::Month(Some(1))),
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        let names = weeks.first().into_iter().flatten().map(|date| {
            container(
                text(dates::weekday(localizer, *date))
                    .size(font_size::SMALL)
                    .style(style::muted),
            )
            .padding([0.0, gap::S])
            .width(Fill)
            .into()
        });
        let mut grid = column![row(names).spacing(gap::XS)];
        for week in weeks {
            let days = week
                .into_iter()
                .map(|date| self.day(date, month, tasks, localizer));
            grid = grid.push(row(days).spacing(gap::XS).height(Fill));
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
            text(localizer.text("tasks-no-date"))
                .size(font_size::SMALL)
                .style(style::muted),
            scrollable(items).height(Fill),
        ]
        .spacing(gap::XS);
        let undated = self.target(
            Place::Day(None),
            content.into(),
            Length::Fixed(NO_DATE_HEIGHT),
        );
        let main = column![header, grid.spacing(gap::XS).height(Fill), undated].spacing(gap::S);
        self.with_details(main.into(), localizer)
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
        self.target(Place::Day(Some(date)), content.into(), Fill)
    }

    fn day_item<'a>(
        &self,
        task: &'a ProjectTask,
        width: Length,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let done = task.state == TaskState::Done;
        let title = line(task.title.as_str()).size(font_size::SMALL);
        let title = if done || self.board.drags(task.id) {
            title.style(style::muted)
        } else if task.due_date.is_some_and(|date| date < self.today) {
            title.style(style::tone(Tone::Danger))
        } else {
            title
        };
        let item = mouse_area(
            container(title)
                .padding([gap::XXS, gap::XS])
                .width(width)
                .style(style::code_block),
        )
        .on_press(Message::Grab(task.id))
        .interaction(self.board.hand());
        self.with_menu(item.into(), task, localizer)
    }

    fn item<'a>(&'a self, task: &'a ProjectTask, localizer: &Localizer) -> Element<'a, Message> {
        let mut about = Vec::new();
        if task.number > 0 {
            about.push(format!("#{}", task.number));
        }
        let person = self
            .members
            .iter()
            .find(|member| Some(member.id) == task.assignee_id);
        if let Some(person) = person {
            about.push(person.name.clone());
        }
        let mut line = row![
            text(about.join(" · "))
                .size(font_size::SMALL)
                .style(style::muted)
        ]
        .spacing(gap::S);
        if let Some((words, tone)) = due_text(task, self.today, localizer) {
            line = line.push(text(words).size(font_size::SMALL).style(style::tone(tone)));
        }
        let title = text(task.title.as_str());
        let title = if self.board.drags(task.id) {
            title.style(style::muted)
        } else {
            title
        };
        let item = mouse_area(
            container(column![title, line.wrap()].spacing(gap::XXS))
                .padding([gap::XS, gap::S])
                .width(Fill)
                .style(style::card),
        )
        .on_press(Message::Grab(task.id))
        .interaction(self.board.hand());
        self.with_menu(item.into(), task, localizer)
    }

    fn copy(&self) -> Option<Element<'_, Message>> {
        let (id, pointer) = self.board.dragged()?;
        let task = self.task(id)?;
        Some(
            responsive(move |view| {
                let copy = container(line(task.title.as_str()))
                    .padding([gap::XS, gap::S])
                    .width(COPY_WIDTH)
                    .style(style::popup);
                pin(copy).position(copy_position(pointer, view)).into()
            })
            .into(),
        )
    }

    fn target<'a>(
        &self,
        place: Place,
        content: Element<'a, Message>,
        height: Length,
    ) -> Element<'a, Message> {
        let chosen = self.board.dragged().is_some() && self.board.over == Some(place);
        mouse_area(
            container(content)
                .width(Fill)
                .height(height)
                .padding(gap::S)
                .clip(true)
                .style(move |theme: &Theme| {
                    if chosen {
                        landing(theme)
                    } else {
                        style::frame(theme)
                    }
                }),
        )
        .on_enter(Message::Over(place))
        .on_release(Message::Drop(place))
        .into()
    }

    fn with_details<'a>(
        &'a self,
        main: Element<'a, Message>,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut main = mouse_area(main).on_exit(Message::LetGo);
        if self.board.grabbed.is_some() {
            main = main.on_move(Message::Move).on_release(Message::Release);
        }
        // The stack is always here, because a different tree of widgets loses the
        // position of the scrollable lists.
        let main = stack![main].push(self.copy());
        let Some(task) = self.editing.and_then(|id| self.task(id)) else {
            return main.into();
        };
        let title = row![
            text(task.title.as_str())
                .font(font::UI_SEMIBOLD)
                .width(Fill),
            small_button(localizer.text("tasks-close"), style::link)
                .on_press(Message::Edit(task.id)),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let details = column![title, self.details(task, localizer)].spacing(gap::M);
        row![
            container(main).width(Fill),
            container(scrollable(details).height(Fill))
                .width(DETAILS_WIDTH)
                .height(Fill)
                .padding(gap::M)
                .style(style::frame),
        ]
        .spacing(gap::S)
        .into()
    }
}
