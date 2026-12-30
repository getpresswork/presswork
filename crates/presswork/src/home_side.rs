//! The right side of the Home page: the work that waits for the person, and the news.

use std::sync::LazyLock;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{button, column, container, image, row, space, stack};
use iced::{Color, Element, Fill, Padding, border};
use jiff::civil::Date;
use presswork_api::{AssignedTask, AssignedTicket};
use presswork_i18n::dates;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, line_height, radius, size, space as gap};

use crate::app::Message;
use crate::home_view::Action;
use crate::i18n::{FluentArgs, Localizer};
use crate::inbox_panel;
use crate::news::Release;
use crate::release_name;
use crate::your_tasks::{self, Assigned, due_text, first_words};

/// The list keeps the height of this number of rows, so the news never move.
const ROWS: usize = 5;
const ROW_HEIGHT: f32 = 42.0;
const BANNER: f32 = 120.0;
/// The left edge of the picture has this color, so the picture has no visible edge.
const BLUE: Color = Color::from_rgb8(0x38, 0x71, 0xe1);
const PICTURE_WIDTH: f32 = 221.0;
const PICTURE: &[u8] = include_bytes!("../splash/news.png");

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 5] = [
    "home-waiting",
    "home-waiting-all",
    "home-waiting-none",
    "home-waiting-problem",
    "home-news",
];

pub(crate) struct Waiting<'a> {
    /// The work is not there while it loads.
    pub(crate) assigned: Option<&'a Assigned>,
    pub(crate) unread: usize,
    pub(crate) today: Date,
    pub(crate) failed: bool,
}

fn title<'a>(words: String) -> Element<'a, Message> {
    text(words).font(font::UI_SEMIBOLD).into()
}

pub(crate) fn waiting<'a>(localizer: &Localizer, work: &Waiting<'a>) -> Element<'a, Message> {
    let mut rows = Vec::new();
    if work.unread > 0 {
        rows.push(unread_row(localizer, work.unread));
    }
    let (mut tasks, mut tickets): (&[AssignedTask], &[AssignedTicket]) = (&[], &[]);
    if let Some(assigned) = work.assigned {
        (tasks, tickets) = (&assigned.tasks, &assigned.tickets);
    }
    let all = rows.len() + tasks.len() + tickets.len();
    rows.extend(
        tasks
            .iter()
            .map(|assigned| task_row(localizer, assigned, work.today)),
    );
    rows.extend(tickets.iter().map(ticket_row));
    rows.truncate(ROWS);
    let more = (all > ROWS).then(|| {
        button(text(localizer.text("home-waiting-all")).size(font_size::SMALL))
            .padding(0)
            .style(style::link)
            .on_press(Message::Home(Action::ShowWork))
    });
    let list: Element<'a, Message> = if work.failed {
        note(localizer.text("home-waiting-problem"))
    } else if work.assigned.is_none() {
        skeleton(ROWS)
            .lines(2)
            .padding([gap::XS, gap::S])
            .gap(0.0)
            .view()
    } else if rows.is_empty() {
        note(localizer.text("home-waiting-none"))
    } else {
        column(rows).into()
    };
    let head = row![title(localizer.text("home-waiting")), space::horizontal()]
        .push(more)
        .align_y(Vertical::Center)
        .padding(Padding::from([0.0, gap::S]).bottom(gap::XS));
    let list = container(list).height(ROW_HEIGHT * rows_as_height());
    container(column![head, list])
        .padding([gap::M, gap::S])
        .width(Fill)
        .style(style::card)
        .into()
}

fn rows_as_height() -> f32 {
    u16::try_from(ROWS).map_or(0.0, f32::from)
}

fn note<'a>(words: String) -> Element<'a, Message> {
    container(text(words).style(style::muted))
        .center(Fill)
        .into()
}

fn entry<'a>(
    shape: Icon,
    words: Element<'a, Message>,
    detail: Element<'a, Message>,
    message: Message,
) -> Element<'a, Message> {
    button(
        row![
            icon(shape).size(size::ICON).style(style::muted),
            column![words, detail].width(Fill)
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center),
    )
    .width(Fill)
    .height(ROW_HEIGHT)
    .padding([gap::XS, gap::S])
    .style(style::list_item(false))
    .on_press(message)
    .into()
}

fn unread_row<'a>(localizer: &Localizer, unread: usize) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("count", unread);
    entry(
        Icon::Inbox,
        text(localizer.format("home-unread", &args)).into(),
        text(localizer.text("inbox-title"))
            .size(font_size::SMALL)
            .style(style::muted)
            .into(),
        Message::Inbox(inbox_panel::Message::Toggle),
    )
}

fn task_row<'a>(
    localizer: &Localizer,
    assigned: &'a AssignedTask,
    today: Date,
) -> Element<'a, Message> {
    let mut detail = row![
        line(&assigned.project_name)
            .size(font_size::SMALL)
            .style(style::muted)
    ]
    .spacing(gap::S);
    if let Some((words, tone)) = due_text(&assigned.task, today, localizer) {
        detail = detail.push(text(words).size(font_size::SMALL).style(due_style(tone)));
    }
    entry(
        Icon::Circle,
        line(&assigned.task.title).into(),
        detail.into(),
        Message::YourTasks(your_tasks::Message::Open(assigned.task.id)),
    )
}

/// A date in the future is not a warning, so it has the color of the other details.
pub(crate) fn due_style(tone: Tone) -> impl Fn(&iced::Theme) -> iced::widget::text::Style {
    move |theme| {
        if tone == Tone::Neutral {
            style::muted(theme)
        } else {
            style::tone(tone)(theme)
        }
    }
}

fn ticket_row(assigned: &AssignedTicket) -> Element<'_, Message> {
    entry(
        Icon::MessageSquareText,
        line(first_words(&assigned.ticket)).into(),
        line(&assigned.project_name)
            .size(font_size::SMALL)
            .style(style::muted)
            .into(),
        Message::YourTasks(your_tasks::Message::OpenTicket(assigned.ticket.id)),
    )
}

pub(crate) fn news<'a>(
    localizer: &Localizer,
    releases: &'static [Release],
    shown: usize,
    today: Date,
) -> Option<Element<'a, Message>> {
    let release = releases.get(shown).or(releases.first())?;
    let items = release.news.iter().map(|news| {
        column![
            text(&news.title).font(font::UI_SEMIBOLD),
            text(&news.text).style(style::muted)
        ]
        .spacing(gap::XXS)
        .into()
    });
    let others = releases
        .iter()
        .enumerate()
        .filter(|(_, other)| other.version != release.version)
        .map(|(index, other)| {
            button(
                row![
                    text(release_name::number(localizer, &other.version)).width(Fill),
                    text(dates::day(localizer, other.date, today))
                        .size(font_size::SMALL)
                        .style(style::muted),
                    icon(Icon::ChevronRight)
                        .size(size::ICON_SMALL)
                        .style(style::muted)
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            )
            .width(Fill)
            .padding([gap::XS, gap::S])
            .style(style::list_item(false))
            .on_press(Message::Home(Action::ShowRelease(index)))
            .into()
        });
    let content = column![
        banner(localizer, release, today),
        column(items).spacing(gap::M).padding(gap::L),
        column(others).padding(Padding::from([0.0, gap::S]).bottom(gap::S))
    ];
    Some(
        container(content)
            .padding(1)
            .width(Fill)
            .style(style::card)
            .into(),
    )
}

fn banner<'a>(localizer: &Localizer, release: &Release, today: Date) -> Element<'a, Message> {
    static HANDLE: LazyLock<image::Handle> = LazyLock::new(|| image::Handle::from_bytes(PICTURE));

    let corner = radius::MEDIUM - 1.0;
    let picture = image(HANDLE.clone())
        .width(PICTURE_WIDTH)
        .height(BANNER)
        .border_radius(border::top_right(corner));
    let white = |amount| {
        move |_: &iced::Theme| iced::widget::text::Style {
            color: Some(Color {
                a: amount,
                ..Color::WHITE
            }),
        }
    };
    let words = column![
        text(localizer.text("home-news"))
            .size(font_size::SMALL)
            .style(white(0.9)),
        space::vertical(),
        text(release_name::number(localizer, &release.version))
            .font(font::UI_SEMIBOLD)
            .size(font_size::TITLE)
            .line_height(line_height::TITLE)
            .style(white(1.0)),
        text(dates::day(localizer, release.date, today))
            .size(font_size::SMALL)
            .style(white(0.9)),
    ];
    let ground = container(picture)
        .align_right(Fill)
        .style(move |_| container::Style {
            background: Some(BLUE.into()),
            border: border::rounded(border::top(corner)),
            ..container::Style::default()
        });
    stack![
        ground,
        container(words)
            .padding([gap::M, gap::L])
            .height(BANNER)
            .align_x(Horizontal::Left)
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use iced_test::{Simulator, simulator};
    use jiff::Timestamp;
    use jiff::civil::date;
    use presswork_api::{Task, TaskState};
    use presswork_i18n::Language;
    use uuid::Uuid;

    use super::*;
    use crate::news::releases;
    use crate::testing::waits;

    const TODAY: Date = date(2026, 12, 30);

    fn task(number: u128, title: &str, due_date: Option<Date>) -> AssignedTask {
        AssignedTask {
            organization_id: Uuid::from_u128(1),
            organization_name: "Field Press".to_owned(),
            project_name: "Field Notes".to_owned(),
            task: Task {
                id: Uuid::from_u128(number),
                project_id: Uuid::from_u128(2),
                title: title.to_owned(),
                description: String::new(),
                state: TaskState::ToDo,
                assignee_id: None,
                due_date,
                created_by: None,
                created_at: Timestamp::UNIX_EPOCH,
                updated_at: Timestamp::UNIX_EPOCH,
                number: 0,
                comment_count: 0,
                checklist: None,
            },
        }
    }

    fn shown(assigned: Option<&Assigned>, unread: usize, failed: bool) -> Element<'_, Message> {
        let work = Waiting {
            assigned,
            unread,
            today: TODAY,
            failed,
        };
        waiting(&Localizer::english(), &work)
    }

    fn messages(ui: Simulator<'_, Message>) -> Vec<Message> {
        ui.into_messages().collect()
    }

    fn height(element: Element<'_, Message>) -> f32 {
        let mut ui = simulator(container(element).id("card"));
        ui.find(iced_test::selector::id("card"))
            .unwrap()
            .bounds()
            .height
    }

    #[test]
    fn each_text_of_the_side_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_click_on_a_task_opens_it_and_its_date_shows() {
        let assigned = Assigned {
            tasks: vec![task(5, "Proof the cover", Some(date(2026, 12, 28)))],
            ..Assigned::default()
        };
        let mut ui = simulator(shown(Some(&assigned), 0, false));

        assert!(ui.find("Field Notes").is_ok());
        assert!(ui.find("Late · 28 December").is_ok());
        ui.click("Proof the cover").unwrap();

        assert!(matches!(
            messages(ui).as_slice(),
            [Message::YourTasks(your_tasks::Message::Open(id))] if *id == Uuid::from_u128(5)
        ));
    }

    #[test]
    fn the_unread_messages_are_first_and_open_the_inbox() {
        let assigned = Assigned::default();
        let mut ui = simulator(shown(Some(&assigned), 3, false));

        ui.click("3 unread messages").unwrap();

        assert!(matches!(
            messages(ui).as_slice(),
            [Message::Inbox(inbox_panel::Message::Toggle)]
        ));
    }

    #[test]
    fn more_work_than_the_rows_has_a_way_to_all_of_it() {
        let tasks = (0..7)
            .map(|number| task(number, &format!("Task {number}"), None))
            .collect();
        let assigned = Assigned {
            tasks,
            ..Assigned::default()
        };
        let mut ui = simulator(shown(Some(&assigned), 0, false));

        assert!(ui.find("Task 4").is_ok());
        assert!(ui.find("Task 5").is_err());
        ui.click("Show all").unwrap();

        assert!(matches!(
            messages(ui).as_slice(),
            [Message::Home(Action::ShowWork)]
        ));
    }

    #[test]
    fn the_news_do_not_move_when_the_work_loads() {
        let some = Assigned {
            tasks: vec![task(5, "Proof the cover", None)],
            ..Assigned::default()
        };
        let none = Assigned::default();

        assert!(waits(shown(None, 0, false)));
        let loads = height(shown(None, 0, false));
        for card in [
            shown(Some(&some), 0, false),
            shown(Some(&none), 0, false),
            shown(None, 0, true),
        ] {
            assert!((height(card) - loads).abs() < 0.5);
        }
    }

    #[test]
    fn the_newest_news_show_and_a_click_shows_an_older_version() {
        let releases = releases(Language::English);
        let localizer = Localizer::english();
        let view = |index| news(&localizer, releases, index, TODAY).unwrap();
        let mut ui = simulator(view(0));

        assert!(ui.find(releases[0].news[0].title.as_str()).is_ok());
        assert!(ui.find(releases[1].news[0].title.as_str()).is_err());
        ui.click(release_name::number(&localizer, &releases[1].version))
            .unwrap();

        assert!(matches!(
            messages(ui).as_slice(),
            [Message::Home(Action::ShowRelease(1))]
        ));
        let mut ui = simulator(view(1));
        assert!(ui.find(releases[1].news[0].title.as_str()).is_ok());
    }
}
