use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use iced::{Task, window};
use presswork_editor::Editor;
use presswork_project::{Project, ProjectError};
use rfd::AsyncFileDialog;

use crate::i18n::{FluentArgs, Localizer};
use crate::sidecar;
use crate::system_dialog;
use crate::versions;

const IMAGES: &str = "images";
const MOST_COPIES: usize = 99;

const RESERVED: [char; 7] = ['<', '>', ':', '"', '|', '?', '*'];

pub(crate) struct OpenFile {
    pub(crate) editor: Editor,
    pub(crate) saved: u64,
}

pub(crate) enum ReadError {
    NotText,
    Io,
}

pub(crate) fn is_same_folder(one: &Path, other: &Path) -> bool {
    one == other
        || matches!(
            (one.canonicalize(), other.canonicalize()),
            (Ok(one), Ok(other)) if one == other
        )
}

pub(crate) fn read_text(path: &Path) -> Result<String, ReadError> {
    let bytes = fs::read(path).map_err(|_| ReadError::Io)?;
    String::from_utf8(bytes).map_err(|_| ReadError::NotText)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileError {
    Invalid,
    Exists,
    MakeFailed,
    ReadFailed,
    RenameFailed,
    DeleteFailed,
}

pub(crate) fn project_path(name: &str) -> Result<PathBuf, FileError> {
    let mut path = PathBuf::new();
    for part in name.trim().split(['/', '\\']) {
        let valid = !part.is_empty()
            && !part.starts_with('.')
            && !part.ends_with(['.', ' '])
            && !part
                .chars()
                .any(|character| character.is_control() || RESERVED.contains(&character));
        if !valid {
            return Err(FileError::Invalid);
        }
        path.push(part);
    }
    Ok(path)
}

pub(crate) fn make_file(root: &Path, path: &Path) -> Result<(), FileError> {
    let full = root.join(path);
    if let Some(folder) = full.parent() {
        fs::create_dir_all(folder).map_err(|_| FileError::MakeFailed)?;
    }
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&full)
        .map(drop)
        .map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => FileError::Exists,
            _ => FileError::MakeFailed,
        })
}

pub(crate) fn rename_file(root: &Path, old: &Path, new: &Path) -> Result<(), FileError> {
    let from = root.join(old);
    let to = root.join(new);
    if to.exists() && !same_file(&from, &to) {
        return Err(FileError::Exists);
    }
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(|_| FileError::RenameFailed)?;
    }
    fs::rename(&from, &to).map_err(|_| FileError::RenameFailed)?;
    if let Err(error) = sidecar::rename(root, old, new) {
        tracing::warn!(%error, "The suggestions did not move with the file");
    }
    if let Err(error) = versions::rename(root, old, new) {
        tracing::warn!(%error, "The earlier versions did not move with the file");
    }
    Ok(())
}

pub(crate) type Discard = fn(&Path) -> io::Result<()>;

pub(crate) fn remove(path: &Path) -> io::Result<()> {
    fs::remove_file(path)
}

pub(crate) fn to_trash(path: &Path) -> io::Result<()> {
    trash::delete(path).map_err(io::Error::other)
}

pub(crate) fn delete_file(root: &Path, path: &Path, discard: Discard) -> Result<(), FileError> {
    discard(&root.join(path)).map_err(|error| {
        tracing::warn!(%error, path = %path.display(), "The file did not go to the trash");
        FileError::DeleteFailed
    })?;
    let suggestions = sidecar::path(root, path);
    if suggestions.is_file()
        && let Err(error) = discard(&suggestions)
    {
        tracing::warn!(%error, "The suggestions of the deleted file stay on the disk");
    }
    Ok(())
}

#[cfg(unix)]
fn same_file(one: &Path, other: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::metadata(one), fs::metadata(other)) {
        (Ok(one), Ok(other)) => one.dev() == other.dev() && one.ino() == other.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_file(one: &Path, other: &Path) -> bool {
    matches!(
        (fs::canonicalize(one), fs::canonicalize(other)),
        (Ok(one), Ok(other)) if one == other
    )
}

pub(crate) fn file_error_text(localizer: &Localizer, error: FileError, file: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("file", file.to_owned());
    let id = match error {
        FileError::Invalid => "files-path-invalid",
        FileError::Exists => "files-exists",
        FileError::MakeFailed => "files-make-error",
        FileError::ReadFailed => "files-read-error",
        FileError::RenameFailed => "files-rename-error",
        FileError::DeleteFailed => "files-delete-error",
    };
    localizer.format(id, &args)
}

pub(crate) fn display_path(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

pub(crate) fn folder_text(folder: &Path) -> String {
    let folders = directories::BaseDirs::new();
    short_folder(
        folder,
        folders.as_ref().map(directories::BaseDirs::home_dir),
    )
}

fn short_folder(folder: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => folder.display().to_string(),
    }
}

pub(crate) fn copy_into(root: &Path, folder: &Path, source: &Path) -> Result<PathBuf, FileError> {
    let name = source.file_name().ok_or(FileError::Invalid)?;
    let path = project_path(&display_path(&folder.join(name)))?;
    make_file(root, &path)?;
    fs::copy(source, root.join(&path)).map_err(|error| {
        tracing::warn!(%error, path = %path.display(), "The file was not copied");
        let _ = fs::remove_file(root.join(&path));
        FileError::MakeFailed
    })?;
    Ok(path)
}

pub(crate) fn place_image(root: &Path, source: &Path) -> Result<(PathBuf, bool), FileError> {
    if let Ok(inside) = source.strip_prefix(root)
        && source.is_file()
    {
        return Ok((inside.to_path_buf(), false));
    }
    let bytes = fs::read(source).map_err(|error| {
        tracing::warn!(%error, "The image was not read");
        FileError::ReadFailed
    })?;
    place_bytes(root, source, &bytes)
}

pub(crate) fn place_bytes(
    root: &Path,
    source: &Path,
    bytes: &[u8],
) -> Result<(PathBuf, bool), FileError> {
    let part = |part: Option<&std::ffi::OsStr>| {
        part.map(|part| part.to_string_lossy().into_owned())
            .ok_or(FileError::Invalid)
    };
    let (stem, extension) = (part(source.file_stem())?, part(source.extension())?);
    for number in 1..=MOST_COPIES {
        let name = if number == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem}-{number}.{extension}")
        };
        let path = project_path(&format!("{IMAGES}/{name}"))?;
        match fs::read(root.join(&path)) {
            Ok(known) if known == bytes => return Ok((path, false)),
            Ok(_) => {}
            Err(_) => {
                make_file(root, &path)?;
                return fs::write(root.join(&path), bytes)
                    .map(|()| (path, true))
                    .map_err(|_| FileError::MakeFailed);
            }
        }
    }
    Err(FileError::Exists)
}

pub(crate) fn pick_files(window: window::Id, title: String) -> Task<Vec<PathBuf>> {
    let dialog = AsyncFileDialog::new().set_title(title);
    system_dialog::above(window, dialog, |dialog| async move {
        dialog
            .pick_files()
            .await
            .unwrap_or_default()
            .iter()
            .map(|file| file.path().to_path_buf())
            .collect()
    })
}

/// Asks for a folder. The dialog starts at `start`, or at the documents of the person.
pub(crate) fn pick_folder(
    window: window::Id,
    title: String,
    start: Option<PathBuf>,
) -> Task<Option<PathBuf>> {
    let mut dialog = AsyncFileDialog::new().set_title(title);
    if let Some(start) = start.or_else(documents) {
        dialog = dialog.set_directory(start);
    }
    system_dialog::above(window, dialog, |dialog| async move {
        let folder = dialog.pick_folder().await?;
        Some(folder.path().to_path_buf())
    })
}

fn documents() -> Option<PathBuf> {
    let folders = directories::UserDirs::new()?;
    let documents = folders.document_dir().filter(|folder| folder.is_dir());
    Some(
        documents
            .unwrap_or_else(|| folders.home_dir())
            .to_path_buf(),
    )
}

pub(crate) struct Opened {
    pub(crate) project: Project,
    pub(crate) text: String,
}

pub(crate) fn open(root: &Path) -> Result<Opened, ProjectError> {
    let project = Project::open(root)?;
    let main = project.main();
    let text =
        fs::read_to_string(&main).map_err(|source| ProjectError::Io { path: main, source })?;
    Ok(Opened { project, text })
}

/// Reports why the project in this folder does not open.
pub(crate) fn error_text(localizer: &Localizer, error: &ProjectError, root: &Path) -> String {
    let mut args = FluentArgs::new();
    args.set("folder", folder_text(root));
    let id = match error {
        ProjectError::NoManifest(_) => "project-error-no-manifest",
        ProjectError::NoTypstFile(_) => "project-error-no-typst",
        ProjectError::InvalidManifest(problem) => {
            args.set("problem", problem.clone());
            "project-error-invalid-manifest"
        }
        ProjectError::MainOutside(_) => "project-error-main-outside",
        ProjectError::MainMissing(file) => {
            args.set("file", file.display().to_string());
            "project-error-main-missing"
        }
        ProjectError::Io { path, source } => {
            args.set(
                "file",
                display_path(path.strip_prefix(root).unwrap_or(path)),
            );
            if source.kind() == std::io::ErrorKind::InvalidData {
                "project-error-not-text"
            } else {
                args.set("reason", source.to_string());
                "project-error-read"
            }
        }
    };
    localizer.format(id, &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_image_goes_into_the_project_only_one_time() {
        let project = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let (root, photo) = (project.path(), outside.path().join("My cat.PNG"));
        fs::write(&photo, [1]).unwrap();
        let first = PathBuf::from("images").join("My cat.PNG");

        assert_eq!(place_image(root, &photo), Ok((first.clone(), true)));
        assert_eq!(place_image(root, &photo), Ok((first.clone(), false)));
        assert_eq!(place_image(root, &root.join(&first)), Ok((first, false)));
        fs::write(&photo, [2]).unwrap();
        let second = PathBuf::from("images").join("My cat-2.PNG");
        assert_eq!(place_image(root, &photo), Ok((second, true)));
        let gone = outside.path().join("none.png");
        assert_eq!(place_image(root, &gone), Err(FileError::ReadFailed));
    }

    #[test]
    fn a_folder_of_the_user_shows_without_the_account_name() {
        let home = Path::new("people").join("ann");
        let short = |folder: &Path| short_folder(folder, Some(&home));

        let books = Path::new("~").join("books").display().to_string();
        assert_eq!(short(&home.join("books")), books);
        assert_eq!(short(&home), "~");
        let other = Path::new("people").join("anna");
        assert_eq!(short(&other), other.display().to_string());
        assert_eq!(short_folder(&home, None), home.display().to_string());
    }

    #[test]
    fn each_project_error_has_english_text() {
        let localizer = Localizer::english();
        let errors = [
            ProjectError::NoManifest(PathBuf::from("a")),
            ProjectError::NoTypstFile(PathBuf::from("a")),
            ProjectError::InvalidManifest("missing field `name`".to_owned()),
            ProjectError::MainOutside(PathBuf::from("../a.typ")),
            ProjectError::MainMissing(PathBuf::from("main.typ")),
            ProjectError::Io {
                path: PathBuf::from("main.typ"),
                source: std::io::Error::other("denied"),
            },
            ProjectError::Io {
                path: Path::new("a").join("main.typ"),
                source: std::io::ErrorKind::InvalidData.into(),
            },
        ];

        for error in &errors {
            let text = error_text(&localizer, error, Path::new("a"));
            assert!(!text.starts_with("project-error"), "{text}");
        }
    }

    fn relative(path: &str) -> PathBuf {
        path.split('/').collect()
    }

    fn suggestions_of(root: &Path, file: &Path) -> PathBuf {
        let path = crate::sidecar::path(root, file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{}").unwrap();
        path
    }

    #[test]
    fn a_file_name_becomes_a_path_in_the_project() {
        for (name, path) in [
            ("chapters/two.typ", "chapters/two.typ"),
            ("  notes.typ ", "notes.typ"),
            ("chapters\\three.typ", "chapters/three.typ"),
        ] {
            assert_eq!(project_path(name), Ok(relative(path)), "{name}");
        }
    }

    #[test]
    fn a_file_name_outside_the_project_or_with_bad_characters_is_invalid() {
        for name in [
            "",
            "   ",
            "../two.typ",
            "/two.typ",
            "chapters//two.typ",
            "chapters/",
            ".hidden.typ",
            "chapters/.draft.typ",
            "C:two.typ",
            "two?.typ",
            "two.",
            "a\tb.typ",
        ] {
            assert_eq!(project_path(name), Err(FileError::Invalid), "{name:?}");
        }
    }

    #[test]
    fn make_file_makes_an_empty_file_and_its_folders() {
        let folder = tempfile::tempdir().unwrap();
        let path = relative("chapters/two.typ");

        make_file(folder.path(), &path).unwrap();

        assert_eq!(fs::read_to_string(folder.path().join(&path)).unwrap(), "");
        assert_eq!(make_file(folder.path(), &path), Err(FileError::Exists));
    }

    #[test]
    fn a_file_is_copied_into_a_folder_and_does_not_replace_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("book");
        let source = folder.path().join("press.png");
        fs::write(&source, b"png").unwrap();

        let path = copy_into(&root, Path::new("images"), &source).unwrap();

        assert_eq!(path, relative("images/press.png"));
        assert_eq!(fs::read(root.join(&path)).unwrap(), b"png");
        assert_eq!(
            copy_into(&root, Path::new("images"), &source),
            Err(FileError::Exists)
        );
    }

    #[test]
    fn rename_file_moves_the_file_and_its_suggestions() {
        let folder = tempfile::tempdir().unwrap();
        let old = relative("one.typ");
        let new = relative("chapters/first.typ");
        fs::write(folder.path().join(&old), "Text.").unwrap();
        let suggestions = suggestions_of(folder.path(), &old);

        rename_file(folder.path(), &old, &new).unwrap();

        assert!(!folder.path().join(&old).exists());
        assert_eq!(
            fs::read_to_string(folder.path().join(&new)).unwrap(),
            "Text."
        );
        assert!(!suggestions.exists());
        assert!(crate::sidecar::path(folder.path(), &new).is_file());
    }

    #[test]
    fn rename_file_does_not_replace_another_file() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("one.typ"), "One.").unwrap();
        fs::write(folder.path().join("two.typ"), "Two.").unwrap();

        let result = rename_file(folder.path(), Path::new("one.typ"), Path::new("two.typ"));

        assert_eq!(result, Err(FileError::Exists));
        assert_eq!(
            fs::read_to_string(folder.path().join("two.typ")).unwrap(),
            "Two."
        );
    }

    #[test]
    fn rename_file_can_change_only_the_case_of_a_name() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("one.typ"), "One.").unwrap();

        rename_file(folder.path(), Path::new("one.typ"), Path::new("One.typ")).unwrap();

        let names: Vec<String> = fs::read_dir(folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["One.typ"]);
    }

    #[test]
    fn delete_file_removes_the_file_and_its_suggestions() {
        let folder = tempfile::tempdir().unwrap();
        let file = Path::new("one.typ");
        fs::write(folder.path().join(file), "One.").unwrap();
        let suggestions = suggestions_of(folder.path(), file);

        delete_file(folder.path(), file, remove).unwrap();

        assert!(!folder.path().join(file).exists());
        assert!(!suggestions.exists());
    }

    #[test]
    #[ignore = "moves a file to the trash of the system and then removes it from the trash"]
    fn a_real_file_goes_to_the_trash_of_the_system() {
        let folder = tempfile::tempdir().unwrap();
        let name = format!("presswork-trash-test-{}.typ", std::process::id());
        let path = folder.path().join(&name);
        fs::write(&path, "Trash.").unwrap();

        to_trash(&path).unwrap();

        assert!(!path.exists());
        #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
        {
            let items: Vec<trash::TrashItem> = trash::os_limited::list()
                .unwrap()
                .into_iter()
                .filter(|item| item.name == name.as_str() && item.original_parent == folder.path())
                .collect();
            assert_eq!(items.len(), 1);
            trash::os_limited::purge_all(items).unwrap();
        }
    }

    #[test]
    fn a_file_that_the_trash_does_not_take_stays_with_its_suggestions() {
        let folder = tempfile::tempdir().unwrap();
        let file = Path::new("one.typ");
        fs::write(folder.path().join(file), "One.").unwrap();
        let suggestions = suggestions_of(folder.path(), file);

        let result = delete_file(folder.path(), file, |_| Err(io::Error::other("no trash")));

        assert_eq!(result, Err(FileError::DeleteFailed));
        assert!(folder.path().join(file).is_file());
        assert!(suggestions.is_file());
    }

    #[test]
    fn each_file_error_has_english_text_with_the_file_name() {
        let localizer = Localizer::english();

        for error in [
            FileError::Invalid,
            FileError::Exists,
            FileError::MakeFailed,
            FileError::RenameFailed,
            FileError::DeleteFailed,
        ] {
            let text = file_error_text(&localizer, error, "two.typ");
            assert!(text.contains("two.typ"), "{error:?}: {text}");
        }
    }

    #[test]
    fn open_gives_the_project_and_the_text_of_its_main_file() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"A\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), "= A").unwrap();

        let opened = open(folder.path()).unwrap();

        assert_eq!(opened.project.manifest().name, "A");
        assert_eq!(opened.text, "= A");
    }
}
