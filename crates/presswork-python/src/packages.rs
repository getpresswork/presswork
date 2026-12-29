use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use presswork_typst::{Downloader, PackageName, package_folders};

const DEPTH: usize = 12;
const LARGEST: u64 = 16 * 1024 * 1024;
const DOWNLOADED: &str = "preview";

/// Downloads the Typst packages that the files of a project name, and the packages that
/// these packages use. The tests run without the network, so they cannot do this. If a
/// download fails, the test that needs the package tells the person.
pub(crate) fn download(root: &Path, downloader: &dyn Downloader) {
    let mut known = BTreeSet::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let mut names = BTreeSet::new();
        collect(&folder, DEPTH, &mut names);
        for name in names.difference(&known.clone()) {
            known.insert(name.clone());
            if let Some(package) = package(name) {
                folders.extend(place(&package, downloader));
            }
        }
    }
}

fn place(package: &PackageName, downloader: &dyn Downloader) -> Option<PathBuf> {
    let relative = Path::new(&package.namespace)
        .join(&package.name)
        .join(&package.version);
    package_folders()
        .into_iter()
        .map(|folder| folder.join(&relative))
        .find(|folder| folder.is_dir())
        .or_else(|| (package.namespace == DOWNLOADED).then(|| downloader.download(package).ok())?)
}

/// Finds the names in all Typst and Python files of a folder.
fn collect(folder: &Path, depth: usize, names: &mut BTreeSet<String>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(facts) = entry.metadata() else {
            continue;
        };
        let path = entry.path();
        let is_hidden = entry.file_name().to_string_lossy().starts_with('.');
        if facts.is_dir() && !is_hidden && depth > 0 {
            collect(&path, depth - 1, names);
        }
        let is_source = path
            .extension()
            .is_some_and(|end| end == "typ" || end == "py");
        if facts.is_file() && is_source && facts.len() < LARGEST {
            names.extend(names_in(&fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// Each `namespace/name:1.0.0` after an `@`.
fn names_in(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split('@').skip(1).filter_map(|rest| {
        let is_part = |sign: char| sign.is_ascii_alphanumeric() || "-_/:.".contains(sign);
        let end = rest.find(|sign| !is_part(sign)).unwrap_or(rest.len());
        let name = rest[..end].trim_end_matches('.');
        package(name).map(|_| name.to_owned())
    })
}

fn package(name: &str) -> Option<PackageName> {
    let (namespace, rest) = name.split_once('/')?;
    let (name, version) = rest.split_once(':')?;
    let is_name = |part: &str| {
        part.starts_with(|sign: char| sign.is_ascii_alphabetic()) && !part.contains(['/', ':', '.'])
    };
    let numbers: Vec<&str> = version.split('.').collect();
    let is_version = numbers.len() == 3 && numbers.iter().all(|part| part.parse::<u32>().is_ok());
    (is_name(namespace) && is_name(name) && is_version).then(|| PackageName {
        namespace: namespace.to_owned(),
        name: name.to_owned(),
        version: version.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use presswork_typst::DownloadError;

    use super::*;

    /// Gives packages from a folder.
    #[derive(Debug)]
    struct Server {
        folder: PathBuf,
        asked: Mutex<Vec<String>>,
    }

    impl Downloader for Server {
        fn download(&self, package: &PackageName) -> Result<PathBuf, DownloadError> {
            self.asked.lock().unwrap().push(package.to_string());
            let folder = self.folder.join(&package.name);
            folder
                .is_dir()
                .then_some(folder)
                .ok_or(DownloadError::NotFound)
        }
    }

    #[test]
    fn the_tests_get_the_packages_and_the_packages_of_these() {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in [
            (
                "book/tests/test_a.py",
                "'#import \"@preview/zz-ink:1.0.0\"'",
            ),
            ("book/.hidden/a.typ", "#import \"@preview/zz-hidden:1.0.0\""),
            (
                "server/zz-ink/lib.typ",
                "#import \"@preview/zz-paper:2.1.0\": *",
            ),
            (
                "server/zz-paper/lib.typ",
                "#import \"@preview/zz-ink:1.0.0\": *",
            ),
        ] {
            let file = folder.path().join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        let server = Server {
            folder: folder.path().join("server"),
            asked: Mutex::default(),
        };

        download(&folder.path().join("book"), &server);

        let asked = server.asked.into_inner().unwrap();
        assert_eq!(asked, ["@preview/zz-ink:1.0.0", "@preview/zz-paper:2.1.0"]);
    }

    #[test]
    fn only_a_full_name_is_a_package() {
        let text = "ann@example.com @preview/a:1.0 @preview/b-c:0.1.2. @local/d:1.2.3 \
                    @preview/../e:1.0.0 @fig/x:one.two.three";

        let names: Vec<String> = names_in(text).collect();

        assert_eq!(names, ["preview/b-c:0.1.2", "local/d:1.2.3"]);
    }
}
