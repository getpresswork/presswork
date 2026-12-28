use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use iced::{Point, Size, Task, window};
use presswork_project::write_whole;
use serde::{Deserialize, Serialize};

const FILE: &str = "window-places.json";
const KEPT: usize = 50;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Place {
    pub(crate) size: Option<[f32; 2]>,
    pub(crate) position: Option<[f32; 2]>,
    #[serde(default)]
    pub(crate) maximized: bool,
}

impl Place {
    fn size(self) -> Option<Size> {
        self.size.map(|[width, height]| Size::new(width, height))
    }

    fn position(self) -> Option<Point> {
        self.position.map(|[x, y]| Point::new(x, y))
    }

    pub(crate) fn settings(self, base: window::Settings) -> window::Settings {
        window::Settings {
            size: self.size().unwrap_or(base.size),
            position: self
                .position()
                .map_or(base.position, window::Position::Specific),
            maximized: self.maximized,
            ..base
        }
    }

    pub(crate) fn restore<T: 'static>(self, id: window::Id) -> Task<T> {
        let size = self
            .size()
            .map_or_else(Task::none, |size| window::resize(id, size));
        let position = self
            .position()
            .map_or_else(Task::none, |position| window::move_to(id, position));
        let normal = size.chain(position);
        if self.maximized {
            normal.chain(window::maximize(id, true))
        } else {
            window::maximize(id, false).chain(normal)
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Tracker {
    place: Place,
    size: Option<[f32; 2]>,
    position: Option<[f32; 2]>,
    hidden: bool,
}

impl Tracker {
    pub(crate) fn place(&self) -> Place {
        self.place
    }

    pub(crate) fn restore(&mut self, place: Place) {
        self.place = place;
        self.size = place.size;
        self.position = place.position;
    }

    pub(crate) fn resized(&mut self, size: Size) {
        self.hidden = size.width < 1.0 || size.height < 1.0;
        if !self.hidden {
            self.size = Some([size.width, size.height]);
        }
    }

    pub(crate) fn moved(&mut self, position: Point) {
        if !self.hidden {
            self.position = Some([position.x, position.y]);
        }
    }

    pub(crate) fn settle(&mut self, maximized: bool) {
        if self.hidden {
            return;
        }
        self.place.maximized = maximized;
        if !maximized {
            self.place.size = self.size.or(self.place.size);
            self.place.position = self.position.or(self.place.position);
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct KeptPlace {
    folder: PathBuf,
    place: Place,
    #[serde(default, skip_serializing_if = "Folds::is_empty")]
    folds: Folds,
}

/// The folders of the Files panel that the person folded or opened.
pub(crate) type Folds = BTreeMap<PathBuf, bool>;

#[derive(Debug, Default)]
pub(crate) struct WindowPlaces {
    pub(crate) current: Tracker,
    file: Option<PathBuf>,
    kept: Vec<KeptPlace>,
}

impl WindowPlaces {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let kept = read(file.as_deref());
        Self {
            current: Tracker::default(),
            file,
            kept,
        }
    }

    pub(crate) fn place(&self, folder: &Path) -> Option<Place> {
        self.kept
            .iter()
            .find(|kept| kept.folder == folder)
            .map(|kept| kept.place)
    }

    pub(crate) fn keep(&mut self, folder: &Path, place: Place) {
        self.read_again();
        if self.place(folder) == Some(place) {
            return;
        }
        let folds = self.folds(folder);
        self.put(folder, place, folds);
    }

    pub(crate) fn folds(&self, folder: &Path) -> Folds {
        self.kept
            .iter()
            .find(|kept| kept.folder == folder)
            .map_or_default(|kept| kept.folds.clone())
    }

    pub(crate) fn keep_folds(&mut self, folder: &Path, folds: &Folds) {
        self.read_again();
        let place = self.place(folder).unwrap_or_default();
        self.put(folder, place, folds.clone());
    }

    fn read_again(&mut self) {
        if self.file.as_deref().is_some_and(Path::exists) {
            self.kept = read(self.file.as_deref());
        }
    }

    fn put(&mut self, folder: &Path, place: Place, folds: Folds) {
        self.kept.retain(|kept| kept.folder != folder);
        self.kept.insert(
            0,
            KeptPlace {
                folder: folder.to_path_buf(),
                place,
                folds,
            },
        );
        self.kept.truncate(KEPT);
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let written = file
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| {
                let text =
                    serde_json::to_string_pretty(&self.kept).map_err(std::io::Error::other)?;
                write_whole(file, text)
            });
        if let Err(error) = written {
            tracing::warn!(%error, path = %file.display(), "The window places were not saved");
        }
    }
}

fn read(file: Option<&Path>) -> Vec<KeptPlace> {
    file.and_then(|file| fs::read_to_string(file).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub(crate) fn window_places_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: Place = Place {
        size: Some([900.0, 700.0]),
        position: Some([40.0, 30.0]),
        maximized: false,
    };

    #[test]
    fn a_kept_place_comes_back_from_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data").join(FILE);
        let mut places = WindowPlaces::load(Some(file.clone()));

        places.keep(Path::new("/books/one"), NORMAL);

        let loaded = WindowPlaces::load(Some(file));
        assert_eq!(loaded.place(Path::new("/books/one")), Some(NORMAL));
        assert_eq!(loaded.place(Path::new("/books/two")), None);
    }

    #[test]
    fn two_windows_keep_the_places_of_each_other() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut first = WindowPlaces::load(Some(file.clone()));
        let mut second = WindowPlaces::load(Some(file.clone()));
        let maximized = Place {
            maximized: true,
            ..NORMAL
        };

        first.keep(Path::new("/books/one"), NORMAL);
        second.keep(Path::new("/books/two"), maximized);

        let loaded = WindowPlaces::load(Some(file));
        assert_eq!(loaded.place(Path::new("/books/one")), Some(NORMAL));
        assert_eq!(loaded.place(Path::new("/books/two")), Some(maximized));
    }

    #[test]
    fn a_missing_file_gives_no_places() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);

        let places = WindowPlaces::load(Some(file.clone()));

        assert_eq!(places.place(Path::new("/books/one")), None);
        assert!(!file.exists());
    }

    #[test]
    fn a_broken_file_gives_no_places() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        fs::write(&file, "not json").unwrap();

        assert_eq!(
            WindowPlaces::load(Some(file)).place(Path::new("/books/one")),
            None
        );
    }

    #[test]
    fn the_same_place_is_not_written_again() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut places = WindowPlaces::load(Some(file.clone()));
        places.keep(Path::new("/books/one"), NORMAL);
        let compact = serde_json::to_string(&places.kept).unwrap();
        fs::write(&file, &compact).unwrap();

        places.keep(Path::new("/books/one"), NORMAL);

        assert_eq!(fs::read_to_string(&file).unwrap(), compact);
    }

    #[test]
    fn a_maximized_window_keeps_its_normal_size_and_position() {
        let mut tracker = Tracker::default();
        tracker.resized(Size::new(900.0, 700.0));
        tracker.moved(Point::new(40.0, 30.0));
        tracker.settle(false);
        assert_eq!(tracker.place(), NORMAL);

        tracker.resized(Size::new(1920.0, 1080.0));
        tracker.moved(Point::new(-8.0, -8.0));
        tracker.settle(true);

        assert_eq!(
            tracker.place(),
            Place {
                maximized: true,
                ..NORMAL
            }
        );
    }

    #[test]
    fn a_minimized_window_keeps_its_place() {
        let mut tracker = Tracker::default();
        tracker.restore(NORMAL);

        tracker.resized(Size::new(0.0, 0.0));
        tracker.moved(Point::new(-32_000.0, -32_000.0));

        tracker.settle(false);
        assert_eq!(tracker.place(), NORMAL);
    }

    #[test]
    fn a_window_that_comes_back_from_the_minimized_state_follows_its_place_again() {
        let mut tracker = Tracker::default();
        tracker.restore(NORMAL);
        tracker.resized(Size::new(0.0, 0.0));
        tracker.settle(false);

        tracker.resized(Size::new(1000.0, 800.0));
        tracker.settle(false);

        assert_eq!(
            tracker.place(),
            Place {
                size: Some([1000.0, 800.0]),
                ..NORMAL
            }
        );
    }

    #[test]
    fn the_settings_of_a_window_use_the_place() {
        let maximized = Place {
            maximized: true,
            ..NORMAL
        };

        let settings = maximized.settings(window::Settings::default());

        assert_eq!(settings.size, Size::new(900.0, 700.0));
        assert!(settings.maximized);
        assert!(matches!(
            settings.position,
            window::Position::Specific(point) if point == Point::new(40.0, 30.0)
        ));
    }

    #[test]
    fn a_place_gives_one_task_for_each_change_of_the_window() {
        let id = window::Id::unique();

        assert_eq!(NORMAL.restore::<()>(id).units(), 3);
        assert_eq!(Place::default().restore::<()>(id).units(), 1);
    }
}
