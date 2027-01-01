//! The columns that all lists of tasks and tickets share.

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Container, button, column, container, row, stack};
use iced::{Element, Fill, padding};
use presswork_ui::avatar::{avatar, book};
use presswork_ui::cells::Cells;
use presswork_ui::icon::Icon;
use presswork_ui::line::{line, width_of};
use presswork_ui::status::with_symbol;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, note, text};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

/// The left padding of a row with a check box.
pub(crate) const CHECK_PLACE: f32 = gap::S + size::CHECK_BOX + gap::S;
const FACTS: f32 = 150.0;
const STATE: f32 = 96.0;
const NUMBER: f32 = 40.0;
const OWNER: f32 = 160.0;
/// The widest usual date in English. The dates of some languages are wider.
const LAST: f32 = 148.0;

/// Who or what a row belongs to. Its mark has the same color in all places.
pub(crate) enum Owner<'a> {
    Person(Uuid, &'a str),
    Book { name: &'a str, words: String },
}

impl<'a> Owner<'a> {
    /// The name of the organization shows only if the list has more than one.
    pub(crate) fn book(name: &'a str, organization: Option<&str>) -> Self {
        let words = organization.map_or_else(
            || name.to_owned(),
            |organization| format!("{organization} · {name}"),
        );
        Self::Book { name, words }
    }

    fn view<M: 'a>(self) -> Element<'a, M> {
        let (mark, words) = match self {
            Self::Person(id, name) => (avatar(name, Some(id.as_u128())), line(name)),
            Self::Book { name, words } => (book(name), line(words)),
        };
        row![mark, words.size(font_size::SMALL).width(Fill)]
            .spacing(gap::S)
            .align_y(Vertical::Center)
            .into()
    }
}

#[derive(Default)]
pub(crate) struct TaskRow<'a> {
    pub(crate) id: Uuid,
    pub(crate) title: &'a str,
    /// The comments and the items of the checklist.
    pub(crate) facts: Vec<String>,
    /// Only a state that is not the usual one of the list.
    pub(crate) state: Option<String>,
    pub(crate) number: i64,
    pub(crate) owner: Option<Owner<'a>>,
    /// The date of a task, or the file of a ticket.
    pub(crate) last: Option<(String, Tone)>,
    pub(crate) is_done: bool,
    pub(crate) is_selected: bool,
}

/// The name of the check box of a task.
pub(crate) fn done_id(task: Uuid) -> String {
    format!("task-done-{task}")
}

/// The width of the last column for these words.
pub(crate) fn last_width(words: impl IntoIterator<Item = String>) -> f32 {
    words
        .into_iter()
        .map(|words| width_of(&words, font_size::SMALL, font::UI).ceil())
        .fold(LAST, f32::max)
}

impl<'a> TaskRow<'a> {
    /// The check box completes the task. A click on each other part of the row opens it.
    pub(crate) fn view<M: Clone + 'a>(self, last_width: f32, toggle: M, open: M) -> Element<'a, M> {
        let title = text(self.title);
        let title = if self.is_done {
            title.style(style::muted)
        } else {
            title
        };
        let facts = (!self.facts.is_empty()).then(|| note(self.facts.join("  ")));
        let state = self
            .state
            .map(|words| with_symbol(Icon::CircleDot, Tone::Info, words));
        let number = (self.number > 0).then(|| note(format!("#{}", self.number)));
        let last = self.last.map(|(words, tone)| {
            line(words)
                .size(font_size::SMALL)
                .font(font::UI)
                .style(style::tone(tone))
        });
        let at_the_end = |part| container(part).width(Fill).align_x(Horizontal::Right);
        let cells = Cells::new(title)
            .cell(FACTS, 0, at_the_end(column![].push(facts)))
            .cell(STATE, 1, column![].push(state))
            .cell(NUMBER, 2, column![].push(number))
            .cell(OWNER, 3, column![].push(self.owner.map(Owner::view)))
            .cell(last_width, 4, at_the_end(column![].push(last)));
        let row = button(container(cells).center_y(size::AVATAR))
            .padding(padding::all(gap::XS).left(CHECK_PLACE).right(gap::S))
            .width(Fill)
            .style(style::list_item(self.is_selected))
            .on_press(open);
        with_check(row, done_id(self.id), self.is_done, toggle)
    }
}

/// Puts a check box on a row that leaves [`CHECK_PLACE`] free for it. The highlight of the row
/// then covers the check box too.
pub(crate) fn with_check<'a, M: Clone + 'a>(
    row: impl Into<Element<'a, M>>,
    id: String,
    is_done: bool,
    toggle: M,
) -> Element<'a, M> {
    let mark = check_mark(id, is_done, toggle).center_y(Fill);
    stack![row.into(), mark].into()
}

/// The same for a row with more than one line. The check box is next to the first line.
pub(crate) fn with_check_at_top<'a, M: Clone + 'a>(
    row: impl Into<Element<'a, M>>,
    id: String,
    is_done: bool,
    toggle: M,
) -> Element<'a, M> {
    let mark = check_mark(id, is_done, toggle).padding(padding::left(gap::S).top(gap::XS));
    stack![row.into(), mark].into()
}

fn check_mark<'a, M: Clone + 'a>(id: String, is_done: bool, toggle: M) -> Container<'a, M> {
    let mark = checkbox(is_done).on_toggle(move |_| toggle.clone());
    container(container(mark).id(id)).padding(padding::left(gap::S))
}
