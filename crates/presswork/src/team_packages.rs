//! The packages in the Packages tab that an organization keeps on its server.

use std::path::PathBuf;

use iced::Element;
use iced::alignment::Vertical;
use iced::widget::{Column, button, column, row};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use presswork_api::{ItemState, TeamPackage};
use presswork_client::ClientError;
use presswork_i18n::{dates, fold};
use presswork_package::{PackageError, version_numbers};
use presswork_typst::PackageName;
use presswork_ui::confirm::confirms;
use presswork_ui::context_menu::{Entry, context_menu};
use presswork_ui::icon::Icon;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog_button, pick_list, small_button, text};
use presswork_ui::{font, font_size, line_height, space as gap};
use uuid::Uuid;

use crate::archive::{self, Item, Message as ArchiveMessage, Question};
use crate::i18n::{FluentArgs, Localizer};
use crate::own_packages::Own;
use crate::packages_view::{Message, hairline, in_list, note_line, section};
use crate::right_click::entry;
use crate::server_dialog::{self, Problem};
use crate::tool_header;

/// The namespace in which a book imports the packages of a team.
const NAMESPACE: &str = "local";

/// An organization of the person who uses Presswork.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Organization {
    pub(crate) id: Uuid,
    pub(crate) name: String,
    /// The person can publish and delete packages.
    pub(crate) manages: bool,
}

impl Organization {
    fn on_server(&self) -> server_dialog::Organization {
        server_dialog::Organization {
            id: self.id,
            name: self.name.clone(),
        }
    }
}

/// The project with the next version of a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DraftProject {
    pub(crate) id: Uuid,
    pub(crate) organization: Uuid,
    pub(crate) package: String,
}

#[derive(Debug)]
struct Team {
    organization: Organization,
    list: List,
    /// The app asked the server for the list.
    is_asked: bool,
}

#[derive(Debug)]
enum List {
    Loading,
    Loaded(Vec<TeamPackage>),
    Failed(Problem),
}

#[derive(Debug, Default)]
pub(crate) struct Teams {
    list: Vec<Team>,
    publishing: Option<Publishing>,
    /// The version that goes after one more click.
    deleting: Option<Uuid>,
    problem: Option<Problem>,
    drafts: Vec<DraftProject>,
    /// The version whose draft opens now.
    opening: Option<Uuid>,
    /// The packages in the pages of the open book.
    used: Vec<PackageName>,
}

#[derive(Debug)]
struct Publishing {
    folder: PathBuf,
    problem: Option<PublishProblem>,
}

/// The reason why a package did not go to the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PublishProblem {
    /// The text and its detail.
    Package(&'static str, String),
    Taken,
    Server(Problem),
}

impl From<PackageError> for PublishProblem {
    fn from(error: PackageError) -> Self {
        let (id, detail) = match error {
            PackageError::NoManifest => ("package-no-manifest", String::new()),
            PackageError::InvalidManifest(detail) => ("package-manifest", detail),
            PackageError::InvalidName(name) => ("package-name", name),
            PackageError::InvalidVersion(version) => ("package-version", version),
            PackageError::NoEntrypoint(file) => ("package-no-entrypoint", file),
            PackageError::InvalidPattern(detail) => ("package-exclude", detail),
            PackageError::TooLarge { .. } => ("package-too-large", String::new()),
            other => ("package-not-read", other.to_string()),
        };
        Self::Package(id, detail)
    }
}

impl From<ClientError> for PublishProblem {
    fn from(error: ClientError) -> Self {
        match error {
            ClientError::Refused { code, .. } if code == "conflict" => Self::Taken,
            error => Self::Server(server_dialog::problem(error)),
        }
    }
}

impl PublishProblem {
    pub(crate) fn text(&self, localizer: &Localizer) -> String {
        match self {
            Self::Package(id, detail) => {
                let mut args = FluentArgs::new();
                args.set("detail", detail.clone());
                localizer.format(id, &args)
            }
            Self::Taken => localizer.text("packages-version-taken"),
            Self::Server(problem) => server_dialog::problem_text(problem, localizer),
        }
    }
}

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 22] = [
    "package-no-manifest",
    "package-manifest",
    "package-name",
    "package-version",
    "package-no-entrypoint",
    "package-exclude",
    "package-too-large",
    "package-not-read",
    "packages-version-taken",
    "packages-published-by",
    "packages-published",
    "packages-publish",
    "packages-team-has-version",
    "packages-team-none",
    "packages-delete",
    "packages-keep",
    "packages-confirm-delete",
    "packages-team-failed",
    "packages-use",
    "packages-edit",
    "packages-draft",
    "packages-delete-draft",
];

/// A version in the list of versions of a package.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    id: Uuid,
    number: String,
}

impl std::fmt::Display for Version {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.number)
    }
}

impl Team {
    fn packages(&self) -> &[TeamPackage] {
        match &self.list {
            List::Loaded(packages) => packages,
            List::Loading | List::Failed(_) => &[],
        }
    }

    /// Without this, the archive of a team is not in reach after its last package goes there.
    fn has_archive(&self, query: &str) -> bool {
        let is_loaded = matches!(self.list, List::Loaded(_));
        let can_have_items = self.organization.manages || !self.packages().is_empty();
        query.trim().is_empty() && is_loaded && can_have_items
    }

    /// The newest version of each package that agrees with the search.
    fn search(&self, query: &str) -> impl Iterator<Item = &TeamPackage> {
        let packages = self.packages();
        packages
            .iter()
            .enumerate()
            .filter_map(move |(at, package)| {
                let is_newest = at == 0 || packages[at - 1].name != package.name;
                (is_newest && !package.is_archived && matches(package, query)).then_some(package)
            })
    }
}

fn matches(package: &TeamPackage, query: &str) -> bool {
    let about = package.description.as_deref().unwrap_or_default();
    let words = fold(&format!("{} {about}", package.name));
    query
        .split_whitespace()
        .all(|word| words.contains(&fold(word)))
}

fn import_line(package: &TeamPackage) -> String {
    format!("#import \"{}\"", name_of(package))
}

fn name_of(package: &TeamPackage) -> PackageName {
    PackageName {
        namespace: NAMESPACE.to_owned(),
        name: package.name.clone(),
        version: package.version.clone(),
    }
}

impl Teams {
    /// The organizations of the person can change while the tab is open.
    pub(crate) fn set(&mut self, organizations: Vec<Organization>) {
        let mut known = std::mem::take(&mut self.list);
        self.list = organizations
            .into_iter()
            .map(|organization| {
                let before = known
                    .iter()
                    .position(|team| team.organization.id == organization.id)
                    .map(|at| known.swap_remove(at));
                match before {
                    Some(team) => Team {
                        organization,
                        ..team
                    },
                    None => Team {
                        organization,
                        list: List::Loading,
                        is_asked: false,
                    },
                }
            })
            .collect();
    }

    pub(crate) fn organizations(&self) -> Vec<Uuid> {
        self.list.iter().map(|team| team.organization.id).collect()
    }

    pub(crate) fn asks(&mut self, organization: Uuid) {
        if let Some(team) = self.team_mut(organization) {
            team.is_asked = true;
        }
    }

    /// The organizations whose list the app did not ask for.
    pub(crate) fn not_asked(&self) -> Vec<Uuid> {
        let teams = self.list.iter().filter(|team| !team.is_asked);
        teams.map(|team| team.organization.id).collect()
    }

    pub(crate) fn set_drafts(&mut self, drafts: Vec<DraftProject>) {
        self.drafts = drafts;
    }

    pub(crate) fn draft_of(&self, package: &TeamPackage) -> Option<Uuid> {
        let mut drafts = self.drafts.iter();
        let draft = drafts.find(|draft| {
            draft.organization == package.organization_id && draft.package == package.name
        })?;
        Some(draft.id)
    }

    pub(crate) fn opens_draft(&mut self, version: Option<Uuid>) {
        self.opening = version;
        self.problem = None;
    }

    pub(crate) fn set_problem(&mut self, problem: Problem) {
        self.problem = Some(problem);
    }

    pub(crate) fn set_used(&mut self, used: Vec<PackageName>) {
        self.used = used;
    }

    pub(crate) fn name_of(&self, id: Uuid) -> Option<PackageName> {
        self.package(id).map(name_of)
    }

    /// The versions of a package that an organization has now, with the newest one first.
    pub(crate) fn versions(&self, organization: Uuid, name: &str) -> Vec<&str> {
        let team = self
            .list
            .iter()
            .find(|team| team.organization.id == organization);
        team.map_or(&[][..], Team::packages)
            .iter()
            .filter(|package| package.name == name && !package.is_archived)
            .map(|package| package.version.as_str())
            .collect()
    }

    /// The newest version of each package that the open book uses in an older version.
    pub(crate) fn newer(&self) -> impl Iterator<Item = (&PackageName, PackageName)> {
        self.used.iter().filter_map(|used| {
            let newest = self.list.iter().find_map(|team| {
                let packages = team.packages().iter();
                packages
                    .filter(|package| !package.is_archived)
                    .find(|package| package.name == used.name)
            })?;
            let is_newer = version_numbers(&newest.version) > version_numbers(&used.version);
            is_newer.then(|| (used, name_of(newest)))
        })
    }

    /// The first list of an organization did not come yet.
    pub(crate) fn is_loading(&self) -> bool {
        self.list
            .iter()
            .any(|team| matches!(team.list, List::Loading))
    }

    pub(crate) fn wait_for(&mut self, organization: Uuid) {
        if let Some(team) = self.team_mut(organization) {
            team.list = List::Loading;
        }
    }

    /// If the server does not answer, the list from before stays.
    pub(crate) fn loaded(&mut self, organization: Uuid, result: Result<Vec<TeamPackage>, Problem>) {
        let Some(team) = self.team_mut(organization) else {
            return;
        };
        match result {
            Ok(packages) => team.list = List::Loaded(packages),
            Err(_) if matches!(team.list, List::Loaded(_)) => {}
            Err(problem) => team.list = List::Failed(problem),
        }
    }

    fn team_mut(&mut self, organization: Uuid) -> Option<&mut Team> {
        self.list
            .iter_mut()
            .find(|team| team.organization.id == organization)
    }

    fn found(&self, id: Uuid) -> Option<(&Team, &TeamPackage)> {
        self.list.iter().find_map(|team| {
            let package = team.packages().iter().find(|package| package.id == id)?;
            Some((team, package))
        })
    }

    pub(crate) fn package(&self, id: Uuid) -> Option<&TeamPackage> {
        self.found(id).map(|(_, package)| package)
    }

    pub(crate) fn named(&self, name: &PackageName) -> Option<Uuid> {
        if name.namespace != NAMESPACE {
            return None;
        }
        self.list
            .iter()
            .flat_map(Team::packages)
            .find(|package| package.name == name.name && package.version == name.version)
            .map(|package| package.id)
    }

    pub(crate) fn publish(&mut self, folder: PathBuf) {
        self.publishing = Some(Publishing {
            folder,
            problem: None,
        });
    }

    pub(crate) fn published(&mut self, result: Result<TeamPackage, PublishProblem>) {
        match result {
            Ok(package) => {
                self.publishing = None;
                let Some(team) = self.team_mut(package.organization_id) else {
                    return;
                };
                if let List::Loaded(packages) = &mut team.list
                    && !packages.iter().any(|known| known.id == package.id)
                {
                    let at = packages
                        .iter()
                        .position(|known| order(known) > order(&package))
                        .unwrap_or(packages.len());
                    packages.insert(at, package);
                }
            }
            Err(problem) => {
                if let Some(publishing) = &mut self.publishing {
                    publishing.problem = Some(problem);
                }
            }
        }
    }

    pub(crate) fn ask_delete(&mut self, version: Option<Uuid>) {
        self.deleting = version;
        self.problem = None;
    }

    pub(crate) fn deleted(&mut self, version: Uuid, result: Result<(), Problem>) {
        self.deleting = None;
        match result {
            Ok(()) => {
                for team in &mut self.list {
                    if let List::Loaded(packages) = &mut team.list {
                        packages.retain(|package| package.id != version);
                    }
                }
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    /// A group for each organization that has a package for this search.
    pub(crate) fn groups<'a>(
        &'a self,
        query: &str,
        selected: Option<Uuid>,
        localizer: &'a Localizer,
    ) -> Option<Column<'a, Message>> {
        let selected = selected.and_then(|id| self.package(id));
        let mut groups = Vec::new();
        for team in &self.list {
            let title = || team_title(&team.organization, localizer);
            if let List::Failed(problem) = &team.list {
                let mut args = FluentArgs::new();
                args.set("error", server_dialog::problem_text(problem, localizer));
                let again = small_button(localizer.text("packages-retry"), style::secondary)
                    .on_press(Message::LoadTeam(team.organization.id));
                groups.push(
                    column![
                        title(),
                        note_line(localizer.format("packages-team-failed", &args)),
                        tool_header::inset(again)
                    ]
                    .spacing(gap::S),
                );
                continue;
            }
            let mut found = team.search(query).peekable();
            if found.peek().is_none() {
                if team.has_archive(query) {
                    let none = note_line(localizer.text("packages-team-none"));
                    groups.push(column![title(), none].spacing(gap::S));
                }
                continue;
            }
            let rows = found.map(|package| {
                let is_selected = selected.is_some_and(|selected| {
                    selected.organization_id == package.organization_id
                        && selected.name == package.name
                });
                self.package_row(team, package, is_selected, localizer)
            });
            groups.push(column![title()].extend(rows).spacing(gap::XXS));
        }
        if groups.is_empty() {
            return None;
        }
        let groups = groups.into_iter().map(|group| {
            group
                .push(iced::widget::container(hairline()).padding([gap::S, 0.0]))
                .into()
        });
        Some(Column::with_children(groups).spacing(gap::XXS))
    }

    fn package_row<'a>(
        &'a self,
        team: &'a Team,
        package: &'a TeamPackage,
        selected: bool,
        localizer: &'a Localizer,
    ) -> Element<'a, Message> {
        let row = in_list(
            package.name.as_str(),
            Some(package.version.as_str()),
            package.description.as_deref(),
            false,
            selected,
        )
        .on_press(Message::SelectVersion(package.id));
        context_menu(row, package.id, move || {
            self.entries(team, package, localizer)
        })
        .into()
    }

    fn entries(
        &self,
        team: &Team,
        package: &TeamPackage,
        localizer: &Localizer,
    ) -> Vec<Entry<Message>> {
        let line = import_line(package);
        let insert = Message::Insert(line.clone());
        let mut entries = vec![
            entry(localizer, Icon::TextCursorInput, "packages-insert", insert),
            entry(localizer, Icon::Copy, "packages-copy", Message::Copy(line)),
        ];
        if let Some(address) = &package.repository {
            let open = Message::Link(address.clone());
            entries.push(entry(localizer, Icon::ExternalLink, "packages-repository", open).group());
        }
        let draft = self.draft_of(package);
        if team.organization.manages || draft.is_some() {
            let edit = Message::Edit(package.id);
            entries.push(entry(localizer, Icon::Pencil, "packages-edit", edit).group());
        }
        if !team.organization.manages {
            return entries;
        }
        let organization = team.organization.on_server();
        if let Some(id) = draft {
            let question = Question::Draft {
                organization: organization.clone(),
                id,
                package: package.name.clone(),
            };
            entries.push(entry(
                localizer,
                Icon::Trash2,
                "packages-delete-draft",
                Message::Archive(ArchiveMessage::Ask(question)),
            ));
        }
        let archived = ArchiveMessage::Set(
            organization.id,
            Item::Package(package.name.clone(), Vec::new()),
            ItemState::Archived,
        );
        let deleted = ArchiveMessage::Ask(Question::Package {
            organization,
            name: package.name.clone(),
        });
        entries.extend(archive::entries(
            localizer,
            archived,
            deleted,
            Message::Archive,
        ));
        entries
    }

    /// All but the README.
    pub(crate) fn details<'a>(
        &'a self,
        id: Uuid,
        localizer: &Localizer,
    ) -> Option<Element<'a, Message>> {
        let (team, package) = self.found(id)?;
        let mut content = column![title(team, package)]
            .push(package.description.as_deref().map(text))
            .spacing(gap::S);
        let work = self
            .draft_of(package)
            .map(|_| localizer.text("packages-draft"));
        for fact in facts(package, localizer).into_iter().chain(work) {
            content = content.push(text(fact).size(font_size::SMALL).style(style::muted));
        }
        let line = import_line(package);
        let mut actions = row![
            dialog_button(localizer.text("packages-insert"), style::primary)
                .on_press(Message::Insert(line.clone())),
            confirms(
                dialog_button(localizer.text("packages-copy"), style::secondary)
                    .on_press(Message::Copy(line))
            )
        ]
        .spacing(gap::S);
        if self.used.iter().any(|used| used.name == package.name)
            && !self.used.contains(&name_of(package))
        {
            actions = actions.push(
                dialog_button(localizer.text("packages-use"), style::secondary)
                    .on_press(Message::Use(package.id)),
            );
        }
        let has_draft = self.draft_of(package).is_some();
        if team.organization.manages || has_draft {
            let edit = self.opening.is_none().then_some(Message::Edit(package.id));
            actions = actions.push(
                dialog_button(localizer.text("packages-edit"), style::secondary)
                    .on_press_maybe(edit),
            );
        }
        if let Some(address) = &package.repository {
            actions = actions.push(
                dialog_button(localizer.text("packages-repository"), style::link)
                    .on_press(Message::Link(address.clone())),
            );
        }
        let delete = team
            .organization
            .manages
            .then(|| self.delete_row(package, localizer));
        let problem = self.problem.as_ref().map(|problem| {
            text(server_dialog::problem_text(problem, localizer))
                .size(font_size::SMALL)
                .style(style::tone(Tone::Danger))
        });
        let content = content
            .push(actions.wrap().vertical_spacing(gap::S))
            .push(delete)
            .push(problem);
        Some(content.into())
    }

    fn delete_row<'a>(&self, package: &TeamPackage, localizer: &Localizer) -> Element<'a, Message> {
        if self.deleting != Some(package.id) {
            return button(text(localizer.text("packages-delete")).size(font_size::SMALL))
                .padding(0)
                .style(style::link)
                .on_press(Message::AskDelete(package.id))
                .into();
        }
        let mut args = FluentArgs::new();
        args.set("version", package.version.clone());
        row![
            small_button(localizer.text("packages-keep"), style::secondary)
                .on_press(Message::KeepVersion),
            small_button(
                localizer.format("packages-confirm-delete", &args),
                style::danger
            )
            .on_press(Message::DeleteVersion(package.id)),
        ]
        .spacing(gap::S)
        .wrap()
        .into()
    }

    /// The organizations that can get this package of the person.
    pub(crate) fn takers<'a>(
        &'a self,
        own: &'a Own,
    ) -> impl Iterator<Item = (&'a Organization, bool)> {
        let name = own
            .package_name()
            .filter(|name| name.namespace == NAMESPACE);
        self.list
            .iter()
            .filter(|team| team.organization.manages && matches!(team.list, List::Loaded(_)))
            .filter_map(move |team| {
                let name = name?;
                let has_it = team
                    .packages()
                    .iter()
                    .any(|known| known.name == name.name && known.version == name.version);
                Some((&team.organization, has_it))
            })
    }

    /// The buttons that publish a package of the person.
    pub(crate) fn publish_row<'a>(
        &'a self,
        own: &'a Own,
        localizer: &Localizer,
    ) -> Option<Element<'a, Message>> {
        let here = self
            .publishing
            .as_ref()
            .filter(|publishing| publishing.folder == own.folder);
        let is_busy = self
            .publishing
            .as_ref()
            .is_some_and(|publishing| publishing.problem.is_none());
        let mut rows = Vec::new();
        for (organization, has_it) in self.takers(own) {
            let mut args = FluentArgs::new();
            args.set("team", organization.name.clone());
            rows.push(if has_it {
                text(localizer.format("packages-team-has-version", &args))
                    .size(font_size::SMALL)
                    .style(style::muted)
                    .into()
            } else {
                let publish = Message::Publish(own.folder.clone(), organization.id);
                small_button(
                    localizer.format("packages-publish", &args),
                    style::secondary,
                )
                .on_press_maybe((!is_busy).then_some(publish))
                .into()
            });
        }
        if rows.is_empty() {
            return None;
        }
        let problem = here
            .and_then(|publishing| publishing.problem.as_ref())
            .map(|problem| {
                text(problem.text(localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger))
            });
        Some(
            Column::with_children(rows)
                .push(problem)
                .spacing(gap::S)
                .into(),
        )
    }
}

fn title<'a>(team: &'a Team, package: &'a TeamPackage) -> Element<'a, Message> {
    let versions: Vec<Version> = team
        .packages()
        .iter()
        .filter(|known| known.name == package.name)
        .map(|known| Version {
            id: known.id,
            number: known.version.clone(),
        })
        .collect();
    let name = text(&package.name)
        .font(font::UI_SEMIBOLD)
        .size(font_size::TITLE)
        .line_height(line_height::TITLE);
    let version: Element<'a, Message> = if versions.len() > 1 {
        let shown = versions
            .iter()
            .find(|version| version.id == package.id)
            .cloned();
        pick_list(versions, shown, |version| {
            Message::SelectVersion(version.id)
        })
        .text_size(font_size::SMALL)
        .padding([gap::XXS, gap::S])
        .style(style::choice)
        .menu_style(style::choices)
        .into()
    } else {
        text(&package.version).style(style::muted).into()
    };
    row![name, version]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
}

/// The server gives the packages in the sequence of their names, with the newest version first.
fn order(package: &TeamPackage) -> (String, std::cmp::Reverse<Vec<u64>>) {
    let numbers = package
        .version
        .split('.')
        .map(|part| part.parse().unwrap_or_default())
        .collect();
    (package.name.clone(), std::cmp::Reverse(numbers))
}

fn facts(package: &TeamPackage, localizer: &Localizer) -> Vec<String> {
    let mut facts = Vec::new();
    let mut args = FluentArgs::new();
    if !package.authors.is_empty() {
        args.set("authors", localizer.list(&package.authors));
        facts.push(localizer.format("packages-by", &args));
    }
    if let Some(license) = &package.license {
        args.set("license", license.clone());
        facts.push(localizer.format("packages-license", &args));
    }
    if let Some(compiler) = &package.compiler {
        args.set("version", compiler.clone());
        facts.push(localizer.format("packages-compiler", &args));
    }
    let date = dates::day_of(
        localizer,
        package.published_at,
        Timestamp::now(),
        &TimeZone::system(),
    );
    args.set("date", date);
    facts.push(match &package.published_by_name {
        Some(name) => {
            args.set("name", name.clone());
            localizer.format("packages-published-by", &args)
        }
        None => localizer.format("packages-published", &args),
    });
    facts
}

/// The name of the team, and the way to its archive.
fn team_title<'a>(organization: &Organization, localizer: &Localizer) -> Element<'a, Message> {
    let open = archive::open_button(localizer, organization.on_server());
    row![
        section(organization.name.clone(), None),
        Element::from(open).map(Message::Archive)
    ]
    .padding(iced::Padding::ZERO.right(gap::S))
    .align_y(Vertical::Center)
    .into()
}

#[cfg(test)]
mod tests {
    use iced_test::{Simulator, simulator};
    use presswork_toolchain::PackageFolders;

    use super::*;
    use crate::packages_view::{PackagesView, Request};
    use crate::testing::from_menu;

    const PRESS: Uuid = Uuid::from_u128(1);

    fn package(id: u128, name: &str, version: &str) -> TeamPackage {
        TeamPackage {
            id: Uuid::from_u128(id),
            organization_id: PRESS,
            name: name.to_owned(),
            version: version.to_owned(),
            description: Some(format!("The {name} of the press.")),
            authors: vec!["Ann".to_owned(), "Bob".to_owned()],
            license: None,
            repository: None,
            compiler: Some("0.15.0".to_owned()),
            size: 100,
            sha256: String::new(),
            published_by_name: Some("Ann Lee".to_owned()),
            published_at: "2001-03-04T12:00:00Z".parse().unwrap(),
            is_archived: false,
        }
    }

    fn organization(manages: bool) -> Organization {
        Organization {
            id: PRESS,
            name: "Field Press".to_owned(),
            manages,
        }
    }

    fn send(view: &mut PackagesView, message: Message) -> Option<Request> {
        view.update(message, None).1
    }

    /// The tab with three versions of two packages.
    fn listed(manages: bool) -> PackagesView {
        let mut view = PackagesView::default();
        view.set_teams(vec![organization(manages)]);
        let packages = vec![
            package(1, "ink", "0.1.0"),
            package(3, "paper", "1.10.0"),
            package(2, "paper", "1.9.0"),
        ];
        send(&mut view, Message::TeamLoaded(PRESS, Ok(packages)));
        view
    }

    fn english() -> &'static Localizer {
        Box::leak(Box::new(Localizer::english()))
    }

    fn simulate(view: &PackagesView) -> Simulator<'_, Message> {
        simulator(view.view(english(), &presswork_ui::theme::light()))
    }

    fn shows(view: &PackagesView, words: &str) -> bool {
        simulate(view).find(words).is_ok()
    }

    fn clicks(view: &PackagesView, words: &str) -> Vec<Message> {
        let mut ui = simulate(view);
        ui.click(words).unwrap();
        ui.into_messages().collect()
    }

    /// A package of the person, which this list shows first.
    fn with_own(view: &mut PackagesView, version: &str) -> (tempfile::TempDir, PathBuf) {
        let place = tempfile::tempdir().unwrap();
        let manifest = format!(
            "[package]\nname = \"paper\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n"
        );
        std::fs::write(place.path().join("typst.toml"), manifest).unwrap();
        std::fs::write(place.path().join("lib.typ"), "").unwrap();
        let mut folders = PackageFolders::default();
        folders.add(place.path()).unwrap();
        view.read_own(&folders, &[]);
        let folder = folders.folders()[0].clone();
        view.select_own(&folder);
        (place, folder)
    }

    #[test]
    fn each_text_is_in_the_english_messages() {
        for id in TEXT_IDS {
            assert_ne!(english().text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_team_has_a_group_with_the_newest_version_of_each_package() {
        let view = listed(false);

        for words in ["Field Press", "ink", "paper", "1.10.0", "Typst Universe"] {
            assert!(shows(&view, words), "{words} does not show");
        }
        assert!(!shows(&view, "1.9.0"));
    }

    #[test]
    fn the_search_finds_the_packages_of_the_team() {
        let mut view = listed(false);

        send(&mut view, Message::Query("INK".to_owned()));
        assert!(shows(&view, "ink"));
        assert!(!shows(&view, "paper"));

        send(&mut view, Message::Query("map".to_owned()));
        assert!(!shows(&view, "Field Press"));
    }

    #[test]
    fn a_click_on_a_package_shows_its_facts_and_asks_for_its_readme() {
        let mut view = listed(false);

        let clicked = clicks(&view, "paper");
        let [Message::SelectVersion(id)] = clicked.as_slice() else {
            panic!("{clicked:?}");
        };
        let request = send(&mut view, Message::SelectVersion(*id));

        assert!(matches!(request, Some(Request::TeamReadme(package)) if package.id == *id));
        for words in [
            "The paper of the press.",
            "By Ann and Bob",
            "Published by Ann Lee on March 4, 2001",
        ] {
            assert!(shows(&view, words), "{words} does not show");
        }
        let readme = Ok(Some("Paper for each book.".to_owned()));
        send(&mut view, Message::TeamReadme(*id, readme));
        assert!(view.has_readme(*id));
    }

    #[test]
    fn an_older_version_has_its_own_import_line() {
        let mut view = listed(false);

        send(&mut view, Message::SelectVersion(Uuid::from_u128(2)));

        let inserted = clicks(&view, "Insert import");
        assert!(
            matches!(inserted.as_slice(), [Message::Insert(line)] if line == "#import \"@local/paper:1.9.0\""),
            "{inserted:?}"
        );
    }

    #[test]
    fn the_groups_wait_for_the_first_list_and_an_old_list_stays() {
        let mut view = PackagesView::default();
        view.set_teams(vec![organization(false)]);
        assert!(!shows(&view, "Typst Universe"));

        send(
            &mut view,
            Message::TeamLoaded(PRESS, Err(Problem::Unreachable)),
        );
        assert!(shows(&view, "Field Press"));
        assert!(matches!(
            clicks(&view, "Try again").as_slice(),
            [Message::LoadTeam(PRESS)]
        ));

        let mut view = listed(false);
        view.set_teams(vec![organization(false)]);
        send(
            &mut view,
            Message::TeamLoaded(PRESS, Err(Problem::Unreachable)),
        );
        assert!(shows(&view, "paper"));
    }

    #[test]
    fn only_an_administrator_can_delete_a_version_and_presswork_asks_first() {
        let mut view = listed(false);
        send(&mut view, Message::SelectVersion(Uuid::from_u128(3)));
        assert!(!shows(&view, "Delete this version"));

        let mut view = listed(true);
        send(&mut view, Message::SelectVersion(Uuid::from_u128(3)));
        for message in clicks(&view, "Delete this version") {
            assert_eq!(send(&mut view, message), None);
        }
        assert!(shows(&view, "Keep the package"));
        let mut requests = Vec::new();
        for message in clicks(&view, "Delete version 1.10.0 for the team") {
            requests.extend(send(&mut view, message));
        }
        assert_eq!(requests, [Request::DeleteVersion(Uuid::from_u128(3))]);

        let gone = Message::VersionDeleted(Uuid::from_u128(3), Ok(()));
        send(&mut view, gone);
        assert!(shows(&view, "1.9.0"));
        assert!(!shows(&view, "Insert import"));
    }

    #[test]
    fn an_administrator_archives_and_deletes_a_package_from_its_menu() {
        let view = listed(true);
        let page = || simulate(&view);
        let organization = organization(true).on_server();
        let name = "paper".to_owned();

        let archived = from_menu(page(), "paper", "Move to the archive");
        let deleted = from_menu(page(), "paper", "Delete…");

        let item = Item::Package(name.clone(), Vec::new());
        assert!(matches!(
            archived.as_slice(),
            [Message::Archive(ArchiveMessage::Set(PRESS, set, ItemState::Archived))] if *set == item
        ));
        let question = Question::Package { organization, name };
        assert!(matches!(
            deleted.as_slice(),
            [Message::Archive(ArchiveMessage::Ask(asked))] if *asked == question
        ));
    }

    #[test]
    fn an_archived_package_is_not_in_the_list_but_its_version_stays_taken() {
        let mut view = listed(true);
        let archived = TeamPackage {
            is_archived: true,
            ..package(3, "paper", "1.10.0")
        };
        send(&mut view, Message::TeamLoaded(PRESS, Ok(vec![archived])));
        assert!(!shows(&view, "paper"));
        assert!(shows(&view, "No packages."));
        assert!(shows(&view, "Archive"));

        let (_place, _) = with_own(&mut view, "1.10.0");

        assert!(shows(&view, "Field Press has this version."));
        assert!(!shows(&view, "Publish to Field Press"));
    }

    #[test]
    fn a_team_without_packages_shows_only_to_its_administrators() {
        for manages in [true, false] {
            let mut view = PackagesView::default();
            view.set_teams(vec![organization(manages)]);
            send(&mut view, Message::TeamLoaded(PRESS, Ok(Vec::new())));

            assert_eq!(shows(&view, "Field Press"), manages);
            assert_eq!(shows(&view, "Archive"), manages);
        }
    }

    #[test]
    fn a_search_hides_a_team_without_a_result() {
        let mut view = listed(true);
        send(&mut view, Message::Query("zzz".to_owned()));

        assert!(!shows(&view, "Field Press"));
    }

    #[test]
    fn an_administrator_publishes_a_new_version_of_an_own_package() {
        let mut view = listed(true);
        let (_place, folder) = with_own(&mut view, "2.0.0");

        let clicked = clicks(&view, "Publish to Field Press");
        let [message] = clicked.as_slice() else {
            panic!("{clicked:?}");
        };
        let request = send(&mut view, message.clone());
        assert_eq!(request, Some(Request::Publish(folder, PRESS)));
        assert_eq!(clicks(&view, "Publish to Field Press").len(), 0);

        let published = package(9, "paper", "2.0.0");
        send(&mut view, Message::Published(Ok(published)));
        assert!(shows(&view, "Field Press has this version."));
        assert!(shows(&view, "2.0.0"));
    }

    #[test]
    fn a_refused_package_shows_the_reason_below_its_button() {
        let mut view = listed(true);
        let (_place, folder) = with_own(&mut view, "1.0.0");
        let broken = PackageError::InvalidManifest("no name".to_owned());

        for (problem, words) in [
            (
                PublishProblem::from(broken),
                "The typst.toml file is not correct: no name",
            ),
            (
                PublishProblem::Taken,
                "The team had this version before with different files. Give the package a new version number in typst.toml.",
            ),
        ] {
            send(&mut view, Message::Publish(folder.clone(), PRESS));
            send(&mut view, Message::Published(Err(problem)));
            assert!(shows(&view, words), "{words} does not show");
            assert_eq!(clicks(&view, "Publish to Field Press").len(), 1);
        }
    }

    #[test]
    fn a_member_and_a_package_that_the_team_has_get_no_button() {
        let mut view = listed(false);
        let (_place, _) = with_own(&mut view, "2.0.0");
        assert!(!shows(&view, "Publish to Field Press"));

        let mut view = listed(true);
        let (_place, _) = with_own(&mut view, "1.9.0");
        assert!(!shows(&view, "Publish to Field Press"));
        assert!(shows(&view, "Field Press has this version."));
    }
}
