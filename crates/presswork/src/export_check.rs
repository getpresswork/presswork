use std::path::PathBuf;

use futures::SinkExt;
use futures::channel::mpsc;
use iced::alignment::Vertical;
use iced::futures::Stream;
use iced::widget::{column, progress_bar, row};
use iced::{Element, Fill};
use presswork_project::standard_label;
use presswork_toolchain::{Checker, Checkers, Client, FileCheck, Finding, add_check};
use presswork_typst::PageNames;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{small_button, text};
use presswork_ui::{font_size, space as gap};

use crate::i18n::{FluentArgs, Localizer};
use crate::toolchain_panel::{percent, sentence};

const SHOWN_FINDINGS: usize = 8;
const LONGEST_MESSAGE: usize = 240;
const MEGABYTE: u64 = 1_000_000;
const PROGRESS_LENGTH: f32 = 120.0;
const PROGRESS_GIRTH: f32 = 4.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CheckState {
    /// The checker is not on this computer. The number is the size of the download.
    Offered(Checker, u64),
    Downloading(Checker, u8),
    Running(Checker),
    Done(Box<FileCheck>),
    Failed(Checker, String),
}

impl CheckState {
    fn checker(&self) -> Checker {
        match self {
            Self::Offered(checker, _)
            | Self::Downloading(checker, _)
            | Self::Running(checker)
            | Self::Failed(checker, _) => *checker,
            Self::Done(check) => check.program,
        }
    }

    pub(crate) fn advance(&mut self, step: Step) {
        let checker = self.checker();
        *self = match step {
            Step::Downloaded(percent) => Self::Downloading(checker, percent),
            Step::Started => Self::Running(checker),
            Step::Ended(Ok(check)) => Self::Done(check),
            Step::Ended(Err(error)) => Self::Failed(checker, error),
        };
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Step {
    Downloaded(u8),
    Started,
    Ended(Result<Box<FileCheck>, String>),
}

#[derive(Debug, Clone)]
pub(crate) struct Job {
    pub(crate) checkers: Checkers,
    pub(crate) checker: Checker,
    pub(crate) standards: Vec<String>,
    pub(crate) root: PathBuf,
    pub(crate) file: PathBuf,
    pub(crate) report: PathBuf,
}

/// Installs the checker if it is not there, and then checks the file.
pub(crate) fn run(job: Job, client: Result<Client, String>) -> impl Stream<Item = Step> {
    iced::stream::channel(16, async move |mut output: mpsc::Sender<Step>| {
        let result = check(&job, client, &mut output).await;
        match &result {
            Ok(check) => tracing::info!(
                checker = job.checker.name(),
                agrees = check.agrees(),
                "Export file checked"
            ),
            Err(error) => {
                tracing::warn!(checker = job.checker.name(), %error, "The export file was not checked");
            }
        }
        let _ = output.send(Step::Ended(result)).await;
    })
}

async fn check(
    job: &Job,
    client: Result<Client, String>,
    output: &mut mpsc::Sender<Step>,
) -> Result<Box<FileCheck>, String> {
    if !job.checkers.is_installed(job.checker) {
        let client = client?;
        let mut progress_output = output.clone();
        let mut last = None;
        let install = job.checkers.install(&client, job.checker, move |progress| {
            let percent = percent(progress);
            if last != Some(percent) {
                last = Some(percent);
                let _ = progress_output.try_send(Step::Downloaded(percent));
            }
        });
        install.await.map_err(|error| error.to_string())?;
    }
    let _ = output.send(Step::Started).await;
    let check = job
        .checkers
        .check(job.checker, &job.root.join(&job.file), &job.standards)
        .await
        .map_err(|error| error.to_string())?;
    if let Err(error) = add_check(&job.root.join(&job.report), &job.file, &check) {
        tracing::warn!(%error, "The build report did not get the result of the check");
    }
    Ok(Box::new(check))
}

/// `start` is the message of the button that downloads the checker, or that
/// checks again after a failure.
pub(crate) fn view<'a, M: Clone + 'a>(
    state: &CheckState,
    standards: &[String],
    names: &PageNames,
    start: Option<M>,
    localizer: &Localizer,
) -> Element<'a, M> {
    match state {
        CheckState::Offered(checker, bytes) => {
            let mut args = program_args(*checker, standards, localizer);
            args.set("size", bytes.div_ceil(MEGABYTE));
            with_button(
                line(localizer.format("publish-check-offer", &args), style::muted),
                localizer.text("publish-check-download"),
                start,
            )
        }
        CheckState::Downloading(checker, percent) => {
            let mut args = program_args(*checker, standards, localizer);
            args.set("percent", *percent);
            row![
                text(localizer.format("publish-check-loading", &args))
                    .size(font_size::SMALL)
                    .style(style::muted),
                progress_bar(0.0..=100.0, f32::from(*percent))
                    .length(PROGRESS_LENGTH)
                    .girth(PROGRESS_GIRTH),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center)
            .into()
        }
        CheckState::Running(checker) => {
            let args = program_args(*checker, standards, localizer);
            line(
                localizer.format("publish-check-running", &args),
                style::muted,
            )
        }
        CheckState::Failed(checker, error) => {
            let mut args = program_args(*checker, standards, localizer);
            args.set("error", sentence(error));
            with_button(
                line(
                    localizer.format("publish-check-failed", &args),
                    style::tone(Tone::Danger),
                ),
                localizer.text("publish-check-again"),
                start,
            )
        }
        CheckState::Done(check) => result(check, standards, names, localizer),
    }
}

fn result<'a, M: 'a>(
    check: &FileCheck,
    standards: &[String],
    page_names: &PageNames,
    localizer: &Localizer,
) -> Element<'a, M> {
    let mut args = program_args(check.program, standards, localizer);
    args.set("version", check.version.clone());
    args.set("count", check.errors().count());
    let (id, tone) = if check.agrees() {
        ("publish-check-agrees", Tone::Success)
    } else {
        ("publish-check-faults", Tone::Danger)
    };
    let mut lines = column![line(localizer.format(id, &args), style::tone(tone))].spacing(gap::XXS);
    if !check.missing.is_empty() {
        let mut args = FluentArgs::new();
        args.set("standards", names(&check.missing, localizer));
        lines = lines.push(line(
            localizer.format("publish-check-missing", &args),
            style::tone(Tone::Danger),
        ));
    }
    let (warnings, errors): (Vec<_>, Vec<_>) = check
        .findings
        .iter()
        .partition(|finding| finding.is_warning);
    for finding in errors.into_iter().chain(warnings).take(SHOWN_FINDINGS) {
        let tone = if finding.is_warning {
            Tone::Warning
        } else {
            Tone::Danger
        };
        lines = lines.push(line(
            finding_text(finding, page_names, localizer),
            style::tone(tone),
        ));
    }
    if let Some(more) = check.findings.len().checked_sub(SHOWN_FINDINGS + 1) {
        let mut args = FluentArgs::new();
        args.set("count", more + 1);
        lines = lines.push(line(
            localizer.format("publish-check-more", &args),
            style::muted,
        ));
    }
    lines.into()
}

fn finding_text(finding: &Finding, page_names: &PageNames, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("message", short(&finding.message));
    args.set("rule", finding.rule.clone());
    if let Some(place) = &finding.place {
        args.set("place", place.clone());
        return localizer.format("publish-check-fault-place", &args);
    }
    if finding.rule.is_empty() {
        return short(&finding.message);
    }
    args.set("count", finding.pages.len());
    let pages: Vec<usize> = finding
        .pages
        .iter()
        .map(|page| page.saturating_sub(1))
        .collect();
    args.set("pages", page_names.list(&pages));
    localizer.format("publish-check-fault", &args)
}

/// The checkers can write a list of all the elements that are possible at a place.
fn short(message: &str) -> String {
    match message.char_indices().nth(LONGEST_MESSAGE) {
        Some((end, _)) => format!("{}…", message[..end].trim_end()),
        None => sentence(message),
    }
}

fn program_args<'a>(
    checker: Checker,
    standards: &[String],
    localizer: &Localizer,
) -> FluentArgs<'a> {
    let mut args = FluentArgs::new();
    args.set("program", checker.name());
    let standards = match checker {
        Checker::VeraPdf => names(standards, localizer),
        Checker::EpubCheck => localizer.text("publish-check-epub"),
    };
    args.set("standards", standards);
    args
}

fn names(standards: &[String], localizer: &Localizer) -> String {
    standards
        .iter()
        .filter(|name| Checker::knows(name))
        .map(|name| standard_label(name))
        .reduce(|first, second| {
            let mut args = FluentArgs::new();
            args.set("first", first);
            args.set("second", second);
            localizer.format("publish-check-both", &args)
        })
        .unwrap_or_default()
}

fn line<'a, M: 'a>(
    words: String,
    style: impl Fn(&iced::Theme) -> iced::widget::text::Style + 'a,
) -> Element<'a, M> {
    text(words).size(font_size::SMALL).style(style).into()
}

fn with_button<'a, M: Clone + 'a>(
    words: Element<'a, M>,
    label: String,
    message: Option<M>,
) -> Element<'a, M> {
    row![
        iced::widget::container(words).width(Fill),
        small_button(label, style::secondary).on_press_maybe(message),
    ]
    .spacing(gap::M)
    .align_y(Vertical::Center)
    .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::testing::collect;

    const A_2B: &str = "a-2b";

    fn fault(rule: &str, pages: &[usize]) -> Finding {
        Finding {
            is_warning: false,
            rule: rule.to_owned(),
            message: "the font is not in the file".to_owned(),
            pages: pages.to_vec(),
            place: None,
            count: 1,
        }
    }

    fn checked(findings: Vec<Finding>) -> CheckState {
        CheckState::Done(Box::new(FileCheck {
            program: Checker::VeraPdf,
            version: "1.30.4".to_owned(),
            standards: vec![A_2B.to_owned()],
            missing: Vec::new(),
            findings,
        }))
    }

    fn shows(state: &CheckState, standards: &[&str], words: &str) -> bool {
        let standards: Vec<String> = standards.iter().map(|name| (*name).to_owned()).collect();
        let mut ui = simulator(view(
            state,
            &standards,
            &PageNames::default(),
            Some(()),
            &Localizer::english(),
        ));
        ui.find(words).is_ok()
    }

    #[test]
    fn a_checker_that_is_not_here_tells_the_size_of_its_download() {
        let state = CheckState::Offered(Checker::VeraPdf, 78_400_000);

        assert!(shows(
            &state,
            &["1.7", A_2B, "ua-1"],
            "veraPDF can tell if this file agrees with PDF/A-2b and PDF/UA-1. The download has 79 MB."
        ));
    }

    #[test]
    fn the_button_starts_the_download() {
        let state = CheckState::Offered(Checker::EpubCheck, 1);
        let mut ui = simulator(view(
            &state,
            &[],
            &PageNames::default(),
            Some("start"),
            &Localizer::english(),
        ));

        ui.click("Download and check").unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), ["start"]);
    }

    #[test]
    fn a_file_that_agrees_names_the_checker_and_its_version() {
        assert!(shows(
            &checked(Vec::new()),
            &[A_2B],
            "veraPDF 1.30.4 checked the file. It agrees with PDF/A-2b."
        ));
    }

    #[test]
    fn a_fault_shows_its_pages_and_its_rule() {
        let state = checked(vec![fault("6.2.11.4.1", &[1, 2, 3, 7])]);

        assert!(shows(
            &state,
            &[A_2B],
            "Pages 1–3, 7: The font is not in the file. (6.2.11.4.1)"
        ));
    }

    #[test]
    fn a_fault_of_the_complete_file_shows_no_page() {
        let state = checked(vec![fault("6.6.4", &[])]);

        assert!(shows(
            &state,
            &[A_2B],
            "The font is not in the file. (6.6.4)"
        ));
    }

    #[test]
    fn a_fault_in_an_e_book_shows_its_place() {
        let finding = Finding {
            place: Some("OEBPS/one.xhtml, line 4".to_owned()),
            ..fault("RSC-005", &[])
        };

        assert!(shows(
            &checked(vec![finding]),
            &[],
            "OEBPS/one.xhtml, line 4: The font is not in the file. (RSC-005)"
        ));
    }

    #[test]
    fn a_long_message_becomes_shorter() {
        let finding = Finding {
            message: "word ".repeat(100),
            ..fault("RSC-005", &[])
        };

        let words = finding_text(&finding, &PageNames::default(), &Localizer::english());

        assert!(words.ends_with("word… (RSC-005)"), "{words}");
        assert!(words.chars().count() < LONGEST_MESSAGE + 20);
    }

    #[test]
    fn faults_that_do_not_fit_are_counted() {
        let faults = (0..SHOWN_FINDINGS + 3).map(|index| fault(&format!("6.{index}"), &[]));

        assert!(shows(
            &checked(faults.collect()),
            &[A_2B],
            "The build report has 3 more problems."
        ));
    }

    #[test]
    fn a_standard_that_the_file_does_not_claim_is_named() {
        let state = CheckState::Done(Box::new(FileCheck {
            program: Checker::VeraPdf,
            version: "1.30.4".to_owned(),
            standards: vec![A_2B.to_owned()],
            missing: vec!["ua-1".to_owned()],
            findings: Vec::new(),
        }));

        assert!(shows(
            &state,
            &[A_2B, "ua-1"],
            "The file does not say that it is PDF/UA-1."
        ));
    }

    fn job(checkers: Checkers, root: &std::path::Path) -> Job {
        Job {
            checkers,
            checker: Checker::EpubCheck,
            standards: Vec::new(),
            root: root.to_path_buf(),
            file: PathBuf::from("book.epub"),
            report: PathBuf::from("book.report.json"),
        }
    }

    #[test]
    fn a_check_without_a_connection_tells_why_it_failed() {
        let folder = tempfile::tempdir().unwrap();
        let checkers = Checkers::new(folder.path().join("checkers")).unwrap();
        let client = Err("no connection".to_owned());

        let steps = collect(run(job(checkers, folder.path()), client));

        assert!(
            matches!(&steps[..], [Step::Ended(Err(error))] if error == "no connection"),
            "{steps:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_check_puts_its_result_into_the_build_report() {
        let folder = tempfile::tempdir().unwrap();
        let output = r#"{"messages": [{"ID": "RSC-005", "severity": "ERROR",
            "message": "element is not allowed", "locations": []}]}"#;
        let root = folder.path().join("checkers");
        let checkers = presswork_toolchain::install_fake_checkers(&root, output).unwrap();
        std::fs::write(folder.path().join("book.epub"), "book").unwrap();
        let report = folder.path().join("book.report.json");
        std::fs::write(&report, "{}").unwrap();

        let steps = collect(run(job(checkers, folder.path()), Err(String::new())));

        assert!(
            matches!(&steps[..], [Step::Started, Step::Ended(Ok(check))] if !check.agrees()),
            "{steps:?}"
        );
        assert!(std::fs::read_to_string(report).unwrap().contains("RSC-005"));
    }
}
