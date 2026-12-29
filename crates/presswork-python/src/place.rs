use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use data_encoding::HEXLOWER;
use sha2::{Digest as _, Sha256};

const FOLDER: &str = "environments";
const PACKAGES: &str = "packages";
const CACHE: &str = "cache";
/// The file with the path of the project.
const PROJECT: &str = "project.txt";
const DIGEST_BYTES: usize = 12;

/// The folder with the installed Python packages of a project. It is not in the project,
/// because uv starts the Python that it finds there, and a project can come from a
/// different person.
#[must_use]
pub fn environment(folder: &Path, root: &Path) -> PathBuf {
    Place::new(folder, root).environment()
}

/// The files of Presswork for the tests of one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    folder: PathBuf,
}

impl Place {
    pub(crate) fn new(folder: &Path, root: &Path) -> Self {
        let root = dunce::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let digest = Sha256::digest(root.as_os_str().as_encoded_bytes());
        let name = HEXLOWER.encode(&digest[..DIGEST_BYTES]);
        Self {
            folder: folder.join(FOLDER).join(name),
        }
    }

    pub(crate) fn environment(&self) -> PathBuf {
        self.folder.join(PACKAGES)
    }

    /// The folder where pytest keeps the names of the tests that failed.
    pub(crate) fn cache(&self) -> PathBuf {
        self.folder.join(CACHE)
    }

    pub(crate) fn python(&self) -> PathBuf {
        let place = if cfg!(windows) {
            "Scripts/python.exe"
        } else {
            "bin/python"
        };
        self.environment().join(place)
    }

    /// Makes the folders, and deletes the ones of projects that are not there.
    pub(crate) fn create(&self, root: &Path) -> io::Result<()> {
        if let Some(all) = self.folder.parent() {
            remove_old(all);
        }
        fs::create_dir_all(self.cache())?;
        fs::write(
            self.folder.join(PROJECT),
            root.as_os_str().as_encoded_bytes(),
        )
    }

    /// The folders of the Python that the environment starts.
    pub(crate) fn installation(&self) -> Vec<PathBuf> {
        let settings = fs::read_to_string(self.environment().join("pyvenv.cfg"));
        let programs = settings.unwrap_or_default().lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "home").then(|| PathBuf::from(value.trim()))
        });
        let Some(programs) = programs else {
            return Vec::new();
        };
        // On Windows, the program is not in a folder of its own.
        let folder = match programs.parent() {
            Some(parent) if programs.ends_with("bin") => parent.to_path_buf(),
            _ => programs,
        };
        // The name with only two numbers is a link to the full version.
        let full = dunce::canonicalize(&folder)
            .ok()
            .filter(|full| *full != folder);
        [folder].into_iter().chain(full).collect()
    }
}

fn remove_old(all: &Path) {
    for entry in fs::read_dir(all).into_iter().flatten().flatten() {
        let Ok(root) = fs::read_to_string(entry.path().join(PROJECT)) else {
            continue;
        };
        if !Path::new(&root).exists()
            && let Err(error) = fs::remove_dir_all(entry.path())
        {
            tracing::warn!(%error, "The packages of an old project were not deleted");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_project_has_its_own_packages_outside_its_folder() {
        let folder = tempfile::tempdir().unwrap();
        let [data, one, other] = ["data", "one", "other"].map(|name| folder.path().join(name));
        fs::create_dir(&data).unwrap();
        fs::create_dir(&one).unwrap();

        let place = environment(&data, &one);

        assert!(place.starts_with(&data));
        assert_ne!(place, environment(&data, &other));
        assert_eq!(place, environment(&data, &data.join("../one")));
    }

    #[test]
    fn the_packages_of_a_deleted_project_go() {
        let folder = tempfile::tempdir().unwrap();
        let [data, old, new] = ["data", "old", "new"].map(|name| folder.path().join(name));
        fs::create_dir(&old).unwrap();
        fs::create_dir(&new).unwrap();
        let place = Place::new(&data, &old);
        place.create(&old).unwrap();
        fs::remove_dir(&old).unwrap();

        Place::new(&data, &new).create(&new).unwrap();

        assert!(!place.folder.exists());
        assert!(Place::new(&data, &new).cache().is_dir());
    }

    #[test]
    fn the_installation_is_the_folder_above_the_programs() {
        let folder = tempfile::tempdir().unwrap();
        let place = Place::new(folder.path(), folder.path());
        assert_eq!(place.installation(), [] as [PathBuf; 0]);
        fs::create_dir_all(place.environment()).unwrap();
        fs::write(
            place.environment().join("pyvenv.cfg"),
            "implementation = CPython\nhome = /python/cpython-3.14/bin\n",
        )
        .unwrap();

        assert_eq!(place.installation(), [Path::new("/python/cpython-3.14")]);
    }
}
