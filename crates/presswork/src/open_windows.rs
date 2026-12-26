use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::files;
use crate::start::Start;

const FILE: &str = "open-windows.json";
const PAUSE: Duration = Duration::from_secs(1);
const AFTER_RETURN: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Shown {
    Home,
    Scratchpad(Place),
    Folder(PathBuf),
    Server(Uuid),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Place {
    pub(crate) line: usize,
    pub(crate) column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OpenFile {
    pub(crate) path: PathBuf,
    pub(crate) cursor: Place,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OpenWindow {
    pub(crate) shown: Shown,
    #[serde(default)]
    pub(crate) files: Vec<OpenFile>,
    #[serde(default)]
    pub(crate) active: Option<PathBuf>,
}

impl OpenWindow {
    pub(crate) fn of(shown: Shown) -> Self {
        Self {
            shown,
            files: Vec::new(),
            active: None,
        }
    }

    pub(crate) fn has_project_of(&self, start: &Start) -> bool {
        match (&self.shown, start) {
            (Shown::Folder(open), Start::Folder(root) | Start::File { root, .. }) => {
                files::is_same_folder(open, root)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct OpenWindows {
    file: Option<PathBuf>,
    kept: Vec<OpenWindow>,
    waits: bool,
    returned: bool,
}

impl OpenWindows {
    pub(crate) fn load(file: Option<PathBuf>) -> (Self, Vec<OpenWindow>) {
        let before = file.as_deref().map_or_default(take);
        let windows = Self {
            file,
            returned: !before.is_empty(),
            ..Self::default()
        };
        (windows, before)
    }

    pub(crate) fn wait_for(&mut self, now: &[OpenWindow]) -> Option<Duration> {
        if self.file.is_none() || self.waits || self.kept == now {
            return None;
        }
        self.waits = true;
        Some(if std::mem::take(&mut self.returned) {
            AFTER_RETURN
        } else {
            PAUSE
        })
    }

    pub(crate) fn waits(&self) -> bool {
        self.waits
    }

    pub(crate) fn keep(&mut self, now: Vec<OpenWindow>) {
        self.waits = false;
        let Some(file) = &self.file else {
            return;
        };
        let written = if now.iter().all(|window| window.shown == Shown::Home) {
            remove(file)
        } else {
            write(file, &now)
        };
        if let Err(error) = written {
            tracing::warn!(%error, path = %file.display(), "The open windows were not kept");
        }
        self.kept = now;
    }
}

fn take(file: &Path) -> Vec<OpenWindow> {
    let Ok(text) = fs::read_to_string(file) else {
        return Vec::new();
    };
    if let Err(error) = remove(file) {
        tracing::warn!(%error, "The list of open windows was not deleted");
        return Vec::new();
    }
    serde_json::from_str(&text).unwrap_or_else(|error| {
        tracing::warn!(%error, "The list of open windows was not read");
        Vec::new()
    })
}

fn write(file: &Path, windows: &[OpenWindow]) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let draft = file.with_extension("tmp");
    fs::write(&draft, serde_json::to_string_pretty(windows)?)?;
    fs::rename(draft, file)
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub(crate) fn open_windows_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> OpenWindow {
        OpenWindow {
            files: vec![OpenFile {
                path: PathBuf::from("main.typ"),
                cursor: Place { line: 2, column: 5 },
            }],
            active: Some(PathBuf::from("main.typ")),
            ..OpenWindow::of(Shown::Folder(PathBuf::from("/books/one")))
        }
    }

    fn kept(windows: Vec<OpenWindow>) -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data/open.json");
        let (mut open, before) = OpenWindows::load(Some(file.clone()));
        assert_eq!(before, []);
        open.keep(windows);
        (folder, file)
    }

    #[test]
    fn the_windows_come_back_one_time() {
        let windows = vec![
            book(),
            OpenWindow::of(Shown::Scratchpad(Place { line: 1, column: 0 })),
            OpenWindow::of(Shown::Server(Uuid::from_u128(4))),
            OpenWindow::of(Shown::Home),
        ];
        let (_folder, file) = kept(windows.clone());

        let (_, before) = OpenWindows::load(Some(file.clone()));

        assert_eq!(before, windows);
        assert_eq!(OpenWindows::load(Some(file)).1, []);
    }

    #[test]
    fn windows_that_show_only_home_leave_no_file() {
        let (_folder, file) = kept(vec![book()]);
        let (mut open, _) = OpenWindows::load(Some(file.clone()));
        open.keep(vec![book()]);
        assert!(file.exists());

        open.keep(vec![OpenWindow::of(Shown::Home)]);

        assert!(!file.exists());
    }

    #[test]
    fn only_a_change_starts_one_wait() {
        let (_folder, file) = kept(Vec::new());
        let (mut open, _) = OpenWindows::load(Some(file));

        assert_eq!(open.wait_for(&[book()]), Some(PAUSE));
        assert_eq!(open.wait_for(&[book()]), None);
        open.keep(vec![book()]);

        assert_eq!(open.wait_for(&[book()]), None);
        assert_eq!(open.wait_for(&[]), Some(PAUSE));
    }

    #[test]
    fn a_project_that_stops_presswork_at_each_start_does_not_come_back_twice() {
        let (_folder, file) = kept(vec![book()]);

        let (mut open, before) = OpenWindows::load(Some(file.clone()));

        assert_eq!(before, [book()]);
        assert_eq!(open.wait_for(&[book()]), Some(AFTER_RETURN));
        assert_eq!(OpenWindows::load(Some(file)).1, []);
    }

    #[test]
    fn a_damaged_list_opens_no_windows() {
        let (_folder, file) = kept(vec![book()]);
        fs::write(&file, "[{").unwrap();

        assert_eq!(OpenWindows::load(Some(file)).1, []);
    }
}
