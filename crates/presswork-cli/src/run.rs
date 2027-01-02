use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use presswork_i18n::numbers;
use presswork_language::{Dictionaries, Dictionary, HouseStyle, RuleProblem, StyleError, WordList};
use presswork_project::{
    Colors, ExportProfile, HOUSE_STYLE, LengthUnit, Manifest, Project, ProjectError, WORD_LIST,
    write_whole,
};
use presswork_toolchain::{Engine, Version, choose, parse_pin};
use presswork_typst::{
    Analysis, Diagnostic, Fonts, Misspelling, Output, PageLayout, Problem, ProblemKind,
    ProfileError, Severity, ShopDataGap, SourceProblem, SourceRange, StyleProblem, World, analyze,
    formatted, refinements, shop_data_now, today,
};

use crate::cli::{Build, Cli, Command, Files, Target};
use crate::i18n::{FluentArgs, Localizer};
use crate::location::line_column;
use crate::packages::{self, Access};
use crate::python;
use crate::verify::Verifier;

pub(crate) const SUCCESS: u8 = 0;
pub(crate) const FAILURE: u8 = 1;
pub(crate) const USER_AGENT: &str = concat!(
    "Presswork CLI/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/getpresswork/presswork)"
);

pub(crate) fn run(cli: &Cli, localizer: Localizer, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut console = Console::new(localizer, out, err);
    let done = match &cli.command {
        Command::Build(build) => work(&build.target, Some(build), &mut console),
        Command::Check(target) => work(target, None, &mut console),
        Command::Format(files) => format(files, &mut console),
        Command::PublishPackage(options) => packages::publish(options, &mut console),
        Command::Test(tests) => python::test(tests, &mut console),
        Command::Engine { packages } => python::engine(packages, &mut console),
        Command::Sandbox { arguments } => python::sandbox(arguments, &mut console),
    };
    match done {
        Ok(()) => SUCCESS,
        Err(Failed) => FAILURE,
    }
}

pub(crate) struct Failed;

fn format(files: &Files, console: &mut Console<'_>) -> Result<(), Failed> {
    let project = Project::open(&files.folder).map_err(|error| console.project_error(&error))?;
    let places = Places {
        folder: &files.folder,
        main: &project.manifest().main,
        text: "",
    };
    let is_typst = |file: &&PathBuf| {
        file.extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("typ"))
    };
    let mut result = Ok(());
    for file in project.files().iter().filter(is_typst) {
        let path = project.root().join(file);
        let mut fail = |id: &str, error: String| {
            let mut args = FluentArgs::new();
            args.set("path", places.shown(file));
            args.set("error", error);
            console.fail(id, &args)
        };
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                result = Err(fail("format-read", error.to_string()));
                continue;
            }
        };
        let Some(formatted) = formatted(&text) else {
            result = Err(fail("format-syntax", String::new()));
            continue;
        };
        if formatted == text {
            continue;
        }
        if files.check {
            result = Err(Failed);
        } else if let Err(error) = write_whole(&path, formatted) {
            result = Err(fail("export-write-failed", error.to_string()));
            continue;
        }
        console.written(&places, file);
    }
    result
}

fn work(target: &Target, build: Option<&Build>, console: &mut Console<'_>) -> Result<(), Failed> {
    let project = Project::open(&target.folder).map_err(|error| console.project_error(&error))?;
    let manifest = project.manifest();
    accept_pin(manifest, console)?;
    let profiles = select(manifest.export_profiles(), &target.profiles).map_err(|name| {
        let mut args = FluentArgs::new();
        args.set("name", name);
        console.fail("profile-unknown", &args)
    })?;
    let text = fs::read_to_string(project.main()).map_err(|error| {
        let mut args = FluentArgs::new();
        args.set("file", manifest.main.display().to_string());
        args.set("error", error.to_string());
        console.fail("project-read", &args)
    })?;
    let access = Access::of_environment(console)?;
    let world = World::open(
        Arc::new(Fonts::embedded()),
        today(),
        project.root().to_path_buf(),
        &manifest.main,
    )
    .with_page_layout(layout(manifest))
    .with_refinements(refinements(manifest))
    .with_packages(packages::folders(&manifest.packages))
    .with_downloader(Some(packages::downloader(access, &manifest.packages)));
    let output = analyze(&Mutex::new(world), &text);
    let places = Places {
        folder: &target.folder,
        main: &manifest.main,
        text: &text,
    };
    for diagnostic in &output.diagnostics {
        console.diagnostic(&places, diagnostic);
    }
    if output
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        return Err(Failed);
    }
    let problems = output.preflight_profiles(&profiles);
    for (profile, problem) in &problems {
        console.problem(&places, problem, &profile.name);
    }
    let Some(build) = build else {
        let others_agree = check_other_documents(&output, &profiles, &places, console);
        let layout = output
            .analysis
            .as_ref()
            .map_or_else(Vec::new, |analysis| analysis.quality(&manifest.typeset));
        for problem in &layout {
            console.problem(&places, problem, "");
        }
        let source = output.analysis.as_ref().map_or_else(Vec::new, |analysis| {
            analysis.source_problems(&manifest.source)
        });
        for problem in &source {
            console.source_problem(&places, problem);
        }
        let misspelled = output
            .analysis
            .as_ref()
            .is_some_and(|analysis| check_spelling(target, &project, analysis, &places, console));
        let styled = output
            .analysis
            .as_ref()
            .is_some_and(|analysis| check_style(&project, analysis, &places, console));
        return if problems.is_empty() && others_agree && !misspelled && !styled {
            Ok(())
        } else {
            Err(Failed)
        };
    };
    let verifier = build
        .verify
        .then(|| Verifier::open(build.checkers.as_deref(), console))
        .transpose()?;
    let mut result = Ok(());
    for profile in &profiles {
        match output.export_profile(profile, project.root(), &manifest.main) {
            Ok(export) => {
                for file in export.files.iter().chain([&export.report]) {
                    console.written(&places, file);
                }
                if let Some(verifier) = &verifier {
                    let checked =
                        verifier.check(project.root(), profile, &export, &places, console);
                    result = result.and(checked);
                }
            }
            Err(error) => result = Err(console.export_error(&places, profile, &error)),
        }
    }
    if build.shop_data {
        result = result.and(write_shop_data(&output, &project, &places, console));
    }
    result
}

/// Writes the ONIX file next to the main file.
fn write_shop_data(
    output: &Output,
    project: &Project,
    places: &Places<'_>,
    console: &mut Console<'_>,
) -> Result<(), Failed> {
    let manifest = project.manifest();
    let facts = output.analysis.as_ref().and_then(Analysis::book_facts);
    let Some(mut facts) = facts else {
        return Err(console.fail("shop-data-no-pages", &FluentArgs::new()));
    };
    if facts.title.trim().is_empty() {
        facts.title.clone_from(&manifest.name);
    }
    let data = shop_data_now(&facts, &manifest.publication).map_err(|gaps| {
        let details: Vec<String> = gaps
            .iter()
            .map(|gap| {
                console.text(match gap {
                    ShopDataGap::Isbn => "shop-data-gap-isbn",
                    ShopDataGap::Title => "shop-data-gap-title",
                    ShopDataGap::Publisher => "shop-data-gap-publisher",
                    ShopDataGap::Published => "shop-data-gap-published",
                })
            })
            .collect();
        let mut args = FluentArgs::new();
        args.set("details", console.list(&details));
        console.fail("shop-data-missing", &args)
    })?;
    let file = manifest
        .main
        .parent()
        .unwrap_or(Path::new(""))
        .join(&data.file);
    fs::write(project.root().join(&file), data.xml).map_err(|error| {
        let mut args = FluentArgs::new();
        args.set("path", places.shown(&file));
        args.set("error", error.to_string());
        console.fail("export-write-failed", &args)
    })?;
    console.written(places, &file);
    Ok(())
}

fn check_other_documents(
    output: &Output,
    profiles: &[ExportProfile],
    places: &Places<'_>,
    console: &mut Console<'_>,
) -> bool {
    let mut agree = true;
    for profile in profiles {
        match output.preflight_other(profile) {
            Ok(problems) => {
                agree &= problems.is_empty();
                for problem in &problems {
                    console.problem(places, problem, &profile.name);
                }
            }
            Err(error) => {
                agree = false;
                let _ = console.export_error(places, profile, &error);
            }
        }
    }
    agree
}

fn check_spelling(
    target: &Target,
    project: &Project,
    analysis: &Analysis,
    places: &Places<'_>,
    console: &mut Console<'_>,
) -> bool {
    let folder = target
        .dictionaries
        .clone()
        .or_else(|| data_folder("dictionaries"));
    let dictionaries = load_dictionaries(folder.as_deref());
    if dictionaries.is_empty() {
        return false;
    }
    let words =
        WordList::parse(&fs::read_to_string(project.root().join(WORD_LIST)).unwrap_or_default());
    let spelling = analysis.spelling(&dictionaries);
    for language in &spelling.missing {
        console.missing_dictionary(language);
    }
    let mut found = false;
    for misspelling in spelling
        .misspellings
        .iter()
        .filter(|misspelling| !words.contains(&misspelling.word))
    {
        console.misspelling(places, misspelling);
        found = true;
    }
    found
}

fn check_style(
    project: &Project,
    analysis: &Analysis,
    places: &Places<'_>,
    console: &mut Console<'_>,
) -> bool {
    let Ok(text) = fs::read_to_string(project.root().join(HOUSE_STYLE)) else {
        return false;
    };
    let style = match HouseStyle::parse(&text) {
        Ok(style) => style,
        Err(error) => {
            console.style_error(&error);
            return true;
        }
    };
    let problems = analysis.style(&style);
    for problem in &problems {
        console.style_problem(places, &style, problem);
    }
    !problems.is_empty()
}

/// A folder with the downloads of the desktop application.
pub(crate) fn data_folder(name: &str) -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|directories| directories.data_local_dir().join(name))
}

fn load_dictionaries(folder: Option<&Path>) -> Dictionaries {
    let mut dictionaries = Dictionaries::default();
    let (Some(folder), Ok(catalog)) = (folder, presswork_toolchain::catalog()) else {
        return dictionaries;
    };
    let installed = presswork_toolchain::Dictionaries::new(folder, &catalog);
    for source in &catalog.sources {
        if let Some((aff, dic)) = installed.read(&source.tag)
            && let Ok(dictionary) = Dictionary::new(&aff, &dic)
        {
            dictionaries.insert(&source.tag, dictionary);
        }
    }
    dictionaries
}

fn layout(manifest: &Manifest) -> PageLayout {
    if manifest.typst_corrections {
        PageLayout::Corrected
    } else {
        PageLayout::Official
    }
}

fn accept_pin(manifest: &Manifest, console: &mut Console<'_>) -> Result<(), Failed> {
    let Some(pin) = &manifest.typst else {
        return Ok(());
    };
    let mut args = FluentArgs::new();
    args.set("pin", pin.clone());
    let Ok(requirement) = parse_pin(pin) else {
        return Err(console.fail("pin-invalid", &args));
    };
    let version = presswork_typst::version();
    let embedded = Version::parse(version).unwrap_or_else(|_| Version::new(0, 0, 0));
    match choose(Some(&requirement), &embedded, &[]) {
        Engine::Embedded => Ok(()),
        Engine::Managed(_) | Engine::Missing(_) => {
            args.set("version", version);
            Err(console.fail("pin-not-built-in", &args))
        }
    }
}

fn select(profiles: Vec<ExportProfile>, names: &[String]) -> Result<Vec<ExportProfile>, String> {
    if let Some(unknown) = names
        .iter()
        .find(|name| !profiles.iter().any(|profile| &profile.name == *name))
    {
        return Err(unknown.clone());
    }
    Ok(profiles
        .into_iter()
        .filter(|profile| names.is_empty() || names.contains(&profile.name))
        .collect())
}

fn colors_id(colors: Colors) -> &'static str {
    match colors {
        Colors::Cmyk => "colors-cmyk",
        Colors::Gray => "colors-gray",
    }
}

pub(crate) struct Places<'a> {
    folder: &'a Path,
    main: &'a Path,
    text: &'a str,
}

impl Places<'_> {
    pub(crate) fn shown(&self, path: &Path) -> String {
        if self.folder == Path::new(".") {
            return path.display().to_string();
        }
        self.folder.join(path).display().to_string()
    }

    fn location(&self, source: &SourceRange) -> String {
        let (path, place) = match source {
            SourceRange::Main(range) => {
                (self.main.to_path_buf(), line_column(self.text, range.start))
            }
            SourceRange::File(path, range) => (
                path.clone(),
                fs::read_to_string(self.folder.join(path))
                    .ok()
                    .and_then(|text| line_column(&text, range.start)),
            ),
        };
        match place {
            Some((line, column)) => format!("{}:{line}:{column}", self.shown(&path)),
            None => self.shown(&path),
        }
    }
}

pub(crate) struct Console<'a> {
    pub(crate) localizer: Localizer,
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
}

impl<'a> Console<'a> {
    pub(crate) fn new(
        localizer: Localizer,
        out: &'a mut dyn Write,
        err: &'a mut dyn Write,
    ) -> Self {
        Self {
            localizer,
            out,
            err,
        }
    }

    /// Writes a line that is not a problem.
    pub(crate) fn tell(&mut self, id: &str, args: &FluentArgs<'_>) {
        let _ = writeln!(self.err, "{}", self.localizer.format(id, args));
    }

    fn text(&self, id: &str) -> String {
        self.localizer.text(id)
    }

    fn list(&self, items: &[String]) -> String {
        self.localizer.list(items)
    }

    pub(crate) fn fail(&mut self, id: &str, args: &FluentArgs<'_>) -> Failed {
        let message = self.localizer.format(id, args);
        self.report(None, Severity::Error, &message);
        Failed
    }

    pub(crate) fn report(&mut self, place: Option<String>, severity: Severity, message: &str) {
        let label = self.localizer.text(match severity {
            Severity::Error => "severity-error",
            Severity::Warning => "severity-warning",
        });
        let _ = match place {
            Some(place) => writeln!(self.err, "{place}: {label}: {message}"),
            None => writeln!(self.err, "{label}: {message}"),
        };
    }

    fn diagnostic(&mut self, places: &Places<'_>, diagnostic: &Diagnostic) {
        let place = diagnostic
            .source
            .as_ref()
            .map(|source| places.location(source));
        self.report(place, diagnostic.severity, &diagnostic.message);
        for hint in &diagnostic.hints {
            let mut args = FluentArgs::new();
            args.set("hint", hint.clone());
            let _ = writeln!(self.err, "  {}", self.localizer.format("hint", &args));
        }
    }

    fn problem(&mut self, places: &Places<'_>, problem: &Problem, profile: &str) {
        let mut message = self.problem_message(&problem.kind, profile);
        if let Some(page) = &problem.page_name {
            let mut args = FluentArgs::new();
            args.set("page", page.clone());
            args.set("problem", message);
            message = self.localizer.format("problem-on-page", &args);
        }
        let place = problem
            .source
            .as_ref()
            .map(|source| places.location(source));
        self.report(place, Severity::Warning, &message);
    }

    fn problem_message(&self, kind: &ProblemKind, profile: &str) -> String {
        let length = |written: String| numbers::decimal(&self.localizer, &written);
        let mut args = FluentArgs::new();
        args.set("profile", profile.to_owned());
        let id = match kind {
            ProblemKind::LowResolution { ppi, minimum } => {
                args.set("ppi", *ppi);
                args.set("minimum", *minimum);
                "problem-resolution"
            }
            ProblemKind::MissingAltText => "problem-alt",
            ProblemKind::PdfImage => "problem-pdf-image",
            ProblemKind::SkippedHeading { level, previous } => {
                args.set("level", *level);
                args.set("previous", *previous);
                "problem-heading-level"
            }
            ProblemKind::TableWithoutHeader => "problem-table-header",
            ProblemKind::NotInEpub { element } => {
                args.set("element", element.clone());
                "problem-epub"
            }
            ProblemKind::MissingFont { family } => {
                args.set("family", family.clone());
                "problem-font"
            }
            ProblemKind::MissingGlyphs { characters } => {
                args.set("characters", characters.clone());
                "problem-glyphs"
            }
            ProblemKind::PageSize {
                width,
                height,
                needed,
            } => {
                args.set("width", length(needed.unit.format(*width)));
                args.set("height", length(needed.unit.format(*height)));
                args.set("needed_width", length(needed.unit.format(needed.width)));
                args.set("needed_height", length(needed.unit.format(needed.height)));
                args.set("unit", needed.unit.name());
                "problem-page-size"
            }
            ProblemKind::Color { color, permitted } => {
                args.set("color", color.clone());
                args.set("permitted", self.localizer.text(colors_id(*permitted)));
                "problem-color"
            }
            ProblemKind::GradientSpace { space, permitted } => {
                args.set("space", space.clone());
                args.set("permitted", self.localizer.text(colors_id(*permitted)));
                "problem-gradient"
            }
            ProblemKind::Bleed { bleed, needed } => {
                args.set("bleed", length(needed.unit.format(*bleed)));
                args.set("needed", length(needed.words()));
                args.set("unit", needed.unit.name());
                "problem-bleed"
            }
            ProblemKind::NearEdge { distance, needed } => {
                args.set("distance", length(needed.unit.format(*distance)));
                args.set("needed", length(needed.words()));
                args.set("unit", needed.unit.name());
                "problem-near-edge"
            }
            ProblemKind::Ink { percent, maximum } => {
                args.set("percent", *percent);
                args.set("maximum", *maximum);
                "problem-ink"
            }
            ProblemKind::Widow => "problem-widow",
            ProblemKind::Orphan => "problem-orphan",
            ProblemKind::StackedHyphens { lines } => {
                args.set("lines", *lines);
                "problem-hyphens"
            }
            ProblemKind::ShortLastLine { characters } => {
                args.set("characters", *characters);
                "problem-short-line"
            }
            ProblemKind::LooseLine { spacing } => {
                args.set("spacing", *spacing);
                "problem-loose-line"
            }
            ProblemKind::OutsideMargins { distance } => {
                args.set(
                    "distance",
                    length(LengthUnit::Mm.format(distance.unsigned_abs())),
                );
                "problem-outside-margins"
            }
            ProblemKind::OffGrid { offset, unit } => {
                args.set("offset", length(unit.format(offset.unsigned_abs())));
                args.set("unit", unit.name());
                args.set("direction", if *offset < 0 { "above" } else { "below" });
                "problem-grid"
            }
        };
        self.localizer.format(id, &args)
    }

    fn misspelling(&mut self, places: &Places<'_>, misspelling: &Misspelling) {
        let mut args = FluentArgs::new();
        args.set("word", misspelling.word.clone());
        args.set("language", misspelling.language.clone());
        let message = self.localizer.format("problem-spelling", &args);
        let place = places.location(&misspelling.source);
        self.report(Some(place), Severity::Warning, &message);
    }

    fn source_problem(&mut self, places: &Places<'_>, problem: &SourceProblem) {
        let mut args = FluentArgs::new();
        args.set("name", problem.name.clone());
        let id = format!("source-{}", problem.check.name());
        let message = self.localizer.format(&id, &args);
        let place = places.location(&problem.source);
        self.report(Some(place), Severity::Warning, &message);
    }

    fn style_problem(&mut self, places: &Places<'_>, style: &HouseStyle, problem: &StyleProblem) {
        let mut args = FluentArgs::new();
        args.set("text", problem.text.clone());
        let mut message = style.message(problem.rule).map_or_else(
            || self.localizer.format("problem-style", &args),
            str::to_owned,
        );
        if let Some(replacement) = &problem.replacement {
            let mut args = FluentArgs::new();
            args.set("message", message);
            args.set("replacement", replacement.clone());
            message = self.localizer.format("problem-style-replacement", &args);
        }
        let place = places.location(&problem.source);
        self.report(Some(place), Severity::Warning, &message);
    }

    fn style_error(&mut self, error: &StyleError) {
        let mut args = FluentArgs::new();
        args.set("file", HOUSE_STYLE);
        let id = match error {
            StyleError::File(problem) => {
                args.set("problem", problem.clone());
                "style-error-file"
            }
            StyleError::Rule { rule, problem } => {
                args.set("rule", *rule);
                match problem {
                    RuleProblem::Missing => "style-error-missing",
                    RuleProblem::Both => "style-error-both",
                    RuleProblem::Empty => "style-error-empty",
                    RuleProblem::Pattern(problem) => {
                        args.set("problem", problem.clone());
                        "style-error-pattern"
                    }
                }
            }
        };
        self.fail(id, &args);
    }

    fn missing_dictionary(&mut self, language: &str) {
        let mut args = FluentArgs::new();
        args.set("language", language.to_owned());
        let message = self.localizer.format("spelling-missing", &args);
        self.report(None, Severity::Warning, &message);
    }

    fn written(&mut self, places: &Places<'_>, file: &Path) {
        let _ = writeln!(self.out, "{}", places.shown(file));
    }

    pub(crate) fn wrote(&mut self, file: &Path) {
        let _ = writeln!(self.out, "{}", file.display());
    }

    /// Writes a line of another program.
    pub(crate) fn note(&mut self, line: &str) {
        let _ = writeln!(self.err, "{line}");
    }

    fn export_error(
        &mut self,
        places: &Places<'_>,
        profile: &ExportProfile,
        error: &ProfileError,
    ) -> Failed {
        let mut args = FluentArgs::new();
        args.set("profile", profile.name.clone());
        let id = match error {
            ProfileError::Outside(path) => {
                args.set("path", path.display().to_string());
                "export-outside"
            }
            ProfileError::Write { path, source } => {
                args.set("path", places.shown(path));
                args.set("error", source.to_string());
                "export-write-failed"
            }
            ProfileError::Export(error) => {
                args.set("error", error.to_string());
                "export-failed"
            }
            ProfileError::Program(message) => {
                args.set("error", message.clone());
                "export-failed"
            }
            ProfileError::Cover(_)
            | ProfileError::NoChangedPages
            | ProfileError::MissingIccProfile(_)
            | ProfileError::IccProfile(_) => {
                args.set("error", format!("{error}."));
                "export-failed"
            }
        };
        self.fail(id, &args)
    }

    fn project_error(&mut self, error: &ProjectError) -> Failed {
        let mut args = FluentArgs::new();
        let id = match error {
            ProjectError::NoManifest(folder) | ProjectError::NoTypstFile(folder) => {
                args.set("folder", folder.display().to_string());
                "project-not-found"
            }
            ProjectError::InvalidManifest(problem) => {
                args.set("problem", problem.clone());
                "project-invalid"
            }
            ProjectError::MainOutside(file) => {
                args.set("file", file.display().to_string());
                "project-main-outside"
            }
            ProjectError::MainMissing(file) => {
                args.set("file", file.display().to_string());
                "project-main-missing"
            }
            ProjectError::Io { path, source } => {
                args.set("file", path.display().to_string());
                args.set("error", source.to_string());
                "project-read"
            }
        };
        self.fail(id, &args)
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;
    use crate::i18n;

    const MANIFEST: &str = "[project]\nname = \"Notes\"\n";
    const PROFILES: &str = "[project]\nname = \"Notes\"\n\n\
                            [[export]]\nname = \"print\"\noutput = \"out/print.pdf\"\n\n\
                            [[export]]\nname = \"pages\"\nformat = \"svg\"\noutput = \"out/page-{p}.svg\"\n";
    const DOT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><rect width=\"10\" height=\"10\"/></svg>";

    struct Ran {
        code: u8,
        out: String,
        err: String,
    }

    fn presswork(arguments: &[&str]) -> Ran {
        let empty = tempfile::tempdir().unwrap();
        let empty = empty.path().display().to_string();
        let mut all = vec!["presswork-cli", arguments[0]];
        if !arguments.contains(&"--dictionaries") {
            all.extend(["--dictionaries", empty.as_str()]);
        }
        all.extend(&arguments[1..]);
        let cli = Cli::try_parse_from(all).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&cli, i18n::english(), &mut out, &mut err);
        Ran {
            code,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            fs::write(folder.path().join(path), text).unwrap();
        }
        folder
    }

    fn place(folder: &tempfile::TempDir, path: &str) -> String {
        folder.path().join(path).display().to_string()
    }

    fn read(folder: &tempfile::TempDir, path: &str) -> String {
        fs::read_to_string(folder.path().join(path)).unwrap()
    }

    fn argument(folder: &tempfile::TempDir) -> String {
        folder.path().display().to_string()
    }

    const FOR_SHOPS: &str = "[project]\nname = \"Notes\"\n\n[publication]\n\
                             publisher = \"Field Press\"\nisbn = \"978-3-16-148410-0\"\n";

    #[test]
    fn a_build_with_the_option_writes_the_data_for_shops() {
        let manifest = format!("{FOR_SHOPS}published = \"2027-03\"\n");
        let text = "#set document(title: \"Candle Making\", author: \"Ann Lee\")\nA wick.";
        let folder = project(&[("presswork.toml", &manifest), ("main.typ", text)]);

        let ran = presswork(&["build", "--shop-data", &argument(&folder)]);

        assert_eq!((ran.code, ran.err.as_str()), (SUCCESS, ""));
        assert!(
            ran.out
                .ends_with(&format!("{}\n", place(&folder, "9783161484100.xml")))
        );
        let xml = read(&folder, "9783161484100.xml");
        assert!(
            xml.contains("<TitleText>Candle Making</TitleText>"),
            "{xml}"
        );
        assert!(
            xml.contains("<PublisherName>Field Press</PublisherName>"),
            "{xml}"
        );
    }

    #[test]
    fn the_data_for_shops_names_a_missing_detail_and_fails() {
        let folder = project(&[("presswork.toml", FOR_SHOPS), ("main.typ", "A wick.")]);

        let ran = presswork(&["build", "--shop-data", &argument(&folder)]);

        assert_eq!(ran.code, FAILURE);
        assert_eq!(
            ran.err,
            "error: The data for shops needs the date of publication. \
             Complete the table [publication] of presswork.toml.\n"
        );
        assert!(!folder.path().join("9783161484100.xml").exists());
    }

    #[test]
    fn a_build_without_the_option_writes_no_data_for_shops() {
        let manifest = format!("{FOR_SHOPS}published = \"2027-03\"\n");
        let folder = project(&[("presswork.toml", &manifest), ("main.typ", "A wick.")]);

        let ran = presswork(&["build", &argument(&folder)]);

        assert_eq!(ran.code, SUCCESS);
        assert!(!folder.path().join("9783161484100.xml").exists());
    }

    #[test]
    fn a_build_writes_the_pdf_file_of_a_project_without_profiles() {
        let folder = project(&[("presswork.toml", MANIFEST), ("main.typ", "Hello.")]);

        let ran = presswork(&["build", &argument(&folder)]);

        assert_eq!((ran.code, ran.err.as_str()), (SUCCESS, ""));
        assert_eq!(
            ran.out,
            format!(
                "{}\n{}\n",
                place(&folder, "main.pdf"),
                place(&folder, "PDF.report.json")
            )
        );
        assert!(folder.path().join("PDF.report.json").is_file());
        assert!(folder.path().join("main.pdf").is_file());
    }

    #[test]
    fn a_build_writes_only_the_selected_profiles() {
        let folder = project(&[("presswork.toml", PROFILES), ("main.typ", "Hello.")]);

        let ran = presswork(&["build", "--profile", "pages", &argument(&folder)]);

        assert_eq!(ran.code, SUCCESS);
        assert!(folder.path().join("out/page-1.svg").is_file());
        assert!(!folder.path().join("out/print.pdf").exists());
    }

    #[test]
    fn an_unknown_profile_stops_the_command() {
        let folder = project(&[("presswork.toml", PROFILES), ("main.typ", "Hello.")]);

        let ran = presswork(&["build", "--profile", "web", &argument(&folder)]);

        assert_eq!(
            (ran.code, ran.err.as_str()),
            (
                FAILURE,
                "error: The project has no export profile with the name web.\n"
            )
        );
        assert!(!folder.path().join("out").exists());
    }

    #[test]
    fn an_error_shows_its_file_line_and_column() {
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "#include \"chapter.typ\""),
            ("chapter.typ", "Text.\n#unknown-name"),
        ]);

        let ran = presswork(&["build", &argument(&folder)]);

        assert_eq!(ran.code, FAILURE);
        assert!(
            ran.err.starts_with(&format!(
                "{}:2:2: error: unknown variable: unknown-name\n",
                place(&folder, "chapter.typ")
            )),
            "{}",
            ran.err
        );
        assert!(!folder.path().join("main.pdf").exists());
    }

    #[test]
    fn a_check_finds_preflight_problems_and_writes_no_files() {
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "Text.\n#image(\"dot.svg\", width: 1in)"),
            ("dot.svg", DOT),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        assert_eq!(
            (ran.code, ran.out.as_str(), ran.err),
            (
                FAILURE,
                "",
                format!(
                    "{}:2:2: warning: Page 1: The image has no alternative text.\n",
                    place(&folder, "main.typ")
                )
            )
        );
        assert!(!folder.path().join("main.pdf").exists());
    }

    #[test]
    fn a_check_without_problems_succeeds_without_output() {
        let folder = project(&[("presswork.toml", MANIFEST), ("main.typ", "Hello.")]);

        let ran = presswork(&["check", &argument(&folder)]);

        assert_eq!(
            (ran.code, ran.out.as_str(), ran.err.as_str()),
            (SUCCESS, "", "")
        );
    }

    #[test]
    fn a_folder_without_a_manifest_is_not_a_project() {
        let folder = project(&[("main.typ", "Hello.")]);

        let ran = presswork(&["check", &argument(&folder)]);

        assert_eq!(
            (ran.code, ran.err),
            (
                FAILURE,
                format!(
                    "error: The folder {} is not a Presswork project. A project folder contains a presswork.toml file.\n",
                    argument(&folder)
                )
            )
        );
    }

    #[test]
    fn a_pin_that_the_built_in_engine_does_not_accept_stops_the_command() {
        let folder = project(&[
            (
                "presswork.toml",
                "[project]\nname = \"Notes\"\ntypst = \"0.13\"\n",
            ),
            ("main.typ", "Hello."),
        ]);

        let ran = presswork(&["build", &argument(&folder)]);

        assert_eq!(ran.code, FAILURE);
        assert!(
            ran.err.starts_with("error: The project needs Typst 0.13."),
            "{}",
            ran.err
        );
        assert!(!folder.path().join("main.pdf").exists());
    }

    #[test]
    fn a_project_can_have_the_pages_of_the_official_typst() {
        let folder = project(&[
            (
                "presswork.toml",
                "[project]\nname = \"Notes\"\ntypst-corrections = false\n",
            ),
            ("main.typ", "Hello."),
        ]);

        let ran = presswork(&["build", &argument(&folder)]);

        assert_eq!(ran.code, SUCCESS, "{}", ran.err);
        let report = fs::read_to_string(folder.path().join("PDF.report.json")).unwrap();
        assert!(report.contains("\"built-in-official-pages\""), "{report}");
    }

    #[test]
    fn a_failed_profile_does_not_stop_the_other_profiles() {
        let folder = project(&[
            (
                "presswork.toml",
                "[project]\nname = \"Notes\"\n\n[[export]]\nname = \"outside\"\noutput = \"../outside.pdf\"\n\n[[export]]\nname = \"print\"\n",
            ),
            ("main.typ", "Hello."),
        ]);

        let ran = presswork(&["build", &argument(&folder)]);

        assert_eq!(ran.code, FAILURE);
        assert_eq!(
            ran.err,
            "error: The profile outside writes ../outside.pdf. This path is outside the project folder.\n"
        );
        assert!(folder.path().join("main.pdf").is_file());
    }

    const RULES: &str = "[project]\nname = \"Notes\"\n\n\
                         [[export]]\nname = \"print\"\npage-size = \"148mm x 210mm\"\ncolors = \"cmyk\"\n\n\
                         [[export]]\nname = \"screen\"\noutput = \"screen.pdf\"\n";

    #[test]
    fn a_check_and_a_build_include_the_cover() {
        let manifest = "[project]\nname = \"Notes\"\n\n[[export]]\nname = \"print\"\n\n\
                        [[export]]\nname = \"cover\"\nmain = \"cover.typ\"\npage-size = \"30mm x 10mm\"\n";
        let cover = "#set page(width: 10mm * int(sys.inputs.pages), height: 10mm)";
        let folder = project(&[
            ("presswork.toml", manifest),
            ("main.typ", "One.\n#pagebreak()\nTwo."),
            ("cover.typ", cover),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);
        assert_eq!(
            (ran.code, ran.err.as_str()),
            (
                FAILURE,
                "warning: Page 1: The page is 20 × 10 mm. The profile cover needs 30 × 10 mm.\n"
            )
        );
        let ran = presswork(&["build", &argument(&folder)]);
        assert_eq!(ran.code, SUCCESS);
        assert!(folder.path().join("cover.pdf").is_file());

        std::fs::remove_file(folder.path().join("cover.typ")).unwrap();
        assert_eq!(presswork(&["check", &argument(&folder)]).code, FAILURE);
    }

    #[test]
    fn a_check_finds_the_problems_of_each_profile() {
        let folder = project(&[
            ("presswork.toml", RULES),
            (
                "main.typ",
                "#set page(width: 100mm, height: 150mm)\n#text(fill: rgb(\"#ff0000\"))[Red]",
            ),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        assert_eq!(
            (ran.code, ran.err),
            (
                FAILURE,
                format!(
                    "warning: Page 1: The page is 100 × 150 mm. The profile print needs 148 × 210 mm.\n\
                     {}:2:29: warning: Page 1: The document uses the color rgb(\"#ff0000\"). The profile print permits only CMYK, gray, and spot colors.\n",
                    place(&folder, "main.typ")
                )
            )
        );
    }

    #[test]
    fn a_problem_of_the_document_shows_one_time_for_all_profiles() {
        let folder = project(&[
            ("presswork.toml", RULES),
            ("main.typ", "#set text(font: \"No Such Font\")\nText."),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        let problem = format!(
            "{}:1:17: warning: The font family no such font is not available. Typst uses a different font.\n",
            place(&folder, "main.typ")
        );
        assert_eq!(ran.code, FAILURE);
        assert_eq!(ran.err.matches(&problem).count(), 1, "{}", ran.err);
    }

    fn dictionary_folder(words: &str) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        let english = folder.path().join("en-US");
        fs::create_dir_all(&english).unwrap();
        fs::write(english.join("dictionary.aff"), "SET UTF-8\n").unwrap();
        let count = words.split(' ').count();
        fs::write(
            english.join("dictionary.dic"),
            format!("{count}\n{}\n", words.replace(' ', "\n")),
        )
        .unwrap();
        folder
    }

    #[test]
    fn a_check_finds_misspelled_words() {
        let dictionaries = dictionary_folder("the cat sat on");
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "The cat sat on the mta."),
        ]);

        let ran = presswork(&[
            "check",
            "--dictionaries",
            &argument(&dictionaries),
            &argument(&folder),
        ]);

        assert_eq!(
            (ran.code, ran.err),
            (
                FAILURE,
                format!(
                    "{}:1:20: warning: The word “mta” is not in the dictionary for en.\n",
                    place(&folder, "main.typ")
                )
            )
        );
    }

    #[test]
    fn the_word_list_of_the_project_permits_its_words() {
        let dictionaries = dictionary_folder("the cat sat on");
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "The cat sat on the mta."),
            ("presswork-words.txt", "mta\n"),
        ]);

        let ran = presswork(&[
            "check",
            "--dictionaries",
            &argument(&dictionaries),
            &argument(&folder),
        ]);

        assert_eq!((ran.code, ran.err.as_str()), (SUCCESS, ""));
    }

    #[test]
    fn a_language_without_a_dictionary_is_named_once() {
        let dictionaries = dictionary_folder("the cat");
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "#set text(lang: \"de\")\nDas Haus. Die Katze."),
        ]);

        let ran = presswork(&[
            "check",
            "--dictionaries",
            &argument(&dictionaries),
            &argument(&folder),
        ]);

        assert_eq!(
            (ran.code, ran.err.as_str()),
            (
                SUCCESS,
                "warning: Presswork has no dictionary for de, so it did not check the spelling of this text.\n"
            )
        );
    }

    const STYLE: &str = "[[rule]]\ntext = \"organise\"\nreplacement = \"organize\"\n\n\
                         [[rule]]\npattern = '(\\d+)-(\\d+)'\nreplacement = '$1–$2'\n\
                         message = \"Use an en dash between two numbers.\"\n\n\
                         [[rule]]\ntext = \"utilize\"\n";

    #[test]
    fn a_check_finds_house_style_problems() {
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "We organise pages 12-19.\nWe utilize them."),
            ("presswork-style.toml", STYLE),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        let main = place(&folder, "main.typ");
        assert_eq!(
            (ran.code, ran.err),
            (
                FAILURE,
                format!(
                    "{main}:1:4: warning: The house style does not permit “organise”. Use “organize”.\n\
                     {main}:1:19: warning: Use an en dash between two numbers. Use “12–19”.\n\
                     {main}:2:4: warning: The house style does not permit “utilize”.\n"
                )
            )
        );
    }

    #[test]
    fn a_house_style_file_that_is_not_valid_fails_the_check() {
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "Hello."),
            ("presswork-style.toml", "[[rule]]\nmessage = \"No text.\"\n"),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        assert_eq!(
            (ran.code, ran.err.as_str()),
            (
                FAILURE,
                "error: Rule 1 in presswork-style.toml has no text and no pattern.\n"
            )
        );
    }

    #[test]
    fn a_check_lists_source_problems_but_does_not_fail_on_them() {
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "#let spare = 1\nOne #footnote[A] word.\n"),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        let main = place(&folder, "main.typ");
        assert_eq!(ran.code, SUCCESS);
        assert_eq!(
            ran.err,
            format!(
                "{main}:1:6: warning: Nothing uses “spare”.\n\
                 {main}:2:4: warning: This space puts a gap between the text and the number of the footnote.\n"
            )
        );
    }

    #[test]
    fn the_messages_are_in_the_language_of_the_person() {
        let cli = Cli::try_parse_from(["presswork-cli", "check", "no-such-folder"]).unwrap();
        let mut err = Vec::new();

        let code = run(&cli, i18n::spanish(), &mut Vec::new(), &mut err);

        assert_eq!(code, FAILURE);
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "error: La carpeta no-such-folder no es un proyecto de Presswork. \
             La carpeta de un proyecto contiene un archivo presswork.toml.\n"
        );
    }

    #[test]
    fn a_project_can_ignore_a_source_check() {
        let manifest = format!("{MANIFEST}\n[source]\nignore = [\"unused-variable\"]\n");
        let folder = project(&[
            ("presswork.toml", manifest.as_str()),
            ("main.typ", "#let spare = 1\nOne.\n"),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        assert_eq!((ran.code, ran.err.as_str()), (SUCCESS, ""));
    }

    fn format(folder: &tempfile::TempDir, options: &[&str]) -> Ran {
        let folder = argument(folder);
        let mut all = vec!["presswork-cli", "format", folder.as_str()];
        all.extend(options);
        let cli = Cli::try_parse_from(all).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&cli, i18n::english(), &mut out, &mut err);
        Ran {
            code,
            out: String::from_utf8(out).unwrap(),
            err: String::from_utf8(err).unwrap(),
        }
    }

    #[test]
    fn a_format_writes_and_names_the_files_that_change() {
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "#let  a=1\n"),
            ("two.typ", "Text.\n"),
            ("data.csv", "a,  b\n"),
        ]);

        let checked = format(&folder, &["--check"]);
        assert_eq!(read(&folder, "main.typ"), "#let  a=1\n");
        let written = format(&folder, &[]);

        let main = format!("{}\n", place(&folder, "main.typ"));
        assert_eq!((checked.code, checked.out), (FAILURE, main.clone()));
        assert_eq!((written.code, written.out), (SUCCESS, main));
        assert_eq!(read(&folder, "main.typ"), "#let a = 1\n");
        assert_eq!(read(&folder, "data.csv"), "a,  b\n");
        assert_eq!(format(&folder, &["--check"]).code, SUCCESS);
    }

    #[test]
    fn a_file_with_a_syntax_error_fails_and_the_other_files_change() {
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "#let a = (1,\n"),
            ("two.typ", "#let  a=1\n"),
        ]);

        let ran = format(&folder, &[]);

        assert_eq!(ran.code, FAILURE);
        assert_eq!(
            ran.err,
            format!(
                "error: {} has a syntax error, so it keeps its format.\n",
                place(&folder, "main.typ")
            )
        );
        assert_eq!(read(&folder, "two.typ"), "#let a = 1\n");
    }

    #[test]
    fn a_check_lists_layout_problems_but_does_not_fail_on_them() {
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "A line of text \\ it."),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        assert_eq!(
            (ran.code, ran.err),
            (
                SUCCESS,
                format!(
                    "{}:1:18: warning: Page 1: The last line of a paragraph has only 3 characters.\n",
                    place(&folder, "main.typ")
                )
            )
        );
    }

    #[test]
    fn a_check_uses_the_limits_of_the_qa_report_from_the_project() {
        let folder = project(&[
            (
                "presswork.toml",
                "[project]\nname = \"Notes\"\n\n[typeset]\nshort-last-line = 3\n",
            ),
            ("main.typ", "A line of text \\ it."),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        assert_eq!((ran.code, ran.err), (SUCCESS, String::new()));
    }

    #[test]
    fn a_check_lists_body_lines_off_the_baseline_grid_of_the_project() {
        let folder = project(&[
            (
                "presswork.toml",
                "[project]\nname = \"Notes\"\n\n[typeset]\nbaseline-grid = \"12pt\"\nbaseline-start = \"20pt\"\n",
            ),
            (
                "main.typ",
                "#set page(width: 200pt, height: auto, margin: 10pt)\n\
                 #set text(size: 10pt, top-edge: 10pt, bottom-edge: 0pt)\n\
                 #set par(leading: 2pt, spacing: 2pt)\n\
                 The first one.\n\nThe second one.\n\n#v(6pt)\nThe third one.",
            ),
        ]);

        let ran = presswork(&["check", &argument(&folder)]);

        assert_eq!(ran.code, SUCCESS);
        assert!(
            ran.err.contains(
                "warning: Page 1: The baseline of this line is 6 pt below the baseline grid."
            ),
            "{}",
            ran.err
        );
    }

    #[test]
    fn a_build_writes_the_files_although_preflight_finds_problems() {
        let folder = project(&[
            ("presswork.toml", MANIFEST),
            ("main.typ", "Text.\n#image(\"dot.svg\", width: 1in)"),
            ("dot.svg", DOT),
        ]);

        let ran = presswork(&["build", &argument(&folder)]);

        assert_eq!(ran.code, SUCCESS);
        assert!(ran.err.contains("The image has no alternative text."));
        assert!(folder.path().join("main.pdf").is_file());
    }

    #[cfg(unix)]
    const ARCHIVE: &str = "[project]\nname = \"Notes\"\n\n[[export]]\nname = \"print\"\n\
                           output = \"print.pdf\"\nstandards = [\"a-2b\"]\n";

    #[test]
    fn a_file_without_a_reference_program_needs_no_checker() {
        let folder = project(&[("presswork.toml", MANIFEST), ("main.typ", "Hello.")]);
        let checkers = place(&folder, "checkers");

        let ran = presswork(&[
            "build",
            "--verify",
            "--checkers",
            &checkers,
            &argument(&folder),
        ]);

        assert_eq!((ran.code, ran.err.as_str()), (SUCCESS, ""));
        assert!(!folder.path().join("checkers").exists());
    }

    #[cfg(unix)]
    fn verified(manifest: &str, output: &str) -> (Ran, tempfile::TempDir) {
        let folder = project(&[("presswork.toml", manifest), ("main.typ", "Hello.")]);
        let checkers = folder.path().join("checkers");
        presswork_toolchain::install_fake_checkers(&checkers, output).unwrap();
        let checkers = checkers.display().to_string();
        let ran = presswork(&[
            "build",
            "--verify",
            "--checkers",
            &checkers,
            &argument(&folder),
        ]);
        (ran, folder)
    }

    #[cfg(unix)]
    #[test]
    fn a_verified_build_tells_that_the_file_agrees() {
        let output = r#"{"report": {"jobs": [{"validationResult": [{"compliant": true,
            "profileName": "PDF/A-2b validation profile",
            "details": {"ruleSummaries": []}}]}]}}"#;

        let (ran, folder) = verified(ARCHIVE, output);

        let agrees = format!(
            "{} agrees with PDF/A-2b (veraPDF ",
            place(&folder, "print.pdf")
        );
        assert_eq!(ran.code, SUCCESS);
        assert!(ran.err.starts_with(&agrees), "{}", ran.err);
        assert!(read(&folder, "print.report.json").contains("veraPDF"));
    }

    #[cfg(unix)]
    #[test]
    fn a_fault_that_a_checker_finds_fails_the_build() {
        let manifest = "[project]\nname = \"Notes\"\n\n[[export]]\nname = \"book\"\n\
                        format = \"epub\"\noutput = \"notes.epub\"\n";
        let output = r#"{"messages": [{"ID": "RSC-005", "severity": "ERROR",
            "message": "element is not allowed", "locations": []}]}"#;

        let (ran, folder) = verified(manifest, output);

        let file = place(&folder, "notes.epub");
        assert_eq!(ran.code, FAILURE);
        assert_eq!(
            ran.err,
            format!("{file}: error: element is not allowed (RSC-005)\n")
        );
        assert!(folder.path().join("notes.epub").is_file());
    }

    #[cfg(unix)]
    #[test]
    fn a_checker_that_gives_no_report_fails_the_build() {
        let (ran, folder) = verified(ARCHIVE, "no memory");

        let file = place(&folder, "print.pdf");
        assert_eq!(ran.code, FAILURE);
        let start = format!("error: veraPDF did not check {file}. ");
        assert!(ran.err.starts_with(&start), "{}", ran.err);
    }

    #[test]
    fn places_in_the_current_folder_have_no_folder_name() {
        let places = Places {
            folder: Path::new("."),
            main: Path::new("main.typ"),
            text: "",
        };

        assert_eq!(
            places.shown(Path::new("chapters/one.typ")),
            "chapters/one.typ"
        );
    }

    fn console_text(write: impl FnOnce(&mut Console<'_>, &Places<'_>)) -> Vec<String> {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let places = Places {
            folder: Path::new("."),
            main: Path::new("main.typ"),
            text: "Text.",
        };
        let mut console = Console {
            localizer: i18n::english(),
            out: &mut out,
            err: &mut err,
        };
        write(&mut console, &places);
        String::from_utf8(err)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn problem(kind: ProblemKind) -> Problem {
        Problem {
            page: None,
            page_name: None,
            kind,
            source: None,
            area: None,
        }
    }

    #[test]
    fn each_layout_and_print_problem_has_its_message() {
        let kinds = [
            ProblemKind::LowResolution {
                ppi: 150,
                minimum: 300,
            },
            ProblemKind::MissingGlyphs {
                characters: "\u{2192}".to_owned(),
            },
            ProblemKind::GradientSpace {
                space: "oklab".to_owned(),
                permitted: Colors::Gray,
            },
            ProblemKind::Widow,
            ProblemKind::Orphan,
            ProblemKind::StackedHyphens { lines: 4 },
            ProblemKind::LooseLine { spacing: 180 },
        ];

        let lines = console_text(|console, places| {
            for kind in kinds {
                console.problem(places, &problem(kind), "print");
            }
        });

        assert_eq!(
            lines,
            [
                "warning: The image has 150 ppi. The profile print needs 300 ppi.",
                "warning: No font has these characters: \u{2192}",
                "warning: A gradient uses the color space oklab. The profile print permits only gray colors.",
                "warning: The last line of a paragraph is alone at the top of a page or column.",
                "warning: The first line of a paragraph is alone at the bottom of a page or column.",
                "warning: 4 lines in sequence end with a hyphen.",
                "warning: The word spaces in this line are 180% of their normal width.",
            ]
        );
    }

    #[test]
    fn each_house_style_error_has_its_message() {
        let errors = [
            StyleError::File("expected a table".to_owned()),
            StyleError::Rule {
                rule: 2,
                problem: RuleProblem::Both,
            },
            StyleError::Rule {
                rule: 3,
                problem: RuleProblem::Empty,
            },
            StyleError::Rule {
                rule: 4,
                problem: RuleProblem::Pattern("unclosed group".to_owned()),
            },
        ];

        let lines = console_text(|console, _| {
            for error in &errors {
                console.style_error(error);
            }
        });

        assert_eq!(
            lines,
            [
                format!("error: The house style file {HOUSE_STYLE} is not valid: expected a table"),
                format!(
                    "error: Rule 2 in {HOUSE_STYLE} has a text and a pattern. Use only one of them."
                ),
                format!("error: Rule 3 in {HOUSE_STYLE} has an empty text or pattern."),
                format!(
                    "error: The pattern of rule 4 in {HOUSE_STYLE} is not valid: unclosed group."
                ),
            ]
        );
    }

    #[test]
    fn each_export_and_project_error_has_its_message() {
        let profile = ExportProfile::named("print", presswork_project::ExportFormat::Pdf);
        let errors = [
            ProfileError::Write {
                path: PathBuf::from("out/print.pdf"),
                source: std::io::Error::other("the disk is full"),
            },
            ProfileError::Export(presswork_typst::ExportError::UnknownStandard(
                "x-1".to_owned(),
            )),
        ];
        let projects = [
            ProjectError::InvalidManifest("missing name".to_owned()),
            ProjectError::MainOutside(PathBuf::from("../main.typ")),
            ProjectError::MainMissing(PathBuf::from("main.typ")),
            ProjectError::Io {
                path: PathBuf::from("presswork.toml"),
                source: std::io::Error::other("access denied"),
            },
        ];

        let lines = console_text(|console, places| {
            for error in &errors {
                console.export_error(places, &profile, error);
            }
            for error in &projects {
                console.project_error(error);
            }
        });

        let main = Path::new("../main.typ").display().to_string();
        assert_eq!(
            lines,
            [
                "error: Presswork cannot write out/print.pdf. the disk is full".to_owned(),
                "error: Presswork cannot export the profile print. the PDF standard x-1 is not known".to_owned(),
                "error: The presswork.toml file is not correct: missing name".to_owned(),
                format!("error: The main file {main} must be in the project folder."),
                "error: The main file main.typ does not exist.".to_owned(),
                "error: Presswork cannot read presswork.toml. access denied".to_owned(),
            ]
        );
    }
}
