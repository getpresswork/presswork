use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILES: [(&str, &str); 9] = [
    (
        "__init__.py",
        include_str!("../python/presswork/__init__.py"),
    ),
    ("engine.py", include_str!("../python/presswork/engine.py")),
    ("facts.py", include_str!("../python/presswork/facts.py")),
    ("layout.py", include_str!("../python/presswork/layout.py")),
    ("package.py", include_str!("../python/presswork/package.py")),
    ("plugin.py", include_str!("../python/presswork/plugin.py")),
    ("records.py", include_str!("../python/presswork/records.py")),
    ("typst.py", include_str!("../python/presswork/typst.py")),
    ("values.py", include_str!("../python/presswork/values.py")),
];

/// Writes the Python package of this version of Presswork, and gives the folder
/// for the search path of Python.
pub fn write(root: &Path) -> io::Result<PathBuf> {
    let search = root.join(concat!("presswork-", env!("CARGO_PKG_VERSION")));
    let package = search.join("presswork");
    fs::create_dir_all(&package)?;
    for (name, text) in FILES {
        let path = package.join(name);
        if fs::read_to_string(&path).is_ok_and(|current| current == text) {
            continue;
        }
        // Two programs can write the file at the same time.
        let file = tempfile::NamedTempFile::new_in(&package)?;
        fs::write(file.path(), text)?;
        file.persist(&path).map_err(|error| error.error)?;
    }
    Ok(search)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn all_files_of_the_package_are_in_the_program() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("python/presswork");
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != "__pycache__")
            .collect();
        names.sort();

        assert_eq!(names, FILES.map(|(name, _)| name));
    }
}
