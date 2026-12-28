use std::path::Path;

use presswork_project::{ExportProfile, standard_label};
use presswork_toolchain::{
    Checker, Checkers, Client, FileCheck, Finding, ToolchainError, add_check, block_on,
};
use presswork_typst::{Export, PageNames, Severity};

use crate::i18n::{FluentArgs, Localizer};
use crate::run::{Console, Failed, Places, USER_AGENT, data_folder};

const MEGABYTE: u64 = 1_000_000;

/// Checks the exported files with the reference programs of their standards.
pub(crate) struct Verifier {
    checkers: Checkers,
}

impl Verifier {
    pub(crate) fn open(folder: Option<&Path>, console: &mut Console<'_>) -> Result<Self, Failed> {
        let folder =
            folder.map_or_else(|| data_folder("checkers"), |path| Some(path.to_path_buf()));
        let folder = folder.ok_or_else(|| console.fail("verify-no-folder", &FluentArgs::new()))?;
        let checkers = Checkers::new(folder).map_err(|error| {
            let mut args = FluentArgs::new();
            args.set("error", error.to_string());
            console.fail("verify-no-list", &args)
        })?;
        Ok(Self { checkers })
    }

    pub(crate) fn check(
        &self,
        root: &Path,
        profile: &ExportProfile,
        export: &Export,
        places: &Places<'_>,
        console: &mut Console<'_>,
    ) -> Result<(), Failed> {
        let (Some(checker), Some(file)) = (Checker::of(profile), export.files.first()) else {
            return Ok(());
        };
        let shown = places.shown(file);
        let fail = |console: &mut Console<'_>, error: String| {
            let mut args = FluentArgs::new();
            args.set("program", checker.name());
            args.set("path", shown.clone());
            args.set("error", error);
            console.fail("verify-failed", &args)
        };
        self.install(checker, console)
            .map_err(|error| fail(console, error.to_string()))?;
        let path = root.join(file);
        let check = block_on(self.checkers.check(checker, &path, &profile.standards))
            .flatten()
            .map_err(|error| fail(console, error.to_string()))?;
        add_check(&root.join(&export.report), file, &check)
            .map_err(|error| fail(console, error.to_string()))?;
        tell(
            &check,
            &profile.standards,
            &export.page_names,
            &shown,
            console,
        );
        if check.agrees() { Ok(()) } else { Err(Failed) }
    }

    fn install(&self, checker: Checker, console: &mut Console<'_>) -> Result<(), ToolchainError> {
        if self.checkers.is_installed(checker) {
            return Ok(());
        }
        if let Some(bytes) = self.checkers.missing_bytes(checker) {
            let mut args = FluentArgs::new();
            args.set("program", checker.name());
            args.set("size", bytes.div_ceil(MEGABYTE));
            console.tell("verify-download", &args);
        }
        let client = Client::new(USER_AGENT)?;
        block_on(self.checkers.install(&client, checker, |_| {})).flatten()
    }
}

fn tell(
    check: &FileCheck,
    standards: &[String],
    page_names: &PageNames,
    shown: &str,
    console: &mut Console<'_>,
) {
    if check.agrees() {
        let mut args = FluentArgs::new();
        args.set("path", shown.to_owned());
        args.set("program", check.program.name());
        args.set("version", check.version.clone());
        let standards = match check.program {
            Checker::VeraPdf => names(standards),
            Checker::EpubCheck => console.localizer.text("verify-epub"),
        };
        args.set("standards", standards);
        console.tell("verify-agrees", &args);
    }
    if !check.missing.is_empty() {
        let mut args = FluentArgs::new();
        args.set("standards", names(&check.missing));
        let message = console.localizer.format("verify-missing", &args);
        console.report(Some(shown.to_owned()), Severity::Error, &message);
    }
    for finding in &check.findings {
        let place = match &finding.place {
            Some(place) => format!("{shown}: {place}"),
            None => shown.to_owned(),
        };
        let severity = if finding.is_warning {
            Severity::Warning
        } else {
            Severity::Error
        };
        let message = message(finding, page_names, &console.localizer);
        console.report(Some(place), severity, &message);
    }
}

fn message(finding: &Finding, page_names: &PageNames, localizer: &Localizer) -> String {
    if finding.rule.is_empty() {
        return finding.message.clone();
    }
    let pages: Vec<usize> = finding
        .pages
        .iter()
        .map(|page| page.saturating_sub(1))
        .collect();
    let mut args = FluentArgs::new();
    args.set("message", finding.message.clone());
    args.set("rule", finding.rule.clone());
    args.set("count", pages.len());
    args.set("pages", page_names.list(&pages));
    localizer.format("verify-fault", &args)
}

fn names(standards: &[String]) -> String {
    let checked = standards.iter().filter(|name| Checker::knows(name));
    let labels: Vec<String> = checked.map(|name| standard_label(name)).collect();
    labels.join(", ")
}
