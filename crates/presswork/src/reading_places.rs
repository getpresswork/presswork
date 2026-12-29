//! The page that the person read last in each file of the library, on this computer.

use std::fs;
use std::path::{Path, PathBuf};

use presswork_project::write_whole;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const FILE: &str = "reading-places.json";
const KEPT: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Place {
    edition: Uuid,
    page: u32,
}

#[derive(Debug, Default)]
pub(crate) struct ReadingPlaces {
    file: Option<PathBuf>,
    places: Vec<Place>,
    /// The last place, which is not in the file yet.
    new: Option<Place>,
}

impl ReadingPlaces {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let places = read(file.as_deref());
        Self {
            file,
            places,
            new: None,
        }
    }

    pub(crate) fn page(&self, edition: Uuid) -> Option<u32> {
        let new = self.new.iter();
        new.chain(&self.places)
            .find(|place| place.edition == edition)
            .map(|place| place.page)
    }

    pub(crate) fn keep(&mut self, edition: Uuid, page: u32) {
        if self.page(edition) == Some(page) {
            return;
        }
        if self.new.is_some_and(|place| place.edition != edition) {
            self.save();
        }
        self.new = Some(Place { edition, page });
    }

    /// A different window can have written the file, so its places stay.
    pub(crate) fn save(&mut self) {
        let Some(new) = self.new.take() else {
            return;
        };
        if self.file.as_deref().is_some_and(Path::exists) {
            self.places = read(self.file.as_deref());
        }
        self.places.retain(|place| place.edition != new.edition);
        self.places.insert(0, new);
        self.places.truncate(KEPT);
        let Some(file) = &self.file else {
            return;
        };
        let written = file
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| {
                let text = serde_json::to_string(&self.places).map_err(std::io::Error::other)?;
                write_whole(file, text)
            });
        if let Err(error) = written {
            tracing::warn!(%error, path = %file.display(), "The reading places were not saved");
        }
    }
}

fn read(file: Option<&Path>) -> Vec<Place> {
    file.and_then(|file| fs::read_to_string(file).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub(crate) fn reading_places_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER: Uuid = Uuid::from_u128(1);
    const INK: Uuid = Uuid::from_u128(2);

    #[test]
    fn each_file_keeps_its_last_page() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data").join(FILE);
        let mut places = ReadingPlaces::load(Some(file.clone()));

        places.keep(PAPER, 3);
        places.keep(PAPER, 12);
        assert_eq!(places.page(PAPER), Some(12));
        assert!(!file.exists(), "a new page does not write the file");
        places.keep(INK, 4);
        places.save();

        let loaded = ReadingPlaces::load(Some(file));
        assert_eq!(loaded.page(PAPER), Some(12));
        assert_eq!(loaded.page(INK), Some(4));
        assert_eq!(loaded.page(Uuid::from_u128(3)), None);
    }

    #[test]
    fn two_windows_keep_the_pages_of_each_other() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut first = ReadingPlaces::load(Some(file.clone()));
        let mut second = ReadingPlaces::load(Some(file.clone()));

        first.keep(PAPER, 3);
        first.save();
        second.keep(INK, 4);
        second.save();

        let loaded = ReadingPlaces::load(Some(file));
        assert_eq!((loaded.page(PAPER), loaded.page(INK)), (Some(3), Some(4)));
    }
}
