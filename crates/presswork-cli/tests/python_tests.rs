use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

const BOOK: &str = "#set page(width: 100mm, height: 140mm, numbering: \"1\")\n\
                    = Ink\nThe first words.\n#pagebreak(weak: true)\n= Paper\nThe last words.\n";

struct Ran {
    is_correct: bool,
    text: String,
}

fn test(folder: &Path, options: &[&str]) -> Ran {
    let output = Command::new(env!("CARGO_BIN_EXE_presswork-cli"))
        .arg("test")
        .args(options)
        .arg(folder)
        .output();
    match output {
        Ok(output) => Ran {
            is_correct: output.status.success(),
            text: [output.stdout, output.stderr]
                .map(|text| String::from_utf8_lossy(&text).into_owned())
                .concat(),
        },
        Err(error) => Ran {
            is_correct: false,
            text: error.to_string(),
        },
    }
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
