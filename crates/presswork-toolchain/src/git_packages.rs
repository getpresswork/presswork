//! Packages that a project gets from Git repositories.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use presswork_git::{Address, Git, GitError};
use presswork_package::{Manifest, PackageError};
use presswork_typst::{DownloadError, Downloader, PackageName};

use crate::digest::Digest;
use crate::packages::{Failures, latest_of, valid_name, valid_version};

const LOCAL: &str = "local";

/// The Git repositories of a project, with the name of the package in each.
#[derive(Debug, Clone)]
pub struct GitPackages {
    git: Git,
    repositories: Arc<BTreeMap<String, Address>>,
    root: PathBuf,
    lock: Arc<Mutex<()>>,
    failures: Arc<Failures>,
    /// A compilation only gets the packages that this computer has.
    waits: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum GitPackageError {
    #[error(transparent)]
    Git(#[from] GitError),
    #[error(transparent)]
    Package(#[from] PackageError),
    #[error("the project names no Git repository for this package")]
    NoRepository,
    #[error("the repository has no tag with a version, for example v1.0.0")]
    NoVersions,
    #[error("the repository has no tag for version {version}, and its newest version is {newest}")]
    NoVersion { version: String, newest: String },
    #[error("the tag {tag} has the package {name} {version}")]
    OtherPackage {
        tag: String,
        name: String,
        version: String,
    },
    #[error("{path}: {source}", path = path.display())]
    Io { path: PathBuf, source: io::Error },
}

impl GitPackages {
    /// The name of the folder with the packages from Git, in the data folder of Presswork.
    pub const FOLDER: &'static str = "git-packages";

    #[must_use]
    pub fn new(git: Git, repositories: &BTreeMap<String, Address>, root: &Path) -> Self {
        let repositories = repositories
            .iter()
            .filter(|(name, _)| valid_name(name))
            .map(|(name, address)| (name.clone(), address.clone()))
            .collect();
        Self {
            git,
            repositories: Arc::new(repositories),
            root: root.to_path_buf(),
            lock: Arc::default(),
            failures: Arc::default(),
            waits: false,
        }
    }

    /// A compilation does not download with this source, because the person must see from
    /// where a package comes before. [`Self::install`] downloads.
    #[must_use]
    pub fn that_waits(mut self) -> Self {
        self.waits = true;
        self
    }

    #[must_use]
    pub fn repository(&self, name: &str) -> Option<&Address> {
        self.repositories.get(name)
    }

    #[must_use]
    pub fn repositories(&self) -> &BTreeMap<String, Address> {
        &self.repositories
    }

    /// The folders in which Typst can find the packages that this computer has.
    pub fn folders(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.repositories
            .iter()
            .map(|(name, address)| self.place(name, address))
    }

    /// The versions of a package that this computer has, with the newest one first, and the
    /// folder of each.
    #[must_use]
    pub fn versions(&self, name: &str) -> Vec<(String, PathBuf)> {
        let Some(address) = self.repository(name) else {
            return Vec::new();
        };
        let folder = self.place(name, address).join(LOCAL).join(name);
        let mut found: Vec<(semver::Version, PathBuf)> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let version = entry.file_name().to_str()?.parse().ok()?;
                Some((version, entry.path()))
            })
            .collect();
        found.sort_by(|one, other| other.0.cmp(&one.0));
        found
            .into_iter()
            .map(|(version, folder)| (version.to_string(), folder))
            .collect()
    }

    /// Each package has a folder of its own, because a project must not find a package that
    /// it does not name. Two addresses can have the same letters and digits.
    fn place(&self, name: &str, address: &Address) -> PathBuf {
        let digest = Digest::of_bytes(address.as_str().as_bytes()).to_hex();
        let repository = presswork_client::folder_name(address.as_str());
        let repository: String = repository.chars().take(80).collect();
        self.root
            .join(format!("{repository}-{}", &digest[..12]))
            .join(name)
    }

    /// Gives the folder of the package, and downloads the package before if it is not here.
    pub fn install(&self, package: &PackageName) -> Result<PathBuf, GitPackageError> {
        let address = self
            .repository(&package.name)
            .filter(|_| package.namespace == LOCAL)
            .ok_or(GitPackageError::NoRepository)?;
        if !valid_version(&package.version) {
            return Err(PackageError::InvalidVersion(package.version.clone()).into());
        }
        let _one_at_a_time = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = self.folder(address, &package.name, &package.version);
        if folder.is_dir() {
            return Ok(folder);
        }
        let tags = self.git.tags(address)?;
        let tag = tags
            .iter()
            .find(|tag| version_of(tag) == Some(package.version.as_str()))
            .ok_or_else(|| match newest(&tags) {
                Some(newest) => GitPackageError::NoVersion {
                    version: package.version.clone(),
                    newest,
                },
                None => GitPackageError::NoVersions,
            })?;
        self.fetch(address, tag, Some(&package.name))?;
        Ok(folder)
    }

    /// Downloads the newest version of the package in a repository that the project can also
    /// not name yet.
    pub fn install_newest(&self, address: &Address) -> Result<PackageName, GitPackageError> {
        let _one_at_a_time = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let tags = self.git.tags(address)?;
        let newest = newest(&tags).ok_or(GitPackageError::NoVersions)?;
        let tag = tags
            .iter()
            .find(|tag| version_of(tag) == Some(newest.as_str()))
            .ok_or(GitPackageError::NoVersions)?;
        let manifest = self.fetch(address, tag, None)?;
        Ok(PackageName {
            namespace: LOCAL.to_owned(),
            name: manifest.name,
            version: manifest.version,
        })
    }

    fn folder(&self, address: &Address, name: &str, version: &str) -> PathBuf {
        self.place(name, address)
            .join(LOCAL)
            .join(name)
            .join(version)
    }

    /// Puts the files of a tag into the folder of its package.
    fn fetch(
        &self,
        address: &Address,
        tag: &str,
        name: Option<&str>,
    ) -> Result<Manifest, GitPackageError> {
        let failed = |path: &Path| {
            let path = path.to_path_buf();
            move |source| GitPackageError::Io { path, source }
        };
        fs::create_dir_all(&self.root).map_err(failed(&self.root))?;
        let temporary = tempfile::Builder::new()
            .prefix(".download-")
            .tempdir_in(&self.root)
            .map_err(failed(&self.root))?;
        let copy = temporary.path().join("repository");
        self.git.download(address, tag, &copy)?;
        // The archive has only the files of the package, inside the limits of a package.
        let (manifest, archive) = presswork_package::pack(&copy)?;
        let is_right = name.is_none_or(|name| manifest.name == name)
            && version_of(tag) == Some(manifest.version.as_str());
        if !is_right {
            return Err(GitPackageError::OtherPackage {
                tag: tag.to_owned(),
                name: manifest.name,
                version: manifest.version,
            });
        }
        let files = temporary.path().join("files");
        presswork_package::unpack(archive.as_slice(), &files)?;
        let folder = self.folder(address, &manifest.name, &manifest.version);
        if folder.is_dir() {
            return Ok(manifest);
        }
        if let Some(parent) = folder.parent() {
            fs::create_dir_all(parent).map_err(failed(parent))?;
        }
        match fs::rename(&files, &folder) {
            Ok(()) => Ok(manifest),
            Err(_) if folder.is_dir() => Ok(manifest),
            Err(source) => Err(failed(&folder)(source)),
        }
    }
}

/// The version in a tag such as `v1.2.0` or `1.2.0`.
fn version_of(tag: &str) -> Option<&str> {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    valid_version(version).then_some(version)
}

fn newest(tags: &[String]) -> Option<String> {
    latest_of(tags.iter().filter_map(|tag| version_of(tag)))
}

impl Downloader for GitPackages {
    fn download(&self, package: &PackageName) -> Result<PathBuf, DownloadError> {
        let Some(address) = self
            .repository(&package.name)
            .filter(|_| package.namespace == LOCAL)
        else {
            return Err(DownloadError::NotFound);
        };
        if self.waits {
            return Err(DownloadError::Failed(format!(
                "it is not downloaded from {} yet",
                address.short()
            )));
        }
        let key = package.to_string();
        if let Some(failure) = self.failures.recent(&key, Instant::now()) {
            return Err(failure);
        }
        let result = self.install(package).map_err(|error| match error {
            GitPackageError::NoVersion { newest, .. } => DownloadError::VersionNotFound(newest),
            error => DownloadError::Failed(error.to_string()),
        });
        match &result {
            Ok(_) => tracing::info!(%package, "Package downloaded from its Git repository"),
            Err(error) => tracing::warn!(%package, ?error, "Package not downloaded from Git"),
        }
        self.failures.remember(key, Instant::now(), &result);
        result
    }
}

#[cfg(test)]
mod tests {
    use presswork_git::testing::TestRepository;
    use tempfile::TempDir;

    use super::*;

    /// A repository with two versions, and a source for a project that names it.
    fn letterhead() -> (TestRepository, TempDir, GitPackages) {
        let repository = TestRepository::of_package("letterhead", &["1.0.0"]).unwrap();
        repository
            .add_package("letterhead", "1.2.0", "1.2.0")
            .unwrap();
        let root = tempfile::tempdir().unwrap();
        let source = source(&[("letterhead", repository.path())], root.path());
        (repository, root, source)
    }

    fn source(packages: &[(&str, &Path)], root: &Path) -> GitPackages {
        let repositories = packages
            .iter()
            .map(|(name, folder)| ((*name).to_owned(), Address::of_folder(folder)))
            .collect();
        GitPackages::new(Git::with_folders(), &repositories, root)
    }

    fn package(name: &str, version: &str) -> PackageName {
        PackageName {
            namespace: LOCAL.to_owned(),
            name: name.to_owned(),
            version: version.to_owned(),
        }
    }

    #[test]
    fn a_package_comes_from_the_tag_of_its_version() {
        let (_repository, _root, source) = letterhead();

        for version in ["1.0.0", "1.2.0"] {
            let folder = source.download(&package("letterhead", version)).unwrap();

            let made = fs::read_to_string(folder.join("lib.typ")).unwrap();
            assert_eq!(made, format!("#let made = \"{version}\""));
            assert!(!folder.join(".git").exists());
            let found = source.folders().next().unwrap();
            assert_eq!(folder, found.join("local/letterhead").join(version));
        }
        let versions = source.versions("letterhead");
        let versions: Vec<&str> = versions.iter().map(|(version, _)| &**version).collect();
        assert_eq!(versions, ["1.2.0", "1.0.0"]);
    }

    #[test]
    fn a_package_on_this_computer_needs_no_repository() {
        let (repository, _root, source) = letterhead();
        let folder = source.install(&package("letterhead", "1.0.0")).unwrap();
        drop(repository);

        let again = source.install(&package("letterhead", "1.0.0")).unwrap();

        assert_eq!(again, folder);
    }

    #[test]
    fn a_version_without_a_tag_names_the_newest_version() {
        let (_repository, _root, source) = letterhead();

        let failure = source.download(&package("letterhead", "3.0.0"));

        assert_eq!(
            failure,
            Err(DownloadError::VersionNotFound("1.2.0".to_owned()))
        );
    }

    #[test]
    fn a_tag_with_a_different_package_leaves_no_folder() {
        let repository = TestRepository::new().unwrap();
        repository.add_package("tables", "1.0.0", "v1.0.0").unwrap();
        repository
            .add_package("letterhead", "1.1.0", "v1.3.0")
            .unwrap();
        let root = tempfile::tempdir().unwrap();
        let source = source(&[("letterhead", repository.path())], root.path());

        for version in ["1.0.0", "1.3.0"] {
            let refused = source.install(&package("letterhead", version));

            assert!(
                matches!(refused, Err(GitPackageError::OtherPackage { .. })),
                "{refused:?}"
            );
        }
        assert_eq!(source.versions("letterhead"), []);
    }

    #[test]
    fn a_waiting_source_does_not_get_a_package_for_a_compilation() {
        let (_repository, root, source) = letterhead();
        let source = source.that_waits();

        assert!(matches!(
            source.download(&package("letterhead", "1.0.0")),
            Err(DownloadError::Failed(_))
        ));
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);

        source.install(&package("letterhead", "1.0.0")).unwrap();
        assert_eq!(source.versions("letterhead").len(), 1);
    }

    #[test]
    fn the_newest_version_of_a_repository_gives_the_name_of_the_package() {
        let (repository, root, _) = letterhead();
        let address = repository.address();
        let empty = source(&[], root.path());

        let found = empty.install_newest(&address).unwrap();

        assert_eq!(found, package("letterhead", "1.2.0"));
        let named = source(&[("letterhead", repository.path())], root.path());
        assert_eq!(named.versions("letterhead").len(), 1);
    }

    #[test]
    fn a_repository_without_a_version_gives_the_reason() {
        let repository = TestRepository::new().unwrap();
        repository
            .add_package("letterhead", "1.0.0", "first")
            .unwrap();
        let root = tempfile::tempdir().unwrap();
        let source = source(&[("letterhead", repository.path())], root.path());

        assert!(matches!(
            source.install_newest(&repository.address()),
            Err(GitPackageError::NoVersions)
        ));
        assert!(matches!(
            source.install(&package("letterhead", "1.0.0")),
            Err(GitPackageError::NoVersions)
        ));
    }

    #[test]
    fn two_repositories_and_a_name_that_is_a_path_stay_in_folders_of_their_own() {
        let root = Path::new("/packages");
        let source = source(
            &[
                ("letterhead", Path::new("/a/b_c")),
                ("tables", Path::new("/a/b/c")),
                ("../outside", Path::new("/a")),
            ],
            root,
        );

        let folders: Vec<PathBuf> = source.folders().collect();

        assert_eq!(folders.len(), 2);
        assert_ne!(folders[0].parent(), folders[1].parent());
        assert!(folders.iter().all(|folder| folder.starts_with(root)));
    }

    #[test]
    fn a_package_that_the_project_does_not_name_is_not_found() {
        let (_repository, _root, source) = letterhead();
        let mut universe = package("letterhead", "1.0.0");
        universe.namespace = "preview".to_owned();

        for name in [package("tables", "1.0.0"), universe] {
            assert_eq!(source.download(&name), Err(DownloadError::NotFound));
        }
    }
}
