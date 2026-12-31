use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::alignment::Vertical;
use iced::widget::{Button, Column, button, column, container, markdown, row, rule};
use iced::{Element, Fill, Task, Theme};
use presswork_api::TeamPackage;
use presswork_toolchain::{
    Compatibility, GitPackages, PackageEntry, PackageFolders, PackageIndex, PackageTests, Packages,
    readme_in_folder,
};
use presswork_typst::{PackageName, PageLayout};
use presswork_ui::confirm::confirms;
use presswork_ui::context_menu::context_menu;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::Tone;
use presswork_ui::widget::{dialog_button, scrollable};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, line_height, size, space as gap, style};
use uuid::Uuid;

use crate::archive::Message as ArchiveMessage;
use crate::git_packages::{GitMessage, GitRequest, Repositories};
use crate::i18n::{FluentArgs, Localizer};
use crate::own_packages::{self, Own};
use crate::right_click::entry as menu_entry;
use crate::server_dialog::Problem;
use crate::team_packages::{Organization, PublishProblem, Teams};
use crate::tool_header;

pub(crate) const SEARCH_INPUT: &str = "packages-search";
pub(crate) const ADD_FOLDER: &str = "packages-add-folder";
const ADD_REPOSITORY: &str = "packages-add-repository";
const NAMESPACE: &str = "preview";
const SHOWN: usize = 100;
const LIST_WIDTH: f32 = 240.0;

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Query(String),
    Loaded(Result<Arc<PackageIndex>, String>),
    Retry,
    Select(String),
    Readme {
        name: String,
        version: String,
        result: Result<Option<String>, String>,
    },
    Insert(String),
    Copy(String),
    Link(markdown::Uri),
    AddFolder,
    FolderPicked(Option<PathBuf>),
    SelectOwn(PathBuf),
    ShowFolder(PathBuf),
    RemoveFolder(PathBuf),
    LoadTeam(Uuid),
    TeamLoaded(Uuid, Result<Vec<TeamPackage>, Problem>),
    /// Selects a version of a package of a team.
    SelectVersion(Uuid),
    TeamReadme(Uuid, Result<Option<String>, String>),
    Publish(PathBuf, Uuid),
    Published(Result<TeamPackage, PublishProblem>),
    AskDelete(Uuid),
    KeepVersion,
    DeleteVersion(Uuid),
    VersionDeleted(Uuid, Result<(), Problem>),
    /// Opens the draft of the package, or makes one from this version.
    Edit(Uuid),
    /// The open book changes to this version.
    Use(Uuid),
    Git(GitMessage),
    Archive(ArchiveMessage),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Request {
    Insert(String),
    Copy(String),
    Open(String),
    PickFolder,
    AddFolder(PathBuf),
    ShowFolder(PathBuf),
    RemoveFolder(PathBuf),
    LoadTeam(Uuid),
    TeamReadme(Box<TeamPackage>),
    Publish(PathBuf, Uuid),
    DeleteVersion(Uuid),
    Edit(Uuid),
    Use(PackageName),
    Git(GitRequest),
    Archive(ArchiveMessage),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Selected {
    Universe(String),
    Own(PathBuf),
    /// A version of a package of a team.
    Team(Uuid),
    /// A package that the project gets from a Git repository.
    Git(String),
    /// The form for the address of a repository.
    NewRepository,
}

#[derive(Debug, Default)]
pub(crate) struct PackagesView {
    index: Index,
    own: Vec<Own>,
    teams: Teams,
    git: Repositories,
    query: String,
    selected: Option<Selected>,
    readme: Readme,
}

#[derive(Debug, Default)]
enum Index {
    #[default]
    Empty,
    Loading,
    Loaded(Arc<PackageIndex>),
    Unavailable,
    Failed(String),
}

#[derive(Debug, Default)]
enum Readme {
    #[default]
    Empty,
    Loading(String),
    Loaded {
        key: String,
        content: markdown::Content,
    },
    Missing(String),
    Failed {
        key: String,
        error: String,
    },
}

impl Readme {
    fn key(&self) -> Option<&str> {
        match self {
            Self::Empty => None,
            Self::Loading(key)
            | Self::Missing(key)
            | Self::Loaded { key, .. }
            | Self::Failed { key, .. } => Some(key),
        }
    }
}

impl PackagesView {
    fn in_universe(&self) -> Option<&str> {
        match self.selected.as_ref()? {
            Selected::Universe(name) => Some(name),
            _ => None,
        }
    }

    fn of_team(&self) -> Option<Uuid> {
        match self.selected.as_ref()? {
            Selected::Team(id) => Some(*id),
            _ => None,
        }
    }

    fn git_name(&self) -> Option<&str> {
        match self.selected.as_ref()? {
            Selected::Git(name) => Some(name),
            _ => None,
        }
    }

    fn own(&self) -> Option<&Own> {
        match self.selected.as_ref()? {
            Selected::Own(folder) => own_packages::find(&self.own, folder),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn selected(&self) -> Option<&str> {
        self.in_universe()
    }

    #[cfg(test)]
    pub(crate) fn own_folder(&self) -> Option<&Path> {
        self.own().map(|own| own.folder.as_path())
    }

    /// Reads the packages on this computer again.
    pub(crate) fn read_own(&mut self, added: &PackageFolders, folders: &[PathBuf]) {
        self.own = own_packages::list(added, folders);
        self.keep_selection();
    }

    /// A package that is not in its list now is not selected.
    fn keep_selection(&mut self) {
        let is_there = match &self.selected {
            None | Some(Selected::Universe(_) | Selected::NewRepository) => true,
            Some(Selected::Own(_)) => self.own().is_some(),
            Some(Selected::Team(id)) => self.teams.package(*id).is_some(),
            Some(Selected::Git(name)) => self.git.has(name),
        };
        if !is_there {
            self.selected = None;
        }
    }

    pub(crate) fn set_teams(&mut self, organizations: Vec<Organization>) {
        self.teams.set(organizations);
        self.keep_selection();
    }

    pub(crate) fn set_repositories(&mut self, has_project: bool, packages: Option<&GitPackages>) {
        self.git.set(has_project, packages);
        self.keep_selection();
        if let Some(name) = self.git_name().map(ToOwned::to_owned) {
            self.show_git(&name);
        }
    }

    /// Selects a package that the project gets from Git, and shows its README.
    pub(crate) fn show_git(&mut self, name: &str) -> bool {
        if !self.git.has(name) {
            return false;
        }
        self.selected = Some(Selected::Git(name.to_owned()));
        self.readme = match self.git.folder(name) {
            Some(folder) => local_readme(folder),
            None => Readme::Empty,
        };
        true
    }

    /// The messages about the packages from Git.
    fn update_git(&mut self, message: GitMessage) -> Option<GitRequest> {
        match message {
            GitMessage::OpenForm => {
                self.git.forget_problem();
                self.selected = Some(Selected::NewRepository);
                self.readme = Readme::Empty;
                return Some(GitRequest::Focus);
            }
            GitMessage::CloseForm => {
                self.git.type_address(String::new());
                self.selected = None;
            }
            GitMessage::Address(address) => self.git.type_address(address),
            GitMessage::Add => return self.git.start_add().map(GitRequest::Add),
            GitMessage::Added(address, Ok(package)) => {
                self.git.done(None);
                return Some(GitRequest::Write(package.name, address));
            }
            GitMessage::Added(_, Err(problem)) => self.git.done(Some(problem)),
            GitMessage::Select(name) => {
                self.git.forget_problem();
                self.show_git(&name);
            }
            GitMessage::SelectVersion(name, version) => {
                self.git.show_version(&name, &version);
                self.show_git(&name);
            }
            GitMessage::GetNewest(name) => {
                return self
                    .git
                    .start_newest()
                    .then_some(GitRequest::GetNewest(name));
            }
            GitMessage::Newest(name, result) => {
                self.git.done(result.err());
                return Some(GitRequest::Came(name));
            }
            GitMessage::Remove(name) => return Some(GitRequest::Remove(name)),
            GitMessage::Downloaded(package, result) => {
                return Some(GitRequest::Downloaded(package, result));
            }
        }
        None
    }

    #[cfg(test)]
    pub(crate) fn has_readme(&self, id: Uuid) -> bool {
        matches!(&self.readme, Readme::Loaded { key, .. } if *key == id.to_string())
    }

    pub(crate) fn team_packages(&self) -> &Teams {
        &self.teams
    }

    pub(crate) fn team_packages_mut(&mut self) -> &mut Teams {
        &mut self.teams
    }

    pub(crate) fn teams(&self) -> Vec<Uuid> {
        self.teams.organizations()
    }

    /// Selects a package of a team, if the lists have one with this name.
    pub(crate) fn show_team(&mut self, package: &PackageName) -> Option<Request> {
        let id = self.teams.named(package)?;
        self.query.clear();
        self.select_version(id)
    }

    fn select_version(&mut self, id: Uuid) -> Option<Request> {
        let package = self.teams.package(id)?.clone();
        self.selected = Some(Selected::Team(id));
        self.teams.ask_delete(None);
        let key = id.to_string();
        if self.readme.key() == Some(key.as_str()) {
            return None;
        }
        self.readme = Readme::Loading(key);
        Some(Request::TeamReadme(Box::new(package)))
    }

    /// The messages about the packages of a team.
    fn update_team(&mut self, message: Message) -> Option<Request> {
        match message {
            Message::LoadTeam(organization) => {
                self.teams.wait_for(organization);
                return Some(Request::LoadTeam(organization));
            }
            Message::TeamLoaded(organization, result) => {
                self.teams.loaded(organization, result);
                self.keep_selection();
            }
            Message::SelectVersion(id) => return self.select_version(id),
            Message::TeamReadme(id, result) => {
                if self.of_team() == Some(id) {
                    self.show_readme(id.to_string(), result);
                }
            }
            Message::Publish(folder, organization) => {
                self.teams.publish(folder.clone());
                return Some(Request::Publish(folder, organization));
            }
            Message::Published(result) => self.teams.published(result),
            Message::AskDelete(id) => {
                let request = self.select_version(id);
                self.teams.ask_delete(Some(id));
                return request;
            }
            Message::KeepVersion => self.teams.ask_delete(None),
            Message::DeleteVersion(id) => return Some(Request::DeleteVersion(id)),
            Message::Edit(id) => {
                self.teams.opens_draft(Some(id));
                return Some(Request::Edit(id));
            }
            Message::Use(id) => return self.teams.name_of(id).map(Request::Use),
            Message::VersionDeleted(id, result) => {
                self.teams.deleted(id, result);
                self.keep_selection();
            }
            _ => {}
        }
        None
    }

    /// Selects a package on this computer, if there is one with this name.
    pub(crate) fn show_own(&mut self, package: &PackageName) -> bool {
        let Some(own) = self.own.iter().find(|own| own.is(package)) else {
            return false;
        };
        let folder = own.folder.clone();
        self.query.clear();
        self.select_own(&folder);
        true
    }

    pub(crate) fn select_own(&mut self, folder: &Path) {
        self.selected = Some(Selected::Own(folder.to_path_buf()));
        self.readme = local_readme(folder);
    }

    pub(crate) fn open(&mut self, packages: Option<&Packages>) -> Task<Message> {
        match self.index {
            Index::Empty => self.load(packages),
            _ => Task::none(),
        }
    }

    pub(crate) fn show(&mut self, name: &str, packages: Option<&Packages>) -> Task<Message> {
        name.clone_into(&mut self.query);
        let load = self.open(packages);
        Task::batch([load, self.select(name.to_owned(), packages)])
    }

    pub(crate) fn update(
        &mut self,
        message: Message,
        packages: Option<&Packages>,
    ) -> (Task<Message>, Option<Request>) {
        let task = match message {
            Message::Query(query) => {
                self.query = query;
                Task::none()
            }
            Message::Loaded(Ok(index)) => {
                self.index = Index::Loaded(index);
                self.readme_task(packages)
            }
            Message::Loaded(Err(error)) => {
                self.index = Index::Failed(error);
                Task::none()
            }
            Message::Retry => self.load(packages),
            Message::Select(name) => self.select(name, packages),
            Message::Readme {
                name,
                version,
                result,
            } => {
                self.readme_found(format!("{name}:{version}"), result);
                Task::none()
            }
            Message::SelectOwn(folder) => {
                self.select_own(&folder);
                Task::none()
            }
            Message::FolderPicked(None) => Task::none(),
            Message::Insert(line) => return (Task::none(), Some(Request::Insert(line))),
            Message::Copy(line) => return (Task::none(), Some(Request::Copy(line))),
            Message::Link(url) => return (Task::none(), Some(Request::Open(url))),
            Message::AddFolder => return (Task::none(), Some(Request::PickFolder)),
            Message::FolderPicked(Some(folder)) => {
                return (Task::none(), Some(Request::AddFolder(folder)));
            }
            Message::ShowFolder(folder) => {
                return (Task::none(), Some(Request::ShowFolder(folder)));
            }
            Message::RemoveFolder(folder) => {
                return (Task::none(), Some(Request::RemoveFolder(folder)));
            }
            Message::Archive(message) => return (Task::none(), Some(Request::Archive(message))),
            Message::Git(message) => {
                return (Task::none(), self.update_git(message).map(Request::Git));
            }
            message => return (Task::none(), self.update_team(message)),
        };
        (task, None)
    }

    fn load(&mut self, packages: Option<&Packages>) -> Task<Message> {
        let Some(packages) = packages.cloned() else {
            self.index = Index::Unavailable;
            return Task::none();
        };
        self.index = Index::Loading;
        Task::perform(
            async move {
                packages
                    .index(NAMESPACE)
                    .await
                    .map(|infos| {
                        Arc::new(PackageIndex::new(infos).with_tests(PackageTests::bundled()))
                    })
                    .map_err(|error| error.to_string())
            },
            Message::Loaded,
        )
    }

    fn select(&mut self, name: String, packages: Option<&Packages>) -> Task<Message> {
        self.selected = Some(Selected::Universe(name));
        self.readme_task(packages)
    }

    fn selected_entry(&self) -> Option<&PackageEntry> {
        let Index::Loaded(index) = &self.index else {
            return None;
        };
        index.entry(self.in_universe()?)
    }

    fn selected_key(&self) -> Option<String> {
        self.selected_entry()
            .map(|entry| format!("{}:{}", entry.info.name, entry.info.version))
    }

    fn readme_task(&mut self, packages: Option<&Packages>) -> Task<Message> {
        let Some(entry) = self.selected_entry() else {
            return Task::none();
        };
        let (name, version) = (entry.info.name.clone(), entry.info.version.clone());
        let key = format!("{name}:{version}");
        if self.readme.key() == Some(key.as_str()) {
            return Task::none();
        }
        let Some(packages) = packages.cloned() else {
            self.readme = Readme::Empty;
            return Task::none();
        };
        self.readme = Readme::Loading(key);
        Task::perform(
            async move {
                let result = packages
                    .readme(NAMESPACE, &name, &version)
                    .await
                    .map_err(|error| error.to_string());
                (name, version, result)
            },
            |(name, version, result)| Message::Readme {
                name,
                version,
                result,
            },
        )
    }

    fn readme_found(&mut self, key: String, result: Result<Option<String>, String>) {
        if self.selected_key().as_deref() == Some(key.as_str()) {
            self.show_readme(key, result);
        }
    }

    fn show_readme(&mut self, key: String, result: Result<Option<String>, String>) {
        self.readme = match result {
            Ok(Some(text)) => Readme::Loaded {
                content: markdown::Content::parse(&text),
                key,
            },
            Ok(None) => Readme::Missing(key),
            Err(error) => Readme::Failed { key, error },
        };
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &'a Localizer,
        theme: &Theme,
    ) -> Element<'a, Message> {
        let search = text_input(&localizer.text("packages-search"), &self.query)
            .id(SEARCH_INPUT)
            .on_input(Message::Query)
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field);
        let add = tool_header::action(
            Icon::FolderPlus,
            localizer.text("packages-add-folder"),
            Message::AddFolder,
            ADD_FOLDER,
        );
        let git = tool_header::action(
            Icon::GitBranchPlus,
            localizer.text("packages-add-git"),
            Message::Git(GitMessage::OpenForm),
            ADD_REPOSITORY,
        );
        let head = row![search, add, git]
            .spacing(gap::XS)
            .align_y(Vertical::Center);
        column![
            container(head).padding([gap::S, gap::M]),
            hairline(),
            self.browser(localizer, theme)
        ]
        .height(Fill)
        .into()
    }

    fn browser<'a>(&'a self, localizer: &'a Localizer, theme: &Theme) -> Element<'a, Message> {
        let mut list = Column::new()
            .spacing(gap::XXS)
            .padding(tool_header::AROUND_LISTS);
        let found = own_packages::search(&self.own, &self.query);
        if !found.is_empty() {
            list = list.push(section(localizer.text("packages-own"), None));
            for own in found {
                let selected = self.selected == Some(Selected::Own(own.folder.clone()));
                list = list.push(own.row(localizer, selected, &self.teams));
            }
            list = list.push(container(hairline()).padding([gap::S, 0.0]));
        }
        if let Some(group) = self.git.group(&self.query, self.git_name(), localizer) {
            list = list
                .push(group)
                .push(container(hairline()).padding([gap::S, 0.0]));
        }
        // The groups come together, so that no group moves when a different list arrives.
        list = if self.teams.is_loading() {
            list.push(waiting())
        } else {
            list.push(self.teams.groups(&self.query, self.of_team(), localizer))
                .push(section("Typst Universe".to_owned(), self.count(localizer)))
                .push(self.universe(localizer))
        };
        let details = match &self.selected {
            Some(Selected::Own(_)) => self
                .own()
                .map(|own| own.details(localizer, self.teams.publish_row(own, localizer))),
            Some(Selected::Team(id)) => self.teams.details(*id, localizer),
            Some(Selected::Git(name)) => self.git.details(name, localizer),
            Some(Selected::NewRepository) => Some(self.git.form(localizer)),
            Some(Selected::Universe(_)) => {
                self.selected_entry().map(|entry| details(entry, localizer))
            }
            None => None,
        };
        let Some(details) = details else {
            return scrollable(list).width(Fill).height(Fill).into();
        };
        let has_readme = !matches!(self.readme, Readme::Empty);
        let readme = has_readme.then(|| column![hairline(), self.readme_view(localizer, theme)]);
        let details = column![details]
            .push(readme.map(|readme| readme.spacing(gap::S)))
            .spacing(gap::S)
            .padding(gap::M);
        row![
            scrollable(list).width(LIST_WIDTH).height(Fill),
            rule::vertical(1).style(style::hairline),
            scrollable(details).width(Fill).height(Fill),
        ]
        .into()
    }

    /// How many packages of Typst Universe the search finds.
    fn count(&self, localizer: &Localizer) -> Option<String> {
        let Index::Loaded(index) = &self.index else {
            return None;
        };
        let (found, total) = (index.search(&self.query).len(), index.len());
        if found == total {
            return Some(total.to_string());
        }
        let mut args = FluentArgs::new();
        args.set("found", found);
        args.set("total", total);
        Some(localizer.format("packages-count", &args))
    }

    fn universe<'a>(&'a self, localizer: &'a Localizer) -> Element<'a, Message> {
        let index = match &self.index {
            Index::Empty | Index::Loading => return waiting(),
            Index::Unavailable => return note_line(localizer.text("packages-unavailable")),
            Index::Failed(error) => {
                let mut args = FluentArgs::new();
                args.set("error", error.clone());
                let again = dialog_button(localizer.text("packages-retry"), style::secondary)
                    .on_press(Message::Retry);
                return column![
                    note_line(localizer.format("packages-failed", &args)),
                    tool_header::inset(again)
                ]
                .spacing(gap::S)
                .into();
            }
            Index::Loaded(index) => index,
        };
        let found = index.search(&self.query);
        let has_more = found.len() > SHOWN;
        let mut list = column![].spacing(gap::XXS);
        for entry in found.into_iter().take(SHOWN) {
            let selected = self.in_universe() == Some(entry.info.name.as_str());
            list = list.push(package_row(entry, localizer, selected));
        }
        if has_more {
            let mut args = FluentArgs::new();
            args.set("shown", SHOWN);
            let more = localizer.format("packages-more", &args);
            list = list.push(container(note_line(more)).padding([gap::S, 0.0]));
        }
        list.into()
    }

    fn readme_view<'a>(&'a self, localizer: &Localizer, theme: &Theme) -> Element<'a, Message> {
        match &self.readme {
            Readme::Loaded { content, .. } => {
                crate::markdown::view(content.items(), theme).map(Message::Link)
            }
            Readme::Loading(_) => container(skeleton(8).view())
                .padding([gap::S, gap::M])
                .into(),
            Readme::Missing(_) => note(localizer.text("packages-readme-missing")),
            Readme::Failed { error, .. } => {
                let mut args = FluentArgs::new();
                args.set("error", error.clone());
                note(localizer.format("packages-readme-failed", &args))
            }
            Readme::Empty => column![].into(),
        }
    }
}

fn local_readme(folder: &Path) -> Readme {
    let key = folder.to_string_lossy().into_owned();
    match readme_in_folder(folder) {
        Some(text) => Readme::Loaded {
            key,
            content: markdown::Content::parse(&text),
        },
        None => Readme::Missing(key),
    }
}

fn details<'a>(entry: &'a PackageEntry, localizer: &Localizer) -> Element<'a, Message> {
    let info = &entry.info;
    let mut content = column![
        row![
            text(&info.name)
                .font(font::UI_SEMIBOLD)
                .size(font_size::TITLE)
                .line_height(line_height::TITLE),
            text(&info.version).style(style::muted)
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center)
    ]
    .spacing(gap::S);
    if let Some(description) = &info.description {
        content = content.push(text(description));
    }
    content = content.push(compatibility(entry.compatibility, localizer));
    let mut args = FluentArgs::new();
    let mut facts = Vec::new();
    if !info.authors.is_empty() {
        args.set("authors", info.authors.join(", "));
        facts.push(localizer.format("packages-by", &args));
    }
    if let Some(license) = &info.license {
        args.set("license", license.clone());
        facts.push(localizer.format("packages-license", &args));
    }
    if let Some(compiler) = &info.compiler {
        args.set("version", compiler.clone());
        facts.push(localizer.format("packages-compiler", &args));
    }
    args.set("versions", entry.versions.join(", "));
    facts.push(localizer.format("packages-versions", &args));
    for fact in facts {
        content = content.push(text(fact).size(font_size::SMALL).style(style::muted));
    }
    let mut actions = row![
        dialog_button(localizer.text("packages-insert"), style::primary)
            .on_press(Message::Insert(import_line(entry))),
        confirms(
            dialog_button(localizer.text("packages-copy"), style::secondary)
                .on_press(Message::Copy(import_line(entry)))
        ),
    ]
    .spacing(gap::S);
    if let Some(url) = info.repository.as_ref().or(info.homepage.as_ref()) {
        actions = actions.push(
            dialog_button(localizer.text("packages-repository"), style::link)
                .on_press(Message::Link(url.clone())),
        );
    }
    content.push(actions.wrap().vertical_spacing(gap::S)).into()
}

fn import_line(entry: &PackageEntry) -> String {
    let info = &entry.info;
    format!("#import \"@{NAMESPACE}/{}:{}\"", info.name, info.version)
}

fn waiting<'a>() -> Element<'a, Message> {
    skeleton(8)
        .lines(2)
        .padding([gap::XS, gap::S])
        .gap(gap::XXS)
        .view()
}

pub(crate) fn section<'a>(title: String, count: Option<String>) -> Element<'a, Message> {
    let count = count.map(|count| text(count).size(font_size::SMALL).style(style::muted));
    row![text(title).font(font::UI_SEMIBOLD).width(Fill)]
        .push(count)
        .align_y(Vertical::Center)
        .padding([gap::XS, gap::S])
        .into()
}

/// A line in the list. It starts at the same place as the text of the rows.
pub(crate) fn note_line<'a>(words: String) -> Element<'a, Message> {
    tool_header::inset(text(words).size(font_size::SMALL).style(style::muted))
}

fn package_row<'a>(
    entry: &'a PackageEntry,
    localizer: &'a Localizer,
    selected: bool,
) -> Element<'a, Message> {
    let info = &entry.info;
    let row = in_list(
        info.name.as_str(),
        Some(info.version.as_str()),
        info.description.as_deref(),
        entry.compatibility == Some(Compatibility::Fails),
        selected,
    )
    .on_press(Message::Select(info.name.clone()));
    context_menu(row, info.name.as_str(), move || {
        let line = import_line(entry);
        let insert = Message::Insert(line.clone());
        let mut entries = vec![
            menu_entry(localizer, Icon::TextCursorInput, "packages-insert", insert),
            menu_entry(localizer, Icon::Copy, "packages-copy", Message::Copy(line)),
        ];
        if let Some(url) = info.repository.as_ref().or(info.homepage.as_ref()) {
            let open = Message::Link(url.clone());
            entries.push(
                menu_entry(localizer, Icon::ExternalLink, "packages-repository", open).group(),
            );
        }
        entries
    })
    .into()
}

/// A package in the list: its name with the version, and one line about it.
pub(crate) fn in_list<'a>(
    name: impl iced::widget::text::IntoFragment<'a>,
    version: Option<&'a str>,
    description: Option<&'a str>,
    has_warning: bool,
    selected: bool,
) -> Button<'a, Message> {
    let title = row![
        text(name)
            .font(font::UI_SEMIBOLD)
            .wrapping(iced::widget::text::Wrapping::None)
    ]
    .push(version.map(|version| text(version).size(font_size::SMALL).style(style::muted)))
    .push(has_warning.then(warning))
    .spacing(gap::XS)
    .align_y(Vertical::Center);
    let about = description.map(|words| {
        line(words)
            .size(font_size::SMALL)
            .style(style::muted)
            .width(Fill)
    });
    button(column![title].push(about).spacing(gap::XXS))
        .width(Fill)
        .padding(gap::S)
        .style(style::list_item(selected))
}

fn compatibility<'a>(result: Option<Compatibility>, localizer: &Localizer) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set(
        "typst",
        PageLayout::Corrected.label(presswork_typst::version()),
    );
    let key = match result {
        Some(Compatibility::Works) => "packages-works",
        Some(Compatibility::Pages) => "packages-other-pages",
        Some(Compatibility::Fails) => "packages-fails",
        None => "packages-not-tested",
    };
    let words = text(localizer.format(key, &args)).size(font_size::SMALL);
    if result == Some(Compatibility::Fails) {
        row![warning(), words]
            .spacing(gap::XS)
            .align_y(Vertical::Center)
            .into()
    } else {
        words.style(style::muted).into()
    }
}

pub(crate) fn warning<'a>() -> Element<'a, Message> {
    icon(Icon::TriangleAlert)
        .size(size::ICON_SMALL)
        .style(style::tone(Tone::Warning))
        .into()
}

fn note<'a>(words: String) -> Element<'a, Message> {
    container(text(words).size(font_size::SMALL).style(style::muted))
        .padding([gap::S, gap::M])
        .into()
}

pub(crate) fn hairline<'a>() -> Element<'a, Message> {
    rule::horizontal(1).style(style::hairline).into()
}

#[cfg(test)]
mod tests {
    use iced_test::{Simulator, simulator};
    use presswork_toolchain::{Client, PackageInfo};
    use presswork_ui::theme as ui_theme;

    use super::*;
    use crate::testing::{Route, run_task, serve, waits};

    fn info(name: &str, version: &str, description: &str, authors: &[&str]) -> PackageInfo {
        PackageInfo {
            name: name.to_owned(),
            version: version.to_owned(),
            description: Some(description.to_owned()),
            authors: authors.iter().map(|author| (*author).to_owned()).collect(),
            ..PackageInfo::default()
        }
    }

    fn index() -> Arc<PackageIndex> {
        Arc::new(PackageIndex::new(vec![
            info("cetz", "0.3.4", "Drawing with Typst.", &["Ann", "Bob"]),
            info("cetz", "0.3.3", "Drawing with Typst.", &["Ann", "Bob"]),
            info("cetz-plot", "0.1.0", "Plots.", &[]),
            info("tablex", "0.0.9", "More tables.", &[]),
        ]))
    }

    fn tested(result: &str) -> PackagesView {
        let version = presswork_typst::version();
        let tests = PackageTests::parse(&format!(
            r#"{{"typst": "{version}", "packages": {{"tablex": ["0.0.9", "{result}"]}}}}"#
        ))
        .unwrap();
        let index = PackageIndex::new(vec![info("tablex", "0.0.9", "More tables.", &[])]);
        let mut view = PackagesView::default();
        let _ = view.update(
            Message::Loaded(Ok(Arc::new(index.with_tests(&tests)))),
            None,
        );
        let _ = view.update(Message::Select("tablex".to_owned()), None);
        view
    }

    fn loaded() -> PackagesView {
        let mut view = PackagesView::default();
        let _ = view.update(Message::Loaded(Ok(index())), None);
        view
    }

    fn selected(name: &str) -> PackagesView {
        let mut view = loaded();
        let _ = view.update(Message::Select(name.to_owned()), None);
        view
    }

    fn english() -> &'static Localizer {
        Box::leak(Box::new(Localizer::english()))
    }

    fn simulate(view: &PackagesView) -> Simulator<'_, Message> {
        simulator::simulator(view.view(english(), &ui_theme::light()))
    }

    fn messages(ui: Simulator<'_, Message>) -> Vec<Message> {
        ui.into_messages().collect()
    }

    fn packages() -> Packages {
        Packages::new(
            Client::new("Presswork tests").unwrap(),
            std::env::temp_dir(),
        )
        .with_server("http://127.0.0.1:9")
    }

    fn readme(name: &str, version: &str, text: &str) -> Message {
        Message::Readme {
            name: name.to_owned(),
            version: version.to_owned(),
            result: Ok(Some(text.to_owned())),
        }
    }

    #[test]
    fn the_list_loads_once_when_the_pane_opens() {
        let mut view = PackagesView::default();
        let packages = packages();

        assert!(view.open(Some(&packages)).units() > 0);
        assert_eq!(view.open(Some(&packages)).units(), 0);
    }

    #[test]
    fn the_search_shows_the_matching_packages() {
        let mut view = loaded();

        let _ = view.update(Message::Query("cetz".to_owned()), None);

        let mut ui = simulate(&view);
        assert!(ui.find("cetz").is_ok());
        assert!(ui.find("cetz-plot").is_ok());
        assert!(ui.find("tablex").is_err());
        assert!(ui.find("2 of 3").is_ok());
    }

    #[test]
    fn a_click_on_a_package_selects_it() {
        let view = loaded();
        let mut ui = simulate(&view);

        ui.click("tablex").unwrap();

        assert!(matches!(messages(ui).as_slice(), [Message::Select(name)] if name == "tablex"));
    }

    #[test]
    fn a_selected_package_shows_its_details() {
        let view = selected("cetz");

        let mut ui = simulate(&view);

        assert!(ui.find("Drawing with Typst.").is_ok());
        assert!(ui.find("By Ann, Bob").is_ok());
        assert!(ui.find("Versions: 0.3.4, 0.3.3").is_ok());
    }

    #[test]
    fn the_details_tell_that_a_package_works() {
        let view = tested("works");

        assert!(simulate(&view).find("Works in Typst 0.15.1-pw").is_ok());
    }

    #[test]
    fn the_details_tell_that_some_pages_are_different() {
        let view = tested("pages");

        let words = "Works in Typst 0.15.1-pw. Some pages are different from the official Typst.";

        assert!(simulate(&view).find(words).is_ok());
    }

    #[test]
    fn the_details_tell_that_a_package_does_not_work() {
        let view = tested("fails");

        let mut ui = simulate(&view);

        assert!(ui.find("Does not work in Typst 0.15.1-pw").is_ok());
    }

    #[test]
    fn only_a_package_that_does_not_work_has_a_warning_in_the_list() {
        let warnings = |view: &PackagesView| {
            let mut ui = simulate(view);
            ui.find(Icon::TriangleAlert.unicode().to_string()).is_ok()
        };

        assert!(warnings(&tested("fails")));
        assert!(!warnings(&tested("works")));
    }

    #[test]
    fn the_details_tell_that_a_version_is_not_tested() {
        let view = selected("cetz");

        assert!(
            simulate(&view)
                .find("Not tested in Typst 0.15.1-pw")
                .is_ok()
        );
    }

    #[test]
    fn selecting_a_package_asks_for_its_readme() {
        let mut view = loaded();
        let packages = packages();

        let (task, _) = view.update(Message::Select("cetz".to_owned()), Some(&packages));

        assert!(task.units() > 0);
    }

    #[test]
    fn only_the_readme_of_the_selected_package_shows() {
        let mut view = selected("cetz");

        let _ = view.update(readme("tablex", "0.0.9", "Other."), None);
        assert!(!matches!(view.readme, Readme::Loaded { .. }));
        let _ = view.update(readme("cetz", "0.3.4", "# Usage\nDraw things."), None);

        assert!(matches!(&view.readme, Readme::Loaded { key, .. } if key == "cetz:0.3.4"));
    }

    #[test]
    fn the_buttons_give_the_import_line() {
        let mut view = selected("cetz");
        let line = "#import \"@preview/cetz:0.3.4\"".to_owned();

        for (words, request) in [
            ("Insert import", Request::Insert(line.clone())),
            ("Copy import", Request::Copy(line)),
        ] {
            let mut ui = simulate(&view);
            ui.click(words).unwrap();
            let [message] = <[Message; 1]>::try_from(messages(ui)).unwrap();
            assert_eq!(view.update(message, None).1, Some(request));
        }
    }

    #[test]
    fn a_failed_list_offers_another_try() {
        let mut view = PackagesView::default();
        let _ = view.update(Message::Loaded(Err("offline".to_owned())), None);

        let mut ui = simulate(&view);

        assert!(
            ui.find("Presswork cannot get the list of packages: offline")
                .is_ok()
        );
        ui.click("Try again").unwrap();
        assert!(matches!(messages(ui).as_slice(), [Message::Retry]));
    }

    #[test]
    fn a_link_asks_to_open_it() {
        let mut view = selected("cetz");

        let (_, request) = view.update(Message::Link("https://typst.app".to_owned()), None);

        assert_eq!(request, Some(Request::Open("https://typst.app".to_owned())));
    }

    #[test]
    fn show_selects_a_package_and_searches_for_it() {
        let mut view = loaded();

        let _ = view.show("cetz-plot", None);

        assert_eq!(view.selected(), Some("cetz-plot"));
        assert_eq!(view.query, "cetz-plot");
    }

    const INDEX: &str = r#"[
        {
            "name": "greeting",
            "version": "0.1.5",
            "description": "Says hello.",
            "authors": ["Ann"],
            "license": "MIT",
            "repository": "https://example.com/greeting",
            "compiler": "0.13.0"
        },
        { "name": "plain", "version": "1.0.0" }
    ]"#;

    fn served(root: &std::path::Path) -> Packages {
        let readme = root.join("preview").join("greeting").join("0.1.5");
        std::fs::create_dir_all(&readme).unwrap();
        std::fs::write(readme.join("README.md"), "Say hello to the reader.").unwrap();
        let base = serve(vec![Route::new("GET /preview/index.json", INDEX)]);
        Packages::new(Client::new("Presswork tests").unwrap(), root.to_path_buf())
            .with_server(&base)
    }

    #[test]
    fn the_list_and_the_readme_come_from_the_package_server() {
        let root = tempfile::tempdir().unwrap();
        let packages = served(root.path());
        let mut view = PackagesView::default();

        let loaded = run_task(view.open(Some(&packages)));
        let [Message::Loaded(Ok(index))] = loaded.as_slice() else {
            panic!("{loaded:?}");
        };
        let _ = view.update(Message::Loaded(Ok(Arc::clone(index))), Some(&packages));
        let (task, _) = view.update(Message::Select("greeting".to_owned()), Some(&packages));
        let found = run_task(task);
        let [found] = <[Message; 1]>::try_from(found).unwrap();
        let _ = view.update(found, Some(&packages));

        assert!(matches!(&view.readme, Readme::Loaded { key, .. } if key == "greeting:0.1.5"));
        let mut ui = simulate(&view);
        for words in ["License: MIT", "Needs Typst 0.13.0 or later", "Repository"] {
            assert!(ui.find(words).is_ok(), "{words} is not in the view");
        }
        drop(ui);
        assert!(matches!(
            view.update(Message::Link("https://example.com/greeting".to_owned()), None).1,
            Some(Request::Open(url)) if url == "https://example.com/greeting"
        ));
    }

    #[test]
    fn a_package_without_a_readme_file_says_so() {
        let root = tempfile::tempdir().unwrap();
        let packages = served(root.path());
        let mut view = PackagesView::default();
        let loaded = run_task(view.open(Some(&packages)));
        let [loaded] = <[Message; 1]>::try_from(loaded).unwrap();
        let _ = view.update(loaded, Some(&packages));

        let (task, _) = view.update(Message::Select("plain".to_owned()), Some(&packages));
        assert!(waits(view.view(english(), &ui_theme::light())));
        let found = run_task(task);

        assert!(
            matches!(found.as_slice(), [Message::Readme { result: Err(_), .. }]),
            "{found:?}"
        );
    }

    #[test]
    fn a_missing_or_failed_readme_shows_a_note() {
        let mut view = selected("tablex");

        let _ = view.update(
            Message::Readme {
                name: "tablex".to_owned(),
                version: "0.0.9".to_owned(),
                result: Ok(None),
            },
            None,
        );
        assert!(
            simulate(&view)
                .find("The package has no README file.")
                .is_ok()
        );
        let _ = view.update(
            Message::Readme {
                name: "tablex".to_owned(),
                version: "0.0.9".to_owned(),
                result: Err("the server answered with the HTTP status 404".to_owned()),
            },
            None,
        );

        assert!(
            simulate(&view)
                .find(
                    "Presswork cannot get the README: the server answered with the HTTP status 404"
                )
                .is_ok()
        );
    }

    #[test]
    fn retry_loads_the_list_again() {
        let mut view = PackagesView::default();
        let packages = packages();
        let _ = view.update(Message::Loaded(Err("timeout".to_owned())), Some(&packages));

        let (task, _) = view.update(Message::Retry, Some(&packages));

        assert!(task.units() > 0);
        assert!(waits(view.view(english(), &ui_theme::light())));
    }

    #[test]
    fn without_a_package_folder_the_list_is_not_available() {
        let mut view = PackagesView::default();

        let task = view.open(None);
        let (readme, _) = view.update(Message::Select("cetz".to_owned()), None);

        assert_eq!(task.units(), 0);
        assert_eq!(readme.units(), 0);
        assert!(
            simulate(&view)
                .find("The list of packages is not available.")
                .is_ok()
        );
    }

    #[test]
    fn a_long_list_shows_only_the_first_packages() {
        const MORE: &str = "The list shows the first 100. Type more words to find a package.";
        let mut view = PackagesView::default();
        let infos = (0..=SHOWN)
            .map(|number| info(&format!("package-{number}"), "1.0.0", "A package.", &[]))
            .collect();

        let _ = view.update(
            Message::Loaded(Ok(Arc::new(PackageIndex::new(infos)))),
            None,
        );

        let mut ui = simulate(&view);
        let more = ui.find(MORE).unwrap().bounds().y;
        assert!(more > ui.find("package-0").unwrap().bounds().y);
    }

    #[test]
    fn the_own_packages_come_before_typst_universe_and_the_search_finds_both() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(
            folder.path().join("typst.toml"),
            "[package]\nname = \"cetz-press\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n",
        )
        .unwrap();
        let mut folders = PackageFolders::default();
        folders.add(folder.path()).unwrap();
        let mut view = loaded();
        view.read_own(&folders, folders.folders());

        let mut ui = simulate(&view);
        let own = ui.find("cetz-press").unwrap().bounds().y;
        let universe = ui.find("Typst Universe").unwrap().bounds().y;
        assert!(own < universe);
        assert!(ui.find("Your packages").is_ok());
        assert!(ui.find("3").is_ok());
        drop(ui);
        let _ = view.update(Message::Query("table".to_owned()), None);

        let mut ui = simulate(&view);
        assert!(ui.find("cetz-press").is_err());
        assert!(ui.find("Your packages").is_err());
        assert!(ui.find("tablex").is_ok());
    }

    #[test]
    fn a_long_description_does_not_make_a_row_higher() {
        let heights: Vec<f32> = ["Short.", &"A very long description. ".repeat(20)]
            .into_iter()
            .map(|words| {
                let row = in_list("sketch", Some("1.0.0"), Some(words), false, false);
                let mut ui = simulator::simulator(container(row).id("row"));
                ui.find(iced_test::selector::id("row"))
                    .unwrap()
                    .bounds()
                    .height
            })
            .collect();

        assert_eq!(heights[0].to_bits(), heights[1].to_bits());
    }

    #[test]
    fn the_button_by_the_search_asks_for_a_folder() {
        let mut view = loaded();
        let mut ui = simulate(&view);
        ui.click(iced_test::selector::id(ADD_FOLDER)).unwrap();
        let [message] = <[Message; 1]>::try_from(messages(ui)).unwrap();

        assert_eq!(view.update(message, None).1, Some(Request::PickFolder));
    }
}
