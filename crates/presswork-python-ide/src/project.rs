use std::fs;
use std::path::{Path, PathBuf};

/// The folder that a person can make with uv.
const ENVIRONMENT: &str = ".venv";
/// The version that the setup of the tests installs.
const VERSION: (u8, u8) = (3, 14);

/// Where the engine finds the modules of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub(crate) root: PathBuf,
    /// The folder with the Python package of Presswork.
    pub(crate) package: Option<PathBuf>,
    /// The folder with the packages that uv installed.
    pub(crate) installed: Option<PathBuf>,
    pub(crate) version: (u8, u8),
}

impl Project {
    /// `environment` is the folder with the packages that Presswork installed for the
    /// project, if there is one.
    #[must_use]
    pub fn new(root: &Path, package: Option<PathBuf>, environment: Option<PathBuf>) -> Self {
        let environment = environment
            .filter(|folder| folder.is_dir())
            .unwrap_or_else(|| root.join(ENVIRONMENT));
        Self {
            root: root.to_path_buf(),
            package,
            installed: installed(&environment),
            version: version(&environment).unwrap_or(VERSION),
        }
    }
}

fn installed(environment: &Path) -> Option<PathBuf> {
    let windows = environment.join("Lib").join("site-packages");
    if windows.is_dir() {
        return Some(windows);
    }
    fs::read_dir(environment.join("lib"))
        .ok()?
        .flatten()
        .map(|entry| entry.path().join("site-packages"))
        .find(|folder| folder.is_dir())
}

fn version(environment: &Path) -> Option<(u8, u8)> {
    let text = fs::read_to_string(environment.join("pyvenv.cfg")).ok()?;
    let version = text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        matches!(key.trim(), "version" | "version_info").then(|| value.trim())
    })?;
    let mut numbers = version.split('.').map(str::parse);
    Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_environment_tells_its_version_and_its_packages() {
        let folder = tempfile::tempdir().unwrap();
        let packages = folder.path().join(".venv/lib/python3.13/site-packages");
        fs::create_dir_all(&packages).unwrap();
        fs::write(
            folder.path().join(".venv/pyvenv.cfg"),
            "home = /python/bin\nuv = 0.14.0\nversion_info = 3.13.2\n",
        )
        .unwrap();

        let missing = folder.path().join("data");
        let project = Project::new(folder.path(), None, Some(missing));

        assert_eq!(project.version, (3, 13));
        assert_eq!(project.installed, Some(packages));
    }

    #[test]
    fn the_packages_that_presswork_installed_come_first() {
        let folder = tempfile::tempdir().unwrap();
        let [own, ours] = [".venv", "data"].map(|name| folder.path().join(name));
        for environment in [&own, &ours] {
            fs::create_dir_all(environment.join("lib/python3.14/site-packages")).unwrap();
        }

        let project = Project::new(folder.path(), None, Some(ours.clone()));

        assert!(project.installed.unwrap().starts_with(ours));
    }

    #[test]
    fn a_project_without_an_environment_has_the_version_of_the_setup() {
        let folder = tempfile::tempdir().unwrap();

        let project = Project::new(folder.path(), None, None);

        assert_eq!(project.version, VERSION);
        assert_eq!(project.installed, None);
    }
}
