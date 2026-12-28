use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;

use tempfile::NamedTempFile;

/// Writes a file in one step. After a fault, for example a full disk, the old file is complete.
pub fn write_whole(path: &Path, content: impl AsRef<[u8]>) -> io::Result<()> {
    let content = content.as_ref();
    // The new content of a link goes to the file behind the link.
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let old = old_file(&target)?;
    let mut draft = match new_draft(&target) {
        Ok(draft) => draft,
        // A folder can refuse a new file although the user can change the old one.
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            return fs::write(&target, content);
        }
        // The error of the draft has the name of the draft, which means nothing to the user.
        Err(error) => return Err(error.kind().into()),
    };
    draft.as_file_mut().write_all(content)?;
    if let Some(old) = old {
        if !is_replaceable(&old, draft.as_file()) {
            drop(draft);
            return fs::write(&target, content);
        }
        draft.as_file().set_permissions(old.permissions())?;
    }
    match draft.persist(&target) {
        Ok(_) => Ok(()),
        // Windows does not replace a file that another program reads.
        Err(_) => fs::write(&target, content),
    }
}

fn old_file(target: &Path) -> io::Result<Option<Metadata>> {
    match OpenOptions::new().write(true).open(target) {
        Ok(file) => file.metadata().map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn new_draft(target: &Path) -> io::Result<NamedTempFile> {
    let folder = target
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut builder = tempfile::Builder::new();
    builder.prefix(".").suffix(".tmp");
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::PermissionsExt as _;
        builder.permissions(fs::Permissions::from_mode(0o666))
    };
    builder.tempfile_in(folder)
}

/// A new file has its own owner, and it is not the file behind the other hard links.
#[cfg(unix)]
fn is_replaceable(old: &Metadata, draft: &File) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    old.nlink() == 1
        && draft
            .metadata()
            .is_ok_and(|draft| draft.uid() == old.uid() && draft.gid() == old.gid())
}

#[cfg(not(unix))]
fn is_replaceable(_old: &Metadata, _draft: &File) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn a_file_gets_its_new_content_and_no_draft_stays() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("main.typ");

        write_whole(&file, "One long line.").unwrap();
        write_whole(&file, "Two.").unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), "Two.");
        assert_eq!(names(folder.path()), ["main.typ"]);
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let folder = tempfile::tempdir().unwrap();

        let written = write_whole(&folder.path().join("gone/main.typ"), "Text.");

        assert_eq!(written.unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[cfg(unix)]
    #[test]
    fn an_error_does_not_name_the_draft() {
        let folder = tempfile::tempdir().unwrap();

        let error = write_whole(&folder.path().join("gone/main.typ"), "Text.").unwrap_err();

        assert_eq!(error.to_string(), "entity not found");
    }

    #[cfg(unix)]
    #[test]
    fn the_old_file_does_not_change_during_a_save() {
        use std::io::Read as _;

        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("main.typ");
        fs::write(&file, "The old text.").unwrap();
        let mut old = File::open(&file).unwrap();

        write_whole(&file, "New.").unwrap();

        let mut text = String::new();
        old.read_to_string(&mut text).unwrap();
        assert_eq!(text, "The old text.");
        assert_eq!(fs::read_to_string(&file).unwrap(), "New.");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt as _;

        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("build.sh");
        fs::write(&file, "old").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o750)).unwrap();

        write_whole(&file, "new").unwrap();

        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o750);
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_has_the_usual_permissions() {
        use std::os::unix::fs::PermissionsExt as _;

        let folder = tempfile::tempdir().unwrap();
        let (usual, file) = (folder.path().join("usual"), folder.path().join("file"));
        fs::write(&usual, "").unwrap();

        write_whole(&file, "").unwrap();

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(mode(&file), mode(&usual));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link() {
        let folder = tempfile::tempdir().unwrap();
        let (file, link) = (folder.path().join("file"), folder.path().join("link"));
        fs::write(&file, "old").unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();

        write_whole(&link, "new").unwrap();

        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
    }

    #[cfg(unix)]
    #[test]
    fn two_names_of_one_file_stay_one_file() {
        let folder = tempfile::tempdir().unwrap();
        let (file, other) = (folder.path().join("file"), folder.path().join("other"));
        fs::write(&file, "old").unwrap();
        fs::hard_link(&file, &other).unwrap();

        write_whole(&file, "new").unwrap();

        assert_eq!(fs::read_to_string(&other).unwrap(), "new");
    }
}
