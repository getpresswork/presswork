use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use futures::SinkExt;
use futures::channel::mpsc;
use iced::alignment::Vertical;
use iced::futures::Stream;
use iced::widget::{Button, button, column, container, progress_bar, row, rule, space, tooltip};
use iced::{Element, Fill, FillPortion, Task, padding};
use presswork_toolchain::{
    Checker, Checkers, Client, Engine, Platform, Progress, Release, Toolchains, Uv, Version,
    VersionReq,
};
use presswork_typst::PageLayout;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::scrollable;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, line_height, size, space as gap};

use crate::chrome;
use crate::dictionary_list::{self, DictionaryList};
use crate::i18n::{FluentArgs, Localizer};
use crate::tool_header;

const DICTIONARIES: &str = "dictionaries";
const CHECKERS: &str = "checkers";
const UV: &str = "uv";
const VERSION_WIDTH: f32 = 96.0;
const SIZE_WIDTH: f32 = 64.0;
const ROW_HEIGHT: f32 = 28.0;
const PROGRESS_LENGTH: f32 = 80.0;
const PROGRESS_GIRTH: f32 = 4.0;
const MEGABYTE: u64 = 1_000_000;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 30] = [
    "status-typst",
    "status-typst-official",
    "status-typst-missing",
    "status-typst-invalid",
    "toolchains-title",
    "toolchains-installed",
    "toolchains-available",
    "toolchains-built-in",
    "toolchains-built-in-official",
    "toolchains-use",
    "toolchains-remove",
    "toolchains-install",
    "toolchains-installing",
    "toolchains-load-error",
    "toolchains-retry",
    "toolchains-all-installed",
    "toolchains-size",
    "toolchains-project-none",
    "toolchains-project-built-in",
    "toolchains-project-official",
    "toolchains-project-managed",
    "toolchains-project-missing",
    "toolchains-project-invalid",
    "toolchains-install-error",
    "toolchains-remove-error",
    "toolchains-pin-error",
    "toolchains-no-folder",
    "toolchains-checkers",
    "toolchains-python",
    "toolchains-checker-error",
];

const IN_USE: &str = "toolchains-in-use";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Choice {
    Engine(Engine),
    InvalidPin(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Releases {
    NotLoaded,
    Loading,
    Loaded(Vec<Release>),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Problem {
    Install(Version, String),
    Remove(Version, String),
    RemoveChecker(Checker, String),
    RemoveUv(String),
    NoFolder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    Now,
    Possible,
    NoProject,
}

#[derive(Debug)]
pub(crate) struct ToolchainPanel {
    toolchains: Option<Toolchains>,
    client: Option<Client>,
    embedded: Version,
    open: bool,
    installed: Vec<Version>,
    releases: Releases,
    installing: BTreeMap<Version, u8>,
    wanted: Option<VersionReq>,
    problem: Option<Problem>,
    dictionaries: DictionaryList,
    checkers: Option<Checkers>,
    uv: Option<Uv>,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Toggle,
    Close,
    Reload,
    Loaded(Result<Vec<Release>, String>),
    Install(Version),
    InstallPinned(VersionReq),
    Progress(Version, u8),
    Installed(Version, Result<(), String>),
    Remove(Version),
    Use(Version, PageLayout),
    Dictionaries(dictionary_list::Message),
    RemoveChecker(Checker),
    RemoveUv,
}

impl ToolchainPanel {
    pub(crate) fn new(root: Option<PathBuf>, embedded: Version) -> Self {
        let data = root.as_deref().and_then(Path::parent);
        let dictionaries = data.map(|data| data.join(DICTIONARIES));
        let checkers = data.and_then(|data| {
            Checkers::new(data.join(CHECKERS))
                .inspect_err(|error| tracing::error!(%error, "The list of checkers is not valid"))
                .ok()
        });
        let uv = data.and_then(|data| {
            Uv::new(data.join(UV))
                .inspect_err(|error| tracing::error!(%error, "The list of uv is not valid"))
                .ok()
        });
        let mut panel = Self {
            toolchains: root.map(Toolchains::new),
            client: None,
            embedded,
            open: false,
            installed: Vec::new(),
            releases: Releases::NotLoaded,
            installing: BTreeMap::new(),
            wanted: None,
            problem: None,
            dictionaries: DictionaryList::new(dictionaries),
            checkers,
            uv,
        };
        panel.refresh();
        panel
    }

    pub(crate) fn data_folder(&self) -> Option<&Path> {
        self.toolchains.as_ref()?.root().parent()
    }

    pub(crate) fn checkers(&self) -> Option<&Checkers> {
        self.checkers.as_ref()
    }

    /// The program that installs Python and its packages.
    pub(crate) fn uv(&self) -> Option<&Uv> {
        self.uv.as_ref()
    }

    pub(crate) fn installed_dictionaries(&self) -> &[String] {
        self.dictionaries.installed()
    }

    pub(crate) fn dictionary_root(&self) -> Option<PathBuf> {
        self.dictionaries.root()
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    pub(crate) fn embedded(&self) -> &Version {
        &self.embedded
    }

    pub(crate) fn installed(&self) -> &[Version] {
        &self.installed
    }

    pub(crate) fn executable(&self, version: &Version) -> Option<PathBuf> {
        self.toolchains
            .as_ref()
            .map(|toolchains| toolchains.executable(version))
    }

    pub(crate) fn available(&self, pin: Option<&VersionReq>) -> Vec<&Release> {
        let Releases::Loaded(releases) = &self.releases else {
            return Vec::new();
        };
        let platform = Platform::current();
        let stable_agrees = pin.is_some_and(|pin| {
            releases
                .iter()
                .any(|release| release.is_stable() && pin.matches(&release.version))
        });
        releases
            .iter()
            .filter(|release| {
                release
                    .file(&platform)
                    .is_some_and(|file| file.digest.is_some())
            })
            .filter(|release| {
                release.version != self.embedded && !self.installed.contains(&release.version)
            })
            .filter(|release| {
                release.is_stable()
                    || pin.is_some_and(|pin| !stable_agrees && pin.matches(&release.version))
            })
            .collect()
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Toggle => {
                self.open = !self.open;
                if self.open && self.releases == Releases::NotLoaded {
                    return self.load();
                }
            }
            Message::Close => self.open = false,
            Message::Reload => return self.load(),
            Message::Loaded(Ok(releases)) => {
                self.releases = Releases::Loaded(releases);
                return self.install_wanted();
            }
            Message::Loaded(Err(error)) => {
                tracing::warn!(%error, "The list of Typst versions is not available");
                self.releases = Releases::Failed(error);
                self.wanted = None;
            }
            Message::Install(version) => return self.install(version),
            Message::InstallPinned(pin) => {
                self.open = true;
                self.wanted = Some(pin);
                match self.releases {
                    Releases::Loaded(_) => return self.install_wanted(),
                    Releases::Loading => {}
                    Releases::NotLoaded | Releases::Failed(_) => return self.load(),
                }
            }
            Message::Progress(version, percent) => {
                self.installing.insert(version, percent);
            }
            Message::Installed(version, result) => {
                self.installing.remove(&version);
                if let Err(error) = result {
                    self.problem = Some(Problem::Install(version, error));
                }
                self.refresh();
            }
            Message::Remove(version) => self.remove(&version),
            Message::RemoveChecker(checker) => self.remove_checker(checker),
            Message::RemoveUv => {
                let removed = self.uv.as_ref().map_or(Ok(()), Uv::remove);
                self.problem = removed
                    .inspect_err(|error| tracing::warn!(%error, "uv was not removed"))
                    .err()
                    .map(|error| Problem::RemoveUv(error.to_string()));
            }
            Message::Use(..) => {}
            Message::Dictionaries(message) => {
                let client = self.client();
                return self
                    .dictionaries
                    .update(message, client)
                    .map(Message::Dictionaries);
            }
        }
        Task::none()
    }

    fn remove_checker(&mut self, checker: Checker) {
        self.problem = None;
        if let Some(checkers) = &self.checkers
            && let Err(error) = checkers.remove(checker)
        {
            tracing::warn!(%error, checker = checker.name(), "The checker was not removed");
            self.problem = Some(Problem::RemoveChecker(checker, error.to_string()));
        }
    }

    fn load(&mut self) -> Task<Message> {
        let client = match self.client() {
            Ok(client) => client,
            Err(error) => {
                self.releases = Releases::Failed(error);
                return Task::none();
            }
        };
        self.releases = Releases::Loading;
        Task::perform(
            async move { client.releases().await.map_err(|error| error.to_string()) },
            Message::Loaded,
        )
    }

    pub(crate) fn client(&mut self) -> Result<Client, String> {
        if let Some(client) = &self.client {
            return Ok(client.clone());
        }
        let client = Client::new(&user_agent()).map_err(|error| error.to_string())?;
        self.client = Some(client.clone());
        Ok(client)
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.wanted.is_some() || !self.installing.is_empty()
    }

    fn install_wanted(&mut self) -> Task<Message> {
        let Some(pin) = self.wanted.take() else {
            return Task::none();
        };
        let newest = self
            .available(Some(&pin))
            .into_iter()
            .map(|release| release.version.clone())
            .filter(|version| pin.matches(version))
            .max();
        newest.map_or_else(Task::none, |version| self.install(version))
    }

    fn install(&mut self, version: Version) -> Task<Message> {
        self.problem = None;
        let Some(toolchains) = self.toolchains.clone() else {
            self.problem = Some(Problem::NoFolder);
            return Task::none();
        };
        let Some(release) = self.release(&version).cloned() else {
            return Task::none();
        };
        let client = match self.client() {
            Ok(client) => client,
            Err(error) => {
                self.problem = Some(Problem::Install(version, error));
                return Task::none();
            }
        };
        self.installing.insert(version, 0);
        Task::run(install(toolchains, client, release), |message| message)
    }

    fn remove(&mut self, version: &Version) {
        self.problem = None;
        let Some(toolchains) = &self.toolchains else {
            self.problem = Some(Problem::NoFolder);
            return;
        };
        match toolchains.remove(version) {
            Ok(()) => tracing::info!(%version, "Typst version removed"),
            Err(error) => {
                tracing::warn!(%error, %version, "Typst version not removed");
                self.problem = Some(Problem::Remove(version.clone(), error.to_string()));
            }
        }
        self.refresh();
    }

    fn refresh(&mut self) {
        self.installed = match self.toolchains.as_ref().map(Toolchains::installed) {
            Some(Ok(versions)) => versions,
            Some(Err(error)) => {
                tracing::warn!(%error, "The installed Typst versions are not available");
                Vec::new()
            }
            None => Vec::new(),
        };
    }

    fn release(&self, version: &Version) -> Option<&Release> {
        let Releases::Loaded(releases) = &self.releases else {
            return None;
        };
        releases.iter().find(|release| release.version == *version)
    }

    pub(crate) fn view(
        &self,
        localizer: &Localizer,
        choice: Option<&Choice>,
        layout: PageLayout,
    ) -> Element<'_, Message> {
        let header = tool_header::view(
            localizer,
            "toolchains",
            localizer.text("toolchains-title"),
            Vec::new(),
            Message::Close,
        );
        let project = text(self.project_text(localizer, choice, layout))
            .size(font_size::SMALL)
            .style(style::muted);
        let pin = match choice {
            Some(Choice::Engine(Engine::Missing(pin))) => Some(pin),
            _ => None,
        };
        let lists = row![
            column![container(self.installed_list(localizer, choice, layout)).height(Fill)]
                .push(self.checker_list(localizer).map(tool_header::inset))
                .push(self.python_list(localizer).map(tool_header::inset))
                .spacing(gap::S)
                .width(FillPortion(1)),
            rule::vertical(1).style(style::hairline),
            container(self.available_list(localizer, pin)).width(FillPortion(1)),
            rule::vertical(1).style(style::hairline),
            container(self.dictionaries.view(localizer).map(Message::Dictionaries))
                .width(FillPortion(1)),
        ]
        .spacing(gap::L);
        let mut content = column![header, project].spacing(gap::S);
        if let Some(problem) = &self.problem {
            content = content.push(
                text(problem_text(localizer, problem))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        let lists = container(lists).padding(padding::right(gap::M - gap::XS));
        container(column![tool_header::inset(content), lists].spacing(gap::S))
            .padding(tool_header::AROUND_LISTS)
            .width(Fill)
            .height(size::PANEL)
            .style(style::panel)
            .into()
    }

    fn project_text(
        &self,
        localizer: &Localizer,
        choice: Option<&Choice>,
        layout: PageLayout,
    ) -> String {
        let mut args = FluentArgs::new();
        let id = match choice {
            None => "toolchains-project-none",
            Some(Choice::Engine(Engine::Embedded)) => {
                args.set("version", layout.label(&self.embedded));
                match layout {
                    PageLayout::Corrected => "toolchains-project-built-in",
                    PageLayout::Official => "toolchains-project-official",
                }
            }
            Some(Choice::Engine(Engine::Managed(version))) => {
                args.set("version", version.to_string());
                args.set("embedded", self.embedded.to_string());
                "toolchains-project-managed"
            }
            Some(Choice::Engine(Engine::Missing(pin))) => {
                args.set("pin", crate::app::pin_text(pin));
                "toolchains-project-missing"
            }
            Some(Choice::InvalidPin(pin)) => {
                args.set("pin", pin.clone());
                "toolchains-project-invalid"
            }
        };
        localizer.format(id, &args)
    }

    fn installed_list(
        &self,
        localizer: &Localizer,
        choice: Option<&Choice>,
        layout: PageLayout,
    ) -> Element<'_, Message> {
        let used = match choice {
            Some(Choice::Engine(Engine::Embedded)) => Some((&self.embedded, Some(layout))),
            Some(Choice::Engine(Engine::Managed(version))) => Some((version, None)),
            _ => None,
        };
        let built_in = [PageLayout::Corrected, PageLayout::Official]
            .map(|layout| (&self.embedded, Some(layout)));
        let installed = self.installed.iter().map(|version| (version, None));
        let rows = built_in.into_iter().chain(installed).map(|engine| {
            let state = if used == Some(engine) {
                Use::Now
            } else if choice.is_some() {
                Use::Possible
            } else {
                Use::NoProject
            };
            version_row(localizer, engine.0, engine.1, state)
        });
        column![
            tool_header::inset(heading(localizer, "toolchains-installed")),
            scrollable(column(rows).spacing(gap::XS)).height(Fill)
        ]
        .spacing(gap::S)
        .into()
    }

    /// The Publish workspace downloads the checkers, so this list shows only the
    /// checkers that are on the computer.
    fn checker_list(&self, localizer: &Localizer) -> Option<Element<'_, Message>> {
        let checkers = self.checkers.as_ref()?;
        let rows: Vec<Element<'_, Message>> = Checker::ALL
            .into_iter()
            .filter(|checker| checkers.is_installed(*checker))
            .map(|checker| {
                let version = checkers.version(checker).unwrap_or_default();
                program_row(
                    format!("{} {version}", checker.name()),
                    Message::RemoveChecker(checker),
                    localizer,
                )
            })
            .collect();
        (!rows.is_empty()).then(|| {
            column![heading(localizer, "toolchains-checkers"), column(rows)]
                .spacing(gap::S)
                .into()
        })
    }

    /// The Python tests download uv, so this list is empty before the first test.
    fn python_list(&self, localizer: &Localizer) -> Option<Element<'_, Message>> {
        let uv = self.uv.as_ref().filter(|uv| uv.program().is_some())?;
        let name = format!("uv {}", uv.version().unwrap_or_default());
        let row = program_row(name, Message::RemoveUv, localizer);
        Some(
            column![heading(localizer, "toolchains-python"), row]
                .spacing(gap::S)
                .into(),
        )
    }

    fn available_list(
        &self,
        localizer: &Localizer,
        pin: Option<&VersionReq>,
    ) -> Element<'_, Message> {
        let body: Element<'_, Message> = match &self.releases {
            Releases::NotLoaded | Releases::Loading => skeleton(4).view(),
            Releases::Failed(error) => {
                let mut args = FluentArgs::new();
                args.set("error", sentence(error));
                column![
                    text(localizer.format("toolchains-load-error", &args))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Danger)),
                    action(
                        Icon::RefreshCw,
                        localizer.text("toolchains-retry"),
                        Message::Reload
                    )
                    .padding([gap::XXS, 0.0]),
                ]
                .spacing(gap::S)
                .into()
            }
            Releases::Loaded(_) => {
                let releases = self.available(pin);
                if releases.is_empty() {
                    muted(localizer.text("toolchains-all-installed"))
                } else {
                    let rows = releases
                        .into_iter()
                        .map(|release| self.release_row(localizer, release));
                    scrollable(column(rows).spacing(gap::XS))
                        .height(Fill)
                        .into()
                }
            }
        };
        column![heading(localizer, "toolchains-available"), body]
            .spacing(gap::S)
            .into()
    }

    fn release_row(&self, localizer: &Localizer, release: &Release) -> Element<'_, Message> {
        let mut args = FluentArgs::new();
        let size = release
            .file(&Platform::current())
            .map_or(0, |file| (file.size + MEGABYTE / 2) / MEGABYTE);
        args.set("megabytes", size);
        let state: Element<'_, Message> = match self.installing.get(&release.version) {
            Some(percent) => {
                let mut args = FluentArgs::new();
                args.set("percent", *percent);
                // The words end where the words of the Install buttons end.
                row![
                    progress_bar(0.0..=100.0, f32::from(*percent))
                        .length(PROGRESS_LENGTH)
                        .girth(PROGRESS_GIRTH),
                    muted(localizer.format("toolchains-installing", &args)),
                ]
                .spacing(gap::S)
                .padding(padding::right(gap::S))
                .align_y(Vertical::Center)
                .into()
            }
            None => action(
                Icon::Download,
                localizer.text("toolchains-install"),
                Message::Install(release.version.clone()),
            )
            .into(),
        };
        row![
            text(release.version.to_string())
                .font(font::MONO)
                .size(font_size::SMALL)
                .width(VERSION_WIDTH),
            text(localizer.format("toolchains-size", &args))
                .font(font::MONO)
                .size(font_size::SMALL)
                .style(style::muted)
                .width(SIZE_WIDTH),
            space().width(Fill),
            state
        ]
        .spacing(gap::S)
        .height(ROW_HEIGHT)
        .align_y(Vertical::Center)
        .into()
    }
}

fn version_row<'a>(
    localizer: &Localizer,
    version: &Version,
    layout: Option<PageLayout>,
    state: Use,
) -> Element<'a, Message> {
    let name = layout.map_or_else(|| version.to_string(), |layout| layout.label(version));
    let words = layout.map(|layout| {
        muted(localizer.text(match layout {
            PageLayout::Corrected => "toolchains-built-in",
            PageLayout::Official => "toolchains-built-in-official",
        }))
    });
    let mut label: Element<'a, Message> = row![
        text(name)
            .font(font::MONO)
            .size(font_size::SMALL)
            .width(VERSION_WIDTH)
    ]
    .push(words)
    .spacing(gap::S)
    .width(Fill)
    .into();
    if state == Use::Possible {
        label = chrome::tip(
            label,
            localizer.text("toolchains-use"),
            tooltip::Position::Bottom,
        );
    }
    let mark =
        (state == Use::Now).then(|| container(icon(Icon::Check).size(size::ICON_SMALL)).id(IN_USE));
    let remove = layout.is_none().then(|| {
        action(
            Icon::Trash2,
            localizer.text("toolchains-remove"),
            Message::Remove(version.clone()),
        )
    });
    let content = row![label]
        .push(mark)
        .push(remove)
        .spacing(gap::S)
        .height(Fill)
        .align_y(Vertical::Center);
    let row = button(content)
        .padding([0.0, gap::S])
        .width(Fill)
        .height(ROW_HEIGHT);
    if state == Use::Possible {
        row.style(style::list_item(false))
            .on_press(Message::Use(version.clone(), layout.unwrap_or_default()))
            .into()
    } else {
        row.style(style::still_item(state == Use::Now)).into()
    }
}

fn heading<'a>(localizer: &Localizer, id: &str) -> Element<'a, Message> {
    text(localizer.text(id))
        .size(font_size::CAPTION)
        .line_height(line_height::CAPTION)
        .font(font::UI_MEDIUM)
        .style(style::muted)
        .into()
}

fn muted<'a>(content: String) -> Element<'a, Message> {
    text(content)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

fn action<'a>(symbol: Icon, label: String, message: Message) -> Button<'a, Message> {
    button(
        row![
            icon(symbol).size(size::ICON_SMALL),
            text(label).size(font_size::SMALL)
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center),
    )
    .padding([gap::XXS, gap::S])
    .style(style::link)
    .on_press(message)
}

fn problem_text(localizer: &Localizer, problem: &Problem) -> String {
    let mut args = FluentArgs::new();
    let id = match problem {
        Problem::Install(version, error) => {
            args.set("version", version.to_string());
            args.set("error", sentence(error));
            "toolchains-install-error"
        }
        Problem::Remove(version, error) => {
            args.set("version", version.to_string());
            args.set("error", sentence(error));
            "toolchains-remove-error"
        }
        Problem::RemoveChecker(checker, error) => {
            args.set("program", checker.name());
            args.set("error", sentence(error));
            "toolchains-checker-error"
        }
        Problem::RemoveUv(error) => {
            args.set("program", UV);
            args.set("error", sentence(error));
            "toolchains-checker-error"
        }
        Problem::NoFolder => "toolchains-no-folder",
    };
    localizer.format(id, &args)
}

pub(crate) fn sentence(text: &str) -> String {
    let mut characters = text.chars();
    let Some(first) = characters.next() else {
        return String::new();
    };
    let mut sentence: String = first.to_uppercase().chain(characters).collect();
    if !sentence.ends_with('.') {
        sentence.push('.');
    }
    sentence
}

fn program_row<'a>(name: String, remove: Message, localizer: &Localizer) -> Element<'a, Message> {
    row![
        text(name).size(font_size::SMALL),
        space().width(Fill),
        action(Icon::Trash2, localizer.text("toolchains-remove"), remove),
    ]
    .height(ROW_HEIGHT)
    .align_y(Vertical::Center)
    .into()
}

pub(crate) fn percent(progress: Progress) -> u8 {
    let Some(total) = progress.total.filter(|total| *total > 0) else {
        return 0;
    };
    u8::try_from(progress.received.min(total) * 100 / total).unwrap_or(100)
}

fn install(
    toolchains: Toolchains,
    client: Client,
    release: Release,
) -> impl Stream<Item = Message> {
    iced::stream::channel(16, async move |mut output: mpsc::Sender<Message>| {
        let version = release.version.clone();
        tracing::info!(%version, "Typst installation started");
        let mut progress_output = output.clone();
        let progress_version = version.clone();
        let mut last = None;
        let result = toolchains
            .install(&client, &release, move |progress| {
                let percent = percent(progress);
                if last != Some(percent) {
                    last = Some(percent);
                    let _ = progress_output
                        .try_send(Message::Progress(progress_version.clone(), percent));
                }
            })
            .await;
        match &result {
            Ok(()) => tracing::info!(%version, "Typst installed"),
            Err(error) => tracing::warn!(%error, %version, "Typst not installed"),
        }
        let _ = output
            .send(Message::Installed(
                version,
                result.map_err(|error| error.to_string()),
            ))
            .await;
    })
}

pub(crate) fn user_agent() -> String {
    format!(
        "Presswork/{} (https://github.com/getpresswork/presswork)",
        env!("CARGO_PKG_VERSION")
    )
}

pub(crate) fn toolchain_directory() -> Option<PathBuf> {
    ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|directories| directories.data_local_dir().join("toolchains"))
}

#[cfg(test)]
mod tests {
    use iced::widget::Id;
    use std::path::Path;

    use iced_test::simulator;
    use presswork_toolchain::{Digest, Platform, ReleaseFile};

    use super::*;
    use crate::testing::{Route, collect, serve, waits};

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn release(text: &str) -> Release {
        Release {
            version: version(text),
            files: vec![ReleaseFile {
                name: Platform::current().release_file().unwrap(),
                url: format!("https://example.com/{text}"),
                size: 22_000_000,
                digest: Digest::from_hex(&"a".repeat(64)),
            }],
        }
    }

    fn panel(root: &Path) -> ToolchainPanel {
        ToolchainPanel::new(Some(root.to_path_buf()), version("0.15.1"))
    }

    fn install_folder(root: &Path, text: &str) {
        let folder = root.join("typst").join(text);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(Platform::current().executable()), "binary").unwrap();
    }

    fn load(panel: &mut ToolchainPanel, releases: Vec<Release>) {
        let _ = panel.update(Message::Loaded(Ok(releases)));
    }

    fn available(panel: &ToolchainPanel, pin: Option<&str>) -> Vec<String> {
        let pin = pin.map(|pin| VersionReq::parse(pin).unwrap());
        panel
            .available(pin.as_ref())
            .iter()
            .map(|release| release.version.to_string())
            .collect()
    }

    #[test]
    fn starts_closed_with_the_installed_versions() {
        let root = tempfile::tempdir().unwrap();
        install_folder(root.path(), "0.14.2");

        let panel = panel(root.path());

        assert!(!panel.is_open());
        assert_eq!(panel.installed(), [version("0.14.2")]);
    }

    #[test]
    fn toggle_opens_the_panel_and_starts_to_load_the_list() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());

        let _ = panel.update(Message::Toggle);

        assert!(panel.is_open());
        assert!(waits(panel.view(
            &Localizer::english(),
            None,
            PageLayout::Corrected
        )));
    }

    #[test]
    fn the_hide_button_closes_the_panel() {
        let root = tempfile::tempdir().unwrap();
        let panel = panel(root.path());
        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));

        ui.click(iced_test::selector::id(tool_header::hide_id("toolchains")))
            .unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::Close]),
            "{messages:?}"
        );
    }

    #[test]
    fn install_pinned_waits_for_the_list_and_takes_the_newest_version_that_agrees() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());
        let pin = VersionReq::parse("~0.14").unwrap();

        let _ = panel.update(Message::InstallPinned(pin));
        assert!(panel.is_open());
        assert!(panel.is_busy());
        assert!(panel.installing.is_empty());

        load(
            &mut panel,
            ["0.15.0", "0.14.2", "0.14.1"].map(release).to_vec(),
        );

        let installing: Vec<String> = panel.installing.keys().map(ToString::to_string).collect();
        assert_eq!(installing, ["0.14.2"]);
    }

    #[test]
    fn a_list_that_does_not_load_ends_the_wait() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());
        let pin = VersionReq::parse("=0.14.1").unwrap();

        let _ = panel.update(Message::InstallPinned(pin));
        let _ = panel.update(Message::Loaded(Err("offline".to_owned())));

        assert!(!panel.is_busy());
    }

    #[test]
    fn available_versions_are_stable_and_not_installed_or_built_in() {
        let root = tempfile::tempdir().unwrap();
        install_folder(root.path(), "0.14.2");
        let mut panel = panel(root.path());

        load(
            &mut panel,
            ["0.15.1", "0.15.0", "0.15.0-rc.1", "0.14.2", "0.14.1"]
                .map(release)
                .to_vec(),
        );

        assert_eq!(available(&panel, None), ["0.15.0", "0.14.1"]);
    }

    #[test]
    fn a_pin_that_agrees_only_with_a_candidate_shows_the_candidate() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());

        load(&mut panel, ["0.16.0-rc.1", "0.15.0"].map(release).to_vec());

        assert_eq!(
            available(&panel, Some("=0.16.0-rc.1")),
            ["0.16.0-rc.1", "0.15.0"]
        );
        assert_eq!(available(&panel, Some("0.15")), ["0.15.0"]);
    }

    #[test]
    fn a_release_without_a_digest_or_a_file_is_not_available() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());
        let mut no_digest = release("0.13.1");
        no_digest.files[0].digest = None;
        let mut no_file = release("0.13.0");
        no_file.files.clear();

        load(&mut panel, vec![no_digest, no_file, release("0.12.0")]);

        assert_eq!(available(&panel, None), ["0.12.0"]);
    }

    #[test]
    fn the_rows_start_below_the_title_and_end_at_one_edge() {
        let root = tempfile::tempdir().unwrap();
        install_folder(root.path(), "0.14.2");
        let mut panel = panel(root.path());
        load(&mut panel, vec![release("0.14.1"), release("0.14.0")]);
        let _ = panel.update(Message::Progress(version("0.14.1"), 45));

        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));
        let mut bounds = |words: &str| ui.find(words).unwrap().bounds();
        let [title, heading, row] =
            ["Typst versions and dictionaries", "Installed", "0.14.2"].map(|words| bounds(words).x);
        let [progress, install] = ["Installing 45%", "Install"].map(|words| {
            let bounds = bounds(words);
            bounds.x + bounds.width
        });

        assert_eq!((heading, row), (title, title));
        assert_eq!(progress, install);
    }

    #[test]
    fn a_failed_list_shows_the_problem_and_a_new_attempt() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());

        let _ = panel.update(Message::Loaded(Err(
            "the network request failed: timeout".to_owned()
        )));

        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));
        assert!(
            ui.find(
                "Presswork cannot get the list of versions. The network request failed: timeout."
            )
            .is_ok()
        );
        assert!(ui.find("Try again").is_ok());
    }

    #[test]
    fn the_size_of_a_release_is_rounded_to_megabytes() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());
        let mut small = release("0.15.0");
        small.files[0].size = 22_310_112;
        let mut large = release("0.14.0");
        large.files[0].size = 22_500_000;

        load(&mut panel, vec![small, large]);

        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));
        assert!(ui.find("22 MB").is_ok());
        assert!(ui.find("23 MB").is_ok());
    }

    #[test]
    fn progress_shows_the_percentage_of_an_installation() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());
        load(&mut panel, vec![release("0.15.0")]);

        let _ = panel.update(Message::Progress(version("0.15.0"), 45));

        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));
        assert!(ui.find("Installing 45%").is_ok());
        assert!(ui.find("Install").is_err());
    }

    #[test]
    fn a_finished_installation_moves_the_version_to_the_installed_list() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());
        load(&mut panel, vec![release("0.15.0")]);
        let _ = panel.update(Message::Progress(version("0.15.0"), 100));
        install_folder(root.path(), "0.15.0");

        let _ = panel.update(Message::Installed(version("0.15.0"), Ok(())));

        assert_eq!(panel.installed(), [version("0.15.0")]);
        assert_eq!(available(&panel, None), Vec::<String>::new());
        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));
        assert!(ui.find("Installing 100%").is_err());
    }

    #[test]
    fn a_failed_installation_shows_the_problem() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());

        let _ = panel.update(Message::Installed(
            version("0.15.0"),
            Err("the archive is damaged: bad header".to_owned()),
        ));

        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));
        assert!(
            ui.find("Typst 0.15.0 is not installed. The archive is damaged: bad header.")
                .is_ok()
        );
    }

    #[test]
    fn remove_deletes_an_installed_version() {
        let root = tempfile::tempdir().unwrap();
        install_folder(root.path(), "0.14.2");
        let mut panel = panel(root.path());

        let _ = panel.update(Message::Remove(version("0.14.2")));

        assert_eq!(panel.installed(), Vec::<Version>::new());
    }

    #[test]
    fn the_view_marks_the_version_in_use() {
        let root = tempfile::tempdir().unwrap();
        install_folder(root.path(), "0.14.2");
        let panel = panel(root.path());
        let choice = Choice::Engine(Engine::Managed(version("0.14.2")));

        let mut ui =
            simulator(panel.view(&Localizer::english(), Some(&choice), PageLayout::Corrected));

        let mark = ui.find(Id::new(IN_USE)).unwrap().bounds();
        let used = ui.find("0.14.2").unwrap().bounds();
        assert!(used.y < mark.center_y() && mark.center_y() < used.y + used.height);
        assert!(
            ui.find("This project uses Typst 0.14.2 for the preview. The exports, completion, and other editor help need the built-in Typst 0.15.1.")
                .is_ok()
        );
    }

    #[test]
    fn a_click_on_the_row_of_a_version_asks_to_pin_it() {
        let root = tempfile::tempdir().unwrap();
        let panel = panel(root.path());
        let choice = Choice::Engine(Engine::Missing(VersionReq::parse("=0.13.1").unwrap()));

        let mut ui =
            simulator(panel.view(&Localizer::english(), Some(&choice), PageLayout::Corrected));
        ui.click("With corrections").unwrap();

        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::Use(used, PageLayout::Corrected)] if *used == version("0.15.1")
        ));
    }

    #[test]
    fn a_project_can_use_the_official_pages_of_the_built_in_version() {
        let root = tempfile::tempdir().unwrap();
        let panel = panel(root.path());
        let choice = Choice::Engine(Engine::Embedded);
        let localizer = Localizer::english();

        let mut ui = simulator(panel.view(&localizer, Some(&choice), PageLayout::Corrected));
        assert!(ui.find("With corrections").is_ok());
        assert!(ui.find("Official pages").is_ok());
        assert!(ui.find("0.15.1-pw").is_ok());
        assert!(ui.find("0.15.1").is_ok());
        ui.click("With corrections").unwrap();
        ui.click("Official pages").unwrap();
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::Use(_, PageLayout::Official)]
        ));

        let mut ui = simulator(panel.view(&localizer, Some(&choice), PageLayout::Official));
        ui.click("With corrections").unwrap();
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::Use(_, PageLayout::Corrected)]
        ));
    }

    #[test]
    fn without_a_project_no_version_can_be_used() {
        let root = tempfile::tempdir().unwrap();
        let panel = panel(root.path());

        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));

        ui.click("With corrections").unwrap();
        assert!(
            ui.find("Open a project to select its Typst version.")
                .is_ok()
        );
        assert_eq!(ui.into_messages().count(), 0);
    }

    #[test]
    fn remove_in_the_row_of_a_version_does_not_select_the_version() {
        let root = tempfile::tempdir().unwrap();
        install_folder(root.path(), "0.14.2");
        let panel = panel(root.path());
        let choice = Choice::Engine(Engine::Embedded);

        let mut ui =
            simulator(panel.view(&Localizer::english(), Some(&choice), PageLayout::Corrected));
        ui.click("Remove").unwrap();

        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::Remove(removed)] if *removed == version("0.14.2")
        ));
    }

    #[test]
    fn each_text_of_the_panel_has_english_text() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id);
        }
    }

    #[cfg(unix)]
    #[test]
    fn remove_deletes_an_installed_checker() {
        let root = tempfile::tempdir().unwrap();
        presswork_toolchain::install_fake_checkers(&root.path().join(CHECKERS), "").unwrap();
        let mut panel = panel(&root.path().join("toolchains"));
        let localizer = Localizer::english();
        let title = "Checkers of export files";
        let list = |panel: &ToolchainPanel| panel.checker_list(&localizer).is_some();
        assert!(
            simulator(panel.checker_list(&localizer).unwrap())
                .find(title)
                .is_ok()
        );

        for checker in Checker::ALL {
            assert!(list(&panel));
            let _ = panel.update(Message::RemoveChecker(checker));
        }

        assert!(!list(&panel));
        assert_eq!(panel.problem, None);
    }

    #[test]
    fn the_dictionaries_are_next_to_the_typst_versions() {
        let root = tempfile::tempdir().unwrap();
        let toolchains = root.path().join("toolchains");

        let panel = panel(&toolchains);

        assert_eq!(
            panel.dictionary_root(),
            Some(root.path().join(DICTIONARIES))
        );
    }

    #[test]
    fn close_closes_the_panel_and_use_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());
        let _ = panel.update(Message::Toggle);

        let _ = panel.update(Message::Use(version("0.15.1"), PageLayout::Official));
        assert!(panel.is_open());
        let _ = panel.update(Message::Close);

        assert!(!panel.is_open());
    }

    #[test]
    fn reload_gets_the_list_again() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());
        let _ = panel.update(Message::Loaded(Err("timeout".to_owned())));

        let _ = panel.update(Message::Reload);

        assert_eq!(panel.releases, Releases::Loading);
        assert_eq!(panel.available(None).len(), 0);
    }

    #[test]
    fn without_a_folder_no_version_installs_or_goes_away() {
        let mut panel = ToolchainPanel::new(None, version("0.15.1"));
        load(&mut panel, vec![release("0.15.0")]);

        let _ = panel.update(Message::Install(version("0.15.0")));
        assert_eq!(panel.problem, Some(Problem::NoFolder));
        panel.problem = None;
        let _ = panel.update(Message::Remove(version("0.15.0")));

        assert_eq!(panel.problem, Some(Problem::NoFolder));
        assert!(panel.installing.is_empty());
        assert_eq!(panel.executable(&version("0.15.0")), None);
        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));
        assert!(
            ui.find("Presswork cannot find a folder for the Typst versions.")
                .is_ok()
        );
    }

    #[test]
    fn an_installation_starts_only_for_a_version_of_the_list() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());
        load(&mut panel, vec![release("0.15.0")]);

        let _ = panel.update(Message::Install(version("0.14.0")));
        assert!(panel.installing.is_empty());
        let _ = panel.update(Message::Install(version("0.15.0")));

        assert_eq!(panel.installing.get(&version("0.15.0")), Some(&0));
        assert!(panel.client.is_some());
    }

    #[test]
    fn a_failed_removal_shows_the_problem() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(root.path());

        let _ = panel.update(Message::Remove(version("0.14.2")));

        assert!(matches!(
            &panel.problem,
            Some(Problem::Remove(removed, _)) if *removed == version("0.14.2")
        ));
        let text = problem_text(
            &Localizer::english(),
            &Problem::Remove(version("0.14.2"), "the folder is in use".to_owned()),
        );
        assert_eq!(text, "Typst 0.14.2 is not removed. The folder is in use.");
    }

    #[test]
    fn dictionary_messages_go_to_the_dictionary_list() {
        let root = tempfile::tempdir().unwrap();
        let mut panel = panel(&root.path().join("toolchains"));

        let _ = panel.update(Message::Dictionaries(dictionary_list::Message::Installed(
            "de-DE".to_owned(),
            Err("the server answered with the HTTP status 404".to_owned()),
        )));

        let mut ui = simulator(panel.view(&Localizer::english(), None, PageLayout::Corrected));
        assert!(
            ui.find("Presswork cannot download the German (Germany) dictionary. The server answered with the HTTP status 404.")
                .is_ok()
        );
        assert!(panel.client.is_some());
    }

    #[test]
    fn the_panel_tells_about_the_built_in_version_and_a_bad_pin() {
        let root = tempfile::tempdir().unwrap();
        let panel = panel(root.path());
        let localizer = Localizer::english();

        let built_in = panel.project_text(
            &localizer,
            Some(&Choice::Engine(Engine::Embedded)),
            PageLayout::Corrected,
        );
        let invalid = panel.project_text(
            &localizer,
            Some(&Choice::InvalidPin("x".to_owned())),
            PageLayout::Corrected,
        );

        assert_eq!(
            built_in,
            "This project uses the built-in Typst 0.15.1-pw with the corrections of Presswork for footnotes and split tables."
        );
        assert_eq!(
            invalid,
            "The Typst pin \"x\" in presswork.toml is not valid."
        );
        let mut ui = simulator(panel.view(
            &localizer,
            Some(&Choice::Engine(Engine::Embedded)),
            PageLayout::Corrected,
        ));
        assert!(ui.find(Id::new(IN_USE)).is_ok());
    }

    #[test]
    fn a_sentence_starts_with_a_capital_and_ends_with_a_period() {
        assert_eq!(sentence("the file is missing"), "The file is missing.");
        assert_eq!(sentence("Done."), "Done.");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn the_percent_comes_from_the_received_bytes() {
        let progress = |received, total| Progress { received, total };

        assert_eq!(percent(progress(50, Some(200))), 25);
        assert_eq!(percent(progress(300, Some(200))), 100);
        assert_eq!(percent(progress(50, Some(0))), 0);
        assert_eq!(percent(progress(50, None)), 0);
    }

    #[test]
    fn an_archive_with_a_different_digest_is_not_installed() {
        let root = tempfile::tempdir().unwrap();
        let base = serve(vec![Route::new("GET /typst", vec![7; 2000])]);
        let mut wrong = release("0.15.0");
        wrong.files[0].url = format!("{base}/typst");
        wrong.files[0].size = 2000;

        let messages = collect(install(
            Toolchains::new(root.path()),
            Client::new("presswork-test").unwrap(),
            wrong,
        ));

        assert!(messages.iter().any(|message| matches!(
            message,
            Message::Progress(installing, 100) if *installing == version("0.15.0")
        )));
        assert!(matches!(
            messages.last(),
            Some(Message::Installed(installed, Err(_))) if *installed == version("0.15.0")
        ));
        assert_eq!(
            Toolchains::new(root.path()).installed().unwrap(),
            Vec::<Version>::new()
        );
    }
}
