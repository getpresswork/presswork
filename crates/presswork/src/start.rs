use std::ffi::OsString;
use std::path::{Path, PathBuf};

use presswork_project::MANIFEST;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Start {
    Folder(PathBuf),
    File { root: PathBuf, file: PathBuf },
    NoProject(PathBuf),
    Missing(PathBuf),
}

pub(crate) fn argument(args: impl IntoIterator<Item = OsString>) -> Option<PathBuf> {
    args.into_iter()
        .skip(1)
        .find(|arg| !arg.to_string_lossy().starts_with('-'))
        .map(PathBuf::from)
}

pub(crate) fn target(argument: &Path, current: &Path) -> Start {
    let path = current.join(argument);
    if path.is_dir() {
        return Start::Folder(path);
    }
    if !path.is_file() {
        return Start::Missing(path);
    }
    path.ancestors()
        .skip(1)
        .filter(|folder| folder.join(MANIFEST).is_file())
        .find_map(|root| {
            let file = path.strip_prefix(root).ok()?.to_path_buf();
            Some(Start::File {
                root: root.to_path_buf(),
                file,
            })
        })
        .unwrap_or(Start::NoProject(path))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn the_argument_is_the_first_one_after_the_program() {
        assert_eq!(
            argument(args(&["presswork", "books/novel", "other"])),
            Some(PathBuf::from("books/novel"))
        );
    }

    #[test]
    fn options_are_not_the_argument() {
        assert_eq!(
            argument(args(&["presswork", "-psn_0_12345", "novel"])),
            Some(PathBuf::from("novel"))
        );
        assert_eq!(argument(args(&["presswork", "--flag"])), None);
        assert_eq!(argument(args(&["presswork"])), None);
    }

    #[test]
    fn a_folder_opens_as_a_project_folder() {
        let current = tempfile::tempdir().unwrap();
        fs::create_dir(current.path().join("novel")).unwrap();

        assert_eq!(
            target(Path::new("novel"), current.path()),
            Start::Folder(current.path().join("novel"))
        );
    }

    #[test]
    fn a_file_opens_in_the_nearest_project_above_it() {
        let current = tempfile::tempdir().unwrap();
        let root = current.path().join("novel");
        fs::create_dir_all(root.join("chapters")).unwrap();
        fs::write(root.join("presswork.toml"), "").unwrap();
        fs::write(root.join("chapters").join("one.typ"), "").unwrap();

        assert_eq!(
            target(&root.join("chapters").join("one.typ"), current.path()),
            Start::File {
                root: root.clone(),
                file: PathBuf::from("chapters").join("one.typ"),
            }
        );
    }

    #[test]
    fn a_file_without_a_project_above_it_has_no_project() {
        let current = tempfile::tempdir().unwrap();
        fs::write(current.path().join("note.typ"), "").unwrap();

        assert_eq!(
            target(Path::new("note.typ"), current.path()),
            Start::NoProject(current.path().join("note.typ"))
        );
    }

    #[test]
    fn a_path_that_is_not_there_is_missing() {
        let current = tempfile::tempdir().unwrap();

        assert_eq!(
            target(Path::new("gone"), current.path()),
            Start::Missing(current.path().join("gone"))
        );
    }
}
