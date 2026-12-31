//! Makes and reads the archives of Typst packages. The server checks each archive with this
//! crate before it stores it, and the application checks it again before it writes a file.

mod archive;
mod draft;
mod manifest;

pub use archive::{pack, pack_files, read, unpack};
pub use draft::{Draft, draft, import_versions, is_source, version_range};
pub use manifest::{Manifest, version_numbers};

use std::io;
use std::path::PathBuf;

/// The largest archive, as on Typst Universe.
pub const MAX_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;
/// The largest size of all files of a package together.
pub const MAX_PACKAGE_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_FILES: usize = 10_000;
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

const MANIFEST: &str = "typst.toml";

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("the package has no file typst.toml")]
    NoManifest,
    #[error("typst.toml is not correct: {0}")]
    InvalidManifest(String),
    #[error("\"{0}\" is not a correct package name. Use small letters, digits, and hyphens")]
    InvalidName(String),
    #[error("\"{0}\" is not a correct version. Use three numbers, for example 1.0.0")]
    InvalidVersion(String),
    #[error("the package has no file {0}, which typst.toml gives as its entrypoint")]
    NoEntrypoint(String),
    #[error("a pattern in the exclude list of typst.toml is not correct: {0}")]
    InvalidPattern(String),
    #[error("the archive has an entry that is not safe: {0}")]
    UnsafeEntry(String),
    #[error("the package is too large. The limits are {files} files and {} MiB", bytes / 1024 / 1024)]
    TooLarge { files: usize, bytes: u64 },
    #[error("the archive is not complete or has an error: {0}")]
    BrokenArchive(String),
    #[error("{path}: {source}", path = path.display())]
    Io { path: PathBuf, source: io::Error },
}

impl PackageError {
    fn too_large() -> Self {
        Self::TooLarge {
            files: MAX_FILES,
            bytes: MAX_PACKAGE_BYTES,
        }
    }
}
