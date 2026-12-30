//! The number of books in each organization of the server. Home keeps this number, so the list
//! has its final height while it loads, and the projects below it do not move.

use std::path::PathBuf;

use presswork_project::{read_kept, write_kept};
use serde::{Deserialize, Serialize};

const FILE: &str = "book-rows.json";
/// The rows for a server that Home does not know yet.
const NEW: [usize; 1] = [2];

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    server: String,
    rows: Vec<usize>,
}

#[derive(Debug, Default)]
pub(crate) struct BookRows {
    file: Option<PathBuf>,
    known: Known,
}

impl BookRows {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let known = file.as_deref().and_then(read_kept).unwrap_or_default();
        Self { file, known }
    }

    /// The number of rows for each organization of a server.
    pub(crate) fn of(&self, server: &str) -> &[usize] {
        if self.known.server == server && !self.known.rows.is_empty() {
            &self.known.rows
        } else {
            &NEW
        }
    }

    pub(crate) fn set(&mut self, server: &str, rows: Vec<usize>) {
        let known = Known {
            server: server.to_owned(),
            rows,
        };
        if known == self.known {
            return;
        }
        self.known = known;
        if let Some(file) = &self.file
            && let Err(error) = write_kept(file, &self.known)
        {
            tracing::warn!(%error, path = %file.display(), "The number of books was not saved");
        }
    }
}

pub(crate) fn book_rows_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_of_a_server_are_there_at_the_next_start() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut rows = BookRows::load(Some(file.clone()));

        rows.set("press.example.com", vec![4, 1]);

        assert_eq!(BookRows::load(Some(file)).of("press.example.com"), [4, 1]);
    }

    #[test]
    fn a_different_server_and_an_empty_list_have_the_usual_rows() {
        let mut rows = BookRows::default();
        assert_eq!(rows.of("press.example.com"), NEW);

        rows.set("press.example.com", vec![4]);
        assert_eq!(rows.of("night.example.com"), NEW);

        rows.set("press.example.com", Vec::new());
        assert_eq!(rows.of("press.example.com"), NEW);
    }
}
