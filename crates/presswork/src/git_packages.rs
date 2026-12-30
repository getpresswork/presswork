//! The packages in the Packages tab that the open project gets from Git repositories.

use std::path::{Path, PathBuf};

use iced::Element;
use iced::alignment::Vertical;
use iced::widget::{button, column, row};
use presswork_git::{Address, AddressError, GitError};
use presswork_i18n::fold;
use presswork_toolchain::{GitPackageError, GitPackages};
use presswork_typst::{OwnPackage, PackageName};
use presswork_ui::confirm::confirms;
use presswork_ui::context_menu::context_menu;
use presswork_ui::icon::Icon;
use presswork_ui::style::Tone;
use presswork_ui::widget::{pick_list, text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap, style};

use crate::i18n::{FluentArgs, Localizer};
use crate::own_packages::facts;
use crate::packages_view::{Message, in_list, section};
use crate::right_click::entry;

pub(crate) const ADDRESS_INPUT: &str = "packages-git-address";

#[derive(Debug, Clone)]
pub(crate) enum GitMessage {
    OpenForm,
    CloseForm,
    Address(String),
    Add,
    Added(Address, Result<PackageName, GitProblem>),
    Select(String),
    SelectVersion(String, String),
    /// Gets the newest version of a package of the project.
    GetNewest(String),
    Newest(String, Result<PackageName, GitProblem>),
    Remove(String),
    /// The end of the download of a package that the book imports.
    Downloaded(PackageName, Result<(), GitProblem>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GitRequest {
    /// Puts the cursor into the field for the address.
    Focus,
    Add(Address),
    /// Writes the package with its repository into the file of the project.
    Write(String, Address),
    GetNewest(String),
    /// The download of the newest version is complete.
    Came(String),
    Remove(String),
    Downloaded(PackageName, Result<(), GitProblem>),
}

/// Why a package did not come from its repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GitProblem {
    text: &'static str,
    values: Vec<(&'static str, String)>,
}

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 13] = [
    "git-not-installed",
    "git-no-access",
    "git-too-slow",
    "git-refused",
    "git-no-versions",
    "git-no-version",
    "git-other-package",
    "git-not-a-package",
    "git-not-saved",
    "git-no-answer",
    "git-address-protocol",
    "git-address-form",
    "git-address-password",
];

impl GitProblem {
    fn new(text: &'static str) -> Self {
        Self {
            text,
            values: Vec::new(),
        }
    }

    fn with(mut self, name: &'static str, value: &impl ToString) -> Self {
        self.values.push((name, value.to_string()));
        self
    }

    /// The thread that did the work stopped.
    pub(crate) fn no_answer() -> Self {
        Self::new("git-no-answer")
    }

    pub(crate) fn text(&self, localizer: &Localizer) -> String {
        let mut args = FluentArgs::new();
        for (name, value) in &self.values {
            args.set(*name, value.clone());
        }
        localizer.format(self.text, &args)
    }
}

impl From<GitPackageError> for GitProblem {
    fn from(error: GitPackageError) -> Self {
        match error {
            GitPackageError::Git(GitError::NotInstalled) => Self::new("git-not-installed"),
            GitPackageError::Git(GitError::NoAccess) => Self::new("git-no-access"),
            GitPackageError::Git(GitError::TimedOut) => Self::new("git-too-slow"),
            GitPackageError::Git(error) => Self::new("git-refused").with("error", &error),
            GitPackageError::Package(error) => Self::new("git-not-a-package").with("error", &error),
            GitPackageError::NoVersions | GitPackageError::NoRepository => {
                Self::new("git-no-versions")
            }
            GitPackageError::NoVersion { version, newest } => Self::new("git-no-version")
                .with("version", &version)
                .with("newest", &newest),
            GitPackageError::OtherPackage { tag, name, version } => Self::new("git-other-package")
                .with("tag", &tag)
                .with("name", &name)
                .with("version", &version),
            error @ GitPackageError::Io { .. } => Self::new("git-not-saved").with("error", &error),
        }
    }
}

impl From<AddressError> for GitProblem {
    fn from(error: AddressError) -> Self {
        Self::new(match error {
            AddressError::Protocol => "git-address-protocol",
            AddressError::Form => "git-address-form",
            AddressError::Password => "git-address-password",
        })
    }
}

/// A package that the project names, with the versions that this computer has.
#[derive(Debug)]
struct Named {
    name: String,
    address: Address,
    versions: Vec<(String, PathBuf)>,
    /// The version that the person looks at. It is the newest one at first.
    shown: Option<OwnPackage>,
}

impl Named {
    fn show(&mut self, version: Option<&str>) {
        let place = match version {
            Some(version) => self.versions.iter().find(|(known, _)| known == version),
            None => self.versions.first(),
        };
        self.shown = place.and_then(|(_, folder)| OwnPackage::read(folder).ok());
    }

    fn version(&self) -> Option<&str> {
        Some(self.shown.as_ref()?.name.version.as_str())
    }

    fn folder(&self) -> Option<&Path> {
        Some(self.shown.as_ref()?.folder.as_path())
    }

    fn import_line(&self) -> Option<String> {
        let version = self.version()?;
        Some(format!("#import \"@local/{}:{version}\"", self.name))
    }

    fn about(&self) -> &str {
        self.shown
            .as_ref()
            .and_then(|package| package.description.as_deref())
            .unwrap_or_else(|| self.address.short())
    }

    fn matches(&self, query: &str) -> bool {
        let words = fold(&format!("{} {}", self.name, self.about()));
        query
            .split_whitespace()
            .all(|word| words.contains(&fold(word)))
    }
}

#[derive(Debug, Default)]
enum Work {
    #[default]
    None,
    Runs,
    Failed(GitProblem),
}

/// The packages from Git, and the form that adds one.
#[derive(Debug, Default)]
pub(crate) struct Repositories {
    has_project: bool,
    list: Vec<Named>,
    address: String,
    /// The last download that the person started in this tab.
    work: Work,
}

impl Repositories {
    /// Follows the project. Without a project there are no packages from Git.
    pub(crate) fn set(&mut self, has_project: bool, packages: Option<&GitPackages>) {
        self.has_project = has_project;
        let named = packages.into_iter().flat_map(|packages| {
            packages.repositories().iter().map(|(name, address)| Named {
                name: name.clone(),
                address: address.clone(),
                versions: packages.versions(name),
                shown: None,
            })
        });
        let old = std::mem::replace(&mut self.list, named.collect());
        for package in &mut self.list {
            let shown = old
                .iter()
                .find(|known| known.name == package.name && known.address == package.address)
                .filter(|known| known.versions == package.versions)
                .and_then(Named::version);
            package.show(shown);
        }
    }

    fn find(&self, name: &str) -> Option<&Named> {
        self.list.iter().find(|package| package.name == name)
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    pub(crate) fn folder(&self, name: &str) -> Option<&Path> {
        self.find(name)?.folder()
    }

    pub(crate) fn show_version(&mut self, name: &str, version: &str) {
        if let Some(package) = self.list.iter_mut().find(|package| package.name == name) {
            package.show(Some(version));
        }
    }

    pub(crate) fn type_address(&mut self, address: String) {
        self.address = address;
        if matches!(self.work, Work::Failed(_)) {
            self.work = Work::None;
        }
    }

    /// Another package shows now, so the problem of the last one does not matter.
    pub(crate) fn forget_problem(&mut self) {
        if matches!(self.work, Work::Failed(_)) {
            self.work = Work::None;
        }
    }

    /// The address in the form, if it is correct.
    pub(crate) fn start_add(&mut self) -> Option<Address> {
        if !self.can_start() {
            return None;
        }
        match Address::parse(&self.address) {
            Ok(address) => {
                self.work = Work::Runs;
                Some(address)
            }
            Err(error) => {
                self.work = Work::Failed(error.into());
                None
            }
        }
    }

    pub(crate) fn start_newest(&mut self) -> bool {
        let can_start = self.can_start();
        if can_start {
            self.work = Work::Runs;
        }
        can_start
    }

    fn can_start(&self) -> bool {
        self.has_project && !matches!(self.work, Work::Runs)
    }

    pub(crate) fn done(&mut self, problem: Option<GitProblem>) {
        if problem.is_none() {
            self.address.clear();
        }
        self.work = problem.map_or(Work::None, Work::Failed);
    }

    pub(crate) fn group<'a>(
        &'a self,
        query: &str,
        selected: Option<&str>,
        localizer: &'a Localizer,
    ) -> Option<Element<'a, Message>> {
        let mut found = self
            .list
            .iter()
            .filter(|package| package.matches(query))
            .peekable();
        found.peek()?;
        let mut rows = column![section(localizer.text("packages-git"), None)].spacing(gap::XXS);
        for package in found {
            let is_selected = selected == Some(package.name.as_str());
            rows = rows.push(package_row(package, is_selected, localizer));
        }
        Some(rows.into())
    }

    pub(crate) fn details<'a>(
        &'a self,
        name: &str,
        localizer: &Localizer,
    ) -> Option<Element<'a, Message>> {
        let package = self.find(name)?;
        let shown = package.shown.as_ref();
        let mut content = column![title(package)]
            .push(shown.and_then(|shown| shown.description.as_deref().map(text)))
            .spacing(gap::S);
        for fact in shown.map_or_else(Vec::new, |shown| facts(shown, localizer)) {
            content = content.push(text(fact).size(font_size::SMALL).style(style::muted));
        }
        let get = |words: &str, look: fn(&iced::Theme, button::Status) -> button::Style| {
            button(text(localizer.text(words)))
                .style(look)
                .on_press_maybe(
                    self.can_start()
                        .then(|| Message::Git(GitMessage::GetNewest(package.name.clone()))),
                )
        };
        let actions = match package.import_line() {
            Some(line) => row![
                button(text(localizer.text("packages-insert")))
                    .style(style::primary)
                    .on_press(Message::Insert(line.clone())),
                confirms(
                    button(text(localizer.text("packages-copy")))
                        .style(style::secondary)
                        .on_press(Message::Copy(line))
                ),
                get("packages-git-newest", style::secondary),
            ],
            None => row![get("packages-git-get", style::primary)],
        };
        let remove = button(text(localizer.text("packages-git-remove")).size(font_size::SMALL))
            .padding(0)
            .style(style::link)
            .on_press(Message::Git(GitMessage::Remove(package.name.clone())));
        let content = content
            .push(place(&package.address))
            .push(actions.spacing(gap::S).wrap().vertical_spacing(gap::S))
            .push(self.state(localizer))
            .push(remove);
        Some(content.into())
    }

    /// Asks for the address of a repository.
    pub(crate) fn form<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let title = text(localizer.text("packages-add-git"))
            .font(font::UI_SEMIBOLD)
            .size(font_size::TITLE)
            .line_height(line_height::TITLE);
        if !self.has_project {
            let words = text(localizer.text("packages-git-no-project")).style(style::muted);
            return column![title, words].spacing(gap::S).into();
        }
        let add = Message::Git(GitMessage::Add);
        let can_add = self.can_start() && !self.address.trim().is_empty();
        let field = text_input(&localizer.text("packages-git-example"), &self.address)
            .id(ADDRESS_INPUT)
            .on_input(|address| Message::Git(GitMessage::Address(address)))
            .on_submit_maybe(can_add.then(|| add.clone()))
            .style(style::field);
        let actions = row![
            button(text(localizer.text("packages-git-add")))
                .style(style::primary)
                .on_press_maybe(can_add.then_some(add)),
            button(text(localizer.text("confirm-cancel")))
                .style(style::secondary)
                .on_press(Message::Git(GitMessage::CloseForm)),
        ]
        .spacing(gap::S);
        column![
            title,
            text(localizer.text("packages-git-address")).size(font_size::SMALL),
            field,
        ]
        .push(self.state(localizer))
        .push(actions)
        .spacing(gap::S)
        .into()
    }

    fn state<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let (words, tone) = match &self.work {
            Work::None => return None,
            Work::Runs => (localizer.text("packages-git-runs"), Tone::Neutral),
            Work::Failed(problem) => (problem.text(localizer), Tone::Danger),
        };
        Some(
            text(words)
                .size(font_size::SMALL)
                .style(style::tone(tone))
                .into(),
        )
    }
}

fn package_row<'a>(
    package: &'a Named,
    selected: bool,
    localizer: &'a Localizer,
) -> Element<'a, Message> {
    let row = in_list(
        package.name.as_str(),
        package.version(),
        Some(package.about()),
        false,
        selected,
    )
    .on_press(Message::Git(GitMessage::Select(package.name.clone())));
    context_menu(row, package.name.as_str(), move || {
        let line = package.import_line();
        let usable = line.is_some();
        let line = line.unwrap_or_default();
        let insert = Message::Insert(line.clone());
        let mut entries = vec![
            entry(localizer, Icon::TextCursorInput, "packages-insert", insert).enabled(usable),
            entry(localizer, Icon::Copy, "packages-copy", Message::Copy(line)).enabled(usable),
        ];
        if let Some(url) = web_page(&package.address) {
            let open = Message::Link(url);
            entries.push(entry(localizer, Icon::ExternalLink, "packages-repository", open).group());
        }
        let remove = Message::Git(GitMessage::Remove(package.name.clone()));
        entries.push(entry(localizer, Icon::X, "packages-git-remove", remove).group());
        entries
    })
    .into()
}

fn title(package: &Named) -> Element<'_, Message> {
    let name = text(&package.name)
        .font(font::UI_SEMIBOLD)
        .size(font_size::TITLE)
        .line_height(line_height::TITLE);
    let version: Option<Element<'_, Message>> = if package.versions.len() > 1 {
        let versions: Vec<String> = package
            .versions
            .iter()
            .map(|(version, _)| version.clone())
            .collect();
        let shown = package.version().map(ToOwned::to_owned);
        let list = pick_list(versions, shown, |version| {
            Message::Git(GitMessage::SelectVersion(package.name.clone(), version))
        })
        .text_size(font_size::SMALL)
        .padding([gap::XXS, gap::S])
        .style(style::choice)
        .menu_style(style::choices);
        Some(list.into())
    } else {
        package
            .version()
            .map(|version| text(version).style(style::muted).into())
    };
    row![name]
        .push(version)
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
}

fn place(address: &Address) -> Element<'_, Message> {
    let words = text(address.short()).size(font_size::SMALL);
    match web_page(address) {
        Some(url) => button(words)
            .padding(0)
            .style(style::link)
            .on_press(Message::Link(url))
            .into(),
        None => words.style(style::muted).into(),
    }
}

fn web_page(address: &Address) -> Option<String> {
    let address = address.as_str();
    address
        .starts_with("https://")
        .then(|| address.trim_end_matches(".git").to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_text_is_in_the_english_messages() {
        for id in TEXT_IDS {
            assert_ne!(
                Localizer::english().text(id),
                id,
                "{id} has no English text"
            );
        }
    }

    #[test]
    fn each_problem_has_a_text_with_its_details() {
        let text = |error: GitPackageError| GitProblem::from(error).text(&Localizer::english());
        let refused = GitError::Failed("repository not found".to_owned());

        assert_eq!(
            text(GitPackageError::Git(refused)),
            "Git reports: repository not found."
        );
        assert_eq!(
            text(GitPackageError::OtherPackage {
                tag: "v1.0.0".to_owned(),
                name: "tables".to_owned(),
                version: "0.9.0".to_owned(),
            }),
            "The tag v1.0.0 has the package tables 0.9.0."
        );
        assert!(text(GitPackageError::Git(GitError::NotInstalled)).starts_with("Git is not on"));
        assert!(text(GitPackageError::Git(GitError::TimedOut)).contains("in time"));
        assert!(text(GitPackageError::NoVersions).contains("v1.0.0"));
    }

    #[test]
    fn only_a_secure_web_address_opens_in_the_browser() {
        let page = |address: &str| web_page(&Address::parse(address).unwrap());

        assert_eq!(
            page("https://example.org/press/letterhead.git").as_deref(),
            Some("https://example.org/press/letterhead")
        );
        assert_eq!(page("git@example.org:press/letterhead.git"), None);
    }
}
