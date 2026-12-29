use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _};
use std::path::{Component, Path, PathBuf};

const FOLDER: &str = "recorded";
const LARGEST: u64 = 16 * 1024 * 1024;
const DEPTH: usize = 16;

/// Copies the measurements that the tests saved into the project. The tests cannot
/// write there, so they give the files to Presswork. Only a file with measurements next
/// to its tests gets a copy.
pub(crate) fn keep(from: &Path, root: &Path) -> io::Result<()> {
    let root = root.canonicalize()?;
    let Ok(from) = from.canonicalize() else {
        return Ok(());
    };
    let mut found = Vec::new();
    find(&from, Path::new(""), DEPTH, &mut found);
    for path in found {
        let Some(tests) = tests_folder(&path) else {
            continue;
        };
        let Some(text) = measurements(&from.join(&path)) else {
            continue;
        };
        // A link in the project can go to a different folder.
        let folder = root.join(tests);
        if folder.canonicalize().ok().as_ref() != Some(&folder) {
            continue;
        }
        let folder = folder.join(FOLDER);
        let file = root.join(&path);
        if is_link(&folder) || is_link(&file) {
            continue;
        }
        fs::create_dir_all(&folder)?;
        let new = tempfile::NamedTempFile::new_in(&folder)?;
        fs::write(new.path(), text)?;
        new.persist(file).map_err(|error| error.error)?;
    }
    Ok(())
}

fn is_link(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|facts| facts.file_type().is_symlink())
}

/// Tells if a path stays in its folder.
pub(crate) fn is_inside(path: &Path) -> bool {
    path.components()
        .all(|part| matches!(part, Component::Normal(_)))
}

/// The folder with the tests, for a path as `tests/recorded/test_book.json`.
fn tests_folder(path: &Path) -> Option<&Path> {
    let folder = path.parent()?;
    (is_inside(path)
        && path.extension() == Some(OsStr::new("json"))
        && folder.file_name() == Some(OsStr::new(FOLDER)))
    .then(|| folder.parent())?
}

fn open(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    // On macOS, a program that the tests left behind can put a link here at this moment.
    #[cfg(target_os = "macos")]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NOFOLLOW_ANY);
    options.read(true).open(path)
}

fn measurements(path: &Path) -> Option<String> {
    let is_file = path.symlink_metadata().is_ok_and(|facts| facts.is_file());
    let mut text = String::new();
    let file = is_file.then(|| open(path).ok())??;
    file.take(LARGEST).read_to_string(&mut text).ok()?;
    serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&text)
        .ok()
        .map(|_| text)
}

fn find(from: &Path, folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(from.join(folder));
    for entry in entries.into_iter().flatten().flatten() {
        let path = folder.join(entry.file_name());
        match entry.file_type() {
            Ok(kind) if kind.is_dir() && depth > 0 => find(from, &path, depth - 1, found),
            Ok(kind) if kind.is_file() => found.push(path),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "{\"test_a\": {\"gap\": 12.0}}\n";

    struct Desk(tempfile::TempDir);

    impl Desk {
        /// The files that the tests saved, and a project with one folder of tests.
        fn new(saved: &[(&str, &str)]) -> Self {
            let folder = tempfile::tempdir().unwrap();
            fs::create_dir_all(folder.path().join("book/tests")).unwrap();
            for (name, text) in saved {
                let file = folder.path().join("saved").join(name);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, text).unwrap();
            }
            Self(folder)
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.path().join(name)
        }

        fn keep(&self) {
            keep(&self.path("saved"), &self.path("book")).unwrap();
        }
    }

    #[test]
    fn the_measurements_get_a_place_next_to_their_tests() {
        let desk = Desk::new(&[("tests/recorded/test_book.json", TEXT)]);

        desk.keep();

        let kept = fs::read_to_string(desk.path("book/tests/recorded/test_book.json"));
        assert_eq!(kept.unwrap(), TEXT);
    }

    #[test]
    fn no_other_file_goes_into_the_project() {
        let desk = Desk::new(&[
            ("tests/recorded/test_a.json", "import os"),
            ("tests/recorded/test_a.py", TEXT),
            ("tests/conftest.json", TEXT),
            ("other/recorded/test_a.json", TEXT),
        ]);

        desk.keep();

        assert_eq!(fs::read_dir(desk.path("book/tests")).unwrap().count(), 0);
        assert_eq!(fs::read_dir(desk.path("book")).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_project_leads_to_no_other_folder() {
        use std::os::unix::fs::symlink;

        let desk = Desk::new(&[
            ("tests/recorded/test_a.json", TEXT),
            ("linked/recorded/test_a.json", TEXT),
        ]);
        let private = desk.path("private");
        fs::create_dir(&private).unwrap();
        symlink(&private, desk.path("book/tests/recorded")).unwrap();
        symlink(&private, desk.path("book/linked")).unwrap();

        desk.keep();

        assert_eq!(fs::read_dir(private).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_of_the_tests_gives_no_file() {
        let desk = Desk::new(&[("tests/recorded/test_a.json", TEXT)]);
        fs::write(desk.path("private.json"), "{}").unwrap();
        let link = desk.path("saved/tests/recorded/test_b.json");
        std::os::unix::fs::symlink(desk.path("private.json"), link).unwrap();

        desk.keep();

        assert!(!desk.path("book/tests/recorded/test_b.json").exists());
    }

    #[test]
    fn a_path_with_two_points_is_not_in_the_folder() {
        assert!(is_inside(Path::new("tests/test_a.py")));
        assert!(!is_inside(Path::new("../test_a.py")));
        assert!(!is_inside(Path::new("/tests/test_a.py")));
    }
}
