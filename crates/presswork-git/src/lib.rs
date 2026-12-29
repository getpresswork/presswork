//! Reads Git repositories with the `git` program of the person, so the keys and the
//! sign-ins of that program also apply here.

mod address;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

use std::io::{self, Read as _};
#[cfg(windows)]
use std::os::windows::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub use address::{Address, AddressError};

/// A repository with many pictures needs minutes on a slow line.
const TIME_LIMIT: Duration = Duration::from_mins(10);
/// A server decides how long the list of its tags is.
const MOST_OUTPUT: u64 = 16 * 1024 * 1024;
const LOOK_AGAIN: Duration = Duration::from_millis(20);
const PROTOCOLS: &str = "https:ssh";
const SETTINGS: [&str; 4] = [
    "core.hooksPath=",
    "core.symlinks=false",
    "core.fsmonitor=false",
    "advice.detachedHead=false",
];
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct Git {
    program: String,
    /// The content of a repository starts no program, and a link in it is only a file with
    /// the path as its text.
    settings: Vec<String>,
    protocols: &'static str,
    time_limit: Duration,
}

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("Git is not on this computer")]
    NotInstalled,
    /// Servers give the same answer for a private repository and for one that is not there.
    #[error("the repository does not exist, or Git cannot sign in to it")]
    NoAccess,
    #[error("{0}")]
    Failed(String),
    #[error("Git did not finish in time")]
    TimedOut,
    #[error("Git cannot start: {0}")]
    Io(#[from] io::Error),
}

impl Default for Git {
    fn default() -> Self {
        Self {
            program: "git".to_owned(),
            settings: SETTINGS.map(ToOwned::to_owned).to_vec(),
            protocols: PROTOCOLS,
            time_limit: TIME_LIMIT,
        }
    }
}

impl Git {
    /// Also reads repositories in a folder of this computer. Only tests use this.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn with_folders() -> Self {
        Self {
            protocols: "https:ssh:file",
            ..Self::default()
        }
    }

    /// Gets the files for an address from a folder of this computer. Only tests use this.
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn with_place(mut self, address: &Address, repository: &testing::TestRepository) -> Self {
        let folder = repository.address();
        self.protocols = "https:ssh:file";
        self.settings
            .push(format!("url.{folder}.insteadOf={address}"));
        self
    }

    /// The names of all tags of the repository.
    pub fn tags(&self, address: &Address) -> Result<Vec<String>, GitError> {
        let mut command = self.command();
        command
            .args(["ls-remote", "--tags", "--refs", "--quiet", "--"])
            .arg(address.as_str());
        let listing = self.run(command)?;
        Ok(listing
            .lines()
            .filter_map(|line| line.split_once("refs/tags/"))
            .map(|(_, tag)| tag.trim().to_owned())
            .collect())
    }

    /// Writes the files of a tag into `folder`, which must be new or empty.
    pub fn download(&self, address: &Address, tag: &str, folder: &Path) -> Result<(), GitError> {
        let mut command = self.command();
        command
            .args([
                "clone",
                "--quiet",
                "--depth=1",
                "--single-branch",
                "--no-recurse-submodules",
                "--template=",
            ])
            .arg(format!("--branch={tag}"))
            .arg("--")
            .arg(address.as_str())
            .arg(folder);
        self.run(command)?;
        Ok(())
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        for setting in &self.settings {
            command.args(["-c", setting]);
        }
        command
            .env("GIT_ALLOW_PROTOCOL", self.protocols)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C");
        // A question about a new host or a passphrase has no window here.
        if std::env::var_os("GIT_SSH_COMMAND").is_none() {
            command.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
        }
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            command.env_remove(name);
        }
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }

    fn run(&self, mut command: Command) -> Result<String, GitError> {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => GitError::NotInstalled,
            _ => GitError::Io(error),
        })?;
        let output = read(child.stdout.take());
        let problems = read(child.stderr.take());
        let is_good = self.wait(&mut child)?;
        // A helper of Git can hold the pipes open after Git ended.
        let text = |from: &mpsc::Receiver<String>| {
            from.recv_timeout(Duration::from_secs(5))
                .unwrap_or_default()
        };
        if is_good {
            Ok(text(&output))
        } else {
            Err(problem(&text(&problems)))
        }
    }

    fn wait(&self, child: &mut Child) -> Result<bool, GitError> {
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(status.success());
            }
            if start.elapsed() > self.time_limit {
                child.kill()?;
                child.wait()?;
                return Err(GitError::TimedOut);
            }
            std::thread::sleep(LOOK_AGAIN);
        }
    }
}

fn read(stream: Option<impl io::Read + Send + 'static>) -> mpsc::Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(stream) = stream {
            let _ = stream.take(MOST_OUTPUT).read_to_end(&mut bytes);
        }
        let _ = sender.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    receiver
}

fn problem(problems: &str) -> GitError {
    const NO_ACCESS: [&str; 5] = [
        "terminal prompts disabled",
        "Authentication failed",
        "Permission denied",
        "Repository not found",
        "Host key verification failed",
    ];
    if NO_ACCESS.iter().any(|answer| problems.contains(answer)) {
        GitError::NoAccess
    } else {
        GitError::Failed(reason(problems))
    }
}

/// The first line that Git marks as the reason, or its last line.
fn reason(problems: &str) -> String {
    let mut lines = problems
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    lines
        .clone()
        .find_map(|line| {
            line.strip_prefix("fatal: ")
                .or_else(|| line.strip_prefix("ERROR: "))
        })
        .or_else(|| lines.next_back())
        .unwrap_or("Git gave no reason")
        .to_owned()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::TestRepository;

    fn letterhead() -> TestRepository {
        TestRepository::of_package("letterhead", &["1.0.0", "1.1.0"]).unwrap()
    }

    #[test]
    fn a_repository_gives_its_tags_and_the_files_of_one() {
        let repository = letterhead();
        let address = repository.address();
        let place = tempfile::tempdir().unwrap();
        let git = Git::with_folders();

        assert_eq!(git.tags(&address).unwrap(), ["v1.0.0", "v1.1.0"]);
        git.download(&address, "v1.0.0", &place.path().join("files"))
            .unwrap();

        let library = fs::read_to_string(place.path().join("files/lib.typ")).unwrap();
        assert_eq!(library, "#let made = \"1.0.0\"");
    }

    #[test]
    fn a_folder_is_not_a_repository_outside_of_tests() {
        let repository = letterhead();
        let address = repository.address();

        let refused = Git::default().tags(&address);

        assert!(
            matches!(&refused, Err(GitError::Failed(reason)) if reason.contains("not allowed")),
            "{refused:?}"
        );
    }

    #[test]
    fn a_missing_tag_and_a_missing_program_have_their_reason() {
        let repository = letterhead();
        let address = repository.address();
        let place = tempfile::tempdir().unwrap();

        let missing = Git::with_folders().download(&address, "v2.0.0", place.path());
        assert!(
            matches!(&missing, Err(GitError::Failed(reason)) if reason.contains("v2.0.0")),
            "{missing:?}"
        );

        let git = Git {
            program: "git-that-is-not-here".to_owned(),
            ..Git::default()
        };
        assert!(matches!(git.tags(&address), Err(GitError::NotInstalled)));
    }

    #[test]
    fn a_slow_repository_does_not_block_for_good() {
        let repository = letterhead();
        let git = Git {
            time_limit: Duration::ZERO,
            ..Git::with_folders()
        };

        let stopped = git.tags(&repository.address());

        assert!(matches!(stopped, Err(GitError::TimedOut)), "{stopped:?}");
    }

    #[test]
    fn a_repository_that_wants_a_sign_in_or_is_not_there_gives_no_access() {
        for problems in [
            "fatal: could not read Username for 'https://example.org': terminal prompts disabled",
            "remote: Not here\nfatal: Authentication failed for 'https://example.org/a.git/'",
            "remote: Repository not found.\nfatal: repository 'https://example.org/a/' not found",
            "git@example.org: Permission denied (publickey).\n\
             fatal: Could not read from remote repository.",
        ] {
            assert!(
                matches!(problem(problems), GitError::NoAccess),
                "{problems}"
            );
        }
        assert!(matches!(
            problem("fatal: unable to access 'https://example.org/': no such host"),
            GitError::Failed(_)
        ));
    }

    #[test]
    fn the_reason_is_the_line_of_git_and_not_the_advice_after_it() {
        let problems = "Cloning into 'files'...\nfatal: repository not found\nhint: try again\n";

        assert_eq!(reason(problems), "repository not found");
        assert_eq!(reason("line one\nline two\n\n"), "line two");
        assert_eq!(reason(""), "Git gave no reason");
    }
}
