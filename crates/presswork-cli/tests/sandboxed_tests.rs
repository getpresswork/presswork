//! The Python tests of a book in the real sandbox. A script takes the place of Python.
#![cfg(unix)]

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;

struct Desk(tempfile::TempDir);

impl Desk {
    /// A book with these files, and a uv that installs this script as its Python.
    fn new(files: &[(&str, &str)], python: &str) -> io::Result<Self> {
        let desk = Self(tempfile::tempdir()?);
        let root = desk.0.path();
        fs::create_dir_all(root.join("book/tests"))?;
        for (name, text) in files.iter().chain(&[("presswork.toml", "")]) {
            fs::write(root.join("book").join(name), text)?;
        }
        let python = format!("#!/bin/sh\n{python}\n");
        fs::write(root.join("python"), python)?;
        fs::set_permissions(root.join("python"), fs::Permissions::from_mode(0o755))?;
        let uv = format!(
            "#!/bin/sh\nmkdir -p \"$UV_PROJECT_ENVIRONMENT/bin\"\n\
             cp '{}' \"$UV_PROJECT_ENVIRONMENT/bin/python\"\n",
            root.join("python").display()
        );
        fs::write(root.join("uv"), uv)?;
        fs::set_permissions(root.join("uv"), fs::Permissions::from_mode(0o755))?;
        Ok(desk)
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    /// The words of the script.
    fn test(&self, options: &[&str]) -> io::Result<String> {
        let output = Command::new(env!("CARGO_BIN_EXE_presswork-cli"))
            .args(["test", "--uv"])
            .arg(self.path().join("uv"))
            .args(options)
            .arg(self.path().join("book"))
            .env("HOME", self.path().join("home"))
            .env("XDG_DATA_HOME", self.path().join("home/data"))
            .env("XDG_CACHE_HOME", self.path().join("home/cache"))
            .env("PASSWORD", "a secret word")
            .output()?;
        let words = [output.stdout, output.stderr].concat();
        Ok(String::from_utf8_lossy(&words).into_owned())
    }
}

#[test]
fn the_setup_saves_measurements_only_for_the_tests_that_it_writes() {
    let own = [("tests/test_own.py", "def test_a(): pass\n")];

    let new = Desk::new(&[], "echo \"$@\"").unwrap();
    assert!(new.test(&["--set-up"]).unwrap().contains("--record"));
    let old = Desk::new(&own, "echo \"$@\"").unwrap();
    let words = old.test(&["--set-up"]).unwrap();
    assert!(words.contains("-m pytest"), "{words}");
    assert!(!words.contains("--record"), "{words}");
}

#[test]
fn the_tests_read_the_book_and_no_private_file() {
    let python = "cat main.typ\ncat ../key && echo opened\ncat \"$OLDPWD/key\"\n\
                  echo new > main.typ && echo changed\necho \"[$PASSWORD]\"";
    let files = [
        ("main.typ", "= Ink\n"),
        ("tests/test_a.py", ""),
        ("pyproject.toml", ""),
    ];
    let desk = Desk::new(&files, python).unwrap();
    fs::write(desk.path().join("key"), "a secret word").unwrap();

    let words = desk.test(&[]).unwrap();

    assert!(words.contains("= Ink"), "{words}");
    assert!(words.contains("[]"), "{words}");
    for wrong in ["a secret word", "opened", "changed"] {
        assert!(!words.contains(wrong), "{wrong}: {words}");
    }
}

#[test]
fn new_measurements_go_into_the_book() {
    let python = "mkdir -p \"$PRESSWORK_RECORDS/tests/recorded\"\n\
                  echo '{}' > \"$PRESSWORK_RECORDS/tests/recorded/test_a.json\"";
    let desk = Desk::new(&[("tests/test_a.py", ""), ("pyproject.toml", "")], python).unwrap();
    let file = desk.path().join("book/tests/recorded/test_a.json");

    desk.test(&[]).unwrap();
    assert!(!file.exists());
    let words = desk.test(&["--set-up"]).unwrap();
    assert!(!file.exists(), "{words}");
    let output = Command::new(env!("CARGO_BIN_EXE_presswork-cli"))
        .args(["test", "--uv"])
        .args([desk.path().join("uv"), desk.path().join("book")])
        .args(["--", "--record"])
        .env("HOME", desk.path().join("home"))
        .env("XDG_DATA_HOME", desk.path().join("home/data"))
        .output()
        .unwrap();

    assert!(file.exists(), "{}", String::from_utf8_lossy(&output.stderr));
}
