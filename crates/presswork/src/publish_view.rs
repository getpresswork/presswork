use std::collections::{HashMap, HashSet};
use std::path::Path;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{button, column, container, row};
use iced::{Element, Fill};
use presswork_project::{
    ExportFormat, ExportProfile, ProfileChange, ProfileChangeError, Project, standard_label,
};
use presswork_typst::{PageNames, Problem};
use presswork_ui::context_menu::Entry;
use presswork_ui::icon::Icon;
use presswork_ui::line::width_of;
use presswork_ui::page::{Section, table};
use presswork_ui::status::{status, with_symbol};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{note, problem, small_button, text};
use presswork_ui::{font, font_size, space as gap};

use crate::compiler::{Export, ExportFailure};
use crate::export_check::{self, CheckState};
use crate::export_form::{self, ExportForm};
use crate::i18n::{FluentArgs, Localizer};
use crate::lock_dialog::pages_text;
use crate::price_view;
use crate::problem_groups::{Group, groups};
use crate::problems::problem_text;
use crate::right_click;
use crate::toolchain_panel::sentence;

pub(crate) const PAGE: &str = "publish-page";

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Details,
    Cover,
    Price(price_view::Message),
    AddProfile(Box<ExportProfile>),
    Export(usize),
    /// Exports only the pages that changed after the last complete export.
    ExportChanged(usize),
    ExportAll,
    Open(usize),
    ShowInFolder(usize),
    Exported {
        index: usize,
        run: u64,
        result: Result<Export, ExportFailure>,
    },
    ShowProblem(usize, usize),
    /// Shows the list of problems above the profiles.
    ShowList,
    /// Checks the exported file with its reference program, and downloads the
    /// program first if it is not there.
    Check(usize),
    CheckStep {
        index: usize,
        run: u64,
        step: export_check::Step,
    },
    Add,
    Edit(usize),
    Remove(usize),
    Keep,
    ConfirmRemove(usize),
    Form(export_form::Message),
    /// Opens or closes a part of the list of problems.
    Unfold(String),
    /// Copies the words of a row.
    Copy(String),
}

#[derive(Debug, Clone, PartialEq)]
enum State {
    Running(u64),
    Done(Export),
    Failed(ExportFailure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Trouble {
    Unsaved,
    Changed,
    Failed(String),
}

#[derive(Debug, Default)]
pub(crate) struct PublishView {
    states: HashMap<usize, State>,
    /// The check of the file of each profile, with the number of its run.
    checks: HashMap<usize, (u64, CheckState)>,
    runs: u64,
    form: Option<ExportForm>,
    removing: Option<usize>,
    trouble: Option<Trouble>,
    found: Vec<(String, Problem)>,
    /// The pages of each profile that changed after its last complete export.
    changed: HashMap<String, Vec<usize>>,
    page_names: PageNames,
    groups: Vec<Group>,
    unfolded: HashSet<String>,
}

impl PublishView {
    pub(crate) fn set_found(&mut self, found: Vec<(String, Problem)>, localizer: &Localizer) {
        self.groups = groups(&found, localizer);
        self.found = found;
    }

    pub(crate) fn set_changed(&mut self, changed: HashMap<String, Vec<usize>>, names: PageNames) {
        self.changed = changed;
        self.page_names = names;
    }

    pub(crate) fn is_unfolded(&self, part: &str) -> bool {
        self.unfolded.contains(part)
    }

    pub(crate) fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// The list above the profiles already has each of these problems.
    fn is_above(&self, profile: &str, problems: &[Problem]) -> bool {
        problems.iter().all(|problem| {
            self.found.iter().any(|(name, known)| {
                known == problem && (name == profile || !problem.kind.depends_on_profile())
            })
        })
    }

    pub(crate) fn found(&self) -> &[(String, Problem)] {
        &self.found
    }

    pub(crate) fn start(&mut self, index: usize) -> Option<u64> {
        if self.is_running(index) {
            return None;
        }
        self.runs += 1;
        self.states.insert(index, State::Running(self.runs));
        self.checks.remove(&index);
        Some(self.runs)
    }

    /// The file and the build report of a finished export.
    pub(crate) fn exported(&self, index: usize) -> Option<(&Path, &Path)> {
        match self.states.get(&index)? {
            State::Done(export) => Some((export.files.first()?, &export.report)),
            State::Running(_) | State::Failed(_) => None,
        }
    }

    pub(crate) fn set_check(&mut self, index: usize, state: CheckState) -> u64 {
        self.runs += 1;
        self.checks.insert(index, (self.runs, state));
        self.runs
    }

    pub(crate) fn check_step(&mut self, index: usize, run: u64, step: export_check::Step) {
        if let Some((current, state)) = self.checks.get_mut(&index)
            && *current == run
        {
            state.advance(step);
        }
    }

    /// The profiles whose file waits for the download of its checker.
    pub(crate) fn offered(&self) -> Vec<usize> {
        let mut waiting: Vec<usize> = self
            .checks
            .iter()
            .filter(|(_, (_, state))| matches!(state, CheckState::Offered(..)))
            .map(|(index, _)| *index)
            .collect();
        waiting.sort_unstable();
        waiting
    }

    /// Two downloads at one time could both bring Java.
    pub(crate) fn is_downloading(&self) -> bool {
        self.checks
            .values()
            .any(|(_, state)| matches!(state, CheckState::Downloading(..)))
    }

    /// Gives the pages of a complete export.
    pub(crate) fn finish(
        &mut self,
        index: usize,
        run: u64,
        result: Result<Export, ExportFailure>,
    ) -> Option<Vec<u128>> {
        if self.states.get(&index) != Some(&State::Running(run)) {
            return None;
        }
        let mut pages = Vec::new();
        let state = match result {
            Ok(mut report) => {
                pages = std::mem::take(&mut report.pages);
                State::Done(report)
            }
            Err(failure) => State::Failed(failure),
        };
        self.states.insert(index, state);
        (!pages.is_empty()).then_some(pages)
    }

    fn changed_pages<'a>(
        &self,
        index: usize,
        profile: &str,
        localizer: &Localizer,
    ) -> Option<Element<'a, Message>> {
        let pages = self.changed.get(profile)?;
        let words = pages_text("publish-changed-pages", pages, &self.page_names, localizer);
        let export = small_button(localizer.text("publish-export-changed"), style::secondary)
            .on_press_maybe((!self.is_running(index)).then_some(Message::ExportChanged(index)));
        Some(
            row![
                text(words)
                    .size(font_size::SMALL)
                    .style(style::muted)
                    .width(Fill),
                export,
            ]
            .spacing(gap::M)
            .align_y(Vertical::Center)
            .into(),
        )
    }

    pub(crate) fn first_file(&self, index: usize) -> Option<&Path> {
        self.exported(index).map(|(file, _)| file)
    }

    pub(crate) fn problem(&self, index: usize, problem: usize) -> Option<&Problem> {
        match self.states.get(&index)? {
            State::Done(report) => report.problems.get(problem),
            State::Running(_) | State::Failed(_) => None,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.forget_results();
        self.form = None;
        self.removing = None;
    }

    /// The results belong to a position in the list of profiles.
    pub(crate) fn forget_results(&mut self) {
        self.states.clear();
        self.checks.clear();
        self.changed.clear();
        self.trouble = None;
    }

    /// The document has no errors now, so an export does not fail because of them.
    pub(crate) fn document_is_good(&mut self) {
        self.states
            .retain(|_, state| !matches!(state, State::Failed(ExportFailure::NoPages)));
    }

    pub(crate) fn forget_trouble(&mut self) {
        self.trouble = None;
    }

    pub(crate) fn has_form(&self) -> bool {
        self.form.is_some()
    }

    pub(crate) fn change_profiles(
        &mut self,
        message: Message,
        project: &mut Project,
        unsaved: bool,
    ) -> bool {
        match message {
            Message::Add
            | Message::AddProfile(_)
            | Message::Edit(_)
            | Message::Remove(_)
            | Message::ConfirmRemove(_)
            | Message::Form(export_form::Message::Save)
                if unsaved =>
            {
                self.trouble = Some(Trouble::Unsaved);
            }
            Message::Add => self.open_form(Some(ExportForm::add(project.manifest()))),
            Message::AddProfile(profile) => {
                return self.write(project, &ProfileChange::Add(*profile));
            }
            Message::Edit(index) => self.open_form(ExportForm::edit(project.manifest(), index)),
            Message::Form(export_form::Message::Cancel) => self.open_form(None),
            Message::Remove(index) => {
                self.trouble = None;
                self.removing = Some(index);
            }
            Message::Keep => self.removing = None,
            Message::Unfold(part) => {
                if !self.unfolded.remove(&part) {
                    self.unfolded.insert(part);
                }
            }
            Message::ConfirmRemove(index) => {
                return self.write(project, &ProfileChange::Remove(index));
            }
            Message::Form(export_form::Message::Save) => {
                if let Some(change) = self.form.as_mut().and_then(ExportForm::change) {
                    return self.write(project, &change);
                }
            }
            Message::Form(message) => {
                if let Some(form) = &mut self.form {
                    form.update(message);
                }
            }
            Message::Details
            | Message::ShowList
            | Message::Cover
            | Message::Price(_)
            | Message::Export(_)
            | Message::ExportChanged(_)
            | Message::ExportAll
            | Message::Open(_)
            | Message::ShowInFolder(_)
            | Message::Exported { .. }
            | Message::ShowProblem(..)
            | Message::Copy(_)
            | Message::Check(_)
            | Message::CheckStep { .. } => {}
        }
        false
    }

    fn open_form(&mut self, form: Option<ExportForm>) {
        self.form = form;
        self.removing = None;
        self.trouble = None;
    }

    fn write(&mut self, project: &mut Project, change: &ProfileChange) -> bool {
        match project.change_profiles(change) {
            Ok(()) => {
                tracing::info!("Export profiles changed");
                self.open_form(None);
                match change {
                    ProfileChange::Add(_) => {}
                    ProfileChange::Edit(index, _) => {
                        self.states.remove(index);
                        self.checks.remove(index);
                    }
                    ProfileChange::Remove(removed) => {
                        self.states.retain(|index, _| index < removed);
                        self.checks.retain(|index, _| index < removed);
                    }
                }
                true
            }
            Err(ProfileChangeError::Changed) => {
                tracing::warn!("The manifest has different export profiles");
                self.clear();
                self.trouble = Some(Trouble::Changed);
                true
            }
            Err(error) => {
                tracing::warn!(%error, "The export profiles did not change");
                self.trouble = Some(Trouble::Failed(sentence(&error.to_string())));
                false
            }
        }
    }

    fn trouble_words(&self, localizer: &Localizer) -> Option<String> {
        Some(match self.trouble.as_ref()? {
            Trouble::Unsaved => localizer.text("publish-profiles-unsaved"),
            Trouble::Changed => localizer.text("publish-profiles-changed"),
            Trouble::Failed(error) => {
                let mut args = FluentArgs::new();
                args.set("error", error.clone());
                localizer.format("publish-profiles-failed", &args)
            }
        })
    }

    pub(crate) fn dialog<'a>(&'a self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let form = self.form.as_ref()?;
        let words = self.trouble_words(localizer);
        Some(form.view(localizer, words).map(Message::Form))
    }

    fn is_running(&self, index: usize) -> bool {
        matches!(self.states.get(&index), Some(State::Running(_)))
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        profiles: &[ExportProfile],
        main: &Path,
        from_manifest: bool,
        pinned: Option<&str>,
    ) -> Element<'a, Message> {
        let is_free = (0..profiles.len()).any(|index| !self.is_running(index));
        let mut section = Section::new(localizer.text("publish-title")).control(
            small_button(localizer.text("publish-add"), style::secondary).on_press(Message::Add),
        );
        if profiles.len() > 1 {
            let all = small_button(localizer.text("publish-export-all"), style::primary);
            section = section.control(all.on_press_maybe(is_free.then_some(Message::ExportAll)));
        }
        let trouble = (self.form.is_none())
            .then(|| self.trouble_words(localizer))
            .flatten()
            .map(problem);
        let pinned = pinned.map(|version| {
            let mut args = FluentArgs::new();
            args.set("version", version.to_owned());
            note(localizer.format("publish-program-note", &args))
        });
        let rows = profiles.iter().enumerate().map(|(index, profile)| {
            let is_only = profiles.len() == 1;
            self.profile_view(index, profile, main, (from_manifest, is_only), localizer)
        });
        section
            .push_maybe(trouble)
            .push_maybe(pinned)
            .push(table(rows))
            .into()
    }

    fn buttons<'a>(
        &self,
        index: usize,
        name: &str,
        from_manifest: bool,
        is_only: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut buttons = row![].spacing(gap::S).align_y(Vertical::Center);
        if self.removing == Some(index) {
            let mut args = FluentArgs::new();
            args.set("profile", name.to_owned());
            buttons = buttons
                .push(
                    small_button(
                        localizer.format("publish-confirm-remove", &args),
                        style::danger,
                    )
                    .on_press(Message::ConfirmRemove(index)),
                )
                .push(keep_button(localizer));
        } else {
            buttons = buttons.push(
                small_button(localizer.text("publish-edit"), style::secondary)
                    .on_press(Message::Edit(index)),
            );
            if from_manifest {
                buttons = buttons.push(
                    small_button(localizer.text("publish-remove"), style::secondary)
                        .on_press(Message::Remove(index)),
                );
            }
        }
        let words = localizer.text("publish-export");
        let look = if is_only {
            style::primary
        } else {
            style::secondary
        };
        let export = small_button(words, look)
            .on_press_maybe((!self.is_running(index)).then_some(Message::Export(index)));
        buttons.push(container(export).id(export_id(index))).into()
    }

    /// The commands of the buttons of a profile, for its menu.
    fn commands(&self, index: usize, from_manifest: bool) -> Commands {
        Commands {
            index,
            can_export: !self.is_running(index),
            can_remove: from_manifest && self.removing != Some(index),
            has_file: matches!(self.states.get(&index), Some(State::Done(_))),
        }
    }

    fn profile_view<'a>(
        &'a self,
        index: usize,
        profile: &ExportProfile,
        main: &Path,
        (from_manifest, is_only): (bool, bool),
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let output = profile.template(main).display().to_string();
        let format = summary(profile, localizer);
        let format = (format != profile.name)
            .then(|| text(format).size(font_size::SMALL).style(style::muted));
        let heading = row![
            column![
                row![text(profile.name.clone()).font(font::UI_SEMIBOLD)]
                    .push(format)
                    .spacing(gap::S)
                    .align_y(Vertical::Center),
                text(output)
                    .font(font::MONO)
                    .size(font_size::SMALL)
                    .style(style::muted),
            ]
            .spacing(gap::XXS)
            .width(Fill),
            self.buttons(index, &profile.name, from_manifest, is_only, localizer),
        ]
        .spacing(gap::M)
        .align_y(Vertical::Center);
        let commands = self.commands(index, from_manifest);
        let heading = right_click::row_menu(heading, ("profile", index), localizer, move |words| {
            commands.entries(words)
        });
        let mut lines = column![heading]
            .push(self.changed_pages(index, &profile.name, localizer))
            .spacing(gap::XS);
        match self.states.get(&index) {
            None => {}
            Some(State::Running(_)) => {
                let words = localizer.text("publish-exporting");
                lines = lines.push(with_symbol(Icon::LoaderCircle, Tone::Neutral, words));
            }
            Some(State::Failed(failure)) => {
                lines = lines.push(status(Tone::Danger, failure_text(failure, localizer)));
            }
            Some(State::Done(report)) => {
                let done = status(Tone::Success, done_text(report, localizer));
                let buttons = file_buttons(index, report, localizer);
                lines = lines.push(export_check::with_buttons(done, buttons));
                let check = self.checks.get(&index).map(|(_, state)| {
                    let start = (!self.is_downloading()).then_some(Message::Check(index));
                    export_check::view(
                        state,
                        &profile.standards,
                        &report.page_names,
                        start,
                        localizer,
                    )
                });
                if !report.problems.is_empty() && self.is_above(&profile.name, &report.problems) {
                    let mut args = FluentArgs::new();
                    args.set("count", report.problems.len());
                    let words = localizer.format("publish-problems-above", &args);
                    return lines
                        .push(
                            button(status(Tone::Warning, words))
                                .padding([gap::XXS, 0.0])
                                .style(style::list_item(false))
                                .on_press(Message::ShowList),
                        )
                        .push(check)
                        .width(Fill)
                        .into();
                }
                for (number, problem) in report.problems.iter().enumerate() {
                    let has_source = problem.source.is_some();
                    let words = problem_line(problem_text(problem, localizer), has_source);
                    let words: Element<'_, Message> = if has_source {
                        button(words)
                            .padding([gap::XXS, 0.0])
                            .style(style::list_item(false))
                            .on_press(Message::ShowProblem(index, number))
                            .into()
                    } else {
                        container(words).padding([gap::XXS, 0.0]).into()
                    };
                    let copied = problem_text(problem, localizer);
                    let name = ("problem", index, number);
                    lines = lines.push(right_click::row_menu(
                        words,
                        name,
                        localizer,
                        move |texts| {
                            let go = has_source.then(|| {
                                right_click::go(texts, Message::ShowProblem(index, number))
                            });
                            let copy = right_click::copy(texts, Message::Copy(copied.clone()));
                            go.into_iter().chain([copy]).collect()
                        },
                    ));
                }
                lines = lines.push(check);
            }
        }
        lines.width(Fill).into()
    }
}

/// What the menu of a profile offers.
#[derive(Debug, Clone, Copy)]
struct Commands {
    index: usize,
    can_export: bool,
    can_remove: bool,
    has_file: bool,
}

impl Commands {
    fn entries(self, localizer: &Localizer) -> Vec<Entry<Message>> {
        let index = self.index;
        let entry = |icon, id, message| right_click::entry(localizer, icon, id, message);
        let mut entries = vec![
            entry(Icon::BookUp, "publish-export", Message::Export(index)).enabled(self.can_export),
            entry(Icon::Pencil, "publish-edit", Message::Edit(index)),
        ];
        if self.can_remove {
            entries.push(entry(
                Icon::Trash2,
                "publish-remove",
                Message::Remove(index),
            ));
        }
        if self.has_file {
            let open = entry(
                Icon::SquareArrowOutUpRight,
                "publish-open",
                Message::Open(index),
            );
            entries.push(open.group());
            entries.push(entry(
                Icon::FolderOpen,
                "publish-show",
                Message::ShowInFolder(index),
            ));
        }
        entries
    }
}

/// The pen shows that a click goes to the source.
pub(crate) fn problem_line<'a, M: 'a>(words: String, has_source: bool) -> Element<'a, M> {
    if has_source {
        with_symbol(Icon::SquarePen, Tone::Accent, words)
    } else {
        status(Tone::Warning, words)
    }
}

/// This button covers the place of the Remove button. A double click then does not confirm.
fn keep_button<'a>(localizer: &Localizer) -> Element<'a, Message> {
    let words = localizer.text("publish-keep");
    let width = [&words, &localizer.text("publish-remove")]
        .map(|words| width_of(words, font_size::SMALL, font::UI).ceil())
        .into_iter()
        .fold(0.0, f32::max);
    button(
        text(words)
            .size(font_size::SMALL)
            .width(width)
            .align_x(Horizontal::Center),
    )
    .padding([gap::XS, gap::S])
    .style(style::secondary)
    .on_press(Message::Keep)
    .into()
}

pub(crate) fn export_id(index: usize) -> String {
    format!("export-{index}")
}

fn summary(profile: &ExportProfile, localizer: &Localizer) -> String {
    match profile.format {
        ExportFormat::Pdf if profile.standards.is_empty() => localizer.text("publish-format-pdf"),
        ExportFormat::Pdf => profile
            .standards
            .iter()
            .map(|name| standard_label(name))
            .collect::<Vec<_>>()
            .join(", "),
        ExportFormat::Png => {
            let mut args = FluentArgs::new();
            args.set("ppi", profile.resolution());
            localizer.format("publish-format-png", &args)
        }
        ExportFormat::Svg => localizer.text("publish-format-svg"),
        ExportFormat::Epub => localizer.text("publish-format-epub"),
    }
}

fn file_buttons<'a>(index: usize, export: &Export, localizer: &Localizer) -> Element<'a, Message> {
    let open = (export.files.len() == 1).then(|| {
        small_button(localizer.text("publish-open"), style::secondary)
            .on_press(Message::Open(index))
    });
    row![]
        .push(open)
        .push(
            small_button(localizer.text("publish-show"), style::secondary)
                .on_press(Message::ShowInFolder(index)),
        )
        .spacing(gap::S)
        .into()
}

fn done_text(export: &Export, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("count", export.files.len());
    args.set("report", export.report.display().to_string());
    let first = export.files.first();
    args.set(
        "file",
        first.map_or_else(String::new, |path| path.display().to_string()),
    );
    args.set(
        "folder",
        first
            .and_then(|path| path.parent())
            .map(|folder| folder.display().to_string())
            .filter(|folder| !folder.is_empty())
            .unwrap_or_else(|| localizer.text("publish-project-folder")),
    );
    localizer.format("publish-exported", &args)
}

fn failure_text(failure: &ExportFailure, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    let id = match failure {
        ExportFailure::NeedsEngine => "publish-needs-engine",
        ExportFailure::NoPages => "publish-no-pages",
        ExportFailure::Stopped => "publish-stopped",
        ExportFailure::NoChanges => "publish-no-changes",
        ExportFailure::Outside(path) => {
            args.set("path", path.display().to_string());
            "publish-outside"
        }
        ExportFailure::Export(message) => {
            args.set("error", message.clone());
            "publish-failed"
        }
        ExportFailure::Write(path, message) => {
            args.set("path", path.display().to_string());
            args.set("error", message.clone());
            "publish-write-failed"
        }
    };
    localizer.format(id, &args)
}

pub(crate) fn no_project<'a>(localizer: &Localizer) -> Element<'a, Message> {
    container(
        text(localizer.text("publish-no-project"))
            .style(style::muted)
            .align_x(Horizontal::Center),
    )
    .center(Fill)
    .style(style::page)
    .into()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use iced::Point;
    use iced_test::{selector, simulator};
    use presswork_toolchain::Checker;
    use presswork_typst::ProblemKind;

    use super::*;
    use crate::i18n::Language;

    fn pdf() -> ExportProfile {
        ExportProfile::named("PDF", ExportFormat::Pdf)
    }

    fn print() -> ExportProfile {
        ExportProfile {
            standards: vec!["a-2b".to_owned()],
            output: Some(PathBuf::from("out/book.pdf")),
            ..ExportProfile::named("print", ExportFormat::Pdf)
        }
    }

    fn report() -> Export {
        Export {
            files: vec![PathBuf::from("out/book.pdf")],
            problems: vec![Problem {
                page: Some(2),
                page_name: Some("3".to_owned()),
                kind: ProblemKind::LowResolution {
                    ppi: 120,
                    minimum: 300,
                },
                source: None,
                area: None,
            }],
            report: PathBuf::from("out/print.report.json"),
            pages: Vec::new(),
            page_names: PageNames::default(),
        }
    }

    #[test]
    fn a_project_without_profiles_offers_one_pdf_file() {
        let view = PublishView::default();
        let localizer = Localizer::english();

        let mut ui = simulator(view.view(&localizer, &[pdf()], Path::new("main.typ"), false, None));

        assert!(ui.find("main.pdf").is_ok());
    }

    #[test]
    fn a_profile_shows_its_standards_and_its_file() {
        let view = PublishView::default();
        let localizer = Localizer::english();

        let mut ui =
            simulator(view.view(&localizer, &[print()], Path::new("main.typ"), true, None));

        assert!(ui.find("PDF/A-2b").is_ok());
        assert!(ui.find("out/book.pdf").is_ok());
    }

    #[test]
    fn page_images_show_the_pattern_of_their_file_names() {
        let view = PublishView::default();
        let localizer = Localizer::english();
        let pages = ExportProfile {
            output: Some(PathBuf::from("out/page-{0p}.png")),
            ..ExportProfile::named("Pages", ExportFormat::Png)
        };

        let mut ui = simulator(view.view(&localizer, &[pages], Path::new("main.typ"), true, None));

        assert!(ui.find("PNG, 144 ppi").is_ok());
        assert!(ui.find("out/page-{0p}.png").is_ok());
    }

    #[test]
    fn the_export_button_asks_for_its_profile() {
        let view = PublishView::default();
        let localizer = Localizer::english();
        let mut ui = simulator(view.view(
            &localizer,
            &[pdf(), print()],
            Path::new("main.typ"),
            true,
            None,
        ));

        ui.click(selector::id(export_id(1))).unwrap();

        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::Export(1)]
        ));
    }

    #[test]
    fn a_running_export_does_not_start_again() {
        let mut view = PublishView::default();

        assert!(view.start(0).is_some());
        assert_eq!(view.start(0), None);
        let localizer = Localizer::english();
        let mut ui = simulator(view.view(&localizer, &[pdf()], Path::new("main.typ"), true, None));
        assert!(ui.find("Exporting…").is_ok());
    }

    #[test]
    fn problems_that_the_list_above_has_do_not_show_again() {
        let mut view = PublishView::default();
        let run = view.start(0).unwrap();
        let done = report();
        let known = done.problems.iter().cloned();
        let localizer = Localizer::english();
        view.set_found(
            known.map(|known| ("print".to_owned(), known)).collect(),
            &localizer,
        );

        view.finish(0, run, Ok(done.clone()));

        assert!(view.is_above("print", &done.problems));
        view.set_found(Vec::new(), &localizer);
        assert!(!view.is_above("print", &done.problems));
    }

    #[test]
    fn the_menu_of_a_profile_has_the_commands_of_its_buttons() {
        let view = PublishView::default();
        let localizer = Localizer::english();
        let profiles = [pdf(), print()];
        let ui = || simulator(view.view(&localizer, &profiles, Path::new("main.typ"), true, None));

        let edit = crate::testing::from_menu(ui(), &print().name, "Edit");
        let export = crate::testing::from_menu(ui(), &print().name, "Export");

        assert!(matches!(edit[..], [Message::Edit(1)]));
        assert!(matches!(export[..], [Message::Export(1)]));
    }

    #[test]
    fn the_menu_of_a_profile_offers_the_file_only_after_an_export() {
        let mut view = PublishView::default();
        let localizer = Localizer::english();
        let words = |view: &PublishView| -> Vec<String> {
            let entries = view.commands(0, true).entries(&localizer);
            entries
                .iter()
                .map(|entry| entry.words().to_owned())
                .collect()
        };
        assert_eq!(words(&view), ["Export", "Edit", "Remove"]);

        let run = view.start(0).unwrap();
        view.finish(0, run, Ok(report()));

        assert_eq!(
            words(&view),
            ["Export", "Edit", "Remove", "Open", "Show in folder"]
        );
        assert_eq!(
            words(&view).len(),
            view.commands(0, false).entries(&localizer).len() + 1
        );
    }

    #[test]
    fn the_menu_of_a_problem_copies_its_words() {
        let mut view = PublishView::default();
        let run = view.start(0).unwrap();
        view.finish(0, run, Ok(report()));
        let localizer = Localizer::english();
        let ui = simulator(view.view(&localizer, &[print()], Path::new("main.typ"), true, None));
        let problem = "Page 3: The image has 120 ppi. The profile needs 300 ppi.";

        let copied = crate::testing::from_menu(ui, problem, "Copy the text");

        assert!(matches!(&copied[..], [Message::Copy(words)] if words == problem));
    }

    #[test]
    fn a_finished_export_shows_the_file_and_the_problems() {
        let mut view = PublishView::default();
        let run = view.start(0).unwrap();
        view.finish(0, run, Ok(report()));
        let localizer = Localizer::english();

        let mut ui =
            simulator(view.view(&localizer, &[print()], Path::new("main.typ"), true, None));

        assert!(
            ui.find("Presswork wrote out/book.pdf and the build report out/print.report.json.")
                .is_ok()
        );
        assert!(
            ui.find("Page 3: The image has 120 ppi. The profile needs 300 ppi.")
                .is_ok()
        );
    }

    #[test]
    fn the_buttons_of_a_finished_export_are_at_the_right_end() {
        let mut view = exported_view(1);
        view.set_check(0, CheckState::Running(Checker::VeraPdf));
        let localizer = Localizer::english();
        let mut ui =
            simulator(view.view(&localizer, &[print()], Path::new("main.typ"), true, None));
        let mut place = |words: &str| ui.find(words).unwrap().bounds();

        let done =
            place("Presswork wrote out/book.pdf and the build report out/print.report.json.");
        let problem = place("Page 3: The image has 120 ppi. The profile needs 300 ppi.");
        let folder = place("Show in folder");
        let export = place("Export");

        assert!((done.x - problem.x).abs() < 0.5, "{done:?} {problem:?}");
        assert!(folder.y < problem.y);
        assert!(export.x + export.width - folder.x - folder.width < 1.0);
    }

    #[test]
    fn a_result_of_an_earlier_run_is_ignored() {
        let mut view = PublishView::default();
        let earlier = view.start(0).unwrap();
        view.clear();
        let later = view.start(0).unwrap();

        view.finish(0, earlier, Ok(report()));

        assert_eq!(view.states.get(&0), Some(&State::Running(later)));
    }

    fn exported_view(profiles: usize) -> PublishView {
        let mut view = PublishView::default();
        for index in 0..profiles {
            let run = view.start(index).unwrap();
            view.finish(index, run, Ok(report()));
        }
        view
    }

    #[test]
    fn a_new_export_drops_the_check_of_the_earlier_file() {
        let mut view = exported_view(1);
        view.set_check(0, CheckState::Running(Checker::VeraPdf));

        view.start(0).unwrap();

        assert!(view.checks.is_empty());
    }

    #[test]
    fn a_step_of_an_earlier_check_is_ignored() {
        let mut view = exported_view(1);
        let earlier = view.set_check(0, CheckState::Running(Checker::VeraPdf));
        let later = view.set_check(0, CheckState::Downloading(Checker::VeraPdf, 5));

        view.check_step(0, earlier, export_check::Step::Downloaded(80));
        assert_eq!(
            view.checks[&0].1,
            CheckState::Downloading(Checker::VeraPdf, 5)
        );
        view.check_step(0, later, export_check::Step::Downloaded(80));
        assert_eq!(
            view.checks[&0].1,
            CheckState::Downloading(Checker::VeraPdf, 80)
        );
    }

    #[test]
    fn a_second_download_waits_for_the_first_one() {
        let mut view = exported_view(2);
        view.set_check(1, CheckState::Offered(Checker::VeraPdf, 1));
        let localizer = Localizer::english();
        let offered = |view: &PublishView| {
            let profiles = [print(), print()];
            let mut ui =
                simulator(view.view(&localizer, &profiles, Path::new("main.typ"), true, None));
            ui.click("Download and check").unwrap();
            ui.into_messages().count()
        };

        assert_eq!(offered(&view), 1);
        view.set_check(0, CheckState::Downloading(Checker::VeraPdf, 5));
        assert_eq!(offered(&view), 0);
    }

    #[test]
    fn a_change_of_a_profile_drops_its_check() {
        let (_folder, mut project) = book(TWO);
        let mut view = exported_view(2);
        view.set_check(1, CheckState::Running(Checker::VeraPdf));

        view.change_profiles(Message::ConfirmRemove(1), &mut project, false);

        assert!(view.checks.is_empty());
    }

    #[test]
    fn a_failed_export_tells_why() {
        let mut view = PublishView::default();
        let run = view.start(0).unwrap();
        view.finish(0, run, Err(ExportFailure::NoPages));
        let localizer = Localizer::english();

        let mut ui = simulator(view.view(&localizer, &[pdf()], Path::new("main.typ"), true, None));

        assert!(ui.find(localizer.text("publish-no-pages")).is_ok());
    }

    #[test]
    fn a_correct_document_takes_back_the_message_about_its_errors() {
        let mut view = PublishView::default();
        for (index, failure) in [ExportFailure::NoPages, ExportFailure::Stopped]
            .into_iter()
            .enumerate()
        {
            let run = view.start(index).unwrap();
            view.finish(index, run, Err(failure));
        }

        view.document_is_good();

        assert_eq!(view.states.keys().collect::<Vec<_>>(), [&1]);
    }

    #[test]
    fn a_pinned_version_tells_that_its_program_exports_without_preflight() {
        let view = PublishView::default();
        let localizer = Localizer::english();

        let mut ui = simulator(view.view(
            &localizer,
            &[pdf()],
            Path::new("main.typ"),
            true,
            Some("0.13.1"),
        ));

        assert!(
            ui.find(
                "Typst 0.13.1 does the export for this project. Presswork does not do the preflight checks with this version."
            )
            .is_ok()
        );
    }

    fn book(manifest: &str) -> (tempfile::TempDir, Project) {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("presswork.toml"), manifest).unwrap();
        std::fs::write(folder.path().join("main.typ"), "= Book").unwrap();
        let project = Project::open(folder.path()).unwrap();
        (folder, project)
    }

    const TWO: &str = "[project]\nname = \"Book\"\n\n[[export]]\nname = \"print\"\n\n\
        [[export]]\nname = \"screen\"\n";

    fn names(project: &Project) -> Vec<String> {
        project
            .manifest()
            .export_profiles()
            .into_iter()
            .map(|profile| profile.name)
            .collect()
    }

    fn name_message(name: &str) -> Message {
        Message::Form(export_form::Message::Set(
            export_form::Field::Name,
            name.to_owned(),
        ))
    }

    fn clicked(view: &PublishView, project: &Project, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let manifest = project.manifest();
        let mut ui = simulator(view.view(
            &localizer,
            &manifest.export_profiles(),
            &manifest.main,
            !manifest.exports.is_empty(),
            None,
        ));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn the_form_adds_and_changes_a_profile() {
        let (_folder, mut project) = book("[project]\nname = \"Book\"\n");
        let mut view = PublishView::default();
        let save = || Message::Form(export_form::Message::Save);

        assert!(matches!(
            clicked(&view, &project, "Add profile")[..],
            [Message::Add]
        ));
        assert!(!view.change_profiles(Message::Add, &mut project, false));
        assert!(!view.change_profiles(save(), &mut project, false));
        assert!(view.has_form());
        view.change_profiles(name_message("print"), &mut project, false);
        assert!(view.change_profiles(save(), &mut project, false));
        assert!(!view.has_form());
        assert_eq!(names(&project), ["PDF", "print"]);

        view.change_profiles(Message::Edit(1), &mut project, false);
        view.change_profiles(name_message("press"), &mut project, false);
        assert!(view.change_profiles(save(), &mut project, false));
        assert_eq!(names(&project), ["PDF", "press"]);
    }

    #[test]
    fn a_double_click_does_not_remove_a_profile() {
        let (_folder, mut project) = book(TWO);
        for language in [Language::English, Language::Spanish] {
            let localizer = Localizer::new(language);
            let mut view = PublishView::default();
            let profiles = project.manifest().export_profiles();
            let main = project.manifest().main.clone();
            let mut ui = simulator(view.view(&localizer, &profiles, &main, true, None));
            let first = ui.click(localizer.text("publish-remove").as_str()).unwrap();
            drop(ui);
            view.change_profiles(Message::Remove(0), &mut project, false);

            let button = first.bounds();
            for across in [button.x, button.center_x(), button.x + button.width - 1.0] {
                let mut ui = simulator(view.view(&localizer, &profiles, &main, true, None));
                ui.point_at(Point::new(across, button.center_y()));
                let _ = ui.simulate(iced_test::simulator::click());

                let second: Vec<Message> = ui.into_messages().collect();
                assert!(matches!(second[..], [Message::Keep]), "{second:?}");
            }
        }
    }

    #[test]
    fn cancel_closes_the_form_without_a_change() {
        let (_folder, mut project) = book(TWO);
        let mut view = PublishView::default();

        view.change_profiles(Message::Edit(0), &mut project, false);
        view.change_profiles(name_message("press"), &mut project, false);
        let cancel = Message::Form(export_form::Message::Cancel);

        assert!(!view.change_profiles(cancel, &mut project, false));
        assert!(!view.has_form());
        assert_eq!(names(&project), ["print", "screen"]);
    }

    #[test]
    fn remove_needs_a_second_click_on_a_button_with_the_name() {
        let (_folder, mut project) = book(TWO);
        let mut view = PublishView::default();

        assert!(matches!(
            clicked(&view, &project, "Remove")[..],
            [Message::Remove(0)]
        ));
        assert!(!view.change_profiles(Message::Remove(0), &mut project, false));
        assert!(matches!(
            clicked(&view, &project, "Keep")[..],
            [Message::Keep]
        ));
        assert!(matches!(
            clicked(&view, &project, "Remove print")[..],
            [Message::ConfirmRemove(0)]
        ));
        assert!(view.change_profiles(Message::ConfirmRemove(0), &mut project, false));

        assert_eq!(names(&project), ["screen"]);
        assert_eq!(view.removing, None);
    }

    #[test]
    fn the_built_in_profile_has_no_remove_button() {
        let localizer = Localizer::english();
        let view = PublishView::default();

        let mut ui = simulator(view.view(&localizer, &[pdf()], Path::new("main.typ"), false, None));

        assert!(ui.find("Edit").is_ok());
        assert!(ui.find("Remove").is_err());
    }

    #[test]
    fn a_change_of_a_profile_drops_only_the_results_that_do_not_agree() {
        let (_folder, mut project) = book(TWO);
        let mut view = PublishView::default();
        for index in [0, 1] {
            let run = view.start(index).unwrap();
            view.finish(index, run, Ok(report()));
        }

        view.change_profiles(Message::ConfirmRemove(1), &mut project, false);
        assert_eq!(view.states.keys().collect::<Vec<_>>(), [&0]);

        view.change_profiles(Message::Edit(0), &mut project, false);
        let save = Message::Form(export_form::Message::Save);
        view.change_profiles(save, &mut project, false);
        assert_eq!(view.states.len(), 0);
    }

    #[test]
    fn a_manifest_with_unsaved_text_stays_as_it_is() {
        let (_folder, mut project) = book(TWO);
        let localizer = Localizer::english();
        let mut view = PublishView::default();

        assert!(!view.change_profiles(Message::Add, &mut project, true));
        assert!(!view.change_profiles(Message::ConfirmRemove(0), &mut project, true));

        assert!(!view.has_form());
        assert_eq!(names(&project), ["print", "screen"]);
        let mut ui = simulator(view.view(&localizer, &[pdf()], Path::new("main.typ"), true, None));
        assert!(ui.find(localizer.text("publish-profiles-unsaved")).is_ok());
    }

    #[test]
    fn a_manifest_that_a_different_program_changed_shows_its_profiles() {
        let (folder, mut project) = book(TWO);
        let localizer = Localizer::english();
        let mut view = PublishView::default();
        view.change_profiles(Message::Edit(0), &mut project, false);
        let other = "[project]\nname = \"Book\"\n\n[[export]]\nname = \"web\"\n";
        std::fs::write(folder.path().join("presswork.toml"), other).unwrap();

        let save = Message::Form(export_form::Message::Save);
        assert!(view.change_profiles(save, &mut project, false));

        assert_eq!(names(&project), ["web"]);
        assert!(!view.has_form());
        let mut ui = simulator(view.view(&localizer, &[pdf()], Path::new("main.typ"), true, None));
        assert!(ui.find(localizer.text("publish-profiles-changed")).is_ok());
    }

    #[test]
    fn each_text_of_the_workspace_has_english_text() {
        let localizer = Localizer::english();

        for id in [
            "publish-title",
            "publish-program-note",
            "publish-no-project",
            "publish-export",
            "publish-exporting",
            "publish-exported",
            "publish-project-folder",
            "publish-needs-engine",
            "publish-no-pages",
            "publish-stopped",
            "publish-outside",
            "publish-failed",
            "publish-write-failed",
            "publish-format-pdf",
            "publish-format-png",
            "publish-format-svg",
            "publish-add",
            "publish-edit",
            "publish-remove",
            "publish-keep",
            "publish-confirm-remove",
            "publish-profiles-unsaved",
            "publish-profiles-changed",
            "publish-profiles-failed",
        ] {
            assert_ne!(localizer.text(id), id);
        }
    }
}
