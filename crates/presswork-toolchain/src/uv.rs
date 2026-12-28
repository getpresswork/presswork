use std::fs;
use std::path::PathBuf;

use crate::client::{Client, Progress};
use crate::downloads::{Download, Store, fetch, io_error, parse_list};
use crate::error::ToolchainError;
use crate::platform::Platform;

const LIST: &str = include_str!("../uv.txt");
const UV: &str = "uv";

/// The program that installs Python and its packages for a project. The version is
/// fixed, so that each computer has the same one.
#[derive(Debug, Clone)]
pub struct Uv {
    store: Store,
}

impl Uv {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, ToolchainError> {
        let downloads = parse_list(LIST, ToolchainError::InvalidUvList)?;
        Ok(Self::with(root, downloads, Platform::current()))
    }

    fn with(root: impl Into<PathBuf>, downloads: Vec<Download>, platform: Platform) -> Self {
        Self {
            store: Store::new(root, downloads, platform),
        }
    }

    /// The path of the program. `None` if it is not installed.
    #[must_use]
    pub fn program(&self) -> Option<PathBuf> {
        let folder = self.store.place(self.store.download(UV)?);
        let program = folder.join(format!("{UV}{}", std::env::consts::EXE_SUFFIX));
        program.is_file().then_some(program)
    }

    /// The number of bytes that the installation downloads. `None` if there is no
    /// uv for this computer.
    #[must_use]
    pub fn missing_bytes(&self) -> Option<u64> {
        let download = self.store.download(UV)?;
        Some(match self.program() {
            Some(_) => 0,
            None => download.size,
        })
    }

    /// The version of the program.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        Some(self.store.download(UV)?.version.as_str())
    }

    pub fn remove(&self) -> Result<(), ToolchainError> {
        self.store.remove_all(UV)
    }

    /// Downloads uv, if it is not there, and gives its path.
    pub async fn install(
        &self,
        client: &Client,
        mut progress: impl FnMut(Progress),
    ) -> Result<PathBuf, ToolchainError> {
        if let Some(program) = self.program() {
            return Ok(program);
        }
        let download = self.store.download(UV).ok_or(ToolchainError::NoUv)?;
        let root = &self.store.root;
        fs::create_dir_all(root).map_err(|error| io_error(root, error))?;
        let work = self.store.temporary(".download-")?;
        let size = download.size;
        let files = fetch(client, download, work.path(), size, 0, &mut progress).await?;
        let scripts = format!("{UV}-{}.data/scripts", download.version);
        self.store.keep(&files.join(scripts), download)?;
        self.program().ok_or(ToolchainError::NoUv)
    }
}

/// Puts this script in the place of uv.
#[cfg(unix)]
#[cfg(any(test, feature = "testing"))]
pub fn install_fake_uv(root: &std::path::Path, script: &str) -> std::io::Result<Uv> {
    use std::os::unix::fs::PermissionsExt as _;

    let uv = Uv::new(root).map_err(std::io::Error::other)?;
    let missing = || std::io::Error::other("there is no uv for this computer");
    let folder = uv.store.place(uv.store.download(UV).ok_or_else(missing)?);
    fs::create_dir_all(&folder)?;
    let program = folder.join(UV);
    fs::write(&program, script)?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
    Ok(uv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::tests::serve_downloads;
    use crate::testing::{run, zip_file};

    fn uv(root: &std::path::Path) -> Uv {
        let folder = tempfile::tempdir().unwrap();
        let program = format!("uv-9.data/scripts/uv{}", std::env::consts::EXE_SUFFIX);
        let wheel = zip_file(
            folder.path(),
            &[(program.as_str(), b"uv"), ("uv/__init__.py", b"")],
        );
        let downloads = serve_downloads(&[("uv.whl", fs::read(wheel).unwrap())]);
        Uv::with(root, downloads, Platform::current())
    }

    #[test]
    fn the_list_has_a_program_for_each_supported_computer() {
        let downloads = parse_list(LIST, ToolchainError::InvalidUvList).unwrap();
        for (os, arch) in [
            ("linux", "x86_64"),
            ("linux", "aarch64"),
            ("linux", "riscv64"),
            ("macos", "x86_64"),
            ("macos", "aarch64"),
            ("windows", "x86_64"),
            ("windows", "aarch64"),
        ] {
            let uv = Uv::with("none", downloads.clone(), Platform::new(os, arch));
            assert!(uv.missing_bytes() > Some(10_000_000), "{os} {arch}");
            assert_eq!(uv.program(), None);
        }
    }

    #[test]
    fn the_installation_keeps_the_program_and_runs_one_time() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("uv-8")).unwrap();
        let uv = uv(root.path());
        let client = Client::new("Presswork tests").unwrap();
        let mut received = 0;

        let program = run(uv.install(&client, |step| received = step.received)).unwrap();

        assert_eq!(fs::read(&program).unwrap(), b"uv");
        assert!(received > 0);
        assert_eq!(uv.missing_bytes(), Some(0));
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
        let again = run(uv.install(&client, |_| panic!("the program is there")));
        assert_eq!(again.unwrap(), program);
        assert_eq!(uv.version(), Some("9"));
        uv.remove().unwrap();
        assert_eq!(uv.program(), None);
    }
}
