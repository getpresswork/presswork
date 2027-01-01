use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use presswork_project::MANIFEST;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Start {
    Folder(PathBuf),
    File { root: PathBuf, file: PathBuf },
    NoProject(PathBuf),
    Missing(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Argument {
    Path(PathBuf),
    Link(String),
}

/// The answer to `presswork --version`. It needs no window, so it also works without a display.
pub(crate) fn version(argument: &OsStr) -> Option<String> {
    let asks = argument == "--version" || argument == "-V";
    asks.then(|| format!("presswork {}", env!("CARGO_PKG_VERSION")))
}

pub(crate) fn argument(args: impl IntoIterator<Item = OsString>) -> Option<Argument> {
    args.into_iter()
        .skip(1)
        .find(|arg| !arg.to_string_lossy().starts_with('-'))
        .map(|arg| match arg.to_str() {
            Some(text) if crate::invite_link::is_link(text) => Argument::Link(text.to_owned()),
            Some(text) => Argument::Path(file_path(text).unwrap_or_else(|| PathBuf::from(text))),
            None => Argument::Path(PathBuf::from(arg)),
        })
}

fn file_path(text: &str) -> Option<PathBuf> {
    const FILE: &str = "file://";
    let rest = text
        .get(..FILE.len())
        .filter(|start| start.eq_ignore_ascii_case(FILE))
        .map(|_| &text[FILE.len()..])?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let path = crate::invite_link::decode(rest)?;
    let drive = path.get(1..3).is_some_and(|start| {
        start.ends_with(':') && start.starts_with(|c: char| c.is_ascii_alphabetic())
    });
    Some(PathBuf::from(if cfg!(windows) && drive {
        &path[1..]
    } else {
        &path
    }))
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
    fn only_a_question_for_the_version_shows_it() {
        let shown = format!("presswork {}", env!("CARGO_PKG_VERSION"));

        assert_eq!(version(OsStr::new("--version")), Some(shown.clone()));
        assert_eq!(version(OsStr::new("-V")), Some(shown));
        assert_eq!(version(OsStr::new("version")), None);
    }

    #[test]
    fn the_argument_is_the_first_one_after_the_program() {
        assert_eq!(
            argument(args(&["presswork", "books/novel", "other"])),
            Some(Argument::Path(PathBuf::from("books/novel")))
        );
    }

    #[test]
    fn a_presswork_link_is_a_link_and_not_a_path() {
        let link = "presswork://join?server=https%3A%2F%2Fp.example&token=pwi_abc";

        assert_eq!(
            argument(args(&["presswork", link])),
            Some(Argument::Link(link.to_owned()))
        );
    }

    #[test]
    fn a_file_address_from_the_desktop_is_a_path() {
        let (address, path) = if cfg!(windows) {
            ("file:///C:/books/my%20novel", "C:/books/my novel")
        } else {
            ("file:///home/ann/my%20novel", "/home/ann/my novel")
        };

        assert_eq!(
            argument(args(&["presswork", address])),
            Some(Argument::Path(PathBuf::from(path)))
        );
        assert_eq!(
            argument(args(&["presswork", "file://localhost/books/novel"])),
            Some(Argument::Path(PathBuf::from("/books/novel")))
        );
    }

    #[test]
    fn options_are_not_the_argument() {
        assert_eq!(
            argument(args(&["presswork", "-psn_0_12345", "novel"])),
            Some(Argument::Path(PathBuf::from("novel")))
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
