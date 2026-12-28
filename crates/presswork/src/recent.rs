use std::fs;
use std::path::{Path, PathBuf};

use presswork_project::write_whole;
use serde::{Deserialize, Serialize};

use crate::files;

const FILE: &str = "recent-projects.json";
const KEPT: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RecentProject {
    pub(crate) name: String,
    pub(crate) folder: PathBuf,
    #[serde(default)]
    pub(crate) opened: Option<jiff::Timestamp>,
}

#[derive(Debug, Default)]
pub(crate) struct RecentProjects {
    file: Option<PathBuf>,
    projects: Vec<RecentProject>,
}

impl RecentProjects {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let listed: Vec<RecentProject> = file
            .as_deref()
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let mut projects: Vec<RecentProject> = Vec::new();
        for project in listed {
            if !projects
                .iter()
                .any(|kept| files::is_same_folder(&kept.folder, &project.folder))
            {
                projects.push(project);
            }
        }
        Self { file, projects }
    }

    pub(crate) fn projects(&self) -> &[RecentProject] {
        &self.projects
    }

    pub(crate) fn add(&mut self, name: &str, folder: &Path) {
        if self.file.as_deref().is_some_and(Path::exists) {
            self.projects = Self::load(self.file.clone()).projects;
        }
        self.projects
            .retain(|project| !files::is_same_folder(&project.folder, folder));
        self.projects.insert(
            0,
            RecentProject {
                name: name.to_owned(),
                folder: folder.to_path_buf(),
                opened: Some(jiff::Timestamp::now()),
            },
        );
        self.projects.truncate(KEPT);
        self.save();
    }

    pub(crate) fn remove(&mut self, folder: &Path) {
        self.projects.retain(|project| project.folder != folder);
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
                    serde_json::to_string_pretty(&self.projects).map_err(std::io::Error::other)?;
                write_whole(file, text)
            });
        if let Err(error) = written {
            tracing::warn!(%error, path = %file.display(), "The recent projects were not saved");
        }
    }
}

pub(crate) fn recent_projects_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_windows_keep_the_projects_of_each_other() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("recent.json");
        let mut first = RecentProjects::load(Some(file.clone()));
        let mut second = RecentProjects::load(Some(file.clone()));

        first.add("One", Path::new("/books/one"));
        second.add("Two", Path::new("/books/two"));

        let names: Vec<String> = RecentProjects::load(Some(file))
            .projects()
            .iter()
            .map(|project| project.name.clone())
            .collect();
        assert_eq!(names, ["Two", "One"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_and_a_link_to_it_are_one_project() {
        let folder = tempfile::tempdir().unwrap();
        let (book, link) = (folder.path().join("book"), folder.path().join("link"));
        fs::create_dir(&book).unwrap();
        std::os::unix::fs::symlink(&book, &link).unwrap();
        let mut recent = RecentProjects::default();

        recent.add("Book", &book);
        recent.add("Book", &link);
        recent.add("Book", &folder.path().join("book/"));

        assert_eq!(names(&recent), ["Book"]);
    }

    fn names(recent: &RecentProjects) -> Vec<String> {
        recent
            .projects()
            .iter()
            .map(|project| project.name.clone())
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn a_list_from_an_older_version_loses_its_double_entries() {
        let folder = tempfile::tempdir().unwrap();
        let (book, link) = (folder.path().join("book"), folder.path().join("link"));
        fs::create_dir(&book).unwrap();
        std::os::unix::fs::symlink(&book, &link).unwrap();
        let entry = |name: &str, folder: &Path| RecentProject {
            name: name.to_owned(),
            folder: folder.to_path_buf(),
            opened: None,
        };
        let list = [
            entry("New", &link),
            entry("Old", &book),
            entry("Two", Path::new("/two")),
        ];
        let file = folder.path().join("recent.json");
        fs::write(&file, serde_json::to_string(&list).unwrap()).unwrap();

        assert_eq!(names(&RecentProjects::load(Some(file))), ["New", "Two"]);
    }

    #[test]
    fn a_project_opened_again_moves_to_the_top_and_the_list_keeps_ten() {
        let mut recent = RecentProjects::default();

        for n in 0..12 {
            recent.add(&format!("Book {n}"), Path::new(&format!("books/{n}")));
        }
        recent.add("Book 5", Path::new("books/5"));

        let names = names(&recent);
        assert_eq!(names.len(), KEPT);
        assert_eq!(names[0], "Book 5");
        assert_eq!(names[1], "Book 11");
        assert!(!names.contains(&"Book 0".to_owned()));
        assert_eq!(names.iter().filter(|name| *name == "Book 5").count(), 1);
    }

    #[test]
    fn the_list_comes_back_from_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data").join(FILE);
        let mut recent = RecentProjects::load(Some(file.clone()));
        recent.add("Field Notes", Path::new("books/notes"));
        recent.add("The Press", Path::new("books/press"));

        let loaded = RecentProjects::load(Some(file));

        assert_eq!(names(&loaded), ["The Press", "Field Notes"]);
    }

    #[test]
    fn a_removed_project_leaves_the_list_and_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut recent = RecentProjects::load(Some(file.clone()));
        recent.add("Field Notes", Path::new("books/notes"));
        recent.add("The Press", Path::new("books/press"));

        recent.remove(Path::new("books/notes"));

        assert_eq!(names(&recent), ["The Press"]);
        assert_eq!(names(&RecentProjects::load(Some(file))), ["The Press"]);
    }

    #[test]
    fn a_broken_file_gives_an_empty_list() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        fs::write(&file, "not json").unwrap();

        assert_eq!(
            names(&RecentProjects::load(Some(file))),
            Vec::<String>::new()
        );
    }
}
