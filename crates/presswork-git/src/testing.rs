//! Repositories for tests, in folders of this computer.

use std::io;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use crate::Address;

#[derive(Debug)]
pub struct TestRepository {
    folder: TempDir,
}

impl TestRepository {
    pub fn new() -> io::Result<Self> {
        let repository = Self {
            folder: tempfile::tempdir()?,
        };
        repository.git(&["init", "--quiet"])?;
        Ok(repository)
    }

    /// A repository with a Typst package, which has one tag for each version.
    pub fn of_package(name: &str, versions: &[&str]) -> io::Result<Self> {
        let repository = Self::new()?;
        for version in versions {
            repository.add_package(name, version, &format!("v{version}"))?;
        }
        Ok(repository)
    }

    /// Adds a version of a Typst package. Its `lib.typ` has the text `made` with the version.
    pub fn add_package(&self, name: &str, version: &str, tag: &str) -> io::Result<()> {
        let manifest = format!(
            "[package]\nname = \"{name}\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n\
             description = \"The {name} of the press.\"\n"
        );
        let library = format!("#let made = \"{version}\"");
        self.commit(
            &[
                ("typst.toml", &manifest),
                ("lib.typ", &library),
                ("README.md", "Use it for each letter."),
            ],
            tag,
        )
    }

    /// Writes the files, and adds a commit with a tag.
    pub fn commit(&self, files: &[(&str, &str)], tag: &str) -> io::Result<()> {
        for (name, text) in files {
            std::fs::write(self.path().join(name), text)?;
        }
        self.git(&["add", "."])?;
        self.git(&["commit", "--quiet", "--message", tag])?;
        self.git(&["tag", tag])
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    #[must_use]
    pub fn address(&self) -> Address {
        Address::of_folder(self.path())
    }

    fn git(&self, arguments: &[&str]) -> io::Result<()> {
        let done = Command::new("git")
            .args(["-c", "user.name=Ann", "-c", "user.email=ann@example.org"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(["-c", "core.autocrlf=false", "-c", "core.hooksPath="])
            .args(arguments)
            .current_dir(self.path())
            .output()?;
        if done.status.success() {
            Ok(())
        } else {
            Err(io::Error::other(
                String::from_utf8_lossy(&done.stderr).into_owned(),
            ))
        }
    }
}
