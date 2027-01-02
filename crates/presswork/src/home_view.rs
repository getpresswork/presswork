use std::borrow::Cow;
use std::path::PathBuf;

use iced::Length::FillPortion;
use iced::alignment::Vertical;
use iced::widget::text::Wrapping;
use iced::widget::{Button, button, column, container, responsive, row, space, tooltip};
use iced::{Element, Fill, Length};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use presswork_api::{BookStatus, ItemState, Stage};
use presswork_i18n::{dates, fold, numbers};
use presswork_ui::avatar::{fill_of_book, large_book};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::page::{rows, scrolls};
use presswork_ui::skeleton::{self, Mark, skeleton};
use presswork_ui::status::status;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{small_field, text, text_input, title};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use crate::app::Message;
use crate::archive::{self, Message as ArchiveMessage, Question};
use crate::book_rows::BookRows;
use crate::books::stage_id;
use crate::chrome;
use crate::files::folder_text;
use crate::home_cards::{self, Waiting, due_style};
use crate::i18n::{FluentArgs, Localizer};
use crate::menu;
use crate::news;
use crate::recent::{BookSize, RecentProject};
use crate::right_click;
use crate::server_dialog::{self, Organization, Problem, Shelf, Shelves, problem_text};
use crate::word_count::word_text;
use crate::your_tasks::due_date_text;

/// From this width, the two cards at the top are side by side, and each book has all columns.
const WIDE: f32 = 1000.0;
const NEWS_WIDTH: f32 = 380.0;
const SEARCH_WIDTH: f32 = 320.0;
/// The space between two groups of projects.
const BETWEEN: f32 = gap::XL;
const BELOW_A_TITLE: f32 = gap::S;
/// The row of each project has this height.
const ROW_HEIGHT: f32 = 44.0;
/// The title of a group, with the button at its right end.
const TITLE_ROW: f32 = 24.0;
/// With a server, only this number of projects of the computer show at first.
const FEW: usize = 4;
const STAGE_WIDTH: f32 = 112.0;
const WORK_WIDTH: f32 = 100.0;
const NEXT_WIDTH: f32 = 174.0;
/// The parts of the free width in a wide window.
const NAME_SHARE: u16 = 23;
const WORK_SHARE: u16 = 10;
const NEXT_SHARE: u16 = 16;
const CHANGE_SHARE: u16 = 16;
const TRACK: f32 = 4.0;
const TRACK_ROW: f32 = 16.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 17] = [
    "home-rename",
    "home-project-name",
    "home-pages",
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
    ShowNews,
    CloseNews,
    ShowRelease(usize),
    Books(Result<Vec<BookStatus>, Problem>),
}

/// The parts of the page that a person or the server changes.
#[derive(Debug, Default)]
pub(crate) struct State {
    pub(crate) search: String,
    /// A person asked for all projects of this computer.
    pub(crate) shows_all: bool,
    /// The version whose news show in the dialog.
    pub(crate) news: Option<usize>,
    pub(crate) books: Option<Result<Vec<BookStatus>, Problem>>,
    pub(crate) rows: BookRows,
}

pub(crate) struct Server<'a> {
    pub(crate) host: &'a str,
    pub(crate) shelves: Shelves<'a>,
    pub(crate) problem: Option<&'a Problem>,
    pub(crate) organizations: Vec<Organization>,
    /// The organizations in which the person is an administrator.
    pub(crate) administered: Vec<Uuid>,
    /// The project with a name field in place of its name, and the name in the field.
    pub(crate) renaming: Option<(Uuid, &'a str)>,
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
    let is_wide = width >= WIDE;
    let news = home_cards::news(localizer, news::releases(localizer.language()), home.today);
    let projects = projects(localizer, home, is_wide);
    let content = column![header(localizer, home)].spacing(gap::XL);
    let content = if is_wide {
        let news = news.map(|news| container(news).width(NEWS_WIDTH));
        match &home.server {
            Some(server) => content
                .push(
                    row![home_cards::waiting(localizer, &server.work)]
                        .push(news)
                        .spacing(gap::XL),
                )
                .push(projects),
            None => content.push(
                row![container(projects).width(Fill)]
                    .push(news)
                    .spacing(gap::XL),
            ),
        }
    } else {
        let work = home.server.as_ref();
        content
            .push(work.map(|server| home_cards::waiting(localizer, &server.work)))
            .push(projects)
            .push(news)
    };
    scrolls(content)
}

/// The books of the server come first. Their place has its final height while they load, so
/// the projects of this computer do not move.
fn projects<'a>(localizer: &'a Localizer, home: &Home<'a>, is_wide: bool) -> Element<'a, Message> {
    let words = fold(home.state.search.trim());
    let mut list = column![].spacing(BETWEEN);
    let mut found = 0;
    if let Some(server) = &home.server {
        let (groups, count) = server_groups(localizer, server, home, &words, is_wide);
        found += count;
        list = list.extend(groups);
    }
    let recent: Vec<(usize, &'a RecentProject)> = home
        .recent
        .iter()
        .enumerate()
        .filter(|(_, project)| {
            matches(&project.name, &words) || matches(&project.folder.display().to_string(), &words)
        })
        .collect();
    found += recent.len();
    if words.is_empty() || !recent.is_empty() {
        let mut entries = Vec::new();
        if home.recent.is_empty() {
            entries.push(note(localizer.text("home-no-recent")));
        }
        let is_long = home.server.is_some() && words.is_empty() && recent.len() > FEW + 1;
        let shown = if is_long && !home.state.shows_all {
            FEW
        } else {
            recent.len()
        };
        let all = recent.len();
        let columns = match (&home.server, is_wide) {
            (Some(_), true) => Columns::OfServer,
            _ => Columns::Own,
        };
        for (index, project) in recent.into_iter().take(shown) {
            entries.push(recent_row(localizer, index, project, columns));
        }
        if shown < all {
            entries.push(show_all(localizer, all));
        }
        let title = title(localizer.text("home-on-computer"));
        list = list.push(group(title, entries));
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
    let search =
        (!is_first).then(|| container(container(search).max_width(SEARCH_WIDTH)).width(Fill));
    row![]
        .push(search)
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

/// The text of the rows is in line with the title.
fn group<'a>(
    title: impl Into<Element<'a, Message>>,
    entries: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![title.into(), rows(entries)]
        .spacing(BELOW_A_TITLE)
        .into()
}

fn note<'a>(words: String) -> Element<'a, Message> {
    container(text(words).style(style::muted))
        .padding([gap::XS, gap::S])
        .into()
}

/// The height of the groups with these numbers of rows.
fn height_of(groups: &[usize]) -> f32 {
    let number = |count: usize| u16::try_from(count).map_or(0.0, f32::from);
    let rows: usize = groups.iter().sum();
    let titles = number(groups.len()) * (TITLE_ROW + BELOW_A_TITLE);
    let between = number(groups.len().saturating_sub(1)) * BETWEEN;
    titles + between + number(rows) * ROW_HEIGHT
}

/// A note in the place of the books of a server.
fn in_place_of_books<'a>(
    host: &str,
    rows: &[usize],
    note: Element<'a, Message>,
) -> Element<'a, Message> {
    container(group(host_title(host), vec![note]))
        .height(height_of(rows))
        .into()
}

fn problem_note<'a>(localizer: &Localizer, problem: &Problem) -> Element<'a, Message> {
    container(status(Tone::Danger, problem_text(problem, localizer)))
        .padding([gap::XS, gap::S])
        .into()
}

/// The number of rows of each organization, in the order of the page. An organization without
/// a project has a row with a note.
pub(crate) fn rows_of(organizations: &[Organization], shelves: &[Shelf]) -> Vec<usize> {
    organizations
        .iter()
        .map(|organization| projects_of(organization, shelves).count().max(1))
        .collect()
}

fn projects_of<'a>(
    organization: &Organization,
    shelves: &'a [Shelf],
) -> impl Iterator<Item = &'a Shelf> {
    let id = organization.id;
    shelves
        .iter()
        .filter(move |shelf| shelf.project.organization_id == id && shelf.project.draft.is_none())
}

fn host_title<'a>(host: &str) -> Element<'a, Message> {
    container(title(host.to_owned())).center_y(TITLE_ROW).into()
}

fn books_load<'a>(host: &str, groups: &[usize]) -> Element<'a, Message> {
    let groups = groups.iter().enumerate().map(|(index, count)| {
        let title = if index == 0 {
            host_title(host)
        } else {
            container(skeleton::line()).center_y(TITLE_ROW).into()
        };
        let waiting = skeleton(*count)
            .lines(2)
            .mark(Mark::Book)
            .padding([gap::XS + 1.0, gap::S])
            .gap(0.0);
        group(title, vec![waiting.view()])
    });
    column(groups).spacing(BETWEEN).into()
}

fn server_groups<'a>(
    localizer: &Localizer,
    server: &Server<'a>,
    home: &Home<'a>,
    words: &str,
    is_wide: bool,
) -> (Vec<Element<'a, Message>>, usize) {
    let known = home.state.rows.of(server.host);
    let shelves = match &server.shelves {
        Shelves::Loading => return (vec![books_load(server.host, known)], 0),
        Shelves::Failed(problem) => {
            let failed = problem_note(localizer, problem);
            return (vec![in_place_of_books(server.host, known, failed)], 0);
        }
        Shelves::Loaded(shelves) => *shelves,
    };
    let books = home.state.books.as_ref();
    let mut groups: Vec<Element<'a, Message>> = Vec::new();
    let mut found = 0;
    for organization in &server.organizations {
        let is_wanted = |shelf: &&Shelf| {
            matches(&shelf.project.name, words) || matches(&shelf.organization, words)
        };
        let administers = server.administered.contains(&organization.id);
        let mut shown = projects_of(organization, shelves)
            .filter(is_wanted)
            .peekable();
        let title = organization_title(localizer, server.host, organization);
        if shown.peek().is_none() {
            if !words.is_empty() {
                continue;
            }
            let id = if administers {
                "server-no-projects-admin"
            } else {
                "server-no-projects"
            };
            let empty = container(note(localizer.text(id))).height(ROW_HEIGHT);
            groups.push(group(title, vec![empty.into()]));
            continue;
        }
        let mut entries = Vec::new();
        for shelf in shown {
            found += 1;
            let status = match books {
                None => Status::Loads,
                Some(Err(_)) => Status::Unknown,
                Some(Ok(books)) => books
                    .iter()
                    .find(|book| book.project_id == shelf.project.id)
                    .map_or(Status::Unknown, Status::Known),
            };
            let renamed = server.renaming.filter(|(id, _)| *id == shelf.project.id);
            let renamed = renamed.map(|(_, name)| name);
            let row = server_row(localizer, shelf, &status, home.today, is_wide, renamed);
            entries.push(server_menu(
                localizer,
                row,
                shelf,
                organization,
                administers,
            ));
        }
        groups.push(group(title, entries));
    }
    let problem = server
        .problem
        .map(|problem| problem_note(localizer, problem));
    groups.extend(problem);
    (groups, found)
}

/// The name of the organization, and the way to its archive.
fn organization_title<'a>(
    localizer: &Localizer,
    host: &str,
    organization: &Organization,
) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("organization", organization.name.clone());
    args.set("server", host.to_owned());
    let open = archive::open_button(localizer, organization.clone());
    row![
        title(localizer.format("home-on-server", &args)),
        space::horizontal(),
        Element::from(open).map(Message::Archive)
    ]
    .height(TITLE_ROW)
    .align_y(Vertical::Center)
    .into()
}

fn server_menu<'a>(
    localizer: &Localizer,
    row: Element<'a, Message>,
    shelf: &'a Shelf,
    organization: &Organization,
    administers: bool,
) -> Element<'a, Message> {
    let (organization, project) = (organization.clone(), &shelf.project);
    right_click::row_menu(row, project.id, localizer, move |localizer| {
        let open = server_dialog::Message::OpenProject(project.id);
        let mut entries = vec![right_click::open(localizer, Message::Server(open))];
        if administers {
            let rename = Message::Server(server_dialog::Message::Rename(project.id));
            let rename =
                right_click::entry(localizer, Icon::TextCursorInput, "home-rename", rename);
            entries.push(rename.group());
            let archived = ArchiveMessage::Set(
                organization.id,
                archive::Item::Project(project.id),
                ItemState::Archived,
            );
            let deleted = ArchiveMessage::Ask(Question::Project {
                organization: organization.clone(),
                id: project.id,
                name: project.name.clone(),
            });
            entries.extend(archive::entries(
                localizer,
                archived,
                deleted,
                Message::Archive,
            ));
        }
        entries
    })
}

enum Status<'a> {
    Loads,
    Known(&'a BookStatus),
    /// An older server has no list of the books.
    Unknown,
}

/// In a narrow window, the last change is below the name, not in a column.
fn server_row<'a>(
    localizer: &Localizer,
    shelf: &'a Shelf,
    status: &Status<'a>,
    today: Date,
    is_wide: bool,
    renamed: Option<&str>,
) -> Element<'a, Message> {
    let small = |words: String| line(words).size(font_size::SMALL).style(style::muted);
    let detail = match status {
        Status::Known(book) => Some(changed_text(localizer, book, is_wide)),
        Status::Unknown => {
            let mut args = FluentArgs::new();
            args.set("count", shelf.documents.len());
            Some(localizer.format("home-documents", &args))
        }
        Status::Loads => None,
    };
    let detail: Element<'a, Message> = match detail {
        Some(words) if is_wide => container(small(words)).align_right(Fill).into(),
        Some(words) => small(words).into(),
        None if is_wide => skeleton::line_at_the_end(),
        None => skeleton::line(),
    };
    let name: Element<'a, Message> = match renamed {
        Some(new) => small_field(&localizer.text("home-project-name"), new)
            .id(server_dialog::NAME_INPUT)
            .on_input(|name| Message::Server(server_dialog::Message::NewName(name)))
            .on_submit(Message::Server(server_dialog::Message::SaveName))
            .into(),
        None => line(&shelf.project.name).font(font::UI_SEMIBOLD).into(),
    };
    let content = row![large_book(&shelf.project.name)]
        .spacing(gap::M)
        .align_y(Vertical::Center);
    let content = if is_wide {
        content
            .push(container(name).width(FillPortion(NAME_SHARE)))
            .extend(status_cells(
                localizer,
                &shelf.project.name,
                status,
                today,
                is_wide,
            ))
            .push(container(detail).width(FillPortion(CHANGE_SHARE)))
    } else {
        content
            .push(column![name, detail].spacing(gap::XXS).width(Fill))
            .extend(status_cells(
                localizer,
                &shelf.project.name,
                status,
                today,
                is_wide,
            ))
    };
    if renamed.is_some() {
        // A click in the name field must not open the project.
        return container(content)
            .width(Fill)
            .height(ROW_HEIGHT)
            .padding([gap::XS, gap::S])
            .into();
    }
    button(content)
        .width(Fill)
        .height(ROW_HEIGHT)
        .padding([gap::XS, gap::S])
        .style(style::list_item(false))
        .on_press(Message::Server(server_dialog::Message::OpenProject(
            shelf.project.id,
        )))
        .into()
}

fn status_cells<'a>(
    localizer: &Localizer,
    name: &str,
    status: &Status<'a>,
    today: Date,
    is_wide: bool,
) -> Vec<Element<'a, Message>> {
    let widths = if is_wide {
        [
            Length::Fixed(STAGE_WIDTH),
            FillPortion(WORK_SHARE),
            FillPortion(NEXT_SHARE),
        ]
    } else {
        [STAGE_WIDTH, WORK_WIDTH, NEXT_WIDTH].map(Length::Fixed)
    };
    let cells: [Element<'a, Message>; 3] = match status {
        Status::Unknown => return Vec::new(),
        Status::Loads => widths.map(|_| skeleton(1).lines(2).view()),
        Status::Known(book) => [
            column![
                text(localizer.text(stage_id(book.stage))),
                track(name, book.stage)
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

/// One bar for each stage of a book. The bars up to the current stage have the color of the book.
fn track<'a>(name: &str, stage: Stage) -> Element<'a, Message> {
    let bars = Stage::ALL.into_iter().map(|part| {
        let bar = container(space().width(Fill).height(TRACK));
        if part <= stage {
            bar.style(fill_of_book(name)).into()
        } else {
            bar.style(style::track(false)).into()
        }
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
        line(due).size(font_size::SMALL).style(due_style(tone))
    ]
    .spacing(gap::XXS)
    .into()
}

/// A narrow window has space only for the day of the last change.
fn changed_text(localizer: &Localizer, book: &BookStatus, is_wide: bool) -> String {
    let Some(changed) = book.changed_at else {
        return localizer.text("home-no-changes");
    };
    let (now, zone) = (jiff::Timestamp::now(), TimeZone::system());
    let time = if is_wide {
        dates::day_and_time(localizer, changed, now, &zone)
    } else {
        dates::day_of(localizer, changed, now, &zone)
    };
    let Some(person) = &book.changed_by else {
        return time;
    };
    let mut args = FluentArgs::new();
    args.set("person", person.clone());
    args.set("time", time);
    localizer.format("home-changed", &args)
}

/// The columns of a project on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Columns {
    Own,
    /// The same places as in the rows of the server above.
    OfServer,
}

/// The pages and the words of a book, as they were when it was open.
fn size_cell<'a>(localizer: &Localizer, size: BookSize) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("count", size.pages);
    args.set("pages", numbers::grouped(localizer, size.pages));
    let words = text(word_text(size.words, localizer));
    column![
        text(localizer.format("home-pages", &args)),
        words.size(font_size::SMALL).style(style::muted)
    ]
    .spacing(gap::XXS)
    .into()
}

/// The name, the folder, and the facts of a project on this computer.
fn recent_content<'a>(
    localizer: &Localizer,
    project: &'a RecentProject,
    is_missing: bool,
    columns: Columns,
) -> Element<'a, Message> {
    let small = |words: String| text(words).size(font_size::SMALL).wrapping(Wrapping::None);
    let names = column![
        line(&project.name).font(font::UI_SEMIBOLD),
        line(folder_text(&project.folder))
            .size(font_size::SMALL)
            .style(style::muted)
    ]
    .spacing(gap::XXS);
    let state = if is_missing {
        Some(small(localizer.text("home-missing")).style(style::tone(Tone::Danger)))
    } else {
        project.opened.map(|opened| {
            let (now, zone) = (jiff::Timestamp::now(), TimeZone::system());
            small(opened_text(localizer, opened, now, &zone)).style(style::muted)
        })
    };
    let size = project.size.filter(|_| !is_missing);
    let size = column![].push(size.map(|size| size_cell(localizer, size)));
    let size = container(size).width(STAGE_WIDTH);
    let mark = row![large_book(&project.name)]
        .spacing(gap::M)
        .align_y(Vertical::Center);
    match columns {
        Columns::Own => mark.push(names.width(Fill)).push(size).push(state),
        Columns::OfServer => mark
            .push(names.width(FillPortion(NAME_SHARE)))
            .push(size)
            .push(space().width(FillPortion(WORK_SHARE)))
            .push(space().width(FillPortion(NEXT_SHARE)))
            .push(container(column![].push(state)).align_right(FillPortion(CHANGE_SHARE))),
    }
    .into()
}

/// The button that removes a project shows only when the folder is not there. For the other
/// projects, the command is in the menu of the row.
fn recent_row<'a>(
    localizer: &Localizer,
    index: usize,
    project: &'a RecentProject,
    columns: Columns,
) -> Element<'a, Message> {
    let is_missing = !project.folder.is_dir();
    let open = button(recent_content(localizer, project, is_missing, columns))
        .width(Fill)
        .height(ROW_HEIGHT)
        .padding([gap::XS, gap::S])
        .style(style::list_item(false))
        .on_press(Message::OpenRecent(project.folder.clone()));
    let remove = is_missing.then(|| {
        container(chrome::tip(
            button(icon(Icon::X).size(size::ICON_SMALL))
                .padding(gap::XS)
                .style(style::ghost)
                .on_press(Message::Home(Action::Forget(project.folder.clone()))),
            localizer.text("home-remove"),
            tooltip::Position::Left,
        ))
        .id(format!("recent-remove-{index}"))
    });
    let row = row![open]
        .push(remove)
        .spacing(gap::XS)
        .align_y(Vertical::Center);
    let (folder, name) = (project.folder.clone(), project.name.clone());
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
        if folder.is_dir() {
            let question = Question::Folder {
                name: name.clone(),
                folder: folder.clone(),
            };
            let trash = Message::Archive(ArchiveMessage::Ask(question));
            entries.push(right_click::entry(
                localizer,
                Icon::Trash2,
                "archive-to-trash",
                trash,
            ));
        }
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
    use iced::Rectangle;

    const ATLAS: Uuid = Uuid::from_u128(3);
    const TODAY: Date = date(2026, 12, 30);

    fn projects() -> Vec<RecentProject> {
        vec![
            RecentProject {
                name: "Field Notes".to_owned(),
                folder: PathBuf::from("books/notes"),
                opened: None,
                size: None,
            },
            RecentProject {
                name: "The Press".to_owned(),
                folder: PathBuf::from("books/press"),
                opened: None,
                size: None,
            },
        ]
    }

    fn organizations() -> Vec<Organization> {
        ["Field Press", "Night Press"]
            .into_iter()
            .zip(1..)
            .map(|(name, number)| Organization {
                id: Uuid::from_u128(number),
                name: name.to_owned(),
            })
            .collect()
    }

    fn shelves() -> Vec<Shelf> {
        let shelf = |id, organization: &str, name: &str| Shelf {
            organization: organization.to_owned(),
            project: Project {
                id,
                organization_id: organizations()
                    .iter()
                    .find(|known| known.name == organization)
                    .unwrap()
                    .id,
                name: name.to_owned(),
                draft: None,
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
        served(shelves, administrator, problem, search, None)
    }

    /// The page of an administrator who gives the project Atlas a new name.
    fn renaming<'a>(shelves: &'a [Shelf], name: &'a str) -> Element<'a, Message> {
        served(
            Shelves::Loaded(shelves),
            true,
            None,
            "",
            Some((ATLAS, name)),
        )
    }

    fn served<'a>(
        shelves: Shelves<'a>,
        administrator: bool,
        problem: Option<&'a Problem>,
        search: &str,
        renaming: Option<(Uuid, &'a str)>,
    ) -> Element<'a, Message> {
        let server = Server {
            host: "press.example.com",
            shelves,
            problem,
            organizations: organizations(),
            administered: if administrator {
                organizations().iter().map(|known| known.id).collect()
            } else {
                Vec::new()
            },
            renaming,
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
        assert_eq!(shown("2026-12-04T08:00:00Z"), "Opened December 4");
        assert_eq!(shown("2025-12-04T08:00:00Z"), "Opened December 4, 2025");
    }

    fn notes_with_size(folder: PathBuf) -> RecentProject {
        RecentProject {
            name: "Field Notes".to_owned(),
            folder,
            opened: None,
            size: Some(BookSize {
                pages: 1_212,
                words: 48_210,
            }),
        }
    }

    #[test]
    fn a_project_of_the_computer_shows_its_pages_and_words() {
        let folder = tempfile::tempdir().unwrap();
        let there = [notes_with_size(folder.path().to_path_buf())];
        let gone = [notes_with_size(PathBuf::from("books/notes"))];

        for words in ["1,212 pages", "48,210 words"] {
            assert!(simulator(local(&there, "")).find(words).is_ok());
            assert!(simulator(local(&gone, "")).find(words).is_err());
        }
    }

    #[test]
    fn the_columns_of_the_computer_are_in_line_with_those_of_the_server() {
        let folder = tempfile::tempdir().unwrap();
        let project = notes_with_size(folder.path().to_path_buf());
        let (shelves, book) = (shelves(), atlas());
        let status = Status::Known(&book);
        let mut above = simulator(server_row(
            english(),
            &shelves[1],
            &status,
            TODAY,
            true,
            None,
        ));
        let columns = Columns::OfServer;
        let mut below = simulator(recent_row(english(), 0, &project, columns));
        let stage = english().text(stage_id(book.stage));

        for (server, computer) in [("Atlas", "Field Notes"), (stage.as_str(), "1,212 pages")] {
            let (above, below) = (place(&mut above, server), place(&mut below, computer));
            assert!((above.x - below.x).abs() < 0.5, "{server}");
        }
    }

    #[test]
    fn a_click_on_a_recent_project_opens_it() {
        let projects = projects();
        let mut ui = simulator(local(&projects, ""));

        ui.click("The Press").unwrap();

        assert!(
            matches!(messages(ui).as_slice(), [Message::OpenRecent(folder)] if folder == &PathBuf::from("books/press"))
        );
    }

    #[test]
    fn a_project_without_its_folder_can_leave_the_list() {
        let projects = projects();
        let mut ui = simulator(local(&projects, ""));

        ui.click(selector::id("recent-remove-0")).unwrap();

        assert!(
            matches!(messages(ui).as_slice(), [Message::Home(Action::Forget(folder))] if folder == &PathBuf::from("books/notes"))
        );
    }

    #[test]
    fn a_project_with_its_folder_has_no_button_that_removes_it() {
        let place = tempfile::tempdir().unwrap();
        let projects = [RecentProject {
            name: "The Press".to_owned(),
            folder: place.path().to_path_buf(),
            opened: None,
            size: None,
        }];
        let mut ui = simulator(local(&projects, ""));

        assert!(ui.find("The Press").is_ok());
        assert!(ui.find(selector::id("recent-remove-0")).is_err());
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
        server_row(english(), shelf, status, TODAY, true, None)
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
            "Late · December 28",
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

        assert!(ui.find("Due January 15, 2027").is_ok());
        drop(ui);

        book.stage = Stage::Published;
        let mut ui = simulator(row(&shelves[1], &Status::Known(&book)));
        assert!(ui.find("Due January 15, 2027").is_err());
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
                size: None,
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
                organizations: organizations(),
                administered: Vec::new(),
                renaming: None,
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
    fn the_books_of_the_server_show_above_the_projects_of_the_computer() {
        let shelves = shelves();
        let mut ui = simulator(with_server(Shelves::Loaded(&shelves), false, None, ""));
        let mut top = |words: &str| ui.find(words).unwrap().bounds().y;

        assert!(top("For you") < top("Field Press · press.example.com"));
        assert!(top("Field Press · press.example.com") < top("Night Press · press.example.com"));
        assert!(top("Night Press · press.example.com") < top("On this computer"));
        assert!(ui.find("Connect to a server…").is_err());
        ui.click("Atlas").unwrap();

        assert!(matches!(
            messages(ui).as_slice(),
            [Message::Server(server_dialog::Message::OpenProject(ATLAS))]
        ));
    }

    fn top_of_the_computer(shelves: Shelves<'_>, rows: Vec<usize>) -> f32 {
        let state = Box::leak(Box::new(State::default()));
        state.rows.set("press.example.com", rows);
        let server = Server {
            host: "press.example.com",
            shelves,
            problem: None,
            organizations: organizations(),
            administered: Vec::new(),
            renaming: None,
            work: Waiting {
                assigned: None,
                unread: 0,
                today: TODAY,
                failed: false,
            },
        };
        let home = Home {
            recent: &[],
            server: Some(server),
            state,
            today: TODAY,
        };
        let mut ui = simulator(view(english(), home));
        ui.find("On this computer").unwrap().bounds().y
    }

    #[test]
    fn the_projects_of_the_computer_do_not_move_when_the_books_load() {
        let shelves = shelves();
        let top = |shelves| top_of_the_computer(shelves, vec![1, 1]);

        let loaded = top(Shelves::Loaded(&shelves));

        assert!((top(Shelves::Loading) - loaded).abs() < 0.5);
        assert!((top(Shelves::Failed(&Problem::Status(502))) - loaded).abs() < 0.5);
    }

    #[test]
    fn the_rows_have_the_order_and_the_number_of_the_groups() {
        let mut shelves = shelves();
        shelves.push(shelves[0].clone());

        assert_eq!(rows_of(&organizations(), &shelves), [2, 1]);
        assert_eq!(rows_of(&organizations(), &[]), [1, 1]);
        assert_eq!(rows_of(&[], &[]), Vec::<usize>::new());
    }

    fn place(ui: &mut Simulator<'_, Message>, words: &str) -> Rectangle {
        ui.find(words).unwrap().bounds()
    }

    #[test]
    fn a_wide_window_has_the_last_change_in_a_column_and_a_narrow_one_below_the_name() {
        let (shelves, book) = (shelves(), atlas());
        let row = |is_wide| {
            server_row(
                english(),
                &shelves[1],
                &Status::Known(&book),
                TODAY,
                is_wide,
                None,
            )
        };
        let changed = |is_wide| changed_text(english(), &book, is_wide);

        let mut wide = simulator(row(true));
        let name = place(&mut wide, "Atlas");
        let change = place(&mut wide, &changed(true));
        assert!(change.x > name.x + 100.0);
        let mut narrow = simulator(row(false));
        let name = place(&mut narrow, "Atlas");
        let change = place(&mut narrow, &changed(false));
        assert!((change.x - name.x).abs() < 0.5);
        assert!(change.y > name.y);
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
            "No projects. An administrator of the organization can make one."
        ));
        assert!(shows(
            Shelves::Loaded(&[]),
            true,
            "No projects. Make the first one with New project."
        ));
    }

    fn archive_messages(messages: Vec<Message>) -> Vec<ArchiveMessage> {
        messages
            .into_iter()
            .filter_map(|message| match message {
                Message::Archive(message) => Some(message),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_administrator_archives_and_deletes_a_project_from_its_menu() {
        let shelves = shelves();
        let page = || simulator(with_server(Shelves::Loaded(&shelves), true, None, ""));
        let organization = organizations().remove(1);

        let archived = archive_messages(from_menu(page(), "Atlas", "Move to the archive"));
        let deleted = archive_messages(from_menu(page(), "Atlas", "Delete…"));

        let item = archive::Item::Project(ATLAS);
        let set = ArchiveMessage::Set(organization.id, item, ItemState::Archived);
        assert_eq!(archived, [set]);
        let question = Question::Project {
            organization,
            id: ATLAS,
            name: "Atlas".to_owned(),
        };
        assert_eq!(deleted, [ArchiveMessage::Ask(question)]);
    }

    #[test]
    fn an_administrator_renames_a_project_from_its_menu() {
        let shelves = shelves();
        let page = simulator(with_server(Shelves::Loaded(&shelves), true, None, ""));

        let chosen = from_menu(page, "Atlas", "Rename");

        assert!(
            matches!(
                chosen.as_slice(),
                [Message::Server(server_dialog::Message::Rename(ATLAS))]
            ),
            "{chosen:?}"
        );
    }

    #[test]
    fn a_project_with_a_new_name_has_a_field_in_its_row_and_does_not_open() {
        let shelves = shelves();
        let mut ui = simulator(renaming(&shelves, "World Atlas"));

        ui.click(iced_test::selector::id(server_dialog::NAME_INPUT))
            .unwrap();
        ui.typewrite("s");
        let sent: Vec<Message> = ui.into_messages().collect();

        assert!(
            matches!(
                sent.as_slice(),
                [Message::Server(server_dialog::Message::NewName(name))] if name.contains('s')
            ),
            "{sent:?}"
        );
    }

    #[test]
    fn a_member_can_only_open_a_project_from_its_menu() {
        let shelves = shelves();
        let mut ui = simulator(with_server(Shelves::Loaded(&shelves), false, None, ""));

        assert!(crate::testing::right_click(&mut ui, "Atlas"));

        assert!(ui.find("Open").is_ok());
        assert!(ui.find("Delete…").is_err());
    }

    #[test]
    fn each_organization_has_the_way_to_its_archive_also_without_a_project() {
        let shelves = shelves();
        for shown in [&shelves[..], &shelves[1..], &[]] {
            let mut ui = simulator(with_server(Shelves::Loaded(shown), true, None, ""));
            ui.click("Archive").unwrap();
            let first = organizations().remove(0);
            assert_eq!(
                archive_messages(messages(ui)),
                [ArchiveMessage::Open(first)]
            );
        }
    }

    #[test]
    fn a_project_of_the_computer_can_go_to_the_trash() {
        let place = tempfile::tempdir().unwrap();
        let folder = place.path().to_path_buf();
        let projects = [RecentProject {
            name: "The Press".to_owned(),
            folder: folder.clone(),
            opened: None,
            size: None,
        }];

        let ui = simulator(local(&projects, ""));
        let asked = archive_messages(from_menu(ui, "The Press", "Move to the trash…"));

        let name = "The Press".to_owned();
        let question = Question::Folder { name, folder };
        assert_eq!(asked, [ArchiveMessage::Ask(question)]);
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
            size: None,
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
                size: None,
            }];
            let mut ui = simulator(local(&projects, ""));

            assert!(crate::testing::right_click(&mut ui, "The Press"));

            assert_eq!(ui.find("Show in folder").is_ok(), shows);
        }
    }
}
