use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_mins(1);

/// A program of the system that finds words in a file.
fn finder() -> PathBuf {
    if cfg!(windows) {
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        Path::new(&system).join(r"System32\findstr.exe")
    } else {
        "/usr/bin/grep".into()
    }
}

/// On Windows, a thread of the launcher passes the words on. If the launcher keeps the
/// output for itself, the program waits without an end.
#[test]
fn the_words_of_a_program_in_the_sandbox_come_through() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().canonicalize().unwrap();
    fs::create_dir(root.join("home")).unwrap();
    fs::write(root.join("page.txt"), "black ink\n").unwrap();
    let words = folder.path().join("words.txt");

    let mut program = Command::new(env!("CARGO_BIN_EXE_presswork-cli"))
        .arg("sandbox")
        .arg(root.join("home"))
        .arg(&root)
        .args(["write", "start"])
        .arg(finder())
        .args(["ink", "page.txt"])
        .current_dir(&root)
        .stdin(Stdio::null())
        .stdout(fs::File::create(&words).unwrap())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while program.try_wait().unwrap().is_none() {
        if start.elapsed() > LONGEST {
            program.kill().unwrap();
        }
        thread::sleep(Duration::from_millis(20));
    }

    let words = fs::read_to_string(&words).unwrap();
    assert_eq!(words.trim_end(), "black ink");
}
