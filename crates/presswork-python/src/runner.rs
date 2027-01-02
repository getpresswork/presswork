use std::collections::VecDeque;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;
use std::time::Duration;

use presswork_sandbox::{Access, Sandbox, SandboxError, stop_group};
use presswork_typst::Downloader;
use serde::Deserialize;
use tokio::io::{AsyncBufRead, AsyncBufReadExt as _, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::time::timeout;
use tokio::try_join;

use crate::cover::{self, Book, Report};
use crate::finding::{Finding, LineValue, MeasuredPage};
use crate::place::Place;
use crate::setup::{has_packages, has_pytest, write_files, write_project};
use crate::{packages, plugin, records};

const PYTEST: &str = "pytest==9.2.0";
/// The project cannot change how uv installs its packages, and it cannot run a program
/// during the installation. So uv does not build a package.
const LIMITS: [&str; 2] = ["--no-config", "--no-build"];
/// The packages of the cover library, with the versions of its tests.
const COVER_PACKAGES: [&str; 7] = [
    "fonttools==4.63.0",
    "numpy==2.5.1",
    "pillow==12.3.0",
    "pymupdf==1.28.2",
    "reportlab==5.0.0",
    "uharfbuzz==0.56.1",
    "zxing-cpp==3.1.1",
];
/// The date in the files of a cover. It is the same on each day, so the files are the same.
const COVER_DATE: &str = "946684800";
/// A cover that needs more time does not end.
const LONGEST_COVER: Duration = Duration::from_mins(10);
const RECORDS: &str = "records";
const KEPT_LINES: usize = 30;
/// The output has the name of each test, and also what the tests print that pass.
const OUTPUT: [&str; 3] = ["--verbose", "-rP", "--color=no"];
const OUTPUT_COLUMNS: &str = "100";
const LONGEST_LINE: usize = 4 * 1024 * 1024;
const LONGEST_MESSAGE: usize = 64 * 1024;
/// A person does not read a longer line, and the window would need too long for it.
const LONGEST_PRINTED: usize = 2_000;
/// A test that needs more time does not end.
const LONGEST_TEST: Duration = Duration::from_mins(10);
/// When a program is at its end, its last lines are already in the pipe.
const LAST_LINES: Duration = Duration::from_secs(2);
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, thiserror::Error)]
pub enum TestError {
    #[error("cannot write the files of the tests: {0}")]
    Write(#[source] io::Error),
    #[error("cannot start {program}: {source}")]
    Start {
        program: &'static str,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Sandbox(#[from] SandboxError),
    #[error("a test did not end in {0} minutes, so Presswork stopped the tests")]
    TooLong(u64),
    /// The last words of a program that stopped with an error.
    #[error("{0}")]
    Stopped(String),
}

/// What pytest reports during the tests.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Event {
    Collected {
        tests: Vec<Test>,
    },
    /// A file with tests that Python cannot read.
    Problem {
        id: String,
        message: String,
        /// The file of the project with the error. It can be a different file.
        file: Option<PathBuf>,
        line: Option<usize>,
    },
    Started {
        id: String,
    },
    Finished {
        id: String,
        outcome: Outcome,
        seconds: f64,
        message: String,
        /// The line of the test that stopped it.
        line: Option<usize>,
        /// Whether a measurement is not the saved one. `record` saves the new one.
        #[serde(default)]
        differs: bool,
        /// What the test measured, if it compares the pages with a value.
        finding: Option<Box<Finding>>,
        page: Option<Box<MeasuredPage>>,
        #[serde(default)]
        values: Vec<LineValue>,
    },
    End {
        status: i32,
        seconds: f64,
    },
}

impl Event {
    /// The tests write the events, so a path can be wrong, and a message can be too long
    /// for the window.
    fn checked(mut self) -> Self {
        match &mut self {
            Self::Collected { tests } => tests.retain(|test| records::is_inside(&test.file)),
            Self::Problem {
                id, message, file, ..
            } => {
                if !records::is_inside(Path::new(id)) {
                    id.clear();
                }
                *file = file.take().filter(|file| records::is_inside(file));
                shorten(message);
            }
            Self::Finished { message, page, .. } => {
                shorten(message);
                *page = page.take().filter(|page| page.is_usable());
            }
            Self::Started { .. } | Self::End { .. } => {}
        }
        self
    }
}

fn shorten(message: &mut String) {
    message.truncate(message.floor_char_boundary(LONGEST_MESSAGE));
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Test {
    /// The name of the test for pytest, for example `tests/test_book.py::test_pages`.
    pub id: String,
    pub file: PathBuf,
    /// The first line is 1.
    pub line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Passed,
    Failed,
    Skipped,
}

/// Runs the tests of a project with its own Python, in a sandbox.
#[derive(Debug, Clone)]
pub struct Runner {
    /// The path of uv.
    pub uv: PathBuf,
    /// A folder of the application for the Python package with the test functions, and
    /// for the installed packages of each project.
    pub folder: PathBuf,
    /// The command that starts the program that typesets the documents of the tests.
    pub engine: Vec<String>,
    /// The command that starts a program in the sandbox.
    pub launcher: Vec<String>,
    /// The folders with the Typst packages, in the sequence of the search.
    pub packages: Vec<PathBuf>,
    /// Gets the Typst packages of the project before the tests.
    pub downloader: Option<Arc<dyn Downloader>>,
}

/// The tests of a project, ready for the start.
#[derive(Debug)]
pub struct Tests {
    /// Starts pytest in the sandbox. It takes more options of pytest.
    pub command: std::process::Command,
    /// The only folder that the tests can change. It goes after the tests.
    home: tempfile::TempDir,
    root: PathBuf,
}

impl Tests {
    /// Copies the measurements that the tests saved into the project.
    pub fn keep_records(&self) -> Result<(), TestError> {
        keep_records(self.home.path(), &self.root)
    }
}

fn keep_records(home: &Path, root: &Path) -> Result<(), TestError> {
    records::keep(&home.join(RECORDS), root).map_err(TestError::Write)
}

impl Runner {
    /// Writes the files that a project needs for its tests, and adds pytest to its
    /// packages. Gives the new files. `note` gets the messages of uv.
    pub async fn set_up(
        &self,
        root: &Path,
        note: impl FnMut(&str),
    ) -> Result<Vec<PathBuf>, TestError> {
        let written = write_files(root).map_err(TestError::Write)?;
        if !has_pytest(root) {
            let add = ["add", "--dev", "--no-sync", PYTEST];
            self.run_uv(root, &add, note).await?;
        }
        Ok(written)
    }

    /// Writes the folder of a new cover, and adds the packages of the cover library to the
    /// packages of the project. Gives the new files. `note` gets the messages of uv.
    pub async fn set_up_cover(
        &self,
        root: &Path,
        note: impl FnMut(&str),
    ) -> Result<Vec<PathBuf>, TestError> {
        let written = cover::write_cover(root).map_err(TestError::Write)?;
        self.add_cover_packages(root, note).await?;
        Ok(written)
    }

    async fn add_cover_packages(
        &self,
        root: &Path,
        note: impl FnMut(&str),
    ) -> Result<(), TestError> {
        write_project(root).map_err(TestError::Write)?;
        let names = COVER_PACKAGES.map(|package| package.split("==").next().unwrap_or(package));
        if has_packages(root, &names) {
            return Ok(());
        }
        let mut add = vec!["add", "--dev", "--no-sync"];
        add.extend(COVER_PACKAGES);
        self.run_uv(root, &add, note).await
    }

    /// Runs the script of the cover in the sandbox. The script can change only the folder
    /// with the files for the printer. Gives what the checks of the cover library found.
    /// `output` gets each line that the script prints.
    pub async fn cover(
        &self,
        root: &Path,
        book: &Book,
        mut note: impl FnMut(&str),
        output: impl Fn(&str),
    ) -> Result<Report, TestError> {
        let root = dunce::canonicalize(root).map_err(TestError::Write)?;
        self.add_cover_packages(&root, &mut note).await?;
        cover::write_facts(&root, book).map_err(TestError::Write)?;
        let search = plugin::write(&self.folder).map_err(TestError::Write)?;
        let place = self.install(&root, note).await?;
        let home = tempfile::Builder::new()
            .prefix("presswork-cover-")
            .tempdir()
            .map_err(TestError::Write)?;
        let out = root.join(cover::OUT);
        std::fs::create_dir_all(&out).map_err(TestError::Write)?;
        let mut access = self.access(&root, &place, &search, home.path())?;
        access.write.push(out);
        let mut command = Sandbox::new(&self.launcher).command(&access, &place.python())?;
        command
            .args(["-m", "presswork.cover", cover::SCRIPT])
            .current_dir(&root)
            .env("PYTHONPATH", search)
            .env("PYTHONUTF8", "1")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("PYTHONUNBUFFERED", "1")
            .env("PYTHONHASHSEED", "0")
            .env("SOURCE_DATE_EPOCH", COVER_DATE)
            .env("PRESSWORK_COVER_EVENTS", "1");
        let mut report = None;
        let print = |line: &str| output(&line[..line.floor_char_boundary(LONGEST_PRINTED)]);
        let events = |line: &str| {
            let Ok(event) = serde_json::from_str::<CoverEvent>(line) else {
                print(line);
                return true;
            };
            report = Some(event.cover);
            false
        };
        let longest = Some(LONGEST_COVER);
        let done = follow("Python", command.into(), longest, print, events).await?;
        if done.status.success() {
            return Ok(report.unwrap_or_default());
        }
        Err(TestError::Stopped(done.words()))
    }

    /// Installs the packages that the project file names. The code of the project is not
    /// one of them.
    async fn install(&self, root: &Path, note: impl FnMut(&str)) -> Result<Place, TestError> {
        let place = Place::new(&self.folder, root);
        place.create(root).map_err(TestError::Write)?;
        let mut sync = vec!["sync", "--no-install-workspace"];
        // Only the first installation takes long enough for messages.
        if place.python().is_file() {
            sync.push("--quiet");
        }
        self.run_uv(root, &sync, note).await?;
        Ok(place)
    }

    /// Installs what the tests need, and gives the command that starts them.
    pub async fn tests(&self, root: &Path, note: impl FnMut(&str)) -> Result<Tests, TestError> {
        let root = dunce::canonicalize(root).map_err(TestError::Write)?;
        let search = plugin::write(&self.folder).map_err(TestError::Write)?;
        let place = self.install(&root, note).await?;
        self.download_packages(&root).await;
        let home = tempfile::Builder::new()
            .prefix("presswork-tests-")
            .tempdir()
            .map_err(TestError::Write)?;
        let access = self.access(&root, &place, &search, home.path())?;
        let mut command = Sandbox::new(&self.launcher).command(&access, &place.python())?;
        let mut cache = OsString::from("cache_dir=");
        cache.push(place.cache());
        command
            .args(["-m", "pytest", "-p", "presswork.plugin", "-o"])
            .arg(cache)
            .current_dir(&root)
            .env("PYTHONPATH", search)
            .env("PYTHONUTF8", "1")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("PRESSWORK_RECORDS", access.home.join(RECORDS))
            .env("PRESSWORK_ENGINE", self.engine()?);
        Ok(Tests {
            command,
            home,
            root,
        })
    }

    fn access(
        &self,
        root: &Path,
        place: &Place,
        search: &Path,
        home: &Path,
    ) -> Result<Access, TestError> {
        let mut read = vec![
            root.to_path_buf(),
            place.environment(),
            search.to_path_buf(),
        ];
        read.extend(place.installation());
        read.extend(self.packages.iter().cloned());
        read.extend(self.engine.first().map(PathBuf::from));
        Ok(Access {
            read,
            write: vec![place.cache()],
            home: dunce::canonicalize(home).map_err(TestError::Write)?,
        })
    }

    /// The command of the engine, with the folders of the Typst packages. The engine runs
    /// in the sandbox too, where the person has no home folder.
    fn engine(&self) -> Result<OsString, TestError> {
        let folders = self
            .packages
            .iter()
            .map(|folder| folder.to_string_lossy().into_owned());
        let command: Vec<String> = self.engine.iter().cloned().chain(folders).collect();
        serde_json::to_string(&command)
            .map(OsString::from)
            .map_err(|error| TestError::Write(error.into()))
    }

    async fn download_packages(&self, root: &Path) {
        let Some(downloader) = self.downloader.clone() else {
            return;
        };
        let (root, installed) = (root.to_path_buf(), self.packages.clone());
        let work = move || packages::download(&root, &installed, downloader.as_ref());
        if let Err(error) = tokio::task::spawn_blocking(work).await {
            tracing::warn!(%error, "The packages of the tests were not downloaded");
        }
    }

    /// Runs the tests with these names, or all tests. With `record`, the measurements
    /// become the correct ones. `output` gets each line that pytest and the tests print.
    pub async fn run(
        &self,
        root: &Path,
        names: &[String],
        record: bool,
        note: impl FnMut(&str),
        output: impl Fn(&str),
        mut event: impl FnMut(Event),
    ) -> Result<(), TestError> {
        let Tests {
            mut command,
            home,
            root,
        } = self.tests(root, note).await?;
        command
            .args(OUTPUT)
            .args(record.then_some("--record"))
            .args(names)
            .env("PRESSWORK_TEST_EVENTS", "1")
            .env("PYTHONUNBUFFERED", "1")
            .env("COLUMNS", OUTPUT_COLUMNS);
        let mut is_complete = false;
        let print = |line: &str| {
            let line = &line[..line.floor_char_boundary(LONGEST_PRINTED)];
            output(line);
        };
        let events = |line: &str| {
            let Ok(found) = serde_json::from_str::<Event>(line) else {
                print(line);
                return true;
            };
            is_complete |= matches!(found, Event::End { .. });
            event(found.checked());
            false
        };
        let done = follow("Python", command.into(), Some(LONGEST_TEST), print, events).await?;
        if record {
            keep_records(home.path(), &root)?;
        }
        if is_complete {
            return Ok(());
        }
        Err(TestError::Stopped(done.words()))
    }

    async fn run_uv(
        &self,
        root: &Path,
        arguments: &[&str],
        mut note: impl FnMut(&str),
    ) -> Result<(), TestError> {
        let mut command = Command::new(&self.uv);
        command
            .args(arguments)
            .args(LIMITS)
            .current_dir(root)
            .env("UV_NO_PROGRESS", "1")
            .env("UV_PYTHON_PREFERENCE", "only-managed")
            .env(
                "UV_PROJECT_ENVIRONMENT",
                Place::new(&self.folder, root).environment(),
            )
            .env_remove("VIRTUAL_ENV");
        // A linked file has the permissions of the cache of uv, and the sandbox of Windows
        // needs the permissions of the folder.
        #[cfg(windows)]
        command.env("UV_LINK_MODE", "copy");
        let note = |line: &str| {
            note(line);
            true
        };
        let done = follow("uv", command, None, |_| {}, note).await?;
        if done.status.success() {
            return Ok(());
        }
        Err(TestError::Stopped(done.words()))
    }
}

/// The line with which the cover library gives its report.
#[derive(Deserialize)]
struct CoverEvent {
    cover: Report,
}

struct Done {
    status: ExitStatus,
    last: VecDeque<String>,
}

impl Done {
    fn words(self) -> String {
        if self.last.is_empty() {
            return self.status.to_string();
        }
        Vec::from(self.last).join("\n")
    }
}

/// Stops a program and all programs that it started, also if the work ends early.
struct Group(Option<u32>);

impl Drop for Group {
    fn drop(&mut self) {
        if let Some(id) = self.0 {
            stop_group(id);
        }
    }
}

/// Runs a program and reads its output line by line. `print` gets the usual output, and
/// `keep` the error output. `keep` returns `true` if a line is a message for a person. If the
/// future ends early, the program stops. It also stops if there is no line in the error
/// output for the longest time.
async fn follow(
    program: &'static str,
    mut command: Command,
    longest: Option<Duration>,
    mut print: impl FnMut(&str),
    mut keep: impl FnMut(&str) -> bool,
) -> Result<Done, TestError> {
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    #[cfg(unix)]
    command.process_group(0);
    let start_error = |source| TestError::Start { program, source };
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(start_error)?;
    let group = Group(child.id());
    let mut last = VecDeque::new();
    let mut line = |line: &str| {
        if !keep(line) || line.trim().is_empty() {
            return;
        }
        if last.len() == KEPT_LINES {
            last.pop_front();
        }
        last.push_back(line.to_owned());
    };
    let mut output = Lines::new(child.stdout.take());
    let mut errors = Lines::new(child.stderr.take());
    let status = tokio::select! {
        read = async { try_join!(output.read(None, &mut print), errors.read(longest, &mut line)) } => {
            read?;
            child.wait().await
        }
        status = child.wait() => status,
    };
    drop(group);
    // A program that it left behind can be out of the group, and it can keep the output
    // open. The tests are complete, so this is not an error.
    let rest = async { try_join!(output.read(None, &mut print), errors.read(None, &mut line)) };
    if let Ok(read) = timeout(LAST_LINES, rest).await {
        read?;
    }
    let status = status.map_err(start_error)?;
    Ok(Done { status, last })
}

/// The lines of an output. It keeps the start of a line if the reading stops before the
/// end of the line.
struct Lines<R> {
    input: Option<BufReader<R>>,
    start: Vec<u8>,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    fn new(input: Option<R>) -> Self {
        Self {
            input: input.map(BufReader::new),
            start: Vec::new(),
        }
    }

    async fn read(
        &mut self,
        longest: Option<Duration>,
        line: &mut impl FnMut(&str),
    ) -> Result<(), TestError> {
        match &mut self.input {
            Some(input) => read_lines(input, &mut self.start, longest, line).await,
            None => Ok(()),
        }
    }
}

async fn read_lines(
    input: &mut (impl AsyncBufRead + Unpin),
    bytes: &mut Vec<u8>,
    longest: Option<Duration>,
    line: &mut impl FnMut(&str),
) -> Result<(), TestError> {
    let failed = |source| TestError::Start {
        program: "Python",
        source,
    };
    loop {
        let part = match longest {
            None => input.fill_buf().await,
            Some(longest) => timeout(longest, input.fill_buf())
                .await
                .map_err(|_| TestError::TooLong(longest.as_secs() / 60))?,
        };
        let part = part.map_err(failed)?;
        let end = part.iter().position(|byte| *byte == b'\n');
        let used = end.map_or(part.len(), |end| end + 1);
        bytes.extend_from_slice(&part[..used]);
        input.consume(used);
        if bytes.len() > LONGEST_LINE {
            return Err(failed(io::Error::other("a line of the output is too long")));
        }
        if end.is_none() && used > 0 {
            continue;
        }
        if !bytes.is_empty() {
            line(String::from_utf8_lossy(bytes).trim_end());
            bytes.clear();
        }
        if used == 0 {
            return Ok(());
        }
    }
}

#[cfg(unix)]
#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    use presswork_toolchain::block_on;

    use super::*;

    const UV: &str = r#"#!/bin/sh
echo "$*" >> uv.txt
echo "Resolved 7 packages" >&2
mkdir -p "$UV_PROJECT_ENVIRONMENT/bin"
cp python.txt "$UV_PROJECT_ENVIRONMENT/bin/python"
chmod +x "$UV_PROJECT_ENVIRONMENT/bin/python"
"#;
    /// Starts the program without limits. `presswork-sandbox` has the tests of these.
    const LAUNCHER: &str = r#"#!/bin/sh
while [ "$1" != start ]; do shift; done
shift
exec "$@"
"#;

    fn program(path: &Path, text: &str) {
        fs::write(path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A project and a uv that installs this program as its Python.
    fn project(python: &str) -> (tempfile::TempDir, Runner) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("python.txt"), python).unwrap();
        program(&folder.path().join("uv"), UV);
        program(&folder.path().join("launcher"), LAUNCHER);
        let runner = Runner {
            uv: folder.path().join("uv"),
            folder: folder.path().join("python"),
            engine: vec!["/presswork".to_owned(), "engine".to_owned()],
            launcher: vec![folder.path().join("launcher").display().to_string()],
            packages: vec![folder.path().join("typst-packages")],
            downloader: None,
        };
        (folder, runner)
    }

    fn run(python: &str, tests: &[&str], record: bool) -> (Result<(), TestError>, Vec<Event>) {
        let (folder, runner) = project(python);
        let tests: Vec<String> = tests.iter().map(|test| (*test).to_owned()).collect();
        let mut events = Vec::new();
        let done = block_on(runner.run(
            folder.path(),
            &tests,
            record,
            |_| {},
            |_| {},
            |event| {
                events.push(event);
            },
        ));
        (done.unwrap(), events)
    }

    #[test]
    fn the_lines_that_the_tests_print_arrive_without_the_events() {
        let python = r#"#!/bin/sh
echo "t.py::test_a PASSED"
echo '{"event":"end","status":0,"seconds":0.7}' >&2
echo "a warning of a library" >&2
head -c 5000 /dev/zero | tr '\0' x
"#;
        let (folder, runner) = project(python);
        let lines = RefCell::new(Vec::new());

        let print = |line: &str| lines.borrow_mut().push(line.to_owned());
        let done = block_on(runner.run(folder.path(), &[], false, |_| {}, print, |_| {}));

        done.unwrap().unwrap();
        let mut lines = lines.into_inner();
        lines.sort();
        let long = "x".repeat(LONGEST_PRINTED);
        assert_eq!(
            lines,
            ["a warning of a library", "t.py::test_a PASSED", &long]
        );
    }

    const BOOK_FACTS: &str = r#""title": "Candle Making""#;

    fn book() -> Book {
        Book {
            title: "Candle Making".to_owned(),
            author: "Ann Lee".to_owned(),
            publisher: String::new(),
            isbn: String::new(),
            trim: (396.0, 612.0),
            pages: 212,
        }
    }

    #[test]
    fn the_cover_is_built_with_the_facts_of_the_book_and_a_fixed_date() {
        let python = r#"#!/bin/sh
echo "$* $SOURCE_DATE_EPOCH $PYTHONHASHSEED"
grep -c Candle cover/book.json
echo pdf > cover/out/cover.pdf
echo '{"cover":{"facts":{"sheet":"853.92 x 630.00 pt"},"problems":["Too much ink."]}}' >&2
"#;
        let (folder, runner) = project(python);
        let lines = RefCell::new(Vec::new());
        let print = |line: &str| lines.borrow_mut().push(line.to_owned());
        block_on(runner.set_up_cover(folder.path(), |_| {}))
            .unwrap()
            .unwrap();

        let report = block_on(runner.cover(folder.path(), &book(), |_| {}, print))
            .unwrap()
            .unwrap();

        assert_eq!(report.problems, ["Too much ink."]);
        assert_eq!(report.facts["sheet"], "853.92 x 630.00 pt");
        let expected = format!("-m presswork.cover cover/cover.py {COVER_DATE} 0");
        assert_eq!(lines.into_inner(), [expected.as_str(), "1"]);
        let facts = fs::read_to_string(folder.path().join("cover/book.json")).unwrap();
        assert!(facts.contains(BOOK_FACTS), "{facts}");
        assert!(folder.path().join("cover/out/cover.pdf").is_file());
    }

    #[test]
    fn the_packages_of_the_cover_library_are_added_one_time() {
        let (folder, runner) = project("#!/bin/sh\n");

        for _ in 0..2 {
            block_on(runner.set_up_cover(folder.path(), |_| {}))
                .unwrap()
                .unwrap();
            // The test program is not uv, so it does not change the project file.
            let packages = COVER_PACKAGES.map(|package| format!("\"{package}\""));
            let text = format!("[dependency-groups]\ndev = [{}]\n", packages.join(", "));
            fs::write(folder.path().join("pyproject.toml"), text).unwrap();
        }

        let calls = fs::read_to_string(folder.path().join("uv.txt")).unwrap();
        let (packages, limits) = (COVER_PACKAGES.join(" "), LIMITS.join(" "));
        assert_eq!(calls, format!("add --dev --no-sync {packages} {limits}\n"));
    }

    #[test]
    fn a_script_that_fails_gives_its_last_lines() {
        let python = "#!/bin/sh\necho 'BookError: the pages are not there' >&2\nexit 1\n";
        let (folder, runner) = project(python);

        let done = block_on(runner.cover(folder.path(), &book(), |_| {}, |_| {})).unwrap();

        let Err(TestError::Stopped(words)) = done else {
            panic!("{done:?}");
        };
        assert_eq!(words, "BookError: the pages are not there");
    }

    #[test]
    fn the_packages_are_the_ones_of_the_tests_of_the_library() {
        let project = include_str!("../python/pyproject.toml");
        let group = project.split("\ncover = [").nth(1).unwrap();
        let group = group.split(']').next().unwrap();
        let tested: Vec<&str> = group.split('"').skip(1).step_by(2).collect();

        assert_eq!(tested, COVER_PACKAGES);
    }

    #[test]
    fn the_setup_adds_pytest_only_one_time() {
        let (folder, runner) = project("");
        fs::write(folder.path().join("presswork.toml"), "").unwrap();
        let mut notes = Vec::new();

        let written = block_on(runner.set_up(folder.path(), |note| notes.push(note.to_owned())));

        assert_eq!(written.unwrap().unwrap().len(), 2);
        assert_eq!(notes, ["Resolved 7 packages"]);
        let with_pytest = "[dependency-groups]\ndev = [\"pytest\"]\n";
        fs::write(folder.path().join("pyproject.toml"), with_pytest).unwrap();
        block_on(runner.set_up(folder.path(), |_| {}))
            .unwrap()
            .unwrap();
        let calls = fs::read_to_string(folder.path().join("uv.txt")).unwrap();
        let limits = LIMITS.join(" ");
        assert_eq!(calls, format!("add --dev --no-sync {PYTEST} {limits}\n"));
    }

    #[test]
    fn uv_installs_the_packages_outside_the_project_and_builds_none() {
        let (folder, runner) = project("#!/bin/sh\n");

        for _ in 0..2 {
            block_on(runner.tests(folder.path(), |_| {}))
                .unwrap()
                .unwrap();
        }

        let calls = fs::read_to_string(folder.path().join("uv.txt")).unwrap();
        let limits = LIMITS.join(" ");
        assert_eq!(
            calls,
            format!(
                "sync --no-install-workspace {limits}\n\
                 sync --no-install-workspace --quiet {limits}\n"
            )
        );
        assert!(!folder.path().join(".venv").exists());
    }

    #[test]
    fn the_events_of_the_tests_arrive_in_order() {
        let python = r#"#!/bin/sh
echo '{"event":"collected","tests":[{"id":"t.py::test_a","file":"t.py","line":3}]}' >&2
echo "a warning of a library" >&2
echo '{"event":"finished","id":"t.py::test_a","outcome":"failed","seconds":0.5,"message":"a: 1 -> 2","line":4}' >&2
echo '{"event":"end","status":1,"seconds":0.7}' >&2
exit 1
"#;
        let (done, events) = run(python, &[], false);

        done.unwrap();
        assert_eq!(
            events,
            [
                Event::Collected {
                    tests: vec![Test {
                        id: "t.py::test_a".to_owned(),
                        file: "t.py".into(),
                        line: 3,
                    }],
                },
                Event::Finished {
                    id: "t.py::test_a".to_owned(),
                    outcome: Outcome::Failed,
                    seconds: 0.5,
                    message: "a: 1 -> 2".to_owned(),
                    line: Some(4),
                    differs: false,
                    finding: None,
                    page: None,
                    values: Vec::new(),
                },
                Event::End {
                    status: 1,
                    seconds: 0.7,
                },
            ]
        );
    }

    #[test]
    fn a_program_that_stops_early_gives_its_last_words() {
        let (done, events) = run("#!/bin/sh\necho 'no module' >&2\nexit 4\n", &[], false);

        assert_eq!(done.unwrap_err().to_string(), "no module");
        assert_eq!(events, []);
    }

    #[test]
    fn pytest_gets_the_names_of_the_tests_and_the_engine() {
        let python = r#"#!/bin/sh
echo "$* $PRESSWORK_ENGINE" >&2
exit 4
"#;
        let (done, _) = run(python, &["t.py::test_a"], true);

        let words = done.unwrap_err().to_string();
        assert!(words.starts_with("-m pytest -p presswork.plugin -o cache_dir=/"));
        assert!(words.contains(
            " --verbose -rP --color=no --record t.py::test_a [\"/presswork\",\"engine\","
        ));
    }

    #[test]
    fn the_new_measurements_go_into_the_project_only_with_a_record() {
        let python = r#"#!/bin/sh
mkdir -p "$PRESSWORK_RECORDS/tests/recorded"
echo '{}' > "$PRESSWORK_RECORDS/tests/recorded/test_a.json"
echo '{"event":"end","status":0,"seconds":0.1}' >&2
"#;
        let (folder, runner) = project(python);
        fs::create_dir(folder.path().join("tests")).unwrap();
        let file = folder.path().join("tests/recorded/test_a.json");

        for record in [false, true] {
            let done = block_on(runner.run(folder.path(), &[], record, |_| {}, |_| {}, |_| {}));
            done.unwrap().unwrap();
            assert_eq!(file.exists(), record);
        }
    }

    #[test]
    fn a_program_that_the_tests_left_behind_stops() {
        let python = r#"#!/bin/sh
(sleep 1000; echo late > late.txt) &
echo '{"event":"end","status":0,"seconds":0.1}' >&2
"#;
        let start = std::time::Instant::now();
        let (done, events) = run(python, &[], false);

        done.unwrap();
        assert_eq!(events.len(), 1);
        assert!(start.elapsed() < Duration::from_secs(100));
    }

    /// The shell gives the program a group of its own, so the stop does not reach it.
    #[test]
    fn a_program_that_does_not_stop_does_not_hold_the_tests() {
        let python = r#"#!/bin/bash
set -m
sleep 20 &
echo '{"event":"end","status":0,"seconds":0.1}' >&2
"#;
        let start = std::time::Instant::now();
        let (done, events) = run(python, &[], false);

        done.unwrap();
        assert_eq!(events.len(), 1);
        assert!(start.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn a_line_without_an_end_stops_the_tests() {
        let (done, _) = run("#!/bin/sh\ncat /dev/zero >&2\n", &[], false);

        assert!(done.unwrap_err().to_string().contains("too long"));
    }

    #[test]
    fn an_event_has_no_page_with_a_file_that_is_not_a_picture() {
        let event = |picture: &str| -> Event {
            serde_json::from_value(serde_json::json!({
                "event": "finished",
                "id": "a",
                "outcome": "failed",
                "seconds": 0.1,
                "message": "",
                "page": { "width": 10, "height": 10, "marks": [], "picture": picture },
            }))
            .unwrap()
        };

        for (picture, is_shown) in [("iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB", true), ("UE5H", false)] {
            let Event::Finished { page, .. } = event(picture).checked() else {
                panic!("a different event");
            };
            assert_eq!(page.is_some(), is_shown);
        }
    }

    #[test]
    fn an_event_has_no_path_outside_the_project() {
        let test = |file: &str| Test {
            id: "a".to_owned(),
            file: file.into(),
            line: 1,
        };
        let collected = Event::Collected {
            tests: vec![test("../key"), test("tests/test_a.py"), test("/key")],
        };
        let problem = Event::Problem {
            id: "../key".to_owned(),
            message: "é".repeat(LONGEST_MESSAGE),
            file: Some("/key".into()),
            line: Some(9),
        };

        let expected = vec![test("tests/test_a.py")];
        assert_eq!(collected.checked(), Event::Collected { tests: expected });
        let Event::Problem {
            id, message, file, ..
        } = problem.checked()
        else {
            panic!("a different event");
        };
        assert_eq!(file, None);
        assert_eq!((id.as_str(), message.len()), ("", LONGEST_MESSAGE));
    }
}
