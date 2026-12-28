use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use presswork_project::{ExportFormat, ExportProfile};
use serde::Serialize;
use tokio::process::Command;

use crate::client::{Client, Progress};
use crate::digest::Digest;
use crate::error::ToolchainError;
use crate::file_check::{FileCheck, epub_check, vera_pdf_check};
use crate::platform::Platform;
use crate::unpack::unpack_without_links;

const LIST: &str = include_str!("../checkers.txt");
const SETUP: &str = include_str!("../verapdf-setup.xml");
const JAVA: &str = "java";
const JAVA_FOLDERS: [&str; 2] = ["bin", "Contents/Home/bin"];
const VERA_PDF_FILE: &str = "cli.jar";
const EPUB_CHECK_FILE: &str = "epubcheck.jar";
const CHECK_LIMIT: Duration = Duration::from_mins(15);
const SETUP_LIMIT: Duration = Duration::from_mins(3);

/// A reference program that tells if a file agrees with its standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub enum Checker {
    #[serde(rename = "veraPDF")]
    VeraPdf,
    #[serde(rename = "EPUBCheck")]
    EpubCheck,
}

impl Checker {
    pub const ALL: [Self; 2] = [Self::VeraPdf, Self::EpubCheck];

    /// The checker for the files of an export profile. veraPDF knows only PDF/A
    /// and PDF/UA, so other PDF files have no checker.
    #[must_use]
    pub fn of(profile: &ExportProfile) -> Option<Self> {
        match profile.format {
            ExportFormat::Epub => Some(Self::EpubCheck),
            ExportFormat::Pdf => profile
                .standards
                .iter()
                .any(|name| Self::knows(name))
                .then_some(Self::VeraPdf),
            ExportFormat::Png | ExportFormat::Svg => None,
        }
    }

    /// Tells if veraPDF has a check for this standard of a PDF file.
    #[must_use]
    pub fn knows(standard: &str) -> bool {
        standard.starts_with("a-") || standard.starts_with("ua-")
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::VeraPdf => "veraPDF",
            Self::EpubCheck => "EPUBCheck",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::VeraPdf => "verapdf",
            Self::EpubCheck => "epubcheck",
        }
    }

    fn file(self) -> &'static str {
        match self {
            Self::VeraPdf => VERA_PDF_FILE,
            Self::EpubCheck => EPUB_CHECK_FILE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Download {
    name: String,
    version: String,
    platform: Option<String>,
    size: u64,
    digest: Digest,
    url: String,
}

impl Download {
    fn folder(&self) -> String {
        format!("{}-{}", self.name, self.version)
    }
}

fn parse_list(text: &str) -> Result<Vec<Download>, ToolchainError> {
    let lines = text.lines().enumerate();
    lines
        .map(|(index, line)| (index, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(index, line)| parse_line(line).ok_or(ToolchainError::InvalidCheckerList(index + 1)))
        .collect()
}

fn parse_line(line: &str) -> Option<Download> {
    let parts: Vec<&str> = line.split(" | ").map(str::trim).collect();
    let [program, platform, size, digest, url] = parts.as_slice() else {
        return None;
    };
    let (name, version) = program.split_once(' ')?;
    Some(Download {
        name: name.to_owned(),
        version: version.to_owned(),
        platform: (*platform != "all").then(|| (*platform).to_owned()),
        size: size.parse().ok()?,
        digest: Digest::from_hex(digest)?,
        url: (*url).to_owned(),
    })
}

/// The checkers of this user. Each one is a Java program, so the first one also
/// brings a Java runtime.
#[derive(Debug, Clone)]
pub struct Checkers {
    root: PathBuf,
    downloads: Vec<Download>,
}

impl Checkers {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, ToolchainError> {
        Ok(Self::with(root, parse_list(LIST)?, Platform::current()))
    }

    fn with(root: impl Into<PathBuf>, mut downloads: Vec<Download>, platform: Platform) -> Self {
        let id = platform.id();
        downloads.retain(|download| download.platform.as_ref().is_none_or(|own| *own == id));
        let root = root.into();
        Self {
            root: std::path::absolute(&root).unwrap_or(root),
            downloads,
        }
    }

    #[must_use]
    pub fn version(&self, checker: Checker) -> Option<&str> {
        self.download(checker.id())
            .map(|download| download.version.as_str())
    }

    #[must_use]
    pub fn is_installed(&self, checker: Checker) -> bool {
        self.java().is_some() && self.program(checker).is_some()
    }

    /// The number of bytes that the installation downloads. `None` if there is
    /// no Java runtime for this computer.
    #[must_use]
    pub fn missing_bytes(&self, checker: Checker) -> Option<u64> {
        let java = self.download(JAVA)?;
        let program = self.download(checker.id())?;
        let java = if self.java().is_some() { 0 } else { java.size };
        let program = if self.program(checker).is_some() {
            0
        } else {
            program.size
        };
        Some(java + program)
    }

    pub async fn install(
        &self,
        client: &Client,
        checker: Checker,
        mut progress: impl FnMut(Progress),
    ) -> Result<(), ToolchainError> {
        let (Some(java), Some(program), Some(total)) = (
            self.download(JAVA),
            self.download(checker.id()),
            self.missing_bytes(checker),
        ) else {
            return Err(ToolchainError::NoJava);
        };
        fs::create_dir_all(&self.root).map_err(|error| io_error(&self.root, error))?;
        let work = self.temporary(".download-")?;
        let mut done = 0;
        if self.java().is_none() {
            let files = fetch(client, java, work.path(), total, done, &mut progress).await?;
            self.keep(&single_folder(&files), java)?;
            done += java.size;
        }
        if self.program(checker).is_none() {
            let files = fetch(client, program, work.path(), total, done, &mut progress).await?;
            let folder = match checker {
                Checker::EpubCheck => single_folder(&files),
                Checker::VeraPdf => self.set_up_vera_pdf(&single_folder(&files)).await?,
            };
            self.keep(&folder, program)?;
        }
        if self.is_installed(checker) {
            Ok(())
        } else {
            Err(ToolchainError::NoChecker(checker.name()))
        }
    }

    /// Removes the checker, and the Java runtime if no other checker needs it.
    pub fn remove(&self, checker: Checker) -> Result<(), ToolchainError> {
        self.remove_all(checker.id())?;
        let is_last = Checker::ALL
            .iter()
            .all(|checker| self.program(*checker).is_none());
        if is_last {
            self.remove_all(JAVA)?;
        }
        Ok(())
    }

    /// Checks a file against its standards. For an EPUB file, `standards` is
    /// empty.
    pub async fn check(
        &self,
        checker: Checker,
        file: &Path,
        standards: &[String],
    ) -> Result<FileCheck, ToolchainError> {
        let (Some(version), Some(program)) = (self.version(checker), self.program(checker)) else {
            return Err(ToolchainError::NoChecker(checker.name()));
        };
        let work = self.temporary(".check-")?;
        let name = match checker {
            Checker::VeraPdf => "file.pdf",
            Checker::EpubCheck => "file.epub",
        };
        let copy = work.path().join(name);
        fs::copy(file, &copy).map_err(|error| io_error(file, error))?;
        let mut command = self.java_command()?;
        command.arg("-jar").arg(self.relative(&program));
        match checker {
            Checker::VeraPdf => command.args(["--format", "json"]).arg(self.relative(&copy)),
            Checker::EpubCheck => command.arg(self.relative(&copy)).args(["--json", "-"]),
        };
        let output = output(command, checker, CHECK_LIMIT).await?;
        let text = String::from_utf8_lossy(&output.stdout);
        let check = match checker {
            Checker::VeraPdf => vera_pdf_check(&text, version, standards),
            Checker::EpubCheck => epub_check(&text, version),
        };
        check.ok_or_else(|| stopped(checker, &output))
    }

    async fn set_up_vera_pdf(&self, files: &Path) -> Result<PathBuf, ToolchainError> {
        let installer = find_file(files, "installer", ".jar")
            .ok_or(ToolchainError::NoChecker(Checker::VeraPdf.name()))?;
        let target = files.join("installed");
        let setup = files.join("setup.xml");
        let text = SETUP.replace("{folder}", &xml_text(&target.to_string_lossy()));
        fs::write(&setup, text).map_err(|error| io_error(&setup, error))?;
        let mut command = self.java_command()?;
        command
            .arg("-jar")
            .arg(self.relative(&installer))
            .arg(self.relative(&setup));
        let output = output(command, Checker::VeraPdf, SETUP_LIMIT).await?;
        let program = find_file(&target.join("bin"), "cli-", ".jar")
            .ok_or_else(|| stopped(Checker::VeraPdf, &output))?;
        let folder = files.join("program");
        fs::create_dir(&folder).map_err(|error| io_error(&folder, error))?;
        let kept = folder.join(VERA_PDF_FILE);
        fs::rename(&program, &kept).map_err(|error| io_error(&kept, error))?;
        Ok(folder)
    }

    fn download(&self, name: &str) -> Option<&Download> {
        self.downloads.iter().find(|download| download.name == name)
    }

    fn java(&self) -> Option<PathBuf> {
        let folder = self.root.join(self.download(JAVA)?.folder());
        let program = format!("java{}", std::env::consts::EXE_SUFFIX);
        JAVA_FOLDERS
            .iter()
            .map(|place| folder.join(place).join(&program))
            .find(|path| path.is_file())
    }

    fn program(&self, checker: Checker) -> Option<PathBuf> {
        self.program_place(checker).filter(|path| path.is_file())
    }

    fn program_place(&self, checker: Checker) -> Option<PathBuf> {
        let folder = self.root.join(self.download(checker.id())?.folder());
        Some(folder.join(checker.file()))
    }

    /// The folder of Java, and the files of the checkers.
    #[cfg(all(unix, any(test, feature = "testing")))]
    pub(crate) fn places(&self) -> Option<(PathBuf, Vec<PathBuf>)> {
        let java = self.root.join(self.download(JAVA)?.folder());
        let programs = Checker::ALL
            .into_iter()
            .map(|checker| self.program_place(checker))
            .collect::<Option<_>>()?;
        Some((java, programs))
    }

    fn temporary(&self, prefix: &str) -> Result<tempfile::TempDir, ToolchainError> {
        tempfile::Builder::new()
            .prefix(prefix)
            .tempdir_in(&self.root)
            .map_err(|error| io_error(&self.root, error))
    }

    /// Java can lose letters of a path in its arguments, because it reads them
    /// in the code page of the system. So the paths start at the folder of the
    /// checkers, and contain only ASCII letters.
    fn relative<'a>(&self, path: &'a Path) -> &'a Path {
        path.strip_prefix(&self.root).unwrap_or(path)
    }

    fn java_command(&self) -> Result<Command, ToolchainError> {
        let java = self.java().ok_or(ToolchainError::NoJava)?;
        let mut command = Command::new(java);
        command
            .current_dir(&self.root)
            .args([
                "-Djava.awt.headless=true",
                "-Duser.language=en",
                "-Duser.country=US",
                "-Duser.home=.",
            ])
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true);
        for name in [
            "JAVA_TOOL_OPTIONS",
            "_JAVA_OPTIONS",
            "JDK_JAVA_OPTIONS",
            "CLASSPATH",
        ] {
            command.env_remove(name);
        }
        #[cfg(target_os = "linux")]
        command.env("LC_ALL", "C.UTF-8");
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        Ok(command)
    }

    /// Puts a prepared folder in its place, and removes the older versions.
    fn keep(&self, folder: &Path, download: &Download) -> Result<(), ToolchainError> {
        let name = download.folder();
        let target = self.root.join(&name);
        self.remove_all(&download.name)?;
        fs::rename(folder, &target).map_err(|error| io_error(&target, error))
    }

    fn remove_all(&self, name: &str) -> Result<(), ToolchainError> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Ok(());
        };
        let prefix = format!("{name}-");
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                let path = entry.path();
                fs::remove_dir_all(&path).map_err(|error| io_error(&path, error))?;
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

async fn output(
    mut command: Command,
    checker: Checker,
    limit: Duration,
) -> Result<Output, ToolchainError> {
    let run = async {
        let mut tries = 0;
        loop {
            match command.output().await {
                // A program that starts at this moment can still hold the new file.
                Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy && tries < 20 => {
                    tries += 1;
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                result => return result,
            }
        }
    };
    match tokio::time::timeout(limit, run).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(error)) => Err(ToolchainError::CheckerStopped {
            checker: checker.name(),
            message: error.to_string(),
        }),
        Err(_) => Err(ToolchainError::CheckerTimedOut {
            checker: checker.name(),
            minutes: limit.as_secs() / 60,
        }),
    }
}

/// Does the work on this thread, for a program without its own runtime.
pub fn block_on<T>(work: impl Future<Output = T>) -> Result<T, ToolchainError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map(|runtime| runtime.block_on(work))
        .map_err(|error| ToolchainError::Interrupted(error.to_string()))
}

async fn fetch(
    client: &Client,
    download: &Download,
    work: &Path,
    total: u64,
    done: u64,
    progress: &mut impl FnMut(Progress),
) -> Result<PathBuf, ToolchainError> {
    let name = download.url.rsplit('/').next().unwrap_or(&download.name);
    let archive = work.join(name);
    client
        .download(&download.url, &archive, |step| {
            progress(Progress {
                received: done + step.received,
                total: Some(total),
            });
        })
        .await?;
    let files = work.join(&download.name);
    let (target, published, file) = (files.clone(), download.digest, name.to_owned());
    tokio::task::spawn_blocking(move || {
        let actual = Digest::of_file(&archive).map_err(|error| io_error(&archive, error))?;
        if actual != published {
            return Err(ToolchainError::DigestMismatch {
                file,
                published: published.to_hex(),
                actual: actual.to_hex(),
            });
        }
        unpack_without_links(&archive, &target)?;
        fs::remove_file(&archive).map_err(|error| io_error(&archive, error))
    })
    .await
    .map_err(|error| ToolchainError::Interrupted(error.to_string()))??;
    Ok(files)
}

/// An archive usually has one folder that contains all its files.
fn single_folder(files: &Path) -> PathBuf {
    let mut entries = fs::read_dir(files).into_iter().flatten().flatten();
    match (entries.next(), entries.next()) {
        (Some(entry), None) if entry.path().is_dir() => entry.path(),
        _ => files.to_owned(),
    }
}

fn find_file(folder: &Path, part: &str, end: &str) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains(part) && name.ends_with(end))
        })
}

fn xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn stopped(checker: Checker, output: &Output) -> ToolchainError {
    let errors = String::from_utf8_lossy(&output.stderr);
    let last = errors.lines().rfind(|line| !line.trim().is_empty());
    ToolchainError::CheckerStopped {
        checker: checker.name(),
        message: last.map_or_else(|| output.status.to_string(), |line| line.trim().to_owned()),
    }
}

fn io_error(path: &Path, source: io::Error) -> ToolchainError {
    ToolchainError::Io {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::run;

    fn profile(format: ExportFormat, standards: &[&str]) -> ExportProfile {
        ExportProfile {
            standards: standards.iter().map(|name| (*name).to_owned()).collect(),
            ..ExportProfile::named("print", format)
        }
    }

    #[test]
    fn only_files_with_a_reference_program_have_a_checker() {
        for (format, standards, checker) in [
            (ExportFormat::Epub, &[][..], Some(Checker::EpubCheck)),
            (ExportFormat::Pdf, &["1.7", "a-2b"], Some(Checker::VeraPdf)),
            (ExportFormat::Pdf, &["ua-1"], Some(Checker::VeraPdf)),
            (ExportFormat::Pdf, &["x-4"], None),
            (ExportFormat::Pdf, &[], None),
            (ExportFormat::Png, &[], None),
        ] {
            assert_eq!(Checker::of(&profile(format, standards)), checker);
        }
    }

    #[test]
    fn the_included_list_has_the_checkers_for_each_supported_computer() {
        let downloads = parse_list(LIST).unwrap();
        assert!(
            downloads
                .iter()
                .all(|file| file.url.starts_with("https://"))
        );
        for (os, arch) in [
            ("linux", "x86_64"),
            ("linux", "aarch64"),
            ("macos", "x86_64"),
            ("macos", "aarch64"),
            ("windows", "x86_64"),
            ("windows", "aarch64"),
        ] {
            let checkers = Checkers::with("none", downloads.clone(), Platform::new(os, arch));
            for checker in Checker::ALL {
                assert!(
                    checkers.missing_bytes(checker) > Some(60_000_000),
                    "{os} {arch}"
                );
                assert!(checkers.version(checker).is_some());
                assert!(!checkers.is_installed(checker));
            }
        }
    }

    #[test]
    fn a_damaged_line_of_the_list_gives_its_number() {
        for text in [
            "# list\njava 21 | all | 5 | abc | https://a",
            "\njava | all",
            "\n21",
        ] {
            assert!(
                matches!(parse_list(text), Err(ToolchainError::InvalidCheckerList(2))),
                "{text}"
            );
        }
    }

    #[test]
    fn a_computer_without_java_cannot_get_a_checker() {
        let folder = tempfile::tempdir().unwrap();
        let platform = Platform::new("freebsd", "x86_64");
        let checkers = Checkers::with(folder.path(), parse_list(LIST).unwrap(), platform);
        let client = Client::new("Presswork tests").unwrap();

        let installed = run(checkers.install(&client, Checker::VeraPdf, |_| {}));

        assert_eq!(checkers.missing_bytes(Checker::VeraPdf), None);
        assert!(matches!(installed, Err(ToolchainError::NoJava)));
    }

    #[test]
    fn a_checker_that_is_not_installed_does_not_check() {
        let folder = tempfile::tempdir().unwrap();
        let checkers = Checkers::new(folder.path()).unwrap();

        let check = run(checkers.check(Checker::EpubCheck, Path::new("book.epub"), &[]));

        assert!(matches!(check, Err(ToolchainError::NoChecker("EPUBCheck"))));
    }

    #[test]
    #[ignore = "downloads the real checkers"]
    fn the_real_checkers_install_and_check() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("Prüfung");
        let checkers = Checkers::new(&root).unwrap();
        let client = Client::new("Presswork tests").unwrap();
        for checker in Checker::ALL {
            run(checkers.install(&client, checker, |_| {})).unwrap();
        }
        let file = folder.path().join("Bücher.pdf");
        fs::write(&file, "This is not a PDF file.").unwrap();

        let pdf = run(checkers.check(Checker::VeraPdf, &file, &["a-2b".to_owned()])).unwrap();
        let epub = run(checkers.check(Checker::EpubCheck, &file, &[])).unwrap();

        assert_eq!(pdf.missing, ["a-2b"]);
        assert_eq!(pdf.findings.len(), 1, "{pdf:?}");
        assert!(!epub.agrees(), "{epub:?}");
    }

    #[cfg(unix)]
    mod with_fake_java {
        use std::fmt::Write as _;
        use std::sync::Mutex;

        use sha2::{Digest as _, Sha256};
        use tar::EntryType::Regular;

        use super::*;
        use crate::testing::{Route, serve, tar_gz_bytes, zip_file};

        const FAKE_JAVA: &str = r#"#!/bin/sh
for last; do :; done
case "$*" in
  *setup.xml*)
    folder=$(sed -n 's:.*<installpath>\(.*\)</installpath>.*:\1:p' "$last")
    mkdir -p "$folder/bin"
    echo program > "$folder/bin/cli-9.jar" ;;
  *--json*)
    echo "SEVERE: no memory" >&2
    exit 1 ;;
  *)
    cat "$last" ;;
esac
"#;

        fn download(base: &str, name: &str, body: &[u8]) -> Download {
            let hex = Sha256::digest(body)
                .iter()
                .fold(String::new(), |mut hex, byte| {
                    let _ = write!(hex, "{byte:02x}");
                    hex
                });
            let end = if name == JAVA { "tar.gz" } else { "zip" };
            Download {
                name: name.to_owned(),
                version: "9".to_owned(),
                platform: None,
                size: body.len() as u64,
                digest: Digest::from_hex(&hex).unwrap(),
                url: format!("{base}/{name}.{end}"),
            }
        }

        fn checkers(root: &Path) -> Checkers {
            let folder = tempfile::tempdir().unwrap();
            let java = tar_gz_bytes(&[
                ("jre/bin/java", Regular, FAKE_JAVA.as_bytes()),
                ("jre/legal/link", tar::EntryType::Symlink, b""),
            ]);
            let zip = |file: &str| fs::read(zip_file(folder.path(), &[(file, b"jar")])).unwrap();
            let bodies = [
                ("java", java),
                ("verapdf", zip("verapdf/verapdf-installer-9.jar")),
                ("epubcheck", zip("epubcheck-9/epubcheck.jar")),
            ];
            let mut downloads = Vec::new();
            serve(|base| {
                downloads = bodies
                    .iter()
                    .map(|(name, body)| download(base, name, body))
                    .collect();
                let files = downloads.iter().zip(&bodies);
                files
                    .map(|(file, (_, body))| {
                        Route::new(file.url.trim_start_matches(base), body.clone())
                    })
                    .collect()
            });
            Checkers::with(root, downloads, Platform::current())
        }

        fn client() -> Client {
            Client::new("Presswork tests").unwrap()
        }

        #[test]
        fn the_first_checker_brings_java_and_the_second_one_uses_it() {
            let root = tempfile::tempdir().unwrap();
            let checkers = checkers(root.path());
            let all = checkers.missing_bytes(Checker::VeraPdf).unwrap();
            let steps = Mutex::new(Vec::new());

            run(checkers.install(&client(), Checker::VeraPdf, |step| {
                steps.lock().unwrap().push(step);
            }))
            .unwrap();

            let last = steps.into_inner().unwrap().pop().unwrap();
            assert_eq!((last.received, last.total), (all, Some(all)));
            assert!(checkers.is_installed(Checker::VeraPdf));
            assert!(!checkers.is_installed(Checker::EpubCheck));
            let epub_check = checkers.download("epubcheck").unwrap().size;
            assert_eq!(checkers.missing_bytes(Checker::EpubCheck), Some(epub_check));
            run(checkers.install(&client(), Checker::EpubCheck, |_| {})).unwrap();
            assert_eq!(checkers.missing_bytes(Checker::EpubCheck), Some(0));
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 3);
        }

        #[test]
        fn a_newer_version_replaces_the_older_one() {
            let root = tempfile::tempdir().unwrap();
            fs::create_dir(root.path().join("epubcheck-8")).unwrap();
            let checkers = checkers(root.path());

            run(checkers.install(&client(), Checker::EpubCheck, |_| {})).unwrap();

            assert!(!root.path().join("epubcheck-8").exists());
            assert!(root.path().join("epubcheck-9").exists());
        }

        #[test]
        fn a_check_gives_the_report_of_the_checker() {
            let root = tempfile::tempdir().unwrap();
            let checkers = checkers(root.path());
            run(checkers.install(&client(), Checker::VeraPdf, |_| {})).unwrap();
            let file = root.path().join("book.pdf");
            fs::write(
                &file,
                r#"{"report":{"jobs":[{"validationResult":[
                    {"profileName":"PDF/A-2b validation profile","details":{"ruleSummaries":[]}}]}]}}"#,
            )
            .unwrap();

            let check = run(checkers.check(Checker::VeraPdf, &file, &["a-2b".to_owned()]));

            let check = check.unwrap();
            assert!(check.agrees());
            assert_eq!(check.standards, ["a-2b"]);
            assert_eq!(check.version, "9");
        }

        #[test]
        fn a_checker_that_stops_gives_its_last_words() {
            let root = tempfile::tempdir().unwrap();
            let checkers = checkers(root.path());
            run(checkers.install(&client(), Checker::EpubCheck, |_| {})).unwrap();
            let file = root.path().join("book.epub");
            fs::write(&file, "EPUB").unwrap();

            let check = run(checkers.check(Checker::EpubCheck, &file, &[]));

            assert_eq!(
                check.unwrap_err().to_string(),
                "EPUBCheck stopped: SEVERE: no memory"
            );
        }

        #[test]
        fn java_goes_with_the_last_checker() {
            let root = tempfile::tempdir().unwrap();
            let checkers = checkers(root.path());
            for checker in Checker::ALL {
                run(checkers.install(&client(), checker, |_| {})).unwrap();
            }

            checkers.remove(Checker::VeraPdf).unwrap();
            assert!(checkers.is_installed(Checker::EpubCheck));
            checkers.remove(Checker::EpubCheck).unwrap();

            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
        }

        #[test]
        fn a_changed_download_does_not_install() {
            let root = tempfile::tempdir().unwrap();
            let mut checkers = checkers(root.path());
            checkers.downloads[0].digest = checkers.downloads[1].digest;

            let installed = run(checkers.install(&client(), Checker::VeraPdf, |_| {}));

            assert!(matches!(
                installed,
                Err(ToolchainError::DigestMismatch { file, .. }) if file == "java.tar.gz"
            ));
            assert!(!checkers.is_installed(Checker::VeraPdf));
        }
    }
}
