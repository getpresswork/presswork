use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use ruff_db::diagnostic::Diagnostic;
use ruff_db::file_revision::FileRevision;
use ruff_db::files::{File, Files};
use ruff_db::system::walk_directory::WalkDirectoryBuilder;
use ruff_db::system::{
    DirectoryEntry, FileType, Metadata, OsSystem, Result as IoResult, System, SystemPath,
    SystemPathBuf, SystemVirtualPath, WhichResult, WritableSystem,
};
use ruff_db::vendored::VendoredFileSystem;
use ruff_notebook::{Notebook, NotebookError};
use ty_python_core::program::ProgramSettings;
use ty_python_core::{Program, ProgramFile};
use ty_python_semantic::dependency::DependencyMetadata;
use ty_python_semantic::lint::{LintRegistry, RuleSelection};
use ty_python_semantic::{
    AnalysisSettings, PythonVersionWithSource, check_file_unwrap, default_lint_registry,
};

/// The texts of the open files and their revisions.
type Texts = HashMap<SystemPathBuf, (String, u128)>;

/// The files on the disk. An open file has the text of the editor.
#[derive(Debug, Clone)]
pub(crate) struct Disk {
    os: OsSystem,
    texts: Arc<Mutex<Texts>>,
}

impl Disk {
    pub(crate) fn new(root: &SystemPath) -> Self {
        Self {
            os: OsSystem::new(root),
            texts: Arc::default(),
        }
    }

    /// Changes the text of an open file. Without a text, the file of the disk is back.
    /// Returns `true` if this is a change.
    pub(crate) fn set_text(&self, path: &SystemPath, text: Option<&str>, revision: u128) -> bool {
        self.with_texts(|texts| {
            let current = texts.get(path).map(|(text, _)| text.as_str());
            if current == text {
                return false;
            }
            match text {
                Some(text) => texts.insert(path.to_path_buf(), (text.to_owned(), revision)),
                None => texts.remove(path),
            };
            true
        })
    }

    pub(crate) fn open_files(&self) -> Vec<SystemPathBuf> {
        self.with_texts(|texts| texts.keys().cloned().collect())
    }

    fn with_texts<T>(&self, read: impl FnOnce(&mut Texts) -> T) -> T {
        read(&mut self.texts.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl System for Disk {
    fn path_metadata(&self, path: &SystemPath) -> IoResult<Metadata> {
        let revision = self.with_texts(|texts| texts.get(path).map(|(_, revision)| *revision));
        revision.map_or_else(
            || self.os.path_metadata(path),
            |revision| {
                let revision = FileRevision::new(revision);
                Ok(Metadata::new(revision, None, FileType::File))
            },
        )
    }

    fn canonicalize_path(&self, path: &SystemPath) -> IoResult<SystemPathBuf> {
        self.os.canonicalize_path(path)
    }

    fn is_same_file(&self, first: &SystemPath, second: &SystemPath) -> IoResult<bool> {
        self.os.is_same_file(first, second)
    }

    fn which(&self, binary_name: &str) -> WhichResult {
        self.os.which(binary_name)
    }

    fn read_to_string(&self, path: &SystemPath) -> IoResult<String> {
        let text = self.with_texts(|texts| texts.get(path).map(|(text, _)| text.clone()));
        text.map_or_else(|| self.os.read_to_string(path), Ok)
    }

    fn read_to_notebook(&self, path: &SystemPath) -> Result<Notebook, NotebookError> {
        self.os.read_to_notebook(path)
    }

    fn read_virtual_path_to_string(&self, path: &SystemVirtualPath) -> IoResult<String> {
        self.os.read_virtual_path_to_string(path)
    }

    fn read_virtual_path_to_notebook(
        &self,
        path: &SystemVirtualPath,
    ) -> Result<Notebook, NotebookError> {
        self.os.read_virtual_path_to_notebook(path)
    }

    fn current_directory(&self) -> &SystemPath {
        self.os.current_directory()
    }

    fn user_config_directory(&self) -> Option<SystemPathBuf> {
        None
    }

    fn cache_dir(&self) -> Option<SystemPathBuf> {
        None
    }

    fn read_directory<'a>(
        &'a self,
        path: &SystemPath,
    ) -> IoResult<Box<dyn Iterator<Item = IoResult<DirectoryEntry>> + 'a>> {
        self.os.read_directory(path)
    }

    fn walk_directory(&self, path: &SystemPath) -> WalkDirectoryBuilder {
        self.os.walk_directory(path)
    }

    fn as_writable(&self) -> Option<&dyn WritableSystem> {
        None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn dyn_clone(&self) -> Box<dyn System> {
        Box::new(self.clone())
    }
}

/// What the type checker knows about the files of a project.
#[salsa::db]
#[derive(Clone)]
pub(crate) struct Database {
    storage: salsa::Storage<Self>,
    files: Arc<Files>,
    pub(crate) disk: Disk,
    root: SystemPathBuf,
    settings: Arc<ProgramSettings>,
    rules: Arc<RuleSelection>,
    analysis: Arc<AnalysisSettings>,
}

impl Database {
    pub(crate) fn new(disk: Disk, root: SystemPathBuf, settings: ProgramSettings) -> Self {
        Self {
            storage: salsa::Storage::default(),
            files: Arc::default(),
            disk,
            root,
            settings: Arc::new(settings),
            rules: Arc::new(RuleSelection::from_registry(default_lint_registry())),
            analysis: Arc::default(),
        }
    }
}

#[salsa::db]
impl salsa::Database for Database {}

#[salsa::db]
impl ruff_db::Db for Database {
    fn vendored(&self) -> &VendoredFileSystem {
        ty_vendored::file_system()
    }

    fn system(&self) -> &dyn System {
        &self.disk
    }

    fn files(&self) -> &Files {
        &self.files
    }
}

#[salsa::db]
impl ty_module_resolver::Db for Database {}

#[salsa::db]
impl ty_python_core::Db for Database {
    fn should_check_file(&self, file: File) -> bool {
        !file.path(self).is_vendored_path()
    }
}

#[salsa::db]
impl ty_python_semantic::Db for Database {
    fn check_file(&self, file: File) -> Vec<Diagnostic> {
        check_file_unwrap(self, self.program_file(file))
    }

    fn program_file(&self, file: File) -> ProgramFile<'_> {
        Program::from_settings(self, &self.settings).program_file(self, file)
    }

    fn project_root(&self, _file: File) -> &SystemPath {
        &self.root
    }

    fn python_version_with_source(&self, _file: File) -> &PythonVersionWithSource {
        &self.settings.python_version
    }

    fn rule_selection(&self, _file: File) -> &RuleSelection {
        &self.rules
    }

    fn lint_registry(&self) -> &LintRegistry {
        default_lint_registry()
    }

    fn analysis_settings(&self, _file: File) -> &AnalysisSettings {
        &self.analysis
    }

    fn dependency_metadata(&self, _file: File) -> Option<&DependencyMetadata> {
        None
    }

    fn verbose(&self) -> bool {
        false
    }

    fn is_open_file(&self, file: File) -> bool {
        let path = file.path(self).as_system_path();
        path.is_some_and(|path| self.disk.with_texts(|texts| texts.contains_key(path)))
    }

    fn dyn_clone(&self) -> Box<dyn ty_python_semantic::Db> {
        Box::new(self.clone())
    }
}
