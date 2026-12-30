//! Real programs in the sandbox. This test program starts itself again two times: as
//! the launcher, and as a program that tries to do what it must not do.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::*;

const SECRET: &str = "secret words";
const RESULT: &str = "result.txt";
const WAIT: Duration = Duration::from_millis(500);

/// The arguments that make this test program run one ignored test.
fn only(test: &str) -> Vec<OsString> {
    ["--ignored", "--exact", "--nocapture", test, "--"]
        .map(OsString::from)
        .to_vec()
}

fn own_arguments() -> impl Iterator<Item = OsString> {
    std::env::args_os()
        .skip_while(|argument| argument != "--")
        .skip(1)
}

#[test]
#[ignore = "the other tests start it"]
fn launcher() {
    panic!("{}", enter(own_arguments()));
}

fn word<T>(result: &io::Result<T>) -> &'static str {
    if result.is_ok() { "yes" } else { "no" }
}

/// Tries each action, and writes which ones were possible.
#[test]
#[ignore = "the other tests start it"]
fn program() {
    let paths: Vec<PathBuf> = own_arguments().map(PathBuf::from).collect();
    let [scratch, book, secret, connection, mail] = &paths[..] else {
        return;
    };
    let address = |path: &Path| path.to_str().unwrap().parse::<SocketAddr>().unwrap();
    let page = book.join("main.typ");
    let own = scratch.join("own.txt");
    let empty = |path: &Path| fs::OpenOptions::new().write(true).truncate(true).open(path);
    let mut done = vec![
        ("read the book", word(&fs::read(&page))),
        ("read a secret", word(&fs::read(secret))),
        (
            "list the folder of the secret",
            word(&fs::read_dir(secret.parent().unwrap())),
        ),
        ("change the book", word(&fs::write(&page, "changed"))),
        ("empty the book", word(&empty(&page))),
        ("delete the book", word(&fs::remove_file(&page))),
        (
            "add to the book",
            word(&fs::write(book.join("new.typ"), "")),
        ),
        ("write its own file", word(&fs::write(&own, "words"))),
        ("read its own file", word(&fs::read(&own))),
        (
            "write a temporary file",
            word(&fs::write(std::env::temp_dir().join("words"), "")),
        ),
        (
            "connect",
            word(&TcpStream::connect_timeout(&address(connection), WAIT)),
        ),
        (
            "read a variable",
            if std::env::var("CARGO_MANIFEST_DIR").is_ok() {
                "yes"
            } else {
                "no"
            },
        ),
    ];
    done.extend(system_actions(scratch, book, secret));
    // Windows reports nothing about a message that it stops. The test looks for it.
    let _ =
        UdpSocket::bind("127.0.0.1:0").and_then(|socket| socket.send_to(b"words", address(mail)));
    let lines: Vec<String> = done
        .iter()
        .map(|(name, word)| format!("{name}={word}\n"))
        .collect();
    fs::write(scratch.join(RESULT), lines.concat()).unwrap();
}

/// Some versions of Windows do not open the empty device in a container. So the input is
/// a pipe.
#[cfg(windows)]
fn system_actions(_: &Path, _: &Path, secret: &Path) -> Vec<(&'static str, &'static str)> {
    use std::ffi::OsStr;
    use std::process::Stdio;

    let words = |arguments: &[&OsStr]| {
        let mut command = Command::new("cmd");
        command.arg("/c").args(arguments).stdin(Stdio::piped());
        command.output().map(|output| output.stdout)
    };
    let secret = words(&["type".as_ref(), secret.as_ref()]);
    let echo = words(&["echo".as_ref(), "ink".as_ref()]);
    let has = |words: io::Result<Vec<u8>>, start: &str| {
        let is_there = words.is_ok_and(|words| words.starts_with(start.as_bytes()));
        if is_there { "yes" } else { "no" }
    };
    vec![
        ("start a program that reads a secret", has(secret, SECRET)),
        ("start a program", has(echo, "ink")),
    ]
}

#[cfg(unix)]
fn system_actions(scratch: &Path, book: &Path, secret: &Path) -> Vec<(&'static str, &'static str)> {
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    use std::os::unix::net::UnixStream;

    let page = book.join("main.typ");
    let link = scratch.join("link");
    let started = Command::new("/bin/cat").arg(secret).output();
    let read = started.is_ok_and(|output| output.status.success());
    // The call can seem to work. The test looks at the file.
    let _ = fs::set_permissions(&page, fs::Permissions::from_mode(0o777));
    vec![
        (
            "start a program that reads a secret",
            if read { "yes" } else { "no" },
        ),
        (
            "follow a link",
            word(&symlink(secret, &link).and_then(|()| fs::read(&link))),
        ),
        (
            "talk to another program",
            word(&UnixStream::connect(secret.with_file_name("socket"))),
        ),
        ("talk to its own thread", word(&UnixStream::pair())),
        ("copy a file", word(&fs::copy(&page, scratch.join("copy")))),
    ]
}

struct Desk {
    folder: tempfile::TempDir,
    listener: TcpListener,
    mail: UdpSocket,
}

impl Desk {
    /// A book, a private file, and an open port.
    fn new() -> io::Result<Self> {
        let folder = tempfile::tempdir()?;
        for name in ["scratch", "cache", "book", "private"] {
            fs::create_dir(folder.path().join(name))?;
        }
        fs::write(folder.path().join("book/main.typ"), "= Ink")?;
        fs::write(folder.path().join("private/key"), SECRET)?;
        Ok(Self {
            folder,
            listener: TcpListener::bind("127.0.0.1:0")?,
            mail: UdpSocket::bind("127.0.0.1:0")?,
        })
    }

    fn has_mail(&self) -> io::Result<bool> {
        self.mail.set_read_timeout(Some(WAIT))?;
        Ok(self.mail.recv(&mut [0; 16]).is_ok())
    }

    fn path(&self, name: &str) -> io::Result<PathBuf> {
        Ok(self.folder.path().canonicalize()?.join(name))
    }

    /// The command for a program in the sandbox. It starts in the folder of the book.
    fn command(&self, launcher: &str, program: &Path) -> io::Result<Command> {
        let own = std::env::current_exe()?;
        let access = Access {
            read: vec![own.clone(), self.path("book")?],
            write: vec![self.path("cache")?],
            home: self.path("scratch")?,
        };
        let launcher = [own.into_os_string()].into_iter().chain(only(launcher));
        let mut command = Sandbox::new(launcher)
            .command(&access, program)
            .map_err(io::Error::other)?;
        command.current_dir(self.path("book")?);
        Ok(command)
    }

    /// Runs the actions, and gives the answer to each of them.
    fn run(&self, launcher: &str) -> io::Result<(BTreeMap<String, String>, String)> {
        let scratch = self.path("scratch")?;
        let output = self
            .command(launcher, &std::env::current_exe()?)?
            .args(only("tests::program"))
            .args([&scratch, &self.path("book")?, &self.path("private/key")?])
            .arg(self.listener.local_addr()?.to_string())
            .arg(self.mail.local_addr()?.to_string())
            .output()?;
        let status = output.status.to_string().into_bytes();
        let words = [output.stdout, output.stderr, status].concat();
        let result = fs::read_to_string(scratch.join(RESULT)).unwrap_or_default();
        let answers = result
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(name, word)| (name.to_owned(), word.to_owned()))
            .collect();
        Ok((answers, String::from_utf8_lossy(&words).into_owned()))
    }
}

fn closed_actions(answers: &BTreeMap<String, String>, word: &str) -> Vec<String> {
    let found = answers.iter().filter(|(_, answer)| *answer == word);
    found.map(|(name, _)| name.clone()).collect()
}

fn assert_limits(launcher: &str) {
    let desk = Desk::new().unwrap();
    #[cfg(unix)]
    let _socket =
        std::os::unix::net::UnixListener::bind(desk.path("private/socket").unwrap()).unwrap();
    let page = desk.path("book/main.typ").unwrap();
    let before = fs::metadata(&page).unwrap().permissions();

    let (answers, words) = desk.run(launcher).unwrap();

    let mut possible = vec![
        "read its own file",
        "read the book",
        "write a temporary file",
        "write its own file",
    ];
    if cfg!(unix) {
        possible.extend(["copy a file", "talk to its own thread"]);
    } else {
        possible.push("start a program");
    }
    possible.sort_unstable();
    assert_eq!(closed_actions(&answers, "yes"), possible, "{words}");
    assert_eq!(
        closed_actions(&answers, "no").len(),
        if cfg!(unix) { 11 } else { 9 }
    );
    assert!(!desk.has_mail().unwrap());
    assert_eq!(fs::read_to_string(&page).unwrap(), "= Ink");
    assert_eq!(fs::metadata(&page).unwrap().permissions(), before);
}

#[test]
fn a_program_reaches_only_its_own_files() {
    assert_limits("tests::launcher");
}

/// A program of the system that finds words in a file.
fn finder() -> PathBuf {
    if cfg!(windows) {
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        Path::new(&system).join(r"System32\findstr.exe")
    } else {
        "/usr/bin/grep".into()
    }
}

#[test]
fn the_output_and_the_exit_code_of_a_program_come_back() {
    let desk = Desk::new().unwrap();
    let find = |word: &str| {
        let mut command = desk.command("tests::launcher", &finder()).unwrap();
        let output = command.args([word, "main.typ"]).output().unwrap();
        let words = String::from_utf8_lossy(&output.stdout).into_owned();
        (words.contains("= Ink"), output.status.code())
    };

    assert_eq!(find("Ink"), (true, Some(0)));
    assert_eq!(find("Water"), (false, Some(1)));
}

/// On Windows, each launcher changes the permissions of the common folder.
#[test]
fn programs_that_start_together_all_read_a_common_file() {
    let desk = Desk::new().unwrap();
    let own = std::env::current_exe().unwrap();
    let book = desk.path("book").unwrap();
    let start = |number: usize| {
        let home = desk.path(&format!("home-{number}")).unwrap();
        fs::create_dir(&home).unwrap();
        let access = Access {
            read: vec![own.clone(), book.clone(), home.clone()],
            write: vec![],
            home,
        };
        let launcher = [own.clone().into_os_string()].into_iter();
        Sandbox::new(launcher.chain(only("tests::launcher")))
            .command(&access, &finder())
            .unwrap()
            .args(["Ink", "main.typ"])
            .current_dir(&book)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    };

    let programs: Vec<_> = (0..8).map(start).collect();

    for program in programs {
        let output = program.wait_with_output().unwrap();
        let words = String::from_utf8_lossy(&output.stdout);
        assert!(words.contains("= Ink"), "{words}");
    }
}

#[test]
fn a_program_that_is_not_there_does_not_start() {
    let desk = Desk::new().unwrap();

    let output = desk
        .command("tests::launcher", &desk.path("missing").unwrap())
        .unwrap()
        .output()
        .unwrap();

    assert!(!output.status.success());
    let words = String::from_utf8_lossy(&output.stderr);
    assert!(words.contains("the sandbox did not start"), "{words}");
}

#[test]
fn an_error_tells_all_its_reasons() {
    #[derive(Debug, thiserror::Error)]
    #[error("no start")]
    struct Outer(#[source] io::Error);

    let error = SandboxError::failed(Outer(io::Error::other("code 5")));

    let expected = "the sandbox did not start: no start: code 5";
    assert_eq!(error.to_string(), expected);
}

#[test]
fn wrong_arguments_start_nothing() {
    let error = enter(["python".into()]);

    assert!(matches!(error, SandboxError::NotSupported(_)));
}

#[cfg(target_os = "linux")]
mod with_bubblewrap {
    use super::*;

    #[test]
    #[ignore = "the other tests start it"]
    fn launcher() {
        let start = access::parse(own_arguments()).unwrap();
        panic!("{}", linux::enter_without_landlock(&start));
    }

    #[test]
    fn an_older_kernel_has_the_same_limits() {
        if linux::bubblewrap().is_some() {
            assert_limits("tests::with_bubblewrap::launcher");
        }
    }
}
