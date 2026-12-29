use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::compile::{Diagnostic, clean_cache, compile_current};
use crate::ide::Analysis;
use crate::program::Stop;
use crate::render::PageImage;
use crate::world::World;

#[derive(Debug, Clone, Default)]
pub struct Output {
    pub pages: Option<Vec<PageImage>>,
    pub diagnostics: Vec<Diagnostic>,
    pub duration: Duration,
    pub analysis: Option<Analysis>,
}

impl Output {
    #[must_use]
    pub fn has_pages(&self) -> bool {
        self.pages.is_some()
            || self
                .analysis
                .as_ref()
                .is_some_and(|analysis| analysis.shared_document().is_some())
    }
}

#[must_use]
pub fn analyze(world: &Mutex<World>, text: &str) -> Output {
    let mut result = Output::default();
    analyze_then(world, text, &Stop::new(Duration::MAX), |output| {
        result = output;
    });
    result
}

/// Gives the output to `deliver` before the engine removes old results from its
/// cache, which can take some time for a large book. If `stop` cancels the
/// compilation, there is no output.
pub fn analyze_then(world: &Mutex<World>, text: &str, stop: &Stop, deliver: impl FnOnce(Output)) {
    let start = Instant::now();
    let mut world = world.lock().unwrap_or_else(PoisonError::into_inner);
    stop.run(|| compile_into(&mut world, text, start, deliver));
}

fn compile_into(world: &mut World, text: &str, start: Instant, deliver: impl FnOnce(Output)) {
    world.set_main_text(text);
    world.read_files_again();
    let compilation = compile_current(world);
    let continued = compilation.layouts.is_some();
    if !compilation.settled {
        world.set_earlier(None);
    } else if let Some(document) = &compilation.document {
        world.set_earlier(Some(document.clone()));
    }
    let has_document = compilation.document.is_some();
    let analysis = Analysis::new(world.clone(), compilation.document).continued(continued);
    deliver(Output {
        pages: None,
        diagnostics: compilation.diagnostics,
        duration: start.elapsed(),
        analysis: Some(analysis),
    });
    clean_cache(has_document);
}

#[must_use]
pub fn source_analysis(world: &Mutex<World>, text: &str) -> Analysis {
    let mut world = world.lock().unwrap_or_else(PoisonError::into_inner);
    world.set_main_text(text);
    world.read_files_again();
    Analysis::new(world.clone(), None)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use typst::foundations::Datetime;

    use super::*;
    use crate::compile::{Severity, compile};
    use crate::fonts::Fonts;
    use crate::package::{DownloadError, Downloader, PackageName};
    use crate::render::render_page;

    fn world() -> Mutex<World> {
        let today = Datetime::from_ymd(2026, 11, 15).unwrap();
        Mutex::new(World::new(Arc::new(Fonts::embedded()), Some(today)))
    }

    #[test]
    fn the_next_compilation_waits_until_the_cache_is_clean() {
        let world = world();
        let mut delivered = false;

        analyze_then(&world, "Text.", &Stop::new(Duration::MAX), |output| {
            delivered = output.has_pages() && world.try_lock().is_err();
        });

        assert!(delivered);
        assert!(world.try_lock().is_ok());
    }

    #[derive(Debug)]
    struct StopsOnDownload(tempfile::TempDir, Stop);

    impl Downloader for StopsOnDownload {
        fn download(&self, _: &PackageName) -> Result<PathBuf, DownloadError> {
            let folder = self.0.path().to_path_buf();
            std::fs::write(
                folder.join("typst.toml"),
                "[package]\nname = \"stop\"\nversion = \"0.1.0\"\nentrypoint = \"lib.typ\"\n",
            )
            .unwrap();
            std::fs::write(folder.join("lib.typ"), "#let word = [Text]").unwrap();
            self.1.cancel();
            Ok(folder)
        }
    }

    fn world_that_stops(stop: &Stop) -> Mutex<World> {
        let downloader = StopsOnDownload(tempfile::tempdir().unwrap(), stop.clone());
        let world = world().into_inner().unwrap();
        Mutex::new(world.with_downloader(Some(Arc::new(downloader))))
    }

    fn has_output(world: &Mutex<World>, text: &str, stop: &Stop) -> bool {
        let mut has_output = false;
        analyze_then(world, text, stop, |output| has_output = output.has_pages());
        has_output
    }

    #[test]
    fn a_loop_without_an_end_stops_without_an_output() {
        let stop = Stop::new(Duration::MAX);
        let world = world_that_stops(&stop);
        let text = "#import \"@preview/stop:0.1.0\"\n\
                    #for _ in range(9999999) { for _ in range(9999999) { } }";

        assert!(!has_output(&world, text, &stop));
    }

    #[test]
    fn a_recursion_without_an_end_stops_without_an_output() {
        let stop = Stop::new(Duration::MAX);
        let world = world_that_stops(&stop);
        let text = "#import \"@preview/stop:0.1.0\"\n\
                    #let count(n, k) = if n > 0 { count(n - 1, k) + count(n - 1, k + n) } else { k }\n\
                    #count(60, 0.5)";

        assert!(!has_output(&world, text, &stop));
    }

    #[test]
    fn the_layout_of_a_long_document_stops_without_an_output() {
        let stop = Stop::new(Duration::MAX);
        let world = world_that_stops(&stop);
        let text =
            "First.\n\n#layout(_ => [#import \"@preview/stop:0.1.0\": word\n#word])\n\nLast.";

        assert!(!has_output(&world, text, &stop));
    }

    #[test]
    fn a_stopped_compilation_leaves_no_wrong_result() {
        let stop = Stop::new(Duration::MAX);
        let world = world_that_stops(&stop);
        let text = "#let twice(it) = it + it\n\
                    #let words() = { import \"@preview/stop:0.1.0\": word; twice(word) }\n\
                    #words()";
        assert!(!has_output(&world, text, &stop));

        let output = analyze(&world, text);

        assert_eq!(output.diagnostics, []);
        assert!(output.has_pages());
    }

    fn render(document: &typst_layout::PagedDocument, pages: &[usize]) -> Duration {
        let start = Instant::now();
        for &index in pages {
            let _ = render_page(document, index, 2.0, false);
        }
        start.elapsed()
    }

    #[test]
    #[ignore = "times a large book; set PRESSWORK_BENCH_PROJECT to its folder"]
    fn time_a_large_book() {
        let Some(root) = std::env::var_os("PRESSWORK_BENCH_PROJECT").map(std::path::PathBuf::from)
        else {
            eprintln!("Set PRESSWORK_BENCH_PROJECT to a project folder with main.typ.");
            return;
        };
        let text = std::fs::read_to_string(root.join("main.typ")).unwrap();
        let start = Instant::now();
        let fonts = Arc::new(Fonts::embedded());
        let fonts_time = start.elapsed();
        let mut world = World::open(
            fonts,
            crate::today(),
            root.clone(),
            std::path::Path::new("main.typ"),
        );
        world.set_main_text(&text);

        let start = Instant::now();
        let cold = compile(&world);
        let cold_time = start.elapsed();
        let errors: Vec<&str> = cold
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert_eq!(errors, Vec::<&str>::new());
        let document = cold.document.unwrap();
        let pages = document.pages().len();
        let start = Instant::now();
        let sizes = crate::render::page_sizes(&document, false).len();
        let first_view = start.elapsed() + render(&document, &[0, 1, 2]);

        let start = Instant::now();
        let analysis = Analysis::new(world.clone(), Some(document.clone()));
        let headings = analysis.outline().len();
        let outline_time = start.elapsed();
        let start = Instant::now();
        let problems = analysis
            .quality(&presswork_project::TypesetSettings::default())
            .len();
        let quality_time = start.elapsed();
        let start = Instant::now();
        let _ = analysis.baseline_grid(&presswork_project::TypesetSettings::default());
        let grid_time = start.elapsed();
        let start = Instant::now();
        let output = Output {
            analysis: Some(analysis.clone()),
            ..Output::default()
        };
        let profiles = [presswork_project::ExportProfile::named(
            "PDF",
            presswork_project::ExportFormat::Pdf,
        )];
        let preflight_problems = output.preflight_profiles(&profiles).len();
        let preflight_time = start.elapsed();
        let start = Instant::now();
        let points = analysis.jump_from_cursor(None, text.len() / 2).len();
        let cursor_time = start.elapsed();

        let middle = text[..text.len() / 2].rfind(' ').unwrap_or(0);
        let mut changed = text.clone();
        changed.insert_str(middle, " word");
        world.set_main_text(&changed);
        let start = Instant::now();
        let hot = compile(&world);
        let hot_time = start.elapsed();
        let hot_document = hot.document.unwrap();
        let start = Instant::now();
        let key = crate::render::page_key;
        let changed: Vec<usize> = (0..pages)
            .filter(|&index| key(&document, index, false) != key(&hot_document, index, false))
            .collect();
        let compare_time = start.elapsed();
        let redraw = render(&hot_document, &changed);

        eprintln!("pages: {pages} ({sizes} sizes), headings: {headings}, QA problems: {problems}");
        eprintln!("fonts: {fonts_time:?}");
        eprintln!("cold compile: {cold_time:?}");
        eprintln!("page sizes and the first three pages: {first_view:?}");
        eprintln!("outline: {outline_time:?}, QA report: {quality_time:?}");
        eprintln!(
            "baseline grid: {grid_time:?}, preflight of the PDF profile: {preflight_time:?} ({preflight_problems} problems)"
        );
        eprintln!("page point of the cursor in the middle: {cursor_time:?} ({points} points)");
        eprintln!("hot compile after one word: {hot_time:?}");
        eprintln!(
            "pages changed by the word: {} (keys of all pages compared in {compare_time:?}), drawn again in {redraw:?}",
            changed.len()
        );
    }

    #[test]
    fn an_analysis_keeps_the_document_for_page_images() {
        let output = analyze(&world(), "One.\n#pagebreak()\nTwo.");

        let pages = output
            .analysis
            .as_ref()
            .and_then(Analysis::shared_document)
            .map(|document| document.pages().len());
        assert_eq!(pages, Some(2));
        assert!(output.has_pages());
    }

    #[test]
    fn an_analysis_compiles_without_page_images() {
        let output = analyze(&world(), "One.\n#pagebreak()\nTwo.");

        assert_eq!(output.pages, None);
        assert!(
            output
                .analysis
                .unwrap()
                .export(&crate::ExportSettings {
                    print_profile: None,
                    pages: None,
                    format: crate::Format::Svg,
                    standards: Vec::new(),
                    pixel_per_pt: 1.0,
                    date: None,
                })
                .is_ok_and(|files| files.len() == 2)
        );
    }

    #[test]
    fn a_change_of_an_included_file_makes_the_analysis_old() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["read.txt", "open.typ", "unused.txt"] {
            std::fs::write(folder.path().join(name), "One.").unwrap();
        }
        let root = folder.path().to_path_buf();
        let main = Path::new("main.typ");
        let mut world = World::open(Arc::new(Fonts::embedded()), None, root, main);
        world.set_text(Path::new("open.typ"), "One.");
        let world = Mutex::new(world);
        let text = "#read(\"read.txt\")\n#include \"open.typ\"";
        let change = |name: &str| std::fs::write(folder.path().join(name), "Three.").unwrap();
        let analysis = analyze(&world, text).analysis.unwrap();

        change("unused.txt");
        change("open.typ");
        assert!(!analysis.has_old_files());

        change("read.txt");
        assert!(analysis.has_old_files());
        assert!(!analyze(&world, text).analysis.unwrap().has_old_files());
    }

    #[test]
    fn a_package_that_a_person_installs_later_makes_the_analysis_old() {
        let packages = tempfile::tempdir().unwrap();
        let world = world()
            .into_inner()
            .unwrap()
            .with_packages(vec![packages.path().to_path_buf()]);
        let world = Mutex::new(world);
        let text = "#import \"@local/ink:1.0.0\": color\n#color";
        let missing = analyze(&world, text);
        let analysis = missing.analysis.as_ref().unwrap();
        assert!(!missing.has_pages());
        assert!(analysis.misses_packages());
        assert!(!analysis.has_old_files());

        let folder = packages.path().join("local/ink/1.0.0");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("lib.typ"), "#let color = [Black]").unwrap();
        std::fs::write(
            folder.join("typst.toml"),
            "[package]\nname = \"ink\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n",
        )
        .unwrap();
        assert!(analysis.has_old_files());

        let found = analyze(&world, text);
        let analysis = found.analysis.as_ref().unwrap();
        assert!(found.has_pages());
        assert!(!analysis.misses_packages());
        assert!(!analysis.has_old_files());
    }

    #[test]
    fn a_source_analysis_completes_without_pages() {
        let analysis = source_analysis(&world(), "#tex");

        let completions = analysis.completions(None, "#tex", 4, true).unwrap();

        assert!(analysis.shared_document().is_none());
        assert!(completions.items.iter().any(|item| item.label == "text"));
    }

    fn titles(output: &Output) -> Vec<String> {
        let outline = output.analysis.as_ref().unwrap().outline();
        outline.into_iter().map(|heading| heading.title).collect()
    }

    fn chapter() -> (Mutex<World>, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("one.typ"), "= Paper\n").unwrap();
        let world = World::open(
            Arc::new(Fonts::embedded()),
            None,
            folder.path().to_path_buf(),
            std::path::Path::new("main.typ"),
        );
        (Mutex::new(world), folder)
    }

    #[test]
    fn a_change_on_the_disk_is_in_the_next_compilation() {
        let (world, folder) = chapter();
        assert_eq!(titles(&analyze(&world, "#include \"one.typ\"")), ["Paper"]);

        std::fs::write(folder.path().join("one.typ"), "= Print\n").unwrap();

        assert_eq!(titles(&analyze(&world, "#include \"one.typ\"")), ["Print"]);
    }

    #[test]
    fn an_analysis_keeps_the_files_that_its_pages_come_from() {
        let (world, folder) = chapter();
        let output = analyze(&world, "#include \"one.typ\"");
        let place = || {
            output.analysis.as_ref().unwrap().outline()[0]
                .source
                .clone()
        };
        let before = place();
        assert!(before.is_some());

        std::fs::write(folder.path().join("one.typ"), "Text.\n\n= Paper\n").unwrap();

        assert_eq!(place(), before);
    }

    #[test]
    fn an_analysis_with_errors_gives_no_pages() {
        let output = analyze(&world(), "#unknown-name");

        assert!(!output.has_pages());
        assert_eq!(output.diagnostics[0].severity, Severity::Error);
    }
}
