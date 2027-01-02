use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use jiff::Timestamp;
use presswork_project::{ExportFormat, ExportProfile, Publication, write_whole};
use typst::foundations::Datetime;

use crate::clock::datetime;
use crate::compile::{Compilation, Severity, compile_after, compile_beside};
use crate::cover::{FRONT_INPUT, GUIDES_INPUT, PAGES_INPUT};
use crate::epub::{Picture, epub};
use crate::export::{ExportError, ExportSettings, Format};
use crate::icc::PrintProfile;
use crate::ide::Analysis;
use crate::job::Output;
use crate::outline::SourceRange;
use crate::page_names::PageNames;
use crate::page_print::{changed_pages, page_prints};
use crate::preflight::{Problem, Rules};
use crate::render::points;
use crate::report::{Engine, Inputs, report, report_path};
use crate::world::World;

const POINTS_PER_INCH: f32 = 72.0;
const FRONT_HEIGHT: f32 = 2560.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    pub files: Vec<PathBuf>,
    pub problems: Vec<Problem>,
    pub report: PathBuf,
    /// The prints of all pages of the document. They are empty if a different
    /// program made the pages.
    pub pages: Vec<u128>,
    pub page_names: PageNames,
}

#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("the output path {} is outside the project folder", .0.display())]
    Outside(PathBuf),
    #[error(transparent)]
    Export(#[from] ExportError),
    #[error("cannot write {}: {source}", .path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("{0}")]
    Program(String),
    #[error("cannot read the cover image {}", .0.display())]
    Cover(PathBuf),
    #[error("cannot find the ICC profile {}", .0.display())]
    MissingIccProfile(PathBuf),
    #[error("cannot use the ICC profile {}. It must be a file with the CMYK colors of a printer", .0.display())]
    IccProfile(PathBuf),
    #[error("no page changed")]
    NoChangedPages,
}

impl Output {
    pub fn export_profile(
        &self,
        profile: &ExportProfile,
        root: &Path,
        main: &Path,
    ) -> Result<Export, ProfileError> {
        self.export_part(profile, root, main, None)
    }

    /// Writes the pages that are different from `before` to one more PDF file.
    pub fn export_changed_pages(
        &self,
        profile: &ExportProfile,
        root: &Path,
        main: &Path,
        before: &[u128],
    ) -> Result<Export, ProfileError> {
        self.export_part(&changed_part(profile, main), root, main, Some(before))
    }

    fn export_part(
        &self,
        profile: &ExportProfile,
        root: &Path,
        main: &Path,
        before: Option<&[u128]>,
    ) -> Result<Export, ProfileError> {
        if let Some(path) = profile.outside(main) {
            return Err(ProfileError::Outside(path));
        }
        if let Some(other) = &profile.main {
            let own = ExportProfile {
                main: None,
                ..profile.clone()
            };
            let mut export = self
                .other_document(other, &[])?
                .export_profile(&own, root, other)?;
            in_file(&mut export.problems, other);
            return Ok(export);
        }
        let analysis = self
            .analysis
            .as_ref()
            .ok_or(ProfileError::Export(ExportError::NoPages))?;
        if analysis.is_continued() {
            return Self::compiled(analysis.world().clone(), |world| compile_after(world, None))
                .export_part(profile, root, main, before);
        }
        let prints = analysis.document().map_or_else(Vec::new, page_prints);
        let pages = before.map(|before| changed_pages(before, &prints));
        if pages.as_ref().is_some_and(Vec::is_empty) {
            return Err(ProfileError::NoChangedPages);
        }
        let mut problems = self.preflight(&Rules::of(profile));
        if let Some(pages) = &pages {
            problems.retain(|problem| problem.page.is_none_or(|page| pages.contains(&page)));
        }
        let created = Timestamp::now();
        let start = Instant::now();
        let contents = if let Some(format) = page_format(profile.format) {
            analysis.export(&ExportSettings {
                print_profile: print_profile(profile, root)?,
                pages,
                ..settings(profile, format, datetime(created))
            })?
        } else {
            let modified = created.strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
            let cover = self.cover_image(profile, root)?;
            let details = Publication::of_folder(root);
            let made = epub(
                analysis.world(),
                &profile.name,
                &modified,
                cover.as_ref(),
                details,
            )?;
            problems.extend(made.problems);
            vec![made.bytes]
        };
        let files = named(profile, main, contents);
        let export = save(
            root,
            &Inputs {
                profile,
                main,
                created,
                engine: Engine::BuiltIn(analysis.document(), analysis.world().layout()),
                compile: self.duration,
                export: start.elapsed(),
                diagnostics: &self.diagnostics,
                problems: &problems,
                files: &files,
            },
        )?;
        Ok(Export {
            pages: prints,
            page_names: analysis.page_names().clone(),
            ..export
        })
    }

    pub fn preflight_other(&self, profile: &ExportProfile) -> Result<Vec<Problem>, ProfileError> {
        let Some(other) = &profile.main else {
            return Ok(Vec::new());
        };
        let mut problems = self
            .other_document(other, &[])?
            .preflight(&Rules::of(profile));
        in_file(&mut problems, other);
        Ok(problems)
    }

    #[must_use]
    pub fn document_of(&self, main: &Path) -> Option<Self> {
        self.compile_other(main, &[(GUIDES_INPUT, "yes".to_owned())])
    }

    fn other_document(&self, main: &Path, inputs: &[(&str, String)]) -> Result<Self, ProfileError> {
        if self.analysis.is_none() {
            return Err(ProfileError::Export(ExportError::NoPages));
        }
        let made = self
            .compile_other(main, inputs)
            .ok_or_else(|| ProfileError::Outside(main.to_path_buf()))?;
        if made.has_pages() {
            return Ok(made);
        }
        let message = made
            .diagnostics
            .into_iter()
            .find(|diagnostic| diagnostic.severity == Severity::Error)
            .map_or_else(String::new, |diagnostic| diagnostic.message);
        Err(ProfileError::Program(format!(
            "{}: {message}",
            main.display()
        )))
    }

    fn compile_other(&self, main: &Path, inputs: &[(&str, String)]) -> Option<Self> {
        let analysis = self.analysis.as_ref()?;
        let mut inputs = inputs.to_vec();
        if let Some(document) = analysis.document() {
            inputs.push((PAGES_INPUT, document.pages().len().to_string()));
        }
        let world = analysis.world().for_document(main, &inputs)?;
        Some(Self::compiled(world, compile_beside))
    }

    fn compiled(mut world: World, compile: fn(&World) -> Compilation) -> Self {
        world.read_files_again();
        let compiled = compile(&world);
        Self {
            pages: None,
            diagnostics: compiled.diagnostics,
            duration: compiled.duration,
            analysis: Some(Analysis::new(world, compiled.document)),
        }
    }

    fn cover_image(
        &self,
        profile: &ExportProfile,
        root: &Path,
    ) -> Result<Option<Picture>, ProfileError> {
        let Some(path) = &profile.cover else {
            return Ok(None);
        };
        let bytes = if path.extension().is_some_and(|extension| extension == "typ") {
            let (name, value) = FRONT_INPUT;
            let front = self.other_document(path, &[(name, value.to_owned())])?;
            return Ok(front
                .front_image()?
                .and_then(|bytes| Picture::cover(Path::new("cover.png"), bytes)));
        } else {
            fs::read(root.join(path)).ok()
        };
        bytes
            .and_then(|bytes| Picture::cover(path, bytes))
            .map(Some)
            .ok_or_else(|| ProfileError::Cover(path.clone()))
    }

    fn front_image(&self) -> Result<Option<Vec<u8>>, ProfileError> {
        let Some(analysis) = &self.analysis else {
            return Ok(None);
        };
        let height = analysis
            .document()
            .and_then(|document| Some(points(document.pages().first()?.frame.height())))
            .unwrap_or(FRONT_HEIGHT);
        let images = analysis.export(&ExportSettings {
            format: Format::Png,
            standards: Vec::new(),
            print_profile: None,
            pixel_per_pt: FRONT_HEIGHT / height,
            date: None,
            pages: None,
        })?;
        Ok(images.into_iter().next())
    }
}

fn in_file(problems: &mut [Problem], file: &Path) {
    for problem in problems {
        if let Some(SourceRange::Main(range)) = &problem.source {
            problem.source = Some(SourceRange::File(file.to_path_buf(), range.clone()));
        }
    }
}

/// The same profile with a different file, so that the complete file stays.
fn changed_part(profile: &ExportProfile, main: &Path) -> ExportProfile {
    let file = profile.template(main);
    let stem = file
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    ExportProfile {
        name: format!("{}-changed", profile.name),
        output: Some(file.with_file_name(format!("{stem}-changed.pdf"))),
        ..profile.clone()
    }
}

pub(crate) fn named(
    profile: &ExportProfile,
    main: &Path,
    contents: Vec<Vec<u8>>,
) -> Vec<(PathBuf, Vec<u8>)> {
    profile
        .files(main, contents.len())
        .into_iter()
        .zip(contents)
        .collect()
}

pub(crate) fn save(root: &Path, inputs: &Inputs<'_>) -> Result<Export, ProfileError> {
    for (path, bytes) in inputs.files {
        write(root, path, bytes)?;
    }
    let path = report_path(inputs.profile, inputs.main);
    let json = report(inputs).map_err(|error| ProfileError::Write {
        path: path.clone(),
        source: io::Error::other(error),
    })?;
    write(root, &path, &json)?;
    Ok(Export {
        files: inputs.files.iter().map(|(path, _)| path.clone()).collect(),
        problems: inputs.problems.to_vec(),
        report: path,
        pages: Vec::new(),
        page_names: PageNames::default(),
    })
}

fn write(root: &Path, path: &Path, bytes: &[u8]) -> Result<(), ProfileError> {
    let write_error = |source| ProfileError::Write {
        path: path.to_path_buf(),
        source,
    };
    let full = root.join(path);
    if let Some(folder) = full.parent() {
        fs::create_dir_all(folder).map_err(write_error)?;
    }
    // A fault, for example a full disk, must not destroy the file of the export before.
    write_whole(&full, bytes).map_err(write_error)
}

fn page_format(format: ExportFormat) -> Option<Format> {
    match format {
        ExportFormat::Pdf => Some(Format::Pdf),
        ExportFormat::Png => Some(Format::Png),
        ExportFormat::Svg => Some(Format::Svg),
        ExportFormat::Epub => None,
    }
}

fn settings(profile: &ExportProfile, format: Format, date: Option<Datetime>) -> ExportSettings {
    ExportSettings {
        format,
        standards: profile.standards.clone(),
        print_profile: None,
        pages: None,
        pixel_per_pt: f32::from(u16::try_from(profile.resolution()).unwrap_or(u16::MAX))
            / POINTS_PER_INCH,
        date,
    }
}

fn print_profile(
    profile: &ExportProfile,
    root: &Path,
) -> Result<Option<PrintProfile>, ProfileError> {
    profile
        .icc_profile
        .as_ref()
        .filter(|_| profile.is_for_printer())
        .map(|path| {
            let file = root.join(path);
            if !file.is_file() {
                return Err(ProfileError::MissingIccProfile(path.clone()));
            }
            PrintProfile::read(&file).ok_or_else(|| ProfileError::IccProfile(path.clone()))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::sync::{Arc, Mutex};

    use serde_json::Value;
    use sha2::{Digest as _, Sha256};

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;
    use crate::world::World;

    const DOT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"><rect width=\"10\" height=\"10\"/></svg>";

    fn world(folder: &Path) -> Mutex<World> {
        Mutex::new(World::open(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 20),
            folder.to_path_buf(),
            Path::new("main.typ"),
        ))
    }

    fn output(folder: &Path, text: &str) -> Output {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("main.typ"), text).unwrap();
        fs::write(folder.join("dot.svg"), DOT).unwrap();
        analyze(&world(folder), text)
    }

    fn profile(format: ExportFormat, output: &str) -> ExportProfile {
        ExportProfile {
            output: Some(PathBuf::from(output)),
            ..ExportProfile::named("test", format)
        }
    }

    const THREE_PAGES: &str = "One\n#pagebreak()\nTwo\n#pagebreak()\nThree\n";

    fn page_count(folder: &Path, path: &str) -> usize {
        let bytes = fs::read(folder.join(path)).unwrap();
        hayro::hayro_syntax::Pdf::new(bytes).unwrap().pages().len()
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_reads_the_old_file_gets_the_complete_old_file() {
        use std::io::Read as _;

        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let profile = profile(ExportFormat::Pdf, "out/book.pdf");
        output(root, "One")
            .export_profile(&profile, root, Path::new("main.typ"))
            .unwrap();
        let old = fs::read(root.join("out/book.pdf")).unwrap();
        let mut reader = fs::File::open(root.join("out/book.pdf")).unwrap();

        output(root, THREE_PAGES)
            .export_profile(&profile, root, Path::new("main.typ"))
            .unwrap();

        let mut read = Vec::new();
        reader.read_to_end(&mut read).unwrap();
        assert_eq!(read, old);
        assert_eq!(page_count(root, "out/book.pdf"), 3);
    }

    #[test]
    fn a_part_has_only_the_pages_that_changed() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let profile = profile(ExportFormat::Pdf, "out/book.pdf");
        let first = output(root, THREE_PAGES)
            .export_profile(&profile, root, Path::new("main.typ"))
            .unwrap();
        let complete = fs::read(root.join("out/book.pdf")).unwrap();

        let part = output(root, &THREE_PAGES.replace("Two", "Second"))
            .export_changed_pages(&profile, root, Path::new("main.typ"), &first.pages)
            .unwrap();

        assert_eq!(part.files, [PathBuf::from("out/book-changed.pdf")]);
        assert_eq!(part.report, Path::new("out/test-changed.report.json"));
        assert_eq!(changed_pages(&first.pages, &part.pages), [1]);
        assert_eq!(page_count(root, "out/book-changed.pdf"), 1);
        assert_eq!(page_count(root, "out/book.pdf"), 3);
        assert_eq!(fs::read(root.join("out/book.pdf")).unwrap(), complete);
    }

    #[test]
    fn a_document_without_changes_has_no_part() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let profile = profile(ExportFormat::Pdf, "book.pdf");
        let output = output(root, THREE_PAGES);
        let main = Path::new("main.typ");
        let before = output.export_profile(&profile, root, main).unwrap().pages;

        let part = output.export_changed_pages(&profile, root, main, &before);

        assert!(matches!(part, Err(ProfileError::NoChangedPages)));
        assert!(!root.join("book-changed.pdf").exists());
    }

    #[test]
    fn a_part_lists_only_the_problems_of_its_pages() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let profile = ExportProfile {
            colors: Some(presswork_project::Colors::Cmyk),
            ..profile(ExportFormat::Pdf, "book.pdf")
        };
        let red = "#text(red)[One]\n#pagebreak()\nTwo\n";
        let main = Path::new("main.typ");
        let before = output(root, red)
            .export_profile(&profile, root, main)
            .unwrap();
        assert_ne!(before.problems, []);

        let part = output(
            root,
            &red.replace("Two", "#text(cmyk(0%, 0%, 0%, 100%))[Second]"),
        )
        .export_changed_pages(&profile, root, main, &before.pages)
        .unwrap();

        assert_eq!(part.problems, []);
    }

    fn json(folder: &Path, path: &Path) -> Value {
        serde_json::from_slice(&fs::read(folder.join(path)).unwrap()).unwrap()
    }

    #[test]
    fn an_export_does_not_depend_on_earlier_texts() {
        let folder = tempfile::tempdir().unwrap();
        let text = "#context if query(<x>).len() > 0 [Kept#metadata(0)<x>]\nText.";
        let export = |output: &Output| {
            let profile = profile(ExportFormat::Svg, "page.svg");
            output
                .export_profile(&profile, folder.path(), Path::new("main.typ"))
                .unwrap();
            fs::read(folder.path().join("page.svg")).unwrap()
        };
        let fresh = output(folder.path(), text);
        let live = world(folder.path());
        let _ = analyze(&live, &format!("{text}#metadata(0)<x>"));
        let edited = analyze(&live, text);
        assert!(edited.analysis.as_ref().unwrap().is_continued());

        assert!(export(&edited) == export(&fresh));
    }

    #[test]
    fn a_different_document_uses_the_files_on_the_disk() {
        let folder = tempfile::tempdir().unwrap();
        let title = folder.path().join("title.txt");
        let text = "= #read(\"title.txt\")";
        fs::write(&title, "Paper").unwrap();
        fs::write(folder.path().join("cover.typ"), text).unwrap();
        let output = output(folder.path(), text);

        fs::write(&title, "Print").unwrap();

        let cover = output.other_document(Path::new("cover.typ"), &[]).unwrap();
        assert_eq!(cover.analysis.unwrap().outline()[0].title, "Print");
    }

    #[test]
    fn the_build_report_tells_that_the_pages_are_the_official_ones() {
        let folder = tempfile::tempdir().unwrap();
        let world = world(folder.path()).into_inner().unwrap();
        let world = Mutex::new(world.with_page_layout(crate::PageLayout::Official));
        let profile = profile(ExportFormat::Svg, "out/page-{p}.svg");

        let export = analyze(&world, "One.")
            .export_profile(&profile, folder.path(), Path::new("main.typ"))
            .unwrap();

        let report = json(folder.path(), &export.report);
        assert_eq!(report["engine"], "built-in-official-pages");
    }

    #[test]
    fn a_profile_writes_its_files_and_a_build_report() {
        let folder = tempfile::tempdir().unwrap();
        let output = output(folder.path(), "One.\n#pagebreak()\nTwo.");

        let export = output
            .export_profile(
                &profile(ExportFormat::Svg, "out/page-{p}.svg"),
                folder.path(),
                Path::new("main.typ"),
            )
            .unwrap();

        assert_eq!(
            export.files,
            [
                PathBuf::from("out/page-1.svg"),
                PathBuf::from("out/page-2.svg")
            ]
        );
        assert_eq!(export.report, Path::new("out/test.report.json"));
        let report = json(folder.path(), &export.report);
        assert_eq!(report["typst"], "0.15.1-pw");
        assert_eq!(report["engine"], "built-in");
        assert_eq!(report["profile"]["name"], "test");
        assert_eq!(report["pages"], 2);
        assert!(report["created"].as_str().unwrap().ends_with('Z'));
        assert_eq!(report["fonts"][0]["family"], "Libertinus Serif");
        let second = fs::read(folder.path().join("out/page-2.svg")).unwrap();
        assert_eq!(report["files"][1]["path"], "out/page-2.svg");
        assert_eq!(report["files"][1]["bytes"], second.len());
        assert_eq!(
            report["files"][1]["sha256"],
            Sha256::digest(&second)
                .iter()
                .fold(String::new(), |mut hex, byte| {
                    let _ = write!(hex, "{byte:02x}");
                    hex
                })
        );
    }

    #[test]
    fn a_profile_can_export_a_different_document_with_the_page_count() {
        let folder = tempfile::tempdir().unwrap();
        let output = output(folder.path(), "One.\n#pagebreak()\nTwo.");
        fs::write(
            folder.path().join("back.typ"),
            "#set page(width: 10mm * int(sys.inputs.pages), height: 10mm)\n#image(\"dot.svg\", width: 5mm)",
        )
        .unwrap();
        let back = ExportProfile {
            main: Some(PathBuf::from("back.typ")),
            page_size: Some(presswork_project::PageSize::parse("30mm x 10mm").unwrap()),
            ..ExportProfile::named("back", ExportFormat::Pdf)
        };

        let export = output
            .export_profile(&back, folder.path(), Path::new("main.typ"))
            .unwrap();

        assert_eq!(export.files, [PathBuf::from("back.pdf")]);
        assert_eq!(output.preflight_other(&back).unwrap(), export.problems);
        assert_eq!(output.preflight_profiles(&[back]), []);
        assert!(export.problems.iter().any(|problem| {
            matches!(&problem.source, Some(SourceRange::File(file, _)) if file == Path::new("back.typ"))
        }));
        assert_eq!(json(folder.path(), &export.report)["pages"], 1);
    }

    #[test]
    fn an_error_in_a_different_document_names_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let output = output(folder.path(), "One.");
        let missing = ExportProfile {
            main: Some(PathBuf::from("missing.typ")),
            ..ExportProfile::named("back", ExportFormat::Pdf)
        };

        let error = output
            .export_profile(&missing, folder.path(), Path::new("main.typ"))
            .unwrap_err();

        assert!(error.to_string().starts_with("missing.typ: "), "{error}");
        assert!(output.preflight_other(&missing).is_err());
    }

    #[test]
    fn an_epub_file_takes_its_cover_from_the_front_of_the_cover_file() {
        let folder = tempfile::tempdir().unwrap();
        let output = output(folder.path(), "= One\nText.");
        let cover = crate::cover::Cover {
            title: "Ink".to_owned(),
            ..crate::cover::Cover::default()
        };
        fs::write(folder.path().join("cover.typ"), cover.source()).unwrap();
        let book = ExportProfile {
            cover: Some(PathBuf::from("cover.typ")),
            ..ExportProfile::named("book", ExportFormat::Epub)
        };

        output
            .export_profile(&book, folder.path(), Path::new("main.typ"))
            .unwrap();

        let front = output
            .other_document(
                Path::new("cover.typ"),
                &[(FRONT_INPUT.0, FRONT_INPUT.1.to_owned())],
            )
            .unwrap();
        let size = front.analysis.as_ref().unwrap().cover();
        assert_eq!(
            (size.width.as_str(), size.height.as_str()),
            ("148mm", "210mm")
        );
        let bytes = fs::read(folder.path().join("main.epub")).unwrap();
        let name = b"EPUB/images/cover.png";
        assert!(bytes.windows(name.len()).any(|part| part == name));
    }

    #[test]
    fn the_build_report_lists_the_warnings_and_the_problems() {
        let folder = tempfile::tempdir().unwrap();
        let output = output(
            folder.path(),
            "#set text(font: \"No Such Font\")\n#image(\"dot.svg\", width: 1in)",
        );

        let export = output
            .export_profile(
                &profile(ExportFormat::Pdf, "book.pdf"),
                folder.path(),
                Path::new("main.typ"),
            )
            .unwrap();

        let report = json(folder.path(), &export.report);
        assert_eq!(
            report["warnings"][0]["message"],
            "unknown font family: no such font"
        );
        assert_eq!(report["warnings"][0]["file"], "main.typ");
        let kinds: Vec<&str> = report["problems"]
            .as_array()
            .unwrap()
            .iter()
            .map(|problem| problem["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["missing-font", "missing-alt-text"]);
        assert_eq!(report["problems"][1]["page"], 1);
    }

    #[test]
    fn an_epub_profile_writes_one_book_with_its_cover() {
        let folder = tempfile::tempdir().unwrap();
        let output = output(
            folder.path(),
            "= One\nText.\n#rect(width: 1cm)\n= Two\nMore.",
        );
        let mut book = profile(ExportFormat::Epub, "out/book.epub");
        book.cover = Some(PathBuf::from("dot.svg"));

        let export = output
            .export_profile(&book, folder.path(), Path::new("main.typ"))
            .unwrap();

        assert_eq!(export.files, [PathBuf::from("out/book.epub")]);
        assert_eq!(
            export.problems.last().map(|problem| &problem.kind),
            Some(&crate::ProblemKind::NotInEpub {
                element: "rect".to_owned()
            })
        );
        let bytes = fs::read(folder.path().join("out/book.epub")).unwrap();
        assert!(bytes.starts_with(b"PK"));

        book.cover = Some(PathBuf::from("out/book.epub"));
        assert!(matches!(
            output.export_profile(&book, folder.path(), Path::new("main.typ")),
            Err(ProfileError::Cover(path)) if path == Path::new("out/book.epub")
        ));
    }

    #[test]
    fn a_profile_for_a_printer_reads_its_icc_profile() {
        let folder = tempfile::tempdir().unwrap();
        let icc = crate::icc::tests::profile(*b"prtr", *b"CMYK", "Test Coated");
        fs::write(folder.path().join("coated.icc"), icc).unwrap();
        fs::write(folder.path().join("wrong.icc"), "text").unwrap();
        let output = analyze(
            &world(folder.path()),
            "#set document(title: [Book])\nHello.",
        );
        let mut print = profile(ExportFormat::Pdf, "print.pdf");
        print.standards = vec!["x-4".to_owned()];
        print.icc_profile = Some(PathBuf::from("coated.icc"));

        let made = output.export_profile(&print, folder.path(), Path::new("main.typ"));

        assert_eq!(made.unwrap().files, [PathBuf::from("print.pdf")]);
        let pdf = fs::read(folder.path().join("print.pdf")).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains("(Test Coated)"));

        print.icc_profile = Some(PathBuf::from("wrong.icc"));
        assert!(matches!(
            output.export_profile(&print, folder.path(), Path::new("main.typ")),
            Err(ProfileError::IccProfile(path)) if path == Path::new("wrong.icc")
        ));

        print.icc_profile = Some(PathBuf::from("missing.icc"));
        assert!(matches!(
            output.export_profile(&print, folder.path(), Path::new("main.typ")),
            Err(ProfileError::MissingIccProfile(path)) if path == Path::new("missing.icc")
        ));
    }

    #[test]
    fn page_images_have_the_resolution_of_the_profile() {
        let folder = tempfile::tempdir().unwrap();
        let output = output(folder.path(), "#set page(width: 100pt, height: 50pt)\nA.");
        let mut pages = profile(ExportFormat::Png, "page.png");
        pages.ppi = Some(144);

        output
            .export_profile(&pages, folder.path(), Path::new("main.typ"))
            .unwrap();

        let bytes = fs::read(folder.path().join("page.png")).unwrap();
        let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        assert_eq!(width, 200);
    }

    #[test]
    fn a_profile_does_not_write_outside_the_project_folder() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("book");
        let output = output(&root, "Text.");

        let result = output.export_profile(
            &profile(ExportFormat::Pdf, "../book.pdf"),
            &root,
            Path::new("main.typ"),
        );

        assert!(
            matches!(result, Err(ProfileError::Outside(path)) if path == Path::new("../book.pdf"))
        );
        assert!(!folder.path().join("book.pdf").exists());
    }
}
