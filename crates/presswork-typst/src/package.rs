use std::path::{Path, PathBuf};
use std::{fmt, fs};

use typst::syntax::package::{PackageInfo, PackageManifest, PackageSpec};

pub(crate) const PACKAGE_MANIFEST: &str = "typst.toml";
/// The namespace of the packages of the person.
pub const LOCAL_NAMESPACE: &str = "local";
pub(crate) const UNIVERSE: &str = "preview";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageName {
    pub namespace: String,
    pub name: String,
    pub version: String,
}

impl fmt::Display for PackageName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "@{}/{}:{}",
            self.namespace, self.name, self.version
        )
    }
}

impl From<&PackageSpec> for PackageName {
    fn from(spec: &PackageSpec) -> Self {
        Self {
            namespace: spec.namespace.to_string(),
            name: spec.name.to_string(),
            version: spec.version.to_string(),
        }
    }
}

/// A package on this computer that is not from Typst Universe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnPackage {
    pub name: PackageName,
    pub folder: PathBuf,
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub license: Option<String>,
    pub repository: Option<String>,
    /// The oldest version of Typst that the package needs.
    pub compiler: Option<String>,
}

impl OwnPackage {
    /// Reads a folder that is a package. The error describes what is wrong with its
    /// `typst.toml`.
    pub fn read(folder: &Path) -> Result<Self, String> {
        let manifest = read_manifest(folder)?;
        Ok(Self::new(LOCAL_NAMESPACE, folder, manifest))
    }

    fn new(namespace: &str, folder: &Path, package: PackageInfo) -> Self {
        Self {
            name: PackageName {
                namespace: namespace.to_owned(),
                name: package.name.to_string(),
                version: package.version.to_string(),
            },
            folder: folder.to_path_buf(),
            description: package.description.map(Into::into),
            authors: package.authors.into_iter().map(Into::into).collect(),
            license: package.license.map(Into::into),
            repository: package.repository.or(package.homepage).map(Into::into),
            compiler: package.compiler.map(|version| version.to_string()),
        }
    }
}

fn read_manifest(folder: &Path) -> Result<PackageInfo, String> {
    let text =
        fs::read_to_string(folder.join(PACKAGE_MANIFEST)).map_err(|error| error.to_string())?;
    parse_manifest(&text)
}

pub(crate) fn parse_manifest(text: &str) -> Result<PackageInfo, String> {
    toml::from_str::<PackageManifest>(text)
        .map(|manifest| manifest.package)
        .map_err(|error| error.message().to_owned())
}

pub(crate) fn package_in(folder: &Path) -> Option<PackageInfo> {
    read_manifest(folder).ok()
}

/// The packages in these folders, without the packages from Typst Universe. If a
/// package is there two times, the list has the one that a document gets.
#[must_use]
pub fn own_packages(folders: &[PathBuf]) -> Vec<OwnPackage> {
    let mut found: Vec<OwnPackage> = Vec::new();
    let mut add = |package: OwnPackage| {
        if !found.iter().any(|known| known.name == package.name) {
            found.push(package);
        }
    };
    for folder in folders {
        if folder.join(PACKAGE_MANIFEST).is_file() {
            OwnPackage::read(folder).ok().into_iter().for_each(&mut add);
            continue;
        }
        for namespace in folders_in(folder) {
            let Some(name) = namespace.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if name == UNIVERSE || name.starts_with('.') {
                continue;
            }
            for version in folders_in(&namespace)
                .iter()
                .flat_map(|one| folders_in(one))
            {
                let package = package_in(&version)
                    .map(|package| OwnPackage::new(name, &version, package))
                    .filter(is_at_its_place);
                package.into_iter().for_each(&mut add);
            }
        }
    }
    found
}

/// The folder of a package, if it is on this computer.
#[must_use]
pub fn find_package(folders: &[PathBuf], name: &PackageName) -> Option<PathBuf> {
    let relative = Path::new(&name.namespace)
        .join(&name.name)
        .join(&name.version);
    folders.iter().find_map(|folder| {
        if folder.join(PACKAGE_MANIFEST).is_file() {
            return OwnPackage::read(folder)
                .is_ok_and(|package| package.name == *name)
                .then(|| folder.clone());
        }
        let folder = folder.join(&relative);
        folder.is_dir().then_some(folder)
    })
}

/// A document finds a package by the names of its folders.
fn is_at_its_place(package: &OwnPackage) -> bool {
    package
        .folder
        .ends_with(Path::new(&package.name.name).join(&package.name.version))
}

fn folders_in(folder: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    folders
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    NotFound,
    VersionNotFound(String),
    Failed(String),
}

pub trait Downloader: Send + Sync + fmt::Debug {
    fn download(&self, package: &PackageName) -> Result<PathBuf, DownloadError>;
}

#[must_use]
pub fn package_cache() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|folders| folders.cache_dir().join("typst").join("packages"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_name_has_the_form_of_an_import() {
        let package = PackageName {
            namespace: "preview".to_owned(),
            name: "cetz".to_owned(),
            version: "0.3.4".to_owned(),
        };

        assert_eq!(package.to_string(), "@preview/cetz:0.3.4");
    }

    fn write(folder: &Path, name: &str, version: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(
            folder.join(PACKAGE_MANIFEST),
            format!(
                "[package]\nname = \"{name}\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n\
                 description = \"Paper of the press.\"\nauthors = [\"Ann\"]\ncompiler = \"0.15.0\"\n"
            ),
        )
        .unwrap();
    }

    fn names(folders: &[PathBuf]) -> Vec<String> {
        own_packages(folders)
            .iter()
            .map(|package| package.name.to_string())
            .collect()
    }

    #[test]
    fn the_own_packages_come_from_a_package_folder_and_from_the_folders_of_typst() {
        let place = tempfile::tempdir().unwrap();
        let (own, typst) = (place.path().join("work"), place.path().join("typst"));
        write(&own, "letterhead", "1.1.0");
        write(&typst.join("local/letterhead/1.0.0"), "letterhead", "1.0.0");
        write(&typst.join("local/letterhead/1.1.0"), "letterhead", "1.1.0");
        write(&typst.join("press/paper/2.0.0"), "paper", "2.0.0");
        write(&typst.join("preview/cetz/0.3.4"), "cetz", "0.3.4");

        let packages = own_packages(&[own.clone(), typst.clone()]);

        assert_eq!(
            names(&[own.clone(), typst]),
            [
                "@local/letterhead:1.1.0",
                "@local/letterhead:1.0.0",
                "@press/paper:2.0.0"
            ]
        );
        assert_eq!(packages[0].folder, own);
        assert_eq!(
            packages[0].description.as_deref(),
            Some("Paper of the press.")
        );
        assert_eq!(packages[0].authors, ["Ann"]);
        assert_eq!(packages[0].compiler.as_deref(), Some("0.15.0"));
    }

    #[test]
    fn a_package_is_found_in_its_own_folder_and_in_the_folders_of_typst() {
        let place = tempfile::tempdir().unwrap();
        let (own, typst) = (place.path().join("work"), place.path().join("typst"));
        let installed = typst.join("local/letterhead/1.0.0");
        write(&own, "letterhead", "1.1.0");
        write(&installed, "letterhead", "1.0.0");
        let folders = [own.clone(), typst];
        let find = |version: &str| {
            find_package(
                &folders,
                &PackageName {
                    namespace: "local".to_owned(),
                    name: "letterhead".to_owned(),
                    version: version.to_owned(),
                },
            )
        };

        assert_eq!(find("1.1.0"), Some(own));
        assert_eq!(find("1.0.0"), Some(installed));
        assert_eq!(find("2.0.0"), None);
    }

    #[test]
    fn a_folder_with_a_different_version_is_not_in_the_list() {
        let place = tempfile::tempdir().unwrap();
        write(&place.path().join("local/paper/1.0.0"), "paper", "2.0.0");
        fs::create_dir_all(place.path().join("local/empty/1.0.0")).unwrap();

        assert_eq!(names(&[place.path().to_path_buf()]), Vec::<String>::new());
    }

    #[test]
    fn a_folder_that_is_no_package_tells_why() {
        let folder = tempfile::tempdir().unwrap();
        assert!(OwnPackage::read(folder.path()).is_err());

        fs::write(
            folder.path().join(PACKAGE_MANIFEST),
            "[package]\nname = \"paper\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();

        let error = OwnPackage::read(folder.path()).unwrap_err();
        assert!(error.contains("entrypoint"), "{error}");
    }
}
