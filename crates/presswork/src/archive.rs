//! The archive of an organization, and the question before an item goes away (D509).

use std::path::PathBuf;

use iced::alignment::Vertical;
use iced::widget::{Column, Row, button, column, container, row, space};
use iced::{Element, Fill};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use presswork_api::{ItemState, ItemStateChange, Removal, RemovedItems};
use presswork_i18n::dates;
use presswork_ui::context_menu::Entry;
use presswork_ui::control::WithKeys as _;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{Look, dialog, dialog_button, scrollable, small_button, text};
use presswork_ui::{font, font_size, line_height, size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::right_click;
use crate::server_dialog::{Organization, Problem, problem_text};

const WIDTH: f32 = 620.0;
const HEIGHT: f32 = 320.0;
const ROW_HEIGHT: f32 = 42.0;
const SKELETON_ROWS: usize = 5;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 16] = [
    "archive-open",
    "archive-empty",
    "archive-archived",
    "archive-deleted",
    "archive-restore",
    "archive-close",
    "archive-move",
    "archive-delete",
    "archive-delete-cancel",
    "archive-delete-confirm",
    "archive-old-server",
    "archive-to-trash",
    "archive-trash-confirm",
    "archive-delete-archived",
    "archive-moved",
    "archive-draft",
];

/// A project or a package of an organization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Item {
    Project(Uuid),
    /// Without versions, it is the complete package.
    Package(String, Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Question {
    Project {
        organization: Organization,
        id: Uuid,
        name: String,
    },
    Package {
        organization: Organization,
        name: String,
    },
    /// The project with the next version of a package.
    Draft {
        organization: Organization,
        id: Uuid,
        package: String,
    },
    /// A folder on this computer goes to the trash of the system.
    Folder { name: String, folder: PathBuf },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Open(Organization),
    Close,
    Loaded(Uuid, Result<RemovedItems, Problem>),
    Set(Uuid, Item, ItemState),
    Done(Uuid, Item, ItemState, Result<(), Problem>),
    Ask(Question),
    Cancel,
    Confirm,
    /// The folder, and its name. An error leaves the folder where it is.
    Trashed(PathBuf, String, bool),
    /// The server does not have the open project anymore.
    Gone(Uuid),
}

#[derive(Debug)]
enum List {
    Loading,
    Loaded(RemovedItems),
    Failed(Problem),
}

/// The dialog with the items that are not in the lists.
#[derive(Debug)]
pub(crate) struct Archive {
    organization: Organization,
    administers: bool,
    list: List,
    problem: Option<Problem>,
}

impl Archive {
    pub(crate) fn new(organization: Organization, administers: bool) -> Self {
        Self {
            organization,
            administers,
            list: List::Loading,
            problem: None,
        }
    }

    pub(crate) fn organization(&self) -> Uuid {
        self.organization.id
    }

    /// If the server does not answer, the list from before stays.
    pub(crate) fn loaded(&mut self, result: Result<RemovedItems, Problem>) {
        match result {
            Ok(items) => self.list = List::Loaded(items),
            Err(_) if matches!(self.list, List::Loaded(_)) => {}
            Err(problem) => self.list = List::Failed(problem),
        }
    }

    pub(crate) fn set_problem(&mut self, problem: Option<Problem>) {
        self.problem = problem;
    }

    pub(crate) fn view<'a>(&'a self, localizer: &'a Localizer) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("organization", self.organization.name.clone());
        let list: Element<'a, Message> = match &self.list {
            List::Loading => skeleton(SKELETON_ROWS)
                .lines(2)
                .padding([gap::XS, gap::S])
                .gap(gap::XXS)
                .view(),
            List::Failed(problem) => note(list_problem(problem, localizer), Tone::Danger),
            List::Loaded(items) if items.projects.is_empty() && items.packages.is_empty() => {
                container(text(localizer.text("archive-empty")).style(style::muted))
                    .center(Fill)
                    .into()
            }
            List::Loaded(items) => scrollable(self.groups(items, localizer)).into(),
        };
        let problem = self
            .problem
            .as_ref()
            .map(|problem| note(problem_text(problem, localizer), Tone::Danger));
        let close = dialog_button(localizer.text("archive-close"), style::primary)
            .on_press(Message::Close)
            .with_keys();
        let foot = row![container(problem).width(Fill), close]
            .spacing(gap::S)
            .align_y(Vertical::Center);
        let card = column![
            title(localizer.format("archive-title", &args)),
            container(list).width(Fill).height(HEIGHT),
            foot
        ]
        .spacing(gap::L);
        dialog(
            container(card)
                .width(WIDTH)
                .padding(gap::XL)
                .style(style::popup),
        )
    }

    fn groups<'a>(
        &'a self,
        items: &'a RemovedItems,
        localizer: &'a Localizer,
    ) -> Column<'a, Message> {
        let groups = [
            (ItemState::Archived, "archive-archived"),
            (ItemState::Deleted, "archive-deleted"),
        ]
        .into_iter()
        .filter_map(|(state, id)| {
            let projects = items
                .projects
                .iter()
                .filter(|project| project.removal.state == state)
                .map(|project| Shown {
                    icon: if project.is_draft {
                        Icon::Package
                    } else {
                        Icon::BookOpen
                    },
                    name: &project.name,
                    about: project.is_draft.then(|| localizer.text("archive-draft")),
                    removal: &project.removal,
                    item: Item::Project(project.id),
                });
            let packages = items
                .packages
                .iter()
                .filter(|package| package.removal.state == state)
                .map(|package| Shown {
                    icon: Icon::Package,
                    name: &package.name,
                    about: Some(localizer.list(&package.versions)),
                    removal: &package.removal,
                    item: Item::Package(package.name.clone(), package.versions.clone()),
                });
            let mut shown: Vec<_> = projects.chain(packages).collect();
            if shown.is_empty() {
                return None;
            }
            shown.sort_by_key(|shown| std::cmp::Reverse(shown.removal.at));
            let title = container(
                text(localizer.text(id))
                    .font(font::UI_SEMIBOLD)
                    .size(font_size::SMALL)
                    .style(style::muted),
            )
            .padding([0.0, gap::S]);
            let rows = shown.into_iter().map(|shown| self.row(shown, localizer));
            Some(column![title].extend(rows).spacing(gap::XXS).into())
        });
        column(groups).spacing(gap::L)
    }

    fn row<'a>(&'a self, shown: Shown<'a>, localizer: &'a Localizer) -> Element<'a, Message> {
        let organization = self.organization.id;
        let about_item = shown
            .about
            .map(|about| line(about).size(font_size::SMALL).style(style::muted));
        let name = row![line(shown.name).font(font::UI_SEMIBOLD)]
            .push(about_item)
            .spacing(gap::S)
            .align_y(Vertical::Center);
        let about = line(removal_text(shown.removal, localizer))
            .size(font_size::SMALL)
            .style(style::muted);
        let restore = self.administers.then(|| {
            small_button(localizer.text("archive-restore"), style::secondary).on_press(
                Message::Set(organization, shown.item.clone(), ItemState::Active),
            )
        });
        let row = container(
            row![
                icon(shown.icon).size(size::ICON).style(style::muted),
                column![name, about].spacing(gap::XXS).width(Fill)
            ]
            .push(restore)
            .spacing(gap::M)
            .align_y(Vertical::Center),
        )
        .height(ROW_HEIGHT)
        .padding([gap::XS, gap::S])
        .align_y(Vertical::Center);
        if !self.administers || shown.removal.state != ItemState::Archived {
            return row.into();
        }
        let item = shown.item;
        right_click::row_menu(row, format!("{item:?}"), localizer, move |localizer| {
            let delete = Message::Set(organization, item.clone(), ItemState::Deleted);
            vec![right_click::entry(
                localizer,
                Icon::Trash2,
                "archive-delete-archived",
                delete,
            )]
        })
    }
}

struct Shown<'a> {
    icon: Icon,
    name: &'a str,
    /// The versions of a package, or the word for a draft.
    about: Option<String>,
    removal: &'a Removal,
    item: Item,
}

fn list_problem(problem: &Problem, localizer: &Localizer) -> String {
    match problem {
        Problem::Status(404) => localizer.text("archive-old-server"),
        problem => problem_text(problem, localizer),
    }
}

fn removal_text(removal: &Removal, localizer: &Localizer) -> String {
    let (now, zone) = (Timestamp::now(), TimeZone::system());
    let mut args = FluentArgs::new();
    args.set("date", dates::day_of(localizer, removal.at, now, &zone));
    args.set(
        "person",
        removal.by_name.clone().unwrap_or_else(|| "none".to_owned()),
    );
    match removal.until {
        Some(until) => {
            args.set("until", dates::day_of(localizer, until, now, &zone));
            localizer.format("archive-deleted-by", &args)
        }
        None => localizer.format("archive-archived-by", &args),
    }
}

fn note<'a>(words: String, tone: Tone) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::tone(tone))
        .into()
}

fn title<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .font(font::UI_SEMIBOLD)
        .size(font_size::LARGE)
        .line_height(line_height::LARGE)
        .into()
}

/// The small command at the end of the title of a list.
pub(crate) fn open_button<'a>(
    localizer: &Localizer,
    organization: Organization,
) -> iced::widget::Button<'a, Message> {
    button(text(localizer.text("archive-open")).size(font_size::SMALL))
        .padding(0)
        .style(style::link)
        .on_press(Message::Open(organization))
}

/// The two commands of an administrator in the menu of a row.
pub(crate) fn entries<M>(
    localizer: &Localizer,
    archive: Message,
    delete: Message,
    message: impl Fn(Message) -> M,
) -> [Entry<M>; 2] {
    [
        right_click::entry(localizer, Icon::Archive, "archive-move", message(archive)).group(),
        right_click::entry(localizer, Icon::Trash2, "archive-delete", message(delete)),
    ]
}

impl Question {
    pub(crate) fn view<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        let (title_id, body_id, confirm_id, name) = match self {
            Self::Project { name, .. } => (
                "archive-delete-project",
                "archive-delete-body",
                "archive-delete-confirm",
                name,
            ),
            Self::Package { name, .. } => (
                "archive-delete-package",
                "archive-delete-body",
                "archive-delete-confirm",
                name,
            ),
            Self::Draft { package, .. } => (
                "archive-delete-draft",
                "archive-delete-draft-body",
                "archive-delete-confirm",
                package,
            ),
            Self::Folder { name, .. } => (
                "archive-trash-title",
                "archive-trash-body",
                "archive-trash-confirm",
                name,
            ),
        };
        args.set("name", name.clone());
        match self {
            Self::Project { organization, .. }
            | Self::Package { organization, .. }
            | Self::Draft { organization, .. } => {
                args.set("organization", organization.name.clone());
                args.set("until", last_day(localizer));
            }
            Self::Folder { folder, .. } => {
                args.set("folder", crate::files::folder_text(folder));
            }
        }
        let answer = |id: &str, message, look: Look| -> Element<'a, Message> {
            dialog_button(localizer.text(id), look)
                .on_press(message)
                .with_keys()
        };
        let buttons: Row<'a, Message> = row![
            space::horizontal(),
            answer("archive-delete-cancel", Message::Cancel, style::secondary),
            answer(confirm_id, Message::Confirm, style::danger),
        ]
        .spacing(gap::S);
        let card = column![
            title(localizer.format(title_id, &args)),
            text(localizer.format(body_id, &args)).style(style::muted),
            space().height(gap::XS),
            buttons,
        ]
        .spacing(gap::S);
        dialog(
            container(card)
                .padding(gap::L)
                .width(size::DIALOG)
                .style(style::popup),
        )
    }
}

/// The server keeps an item that a person deletes today until this day.
fn last_day(localizer: &Localizer) -> String {
    let today = jiff::ZonedDateTime::now().date();
    let last = today.checked_add(1.year()).unwrap_or(today);
    dates::day(localizer, last, today)
}

impl Item {
    pub(crate) fn change(&self, state: ItemState) -> ItemStateChange {
        let versions = match self {
            Self::Project(_) => Vec::new(),
            Self::Package(_, versions) => versions.clone(),
        };
        ItemStateChange { state, versions }
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_api::{RemovedPackage, RemovedProject};

    use super::*;
    use crate::testing::{from_menu, right_click, waits};

    const PRESS: Uuid = Uuid::from_u128(1);
    const ATLAS: Uuid = Uuid::from_u128(2);

    fn english() -> &'static Localizer {
        Box::leak(Box::new(Localizer::english()))
    }

    fn press() -> Organization {
        Organization {
            id: PRESS,
            name: "Field Press".to_owned(),
        }
    }

    fn removal(state: ItemState) -> Removal {
        Removal {
            state,
            at: "2024-03-09T12:00:00Z".parse().unwrap(),
            by_name: Some("Ann".to_owned()),
            until: (state == ItemState::Deleted).then(|| "2025-03-09T12:00:00Z".parse().unwrap()),
        }
    }

    fn items() -> RemovedItems {
        RemovedItems {
            projects: vec![RemovedProject {
                id: ATLAS,
                name: "Atlas".to_owned(),
                removal: removal(ItemState::Archived),
                is_draft: false,
            }],
            packages: vec![RemovedPackage {
                name: "letterhead".to_owned(),
                versions: vec!["1.1.0".to_owned(), "1.0.0".to_owned()],
                removal: removal(ItemState::Deleted),
            }],
        }
    }

    fn archive(administers: bool, result: Result<RemovedItems, Problem>) -> Archive {
        let mut archive = Archive::new(press(), administers);
        archive.loaded(result);
        archive
    }

    fn shows(archive: &Archive, words: &str) -> bool {
        simulator(archive.view(english())).find(words).is_ok()
    }

    #[test]
    fn each_text_is_in_the_english_messages() {
        for id in TEXT_IDS {
            assert_ne!(english().text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_archive_names_the_person_and_the_last_day_of_a_deleted_item() {
        let archive = archive(true, Ok(items()));

        for words in [
            "Archive of Field Press",
            "Archived",
            "Atlas",
            "Archived by Ann, March 9, 2024",
            "Deleted",
            "letterhead",
            "1.1.0 and 1.0.0",
            "Kept until March 9, 2025. Deleted by Ann.",
        ] {
            assert!(shows(&archive, words), "{words} does not show");
        }
    }

    #[test]
    fn only_an_administrator_can_restore_an_item() {
        let archive = archive(true, Ok(items()));
        let mut ui = simulator(archive.view(english()));
        ui.click("Restore").unwrap();
        let messages: Vec<_> = ui.into_messages().collect();
        let restored = Message::Set(PRESS, Item::Project(ATLAS), ItemState::Active);
        assert_eq!(messages, [restored]);

        let archive = self::archive(false, Ok(items()));
        assert!(shows(&archive, "Atlas"));
        assert!(!shows(&archive, "Restore"));
        assert!(!right_click(
            &mut simulator(archive.view(english())),
            "Atlas"
        ));
    }

    #[test]
    fn an_archived_item_can_go_away_from_its_menu() {
        let archive = archive(true, Ok(items()));

        let messages = from_menu(simulator(archive.view(english())), "Atlas", "Delete");

        let deleted = Message::Set(PRESS, Item::Project(ATLAS), ItemState::Deleted);
        assert_eq!(messages, [deleted]);
        assert!(!right_click(
            &mut simulator(archive.view(english())),
            "letterhead"
        ));
    }

    #[test]
    fn the_archive_shows_how_far_its_list_is() {
        assert!(waits(Archive::new(press(), true).view(english())));
        let empty = archive(true, Ok(RemovedItems::default()));
        assert!(shows(&empty, "The archive is empty."));
        let old = archive(true, Err(Problem::Status(404)));
        let words = "This server has an older version of Presswork, without an archive.";
        assert!(shows(&old, words));
    }

    #[test]
    fn a_failed_answer_leaves_the_list_and_a_refused_change_has_a_note() {
        let mut archive = archive(true, Ok(items()));

        archive.loaded(Err(Problem::Unreachable));
        archive.set_problem(Some(Problem::Status(502)));

        assert!(shows(&archive, "Atlas"));
        let words = "The server answered with the status 502.";
        assert!(shows(&archive, words));
    }

    #[test]
    fn the_question_names_the_item_and_what_occurs_to_it() {
        let until = last_day(english());
        let project = Question::Project {
            organization: press(),
            id: ATLAS,
            name: "Atlas".to_owned(),
        };
        let folder = Question::Folder {
            name: "Atlas".to_owned(),
            folder: PathBuf::from("/books/atlas"),
        };
        let body = format!(
            "It goes away for each person in Field Press. An administrator can restore it from the archive until {until}."
        );
        for (question, title, body, confirm) in [
            (
                project,
                "Delete the project “Atlas”?",
                body.as_str(),
                "Delete",
            ),
            (
                folder,
                "Move “Atlas” to the trash?",
                "The folder /books/atlas goes to the trash of the system with all its files. You can restore it from there.",
                "Move to the trash",
            ),
        ] {
            let mut ui = simulator(question.view(english()));
            assert!(ui.find(title).is_ok());
            assert!(ui.find(body).is_ok(), "{body} does not show");
            ui.click("Cancel").unwrap();
            ui.click(confirm).unwrap();
            let messages: Vec<_> = ui.into_messages().collect();
            assert_eq!(messages, [Message::Cancel, Message::Confirm]);
        }
    }

    #[test]
    fn a_change_of_a_package_names_its_versions() {
        let versions = vec!["1.0.0".to_owned()];
        let package = Item::Package("letterhead".to_owned(), versions.clone());

        assert_eq!(package.change(ItemState::Active).versions, versions);
        let project = Item::Project(ATLAS).change(ItemState::Archived);
        assert_eq!(
            (project.state, project.versions.len()),
            (ItemState::Archived, 0)
        );
    }
}
