use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::client::{Client, Progress};
use crate::digest::Digest;
use crate::error::ToolchainError;
use crate::platform::Platform;
use crate::unpack::unpack_without_links;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Download {
    pub(crate) name: String,
    pub(crate) version: String,
    platform: Option<String>,
    pub(crate) size: u64,
    pub(crate) digest: Digest,
    pub(crate) url: String,
}

impl Download {
    fn folder(&self) -> String {
        format!("{}-{}", self.name, self.version)
    }
}

/// `broken` makes the error from the number of a line that is not valid.
pub(crate) fn parse_list(
    text: &str,
    broken: fn(usize) -> ToolchainError,
) -> Result<Vec<Download>, ToolchainError> {
    let lines = text.lines().enumerate();
    lines
        .map(|(index, line)| (index, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(index, line)| parse_line(line).ok_or_else(|| broken(index + 1)))
        .collect()
}

fn parse_line(line: &str) -> Option<Download> {
    let parts: Vec<&str> = line.split(" | ").map(str::trim).collect();
    let [program, platform, size, digest, url] = parts.as_slice() else {
        return None;
    };
    let (name, version) = program.split_once(' ')?;
    Some(Download {
        name: name.to_owned(),
        version: version.to_owned(),
        platform: (*platform != "all").then(|| (*platform).to_owned()),
        size: size.parse().ok()?,
        digest: Digest::from_hex(digest)?,
        url: (*url).to_owned(),
    })
}

/// The programs from a list with fixed versions, each in its own folder.
#[derive(Debug, Clone)]
pub(crate) struct Store {
    pub(crate) root: PathBuf,
    pub(crate) downloads: Vec<Download>,
}

impl Store {
    pub(crate) fn new(
        root: impl Into<PathBuf>,
        mut downloads: Vec<Download>,
        platform: Platform,
    ) -> Self {
        let id = platform.id();
        downloads.retain(|download| download.platform.as_ref().is_none_or(|own| *own == id));
        let root = root.into();
        Self {
            root: std::path::absolute(&root).unwrap_or(root),
            downloads,
        }
    }

    pub(crate) fn download(&self, name: &str) -> Option<&Download> {
        self.downloads.iter().find(|download| download.name == name)
    }

    pub(crate) fn place(&self, download: &Download) -> PathBuf {
        self.root.join(download.folder())
    }

    pub(crate) fn temporary(&self, prefix: &str) -> Result<tempfile::TempDir, ToolchainError> {
        tempfile::Builder::new()
            .prefix(prefix)
            .tempdir_in(&self.root)
            .map_err(|error| io_error(&self.root, error))
    }

    /// Puts a prepared folder in its place, and removes the older versions. If a
    /// second Presswork was faster, its folder stays.
    pub(crate) fn keep(&self, folder: &Path, download: &Download) -> Result<(), ToolchainError> {
        let target = self.place(download);
        if fs::rename(folder, &target).is_err() && !has_files_of(&target, folder) {
            if target.exists() {
                fs::remove_dir_all(&target).map_err(|error| io_error(&target, error))?;
            }
            fs::rename(folder, &target).map_err(|error| io_error(&target, error))?;
        }
        self.remove_except(&download.name, Some(&target))
    }

    pub(crate) fn remove_all(&self, name: &str) -> Result<(), ToolchainError> {
        self.remove_except(name, None)
    }

    fn remove_except(&self, name: &str, kept: Option<&Path>) -> Result<(), ToolchainError> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Ok(());
        };
        let prefix = format!("{name}-");
        for entry in entries.flatten() {
            let is_kept = kept.is_some_and(|kept| kept == entry.path());
            if !is_kept && entry.file_name().to_string_lossy().starts_with(&prefix) {
                let path = entry.path();
                fs::remove_dir_all(&path).map_err(|error| io_error(&path, error))?;
            }
        }
        Ok(())
    }
}

/// Returns `true` if a folder has all files of a different folder.
fn has_files_of(folder: &Path, other: &Path) -> bool {
    let Ok(entries) = fs::read_dir(other) else {
        return false;
    };
    entries.flatten().all(|entry| {
        let own = folder.join(entry.file_name());
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            has_files_of(&own, &entry.path())
        } else {
            own.is_file()
        }
    })
}

pub(crate) async fn fetch(
    client: &Client,
    download: &Download,
    work: &Path,
    total: u64,
    done: u64,
    progress: &mut impl FnMut(Progress),
) -> Result<PathBuf, ToolchainError> {
    let name = download.url.rsplit('/').next().unwrap_or(&download.name);
    let archive = work.join(name);
    client
        .download(&download.url, &archive, |step| {
            progress(Progress {
                received: done + step.received,
                total: Some(total),
            });
        })
        .await?;
    let files = work.join(&download.name);
    let (target, published, file) = (files.clone(), download.digest, name.to_owned());
    tokio::task::spawn_blocking(move || {
        let actual = Digest::of_file(&archive).map_err(|error| io_error(&archive, error))?;
        if actual != published {
            return Err(ToolchainError::DigestMismatch {
                file,
                published: published.to_hex(),
                actual: actual.to_hex(),
            });
        }
        unpack_without_links(&archive, &target)?;
        fs::remove_file(&archive).map_err(|error| io_error(&archive, error))
    })
    .await
    .map_err(|error| ToolchainError::Interrupted(error.to_string()))??;
    Ok(files)
}

/// An archive usually has one folder that contains all its files.
pub(crate) fn single_folder(files: &Path) -> PathBuf {
    let mut entries = fs::read_dir(files).into_iter().flatten().flatten();
    match (entries.next(), entries.next()) {
        (Some(entry), None) if entry.path().is_dir() => entry.path(),
        _ => files.to_owned(),
    }
}

pub(crate) fn io_error(path: &Path, source: io::Error) -> ToolchainError {
    ToolchainError::Io {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fmt::Write as _;

    use sha2::{Digest as _, Sha256};

    use super::*;
    use crate::testing::{Route, serve};

    fn download(base: &str, file: &str, body: &[u8]) -> Download {
        let hex = Sha256::digest(body)
            .iter()
            .fold(String::new(), |mut hex, byte| {
                let _ = write!(hex, "{byte:02x}");
                hex
            });
        Download {
            name: file.split('.').next().unwrap_or(file).to_owned(),
            version: "9".to_owned(),
            platform: None,
            size: body.len() as u64,
            digest: Digest::from_hex(&hex).unwrap(),
            url: format!("{base}/{file}"),
        }
    }

    /// A server with these files, and the list with them. The name of a file
    /// starts with the name of its program, and the version is 9.
    pub(crate) fn serve_downloads(files: &[(&str, Vec<u8>)]) -> Vec<Download> {
        let mut downloads = Vec::new();
        serve(|base| {
            let routes = files.iter().map(|(file, body)| {
                downloads.push(download(base, file, body));
                Route::new(&format!("/{file}"), body.clone())
            });
            routes.collect()
        });
        downloads
    }

    fn prepared(root: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let folder = root.join(name);
        for (path, text) in files {
            let file = folder.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        folder
    }

    fn store(root: &Path) -> (Store, Download) {
        let program = download("http://example.com", "uv.whl", b"uv");
        let store = Store::new(root, vec![program.clone()], Platform::current());
        (store, program)
    }

    #[test]
    fn the_faster_one_of_two_installations_stays() {
        let root = tempfile::tempdir().unwrap();
        let (store, program) = store(root.path());
        let first = prepared(root.path(), ".first", &[("bin/uv", "first")]);
        let second = prepared(root.path(), ".second", &[("bin/uv", "second")]);

        store.keep(&first, &program).unwrap();
        store.keep(&second, &program).unwrap();

        let kept = store.place(&program).join("bin/uv");
        assert_eq!(fs::read_to_string(kept).unwrap(), "first");
    }

    #[test]
    fn a_folder_with_missing_files_gets_a_new_installation() {
        let root = tempfile::tempdir().unwrap();
        let (store, program) = store(root.path());
        prepared(root.path(), "uv-9", &[("bin/other", "")]);
        prepared(root.path(), "uv-8", &[("bin/uv", "old")]);
        let new = prepared(root.path(), ".new", &[("bin/uv", "new")]);

        store.keep(&new, &program).unwrap();

        let kept = store.place(&program).join("bin/uv");
        assert_eq!(fs::read_to_string(kept).unwrap(), "new");
        assert!(!root.path().join("uv-8").exists());
    }
}
