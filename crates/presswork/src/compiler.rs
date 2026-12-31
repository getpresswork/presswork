use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use futures::channel::oneshot;
use presswork_project::ExportProfile;
pub(crate) use presswork_typst::Export;
use presswork_typst::{
    Downloader, ExportError, Fonts, Output, PageLayout, ProfileError, Program, Refinements,
    Scheduler, Stop, TriedPackage, World, analyze_then, package_folders, source_analysis, today,
};

pub(crate) const SCALE: f32 = 2.0;
const PROGRAM_TIME_LIMIT: Duration = Duration::from_secs(120);
const EXPORT_TIME_LIMIT: Duration = Duration::from_secs(600);
const PATIENCE: Duration = Duration::from_secs(10);
const FIRST_PATIENCE: Duration = Duration::from_mins(5);
const TIMES_LONGER: u32 = 4;
const MOST_LEFT_BEHIND: usize = 3;
const NO_ANSWER: &str = "the compile thread stopped";

static FONTS: LazyLock<Arc<Fonts>> = LazyLock::new(|| Arc::new(Fonts::embedded()));

pub(crate) fn fonts() -> Arc<Fonts> {
    Arc::clone(&FONTS)
}

pub(crate) fn font_families() -> Vec<String> {
    FONTS.families()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExportFailure {
    NeedsEngine,
    NoPages,
    Stopped,
    Outside(PathBuf),
    Export(String),
    Write(PathBuf, String),
    NoChanges,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Sources {
    pub(crate) main: Arc<str>,
    pub(crate) files: Vec<(PathBuf, Arc<str>)>,
    pub(crate) removed: Vec<PathBuf>,
    pub(crate) pages: Option<usize>,
}

impl Sources {
    pub(crate) fn main(text: &str) -> Self {
        Self::from(Arc::from(text))
    }
}

impl From<&str> for Sources {
    fn from(text: &str) -> Self {
        Self::main(text)
    }
}

impl From<Arc<str>> for Sources {
    fn from(main: Arc<str>) -> Self {
        Self {
            main,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Backend {
    Embedded(PageLayout, Refinements),
    Program(Program),
    Unavailable,
}

impl Backend {
    pub(crate) fn is_embedded(&self) -> bool {
        matches!(self, Self::Embedded(..))
    }

    fn layout(&self) -> Option<(PageLayout, Refinements)> {
        match self {
            Self::Embedded(layout, refinements) => Some((*layout, *refinements)),
            Self::Program(_) | Self::Unavailable => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Progress {
    #[default]
    Quick,
    Runs,
    Slow,
}

/// What the next job gives to the engine. The window never waits for the engine,
/// because a compilation keeps it until its end.
#[derive(Clone, Default)]
struct Given {
    texts: Vec<(PathBuf, String)>,
    packages: Vec<PathBuf>,
    downloader: Option<Arc<dyn Downloader>>,
    tried: Option<TriedPackage>,
}

pub(crate) struct Compiler {
    engine: Arc<Mutex<World>>,
    root: Option<PathBuf>,
    main: PathBuf,
    backend: Backend,
    scheduler: Scheduler,
    generation: u64,
    stop: Stop,
    run: u64,
    progress: Progress,
    left_behind: Vec<Weak<Mutex<World>>>,
    longest: Option<Duration>,
    pub(crate) compiled_in: Option<Duration>,
    given: Given,
}

impl Compiler {
    pub(crate) fn new() -> Self {
        Self {
            engine: Arc::new(Mutex::new(World::new(Arc::clone(&FONTS), today()))),
            root: None,
            main: PathBuf::from("main.typ"),
            backend: Backend::Embedded(PageLayout::default(), Refinements::default()),
            scheduler: Scheduler::default(),
            generation: 0,
            stop: Stop::new(PROGRAM_TIME_LIMIT),
            run: 0,
            progress: Progress::default(),
            left_behind: Vec::new(),
            longest: None,
            compiled_in: None,
            given: Given {
                packages: package_folders(),
                ..Given::default()
            },
        }
    }

    pub(crate) fn open(&mut self, root: &Path, main: &Path, backend: Backend) {
        self.root = Some(root.to_path_buf());
        self.main = main.to_path_buf();
        self.longest = None;
        self.given.texts.clear();
        self.backend = backend;
        self.engine = self.new_engine();
        self.restart();
    }

    pub(crate) fn scratch(&mut self) {
        self.root = None;
        self.longest = None;
        self.given.texts.clear();
        self.backend = Backend::Embedded(PageLayout::default(), Refinements::default());
        self.engine = self.new_engine();
        self.restart();
    }

    fn new_engine(&self) -> Arc<Mutex<World>> {
        let fonts = fonts();
        let world = match &self.root {
            Some(root) => World::open(fonts, today(), root.clone(), &self.main),
            None => World::new(fonts, today()),
        };
        let (layout, refinements) = self.backend.layout().unwrap_or_default();
        let world = world
            .with_page_layout(layout)
            .with_refinements(refinements)
            .with_packages(self.given.packages.clone())
            .with_downloader(self.given.downloader.clone());
        Arc::new(Mutex::new(world))
    }

    pub(crate) fn backend(&self) -> &Backend {
        &self.backend
    }

    /// The next compilation looks for its packages in these folders.
    pub(crate) fn set_packages(&mut self, packages: Vec<PathBuf>) {
        self.given.packages = packages;
    }

    pub(crate) fn packages(&self) -> &[PathBuf] {
        &self.given.packages
    }

    pub(crate) fn set_downloader(&mut self, downloader: Option<Arc<dyn Downloader>>) {
        self.given.downloader = downloader;
    }

    /// The next compilation uses the draft of a package in place of the package.
    pub(crate) fn set_tried(&mut self, tried: Option<TriedPackage>) {
        self.given.tried = tried;
    }

    pub(crate) fn set_file(&mut self, path: &Path, text: &str) {
        self.given.texts.retain(|(given, _)| given != path);
        self.given.texts.push((path.to_path_buf(), text.to_owned()));
    }

    pub(crate) fn set_backend(&mut self, backend: Backend) -> bool {
        if self.backend == backend {
            return false;
        }
        let layout = self.backend.layout();
        self.backend = backend;
        if self.backend.layout().is_some_and(|new| Some(new) != layout) {
            self.engine = self.new_engine();
        }
        self.restart();
        true
    }

    fn restart(&mut self) {
        self.stop.cancel();
        self.stop = Stop::new(PROGRAM_TIME_LIMIT);
        self.scheduler = Scheduler::default();
        self.progress = Progress::Quick;
        self.generation += 1;
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn request(&mut self) -> bool {
        self.backend != Backend::Unavailable
            && (self.scheduler.request()
                || (self.progress == Progress::Slow && self.leave_behind()))
    }

    pub(crate) fn start(&mut self) -> u64 {
        self.run += 1;
        self.progress = Progress::Quick;
        self.run
    }

    pub(crate) fn finish(&mut self, duration: Duration) -> bool {
        self.longest = self.longest.max(Some(duration));
        self.progress = Progress::Quick;
        self.scheduler.finish()
    }

    pub(crate) fn progress(&self) -> Progress {
        self.progress
    }

    pub(crate) fn wait_longer(&mut self, run: u64) -> bool {
        if run != self.run || !self.scheduler.is_running() {
            return false;
        }
        if self.progress == Progress::Quick {
            self.progress = Progress::Runs;
            return false;
        }
        self.progress = Progress::Slow;
        self.scheduler.is_waiting() && self.leave_behind()
    }

    pub(crate) fn patience(&self) -> Duration {
        let limit = self.longest.map_or(FIRST_PATIENCE, |longest| {
            PATIENCE.max(longest * TIMES_LONGER)
        });
        limit * (1 << self.still_running())
    }

    fn still_running(&self) -> usize {
        self.left_behind
            .iter()
            .filter(|engine| engine.strong_count() > 0)
            .count()
            .min(MOST_LEFT_BEHIND)
    }

    fn leave_behind(&mut self) -> bool {
        if !self.backend.is_embedded() || self.still_running() == MOST_LEFT_BEHIND {
            return false;
        }
        tracing::warn!("A compilation takes too long, so it stops and a new one starts");
        self.left_behind.retain(|engine| engine.strong_count() > 0);
        self.left_behind.push(Arc::downgrade(&self.engine));
        self.engine = self.new_engine();
        self.restart();
        self.scheduler.request()
    }

    #[cfg(test)]
    pub(crate) fn run(&self) -> u64 {
        self.run
    }

    pub(crate) fn is_running(&self) -> bool {
        self.scheduler.is_running()
    }

    pub(crate) fn job(
        &self,
        sources: impl Into<Sources>,
    ) -> impl Future<Output = Result<Output, String>> + Send + 'static {
        let sources = sources.into();
        let compile = self.compile_fn();
        let (sender, receiver) = oneshot::channel();
        let spawned = presswork_typst::thread("typst").spawn(move || {
            compile(&sources, |output| {
                let _ = sender.send(output);
            });
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "The compile thread did not start");
        }
        async move { receiver.await.unwrap_or_else(|_| Err(NO_ANSWER.to_owned())) }
    }

    #[cfg(test)]
    pub(crate) fn run_now(&self, sources: impl Into<Sources>) -> Result<Output, String> {
        let mut result = Ok(Output::default());
        self.compile_fn()(&sources.into(), |output| result = output);
        result
    }

    #[cfg(test)]
    pub(crate) fn export_now(
        &self,
        sources: impl Into<Sources>,
        profile: &ExportProfile,
    ) -> Result<Export, ExportFailure> {
        self.export_fn(profile.clone(), None)(&sources.into())
    }

    pub(crate) fn export_job(
        &self,
        sources: impl Into<Sources>,
        profile: ExportProfile,
        before: Option<Vec<u128>>,
    ) -> impl Future<Output = Result<Export, ExportFailure>> + Send + 'static {
        let sources = sources.into();
        let export = self.export_fn(profile, before);
        async move {
            let (sender, receiver) = oneshot::channel();
            let spawned = presswork_typst::thread("typst-export").spawn(move || {
                let _ = sender.send(export(&sources));
            });
            if let Err(error) = spawned {
                tracing::error!(%error, "The export thread did not start");
            }
            receiver.await.unwrap_or(Err(ExportFailure::Stopped))
        }
    }

    /// With the pages `before`, the export has only the pages that changed.
    fn export_fn(
        &self,
        profile: ExportProfile,
        before: Option<Vec<u128>>,
    ) -> impl FnOnce(&Sources) -> Result<Export, ExportFailure> + Send + 'static {
        let engine = Arc::clone(&self.engine);
        let given = self.given.clone();
        let root = self.root.clone().unwrap_or_default();
        let main = self.main.clone();
        let backend = self.backend.clone();
        move |sources| {
            if let Some(path) = profile.outside(&main) {
                return Err(ExportFailure::Outside(path));
            }
            match backend {
                Backend::Embedded(..) => {
                    let mut output = Output::default();
                    analyze_then(
                        &mut world_with(&engine, &given, sources),
                        &sources.main,
                        &Stop::new(Duration::MAX),
                        |result| output = result,
                    );
                    let Some(before) = before else {
                        return Ok(output.export_profile(&profile, &root, &main)?);
                    };
                    let part = output.export_changed_pages(&profile, &root, &main, &before)?;
                    Ok(Export {
                        pages: Vec::new(),
                        ..part
                    })
                }
                Backend::Program(program) => Ok(program.export_profile(
                    &profile,
                    &root,
                    &main,
                    &sources.main,
                    sources.pages,
                    &Stop::new(EXPORT_TIME_LIMIT),
                )?),
                Backend::Unavailable => Err(ExportFailure::NeedsEngine),
            }
        }
    }

    fn compile_fn<D>(&self) -> impl FnOnce(&Sources, D) + Send + 'static
    where
        D: FnOnce(Result<Output, String>),
    {
        let engine = Arc::clone(&self.engine);
        let given = self.given.clone();
        let root = self.root.clone().unwrap_or_default();
        let backend = self.backend.clone();
        let stop = self.stop.clone();
        move |sources, deliver| match backend {
            Backend::Embedded(..) => {
                let mut world = world_with(&engine, &given, sources);
                analyze_then(&mut world, &sources.main, &stop, |output| {
                    deliver(Ok(output));
                });
            }
            Backend::Program(program) => {
                let output = program.run(&root, &sources.main, &stop);
                deliver(
                    output
                        .map_err(|error| error.to_string())
                        .map(|output| Output {
                            analysis: Some(source_analysis(
                                &mut world_with(&engine, &given, sources),
                                &sources.main,
                            )),
                            ..output
                        }),
                );
            }
            Backend::Unavailable => deliver(Ok(Output::default())),
        }
    }
}

impl Drop for Compiler {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

/// Another job waits until the caller drops the engine, so it cannot change the texts
/// of this job before or while they compile.
fn world_with<'a>(
    engine: &'a Mutex<World>,
    given: &Given,
    sources: &Sources,
) -> MutexGuard<'a, World> {
    let mut world = engine.lock().unwrap_or_else(PoisonError::into_inner);
    if world.packages() != given.packages {
        world.set_packages(given.packages.clone());
    }
    world.set_downloader(given.downloader.clone());
    world.set_tried_package(given.tried.clone());
    for (path, text) in &given.texts {
        world.set_text(path, text);
    }
    for path in &sources.removed {
        if !sources.files.iter().any(|(open, _)| open == path) {
            world.remove_text(path);
        }
    }
    for (path, text) in &sources.files {
        world.set_text(path, text);
    }
    world
}

impl From<ProfileError> for ExportFailure {
    fn from(error: ProfileError) -> Self {
        match error {
            ProfileError::Outside(path) => Self::Outside(path),
            ProfileError::Export(ExportError::NoPages) => Self::NoPages,
            ProfileError::Export(error) => Self::Export(error.to_string()),
            ProfileError::Write { path, source } => Self::Write(path, source.to_string()),
            ProfileError::Program(message) => Self::Export(message),
            ProfileError::NoChangedPages => Self::NoChanges,
            error @ (ProfileError::Cover(_)
            | ProfileError::MissingIccProfile(_)
            | ProfileError::IccProfile(_)) => Self::Export(error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use presswork_project::ExportFormat;
    use presswork_typst::{DownloadError, PackageName};

    use super::*;

    const EMBEDDED: Backend = Backend::Embedded(
        PageLayout::Corrected,
        Refinements {
            room_after_italics: false,
        },
    );

    #[test]
    fn a_job_compiles_the_text_on_another_thread() {
        let compiler = Compiler::new();

        let output = futures::executor::block_on(compiler.job(Sources::main("Hello."))).unwrap();

        assert!(output.has_pages());
        assert_eq!(output.pages, None);
    }

    #[test]
    fn the_next_compilation_waits_until_the_cache_is_clean() {
        let compiler = Compiler::new();
        let engine = Arc::clone(&compiler.engine);
        let mut delivered = false;

        compiler.compile_fn()(&Sources::main("Text."), |output| {
            delivered = output.unwrap().has_pages() && engine.try_lock().is_err();
        });

        assert!(delivered);
        assert!(engine.try_lock().is_ok());
    }

    fn project_compiler() -> (Compiler, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        let mut compiler = Compiler::new();
        compiler.open(folder.path(), Path::new("main.typ"), EMBEDDED);
        (compiler, folder)
    }

    #[test]
    fn a_job_uses_the_unsaved_text_of_other_files() {
        let (compiler, folder) = project_compiler();
        std::fs::write(folder.path().join("chapter.typ"), "= Saved").unwrap();
        let sources = Sources {
            main: "#include \"chapter.typ\"".into(),
            files: vec![(PathBuf::from("chapter.typ"), "= Unsaved".into())],
            ..Sources::default()
        };

        let output = futures::executor::block_on(compiler.job(sources)).unwrap();

        assert_eq!(titles(&output), ["Unsaved"]);
    }

    fn titles(output: &Output) -> Vec<String> {
        let headings = output.analysis.as_ref().unwrap().outline();
        headings.into_iter().map(|heading| heading.title).collect()
    }

    #[test]
    fn jobs_at_the_same_time_do_not_mix_their_texts() {
        let (compiler, _folder) = project_compiler();
        let title_of = |number: usize| {
            let sources = Sources {
                main: "#include \"chapter.typ\"".into(),
                files: vec![(PathBuf::from("chapter.typ"), format!("= {number}").into())],
                ..Sources::default()
            };
            let job = compiler.job(sources);
            async move { titles(&job.await.unwrap()) }
        };

        for _ in 0..20 {
            let jobs = futures::future::join_all((0..16).map(title_of));

            let found = futures::executor::block_on(jobs);

            let expected: Vec<Vec<String>> =
                (0..16).map(|number| vec![number.to_string()]).collect();
            assert_eq!(found, expected);
        }
    }

    fn error_count(output: &Output) -> usize {
        output
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == presswork_typst::Severity::Error)
            .count()
    }

    #[derive(Debug)]
    struct Greeting(tempfile::TempDir);

    impl Downloader for Greeting {
        fn download(&self, package: &PackageName) -> Result<PathBuf, DownloadError> {
            let folder = self.0.path().join(&package.name);
            std::fs::create_dir_all(&folder).unwrap();
            write_greeting(&folder);
            Ok(folder)
        }
    }

    fn write_greeting(folder: &Path) {
        std::fs::write(
            folder.join("typst.toml"),
            "[package]\nname = \"greeting\"\nversion = \"0.1.0\"\nentrypoint = \"lib.typ\"\n",
        )
        .unwrap();
        std::fs::write(folder.join("lib.typ"), "#let greet = [Hello]").unwrap();
    }

    #[test]
    fn each_world_of_the_compiler_uses_the_downloader() {
        let mut compiler = Compiler::new();
        compiler.set_downloader(Some(Arc::new(Greeting(tempfile::tempdir().unwrap()))));
        let import = "#import \"@preview/greeting:0.1.0\": greet\n#greet";

        assert_eq!(error_count(&compiler.run_now(import).unwrap()), 0);
        let folder = tempfile::tempdir().unwrap();
        compiler.open(folder.path(), Path::new("main.typ"), EMBEDDED);
        assert_eq!(error_count(&compiler.run_now(import).unwrap()), 0);
        compiler.scratch();
        assert_eq!(error_count(&compiler.run_now(import).unwrap()), 0);
    }

    #[test]
    fn a_removed_file_no_longer_uses_its_unsaved_text() {
        let (compiler, _folder) = project_compiler();
        let main: Arc<str> = "#include \"gone.typ\"".into();
        let open = Sources {
            main: Arc::clone(&main),
            files: vec![(PathBuf::from("gone.typ"), "Unsaved.".into())],
            ..Sources::default()
        };
        assert_eq!(error_count(&compiler.run_now(open).unwrap()), 0);

        let removed = Sources {
            main,
            files: Vec::new(),
            removed: vec![PathBuf::from("gone.typ")],
            pages: None,
        };

        assert_eq!(error_count(&compiler.run_now(removed).unwrap()), 1);
    }

    #[test]
    fn a_removed_file_that_is_open_again_keeps_its_text() {
        let (compiler, _folder) = project_compiler();
        let sources = Sources {
            main: "#include \"back.typ\"".into(),
            files: vec![(PathBuf::from("back.typ"), "Unsaved.".into())],
            removed: vec![PathBuf::from("back.typ")],
            pages: None,
        };

        assert_eq!(error_count(&compiler.run_now(sources).unwrap()), 0);
    }

    fn profile(format: ExportFormat, output: Option<&str>) -> ExportProfile {
        ExportProfile {
            output: output.map(PathBuf::from),
            ..ExportProfile::named("test", format)
        }
    }

    #[test]
    fn an_export_job_writes_the_files_when_it_runs() {
        let (compiler, folder) = project_compiler();
        let job = compiler.export_job("Hello.", profile(ExportFormat::Pdf, None), None);

        let report = futures::executor::block_on(job).unwrap();

        assert_eq!(report.files, [PathBuf::from("main.pdf")]);
        assert!(folder.path().join("main.pdf").is_file());
    }

    #[test]
    fn an_export_writes_a_pdf_file_into_the_project() {
        let (compiler, folder) = project_compiler();

        let report = compiler
            .export_now("Hello.", &profile(ExportFormat::Pdf, None))
            .unwrap();

        assert_eq!(report.files, [PathBuf::from("main.pdf")]);
        let bytes = std::fs::read(folder.path().join("main.pdf")).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
    }

    #[test]
    fn page_images_go_into_numbered_files() {
        let (compiler, folder) = project_compiler();

        let report = compiler
            .export_now(
                "One.\n#pagebreak()\nTwo.",
                &profile(ExportFormat::Png, Some("out/page-{p}.png")),
            )
            .unwrap();

        assert_eq!(report.files.len(), 2);
        assert!(folder.path().join("out/page-2.png").is_file());
    }

    #[test]
    fn an_export_outside_the_project_folder_is_refused() {
        let (compiler, folder) = project_compiler();

        let result = compiler.export_now("Hello.", &profile(ExportFormat::Pdf, Some("../out.pdf")));

        assert!(
            matches!(result, Err(ExportFailure::Outside(_))),
            "{result:?}"
        );
        assert!(!folder.path().join("../out.pdf").exists());
    }

    #[test]
    fn a_document_with_errors_does_not_export() {
        let (compiler, _folder) = project_compiler();

        let result = compiler.export_now("#let", &profile(ExportFormat::Pdf, None));

        assert_eq!(result, Err(ExportFailure::NoPages));
    }

    #[test]
    fn a_pinned_version_exports_with_its_program() {
        let (mut compiler, folder) = project_compiler();
        compiler.set_backend(Backend::Program(Program::new(
            folder.path().join("no-such-typst-program"),
            semver_version(),
        )));

        let result = compiler.export_now("Hello.", &profile(ExportFormat::Pdf, None));

        assert!(
            matches!(&result, Err(ExportFailure::Export(message)) if message.contains("does not start")),
            "{result:?}"
        );
    }

    #[test]
    fn a_missing_engine_does_not_export() {
        let (mut compiler, _folder) = project_compiler();
        compiler.set_backend(Backend::Unavailable);

        let result = compiler.export_now("Hello.", &profile(ExportFormat::Pdf, None));

        assert_eq!(result, Err(ExportFailure::NeedsEngine));
    }

    fn quiet_program(folder: &Path) -> Program {
        let path = if cfg!(windows) {
            let path = folder.join("typst.cmd");
            std::fs::write(&path, "@echo off\r\nexit /b 0\r\n").unwrap();
            path
        } else {
            let path = folder.join("typst");
            std::fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        };
        Program::new(path, semver_version())
    }

    #[test]
    fn a_pinned_version_gives_completions_from_the_built_in_engine() {
        let tools = tempfile::tempdir().unwrap();
        let (mut compiler, _folder) = project_compiler();
        compiler.set_backend(Backend::Program(quiet_program(tools.path())));

        let output = (0..20)
            .find_map(|_| match compiler.run_now("#tex") {
                Err(message) if message.contains("os error 26") => {
                    std::thread::sleep(Duration::from_millis(50));
                    None
                }
                result => Some(result),
            })
            .unwrap();

        let analysis = output.unwrap().analysis.unwrap();
        let completions = analysis.completions(None, "#tex", 4, true).unwrap();
        assert!(completions.items.iter().any(|item| item.label == "text"));
    }

    #[test]
    fn the_export_reports_the_preflight_problems() {
        let (compiler, folder) = project_compiler();
        std::fs::write(
            folder.path().join("a.svg"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"/>",
        )
        .unwrap();

        let report = compiler
            .export_now("#image(\"a.svg\")", &profile(ExportFormat::Pdf, None))
            .unwrap();

        assert_eq!(report.problems.len(), 1);
    }

    #[test]
    fn an_unavailable_backend_starts_no_compilation() {
        let mut compiler = Compiler::new();
        compiler.set_backend(Backend::Unavailable);

        assert!(!compiler.request());
    }

    #[test]
    fn a_new_backend_starts_a_new_generation() {
        let mut compiler = Compiler::new();
        let generation = compiler.generation();

        assert!(compiler.set_backend(Backend::Unavailable));
        assert!(!compiler.set_backend(Backend::Unavailable));

        assert_eq!(compiler.generation(), generation + 1);
    }

    fn slow(compiler: &mut Compiler) {
        assert!(compiler.request());
        let run = compiler.start();
        assert!(!compiler.wait_longer(run));
        assert_eq!(compiler.progress(), Progress::Runs);
        assert!(!compiler.wait_longer(run));
        assert_eq!(compiler.progress(), Progress::Slow);
    }

    #[test]
    fn a_new_compilation_starts_while_a_slow_one_keeps_its_engine() {
        let mut compiler = Compiler::new();
        let engine = Arc::clone(&compiler.engine);
        let _slow = engine.lock().unwrap();
        slow(&mut compiler);

        assert!(compiler.request());

        assert_eq!(compiler.progress(), Progress::Quick);
        assert!(compiler.run_now("Hello.").unwrap().has_pages());
    }

    #[test]
    fn a_slow_compilation_stops_when_a_new_one_starts() {
        let mut compiler = Compiler::new();
        slow(&mut compiler);
        let first = compiler.stop.clone();
        assert!(!first.is_cancelled());

        assert!(compiler.request());

        assert!(first.is_cancelled());
        assert!(!compiler.stop.is_cancelled());
    }

    #[test]
    fn a_stopped_compilation_gives_no_pages() {
        let compiler = Compiler::new();
        compiler.stop.cancel();

        assert!(!compiler.run_now("Hello.").unwrap().has_pages());
    }

    #[test]
    fn a_closed_window_stops_its_compilation() {
        let compiler = Compiler::new();
        let stop = compiler.stop.clone();

        drop(compiler);

        assert!(stop.is_cancelled());
    }

    #[test]
    fn a_change_that_waits_starts_when_the_compilation_becomes_slow() {
        let mut compiler = Compiler::new();
        compiler.request();
        let run = compiler.start();
        assert!(!compiler.request());

        assert!(!compiler.wait_longer(run));
        assert!(compiler.wait_longer(run));

        assert_eq!(compiler.generation(), 1);
        assert!(!compiler.wait_longer(run + 1));
    }

    #[test]
    fn only_three_slow_compilations_run_beside_the_new_one() {
        let mut compiler = Compiler::new();
        compiler.finish(Duration::ZERO);
        let mut engines = Vec::new();
        for left in 0..=MOST_LEFT_BEHIND {
            assert_eq!(compiler.patience(), PATIENCE * (1 << left));
            engines.push(Arc::clone(&compiler.engine));
            slow(&mut compiler);
            assert_eq!(compiler.request(), left < MOST_LEFT_BEHIND);
            compiler.scheduler = Scheduler::default();
        }

        engines.clear();

        assert_eq!(compiler.patience(), PATIENCE);
    }

    #[test]
    fn a_large_book_gets_four_times_its_longest_compilation() {
        let (mut compiler, folder) = project_compiler();
        assert_eq!(compiler.patience(), FIRST_PATIENCE);

        for seconds in [30, 1] {
            compiler.finish(Duration::from_secs(seconds));
            assert_eq!(compiler.patience(), Duration::from_secs(120));
        }

        compiler.open(folder.path(), Path::new("main.typ"), EMBEDDED);
        assert_eq!(compiler.patience(), FIRST_PATIENCE);
        compiler.finish(Duration::from_millis(50));
        assert_eq!(compiler.patience(), PATIENCE);
    }

    #[test]
    fn a_compilation_that_is_left_behind_does_not_change_the_limit() {
        let mut compiler = Compiler::new();
        compiler.finish(Duration::from_secs(5));
        slow(&mut compiler);
        assert!(compiler.request());

        assert_eq!(compiler.patience(), Duration::from_secs(20));
    }

    #[test]
    fn a_given_file_waits_for_the_next_compilation_and_not_for_the_engine() {
        let (mut compiler, _folder) = project_compiler();
        let engine = Arc::clone(&compiler.engine);
        let busy = engine.lock().unwrap();

        compiler.set_file(Path::new("list.typ"), "Given.");
        drop(busy);

        let output = compiler.run_now("#include \"list.typ\"").unwrap();
        assert_eq!(error_count(&output), 0);
    }

    #[test]
    fn new_package_folders_wait_for_the_next_compilation_and_not_for_the_engine() {
        let (mut compiler, _folder) = project_compiler();
        let packages = tempfile::tempdir().unwrap();
        let greeting = packages.path().join("local/greeting/0.1.0");
        std::fs::create_dir_all(&greeting).unwrap();
        write_greeting(&greeting);
        let engine = Arc::clone(&compiler.engine);
        let busy = engine.lock().unwrap();

        compiler.set_packages(vec![packages.path().to_path_buf()]);
        compiler.set_downloader(None);
        drop(busy);

        let import = "#import \"@local/greeting:0.1.0\": greet\n#greet";
        assert_eq!(error_count(&compiler.run_now(import).unwrap()), 0);
    }

    #[derive(Debug)]
    struct Broken;

    impl Downloader for Broken {
        fn download(&self, _: &PackageName) -> Result<PathBuf, DownloadError> {
            panic!("the test stops the thread");
        }
    }

    #[test]
    fn a_compile_thread_that_stops_is_an_error_and_not_an_empty_book() {
        let mut compiler = Compiler::new();
        compiler.set_downloader(Some(Arc::new(Broken)));
        let job = compiler.job("#import \"@preview/greeting:0.1.0\": greet");

        let output = futures::executor::block_on(job);

        assert_eq!(output.unwrap_err(), NO_ANSWER);
        compiler.set_downloader(None);
        assert!(compiler.run_now("Hello.").unwrap().has_pages());
    }

    #[test]
    fn a_new_backend_or_project_stops_the_running_program() {
        let mut compiler = Compiler::new();
        let first = compiler.stop.clone();

        compiler.set_backend(Backend::Unavailable);
        assert!(first.is_cancelled());
        assert!(!compiler.stop.is_cancelled());

        let second = compiler.stop.clone();
        let folder = std::env::temp_dir();
        compiler.open(&folder, Path::new("main.typ"), EMBEDDED);
        assert!(second.is_cancelled());
    }

    #[test]
    fn scratch_forgets_the_project_and_uses_the_built_in_engine() {
        let mut compiler = Compiler::new();
        let folder = tempfile::tempdir().unwrap();
        compiler.open(folder.path(), Path::new("main.typ"), Backend::Unavailable);
        let generation = compiler.generation();

        compiler.scratch();

        assert_eq!(compiler.backend(), &EMBEDDED);
        assert_eq!(compiler.root, None);
        assert!(compiler.generation() > generation);
        let output = compiler.run_now("Hello.").unwrap();
        assert!(output.has_pages());
    }

    #[test]
    fn a_program_that_does_not_start_gives_an_error() {
        let mut compiler = Compiler::new();
        compiler.set_backend(Backend::Program(Program::new(
            PathBuf::from("no-such-typst-program"),
            semver_version(),
        )));

        assert!(compiler.run_now("Hello.").is_err());
    }

    fn semver_version() -> presswork_toolchain::Version {
        presswork_toolchain::Version::new(0, 14, 2)
    }

    #[test]
    fn the_world_knows_the_date_of_today() {
        assert!(today().is_some());
    }
}
