use std::borrow::Cow;
use std::path::PathBuf;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Button, Column, button, column, container, responsive, row, space, tooltip};
use iced::{Element, Fill};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use presswork_api::{BookStatus, Stage};
use presswork_i18n::{dates, fold};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::scrollable;
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, size, space as gap};

use crate::app::Message;
use crate::books::stage_id;
use crate::chrome;
use crate::files::folder_text;
use crate::home_side::{self, Waiting, due_style};
use crate::i18n::{FluentArgs, Localizer};
use crate::menu;
use crate::news;
use crate::recent::RecentProject;
use crate::right_click;
use crate::server_dialog::{self, Problem, Shelf, Shelves, problem_text};
use crate::your_tasks::due_date_text;

/// The page has two columns from this width.
const TWO_COLUMNS: f32 = 1080.0;
const WIDTH: f32 = 1240.0;
const NARROW_WIDTH: f32 = 880.0;
const SIDE_WIDTH: f32 = 340.0;
/// With a server, only this number of projects of the computer show at first.
const FEW: usize = 4;
const STAGE_WIDTH: f32 = 120.0;
const WORK_WIDTH: f32 = 108.0;
const NEXT_WIDTH: f32 = 160.0;
const TRACK: f32 = 4.0;
const TRACK_ROW: f32 = 16.0;
const TILE: f32 = 28.0;
const TILE_TONES: [Tone; 5] = [
    Tone::Accent,
    Tone::Success,
    Tone::Warning,
    Tone::Danger,
    Tone::Info,
];

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 14] = [
    "home-no-changes",
    "home-no-tasks",
    "home-open-folder",
    "home-new-project",
    "home-connect",
    "home-scratchpad",
    "home-search",
    "home-no-match",
    "home-on-computer",
    "home-no-recent",
    "home-missing",
    "home-remove",
    "server-no-projects",
    "server-no-projects-admin",
];

#[derive(Debug, Clone)]
pub(crate) enum Action {
    Search(String),
    Forget(PathBuf),
    ShowFolder(PathBuf),
    CopyPath(PathBuf),
    ShowAll,
    ShowWork,
    ShowRelease(usize),
    Books(Result<Vec<BookStatus>, Problem>),
}

/// The parts of the page that a person or the server changes.
#[derive(Debug, Default)]
pub(crate) struct State {
    pub(crate) search: String,
    /// A person asked for all projects of this computer.
    pub(crate) shows_all: bool,
    /// The version whose news show.
    pub(crate) release: usize,
    pub(crate) books: Option<Result<Vec<BookStatus>, Problem>>,
}

pub(crate) struct Server<'a> {
    pub(crate) host: &'a str,
    pub(crate) shelves: Shelves<'a>,
    pub(crate) problem: Option<&'a Problem>,
    pub(crate) administrator: bool,
    pub(crate) work: Waiting<'a>,
}

pub(crate) struct Home<'a> {
    pub(crate) recent: &'a [RecentProject],
    pub(crate) server: Option<Server<'a>>,
    pub(crate) state: &'a State,
    pub(crate) today: Date,
}

pub(crate) fn view<'a>(localizer: &'a Localizer, home: Home<'a>) -> Element<'a, Message> {
    responsive(move |area| page(localizer, &home, area.width)).into()
}

fn page<'a>(localizer: &'a Localizer, home: &Home<'a>, width: f32) -> Element<'a, Message> {
    let is_wide = width >= TWO_COLUMNS;
    let side = column![]
        .push(
            home.server
                .as_ref()
                .map(|server| home_side::waiting(localizer, &server.work)),
        )
        .push(home_side::news(
            localizer,
            news::releases(localizer.language()),
            home.state.release,
            home.today,
        ))
        .spacing(gap::L);
    let projects = column![header(localizer, home), projects(localizer, home)].spacing(gap::L);
    let content: Element<'a, Message> = if is_wide {
        row![projects.width(Fill), side.width(SIDE_WIDTH)]
            .spacing(gap::XL)
            .into()
    } else {
        column![projects, side].spacing(gap::XL).into()
    };
    let content = container(content).max_width(if is_wide { WIDTH } else { NARROW_WIDTH });
    scrollable(
        container(content)
            .padding(gap::XL)
            .width(Fill)
            .align_x(Horizontal::Center),
    )
    .height(Fill)
    .into()
}

/// The projects of this computer come first. Their number is known at once, so the books of
/// the server do not move while they load.
fn projects<'a>(localizer: &'a Localizer, home: &Home<'a>) -> Element<'a, Message> {
    let words = fold(home.state.search.trim());
    let recent: Vec<(usize, &'a RecentProject)> = home
        .recent
        .iter()
        .enumerate()
        .filter(|(_, project)| {
            matches(&project.name, &words) || matches(&project.folder.display().to_string(), &words)
        })
        .collect();
    let mut found = recent.len();
    let mut list = column![].spacing(gap::L);
    if words.is_empty() || !recent.is_empty() {
        let mut group = group(localizer.text("home-on-computer"));
        if home.recent.is_empty() {
            group = group.push(note(localizer.text("home-no-recent")));
        }
        let is_long = home.server.is_some() && words.is_empty() && recent.len() > FEW + 1;
        let shown = if is_long && !home.state.shows_all {
            FEW
        } else {
            recent.len()
        };
        let all = recent.len();
        for (index, project) in recent.into_iter().take(shown) {
            group = group.push(recent_row(localizer, index, project));
        }
        if shown < all {
            group = group.push(show_all(localizer, all));
        }
        list = list.push(group);
    }
    if let Some(server) = &home.server {
        let books = home.state.books.as_ref();
        let (groups, count) = server_groups(localizer, server, books, home.today, &words);
        found += count;
        list = list.extend(groups);
    }
    if found == 0 && !words.is_empty() {
        list = list.push(note(localizer.text("home-no-match")));
    }
    list.into()
}

fn show_all<'a>(localizer: &Localizer, count: usize) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("count", count);
    button(text(localizer.format("home-show-all", &args)).size(font_size::SMALL))
        .width(Fill)
        .padding([gap::XS, gap::S])
        .style(style::list_item(false))
        .on_press(Message::Home(Action::ShowAll))
        .into()
}

fn matches(text: &str, words: &str) -> bool {
    fold(text).contains(words)
}

fn header<'a>(localizer: &Localizer, home: &Home<'a>) -> Element<'a, Message> {
    let search = text_input(&localizer.text("home-search"), &home.state.search)
        .on_input(|words| Message::Home(Action::Search(words)))
        .padding([gap::XS + gap::XXS, gap::S])
        .style(style::field);
    let connect = home.server.is_none().then(|| {
        action(
            localizer,
            Icon::Server,
            "home-connect",
            Message::MenuItem(menu::Item::Connect),
        )
    });
    let is_first = home.recent.is_empty() && home.server.is_none();
    let new_project = action(
        localizer,
        Icon::FolderPlus,
        "home-new-project",
        Message::MenuItem(menu::Item::NewProject),
    );
    let buttons = row![
        new_project.style(if is_first {
            style::primary
        } else {
            style::secondary
        }),
        action(
            localizer,
            Icon::FolderOpen,
            "home-open-folder",
            Message::MenuItem(menu::Item::OpenFolder)
        ),
    ]
    .push(connect)
    .push(action(
        localizer,
        Icon::NotebookPen,
        "home-scratchpad",
        Message::OpenScratchpad,
    ))
    .spacing(gap::S);
    row![]
        .push((!is_first).then_some(search))
        .push(buttons)
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
}

fn action<'a>(
    localizer: &Localizer,
    shape: Icon,
    text_id: &str,
    message: Message,
) -> Button<'a, Message> {
    button(
        row![
            icon(shape).size(size::ICON_SMALL),
            text(localizer.text(text_id)).wrapping(iced::widget::text::Wrapping::None)
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center),
    )
    .padding([gap::XS + gap::XXS, gap::S])
    .style(style::secondary)
    .on_press(message)
}

fn group<'a>(words: String) -> Column<'a, Message> {
    column![
        container(
            text(words)
                .font(font::UI_SEMIBOLD)
                .size(font_size::SMALL)
                .style(style::muted)
        )
        .padding([0.0, gap::S])
    ]
    .spacing(gap::XXS)
}

fn note<'a>(words: String) -> Element<'a, Message> {
    container(text(words).style(style::muted))
        .padding([gap::XS, gap::S])
        .into()
}

fn problem_note<'a>(localizer: &Localizer, problem: &Problem) -> Element<'a, Message> {
    container(text(problem_text(problem, localizer)).style(style::tone(Tone::Danger)))
        .padding([gap::XS, gap::S])
        .into()
}

fn server_groups<'a>(
    localizer: &Localizer,
    server: &Server<'a>,
    books: Option<&'a Result<Vec<BookStatus>, Problem>>,
    today: Date,
    words: &str,
) -> (Vec<Element<'a, Message>>, usize) {
    let shelves = match &server.shelves {
        Shelves::Loading => {
            let rows = skeleton(2)
                .lines(2)
                .padding([gap::XS, gap::S])
                .gap(gap::XXS);
            let waiting = group(server.host.to_owned()).push(rows.view());
            return (vec![waiting.into()], 0);
        }
        Shelves::Failed(problem) => {
            let failed = group(server.host.to_owned()).push(problem_note(localizer, problem));
            return (vec![failed.into()], 0);
        }
        Shelves::Loaded([]) => {
            let id = if server.administrator {
                "server-no-projects-admin"
            } else {
                "server-no-projects"
            };
            let empty = group(server.host.to_owned()).push(note(localizer.text(id)));
            return (vec![empty.into()], 0);
        }
        Shelves::Loaded(shelves) => *shelves,
    };
    let mut groups: Vec<(&'a str, Column<'a, Message>)> = Vec::new();
    let mut found = 0;
    for shelf in shelves {
        if !matches(&shelf.project.name, words) && !matches(&shelf.organization, words) {
            continue;
        }
        found += 1;
        let status = match books {
            None => Status::Loads,
            Some(Err(_)) => Status::Unknown,
            Some(Ok(books)) => books
                .iter()
                .find(|book| book.project_id == shelf.project.id)
                .map_or(Status::Unknown, Status::Known),
        };
        let shown = server_row(localizer, shelf, &status, today);
        if let Some(index) = groups
            .iter()
            .position(|(name, _)| *name == shelf.organization)
        {
            let (name, known) = groups.remove(index);
            groups.insert(index, (name, known.push(shown)));
        } else {
            let mut args = FluentArgs::new();
            args.set("organization", shelf.organization.clone());
            args.set("server", server.host.to_owned());
            let title = localizer.format("home-on-server", &args);
            groups.push((shelf.organization.as_str(), group(title).push(shown)));
        }
    }
    let problem = server
        .problem
        .map(|problem| problem_note(localizer, problem));
    let groups = groups
        .into_iter()
        .map(|(_, group)| group.into())
        .chain(problem)
        .collect();
    (groups, found)
}

fn tile<'a>(name: &str) -> Element<'a, Message> {
    let letters: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().find(|letter| letter.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    let number: usize = name.bytes().map(usize::from).sum();
    container(text(letters).font(font::UI_SEMIBOLD).size(font_size::SMALL))
        .center(TILE)
        .style(style::badge(TILE_TONES[number % TILE_TONES.len()]))
        .into()
}

enum Status<'a> {
    Loads,
    Known(&'a BookStatus),
    /// An older server has no list of the books.
    Unknown,
}

fn server_row<'a>(
    localizer: &Localizer,
    shelf: &'a Shelf,
    status: &Status<'a>,
    today: Date,
) -> Element<'a, Message> {
    let detail = match status {
        Status::Known(book) => changed_text(localizer, book),
        Status::Loads | Status::Unknown => {
            let mut args = FluentArgs::new();
            args.set("count", shelf.documents.len());
            localizer.format("home-documents", &args)
        }
    };
    let details = column![
        line(&shelf.project.name).font(font::UI_SEMIBOLD),
        line(detail).size(font_size::SMALL).style(style::muted)
    ]
    .spacing(gap::XXS);
    button(
        row![tile(&shelf.project.name), details.width(Fill)]
            .extend(status_cells(localizer, status, today))
            .spacing(gap::M)
            .align_y(Vertical::Center),
    )
    .width(Fill)
    .padding([gap::XS, gap::S])
    .style(style::list_item(false))
    .on_press(Message::Server(server_dialog::Message::OpenProject(
        shelf.project.id,
    )))
    .into()
}

fn status_cells<'a>(
    localizer: &Localizer,
    status: &Status<'a>,
    today: Date,
) -> Vec<Element<'a, Message>> {
    let widths = [STAGE_WIDTH, WORK_WIDTH, NEXT_WIDTH];
    let cells: [Element<'a, Message>; 3] = match status {
        Status::Unknown => return Vec::new(),
        Status::Loads => widths.map(|_| skeleton(1).lines(2).view()),
        Status::Known(book) => [
            column![
                text(localizer.text(stage_id(book.stage))),
                track(book.stage)
            ]
            .spacing(gap::XXS)
            .into(),
            work_cell(localizer, book),
            next_cell(localizer, book, today),
        ],
    };
    widths
        .into_iter()
        .zip(cells)
        .map(|(width, cell)| container(cell).width(width).into())
        .collect()
}

/// One bar for each stage of a book. The bars up to the current stage are dark.
fn track<'a>(stage: Stage) -> Element<'a, Message> {
    let bars = Stage::ALL.into_iter().map(|part| {
        container(space().width(Fill).height(TRACK))
            .style(style::track(part <= stage))
            .into()
    });
    container(row(bars).spacing(gap::XXS))
        .height(TRACK_ROW)
        .align_y(Vertical::Center)
        .into()
}

fn work_cell<'a>(localizer: &Localizer, book: &BookStatus) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("done", book.tasks_done);
    args.set("count", book.tasks);
    let tasks = if book.tasks == 0 {
        text(localizer.text("home-no-tasks")).style(style::muted)
    } else {
        text(localizer.format("home-tasks", &args))
    };
    let tickets = (book.open_tickets > 0).then(|| {
        let mut args = FluentArgs::new();
        args.set("count", book.open_tickets);
        text(localizer.format("home-tickets", &args))
            .size(font_size::SMALL)
            .style(style::muted)
    });
    column![tasks].push(tickets).spacing(gap::XXS).into()
}

/// The next date of a book: a task, or the end of its stage.
fn next_cell<'a>(localizer: &Localizer, book: &'a BookStatus, today: Date) -> Element<'a, Message> {
    let task = book
        .next_task
        .as_ref()
        .map(|task| (task.due_date, Cow::Borrowed(task.title.as_str())));
    let stage = book
        .stage_due_date
        .filter(|_| book.stage != Stage::Published)
        .map(|date| (date, Cow::Owned(localizer.text(stage_id(book.stage)))));
    let Some((date, words)) = [task, stage]
        .into_iter()
        .flatten()
        .min_by_key(|(date, _)| *date)
    else {
        return space().into();
    };
    let (due, tone) = due_date_text(date, today, localizer);
    column![
        line(words),
        text(due).size(font_size::SMALL).style(due_style(tone))
    ]
    .spacing(gap::XXS)
    .into()
}

fn changed_text(localizer: &Localizer, book: &BookStatus) -> String {
    let Some(changed) = book.changed_at else {
        return localizer.text("home-no-changes");
    };
    let time = dates::day_and_time(
        localizer,
        changed,
        jiff::Timestamp::now(),
        &TimeZone::system(),
    );
    let Some(person) = &book.changed_by else {
        return time;
    };
    let mut args = FluentArgs::new();
    args.set("person", person.clone());
    args.set("time", time);
    localizer.format("home-changed", &args)
}

fn recent_row<'a>(
    localizer: &Localizer,
    index: usize,
    project: &'a RecentProject,
) -> Element<'a, Message> {
    let mut details = column![
        text(&project.name).font(font::UI_SEMIBOLD),
        text(folder_text(&project.folder))
            .size(font_size::SMALL)
            .style(style::muted)
    ]
    .spacing(gap::XXS);
    if !project.folder.is_dir() {
        details = details.push(
            text(localizer.text("home-missing"))
                .size(font_size::SMALL)
                .style(style::tone(Tone::Danger)),
        );
    }
    let opened = project.opened.map(|opened| {
        text(opened_text(
            localizer,
            opened,
            jiff::Timestamp::now(),
            &TimeZone::system(),
        ))
        .size(font_size::SMALL)
        .style(style::muted)
    });
    let details = row![tile(&project.name), details.width(Fill)]
        .push(opened)
        .spacing(gap::M)
        .align_y(Vertical::Center);
    let open = button(details)
        .width(Fill)
        .padding([gap::XS, gap::S])
        .style(style::list_item(false))
        .on_press(Message::OpenRecent(project.folder.clone()));
    let remove = container(chrome::tip(
        button(icon(Icon::X).size(size::ICON_SMALL))
            .padding(gap::XS)
            .style(style::ghost)
            .on_press(Message::Home(Action::Forget(project.folder.clone()))),
        localizer.text("home-remove"),
        tooltip::Position::Left,
    ))
    .id(format!("recent-remove-{index}"));
    let row = row![open, remove]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
    let folder = project.folder.clone();
    right_click::row_menu(row, folder.clone(), localizer, move |localizer| {
        let mut entries = vec![right_click::open(
            localizer,
            Message::OpenRecent(folder.clone()),
        )];
        entries.extend(right_click::path_entries(
            localizer,
            &folder,
            folder.is_dir(),
            |folder| Message::Home(Action::CopyPath(folder)),
            |folder| Message::Home(Action::ShowFolder(folder)),
        ));
        let forget = Message::Home(Action::Forget(folder.clone()));
        entries.push(right_click::entry(localizer, Icon::X, "home-remove", forget).group());
        entries
    })
}

fn opened_text(
    localizer: &Localizer,
    opened: jiff::Timestamp,
    now: jiff::Timestamp,
    zone: &TimeZone,
) -> String {
    let day = |time: jiff::Timestamp| time.to_zoned_datetime(zone.clone()).date();
    if day(opened) == day(now) {
        return localizer.text("home-opened-today");
    }
    let mut args = FluentArgs::new();
    args.set("date", dates::day_of(localizer, opened, now, zone));
    localizer.format("home-opened", &args)
}

#[cfg(test)]
mod tests {
    use iced_test::simulator::simulator;
    use iced_test::{Simulator, selector};
    use jiff::civil::date;
    use presswork_api::{Document, NextTask, Project};
    use uuid::Uuid;

    use super::*;
    use crate::testing::{from_menu, waits};

    const ATLAS: Uuid = Uuid::from_u128(3);
    const TODAY: Date = date(2026, 12, 30);

    fn projects() -> Vec<RecentProject> {
        vec![
            RecentProject {
                name: "Field Notes".to_owned(),
                folder: PathBuf::from("books/notes"),
                opened: None,
            },
            RecentProject {
                name: "The Press".to_owned(),
                folder: PathBuf::from("books/press"),
                opened: None,
            },
        ]
    }

    fn shelves() -> Vec<Shelf> {
        let shelf = |id, organization: &str, name: &str| Shelf {
            organization: organization.to_owned(),
            project: Project {
                id,
                organization_id: Uuid::from_u128(1),
                name: name.to_owned(),
            },
            documents: vec![Document {
                id: Uuid::from_u128(4),
                project_id: id,
                path: "main.typ".to_owned(),
            }],
        };
        vec![
            shelf(Uuid::from_u128(2), "Field Press", "Spring List"),
            shelf(ATLAS, "Night Press", "Atlas"),
        ]
    }

    fn english() -> &'static Localizer {
        Box::leak(Box::new(Localizer::english()))
    }

    fn state(search: &str) -> &'static State {
        Box::leak(Box::new(State {
            search: search.to_owned(),
            ..State::default()
        }))
    }

    fn local<'a>(recent: &'a [RecentProject], search: &str) -> Element<'a, Message> {
        view(
            english(),
            Home {
                recent,
                server: None,
                state: state(search),
                today: TODAY,
            },
        )
    }

    fn with_server<'a>(
        shelves: Shelves<'a>,
        administrator: bool,
        problem: Option<&'a Problem>,
        search: &str,
    ) -> Element<'a, Message> {
        let server = Server {
            host: "press.example.com",
            shelves,
            problem,
            administrator,
            work: Waiting {
                assigned: None,
                unread: 0,
                today: TODAY,
                failed: false,
            },
        };
        view(
            english(),
            Home {
                recent: &[],
                server: Some(server),
                state: state(search),
                today: TODAY,
            },
        )
    }

    fn messages(ui: Simulator<'_, Message>) -> Vec<Message> {
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_home_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_project_shows_the_day_of_its_last_open() {
        let localizer = Localizer::english();
        let now = "2026-12-21T10:00:00Z".parse().unwrap();
        let shown =
            |opened: &str| opened_text(&localizer, opened.parse().unwrap(), now, &TimeZone::UTC);

        assert_eq!(shown("2026-12-21T08:00:00Z"), "Opened today");
        assert_eq!(shown("2026-12-04T08:00:00Z"), "Opened 4 December");
        assert_eq!(shown("2025-12-04T08:00:00Z"), "Opened 4 December 2025");
    }

    #[test]
    fn a_click_on_a_recent_project_opens_it() {
        let projects = projects();
        let mut ui = simulator(local(&projects, ""));

        assert!(ui.find("On this computer").is_ok());
        ui.click("The Press").unwrap();

        assert!(
            matches!(messages(ui).as_slice(), [Message::OpenRecent(folder)] if folder == &PathBuf::from("books/press"))
        );
    }

    #[test]
    fn a_recent_project_can_leave_the_list() {
        let projects = projects();
        let mut ui = simulator(local(&projects, ""));

        ui.click(selector::id("recent-remove-0")).unwrap();

        assert!(
            matches!(messages(ui).as_slice(), [Message::Home(Action::Forget(folder))] if folder == &PathBuf::from("books/notes"))
        );
    }

    #[test]
    fn the_search_shows_only_the_projects_with_its_words() {
        let projects = projects();

        let mut ui = simulator(local(&projects, "press"));
        assert!(ui.find("The Press").is_ok());
        assert!(ui.find("Field Notes").is_err());

        let mut ui = simulator(local(&projects, "atlas"));
        assert!(ui.find("No project has these words.").is_ok());
        assert!(ui.find("On this computer").is_err());
    }

    #[test]
    fn a_removed_project_keeps_its_place_in_a_search() {
        let projects = projects();
        let mut ui = simulator(local(&projects, "press"));

        ui.click(selector::id("recent-remove-1")).unwrap();

        assert!(
            matches!(messages(ui).as_slice(), [Message::Home(Action::Forget(folder))] if folder == &PathBuf::from("books/press"))
        );
    }

    fn atlas() -> BookStatus {
        BookStatus {
            project_id: ATLAS,
            stage: Stage::Proofs,
            stage_due_date: Some(date(2027, 1, 15)),
            tasks: 20,
            tasks_done: 12,
            tasks_late: 1,
            next_task: Some(NextTask {
                id: Uuid::from_u128(9),
                title: "Proof the cover".to_owned(),
                due_date: date(2026, 12, 28),
            }),
            open_tickets: 3,
            changed_at: Some(jiff::Timestamp::UNIX_EPOCH),
            changed_by: Some("Bob".to_owned()),
        }
    }

    fn row<'a>(shelf: &'a Shelf, status: &Status<'a>) -> Element<'a, Message> {
        server_row(english(), shelf, status, TODAY)
    }

    #[test]
    fn a_book_shows_its_stage_its_work_and_its_next_date() {
        let (shelves, book) = (shelves(), atlas());
        let mut ui = simulator(row(&shelves[1], &Status::Known(&book)));

        for words in [
            "Proofs",
            "12 of 20 tasks",
            "3 tickets",
            "Proof the cover",
            "Late · 28 December",
        ] {
            assert!(ui.find(words).is_ok(), "{words}");
        }
        assert!(ui.find("1 document").is_err());
    }

    #[test]
    fn the_end_of_the_stage_shows_when_it_comes_before_the_next_task() {
        let shelves = shelves();
        let mut book = atlas();
        book.next_task = None;
        let mut ui = simulator(row(&shelves[1], &Status::Known(&book)));

        assert!(ui.find("Due 15 January 2027").is_ok());
        drop(ui);

        book.stage = Stage::Published;
        let mut ui = simulator(row(&shelves[1], &Status::Known(&book)));
        assert!(ui.find("Due 15 January 2027").is_err());
    }

    #[test]
    fn a_book_keeps_its_height_while_its_status_loads() {
        let (shelves, book) = (shelves(), atlas());
        let height = |status: &Status<'_>| {
            let row = container(row(&shelves[1], status)).id("row");
            let mut ui = simulator(row);
            ui.find(selector::id("row")).unwrap().bounds().height
        };

        assert!(waits(row(&shelves[1], &Status::Loads)));
        let loads = height(&Status::Loads);
        assert!((height(&Status::Known(&book)) - loads).abs() < 0.5);
        assert!((height(&Status::Unknown) - loads).abs() < 0.5);
    }

    #[test]
    fn with_a_server_a_long_list_of_the_computer_starts_short() {
        let recent: Vec<RecentProject> = (0..8)
            .map(|number| RecentProject {
                name: format!("Book {number}"),
                folder: PathBuf::from(format!("books/{number}")),
                opened: None,
            })
            .collect();
        let shelves = shelves();
        let page = |shows_all| {
            let state = Box::leak(Box::new(State {
                shows_all,
                ..State::default()
            }));
            let server = Server {
                host: "press.example.com",
                shelves: Shelves::Loaded(&shelves),
                problem: None,
                administrator: false,
                work: Waiting {
                    assigned: None,
                    unread: 0,
                    today: TODAY,
                    failed: false,
                },
            };
            let home = Home {
                recent: &recent,
                server: Some(server),
                state,
                today: TODAY,
            };
            view(english(), home)
        };
        let mut ui = simulator(page(false));

        assert!(ui.find("Book 3").is_ok());
        assert!(ui.find("Book 4").is_err());
        ui.click("Show all 8 projects").unwrap();

        assert!(matches!(
            messages(ui).as_slice(),
            [Message::Home(Action::ShowAll)]
        ));
        assert!(simulator(page(true)).find("Book 7").is_ok());
    }

    #[test]
    fn the_projects_of_the_server_show_below_the_local_projects() {
        let shelves = shelves();
        let mut ui = simulator(with_server(Shelves::Loaded(&shelves), false, None, ""));

        assert!(ui.find("Field Press · press.example.com").is_ok());
        assert!(ui.find("Night Press · press.example.com").is_ok());
        assert!(ui.find("1 document").is_ok());
        assert!(ui.find("Connect to a server…").is_err());
        ui.click("Atlas").unwrap();

        assert!(matches!(
            messages(ui).as_slice(),
            [Message::Server(server_dialog::Message::OpenProject(ATLAS))]
        ));
    }

    #[test]
    fn the_search_operates_on_the_projects_of_the_server() {
        let shelves = shelves();
        let mut ui = simulator(with_server(Shelves::Loaded(&shelves), false, None, "atl"));

        assert!(ui.find("Atlas").is_ok());
        assert!(ui.find("Spring List").is_err());
    }

    #[test]
    fn the_home_tells_the_state_of_the_server_list() {
        let shows = |shelves: Shelves<'_>, administrator: bool, words: &str| {
            simulator(with_server(shelves, administrator, None, ""))
                .find(words)
                .is_ok()
        };

        assert!(crate::testing::waits(with_server(
            Shelves::Loading,
            false,
            None,
            ""
        )));
        assert!(shows(
            Shelves::Failed(&Problem::Status(502)),
            false,
            "The server answered with the status 502."
        ));
        assert!(shows(
            Shelves::Loaded(&[]),
            false,
            "Your organizations have no projects. Ask an administrator of your organization to make one."
        ));
        assert!(shows(
            Shelves::Loaded(&[]),
            true,
            "Your organizations have no projects yet. Make the first one with New project."
        ));
    }

    #[test]
    fn a_problem_with_a_server_project_shows_below_the_projects() {
        let shelves = shelves();
        let problem = Problem::Status(502);
        let mut ui = simulator(with_server(
            Shelves::Loaded(&shelves),
            false,
            Some(&problem),
            "",
        ));

        assert!(ui.find("The server answered with the status 502.").is_ok());
    }

    #[test]
    fn each_project_shows_its_folder() {
        let folder = std::env::temp_dir().join("books").join("notes");
        let projects = [RecentProject {
            name: "Field Notes".to_owned(),
            folder: folder.clone(),
            opened: None,
        }];
        let mut ui = simulator(local(&projects, ""));

        assert!(ui.find(folder_text(&folder)).is_ok());
    }

    #[test]
    fn a_missing_folder_has_a_note() {
        let projects = projects();
        let mut ui = simulator(local(&projects, ""));

        assert!(ui.find("The folder is not there.").is_ok());
    }

    #[test]
    fn the_start_buttons_send_the_commands_of_the_menu() {
        for (label, item) in [
            ("Open folder…", menu::Item::OpenFolder),
            ("New project…", menu::Item::NewProject),
            ("Connect to a server…", menu::Item::Connect),
        ] {
            let mut ui = simulator(local(&[], ""));

            ui.click(label).unwrap();

            assert!(
                matches!(messages(ui).as_slice(), [Message::MenuItem(sent)] if *sent == item),
                "{label}"
            );
        }
    }

    #[test]
    fn the_scratchpad_button_opens_the_scratchpad() {
        let mut ui = simulator(local(&[], ""));

        ui.click("Scratchpad").unwrap();

        assert!(matches!(messages(ui).as_slice(), [Message::OpenScratchpad]));
    }

    #[test]
    fn without_recent_projects_a_note_tells_what_shows_here() {
        let mut ui = simulator(local(&[], ""));

        assert!(ui.find("Make a new project, or open a folder that has Typst files. To try Typst without a project, open the Scratchpad.").is_ok());
    }

    #[test]
    fn the_menu_of_a_project_has_its_commands() {
        let projects = projects();
        let folder = PathBuf::from("books/press");
        let chosen = |command| from_menu(simulator(local(&projects, "")), "The Press", command);

        assert!(matches!(&chosen("Open")[..], [Message::OpenRecent(opened)] if *opened == folder));
        assert!(matches!(
            &chosen("Copy the path")[..],
            [Message::Home(Action::CopyPath(copied))] if *copied == folder
        ));
        assert!(matches!(
            &chosen("Remove from the list")[..],
            [Message::Home(Action::Forget(removed))] if *removed == folder
        ));
    }

    #[test]
    fn only_a_folder_that_exists_can_show() {
        let place = tempfile::tempdir().unwrap();
        for (folder, shows) in [
            (place.path().to_path_buf(), true),
            (place.path().join("gone"), false),
        ] {
            let projects = [RecentProject {
                name: "The Press".to_owned(),
                folder,
                opened: None,
            }];
            let mut ui = simulator(local(&projects, ""));

            assert!(crate::testing::right_click(&mut ui, "The Press"));

            assert_eq!(ui.find("Show in folder").is_ok(), shows);
        }
    }
}
