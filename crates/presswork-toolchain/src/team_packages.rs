//! The packages that an organization keeps on its server.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use presswork_api::TeamPackage;
use presswork_client::{Api, ClientError};
use presswork_package::PackageError;
use presswork_typst::{DownloadError, Downloader, PackageName};
use uuid::Uuid;

use crate::digest::Digest;
use crate::git_packages::GitPackages;
use crate::packages::{Failures, Packages, UNIVERSE, latest_of, valid_name, valid_version};

/// A book imports a package of a team in the same way as a package on this computer.
const LOCAL: &str = "local";

/// The packages of the organizations of a person on one server.
#[derive(Clone)]
pub struct TeamPackages {
    api: Api,
    token: String,
    /// Without a list, these are all organizations of the person.
    organizations: Option<Vec<Uuid>>,
    root: PathBuf,
    lock: Arc<Mutex<()>>,
    failures: Arc<Failures>,
}

impl std::fmt::Debug for TeamPackages {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TeamPackages")
            .field("api", &self.api.server())
            .field("token", &"[removed]")
            .field("organizations", &self.organizations)
            .field("root", &self.root)
            .field("lock", &self.lock)
            .field("failures", &self.failures)
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TeamPackageError {
    #[error(transparent)]
    Server(#[from] ClientError),
    #[error(transparent)]
    Package(#[from] PackageError),
    #[error("the archive from the server is not the archive of this package")]
    WrongArchive,
    #[error("{path}: {source}", path = path.display())]
    Io { path: PathBuf, source: io::Error },
}

impl TeamPackages {
    /// The name of the folder with the packages of all servers, in the data folder of
    /// Presswork.
    pub const FOLDER: &'static str = "team-packages";

    /// The folder `root` keeps the packages of all servers.
    #[must_use]
    pub fn new(api: Api, token: String, organizations: Vec<Uuid>, root: &Path) -> Self {
        Self {
            organizations: Some(organizations),
            ..Self::of_all(api, token, root)
        }
    }

    /// The packages of all organizations of the person. The server names them when a book
    /// needs a package that this computer does not have.
    #[must_use]
    pub fn of_all(api: Api, token: String, root: &Path) -> Self {
        let root = root.join(presswork_client::folder_name(api.server()));
        Self {
            api,
            token,
            organizations: None,
            root,
            lock: Arc::default(),
            failures: Arc::default(),
        }
    }

    /// Whether a different source for this person and these organizations is not necessary.
    #[must_use]
    pub fn is_for(&self, api: &Api, token: &str, organizations: &[Uuid]) -> bool {
        self.api.server() == api.server()
            && self.token == token
            && self.organizations.as_deref() == Some(organizations)
    }

    /// The folders in which Typst can find the packages that this computer has.
    pub fn folders(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.organizations
            .iter()
            .flatten()
            .map(|organization| self.root.join(organization.to_string()))
    }

    /// The folders of all organizations of which this computer has packages, on all servers.
    /// A book finds these packages without a server.
    #[must_use]
    pub fn kept(root: &Path) -> Vec<PathBuf> {
        inside(root)
            .iter()
            .flat_map(|server| inside(server))
            .collect()
    }

    /// The place of a package, if this computer has it.
    #[must_use]
    pub fn folder(&self, package: &TeamPackage) -> Option<PathBuf> {
        self.place(package).ok().filter(|folder| folder.is_dir())
    }

    /// The server gives the name and the version, so they can be a path to a different folder.
    fn place(&self, package: &TeamPackage) -> Result<PathBuf, PackageError> {
        if !valid_name(&package.name) {
            return Err(PackageError::InvalidName(package.name.clone()));
        }
        if !valid_version(&package.version) {
            return Err(PackageError::InvalidVersion(package.version.clone()));
        }
        Ok(self
            .root
            .join(package.organization_id.to_string())
            .join(LOCAL)
            .join(&package.name)
            .join(&package.version))
    }

    /// Gives the folder of the package, and downloads the package before if it is not here.
    pub async fn install(&self, package: &TeamPackage) -> Result<PathBuf, TeamPackageError> {
        let folder = self.place(package)?;
        if folder.is_dir() {
            return Ok(folder);
        }
        let archive = self.api.package_archive(&self.token, package.id).await?;
        if Digest::from_hex(&package.sha256) != Some(Digest::of_bytes(&archive)) {
            return Err(TeamPackageError::WrongArchive);
        }
        let manifest = presswork_package::read(archive.as_slice())?;
        if manifest.name != package.name || manifest.version != package.version {
            return Err(TeamPackageError::WrongArchive);
        }
        let failed = |path: &Path| {
            let path = path.to_path_buf();
            move |source| TeamPackageError::Io { path, source }
        };
        fs::create_dir_all(&self.root).map_err(failed(&self.root))?;
        let temporary = tempfile::Builder::new()
            .prefix(".download-")
            .tempdir_in(&self.root)
            .map_err(failed(&self.root))?;
        let files = temporary.path().join("files");
        presswork_package::unpack(archive.as_slice(), &files)?;
        if let Some(parent) = folder.parent() {
            fs::create_dir_all(parent).map_err(failed(parent))?;
        }
        match fs::rename(&files, &folder) {
            Ok(()) => Ok(folder),
            Err(_) if folder.is_dir() => Ok(folder),
            Err(source) => Err(failed(&folder)(source)),
        }
    }

    async fn asked(&self) -> Result<Vec<Uuid>, ClientError> {
        if let Some(organizations) = &self.organizations {
            return Ok(organizations.clone());
        }
        let memberships = self.api.organizations(&self.token).await?;
        Ok(memberships
            .into_iter()
            .map(|membership| membership.organization_id)
            .collect())
    }

    /// The first organization that has the package gives it.
    async fn find(&self, package: &PackageName) -> Result<PathBuf, DownloadError> {
        let failed = |error: &dyn std::fmt::Display| DownloadError::Failed(error.to_string());
        let mut latest = None;
        for organization in self.asked().await.map_err(|error| failed(&error))? {
            let packages = match self.api.packages(&self.token, organization).await {
                Ok(packages) => packages,
                // A server without this function has no packages.
                Err(ClientError::Status(404)) => continue,
                Err(ClientError::Refused { code, .. }) if code == "not_found" => continue,
                Err(error) => return Err(failed(&error)),
            };
            let versions = packages.iter().filter(|known| known.name == package.name);
            if let Some(found) = versions
                .clone()
                .find(|known| known.version == package.version)
            {
                return self.install(found).await.map_err(|error| failed(&error));
            }
            latest = latest.or_else(|| latest_of(versions.map(|known| known.version.as_str())));
        }
        Err(latest.map_or(DownloadError::NotFound, DownloadError::VersionNotFound))
    }
}

/// The folders in a folder. A download that is not complete has a hidden name.
fn inside(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    found.sort();
    found
}

impl Downloader for TeamPackages {
    fn download(&self, package: &PackageName) -> Result<PathBuf, DownloadError> {
        if package.namespace != LOCAL {
            return Err(DownloadError::NotFound);
        }
        let key = package.to_string();
        if let Some(failure) = self.failures.recent(&key, Instant::now()) {
            return Err(failure);
        }
        let _one_at_a_time = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| DownloadError::Failed(error.to_string()))
            .and_then(|runtime| runtime.block_on(self.find(package)));
        match &result {
            Ok(_) => tracing::info!(%package, "Package of the team downloaded"),
            Err(error) => tracing::warn!(%package, ?error, "The team has no such package"),
        }
        self.failures.remember(key, Instant::now(), &result);
        result
    }
}

/// Asks Typst Universe for its packages. The other packages come from the Git repositories of
/// the project, and then from the server of the team.
#[derive(Debug, Clone, Default)]
pub struct PackageSources {
    pub universe: Option<Packages>,
    pub git: Option<GitPackages>,
    pub team: Option<TeamPackages>,
}

impl PackageSources {
    fn git_source(&self, package: &PackageName) -> Option<&GitPackages> {
        self.git
            .as_ref()
            .filter(|git| git.repository(&package.name).is_some())
    }
}

impl Downloader for PackageSources {
    fn download(&self, package: &PackageName) -> Result<PathBuf, DownloadError> {
        let source: Option<&dyn Downloader> = if package.namespace == UNIVERSE {
            self.universe.as_ref().map(|source| source as _)
        } else if let Some(git) = self.git_source(package) {
            Some(git)
        } else {
            self.team.as_ref().map(|source| source as _)
        };
        source.map_or(Err(DownloadError::NotFound), |source| {
            source.download(package)
        })
    }
}

#[cfg(test)]
mod tests {
    use presswork_api::{Membership, Role};

    use super::*;
    use crate::testing::{Route, run, serve};

    const PRESS: Uuid = Uuid::from_u128(1);
    const GUILD: Uuid = Uuid::from_u128(2);

    /// A package of the press, and its archive.
    fn package(id: u128, name: &str, version: &str) -> (TeamPackage, Vec<u8>) {
        let folder = tempfile::tempdir().unwrap();
        let manifest = format!(
            "[package]\nname = \"{name}\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n"
        );
        fs::write(folder.path().join("typst.toml"), manifest).unwrap();
        fs::write(folder.path().join("lib.typ"), "#let sheet = [Paper]").unwrap();
        let (_, archive) = presswork_package::pack(folder.path()).unwrap();
        let package = TeamPackage {
            id: Uuid::from_u128(id),
            organization_id: PRESS,
            name: name.to_owned(),
            version: version.to_owned(),
            description: None,
            authors: Vec::new(),
            license: None,
            repository: None,
            compiler: None,
            size: archive.len() as u64,
            sha256: Digest::of_bytes(&archive).to_hex(),
            published_by_name: None,
            published_at: jiff::Timestamp::UNIX_EPOCH,
            is_archived: false,
        };
        (package, archive)
    }

    fn list(organization: Uuid, packages: &[&TeamPackage]) -> Route {
        Route::new(
            &format!("/api/v1/organizations/{organization}/packages"),
            serde_json::to_vec(packages).unwrap(),
        )
        .header("content-type", "application/json")
    }

    fn file(package: &TeamPackage, archive: &[u8]) -> Route {
        Route::new(&format!("/api/v1/packages/{}", package.id), archive)
    }

    fn team(server: &str, organizations: &[Uuid], root: &Path) -> TeamPackages {
        TeamPackages::new(
            Api::new(server).unwrap(),
            "pws_ann".to_owned(),
            organizations.to_vec(),
            root,
        )
    }

    fn name(package: &str) -> PackageName {
        let (name, version) = package.split_once(':').unwrap();
        PackageName {
            namespace: LOCAL.to_owned(),
            name: name.to_owned(),
            version: version.to_owned(),
        }
    }

    #[test]
    fn a_package_of_the_team_comes_from_the_server_and_stays_on_this_computer() {
        let root = tempfile::tempdir().unwrap();
        let (paper, archive) = package(7, "paper", "1.0.0");
        let server = serve(|_| vec![list(PRESS, &[&paper]), file(&paper, &archive)]);
        let team = team(&server, &[PRESS], root.path());
        assert_eq!(team.folder(&paper), None);

        let folder = team.download(&name("paper:1.0.0")).unwrap();

        assert!(folder.join("lib.typ").is_file());
        assert!(folder.starts_with(root.path()));
        assert_eq!(team.folder(&paper), Some(folder.clone()));
        let found = team
            .folders()
            .map(|root| root.join("local/paper/1.0.0"))
            .find(|place| place.is_dir());
        assert_eq!(found, Some(folder));
    }

    #[test]
    fn without_a_list_the_server_names_the_organizations_of_the_person() {
        let root = tempfile::tempdir().unwrap();
        let (paper, archive) = package(7, "paper", "1.0.0");
        let membership = Membership {
            organization_id: PRESS,
            name: "Field Press".to_owned(),
            role: Role::Member,
            role_name: None,
            permissions: None,
        };
        let server = serve(|_| {
            vec![
                Route::new(
                    "/api/v1/organizations",
                    serde_json::to_vec(&[membership]).unwrap(),
                )
                .header("content-type", "application/json"),
                list(PRESS, &[&paper]),
                file(&paper, &archive),
            ]
        });
        assert_eq!(TeamPackages::kept(root.path()), [] as [PathBuf; 0]);
        let api = Api::new(&server).unwrap();
        let team = TeamPackages::of_all(api, "pwt_ci".to_owned(), root.path());

        let folder = team.download(&name("paper:1.0.0")).unwrap();

        let kept = TeamPackages::kept(root.path());
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].join("local/paper/1.0.0"), folder);
    }

    #[test]
    fn the_second_organization_gives_what_the_first_one_does_not_have() {
        let root = tempfile::tempdir().unwrap();
        let (paper, archive) = package(7, "paper", "1.0.0");
        let server = serve(|_| {
            vec![
                list(GUILD, &[]),
                list(PRESS, &[&paper]),
                file(&paper, &archive),
            ]
        });

        let team = team(&server, &[GUILD, PRESS], root.path());

        assert!(team.download(&name("paper:1.0.0")).is_ok());
    }

    #[test]
    fn a_missing_version_gives_the_newest_one_and_an_older_server_has_no_packages() {
        let root = tempfile::tempdir().unwrap();
        let (old, _) = package(7, "paper", "1.9.0");
        let (new, _) = package(8, "paper", "1.10.0");
        let server = serve(|_| vec![list(PRESS, &[&old, &new])]);
        let asks = |organization, package: &str| {
            team(&server, &[organization], root.path())
                .download(&name(package))
                .unwrap_err()
        };

        assert_eq!(
            asks(PRESS, "paper:2.0.0"),
            DownloadError::VersionNotFound("1.10.0".to_owned())
        );
        assert_eq!(asks(PRESS, "ink:1.0.0"), DownloadError::NotFound);
        assert_eq!(asks(GUILD, "paper:1.9.0"), DownloadError::NotFound);
    }

    #[test]
    fn a_wrong_archive_and_a_name_that_is_a_path_leave_no_files() {
        let root = tempfile::tempdir().unwrap();
        let (paper, _) = package(7, "paper", "1.0.0");
        let (_, other) = package(8, "ink", "1.0.0");
        let same_digest = TeamPackage {
            sha256: Digest::of_bytes(&other).to_hex(),
            ..paper.clone()
        };
        let path = TeamPackage {
            name: "../../paper".to_owned(),
            ..paper.clone()
        };
        let server = serve(|_| vec![file(&paper, &other)]);
        let team = team(&server, &[PRESS], root.path());

        for wrong in [&paper, &same_digest] {
            let result = run(team.install(wrong));
            assert!(
                matches!(result, Err(TeamPackageError::WrongArchive)),
                "{result:?}"
            );
        }
        let result = run(team.install(&path));
        assert!(matches!(
            result,
            Err(TeamPackageError::Package(PackageError::InvalidName(_)))
        ));
        assert_eq!(team.folder(&path), None);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn each_source_gets_only_the_packages_that_it_can_have() {
        let root = tempfile::tempdir().unwrap();
        let (paper, archive) = package(7, "paper", "1.0.0");
        let server = serve(|_| vec![list(PRESS, &[&paper]), file(&paper, &archive)]);
        let sources = PackageSources {
            git: None,
            universe: None,
            team: Some(team(&server, &[PRESS], root.path())),
        };
        let from = |namespace: &str| {
            sources.download(&PackageName {
                namespace: namespace.to_owned(),
                ..name("paper:1.0.0")
            })
        };

        assert_eq!(from("preview"), Err(DownloadError::NotFound));
        assert_eq!(from("other"), Err(DownloadError::NotFound));
        assert!(from("local").is_ok());
        assert_eq!(
            PackageSources::default().download(&name("paper:1.0.0")),
            Err(DownloadError::NotFound)
        );
    }
}
