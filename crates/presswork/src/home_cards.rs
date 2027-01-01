//! The two cards at the top of the Home page: the work that waits for the person, and the news.

use std::sync::LazyLock;

use iced::Length::FillPortion;
use iced::alignment::Vertical;
use iced::widget::{button, column, container, image, row, space, stack};
use iced::{Color, Element, Fill, Padding, border};
use jiff::civil::Date;
use presswork_api::TaskState;
use presswork_api::{AssignedTask, AssignedTicket};
use presswork_i18n::dates;
use presswork_ui::control::WithKeys;
use presswork_ui::dialog::{Dialog, Width};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::{line, width_of};
use presswork_ui::skeleton::Mark;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{scrollable, text};
use presswork_ui::{avatar, font, font_size, line_height, radius, size, space as gap, widget};

use crate::app::Message;
use crate::home_view::Action;
use crate::i18n::{FluentArgs, Localizer};
use crate::inbox_panel;
use crate::news::Release;
use crate::release_name;
use crate::task_row::{done_id, with_check};
use crate::your_tasks::{self, Assigned, due_text, first_words};

/// The two cards have the same height, with this number of rows in each.
const ROWS: usize = 5;
const HEIGHT: f32 = 220.0;
const ROW_HEIGHT: f32 = 34.0;
const NEWS_ROW: f32 = 26.0;
const DUE_WIDTH: f32 = 130.0;
const BANNER: f32 = 72.0;
/// The left edge of the picture has this color, so the picture has no visible edge.
const BLUE: Color = Color::from_rgb8(0x38, 0x71, 0xe1);
const PICTURE_WIDTH: f32 = 221.0;
const PICTURE: &[u8] = include_bytes!("../splash/news.png");
const NEWS_HEIGHT: f32 = 320.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 7] = [
    "home-waiting",
    "home-waiting-all",
    "home-waiting-none",
    "home-waiting-problem",
    "home-news",
    "home-news-close",
    "home-news-in",
];

pub(crate) struct Waiting<'a> {
    /// The work is not there while it loads.
    pub(crate) assigned: Option<&'a Assigned>,
    pub(crate) unread: usize,
    pub(crate) today: Date,
    pub(crate) failed: bool,
}

pub(crate) fn waiting<'a>(localizer: &Localizer, work: &Waiting<'a>) -> Element<'a, Message> {
    let list: Element<'a, Message> = match work.assigned {
        _ if work.failed => note(localizer.text("home-waiting-problem")),
        None => skeleton(ROWS)
            .mark(Mark::CheckBox)
            .padding([(ROW_HEIGHT - size::CHECK_BOX) / 2.0, gap::S])
            .gap(0.0)
            .view(),
        Some(assigned) => {
            let unread = (work.unread > 0).then(|| unread_row(localizer, work.unread));
            let dates: Vec<_> = assigned
                .tasks
                .iter()
                .take(ROWS)
                .map(|assigned| due_text(&assigned.task, work.today, localizer))
                .collect();
            let width = dates
                .iter()
                .flatten()
                .map(|(words, _)| width_of(words, font_size::SMALL, font::UI).ceil())
                .fold(DUE_WIDTH, f32::max);
            let tasks = assigned
                .tasks
                .iter()
                .zip(dates)
                .map(|(assigned, due)| task_row(assigned, due, width));
            let tickets = assigned
                .tickets
                .iter()
                .map(|assigned| ticket_row(assigned, width));
            let rows: Vec<_> = unread
                .into_iter()
                .chain(tasks)
                .chain(tickets)
                .take(ROWS)
                .collect();
            if rows.is_empty() {
                note(localizer.text("home-waiting-none"))
            } else {
                column(rows).into()
            }
        }
    };
    let all = button(text(localizer.text("home-waiting-all")).size(font_size::SMALL))
        .padding(0)
        .style(style::link)
        .on_press(Message::Home(Action::ShowWork));
    let head = row![
        widget::title(localizer.text("home-waiting")),
        space::horizontal(),
        all
    ]
    .align_y(Vertical::Center)
    .padding(Padding::from([0.0, gap::S]).bottom(gap::XS));
    container(column![head, list])
        .padding(Padding::from([gap::M, gap::S]).bottom(gap::S))
        .width(Fill)
        .height(HEIGHT)
        .style(style::card)
        .into()
}

fn note<'a>(words: String) -> Element<'a, Message> {
    container(text(words).style(style::muted))
        .center(Fill)
        .into()
}

/// The last columns of a row. The column of the dates has the width of the longest date, so
/// no date is cut in a language with long dates.
struct Details<'a> {
    book: &'a str,
    due: Option<(String, Tone)>,
    due_width: f32,
}

/// One line: what waits, its book, and its date. Without an icon, a check box takes its place.
fn entry<'a>(
    shape: Option<Icon>,
    words: Element<'a, Message>,
    details: Option<Details<'a>>,
    message: Message,
) -> Element<'a, Message> {
    let shape = shape.map(|shape| icon(shape).size(size::ICON).style(style::muted));
    let shape = container(row![].push(shape)).center_x(size::CHECK_BOX);
    let mut content = row![shape, container(words).width(FillPortion(5))]
        .height(Fill)
        .spacing(gap::S)
        .align_y(Vertical::Center);
    if let Some(details) = details {
        let book = row![
            avatar::book(details.book),
            line(details.book).size(font_size::SMALL).width(Fill)
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let due = details
            .due
            .map(|(words, tone)| line(words).size(font_size::SMALL).style(due_style(tone)));
        content = content
            .push(container(book).width(FillPortion(2)))
            .push(container(row![].push(due)).align_right(details.due_width));
    }
    button(content)
        .width(Fill)
        .height(ROW_HEIGHT)
        .padding([0.0, gap::S])
        .style(style::list_item(false))
        .on_press(message)
        .into()
}

fn unread_row<'a>(localizer: &Localizer, unread: usize) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("count", unread);
    entry(
        Some(Icon::Inbox),
        text(localizer.format("home-unread", &args)).into(),
        None,
        Message::Inbox(inbox_panel::Message::Toggle),
    )
}

fn task_row(
    assigned: &AssignedTask,
    due: Option<(String, Tone)>,
    due_width: f32,
) -> Element<'_, Message> {
    let details = Details {
        book: &assigned.project_name,
        due,
        due_width,
    };
    let task = &assigned.task;
    let is_done = task.state == TaskState::Done;
    let title = line(&task.title);
    let title = if is_done {
        title.style(style::muted)
    } else {
        title
    };
    let open = Message::YourTasks(your_tasks::Message::Open(task.id));
    with_check(
        entry(None, title.into(), Some(details), open),
        done_id(task.id),
        is_done,
        Message::YourTasks(your_tasks::Message::Toggle(task.id)),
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

fn ticket_row(assigned: &AssignedTicket, due_width: f32) -> Element<'_, Message> {
    let details = Details {
        book: &assigned.project_name,
        due: None,
        due_width,
    };
    entry(
        Some(Icon::MessageSquareText),
        line(first_words(&assigned.ticket)).into(),
        Some(details),
        Message::YourTasks(your_tasks::Message::OpenTicket(assigned.ticket.id)),
    )
}

/// The news of the newest version. A click shows them in full.
pub(crate) fn news<'a>(
    localizer: &Localizer,
    releases: &'static [Release],
    today: Date,
) -> Option<Element<'a, Message>> {
    let release = releases.first()?;
    let titles = release.news.iter().take(ROWS).map(|news| {
        container(line(news.title.as_str()))
            .center_y(NEWS_ROW)
            .into()
    });
    let content = column![
        banner(localizer, release, today),
        column(titles).padding([gap::S, gap::L])
    ];
    Some(
        button(content)
            .padding(1)
            .width(Fill)
            .height(HEIGHT)
            .style(style::card_button)
            .on_press(Message::Home(Action::ShowNews))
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
    let mut args = FluentArgs::new();
    args.set("version", release_name::number(localizer, &release.version));
    let words = column![
        text(localizer.format("home-news-in", &args))
            .font(font::UI_SEMIBOLD)
            .size(font_size::LARGE)
            .line_height(line_height::LARGE)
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
        container(words).padding([0.0, gap::L]).center_y(BANNER)
    ]
    .into()
}

/// The news of each version: the versions on the left, and the date and the news of one of them.
pub(crate) fn news_dialog<'a>(
    localizer: &Localizer,
    releases: &'static [Release],
    shown: usize,
    today: Date,
) -> Element<'a, Message> {
    let versions = releases.iter().enumerate().map(|(index, release)| {
        button(text(release_name::number(localizer, &release.version)))
            .width(Fill)
            .padding([gap::XS, gap::S])
            .style(style::list_item(index == shown))
            .on_press(Message::Home(Action::ShowRelease(index)))
            .with_keys()
    });
    let news = releases.get(shown).into_iter().flat_map(|release| {
        let date = widget::note(dates::day(localizer, release.date, today)).into();
        std::iter::once(date).chain(release.news.iter().map(|news| {
            column![
                text(&news.title).font(font::UI_SEMIBOLD),
                text(&news.text).style(style::muted)
            ]
            .spacing(gap::XXS)
            .into()
        }))
    });
    let versions = scrollable(column(versions)).height(NEWS_HEIGHT);
    let news = scrollable(column(news).spacing(gap::M).width(Fill)).height(NEWS_HEIGHT);
    Dialog::new(localizer.text("home-news"), Width::Wide)
        .list_and_content(versions, news)
        .leave(
            localizer.text("home-news-close"),
            Message::Home(Action::CloseNews),
        )
        .view()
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
    fn each_text_of_the_cards_is_in_the_english_messages() {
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
        assert!(ui.find("Late · December 28").is_ok());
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
    fn a_click_on_the_news_shows_them_in_full() {
        let releases = releases(Language::English);
        let mut ui = simulator(news(&Localizer::english(), releases, TODAY).unwrap());

        assert!(ui.find(releases[0].news[0].text.as_str()).is_err());
        ui.click(releases[0].news[0].title.as_str()).unwrap();

        assert!(matches!(
            messages(ui).as_slice(),
            [Message::Home(Action::ShowNews)]
        ));
    }

    #[test]
    fn the_text_of_a_row_is_in_its_middle() {
        let assigned = Assigned {
            tasks: vec![task(1, "Proof the cover", None)],
            ..Assigned::default()
        };
        let mut ui = simulator(shown(Some(&assigned), 0, false));
        let head = ui.find("For you").unwrap().bounds();

        let text = ui.find("Proof the cover").unwrap().bounds();

        let top = head.y + head.height + gap::XS;
        assert!((text.center_y() - top - ROW_HEIGHT / 2.0).abs() < 1.0);
    }

    #[test]
    fn the_work_and_the_news_have_one_height() {
        let releases = releases(Language::English);
        let assigned = Assigned::default();

        let news = height(news(&Localizer::english(), releases, TODAY).unwrap());

        assert!((height(shown(Some(&assigned), 0, false)) - news).abs() < 0.5);
    }

    #[test]
    fn the_page_does_not_move_when_the_work_loads() {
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
    fn the_dialog_shows_the_news_of_one_version_and_a_click_shows_a_different_one() {
        let releases = releases(Language::English);
        let localizer = Localizer::english();
        let view = |index| news_dialog(&localizer, releases, index, TODAY);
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

    #[test]
    fn each_version_has_one_line_in_the_list() {
        for localizer in [Localizer::english(), Localizer::spanish()] {
            let releases = releases(localizer.language());
            let mut ui = simulator(news_dialog(&localizer, releases, 0, TODAY));
            let tops: Vec<f32> = releases
                .iter()
                .map(|release| {
                    let number = release_name::number(&localizer, &release.version);
                    ui.find(number).unwrap().bounds().y
                })
                .collect();

            let steps: Vec<f32> = tops.windows(2).map(|pair| pair[1] - pair[0]).collect();
            assert!(
                steps.iter().all(|step| (step - size::ROW).abs() < 0.01),
                "{steps:?}"
            );
        }
    }
}
