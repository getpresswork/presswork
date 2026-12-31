use serde::Deserialize;

use crate::PackageError;

/// The facts about a package in its `typst.toml` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub entrypoint: String,
    pub description: Option<String>,
    pub authors: Vec<String>,
    pub license: Option<String>,
    pub repository: Option<String>,
    /// The oldest version of Typst that the package needs.
    pub compiler: Option<String>,
    pub(crate) exclude: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    package: Package,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    version: String,
    entrypoint: String,
    description: Option<String>,
    #[serde(default)]
    authors: Vec<String>,
    license: Option<String>,
    repository: Option<String>,
    homepage: Option<String>,
    compiler: Option<String>,
    #[serde(default)]
    exclude: Vec<String>,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, PackageError> {
        let File { package } = toml::from_str(text)
            .map_err(|error| PackageError::InvalidManifest(error.message().to_owned()))?;
        if !is_name(&package.name) {
            return Err(PackageError::InvalidName(package.name));
        }
        if !is_version(&package.version) {
            return Err(PackageError::InvalidVersion(package.version));
        }
        Ok(Self {
            name: package.name,
            version: package.version,
            entrypoint: package.entrypoint,
            description: package.description,
            authors: package.authors,
            license: package.license,
            repository: package.repository.or(package.homepage),
            compiler: package.compiler,
            exclude: package.exclude,
        })
    }
}

/// The name is a folder on each computer. Thus, two names that differ only in the case of a
/// letter are not possible.
fn is_name(name: &str) -> bool {
    name.len() <= 100
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .chars()
            .all(|one| one.is_ascii_lowercase() || one.is_ascii_digit() || matches!(one, '-' | '_'))
}

fn is_version(version: &str) -> bool {
    version_numbers(version).is_some()
}

/// The three numbers of a version. Typst reads each of them as a `u32`.
#[must_use]
pub fn version_numbers(version: &str) -> Option<[u32; 3]> {
    let parsed = semver::Version::parse(version).ok()?;
    if !parsed.pre.is_empty() || !parsed.build.is_empty() {
        return None;
    }
    let number = |number| u32::try_from(number).ok();
    Some([
        number(parsed.major)?,
        number(parsed.minor)?,
        number(parsed.patch)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(name: &str, version: &str) -> String {
        format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n")
    }

    #[test]
    fn a_manifest_gives_the_facts_of_the_package() {
        let more = "description = \"Paper of the press.\"\nauthors = [\"Ann\"]\nlicense = \"MIT\"\n\
                    homepage = \"https://example.org\"\ncompiler = \"0.15.0\"\n";

        let manifest = Manifest::parse(&(text("paper", "1.2.0") + more)).unwrap();

        assert_eq!(manifest.name, "paper");
        assert_eq!(manifest.version, "1.2.0");
        assert_eq!(manifest.entrypoint, "lib.typ");
        assert_eq!(manifest.description.as_deref(), Some("Paper of the press."));
        assert_eq!(manifest.authors, ["Ann"]);
        assert_eq!(manifest.license.as_deref(), Some("MIT"));
        assert_eq!(manifest.repository.as_deref(), Some("https://example.org"));
        assert_eq!(manifest.compiler.as_deref(), Some("0.15.0"));
    }

    #[test]
    fn a_name_or_a_version_that_is_not_correct_is_refused() {
        for name in ["", "Paper", "1paper", "a/b", "..", "pa per", "é"] {
            let result = Manifest::parse(&text(name, "1.0.0"));
            assert!(
                matches!(result, Err(PackageError::InvalidName(_))),
                "{name}"
            );
        }
        for version in [
            "1",
            "1.0",
            "1.0.0-beta",
            "01.0.0",
            "4294967296.0.0",
            "1.0.0/..",
            "",
        ] {
            let result = Manifest::parse(&text("paper", version));
            assert!(
                matches!(result, Err(PackageError::InvalidVersion(_))),
                "{version}"
            );
        }
        assert!(matches!(
            Manifest::parse("[package]\nname = \"paper\"\n"),
            Err(PackageError::InvalidManifest(_))
        ));
    }
}
