use std::fs;
use std::path::{Path, PathBuf};

use crate::{Engine, Project};

/// A project with one open Python file.
pub(crate) struct Book {
    folder: tempfile::TempDir,
}

impl Book {
    pub(crate) fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("sizes.py"),
            "\"\"\"The sizes of the book.\"\"\"\n\nWIDTH = 120\n\n\ndef area(width: int, height: int = 2) -> int:\n    \"\"\"Give the area.\n\n    The unit is millimeters.\n\n    Args:\n        width: The size from left\n            to right.\n        height: The size from top to bottom.\n    \"\"\"\n    return width * height\n",
        )
        .unwrap();
        Self { folder }
    }

    pub(crate) fn file() -> &'static Path {
        Path::new("test_book.py")
    }

    pub(crate) fn add_environment(&self) {
        let packages = self
            .folder
            .path()
            .join(".venv/lib/python3.14/site-packages");
        fs::create_dir_all(packages).unwrap();
    }

    pub(crate) fn engine(&self, text: &str) -> Engine {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../presswork-python/python");
        let project = Project::new(self.folder.path(), Some(package), None);
        let mut engine = Engine::new(&project).unwrap();
        engine.set_texts(&[(PathBuf::from(Self::file()), text.to_owned())]);
        engine
    }

    /// Opens the text without its `|`, which shows the cursor.
    pub(crate) fn open(text: &str) -> Open {
        let folder = Self::new();
        Open {
            engine: folder.engine(&text.replacen('|', "", 1)),
            offset: text.find('|').unwrap(),
            _folder: folder,
        }
    }
}

pub(crate) struct Open {
    pub(crate) engine: Engine,
    pub(crate) offset: usize,
    /// The engine reads the files later.
    _folder: Book,
}
