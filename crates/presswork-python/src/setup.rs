use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use presswork_project::MANIFEST;
use toml_edit::DocumentMut;

pub(crate) const PROJECT: &str = "pyproject.toml";
pub(crate) const PACKAGE: &str = "typst.toml";
const TESTS: &str = "tests";
const BOOK_TEST: &str = "tests/test_book.py";
const PACKAGE_TEST: &str = "tests/test_package.py";
const PROJECT_TEXT: &str = include_str!("../templates/pyproject.toml");
const BOOK_TEXT: &str = include_str!("../templates/test_book.py");
const PACKAGE_TEXT: &str = include_str!("../templates/test_package.py");
const DEPTH: usize = 4;
pub(crate) const OWN_FILES: [&str; 4] = [PROJECT, "uv.lock", BOOK_TEST, PACKAGE_TEST];

/// Returns `true` if a project has Python tests and the file that names their packages.
#[must_use]
pub fn has_tests(root: &Path) -> bool {
    root.join(PROJECT).is_file() && has_test_file(&root.join(TESTS), DEPTH)
}

fn has_test_file(folder: &Path, depth: usize) -> bool {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.into_iter().any(|entry| {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let is_python = Path::new(name.as_ref())
            .extension()
            .is_some_and(|extension| extension == "py");
        (is_python && name.starts_with("test_"))
            || (depth > 0
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
                && has_test_file(&entry.path(), depth - 1))
    })
}

/// Returns `true` if the project already has a file that can give a program to the tests. If
/// not, the tests run only the files that the setup writes.
#[must_use]
pub fn has_own_programs(root: &Path) -> bool {
    [
        PROJECT,
        TESTS,
        "conftest.py",
        "pytest.ini",
        "tox.ini",
        "setup.cfg",
        "uv.toml",
    ]
    .iter()
    .any(|name| root.join(name).exists())
}

/// The files that the setup writes. Files that are already there stay as they
/// are.
#[must_use]
pub fn new_files(root: &Path) -> Vec<(PathBuf, String)> {
    let package = package(root);
    let is_book = root.join(MANIFEST).is_file();
    let name = match &package {
        Some(name) if !is_book => name.clone(),
        _ => "book".to_owned(),
    };
    let mut files = vec![(PROJECT, PROJECT_TEXT.replace("{name}", &name))];
    if !has_test_file(&root.join(TESTS), DEPTH) {
        if is_book {
            files.push((BOOK_TEST, BOOK_TEXT.to_owned()));
        }
        if let Some(name) = package {
            files.push((PACKAGE_TEST, PACKAGE_TEXT.replace("{name}", &name)));
        }
    }
    files
        .into_iter()
        .map(|(path, text)| (PathBuf::from(path), text))
        .filter(|(path, _)| !root.join(path).exists())
        .collect()
}

pub(crate) fn write_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut written = Vec::new();
    for (path, text) in new_files(root) {
        let target = root.join(&path);
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&target, text)?;
        written.push(path);
    }
    Ok(written)
}

/// Returns `true` if uv installs pytest from the project file.
pub(crate) fn has_pytest(root: &Path) -> bool {
    has_packages(root, &["pytest"])
}

/// Returns `true` if uv installs each of these packages from the project file.
pub(crate) fn has_packages(root: &Path, names: &[&str]) -> bool {
    let text = fs::read_to_string(root.join(PROJECT)).unwrap_or_default();
    let Ok(project) = text.parse::<DocumentMut>() else {
        return false;
    };
    let installed: Vec<&str> = [("project", "dependencies"), ("dependency-groups", "dev")]
        .into_iter()
        .filter_map(|(table, list)| project.get(table)?.get(list)?.as_array())
        .flatten()
        .filter_map(toml_edit::Value::as_str)
        .collect();
    names
        .iter()
        .all(|name| installed.iter().any(|package| is_package(package, name)))
}

/// Returns `true` if a line such as `pytest==9.2.0` names this package.
fn is_package(line: &str, name: &str) -> bool {
    line.strip_prefix(name).is_some_and(|rest| {
        !rest.starts_with(|next: char| next.is_alphanumeric() || "-_.".contains(next))
    })
}

/// Writes the project file if there is none. The files of the tests are not a part of it.
pub(crate) fn write_project(root: &Path) -> io::Result<()> {
    let target = root.join(PROJECT);
    if target.exists() {
        return Ok(());
    }
    fs::write(target, PROJECT_TEXT.replace("{name}", "book"))
}

/// The name in the manifest of a Typst package.
fn package(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join(PACKAGE)).ok()?;
    let manifest: DocumentMut = text.parse().ok()?;
    Some(manifest.get("package")?.get("name")?.as_str()?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST_TEXT: &str = "[package]\nname = \"letterhead\"\nversion = \"1.2.0\"\n";

    fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = folder.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        folder
    }

    fn paths(root: &Path) -> Vec<PathBuf> {
        new_files(root).into_iter().map(|(path, _)| path).collect()
    }

    #[test]
    fn a_book_without_python_files_has_no_programs() {
        let folder = folder(&[(MANIFEST, ""), ("main.typ", "")]);
        assert!(!has_own_programs(folder.path()));

        write_files(folder.path()).unwrap();

        assert!(has_own_programs(folder.path()));
    }

    #[test]
    fn a_book_gets_tests_of_its_pages() {
        let folder = folder(&[(MANIFEST, "")]);

        let expected = [PROJECT, BOOK_TEST].map(Path::new);
        assert_eq!(paths(folder.path()), expected);
        assert!(!has_tests(folder.path()));

        write_files(folder.path()).unwrap();

        assert!(has_tests(folder.path()));
        assert_eq!(paths(folder.path()), [] as [PathBuf; 0]);
    }

    #[test]
    fn a_package_gets_a_test_that_imports_it() {
        let folder = folder(&[(PACKAGE, MANIFEST_TEXT)]);

        let files = new_files(folder.path());

        assert_eq!(files[1].0, Path::new(PACKAGE_TEST));
        assert!(files[0].1.contains("name = \"letterhead-tests\""));
        assert!(files[1].1.starts_with("\"\"\"The package letterhead."));
        assert!(files[1].1.contains("typeset(package.imports"));
    }

    #[test]
    fn the_files_of_the_author_stay() {
        let folder = folder(&[
            (MANIFEST, ""),
            (PROJECT, "[project]\n"),
            ("tests/pages/test_mine.py", ""),
        ]);

        assert_eq!(paths(folder.path()), [] as [PathBuf; 0]);
        assert!(has_tests(folder.path()));
    }

    #[test]
    fn pytest_can_be_a_package_of_the_project_or_of_its_development() {
        for (text, expected) in [
            ("[dependency-groups]\ndev = [\"pytest==9.2.0\"]\n", true),
            (
                "[project]\nname = \"a\"\ndependencies = [\"pytest\"]\n",
                true,
            ),
            (
                "[dependency-groups]\ndev = [\"pytest-cov\", \"numpy\"]\n",
                false,
            ),
            ("[project]\nname = \"pytest\"\n", false),
            ("not valid", false),
        ] {
            let folder = folder(&[(PROJECT, text)]);
            assert_eq!(has_pytest(folder.path()), expected, "{text}");
        }
    }
}
