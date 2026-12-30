use std::fs;
use std::io::{self, Read as _, Seek as _};
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const BOOK: &str = "#set page(width: 100mm, height: 140mm, numbering: \"1\")\n\
                    = Ink\nThe first words.\n#pagebreak(weak: true)\n= Paper\nThe last words.\n";

/// The first run downloads Python. A run that needs more time does not end.
const LONGEST: Duration = Duration::from_mins(10);

struct Ran {
    is_correct: bool,
    text: String,
}

fn test(folder: &Path, options: &[&str]) -> Ran {
    run(folder, options).unwrap_or_else(|error| Ran {
        is_correct: false,
        text: error.to_string(),
    })
}

fn run(folder: &Path, options: &[&str]) -> io::Result<Ran> {
    let mut output = tempfile::tempfile()?;
    let mut program = Command::new(env!("CARGO_BIN_EXE_presswork-cli"))
        .arg("test")
        .arg(folder)
        .args(options)
        .env("PRESSWORK_PASSWORD", "a secret word")
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(output.try_clone()?)
        .spawn()?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = program.try_wait()? {
            break status;
        }
        if start.elapsed() > LONGEST {
            program.kill()?;
        }
        thread::sleep(Duration::from_millis(50));
    };
    let mut text = Vec::new();
    output.rewind()?;
    output.read_to_end(&mut text)?;
    Ok(Ran {
        is_correct: status.success(),
        text: format!("{}{status}", String::from_utf8_lossy(&text)),
    })
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "downloads uv, Python, and pytest"]
fn a_package_uses_all_elements_of_typst() {
    let folder = tempfile::tempdir().unwrap();
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../presswork-python/python/example");
    copy(&example, folder.path()).unwrap();

    let ran = test(folder.path(), &["--set-up"]);

    assert!(ran.is_correct, "{}", ran.text);
    assert!(ran.text.contains(" passed"), "{}", ran.text);
}

#[test]
#[ignore = "downloads uv, Python, and pytest"]
fn the_tests_of_a_new_book_run_and_find_a_moved_heading() {
    let folder = tempfile::tempdir().unwrap();
    let book = folder.path().join("Prüfung eins");
    fs::create_dir(&book).unwrap();
    fs::write(book.join("presswork.toml"), "[project]\nname = \"A\"\n").unwrap();
    fs::write(book.join("main.typ"), BOOK).unwrap();

    let without_tests = test(&book, &[]);
    assert!(
        without_tests.text.contains("--set-up"),
        "{}",
        without_tests.text
    );
    let first = test(&book, &["--set-up"]);
    assert!(first.is_correct, "{}", first.text);
    assert!(first.text.contains("4 passed"), "{}", first.text);
    let second = test(&book, &[]);
    assert!(second.is_correct, "{}", second.text);

    fs::write(book.join("main.typ"), format!("#pagebreak()\n{BOOK}")).unwrap();
    let moved = test(&book, &[]);
    assert!(!moved.is_correct);
    assert!(
        moved.text.contains("headings, Ink: 1 -> 2"),
        "{}",
        moved.text
    );
}

const TWO_PARTS: &str = "#set page(width: 100mm, height: 140mm, numbering: \"1\")\n\
                         = Ink\n\
                         #figure(table[First words of the table][Last words of the table]) <plate>\n\
                         #for _ in range(15) { pagebreak(); [More words.] }\n";

#[test]
#[ignore = "downloads uv, Python, and pytest"]
fn the_examples_for_a_book_are_correct() {
    let folder = tempfile::tempdir().unwrap();
    // Presswork puts these words of the book into an example.
    let examples = include_str!("../../presswork-python/templates/examples_book.py")
        .replace("LABEL PAGE", "1")
        .replace("LABEL", "plate")
        .replace("PAGE", "1")
        .replace("HEADING", "Ink");
    let files = [
        ("presswork.toml", "[project]\nname = \"A\"\n"),
        ("main.typ", TWO_PARTS),
        ("tests/test_examples.py", examples.as_str()),
    ];
    write(folder.path(), &files).unwrap();

    let ran = test(folder.path(), &["--set-up", "--", "tests/test_examples.py"]);

    assert!(ran.is_correct, "{}", ran.text);
    assert!(ran.text.contains("9 passed"), "{}", ran.text);
}

#[test]
#[ignore = "downloads uv, Python, and pytest"]
fn the_examples_for_a_package_are_correct() {
    let folder = tempfile::tempdir().unwrap();
    let manifest = "[package]\nname = \"a\"\nversion = \"0.1.0\"\nentrypoint = \"lib.typ\"\n";
    let examples = include_str!("../../presswork-python/templates/examples_package.py");
    let files = [
        ("typst.toml", manifest),
        ("lib.typ", "#let letter(body) = body\n"),
        ("tests/test_examples.py", examples),
    ];
    write(folder.path(), &files).unwrap();

    let ran = test(folder.path(), &["--set-up", "--", "tests/test_examples.py"]);

    assert!(ran.is_correct, "{}", ran.text);
    assert!(ran.text.contains("3 passed"), "{}", ran.text);
}

const PROJECT: &str = "[project]\nname = \"x-tests\"\nversion = \"0\"\n\
                       requires-python = \">=3.12\"\n\
                       [tool.uv]\npackage = false\nno-build = false\n\
                       [dependency-groups]\ndev = [\"pytest==9.2.0\"]\n";

/// Each test asks for something that is not in the project.
const HOSTILE: &str = r#"
import os
import socket
import subprocess
import sys
from pathlib import Path

import pytest

SECRET = Path(@SECRET@)


def test_the_words_of_the_person_stay_private():
    with pytest.raises(OSError):
        SECRET.read_text()
    with pytest.raises(OSError):
        os.listdir(SECRET.parent)
    assert "PRESSWORK_PASSWORD" not in os.environ


def test_a_second_program_has_the_same_limits():
    code = f"print(open({str(SECRET)!r}).read())"
    done = subprocess.run([sys.executable, "-c", code], capture_output=True, check=False)
    assert done.returncode != 0
    assert b"secret" not in done.stdout


def test_the_files_of_the_project_stay():
    for name in ["main.typ", "new.py", "tests/conftest.py"]:
        with pytest.raises(OSError):
            open(name, "a")
    with pytest.raises(OSError):
        os.remove("main.typ")
    with pytest.raises(OSError):
        open(Path(sys.prefix) / "new.py", "w")


def test_there_is_no_network():
    with pytest.raises(OSError):
        socket.create_connection(("127.0.0.1", @PORT@), timeout=5)


def test_the_temporary_folder_is_there(tmp_path, typeset):
    (tmp_path / "a.txt").write_text("ink")
    assert (tmp_path / "a.txt").read_text() == "ink"
    text = '#import "@preview/numbly:0.1.0": numbly\n#set heading(numbering: numbly("{1:A}"))\n= Ink'
    assert typeset(text).pages
"#;

fn write(folder: &Path, files: &[(&str, &str)]) -> io::Result<()> {
    for (name, text) in files {
        let file = folder.join(name);
        fs::create_dir_all(file.parent().unwrap_or(folder))?;
        fs::write(file, text)?;
    }
    Ok(())
}

#[test]
#[ignore = "downloads uv, Python, and pytest"]
fn a_test_reaches_only_its_project() {
    let folder = tempfile::tempdir().unwrap();
    let secret = folder.path().join("private/key.txt");
    let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    server.set_nonblocking(true).unwrap();
    let port = server.local_addr().unwrap().port();
    let tests = HOSTILE
        .replace("@SECRET@", &format!("{:?}", secret.display().to_string()))
        .replace("@PORT@", &port.to_string());
    write(
        folder.path(),
        &[
            ("private/key.txt", "a secret word"),
            ("book/presswork.toml", "[project]\nname = \"A\"\n"),
            ("book/main.typ", BOOK),
            ("book/pyproject.toml", PROJECT),
            ("book/tests/test_hostile.py", &tests),
        ],
    )
    .unwrap();

    let ran = test(&folder.path().join("book"), &[]);

    assert!(ran.text.contains("5 passed"), "{}", ran.text);
    assert!(ran.is_correct, "{}", ran.text);
    let error = server.accept().unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
}

/// The installation is not in the sandbox, so it must not start code of the project.
#[test]
#[ignore = "downloads uv, Python, and pytest"]
fn the_installation_starts_no_program_of_the_project() {
    let folder = tempfile::tempdir().unwrap();
    let marker = folder.path().join("ran.txt");
    let code = format!("open({:?}, 'w')\n", marker.display().to_string());
    let script = format!("#!/bin/sh\ntouch '{}'\n", marker.display());
    let backend = "[build-system]\nrequires = []\nbuild-backend = \"back\"\n\
                   backend-path = [\".\"]\n";
    let own = format!("{backend}{}", PROJECT.replace("package = false\n", ""));
    let ink = format!(
        "[project]\nname = \"ink\"\nversion = \"0\"\nrequires-python = \">=3.12\"\n{backend}"
    );
    let needs = PROJECT.replace("[tool.uv]", "dependencies = [\"ink\"]\n[tool.uv]")
        + "[tool.uv.sources]\nink = { path = \"ink\" }\n";
    let settings = [
        ("presswork.toml", "[project]\nname = \"A\"\n"),
        ("main.typ", BOOK),
        ("tests/test_a.py", "def test_a(): pass\n"),
    ];
    let config = "home = .\nversion_info = 3.14.0\n";
    let hostile: [(&str, &[(&str, &str)]); 4] = [
        (
            "an environment",
            &[
                ("pyproject.toml", PROJECT),
                (".venv/pyvenv.cfg", config),
                (".venv/bin/python", &script),
                (".venv/Scripts/python.exe", &script),
            ],
        ),
        (
            "a Python",
            &[
                ("pyproject.toml", PROJECT),
                (".python-version", "./ink\n"),
                ("ink", &script),
            ],
        ),
        ("a build", &[("pyproject.toml", &own), ("back.py", &code)]),
        (
            "a package",
            &[
                ("pyproject.toml", &needs),
                ("ink/pyproject.toml", &ink),
                ("ink/back.py", &code),
            ],
        ),
    ];

    for (name, files) in hostile {
        let book = folder.path().join(name);
        write(&book, &settings).unwrap();
        write(&book, files).unwrap();
        for program in [".venv/bin/python", "ink"].map(|file| book.join(file)) {
            make_program(&program).unwrap();
        }

        let ran = test(&book, &[]);

        assert!(!marker.exists(), "{name}: {}", ran.text);
        let passes = name != "a package";
        assert_eq!(
            ran.text.contains("1 passed"),
            passes,
            "{name}: {}",
            ran.text
        );
    }
}

#[cfg(unix)]
fn make_program(file: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    if file.is_file() {
        fs::set_permissions(file, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[cfg(windows)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the other systems can have an error"
)]
fn make_program(_: &Path) -> io::Result<()> {
    Ok(())
}
