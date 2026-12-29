use std::path::{Path, PathBuf};

use presswork_project::{read_kept_list, write_kept};

use crate::files;

const FILE: &str = "trusted-projects.json";

/// The projects whose programs this person lets Presswork run.
#[derive(Debug, Default)]
pub(crate) struct TrustedProjects {
    file: Option<PathBuf>,
    folders: Vec<PathBuf>,
}

impl TrustedProjects {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let folders = file.as_deref().map_or_else(Vec::new, read_kept_list);
        Self { file, folders }
    }

    pub(crate) fn has(&self, folder: &Path) -> bool {
        self.folders
            .iter()
            .any(|known| files::is_same_folder(known, folder))
    }

    pub(crate) fn add(&mut self, folder: &Path) {
        if self.file.is_some() {
            self.folders = Self::load(self.file.clone()).folders;
        }
        if self.has(folder) {
            return;
        }
        let place = folder.canonicalize();
        self.folders
            .push(place.unwrap_or_else(|_| folder.to_path_buf()));
        if let Err(error) = self.save() {
            tracing::warn!(%error, "The trusted projects were not saved");
        }
    }

    fn save(&self) -> std::io::Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        write_kept(file, &self.folders)
    }
}

pub(crate) fn trusted_projects_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trusted_project_stays_trusted_in_each_window() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data/trusted.json");
        let (one, two) = (folder.path().join("one"), folder.path().join("two"));
        let mut first = TrustedProjects::load(Some(file.clone()));
        let mut second = TrustedProjects::load(Some(file.clone()));

        first.add(&one);
        second.add(&two);

        let later = TrustedProjects::load(Some(file));
        assert!(later.has(&one));
        assert!(later.has(&two));
        assert!(!later.has(folder.path()));
    }
}
