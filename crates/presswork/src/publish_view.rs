use std::collections::HashMap;
use std::path::{Path, PathBuf};

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Text, button, column, container, row, rule};
use iced::{Element, Fill};
use presswork_project::{ExportFormat, ExportProfile, ProfileChange, ProfileChangeError, Project};
use presswork_typst::Problem;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::widget::{dialog_button, scrollable, small_button};
use presswork_ui::{font, font_size, line_height, size, space as gap};

use crate::compiler::{Export, ExportFailure};
use crate::export_form::{self, ExportForm};
use crate::i18n::{FluentArgs, Localizer};
use crate::lock_dialog::pages_text;
use crate::problems::problem_text;
use crate::toolchain_panel::sentence;

const LIST_WIDTH: f32 = 640.0;

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Details,
    Cover,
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
    Add,
    Edit(usize),
    Remove(usize),
    Keep,
    ConfirmRemove(usize),
    Form(export_form::Message),
    ShowAll,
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
    runs: u64,
    form: Option<ExportForm>,
    removing: Option<usize>,
    trouble: Option<Trouble>,
    found: Vec<(String, Problem)>,
    /// The pages of each profile that changed after its last complete export.
    changed: HashMap<String, Vec<usize>>,
    all: bool,
}

impl PublishView {
    pub(crate) fn set_found(&mut self, found: Vec<(String, Problem)>) {
        self.found = found;
    }

    pub(crate) fn set_changed(&mut self, changed: HashMap<String, Vec<usize>>) {
        self.changed = changed;
    }

    pub(crate) fn shows_all(&self) -> bool {
        self.all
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
        Some(self.runs)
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
        let words = pages_text("publish-changed-pages", pages, localizer);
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
        match self.states.get(&index)? {
            State::Done(report) => report.files.first().map(PathBuf::as_path),
            State::Running(_) | State::Failed(_) => None,
        }
    }

    pub(crate) fn problem(&self, index: usize, problem: usize) -> Option<&Problem> {
        match self.states.get(&index)? {
            State::Done(report) => report.problems.get(problem),
            State::Running(_) | State::Failed(_) => None,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.states.clear();
        self.changed.clear();
        self.form = None;
        self.removing = None;
        self.trouble = None;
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
            Message::ShowAll => self.all = !self.all,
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
            | Message::Cover
            | Message::Export(_)
            | Message::ExportChanged(_)
            | Message::ExportAll
            | Message::Open(_)
            | Message::ShowInFolder(_)
            | Message::Exported { .. }
            | Message::ShowProblem(..) => {}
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
                    }
                    ProfileChange::Remove(removed) => {
                        self.states.retain(|index, _| index < removed);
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
        let all = (profiles.len() > 1).then(|| {
            dialog_button(localizer.text("publish-export-all"), style::primary)
                .on_press_maybe(is_free.then_some(Message::ExportAll))
        });
        let mut content = column![
            row![
                text(localizer.text("publish-title"))
                    .font(font::UI_SEMIBOLD)
                    .size(font_size::TITLE)
                    .line_height(line_height::TITLE)
                    .width(Fill),
                dialog_button(localizer.text("book-details-open"), style::secondary)
                    .on_press(Message::Details),
                dialog_button(localizer.text("publish-cover"), style::secondary)
                    .on_press(Message::Cover),
                dialog_button(localizer.text("publish-add"), style::secondary)
                    .on_press(Message::Add),
            ]
            .push(all)
            .spacing(gap::S)
            .align_y(Vertical::Center)
        ]
        .spacing(gap::M);
        if self.form.is_none()
            && let Some(words) = self.trouble_words(localizer)
        {
            content = content.push(
                text(words)
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        if !from_manifest {
            content = content.push(
                text(localizer.text("publish-default-note"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        if let Some(version) = pinned {
            let mut args = FluentArgs::new();
            args.set("version", version.to_owned());
            content = content.push(
                text(localizer.format("publish-program-note", &args))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        let rows = profiles.iter().enumerate().map(|(index, profile)| {
            column![
                rule::horizontal(1).style(style::hairline),
                self.profile_view(
                    index,
                    profile,
                    main,
                    (from_manifest, profiles.len() == 1),
                    localizer,
                ),
            ]
            .spacing(gap::M)
            .into()
        });
        content
            .push(column(rows).spacing(gap::L))
            .width(Fill)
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
                    small_button(localizer.text("publish-keep"), style::secondary)
                        .on_press(Message::Keep),
                )
                .push(
                    small_button(
                        localizer.format("publish-confirm-remove", &args),
                        style::danger,
                    )
                    .on_press(Message::ConfirmRemove(index)),
                );
            return buttons.into();
        }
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
        let words = localizer.text("publish-export");
        let export = if is_only {
            button(text(words))
                .padding([gap::XS + gap::XXS, gap::M])
                .style(style::primary)
        } else {
            small_button(words, style::secondary)
        };
        let export =
            export.on_press_maybe((!self.is_running(index)).then_some(Message::Export(index)));
        buttons.push(container(export).id(export_id(index))).into()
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
        let heading = row![
            column![
                row![
                    text(profile.name.clone()).font(font::UI_SEMIBOLD),
                    text(summary(profile, localizer))
                        .size(font_size::SMALL)
                        .style(style::muted),
                ]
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
        let mut lines = column![heading]
            .push(self.changed_pages(index, &profile.name, localizer))
            .spacing(gap::XS);
        match self.states.get(&index) {
            None => {}
            Some(State::Running(_)) => {
                lines = lines.push(
                    text(localizer.text("publish-exporting"))
                        .size(font_size::SMALL)
                        .style(style::muted),
                );
            }
            Some(State::Failed(failure)) => {
                lines = lines.push(
                    text(failure_text(failure, localizer))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Danger)),
                );
            }
            Some(State::Done(report)) => {
                lines = lines.push(
                    text(done_text(report, localizer))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Success)),
                );
                lines = lines.push(file_buttons(index, report, localizer));
                if !report.problems.is_empty() && self.is_above(&profile.name, &report.problems) {
                    let mut args = FluentArgs::new();
                    args.set("count", report.problems.len());
                    return lines
                        .push(
                            text(localizer.format("publish-problems-above", &args))
                                .size(font_size::SMALL)
                                .style(style::tone(Tone::Warning)),
                        )
                        .width(Fill)
                        .into();
                }
                for (number, problem) in report.problems.iter().enumerate() {
                    let words = text(problem_text(problem, localizer))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Warning));
                    lines = lines.push(
                        button(problem_line(words, problem.source.is_some()))
                            .padding([gap::XXS, 0.0])
                            .style(style::ghost)
                            .on_press_maybe(
                                problem
                                    .source
                                    .is_some()
                                    .then_some(Message::ShowProblem(index, number)),
                            ),
                    );
                }
            }
        }
        lines.width(Fill).into()
    }
}

/// The mark at the start tells that a click goes to the source.
pub(crate) fn problem_line<'a, M: 'a>(words: Text<'a>, has_source: bool) -> Element<'a, M> {
    let mark = has_source.then(|| {
        icon(Icon::SquarePen)
            .size(size::ICON_SMALL)
            .style(style::tone(Tone::Accent))
    });
    row![]
        .push(mark)
        .push(words)
        .spacing(gap::XS)
        .align_y(Vertical::Center)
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

pub(crate) fn standard_label(name: &str) -> String {
    if name.starts_with(|character: char| character.is_ascii_digit()) {
        return format!("PDF {name}");
    }
    match name.split_once('-') {
        Some((family, version)) => format!("PDF/{}-{version}", family.to_uppercase()),
        None => format!("PDF/{}", name.to_uppercase()),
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

pub(crate) fn page<'a, Message: 'a>(
    sections: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    let sections = column(sections).spacing(gap::XXL).width(LIST_WIDTH);
    let content = container(sections).center_x(Fill).padding(gap::XL);
    container(scrollable(content).width(Fill).height(Fill))
        .width(Fill)
        .height(Fill)
        .style(style::page)
        .into()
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
    use iced_test::{selector, simulator};
    use presswork_typst::ProblemKind;

    use super::*;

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
                kind: ProblemKind::LowResolution {
                    ppi: 120,
                    minimum: 300,
                },
                source: None,
                area: None,
            }],
            report: PathBuf::from("out/print.report.json"),
            pages: Vec::new(),
        }
    }

    #[test]
    fn a_project_without_profiles_offers_one_pdf_file() {
        let view = PublishView::default();
        let localizer = Localizer::english();

        let mut ui = simulator(view.view(&localizer, &[pdf()], Path::new("main.typ"), false, None));

        assert!(ui.find("main.pdf").is_ok());
        assert!(ui.find(localizer.text("publish-default-note")).is_ok());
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
        view.set_found(known.map(|known| ("print".to_owned(), known)).collect());

        view.finish(0, run, Ok(done.clone()));

        assert!(view.is_above("print", &done.problems));
        view.set_found(Vec::new());
        assert!(!view.is_above("print", &done.problems));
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
    fn a_result_of_an_earlier_run_is_ignored() {
        let mut view = PublishView::default();
        let earlier = view.start(0).unwrap();
        view.clear();
        let later = view.start(0).unwrap();

        view.finish(0, earlier, Ok(report()));

        assert_eq!(view.states.get(&0), Some(&State::Running(later)));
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
    fn a_page_shows_each_of_its_sections() {
        let sections = ["Export", "Proof links"].map(|words| Element::<Message>::from(text(words)));

        let mut ui = simulator(page(sections));

        assert!(ui.find("Export").is_ok());
        assert!(ui.find("Proof links").is_ok());
    }

    #[test]
    fn standards_have_the_names_of_the_standards() {
        assert_eq!(standard_label("a-2b"), "PDF/A-2b");
        assert_eq!(standard_label("ua-1"), "PDF/UA-1");
        assert_eq!(standard_label("1.7"), "PDF 1.7");
    }

    #[test]
    fn each_text_of_the_workspace_has_english_text() {
        let localizer = Localizer::english();

        for id in [
            "publish-title",
            "publish-default-note",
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
