use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILES: [(&str, &str); 20] = [
    (
        "__init__.py",
        include_str!("../python/presswork/__init__.py"),
    ),
    (
        "cover/__init__.py",
        include_str!("../python/presswork/cover/__init__.py"),
    ),
    (
        "cover/__main__.py",
        include_str!("../python/presswork/cover/__main__.py"),
    ),
    (
        "cover/barcode.py",
        include_str!("../python/presswork/cover/barcode.py"),
    ),
    (
        "cover/book.py",
        include_str!("../python/presswork/cover/book.py"),
    ),
    (
        "cover/cover.py",
        include_str!("../python/presswork/cover/cover.py"),
    ),
    (
        "cover/ingramspark.py",
        include_str!("../python/presswork/cover/ingramspark.py"),
    ),
    (
        "cover/lettering.py",
        include_str!("../python/presswork/cover/lettering.py"),
    ),
    (
        "cover/proof.py",
        include_str!("../python/presswork/cover/proof.py"),
    ),
    (
        "cover/sheet.py",
        include_str!("../python/presswork/cover/sheet.py"),
    ),
    ("engine.py", include_str!("../python/presswork/engine.py")),
    ("explain.py", include_str!("../python/presswork/explain.py")),
    ("facts.py", include_str!("../python/presswork/facts.py")),
    ("layout.py", include_str!("../python/presswork/layout.py")),
    ("package.py", include_str!("../python/presswork/package.py")),
    ("plugin.py", include_str!("../python/presswork/plugin.py")),
    ("records.py", include_str!("../python/presswork/records.py")),
    ("typst.py", include_str!("../python/presswork/typst.py")),
    ("values.py", include_str!("../python/presswork/values.py")),
    ("watch.py", include_str!("../python/presswork/watch.py")),
];

/// The folder of the library for covers, in the package.
const COVER: &str = "cover";

/// The modules with the names for a test. The first one that has a name is the usual one.
const MODULES: [(&str, &str); 2] = [
    ("presswork", "__init__.py"),
    ("presswork.typst", "typst.py"),
];

/// The module of the package that a test imports for this name.
#[must_use]
pub fn module_of(name: &str) -> Option<&'static str> {
    let entry = format!("\n    \"{name}\",\n");
    let module = MODULES.iter().find(|(_, file)| {
        let text = FILES.iter().find(|(other, _)| other == file);
        let names = text.and_then(|(_, text)| text.split_once("\n__all__ = ["));
        let names = names.and_then(|(_, rest)| rest.split_once("\n]"));
        names.is_some_and(|(names, _)| format!("{names}\n").contains(&entry))
    });
    module.map(|(module, _)| *module)
}

/// Writes the Python package of this version of Presswork, and gives the folder
/// for the search path of Python.
pub fn write(root: &Path) -> io::Result<PathBuf> {
    let search = root.join(concat!("presswork-", env!("CARGO_PKG_VERSION")));
    let package = search.join("presswork");
    fs::create_dir_all(package.join(COVER))?;
    for (name, text) in FILES {
        let path = package.join(name);
        if has_text(&path, text) {
            continue;
        }
        // Two programs can write the file at the same time. Windows then refuses the
        // second one, but the file has the correct text.
        let file = tempfile::NamedTempFile::new_in(&package)?;
        fs::write(file.path(), text)?;
        if let Err(error) = file.persist(&path)
            && !has_text(&path, text)
        {
            return Err(error.error);
        }
    }
    Ok(search)
}

fn has_text(path: &Path, text: &str) -> bool {
    fs::read_to_string(path).is_ok_and(|current| current == text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_of_the_package_has_its_module() {
        assert_eq!(module_of("typst"), Some("presswork"));
        assert_eq!(module_of("about"), Some("presswork"));
        assert_eq!(module_of("cm"), Some("presswork.typst"));
        assert_eq!(module_of("par"), Some("presswork.typst"));
        assert_eq!(module_of("json"), None);
    }

    #[test]
    fn an_old_file_gets_the_text_of_this_version() {
        let folder = tempfile::tempdir().unwrap();
        let search = write(folder.path()).unwrap();
        let file = search.join("presswork/layout.py");
        fs::write(&file, "old").unwrap();

        write(folder.path()).unwrap();

        assert_eq!(
            fs::read_to_string(file).unwrap(),
            include_str!("../python/presswork/layout.py")
        );
    }

    #[test]
    fn the_library_for_covers_is_in_its_own_folder() {
        let folder = tempfile::tempdir().unwrap();

        let search = write(folder.path()).unwrap();

        assert!(search.join("presswork/cover/__main__.py").is_file());
    }

    #[test]
    fn programs_can_write_the_package_at_the_same_time() {
        for _ in 0..20 {
            let folder = tempfile::tempdir().unwrap();
            let start = std::sync::Barrier::new(8);

            let written = std::thread::scope(|scope| {
                let one = || {
                    start.wait();
                    write(folder.path())
                };
                let programs: Vec<_> = (0..8).map(|_| scope.spawn(one)).collect();
                programs.into_iter().all(|one| one.join().unwrap().is_ok())
            });

            assert!(written);
        }
    }

    #[test]
    fn all_files_of_the_package_are_in_the_program() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("python/presswork");
        let files = |folder: &Path, start: &str| -> Vec<String> {
            fs::read_dir(folder)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .filter(|name| name != "__pycache__" && name != COVER)
                .map(|name| format!("{start}{name}"))
                .collect()
        };
        let mut names = files(&folder, "");
        names.extend(files(&folder.join(COVER), "cover/"));
        names.sort();

        assert_eq!(names, FILES.map(|(name, _)| name));
    }
}
