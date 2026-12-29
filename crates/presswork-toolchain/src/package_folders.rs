use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use presswork_project::write_whole;
use presswork_typst::package_folders;

/// The folders with packages that a person works on. The application and the
/// command-line tool use the same list.
#[derive(Debug, Clone, Default)]
pub struct PackageFolders {
    file: Option<PathBuf>,
    folders: Vec<PathBuf>,
}

impl PackageFolders {
    /// The name of the list in the data folder of Presswork.
    pub const FILE: &str = "package-folders.json";

    #[must_use]
    pub fn load(file: Option<PathBuf>) -> Self {
        let folders = file
            .as_deref()
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self { file, folders }
    }

    #[must_use]
    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// The folders for a search: first the ones of this list, then the ones of Typst.
    #[must_use]
    pub fn with_typst(&self) -> Vec<PathBuf> {
        let mut folders = self.folders.clone();
        folders.extend(package_folders());
        folders
    }

    /// Adds a folder at the start, so its package comes before an older copy.
    pub fn add(&mut self, folder: &Path) -> io::Result<()> {
        let folder = dunce::canonicalize(folder)?;
        self.change(|folders| {
            folders.retain(|known| *known != folder);
            folders.insert(0, folder);
        })
    }

    /// Takes a folder from the list. The files stay.
    pub fn remove(&mut self, folder: &Path) -> io::Result<()> {
        self.change(|folders| folders.retain(|known| known != folder))
    }

    /// Reads the list again before the change, because a different window can have
    /// changed it.
    fn change(&mut self, change: impl FnOnce(&mut Vec<PathBuf>)) -> io::Result<()> {
        if self.file.as_deref().is_some_and(Path::exists) {
            self.folders = Self::load(self.file.clone()).folders;
        }
        change(&mut self.folders);
        let Some(file) = &self.file else {
            return Ok(());
        };
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        write_whole(file, serde_json::to_string_pretty(&self.folders)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_folder_comes_first_and_each_window_has_all_folders() {
        let place = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(place.path()).unwrap();
        let file = root.join("data/folders.json");
        let (one, two) = (root.join("one"), root.join("two"));
        fs::create_dir_all(&one).unwrap();
        fs::create_dir_all(&two).unwrap();
        let mut first = PackageFolders::load(Some(file.clone()));
        let mut second = PackageFolders::load(Some(file.clone()));

        first.add(&one).unwrap();
        second.add(&two).unwrap();
        second.add(&one).unwrap();
        second.add(&two).unwrap();

        assert_eq!(second.folders(), [two.clone(), one.clone()]);
        assert_eq!(
            PackageFolders::load(Some(file)).folders(),
            [two.clone(), one]
        );
        assert_eq!(second.with_typst().first(), Some(&two));
    }

    #[test]
    fn a_removed_folder_keeps_its_files() {
        let place = tempfile::tempdir().unwrap();
        let folder = dunce::canonicalize(place.path()).unwrap();
        let file = folder.join("folders.json");
        let mut folders = PackageFolders::load(Some(file.clone()));
        folders.add(&folder).unwrap();

        folders.remove(&folder).unwrap();

        assert!(folder.is_dir());
        assert_eq!(
            PackageFolders::load(Some(file)).folders(),
            [] as [PathBuf; 0]
        );
    }

    #[test]
    fn a_folder_that_does_not_exist_gives_an_error() {
        let mut folders = PackageFolders::default();

        assert!(folders.add(Path::new("/not/a/folder")).is_err());
        assert_eq!(folders.folders(), [] as [PathBuf; 0]);
    }
}
