use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use presswork_project::{ExportFormat, ExportProfile};
use semver::Version;
use typst::engine;
use typst::syntax::Lines;

use crate::compile::{Diagnostic, Severity};
use crate::cover::PAGES_INPUT;
use crate::job::Output;
use crate::outline::SourceRange;
use crate::profile::{Export, ProfileError, named, save};
use crate::render::PageImage;
use crate::report::{Engine, Inputs};

const PIXELS_PER_INCH: &str = "144";
const NO_EPUB: &str =
    "EPUB files need the built-in Typst engine. Remove the Typst version of the project.";
const NO_PRINTER: &str =
    "PDF/X-4 files need the built-in Typst engine. Remove the Typst version of the project.";
const EXPORT_FILE: &str = "export.pdf";
const MAIN_FILE: &str = "<stdin>";
const POLL_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Debug, thiserror::Error)]
pub enum ProgramError {
    #[error("the program does not start: {0}")]
    Start(#[source] io::Error),
    #[error("the communication with the program failed: {0}")]
    Run(#[source] io::Error),
    #[error("the page image {path} cannot be read: {reason}")]
    Page { path: PathBuf, reason: String },
    #[error("the program did not finish in {} seconds", .0.as_secs())]
    TimedOut(Duration),
    #[error("the program was stopped")]
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct Stop {
    limit: Duration,
    request: engine::Stop,
}

impl Stop {
    #[must_use]
    pub fn new(limit: Duration) -> Self {
        Self {
            limit,
            request: engine::Stop::default(),
        }
    }

    pub fn cancel(&self) {
        self.request.request();
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.request.is_requested()
    }

    /// Does the work with the built-in engine. Gives `None` if it was cancelled.
    pub(crate) fn run<T>(&self, work: impl FnOnce() -> T) -> Option<T> {
        self.request.run(work)
    }
}

fn wait_for(
    command: &mut Command,
    input: &str,
    stop: &Stop,
) -> Result<(bool, String), ProgramError> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    hide_window(command);
    let start = Instant::now();
    let mut child = command.spawn().map_err(ProgramError::Start)?;
    let mut errors = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut messages = String::new();
        if let Some(errors) = errors.as_mut() {
            let _ = errors.read_to_string(&mut messages);
        }
        messages
    });
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.to_owned();
        std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
    }
    let status = loop {
        if let Some(status) = child.try_wait().map_err(ProgramError::Run)? {
            break status;
        }
        let problem = if stop.is_cancelled() {
            Some(ProgramError::Cancelled)
        } else if start.elapsed() > stop.limit {
            Some(ProgramError::TimedOut(stop.limit))
        } else {
            None
        };
        if let Some(problem) = problem {
            let _ = child.kill();
            let _ = child.wait();
            return Err(problem);
        }
        std::thread::sleep(POLL_INTERVAL);
    };
    let messages = reader.join().unwrap_or_default();
    Ok((status.success(), messages))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    path: PathBuf,
    version: Version,
}

impl Program {
    #[must_use]
    pub fn new(path: PathBuf, version: Version) -> Self {
        Self { path, version }
    }

    #[must_use]
    pub fn version(&self) -> &Version {
        &self.version
    }

    pub fn run(&self, root: &Path, text: &str, stop: &Stop) -> Result<Output, ProgramError> {
        let start = Instant::now();
        let pages = tempfile::tempdir().map_err(ProgramError::Run)?;
        let mut command = Command::new(&self.path);
        command.args(self.arguments(root, pages.path()));
        let (success, messages) = wait_for(&mut command, text, stop)?;
        let diagnostics = parse_diagnostics(&messages, text);
        let pages = if success {
            Some(read_pages(pages.path())?)
        } else {
            None
        };
        Ok(Output {
            pages,
            diagnostics,
            duration: start.elapsed(),
            analysis: None,
        })
    }

    pub fn export_profile(
        &self,
        profile: &ExportProfile,
        root: &Path,
        main: &Path,
        text: &str,
        pages: Option<usize>,
        stop: &Stop,
    ) -> Result<Export, ProfileError> {
        if let Some(path) = profile.outside(main) {
            return Err(ProfileError::Outside(path));
        }
        let main = profile.main_in(main);
        if profile.format == ExportFormat::Epub {
            return Err(ProfileError::Program(NO_EPUB.to_owned()));
        }
        if profile.is_for_printer() {
            return Err(ProfileError::Program(NO_PRINTER.to_owned()));
        }
        let failed = |error: &dyn std::fmt::Display| ProfileError::Program(error.to_string());
        let own_text = profile
            .main
            .as_ref()
            .map(|main| fs::read_to_string(root.join(main)))
            .transpose()
            .map_err(|error| ProfileError::Program(format!("{}: {error}", main.display())))?;
        let text = own_text.as_deref().unwrap_or(text);
        let created = Timestamp::now();
        let start = Instant::now();
        let folder = tempfile::tempdir().map_err(|error| failed(&error))?;
        let mut command = Command::new(&self.path);
        command.args(self.export_arguments(profile, root, folder.path()));
        if let Some(pages) = pages.filter(|_| profile.main.is_some()) {
            command.args(["--input", &format!("{PAGES_INPUT}={pages}")]);
        }
        let (success, messages) =
            wait_for(&mut command, text, stop).map_err(|error| failed(&error))?;
        let diagnostics = parse_diagnostics(&messages, text);
        if !success {
            return Err(ProfileError::Program(first_error(&diagnostics, &messages)));
        }
        let made = match profile.format {
            ExportFormat::Pdf | ExportFormat::Epub => vec![folder.path().join(EXPORT_FILE)],
            ExportFormat::Png => numbered(folder.path(), "png").map_err(|error| failed(&error))?,
            ExportFormat::Svg => numbered(folder.path(), "svg").map_err(|error| failed(&error))?,
        };
        let contents = made
            .iter()
            .map(fs::read)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| failed(&error))?;
        let pages = (profile.format != ExportFormat::Pdf).then_some(contents.len());
        let files = named(profile, main, contents);
        save(
            root,
            &Inputs {
                profile,
                main,
                created,
                engine: Engine::Program {
                    version: self.version.to_string(),
                    pages,
                },
                compile: Duration::ZERO,
                export: start.elapsed(),
                diagnostics: &diagnostics,
                problems: &[],
                files: &files,
            },
        )
    }

    fn is_modern(&self) -> bool {
        self.version >= Version::new(0, 12, 0)
    }

    fn arguments(&self, root: &Path, pages: &Path) -> Vec<OsString> {
        let mut arguments: Vec<OsString> = vec![
            "compile".into(),
            "-".into(),
            pages.join(page_template(self.is_modern(), "png")).into(),
            "--root".into(),
            root.into(),
            "--format".into(),
            "png".into(),
            "--ppi".into(),
            PIXELS_PER_INCH.into(),
        ];
        self.finish_arguments(&mut arguments);
        arguments
    }

    fn export_arguments(
        &self,
        profile: &ExportProfile,
        root: &Path,
        folder: &Path,
    ) -> Vec<OsString> {
        let (name, format) = match profile.format {
            ExportFormat::Pdf | ExportFormat::Epub => (EXPORT_FILE.to_owned(), "pdf"),
            ExportFormat::Png => (page_template(self.is_modern(), "png"), "png"),
            ExportFormat::Svg => (page_template(self.is_modern(), "svg"), "svg"),
        };
        let mut arguments: Vec<OsString> = vec![
            "compile".into(),
            "-".into(),
            folder.join(name).into(),
            "--root".into(),
            root.into(),
            "--format".into(),
            format.into(),
        ];
        if profile.format == ExportFormat::Png {
            arguments.extend(["--ppi".into(), profile.resolution().to_string().into()]);
        }
        if profile.format == ExportFormat::Pdf && !profile.standards.is_empty() {
            arguments.extend(["--pdf-standard".into(), profile.standards.join(",").into()]);
        }
        self.finish_arguments(&mut arguments);
        arguments
    }

    fn finish_arguments(&self, arguments: &mut Vec<OsString>) {
        arguments.extend(["--diagnostic-format".into(), "short".into()]);
        if self.is_modern() {
            arguments.push("--ignore-system-fonts".into());
        }
    }
}

fn page_template(modern: bool, extension: &str) -> String {
    if modern {
        format!("page-{{0p}}.{extension}")
    } else {
        format!("page-{{n}}.{extension}")
    }
}

fn first_error(diagnostics: &[Diagnostic], messages: &str) -> String {
    diagnostics
        .iter()
        .find(|diagnostic| diagnostic.severity == Severity::Error)
        .map_or_else(
            || messages.trim().to_owned(),
            |diagnostic| diagnostic.message.clone(),
        )
}

#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_window(_command: &mut Command) {}

fn parse_diagnostics(output: &str, text: &str) -> Vec<Diagnostic> {
    let lines = Lines::new(text);
    output
        .lines()
        .filter_map(|line| {
            let (location, severity, message) = split_diagnostic(line)?;
            let position = location.and_then(main_position);
            let range = position
                .and_then(|(line, column)| lines.line_column_to_byte(line, column))
                .map(|start| start..start + token_length(&text[start..]));
            Some(Diagnostic {
                severity,
                source: range.map(SourceRange::Main),
                line: position.map(|(line, _)| line),
                message: message.to_owned(),
                hints: Vec::new(),
            })
        })
        .collect()
}

fn split_diagnostic(line: &str) -> Option<(Option<&str>, Severity, &str)> {
    for (label, severity) in [
        ("error: ", Severity::Error),
        ("warning: ", Severity::Warning),
    ] {
        if let Some(message) = line.strip_prefix(label) {
            return Some((None, severity, message));
        }
        let marker = format!(": {label}");
        if let Some(index) = line.find(&marker) {
            return Some((
                Some(&line[..index]),
                severity,
                &line[index + marker.len()..],
            ));
        }
    }
    None
}

fn main_position(location: &str) -> Option<(usize, usize)> {
    let mut parts = location.rsplitn(3, ':');
    let column = parts.next()?.parse().ok()?;
    let line: usize = parts.next()?.parse().ok()?;
    let path = parts.next()?;
    path.ends_with(MAIN_FILE)
        .then(|| Some((line.checked_sub(1)?, column)))
        .flatten()
}

fn token_length(rest: &str) -> usize {
    let is_word = |character: char| character.is_alphanumeric() || matches!(character, '_' | '-');
    let mut characters = rest.chars();
    match characters.next() {
        None | Some('\n') => 0,
        Some('"') => rest[1..].find(['"', '\n']).map_or(rest.len(), |end| {
            if rest[1 + end..].starts_with('"') {
                end + 2
            } else {
                end + 1
            }
        }),
        Some('#') => {
            1 + rest[1..]
                .find(|character| !is_word(character))
                .unwrap_or(rest.len() - 1)
        }
        Some(first) if is_word(first) => rest
            .find(|character| !is_word(character))
            .unwrap_or(rest.len()),
        Some(first) => first.len_utf8(),
    }
}

fn read_pages(folder: &Path) -> Result<Vec<PageImage>, ProgramError> {
    numbered(folder, "png")
        .map_err(ProgramError::Run)?
        .iter()
        .map(|path| decode(path))
        .collect()
}

fn numbered(folder: &Path, extension: &str) -> io::Result<Vec<PathBuf>> {
    let suffix = format!(".{extension}");
    let mut files: Vec<(u32, PathBuf)> = fs::read_dir(folder)?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let number = name
                .strip_prefix("page-")?
                .strip_suffix(&suffix)?
                .parse()
                .ok()?;
            Some((number, entry.path()))
        })
        .collect();
    files.sort_unstable_by_key(|(number, _)| *number);
    Ok(files.into_iter().map(|(_, path)| path).collect())
}

fn decode(path: &Path) -> Result<PageImage, ProgramError> {
    let broken = |reason: String| ProgramError::Page {
        path: path.to_owned(),
        reason,
    };
    let file = File::open(path).map_err(|error| broken(error.to_string()))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder
        .read_info()
        .map_err(|error| broken(error.to_string()))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| broken("the image is too large".to_owned()))?;
    let mut pixels = vec![0; size];
    let info = reader
        .next_frame(&mut pixels)
        .map_err(|error| broken(error.to_string()))?;
    pixels.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => pixels,
        png::ColorType::GrayscaleAlpha => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[gray, alpha]| [gray, gray, gray, alpha])
            .collect(),
        other => return Err(broken(format!("the color type {other:?} is not supported"))),
    };
    Ok(PageImage {
        width: info.width,
        height: info.height,
        rgba,
        ..PageImage::default()
    })
}

#[cfg(test)]
mod tests {
    use std::io::BufWriter;

    use super::*;

    const MAIN: &str = r"\\?\C:\book\<stdin>";

    fn program(version: &str) -> Program {
        Program::new(PathBuf::from("typst"), Version::parse(version).unwrap())
    }

    fn texts(arguments: &[OsString]) -> Vec<String> {
        arguments
            .iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect()
    }

    fn write_png(path: &Path, width: u32, height: u32) {
        let mut encoder =
            png::Encoder::new(BufWriter::new(File::create(path).unwrap()), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let pixels = vec![255; (width * height * 4) as usize];
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
    }

    #[test]
    fn typst_0_12_and_later_get_the_new_page_template_and_no_system_fonts() {
        let arguments = texts(&program("0.14.2").arguments(Path::new("book"), Path::new("pages")));

        assert_eq!(arguments[..2], ["compile", "-"]);
        assert!(arguments[2].ends_with("page-{0p}.png"));
        assert!(arguments.contains(&"--ignore-system-fonts".to_owned()));
        assert!(arguments.windows(2).any(|pair| pair == ["--root", "book"]));
        assert!(arguments.windows(2).any(|pair| pair == ["--ppi", "144"]));
        assert!(
            arguments
                .windows(2)
                .any(|pair| pair == ["--diagnostic-format", "short"])
        );
    }

    #[test]
    fn typst_0_11_gets_the_old_page_template_and_no_new_flags() {
        let arguments = texts(&program("0.11.1").arguments(Path::new("book"), Path::new("pages")));

        assert!(arguments[2].ends_with("page-{n}.png"));
        assert!(!arguments.contains(&"--ignore-system-fonts".to_owned()));
    }

    #[test]
    fn an_error_in_the_main_file_marks_the_word_at_its_position() {
        let text = "Line one.\n#unknown-name\nMore.";

        let diagnostics = parse_diagnostics(
            &format!("{MAIN}:2:1: error: unknown variable: unknown-name\n"),
            text,
        );

        assert_eq!(
            diagnostics,
            [Diagnostic {
                severity: Severity::Error,
                source: Some(SourceRange::Main(11..23)),
                line: Some(1),
                message: "unknown variable: unknown-name".to_owned(),
                hints: Vec::new(),
            }]
        );
        assert_eq!(&text[11..23], "unknown-name");
    }

    #[test]
    fn a_warning_on_a_string_marks_the_full_string() {
        let text = "#set text(font: \"No Such Font\")";

        let diagnostics = parse_diagnostics(
            &format!("{MAIN}:1:16: warning: unknown font family: no such font"),
            text,
        );

        assert_eq!(diagnostics[0].severity, Severity::Warning);
        let range = diagnostics[0].main_range().cloned().unwrap();
        assert_eq!(&text[range], "\"No Such Font\"");
    }

    #[test]
    fn a_diagnostic_in_another_file_or_without_a_place_has_no_range() {
        let diagnostics = parse_diagnostics(
            "\\\\?\\C:\\book\\chapters\\one.typ:3:4: error: unknown variable: x\nerror: input file not found\nhelp: error occurred in this call\n",
            "Text.",
        );

        let sources: Vec<_> = diagnostics
            .iter()
            .map(|diagnostic| diagnostic.source.clone())
            .collect();
        assert_eq!(sources, [None, None]);
        assert_eq!(diagnostics[1].message, "input file not found");
    }

    #[test]
    fn page_images_come_in_the_sequence_of_their_numbers() {
        let folder = tempfile::tempdir().unwrap();
        for (number, width) in [(2, 20), (10, 100), (1, 10)] {
            write_png(&folder.path().join(format!("page-{number}.png")), width, 4);
        }
        std::fs::write(folder.path().join("notes.txt"), "").unwrap();

        let pages = read_pages(folder.path()).unwrap();

        let widths: Vec<u32> = pages.iter().map(|page| page.width).collect();
        assert_eq!(widths, [10, 20, 100]);
        assert_eq!(pages[0].rgba.len(), 10 * 4 * 4);
    }

    fn sleeper() -> Command {
        if cfg!(windows) {
            let mut command = Command::new("powershell");
            command.args(["-NoProfile", "-Command", "Start-Sleep -Seconds 30"]);
            command
        } else {
            let mut command = Command::new("sleep");
            command.arg("30");
            command
        }
    }

    #[test]
    fn a_program_that_runs_too_long_is_stopped() {
        let stop = Stop::new(Duration::from_millis(300));
        let start = Instant::now();

        let result = wait_for(&mut sleeper(), "text", &stop);

        assert!(matches!(result, Err(ProgramError::TimedOut(_))));
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_cancelled_program_is_stopped() {
        let stop = Stop::new(Duration::from_secs(60));
        let cancel = stop.clone();
        let start = Instant::now();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            cancel.cancel();
        });

        let result = wait_for(&mut sleeper(), "text", &stop);

        assert!(matches!(result, Err(ProgramError::Cancelled)));
        assert!(stop.is_cancelled());
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_gray_page_image_becomes_rgba() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("page-1.png");
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(&path).unwrap()), 2, 1);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[10, 200])
            .unwrap();

        let pages = read_pages(folder.path()).unwrap();

        assert_eq!(pages[0].rgba, [10, 10, 10, 255, 200, 200, 200, 255]);
    }

    #[test]
    #[ignore = "runs the Typst program that PRESSWORK_TYPST names"]
    fn a_real_program_gives_pages_and_diagnostics() {
        let path = PathBuf::from(std::env::var_os("PRESSWORK_TYPST").unwrap());
        let version =
            std::env::var("PRESSWORK_TYPST_VERSION").unwrap_or_else(|_| "0.14.2".to_owned());
        let program = Program::new(path, Version::parse(&version).unwrap());
        let root = tempfile::tempdir().unwrap();
        let text = "One.\n#pagebreak()\n#set text(font: \"No Such Font\")\nTwo.";

        let stop = Stop::new(Duration::from_secs(60));

        let output = program.run(root.path(), text, &stop).unwrap();

        assert_eq!(output.pages.map(|pages| pages.len()), Some(2));
        let range = output.diagnostics[0].main_range().cloned().unwrap();
        assert_eq!(&text[range], "\"No Such Font\"");

        let failed = program.run(root.path(), "#unknown-name", &stop).unwrap();
        assert_eq!(failed.pages, None);
        assert_eq!(failed.diagnostics[0].severity, Severity::Error);
    }

    fn fake_typst(folder: &Path, message: &str, exit: u8) -> Program {
        fake_program(
            folder,
            &format!("1>&2 echo {message}\r\nexit /b {exit}"),
            &format!("echo '{message}' >&2\nexit {exit}"),
        )
    }

    fn pdf_writer(folder: &Path) -> Program {
        fake_program(
            folder,
            "echo %%PDF-fake>\"%~3\"\r\nexit /b 0",
            "printf '%%PDF-fake' > \"$3\"\nexit 0",
        )
    }

    fn fake_program(folder: &Path, windows: &str, unix: &str) -> Program {
        let path = if cfg!(windows) {
            let path = folder.join("typst.cmd");
            std::fs::write(&path, format!("@echo off\r\n{windows}\r\n")).unwrap();
            path
        } else {
            let path = folder.join("typst");
            std::fs::write(&path, format!("#!/bin/sh\n{unix}\n")).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        };
        Program::new(path, Version::new(0, 14, 2))
    }

    fn run_fake(program: &Program, root: &Path) -> Output {
        let stop = Stop::new(Duration::from_secs(60));
        for _ in 0..20 {
            match program.run(root, "Text.", &stop) {
                Err(ProgramError::Start(error)) if error.raw_os_error() == Some(26) => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                result => return result.unwrap(),
            }
        }
        panic!("the fake program did not start");
    }

    #[test]
    fn a_program_that_succeeds_gives_its_pages_and_its_warnings() {
        let folder = tempfile::tempdir().unwrap();
        let program = fake_typst(folder.path(), "warning: unknown font family", 0);

        let output = run_fake(&program, folder.path());

        assert_eq!(program.version(), &Version::new(0, 14, 2));
        assert_eq!(output.pages.map(|pages| pages.len()), Some(0));
        assert_eq!(output.diagnostics[0].severity, Severity::Warning);
        assert_eq!(output.diagnostics[0].message, "unknown font family");
    }

    #[test]
    fn a_program_that_fails_gives_no_pages() {
        let folder = tempfile::tempdir().unwrap();
        let program = fake_typst(folder.path(), "error: the file is broken", 1);

        let output = run_fake(&program, folder.path());

        assert!(output.pages.is_none());
        assert_eq!(output.diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn a_missing_program_does_not_start() {
        let folder = tempfile::tempdir().unwrap();
        let program = Program::new(folder.path().join("no-typst"), Version::new(0, 14, 2));

        let result = program.run(folder.path(), "Text.", &Stop::new(Duration::from_secs(5)));

        assert!(matches!(result, Err(ProgramError::Start(_))));
    }

    fn print() -> ExportProfile {
        ExportProfile {
            standards: vec!["a-2b".to_owned(), "ua-1".to_owned()],
            output: Some(PathBuf::from("out/book.pdf")),
            ..ExportProfile::named("print", ExportFormat::Pdf)
        }
    }

    fn has_pair(arguments: &[String], name: &str, value: &str) -> bool {
        arguments.windows(2).any(|pair| pair == [name, value])
    }

    #[test]
    fn a_pdf_export_names_the_format_and_the_standards() {
        let arguments = texts(&program("0.14.2").export_arguments(
            &print(),
            Path::new("book"),
            Path::new("made"),
        ));

        assert_eq!(arguments[..2], ["compile", "-"]);
        assert!(arguments[2].ends_with("export.pdf"));
        assert!(has_pair(&arguments, "--root", "book"));
        assert!(has_pair(&arguments, "--format", "pdf"));
        assert!(has_pair(&arguments, "--pdf-standard", "a-2b,ua-1"));
        assert!(!arguments.contains(&"--ppi".to_owned()));
    }

    #[test]
    fn page_images_get_the_resolution_and_a_page_template() {
        let pages = ExportProfile {
            ppi: Some(300),
            ..ExportProfile::named("pages", ExportFormat::Png)
        };

        let modern = texts(&program("0.14.2").export_arguments(
            &pages,
            Path::new("book"),
            Path::new("made"),
        ));
        let old = texts(&program("0.11.1").export_arguments(
            &ExportProfile::named("pages", ExportFormat::Svg),
            Path::new("book"),
            Path::new("made"),
        ));

        assert!(modern[2].ends_with("page-{0p}.png"));
        assert!(has_pair(&modern, "--format", "png"));
        assert!(has_pair(&modern, "--ppi", "300"));
        assert!(old[2].ends_with("page-{n}.svg"));
        assert!(has_pair(&old, "--format", "svg"));
        assert!(!old.contains(&"--ignore-system-fonts".to_owned()));
    }

    fn export_fake(program: &Program, root: &Path) -> Result<Export, ProfileError> {
        let stop = Stop::new(Duration::from_secs(60));
        for _ in 0..20 {
            let main = Path::new("main.typ");
            match program.export_profile(&print(), root, main, "Text.", None, &stop) {
                Err(ProfileError::Program(message)) if message.contains("os error 26") => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                result => return result,
            }
        }
        panic!("the fake program did not start");
    }

    #[test]
    fn the_program_export_writes_the_files_and_a_build_report() {
        let tools = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();

        let export = export_fake(&pdf_writer(tools.path()), root.path()).unwrap();

        assert_eq!(export.files, [PathBuf::from("out/book.pdf")]);
        assert_eq!(export.problems, []);
        let bytes = std::fs::read(root.path().join("out/book.pdf")).unwrap();
        assert!(bytes.starts_with(b"%PDF-fake"));
        let report: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.path().join(&export.report)).unwrap())
                .unwrap();
        assert_eq!(report["typst"], "0.14.2");
        assert_eq!(report["engine"], "program");
        assert_eq!(report["pages"], serde_json::Value::Null);
        assert_eq!(report["files"][0]["path"], "out/book.pdf");
    }

    #[test]
    fn a_failed_program_export_gives_the_first_error() {
        let tools = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let program = fake_typst(tools.path(), "error: the file is broken", 1);

        let result = export_fake(&program, root.path());

        assert!(
            matches!(&result, Err(ProfileError::Program(message)) if message == "the file is broken"),
            "{result:?}"
        );
        assert!(!root.path().join("out").exists());
    }

    #[test]
    fn a_program_export_outside_the_project_folder_does_not_start() {
        let root = tempfile::tempdir().unwrap();
        let program = Program::new(root.path().join("no-typst"), Version::new(0, 14, 2));
        let profile = ExportProfile {
            output: Some(PathBuf::from("../book.pdf")),
            ..print()
        };

        let result = program.export_profile(
            &profile,
            root.path(),
            Path::new("main.typ"),
            "Text.",
            None,
            &Stop::new(Duration::from_secs(5)),
        );

        assert!(
            matches!(result, Err(ProfileError::Outside(_))),
            "{result:?}"
        );
    }

    #[test]
    fn a_file_for_a_printer_needs_the_built_in_engine() {
        let root = tempfile::tempdir().unwrap();
        let program = Program::new(root.path().join("no-typst"), Version::new(0, 14, 2));
        let profile = ExportProfile {
            standards: vec!["x-4".to_owned()],
            ..print()
        };

        let result = program.export_profile(
            &profile,
            root.path(),
            Path::new("main.typ"),
            "Text.",
            None,
            &Stop::new(Duration::from_secs(5)),
        );

        assert!(
            matches!(&result, Err(ProfileError::Program(message)) if message == NO_PRINTER),
            "{result:?}"
        );
    }

    #[test]
    #[ignore = "runs the Typst program that PRESSWORK_TYPST names"]
    fn a_real_program_exports_a_pdf_file_and_page_images() {
        let path = PathBuf::from(std::env::var_os("PRESSWORK_TYPST").unwrap());
        let version =
            std::env::var("PRESSWORK_TYPST_VERSION").unwrap_or_else(|_| "0.14.2".to_owned());
        let program = Program::new(path, Version::parse(&version).unwrap());
        let root = tempfile::tempdir().unwrap();
        let stop = Stop::new(Duration::from_secs(60));
        let text = "One.\n#pagebreak()\nTwo.";
        let pages = ExportProfile {
            output: Some(PathBuf::from("pages/page-{p}.png")),
            ..ExportProfile::named("pages", ExportFormat::Png)
        };
        let plain = ExportProfile::named("plain", ExportFormat::Pdf);

        let pdf = program
            .export_profile(
                &plain,
                root.path(),
                Path::new("main.typ"),
                text,
                None,
                &stop,
            )
            .unwrap();
        let images = program
            .export_profile(
                &pages,
                root.path(),
                Path::new("main.typ"),
                text,
                None,
                &stop,
            )
            .unwrap();
        std::fs::write(
            root.path().join("cover.typ"),
            "#assert.eq(sys.inputs.pages, \"2\")\nCover",
        )
        .unwrap();
        let cover = ExportProfile {
            main: Some(PathBuf::from("cover.typ")),
            ..ExportProfile::named("cover", ExportFormat::Pdf)
        };
        let made = program
            .export_profile(
                &cover,
                root.path(),
                Path::new("main.typ"),
                text,
                Some(2),
                &stop,
            )
            .unwrap();
        assert_eq!(made.files, [PathBuf::from("cover.pdf")]);

        assert_eq!(pdf.files, [PathBuf::from("main.pdf")]);
        assert!(
            std::fs::read(root.path().join("main.pdf"))
                .unwrap()
                .starts_with(b"%PDF-")
        );
        assert_eq!(
            images.files,
            [
                PathBuf::from("pages/page-1.png"),
                PathBuf::from("pages/page-2.png")
            ]
        );
        assert!(root.path().join("pages/page-2.png").is_file());
    }

    #[test]
    fn the_marked_token_ends_where_its_kind_ends() {
        assert_eq!(token_length(""), 0);
        assert_eq!(token_length("\nNext."), 0);
        assert_eq!(token_length("\"open\nnext"), 5);
        assert_eq!(token_length("\"open"), 5);
        assert_eq!(token_length("#name"), 5);
        assert_eq!(token_length("\u{2192} x"), 3);
    }

    #[test]
    fn a_page_image_that_is_not_a_png_file_is_a_problem() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("page-1.png"), "not a picture").unwrap();

        let result = read_pages(folder.path());

        assert!(matches!(result, Err(ProgramError::Page { .. })));
    }
}
