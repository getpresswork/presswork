use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use ruff_db::Db as _;
use ruff_db::files::{File, FileRootKind, Files, system_path_to_file};
use ruff_db::system::{System as _, SystemPath, SystemPathBuf};
use ruff_python_ast::PythonVersion;
use ty_module_resolver::{FallibleStrategy, SearchPathSettings};
use ty_python_core::platform::PythonPlatform;
use ty_python_core::program::ProgramSettings;
use ty_python_semantic::PythonVersionWithSource;

use crate::Project;
use crate::database::{Database, Disk};

/// The stack for a thread that asks the engine. A long expression needs much of it.
pub const STACK_SIZE: usize = ruff_db::STACK_SIZE;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("the path {} is not Unicode", .0.display())]
    Path(PathBuf),
    #[error("the engine cannot read the project: {0}")]
    Read(String),
}

/// Answers questions about the Python files of one project.
pub struct Engine {
    pub(crate) db: Database,
    pub(crate) root: SystemPathBuf,
    pub(crate) has_environment: bool,
    revision: u128,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Engine")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl Engine {
    pub fn new(project: &Project) -> Result<Self, EngineError> {
        let root = system_path(&project.root)?;
        let disk = Disk::new(&root);
        // The search paths have no links, so the root must also have none.
        let root = disk
            .canonicalize_path(&root)
            .map_err(|error| EngineError::Read(error.to_string()))?;
        let paths = |path: &Option<PathBuf>| path.as_deref().map(system_path).transpose();
        let search = SearchPathSettings {
            src_roots: vec![root.clone(), root.join("src"), root.join("tests")]
                .into_iter()
                .filter(|folder| disk.is_directory(folder))
                .collect(),
            extra_paths: paths(&project.package)?.into_iter().collect(),
            site_packages_paths: paths(&project.installed)?.into_iter().collect(),
            ..SearchPathSettings::empty()
        };
        let search_paths = search
            .to_search_paths(&disk, ty_vendored::file_system(), &FallibleStrategy)
            .map_err(|error| EngineError::Read(error.to_string()))?;
        let settings = ProgramSettings {
            python_version: PythonVersionWithSource {
                version: PythonVersion::from(project.version),
                ..PythonVersionWithSource::default()
            },
            python_platform: PythonPlatform::default(),
            search_paths,
            python_environment: Ok(None),
        };
        let db = Database::new(disk, root.clone(), settings);
        db.files().try_add_root(&db, &root, FileRootKind::Project);
        Ok(Self {
            db,
            root,
            has_environment: project.installed.is_some(),
            revision: 0,
        })
    }

    /// Gives the engine the texts of all open files. A path starts at the root.
    pub fn set_texts(&mut self, texts: &[(PathBuf, impl AsRef<str>)]) {
        let texts: Vec<(SystemPathBuf, &str)> = texts
            .iter()
            .filter_map(|(path, text)| Some((self.path(path)?, text.as_ref())))
            .collect();
        let closed = self.db.disk.open_files().into_iter();
        let closed: Vec<SystemPathBuf> = closed
            .filter(|open| !texts.iter().any(|(path, _)| path == open))
            .collect();
        for path in closed {
            self.set_text(&path, None);
        }
        for (path, text) in texts {
            self.set_text(&path, Some(text));
        }
    }

    /// Reads the files again that another program changed.
    pub fn refresh(&mut self) {
        Files::sync_all(&mut self.db);
    }

    pub(crate) fn set_text(&mut self, path: &SystemPath, text: Option<&str>) {
        self.revision += 1;
        if self.db.disk.set_text(path, text, self.revision) {
            File::sync_path(&mut self.db, path);
        }
    }

    pub(crate) fn path(&self, file: &Path) -> Option<SystemPathBuf> {
        Some(self.root.join(SystemPath::from_std_path(file)?))
    }

    pub(crate) fn file(&self, file: &Path) -> Option<File> {
        system_path_to_file(&self.db, self.path(file)?).ok()
    }
}

fn system_path(path: &Path) -> Result<SystemPathBuf, EngineError> {
    SystemPathBuf::from_path_buf(path.to_path_buf()).map_err(EngineError::Path)
}

/// The engine of the open project. The engine starts at the first question.
#[derive(Debug, Clone, Default)]
pub struct Service(Arc<Mutex<Option<(Project, Engine)>>>);

impl Service {
    /// Asks the engine a question about the open files. A fault in the engine removes
    /// it, and the next question starts a new one.
    pub fn ask<T>(
        &self,
        project: Project,
        texts: &[(PathBuf, impl AsRef<str>)],
        question: impl FnOnce(&mut Engine) -> T,
    ) -> Result<T, EngineError> {
        let mut place = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut engine = match place.take() {
            Some((current, engine)) if current == project => engine,
            _ => Engine::new(&project)?,
        };
        engine.set_texts(texts);
        let answer = question(&mut engine);
        *place = Some((project, engine));
        Ok(answer)
    }

    /// Frees the memory of the engine.
    pub fn stop(&self) {
        // A question that runs must not stop the interface.
        if let Ok(mut place) = self.0.try_lock() {
            place.take();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use super::*;

    const FILE: &str = "one.py";

    fn service() -> (Service, Project, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(FILE), "a = missing\n").unwrap();
        let project = Project::new(folder.path(), None, None);
        (Service::default(), project, folder)
    }

    fn problems(service: &Service, project: &Project, texts: &[(PathBuf, String)]) -> usize {
        service
            .ask(project.clone(), texts, |engine| {
                engine.refresh();
                engine.problems(Path::new(FILE)).len()
            })
            .unwrap()
    }

    #[test]
    fn the_text_of_the_editor_is_before_the_file_on_the_disk() {
        let (service, project, folder) = service();
        assert_eq!(problems(&service, &project, &[]), 1);

        let open = [(PathBuf::from(FILE), "a = 1\n".to_owned())];
        assert_eq!(problems(&service, &project, &open), 0);

        // The file closes without a save.
        assert_eq!(problems(&service, &project, &[]), 1);
        fs::write(folder.path().join(FILE), "a = 2_000\n").unwrap();
        assert_eq!(problems(&service, &project, &[]), 0);
    }

    #[test]
    fn a_fault_does_not_stop_the_next_question() {
        let (service, project, _folder) = service();

        let fault = catch_unwind(AssertUnwindSafe(|| {
            let _ = service.ask(project.clone(), &[] as &[(PathBuf, String)], |_| {
                panic!("A fault")
            });
        }));

        assert!(fault.is_err());
        assert_eq!(problems(&service, &project, &[]), 1);
    }

    #[test]
    fn a_stopped_engine_starts_again() {
        let (service, project, _folder) = service();
        assert_eq!(problems(&service, &project, &[]), 1);

        service.stop();

        assert!(service.0.lock().unwrap().is_none());
        assert_eq!(problems(&service, &project, &[]), 1);
    }
}
