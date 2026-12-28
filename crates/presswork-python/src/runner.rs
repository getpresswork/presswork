use std::collections::VecDeque;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};

use serde::Deserialize;
use tokio::io::{AsyncBufReadExt as _, AsyncRead, BufReader};
use tokio::process::Command;

use crate::plugin;
use crate::setup::{has_pytest, write_files};

const ENVIRONMENT: &str = ".venv";
const PYTEST: &str = "pytest==9.2.0";
const KEPT_LINES: usize = 30;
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
    /// The last words of a program that stopped with an error.
    #[error("{0}")]
    Stopped(String),
}

/// What pytest tells during the tests.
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
    },
    End {
        status: i32,
        seconds: f64,
    },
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

/// Runs the tests of a project with its own Python.
#[derive(Debug, Clone)]
pub struct Runner {
    /// The path of uv.
    pub uv: PathBuf,
    /// A folder of the application for the Python package with the test functions.
    pub folder: PathBuf,
    /// The command that starts the program that typesets the documents of the tests.
    pub engine: Vec<String>,
}

impl Runner {
    /// Writes the files that a project needs for its tests, and installs Python and
    /// pytest. Gives the new files. `note` gets the messages of uv.
    pub async fn set_up(
        &self,
        root: &Path,
        note: impl FnMut(&str),
    ) -> Result<Vec<PathBuf>, TestError> {
        let written = write_files(root).map_err(TestError::Write)?;
        if has_pytest(root) {
            self.run_uv(root, &["sync"], note).await?;
        } else {
            self.run_uv(root, &["add", "--dev", PYTEST], note).await?;
        }
        Ok(written)
    }

    /// Installs the packages that the project file names, and gives the command that
    /// starts pytest.
    pub async fn command(
        &self,
        root: &Path,
        note: impl FnMut(&str),
    ) -> Result<std::process::Command, TestError> {
        let search = plugin::write(&self.folder).map_err(TestError::Write)?;
        let python = python(root);
        // Only the first installation takes long enough for messages.
        let sync: &[&str] = if python.is_file() {
            &["sync", "--quiet"]
        } else {
            &["sync"]
        };
        self.run_uv(root, sync, note).await?;
        let mut command = std::process::Command::new(python);
        command
            .args(["-m", "pytest", "-p", "presswork.plugin"])
            .current_dir(root)
            .env("PYTHONPATH", search)
            .env("PYTHONUTF8", "1")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env_remove("PYTHONHOME")
            .env("PRESSWORK_ENGINE", json_list(&self.engine));
        Ok(command)
    }

    /// Runs the tests with these names, or all tests. With `record`, the measurements
    /// become the correct ones.
    pub async fn run(
        &self,
        root: &Path,
        tests: &[String],
        record: bool,
        note: impl FnMut(&str),
        mut event: impl FnMut(Event),
    ) -> Result<(), TestError> {
        let mut command = self.command(root, note).await?;
        command
            .args(["-p", "no:terminal"])
            .args(record.then_some("--record"))
            .args(tests)
            .env("PRESSWORK_TEST_EVENTS", "1");
        let mut is_complete = false;
        let done = follow("Python", command.into(), |line| {
            let Ok(found) = serde_json::from_str::<Event>(line) else {
                return true;
            };
            is_complete |= matches!(found, Event::End { .. });
            event(found);
            false
        })
        .await?;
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
            .current_dir(root)
            .env("UV_NO_PROGRESS", "1")
            .env_remove("UV_PROJECT_ENVIRONMENT")
            .env_remove("VIRTUAL_ENV");
        let done = follow("uv", command, |line| {
            note(line);
            true
        })
        .await?;
        if done.status.success() {
            return Ok(());
        }
        Err(TestError::Stopped(done.words()))
    }
}

fn python(root: &Path) -> PathBuf {
    let place = if cfg!(windows) {
        "Scripts/python.exe"
    } else {
        "bin/python"
    };
    root.join(ENVIRONMENT).join(place)
}

fn json_list(parts: &[String]) -> OsString {
    serde_json::Value::from(parts.to_vec()).to_string().into()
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

/// Runs a program and reads its error output line by line. `keep` tells if a line is
/// a message for a person. If the future ends early, the program stops.
async fn follow(
    program: &'static str,
    mut command: Command,
    mut keep: impl FnMut(&str) -> bool,
) -> Result<Done, TestError> {
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let start_error = |source| TestError::Start { program, source };
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(start_error)?;
    let mut last = VecDeque::new();
    if let Some(errors) = child.stderr.take() {
        read_lines(errors, |line| {
            if !keep(line) || line.trim().is_empty() {
                return;
            }
            if last.len() == KEPT_LINES {
                last.pop_front();
            }
            last.push_back(line.to_owned());
        })
        .await
        .map_err(start_error)?;
    }
    let status = child.wait().await.map_err(start_error)?;
    Ok(Done { status, last })
}

async fn read_lines(input: impl AsyncRead + Unpin, mut line: impl FnMut(&str)) -> io::Result<()> {
    let mut input = BufReader::new(input);
    let mut bytes = Vec::new();
    while input.read_until(b'\n', &mut bytes).await? > 0 {
        line(String::from_utf8_lossy(&bytes).trim_end());
        bytes.clear();
    }
    Ok(())
}

#[cfg(unix)]
#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    use presswork_toolchain::block_on;

    use super::*;

    const UV: &str = r#"#!/bin/sh
echo "$*" >> uv.txt
echo "Resolved 7 packages" >&2
mkdir -p .venv/bin
cp python.txt .venv/bin/python
chmod +x .venv/bin/python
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
        let runner = Runner {
            uv: folder.path().join("uv"),
            folder: folder.path().join("python"),
            engine: vec!["presswork".to_owned(), "engine".to_owned()],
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
            |event| {
                events.push(event);
            },
        ));
        (done.unwrap(), events)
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
        assert_eq!(calls, format!("add --dev {PYTEST}\nsync\n"));
    }

    #[test]
    fn the_events_of_the_tests_arrive_in_order() {
        let python = r#"#!/bin/sh
echo '{"event":"collected","tests":[{"id":"t.py::test_a","file":"t.py","line":3}]}' >&2
echo "a warning of a library" >&2
echo '{"event":"finished","id":"t.py::test_a","outcome":"failed","seconds":0.5,"message":"MOVED","line":4}' >&2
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
                    message: "MOVED".to_owned(),
                    line: Some(4),
                    differs: false,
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

        assert_eq!(
            done.unwrap_err().to_string(),
            "-m pytest -p presswork.plugin -p no:terminal --record t.py::test_a \
             [\"presswork\",\"engine\"]"
        );
    }
}
