use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use ignore::WalkBuilder;
use ignore::overrides::OverrideBuilder;

use crate::draft::PROJECT;
use crate::manifest::Manifest;
use crate::{MANIFEST, MAX_FILES, MAX_MANIFEST_BYTES, MAX_PACKAGE_BYTES, PackageError};

/// The facts of the package in a folder, and its archive. The archive has no hidden files, no
/// files that a `.gitignore` file names, no files of the `exclude` list in `typst.toml`, and
/// not the project file of Presswork.
/// The same files always give the same archive.
pub fn pack(folder: &Path) -> Result<(Manifest, Vec<u8>), PackageError> {
    pack_files(folder, |_| true)
}

/// As [`pack`], but only with the files that `belongs` accepts. Its argument is the path in the
/// folder.
pub fn pack_files(
    folder: &Path,
    belongs: impl Fn(&Path) -> bool,
) -> Result<(Manifest, Vec<u8>), PackageError> {
    let manifest = match fs::read_to_string(folder.join(MANIFEST)) {
        Ok(text) => Manifest::parse(&text)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(PackageError::NoManifest);
        }
        Err(source) => return Err(io_error(&folder.join(MANIFEST))(source)),
    };
    let mut files = files_of(folder, &manifest)?;
    files.retain(|path| belongs(path));
    if !files.contains(&PathBuf::from(&manifest.entrypoint)) {
        return Err(PackageError::NoEntrypoint(manifest.entrypoint));
    }
    let mut size = 0;
    let mut archive = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::default()));
    for path in &files {
        let place = folder.join(path);
        let failed = io_error(&place);
        let content = fs::read(&place).map_err(&failed)?;
        size += content.len() as u64;
        if size > MAX_PACKAGE_BYTES {
            return Err(PackageError::too_large());
        }
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        let name = path.to_string_lossy().replace('\\', "/");
        archive
            .append_data(&mut header, name, content.as_slice())
            .map_err(&failed)?;
    }
    let bytes = archive
        .into_inner()
        .and_then(GzEncoder::finish)
        .map_err(io_error(folder))?;
    Ok((manifest, bytes))
}

/// The files for the archive, relative to the folder.
fn files_of(folder: &Path, manifest: &Manifest) -> Result<Vec<PathBuf>, PackageError> {
    let invalid = |error: ignore::Error| PackageError::InvalidPattern(error.to_string());
    let mut excluded = OverrideBuilder::new(folder);
    for pattern in &manifest.exclude {
        excluded.add(&format!("!{pattern}")).map_err(invalid)?;
    }
    let walk = WalkBuilder::new(folder)
        .overrides(excluded.build().map_err(invalid)?)
        .parents(false)
        .git_global(false)
        .require_git(false)
        .sort_by_file_path(Ord::cmp)
        .build();
    let mut files = Vec::new();
    for entry in walk {
        let entry = entry.map_err(|error| PackageError::Io {
            path: folder.to_owned(),
            source: io::Error::other(error.to_string()),
        })?;
        let is_file = entry.file_type().is_some_and(|kind| kind.is_file());
        let Some(path) = entry.path().strip_prefix(folder).ok().filter(|_| is_file) else {
            continue;
        };
        if path == Path::new(PROJECT) {
            continue;
        }
        if files.len() == MAX_FILES {
            return Err(PackageError::too_large());
        }
        files.push(path.to_owned());
    }
    Ok(files)
}

/// Reads the full archive and gives the facts of its package. An archive with a dangerous
/// entry, without `typst.toml`, or without its entrypoint gives an error.
pub fn read(archive: impl Read) -> Result<Manifest, PackageError> {
    let mut manifest = None;
    let mut files = Vec::new();
    for_each_file(archive, |path, content| {
        if path == Path::new(MANIFEST) {
            let mut text = String::new();
            content
                .take(MAX_MANIFEST_BYTES)
                .read_to_string(&mut text)
                .map_err(|error| PackageError::InvalidManifest(error.to_string()))?;
            manifest = Some(Manifest::parse(&text)?);
        } else {
            io::copy(content, &mut io::sink()).map_err(|error| broken(&error))?;
        }
        files.push(path.to_owned());
        Ok(())
    })?;
    let manifest = manifest.ok_or(PackageError::NoManifest)?;
    if files.contains(&PathBuf::from(&manifest.entrypoint)) {
        Ok(manifest)
    } else {
        Err(PackageError::NoEntrypoint(manifest.entrypoint))
    }
}

/// Writes the files of an archive into a folder.
pub fn unpack(archive: impl Read, folder: &Path) -> Result<(), PackageError> {
    for_each_file(archive, |path, content| {
        let place = folder.join(path);
        let failed = io_error(&place);
        if let Some(parent) = place.parent() {
            fs::create_dir_all(parent).map_err(&failed)?;
        }
        let mut file = File::create(&place).map_err(&failed)?;
        io::copy(content, &mut file).map_err(&failed)?;
        file.flush().map_err(&failed)
    })
}

/// Only regular files with a path inside the package are possible. The sum of the bytes is the
/// real one, and not the one that the archive names.
pub(crate) fn for_each_file(
    archive: impl Read,
    mut read: impl FnMut(&Path, &mut dyn Read) -> Result<(), PackageError>,
) -> Result<(), PackageError> {
    let mut archive = tar::Archive::new(GzDecoder::new(archive));
    let mut left = MAX_PACKAGE_BYTES;
    let mut count = 0;
    for entry in archive.entries().map_err(|error| broken(&error))? {
        let entry = entry.map_err(|error| broken(&error))?;
        let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        match entry.header().entry_type() {
            tar::EntryType::Directory | tar::EntryType::XGlobalHeader => continue,
            tar::EntryType::Regular => {}
            _ => return Err(PackageError::UnsafeEntry(name)),
        }
        let path = inside(&name)?;
        count += 1;
        if count > MAX_FILES || entry.size() > left {
            return Err(PackageError::too_large());
        }
        left -= entry.size();
        let size = entry.size();
        read(&path, &mut entry.take(size))?;
    }
    Ok(())
}

fn inside(name: &str) -> Result<PathBuf, PackageError> {
    let refused = || PackageError::UnsafeEntry(name.to_owned());
    if name.contains(['\\', ':', '\0']) {
        return Err(refused());
    }
    let mut path = PathBuf::new();
    for component in Path::new(name).components() {
        match component {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            _ => return Err(refused()),
        }
    }
    if path.as_os_str().is_empty() {
        return Err(refused());
    }
    Ok(path)
}

fn broken(error: &io::Error) -> PackageError {
    PackageError::BrokenArchive(error.to_string())
}

fn io_error(path: &Path) -> impl Fn(io::Error) -> PackageError {
    let path = path.to_path_buf();
    move |source| PackageError::Io {
        path: path.clone(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    const LIBRARY: &str = "#let sheet = [Laid paper]";

    fn package(more: &str, files: &[&str]) -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join(MANIFEST),
            format!(
                "[package]\nname = \"paper\"\nversion = \"1.2.0\"\nentrypoint = \"src/lib.typ\"\n{more}"
            ),
        )
        .unwrap();
        for file in files {
            let place = folder.path().join(file);
            fs::create_dir_all(place.parent().unwrap()).unwrap();
            fs::write(place, LIBRARY).unwrap();
        }
        folder
    }

    fn names(archive: &[u8]) -> Vec<String> {
        let mut names = Vec::new();
        for_each_file(archive, |path, _| {
            names.push(path.to_string_lossy().replace('\\', "/"));
            Ok(())
        })
        .unwrap();
        names
    }

    fn archive(entries: &[(&str, tar::EntryType)]) -> Vec<u8> {
        let mut archive = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (name, kind) in entries {
            let mut header = tar::Header::new_gnu();
            // `set_path` refuses the names that these tests need.
            header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
            header.set_size(0);
            header.set_entry_type(*kind);
            header.set_cksum();
            archive.append(&header, io::empty()).unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn a_folder_comes_back_from_its_archive() {
        let folder = package("", &["src/lib.typ", "README.md"]);
        let target = tempfile::tempdir().unwrap();

        let (packed, bytes) = pack(folder.path()).unwrap();
        unpack(bytes.as_slice(), target.path()).unwrap();

        assert_eq!(packed.name, "paper");
        assert_eq!(read(bytes.as_slice()).unwrap().version, "1.2.0");
        assert_eq!(names(&bytes), ["README.md", "src/lib.typ", "typst.toml"]);
        assert_eq!(
            fs::read_to_string(target.path().join("src/lib.typ")).unwrap(),
            LIBRARY
        );
    }

    #[test]
    fn the_archive_leaves_out_what_a_reader_does_not_need() {
        let folder = package(
            "exclude = [\"docs/*.pdf\", \"/tests\"]",
            &[
                "src/lib.typ",
                "docs/manual.pdf",
                "docs/manual.typ",
                "tests/one.typ",
                "build/out.typ",
                ".git/config",
            ],
        );
        fs::write(folder.path().join(".gitignore"), "build/\n").unwrap();

        let (_, bytes) = pack(folder.path()).unwrap();

        assert_eq!(
            names(&bytes),
            ["docs/manual.typ", "src/lib.typ", "typst.toml"]
        );
    }

    #[test]
    fn a_file_that_does_not_belong_to_the_package_stays_out() {
        let folder = package("", &["src/lib.typ", "example.pdf"]);
        let export = Path::new("example.pdf");

        let (_, archive) = pack_files(folder.path(), |path| path != export).unwrap();

        assert_eq!(names(&archive), ["src/lib.typ", "typst.toml"]);
    }

    #[test]
    fn the_same_files_give_the_same_archive() {
        let pack = || {
            let folder = package("", &["src/lib.typ", "b.typ", "a.typ"]);
            pack(folder.path()).unwrap().1
        };

        assert_eq!(pack(), pack());
    }

    #[test]
    fn a_folder_without_a_manifest_or_an_entrypoint_is_not_a_package() {
        let empty = tempfile::tempdir().unwrap();
        assert!(matches!(pack(empty.path()), Err(PackageError::NoManifest)));

        let folder = package("", &[]);
        assert!(matches!(
            pack(folder.path()),
            Err(PackageError::NoEntrypoint(name)) if name == "src/lib.typ"
        ));

        let folder = package("exclude = [\"src\"]", &["src/lib.typ"]);
        assert!(matches!(
            pack(folder.path()),
            Err(PackageError::NoEntrypoint(_))
        ));
    }

    #[test]
    fn an_entry_outside_the_package_is_refused_and_writes_nothing() {
        use tar::EntryType::{Link, Regular, Symlink};
        let place = tempfile::tempdir().unwrap();
        let target = place.path().join("target");
        for (name, kind) in [
            ("../evil.typ", Regular),
            ("/etc/evil.typ", Regular),
            ("a/../../evil.typ", Regular),
            ("c:evil.typ", Regular),
            ("a\\evil.typ", Regular),
            ("link", Symlink),
            ("link", Link),
        ] {
            let bytes = archive(&[(name, kind)]);

            assert!(
                matches!(read(bytes.as_slice()), Err(PackageError::UnsafeEntry(_))),
                "{name}"
            );
            assert!(unpack(bytes.as_slice(), &target).is_err(), "{name}");
        }
        assert!(!target.exists());
        assert!(!place.path().join("evil.typ").exists());
    }

    #[test]
    fn an_archive_with_too_many_files_is_refused() {
        let names: Vec<String> = (0..=MAX_FILES)
            .map(|number| format!("{number}.typ"))
            .collect();
        let entries: Vec<_> = names
            .iter()
            .map(|name| (name.as_str(), tar::EntryType::Regular))
            .collect();

        assert!(matches!(
            read(archive(&entries).as_slice()),
            Err(PackageError::TooLarge { .. })
        ));
    }

    #[test]
    fn an_archive_that_grows_too_large_is_refused() {
        let mut header = tar::Header::new_gnu();
        header.set_path("large.typ").unwrap();
        header.set_size(MAX_PACKAGE_BYTES + 1);
        header.set_cksum();
        let mut gz = GzEncoder::new(Vec::new(), Compression::fast());
        gz.write_all(header.as_bytes()).unwrap();

        assert!(matches!(
            read(gz.finish().unwrap().as_slice()),
            Err(PackageError::TooLarge { .. })
        ));
    }

    #[test]
    fn a_file_that_is_no_archive_gives_an_error() {
        assert!(matches!(
            read("not an archive".as_bytes()),
            Err(PackageError::BrokenArchive(_))
        ));
        let folder = package("", &["src/lib.typ"]);
        let (_, bytes) = pack(folder.path()).unwrap();
        assert!(read(&bytes[..bytes.len() / 2]).is_err());
    }
}
