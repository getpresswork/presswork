use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use typst::diag::{EcoString, FileError, FileResult, PackageError};
use typst::foundations::{Bytes, Datetime, Dict, Duration, IntoValue as _};
use typst::syntax::package::{PackageSpec, PackageVersion};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Feature, Library, LibraryBuilder, LibraryExt, Refinements};
use typst_layout::PagedDocument;

use presswork_project::Manifest;

use crate::files::Files;
use crate::fonts::Fonts;
use crate::package::{
    DownloadError, Downloader, LOCAL_NAMESPACE, PACKAGE_MANIFEST, PackageName, UNIVERSE,
    own_packages, package_cache, package_in, parse_manifest,
};

/// The two editions of the built-in Typst. They have the same version and the
/// same language.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PageLayout {
    /// With the corrections of Presswork, which can change pages.
    #[default]
    Corrected,
    /// Each page is the same as with the official release.
    Official,
}

impl PageLayout {
    /// The version for people to read. The pin of a project has no suffix, because
    /// both editions have the language of the same release.
    #[must_use]
    pub fn label(self, version: impl std::fmt::Display) -> String {
        match self {
            Self::Corrected => format!("{version}-pw"),
            Self::Official => version.to_string(),
        }
    }

    fn library(self) -> LibraryBuilder {
        Library::builder().with_corrections(self == Self::Corrected)
    }
}

/// The settings for the look of a page that the project selects. The official
/// pages have none.
#[must_use]
pub fn refinements(manifest: &Manifest) -> Refinements {
    if !manifest.typst_corrections {
        return Refinements::default();
    }
    Refinements {
        room_after_italics: manifest.pages.room_after_italics,
    }
}

/// The text of an open file.
#[derive(Debug, Clone)]
struct Overlay {
    source: Source,
    /// Whether the compilation read the text.
    is_used: Arc<AtomicBool>,
}

impl Overlay {
    fn new(source: Source) -> Self {
        Self {
            source,
            is_used: Arc::default(),
        }
    }

    fn read(&self) -> &Source {
        self.is_used.store(true, Ordering::Relaxed);
        &self.source
    }
}

/// A package that a person tries in a book before its next version is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriedPackage {
    pub name: String,
    pub folder: PathBuf,
}

#[derive(Debug, Clone)]
pub struct World {
    library: LazyHash<Library>,
    layout: PageLayout,
    refinements: Refinements,
    fonts: Arc<Fonts>,
    root: Option<PathBuf>,
    main: FileId,
    overlays: HashMap<FileId, Overlay>,
    files: Files,
    today: Option<Datetime>,
    packages: Vec<PathBuf>,
    /// The own packages with their descriptions, for the suggestions after an `@`.
    suggested: Vec<(PackageSpec, Option<EcoString>)>,
    /// The name and the version of the package that the project is.
    own_package: Option<(EcoString, PackageVersion)>,
    tried_package: Option<TriedPackage>,
    downloader: Option<Arc<dyn Downloader>>,
    earlier: Option<PagedDocument>,
}

impl World {
    #[must_use]
    pub fn new(fonts: Arc<Fonts>, today: Option<Datetime>) -> Self {
        let layout = PageLayout::default();
        Self::with_library(fonts, today, LazyHash::new(layout.library().build()))
    }

    pub(crate) fn with_library(
        fonts: Arc<Fonts>,
        today: Option<Datetime>,
        library: LazyHash<Library>,
    ) -> Self {
        Self {
            library,
            layout: PageLayout::default(),
            refinements: Refinements::default(),
            fonts,
            root: None,
            main: main_id(),
            overlays: HashMap::new(),
            files: Files::default(),
            today,
            packages: package_folders(),
            suggested: Vec::new(),
            own_package: None,
            tried_package: None,
            downloader: None,
            earlier: None,
        }
    }

    pub(crate) fn for_html(&self) -> Self {
        let library = self
            .library_builder()
            .with_features([Feature::Html].into_iter().collect())
            .build();
        Self {
            library: LazyHash::new(library),
            files: self.files.read_again(),
            ..self.clone()
        }
    }

    pub(crate) fn with_inputs(self, inputs: &[(&str, String)]) -> Self {
        let inputs: Dict = inputs
            .iter()
            .map(|(name, value)| ((*name).into(), value.as_str().into_value()))
            .collect();
        Self {
            library: LazyHash::new(self.library_builder().with_inputs(inputs).build()),
            ..self
        }
    }

    pub(crate) fn for_document(&self, main: &Path, inputs: &[(&str, String)]) -> Option<Self> {
        let main = file_id(main)?;
        let world = Self {
            main,
            ..self.clone()
        };
        Some(world.with_inputs(inputs))
    }

    fn library_builder(&self) -> LibraryBuilder {
        self.layout.library().with_refinements(self.refinements)
    }

    #[must_use]
    pub fn with_page_layout(mut self, layout: PageLayout) -> Self {
        self.layout = layout;
        self.library = LazyHash::new(self.library_builder().build());
        self
    }

    #[must_use]
    pub fn with_refinements(mut self, refinements: Refinements) -> Self {
        self.refinements = refinements;
        self.library = LazyHash::new(self.library_builder().build());
        self
    }

    #[must_use]
    pub fn layout(&self) -> PageLayout {
        self.layout
    }

    /// The folders for the packages, in the sequence of the search. A folder is a
    /// package itself if it has a `typst.toml`. Then it has the namespace `local`.
    /// Other folders have a package at `namespace/name/version`.
    #[must_use]
    pub fn with_packages(mut self, packages: Vec<PathBuf>) -> Self {
        self.set_packages(packages);
        self
    }

    #[must_use]
    pub fn packages(&self) -> &[PathBuf] {
        &self.packages
    }

    pub fn set_packages(&mut self, packages: Vec<PathBuf>) {
        self.suggested = own_packages(&packages)
            .into_iter()
            .filter_map(|package| {
                let spec = package.name.to_string().parse().ok()?;
                Some((spec, package.description.map(Into::into)))
            })
            .collect();
        self.packages = packages;
    }

    /// Each import of this package reads the files in the folder, whatever its version is.
    pub fn set_tried_package(&mut self, package: Option<TriedPackage>) {
        self.tried_package = package;
    }

    /// If the project is a package, each import of its name and version reads the files of the
    /// project, also the texts that are not saved. Without this, the import finds an older copy.
    fn follow_own_package(&mut self) {
        let Some(root) = &self.root else {
            return;
        };
        let open = file_id(Path::new(PACKAGE_MANIFEST)).and_then(|id| self.overlays.get(&id));
        let manifest = match open {
            Some(overlay) => Some(overlay.source.text().to_owned()),
            None => std::fs::read_to_string(root.join(PACKAGE_MANIFEST)).ok(),
        };
        let own = manifest
            .and_then(|text| parse_manifest(&text).ok())
            .map(|package| (package.name, package.version));
        if own == self.own_package {
            return;
        }
        self.own_package = own;
        self.overlays
            .retain(|id, _| matches!(id.get().root(), VirtualRoot::Project));
        let texts: Vec<(FileId, String)> = self
            .overlays
            .iter()
            .map(|(&id, overlay)| (id, overlay.source.text().to_owned()))
            .collect();
        for (id, text) in texts {
            for id in self.package_ids(id) {
                self.set_source(Source::new(id, text.clone()));
            }
        }
    }

    /// The IDs that a file of the project has for an import of its package.
    fn package_ids(&self, id: FileId) -> impl Iterator<Item = FileId> + use<> {
        let own = self.own_package.clone();
        let namespaces = [LOCAL_NAMESPACE, UNIVERSE];
        own.into_iter().flat_map(move |(name, version)| {
            namespaces.into_iter().map(move |namespace| {
                let spec = PackageSpec {
                    namespace: namespace.into(),
                    name: name.clone(),
                    version,
                };
                let path = id.get().vpath().clone();
                FileId::new(RootedPath::new(VirtualRoot::Package(spec), path))
            })
        })
    }

    /// The name and version for an import of the package in the folder of the project.
    pub(crate) fn own_package(&self) -> Option<String> {
        let (name, version) = self.own_package.as_ref()?;
        Some(format!("@preview/{name}:{version}"))
    }

    /// The path in the project. A file of the package in this folder has one too.
    pub(crate) fn path_in_project(&self, id: FileId) -> Option<PathBuf> {
        let rooted = id.get();
        let is_here = match rooted.root() {
            VirtualRoot::Project => true,
            VirtualRoot::Package(spec) => self.is_own_package(spec),
        };
        is_here.then(|| PathBuf::from(rooted.vpath().get_without_slash()))
    }

    fn is_own_package(&self, spec: &PackageSpec) -> bool {
        self.own_package
            .as_ref()
            .is_some_and(|(name, version)| *name == spec.name && *version == spec.version)
    }

    #[must_use]
    pub fn with_downloader(mut self, downloader: Option<Arc<dyn Downloader>>) -> Self {
        self.set_downloader(downloader);
        self
    }

    pub fn set_downloader(&mut self, downloader: Option<Arc<dyn Downloader>>) {
        self.downloader = downloader;
    }

    #[must_use]
    pub fn open(fonts: Arc<Fonts>, today: Option<Datetime>, root: PathBuf, main: &Path) -> Self {
        let mut world = Self {
            root: Some(root),
            main: file_id(main).unwrap_or_else(main_id),
            ..Self::new(fonts, today)
        };
        world.follow_own_package();
        world
    }

    pub fn set_main_text(&mut self, text: &str) {
        self.set_overlay(self.main, text);
    }

    pub(crate) fn earlier(&self) -> Option<&PagedDocument> {
        self.earlier.as_ref()
    }

    pub(crate) fn set_earlier(&mut self, document: Option<PagedDocument>) {
        self.earlier = document;
    }

    pub(crate) fn has_old_files(&self) -> bool {
        self.files.are_old()
    }

    pub(crate) fn misses_packages(&self) -> bool {
        self.files.has_missing_folders()
    }

    pub(crate) fn missing_packages(&self) -> BTreeSet<PackageName> {
        let files = self.files.without_package().into_iter();
        files
            .filter_map(|id| match id.get().root() {
                VirtualRoot::Package(spec) => Some(PackageName::from(spec)),
                VirtualRoot::Project => None,
            })
            .collect()
    }

    pub(crate) fn read_files_again(&mut self) {
        self.follow_own_package();
        self.files = self.files.read_again();
        for overlay in self.overlays.values_mut() {
            overlay.is_used = Arc::default();
        }
    }

    /// The files that the compilation asked for, also the ones that are not there.
    pub(crate) fn used_files(&self) -> HashSet<FileId> {
        let overlays = self.overlays.iter();
        let open = overlays.filter(|(_, overlay)| overlay.is_used.load(Ordering::Relaxed));
        open.map(|(&id, _)| id).chain(self.files.used()).collect()
    }

    /// Whether the compilation read this text in the file.
    pub(crate) fn has_read(&self, id: FileId, text: &str) -> bool {
        match self.overlays.get(&id) {
            Some(overlay) => overlay.source.text() == text,
            None => {
                self.files.has_read(id, text)
                    || self.package_ids(id).any(|id| self.files.has_read(id, text))
            }
        }
    }

    pub fn set_text(&mut self, path: &Path, text: &str) {
        if let Some(id) = file_id(path) {
            self.set_overlay(id, text);
        }
    }

    pub fn remove_text(&mut self, path: &Path) {
        if let Some(id) = file_id(path) {
            self.overlays.remove(&id);
            for id in self.package_ids(id) {
                self.overlays.remove(&id);
            }
        }
    }

    fn read(&self, id: FileId) -> FileResult<Vec<u8>> {
        let rooted = id.get();
        let root = match rooted.root() {
            VirtualRoot::Package(spec) => self.package_root(spec)?,
            VirtualRoot::Project => self.root.clone().ok_or(FileError::AccessDenied)?,
        };
        let path = rooted
            .vpath()
            .realize(&root)
            .map_err(|_| FileError::AccessDenied)?;
        self.files.will_read(&path);
        let content = std::fs::read(&path).map_err(|error| FileError::from_io(error, &path))?;
        Ok(match rooted.root() {
            VirtualRoot::Package(spec)
                if self.is_tried(spec) && path == root.join(PACKAGE_MANIFEST) =>
            {
                manifest_with(content, &spec.version.to_string())
            }
            _ => content,
        })
    }

    fn is_tried(&self, spec: &PackageSpec) -> bool {
        let mut tried = self.tried_package.iter();
        spec.namespace == LOCAL_NAMESPACE && tried.any(|tried| spec.name == tried.name.as_str())
    }

    fn package_root(&self, spec: &PackageSpec) -> FileResult<PathBuf> {
        if let Some(root) = &self.root
            && self.is_own_package(spec)
        {
            return Ok(root.clone());
        }
        if let Some(tried) = &self.tried_package
            && self.is_tried(spec)
        {
            return Ok(tried.folder.clone());
        }
        let relative = Path::new(spec.namespace.as_str())
            .join(spec.name.as_str())
            .join(spec.version.to_string());
        let mut other_version = None;
        for folder in &self.packages {
            let manifest = folder.join(PACKAGE_MANIFEST);
            if manifest.is_file() {
                self.files.will_read(&manifest);
                match package_in(folder) {
                    Some(package)
                        if spec.namespace != LOCAL_NAMESPACE || package.name != spec.name => {}
                    Some(package) if package.version == spec.version => return Ok(folder.clone()),
                    Some(package) => other_version = Some(package.version),
                    None => {}
                }
            } else if folder.join(&relative).is_dir() {
                return Ok(folder.join(&relative));
            }
        }
        self.download(spec)
            .inspect_err(|_| {
                for folder in &self.packages {
                    self.files.did_not_find(folder.join(&relative));
                }
            })
            .map_err(|error| match (error, other_version) {
                (FileError::Package(PackageError::NotFound(spec)), Some(version)) => {
                    FileError::Package(PackageError::VersionNotFound(spec, version))
                }
                (error, _) => error,
            })
    }

    fn download(&self, spec: &PackageSpec) -> FileResult<PathBuf> {
        let Some(downloader) = &self.downloader else {
            return Err(FileError::Package(PackageError::NotFound(spec.clone())));
        };
        downloader
            .download(&PackageName::from(spec))
            .map_err(|error| {
                FileError::Package(match error {
                    DownloadError::NotFound => PackageError::NotFound(spec.clone()),
                    DownloadError::VersionNotFound(latest) => match latest.parse() {
                        Ok(latest) => PackageError::VersionNotFound(spec.clone(), latest),
                        Err(_) => PackageError::NotFound(spec.clone()),
                    },
                    DownloadError::Failed(message) => {
                        PackageError::NetworkFailed(Some(message.into()))
                    }
                })
            })
    }

    #[must_use]
    pub fn main_text(&self) -> &str {
        self.overlays
            .get(&self.main)
            .map_or("", |overlay| overlay.source.text())
    }

    pub(crate) fn set_source(&mut self, source: Source) {
        self.overlays.insert(source.id(), Overlay::new(source));
    }

    fn set_overlay(&mut self, id: FileId, text: &str) {
        for id in self.package_ids(id) {
            self.set_one_overlay(id, text);
        }
        self.set_one_overlay(id, text);
    }

    fn set_one_overlay(&mut self, id: FileId, text: &str) {
        let Some(Overlay { source, .. }) = self.overlays.get_mut(&id) else {
            self.set_source(Source::new(id, text.to_owned()));
            return;
        };
        if source.text() != text {
            source.replace(text);
        }
    }
}

/// The folders where Typst looks for packages: the ones of the person, and the
/// downloaded ones.
#[must_use]
pub fn package_folders() -> Vec<PathBuf> {
    let data = directories::BaseDirs::new()
        .map(|folders| folders.data_dir().join("typst").join("packages"));
    data.into_iter().chain(package_cache()).collect()
}

pub(crate) fn file_id(path: &Path) -> Option<FileId> {
    let parts: Vec<&str> = path
        .components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let vpath = VirtualPath::new(parts.join("/")).ok()?;
    Some(FileId::new(RootedPath::new(VirtualRoot::Project, vpath)))
}

#[expect(clippy::expect_used, reason = "the constant path is valid")]
fn main_id() -> FileId {
    file_id(Path::new("main.typ")).expect("main.typ is a valid path")
}

impl typst::World for World {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.fonts.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if let Some(overlay) = self.overlays.get(&id) {
            return Ok(overlay.read().clone());
        }
        self.files.source(id, || self.read(id))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(overlay) = self.overlays.get(&id) {
            return Ok(Bytes::new(overlay.read().text().as_bytes().to_vec()));
        }
        self.files.bytes(id, || self.read(id))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.fonts.get(index).cloned()
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let _ = offset;
        self.today
    }
}

impl typst_ide::IdeWorld for World {
    fn packages(&self) -> &[(PackageSpec, Option<EcoString>)] {
        &self.suggested
    }

    fn upcast(&self) -> &dyn typst::World {
        self
    }
}

/// Typst refuses a package if its manifest has a different version than the import. A draft
/// has the number of the next version, while the book still imports the number from before.
fn manifest_with(content: Vec<u8>, version: &str) -> Vec<u8> {
    let table = std::str::from_utf8(&content).ok();
    let Some(mut table) = table.and_then(|text| text.parse::<toml::Table>().ok()) else {
        return content;
    };
    if let Some(toml::Value::Table(package)) = table.get_mut("package") {
        package.insert("version".to_owned(), version.into());
    }
    table.to_string().into_bytes()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Mutex;

    use tempfile::TempDir;

    use super::*;
    use crate::compile::{Severity, compile, compile_current};

    #[test]
    fn only_the_version_with_the_corrections_has_a_suffix() {
        assert_eq!(PageLayout::Corrected.label("0.15.1"), "0.15.1-pw");
        assert_eq!(PageLayout::Official.label("0.15.1"), "0.15.1");
    }

    fn folder(files: &[(&str, &str)]) -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = folder.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        folder
    }

    fn project(root: &Path) -> World {
        World::open(
            Arc::new(Fonts::embedded()),
            None,
            root.to_path_buf(),
            Path::new("main.typ"),
        )
    }

    fn errors(world: &World) -> Vec<String> {
        compile(world)
            .diagnostics
            .into_iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .map(|diagnostic| diagnostic.message)
            .collect()
    }

    #[test]
    fn a_project_world_reads_imports_from_the_folder() {
        let folder = folder(&[
            ("main.typ", "#import \"lib/names.typ\": name\nHello #name."),
            ("lib/names.typ", "#let name = [Typst]"),
        ]);

        assert_eq!(errors(&project(folder.path())), Vec::<String>::new());
    }

    fn analysis(world: &Mutex<World>) -> crate::Analysis {
        let main = world.lock().unwrap().root.clone().unwrap().join("main.typ");
        let text = fs::read_to_string(main).unwrap();
        crate::job::analyze(world, &text).analysis.unwrap()
    }

    #[test]
    fn a_compilation_knows_the_files_that_it_used() {
        let folder = folder(&[
            ("main.typ", "#read(\"data.txt\") #include \"one.typ\""),
            ("one.typ", "One."),
            ("data.txt", "Text."),
            ("script.py", "print()"),
        ]);
        let mut world = project(folder.path());
        world.set_text(Path::new("one.typ"), "One.");
        world.set_text(Path::new("script.py"), "print(1)");
        let world = Mutex::new(world);

        for analysis in [analysis(&world), analysis(&world)] {
            for (file, is_used) in [
                ("main.typ", true),
                ("one.typ", true),
                ("data.txt", true),
                ("script.py", false),
            ] {
                assert_eq!(analysis.uses(Path::new(file)), is_used, "{file}");
            }
        }
    }

    #[test]
    fn a_file_that_a_compilation_did_not_find_counts_as_used() {
        let folder = folder(&[("main.typ", "#read(\"data.txt\")")]);
        let world = Mutex::new(project(folder.path()));

        assert!(analysis(&world).uses(Path::new("data.txt")));
    }

    #[test]
    fn the_help_for_a_text_adds_no_used_files() {
        let folder = folder(&[("main.typ", "Text."), ("notes.typ", "Notes.")]);
        let analysis = analysis(&Mutex::new(project(folder.path())));

        let notes = Path::new("notes.typ");
        let _ = analysis.completions(Some(notes), "#re", 3, true);

        assert!(!analysis.uses(notes));
    }

    #[test]
    fn a_compilation_knows_the_text_that_it_read() {
        let folder = folder(&[
            ("main.typ", "#include \"one.typ\"\n#include \"two.typ\""),
            ("one.typ", "One."),
            ("two.typ", "Two."),
        ]);
        let mut world = project(folder.path());
        world.set_text(Path::new("two.typ"), "Second.");
        let analysis = analysis(&Mutex::new(world));

        assert!(analysis.has_read(Path::new("one.typ"), "One."));
        assert!(!analysis.has_read(Path::new("one.typ"), "Other."));
        assert!(analysis.has_read(Path::new("two.typ"), "Second."));
        assert!(!analysis.has_read(Path::new("two.typ"), "Two."));
        assert!(!analysis.has_read(Path::new("three.typ"), ""));
    }

    #[test]
    fn data_files_are_readable() {
        let folder = folder(&[("main.typ", "#read(\"data.txt\")"), ("data.txt", "Text.")]);

        assert_eq!(errors(&project(folder.path())), Vec::<String>::new());
    }

    #[test]
    fn an_overlay_replaces_the_text_on_disk() {
        let folder = folder(&[("main.typ", "#panic()")]);
        let mut world = project(folder.path());

        world.set_text(Path::new("main.typ"), "No problem.");

        assert_eq!(errors(&world), Vec::<String>::new());
    }

    #[test]
    fn an_overlay_of_an_included_file_is_used() {
        let folder = folder(&[("main.typ", "#include \"part.typ\""), ("part.typ", "Fine.")]);
        let mut world = project(folder.path());

        world.set_text(Path::new("part.typ"), "#panic()");

        assert_eq!(errors(&world).len(), 1);
    }

    #[test]
    fn a_removed_overlay_gives_the_file_on_disk_again() {
        let folder = folder(&[("main.typ", "#include \"part.typ\"")]);
        let mut world = project(folder.path());
        world.set_text(Path::new("part.typ"), "Unsaved.");
        assert_eq!(errors(&world), Vec::<String>::new());

        world.remove_text(Path::new("part.typ"));

        assert_eq!(errors(&world).len(), 1);
    }

    #[test]
    fn a_missing_file_gives_an_error() {
        let folder = folder(&[("main.typ", "#include \"missing.typ\"")]);

        assert_eq!(errors(&project(folder.path())).len(), 1);
    }

    #[test]
    fn a_package_comes_from_the_first_package_folder_that_has_it() {
        let packages = folder(&[
            (
                "local/greeting/0.1.0/typst.toml",
                "[package]\nname = \"greeting\"\nversion = \"0.1.0\"\nentrypoint = \"lib.typ\"\n",
            ),
            ("local/greeting/0.1.0/lib.typ", "#let greet = [Hello]"),
        ]);
        let empty = tempfile::tempdir().unwrap();
        let folder = folder(&[(
            "main.typ",
            "#import \"@local/greeting:0.1.0\": greet\n#greet",
        )]);

        let world = project(folder.path()).with_packages(vec![
            empty.path().to_path_buf(),
            packages.path().to_path_buf(),
        ]);

        assert_eq!(errors(&world), Vec::<String>::new());
    }

    fn own_package(version: &str) -> TempDir {
        folder(&[
            (
                "typst.toml",
                &format!(
                    "[package]\nname = \"paper\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n"
                ),
            ),
            ("lib.typ", "#let sheet = [Laid paper]"),
        ])
    }

    #[test]
    fn a_folder_that_is_a_package_is_ready_for_an_import() {
        let (package, empty) = (own_package("1.2.0"), tempfile::tempdir().unwrap());
        let folder = folder(&[("main.typ", "#import \"@local/paper:1.2.0\": sheet\n#sheet")]);

        let world = project(folder.path()).with_packages(vec![
            empty.path().to_path_buf(),
            package.path().to_path_buf(),
        ]);

        assert_eq!(errors(&world), Vec::<String>::new());
    }

    #[test]
    fn a_folder_with_a_different_version_of_the_package_tells_its_version() {
        let package = own_package("1.3.0");
        let folder = folder(&[("main.typ", "#import \"@local/paper:1.2.0\": *")]);

        let world = project(folder.path()).with_packages(vec![package.path().to_path_buf()]);

        let errors = errors(&world);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("1.3.0"), "{errors:?}");
    }

    #[test]
    fn a_new_version_in_the_package_folder_makes_the_pages_old() {
        let package = own_package("1.2.0");
        let folder = folder(&[("main.typ", "#import \"@local/paper:1.2.0\": *")]);
        let world = project(folder.path()).with_packages(vec![package.path().to_path_buf()]);
        assert!(compile_current(&world).document.is_some());
        assert!(!world.has_old_files());

        let manifest = package.path().join("typst.toml");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(&manifest, format!("{text}description = \"Paper\"\n")).unwrap();

        assert!(world.has_old_files());
    }

    /// A package whose sheet has this kind of paper.
    fn package_with(version: &str, sheet: &str) -> TempDir {
        let package = own_package(version);
        fs::write(package.path().join("lib.typ"), sheet_of(sheet)).unwrap();
        package
    }

    fn sheet_of(kind: &str) -> String {
        format!("#let sheet = \"{kind}\"")
    }

    /// The kind of paper that an import of this version gives.
    fn sheet(world: &mut World, version: &str) -> String {
        world.set_main_text(&format!(
            "#import \"@local/paper:{version}\": sheet\n#panic(sheet)"
        ));
        world.read_files_again();
        let errors = errors(world);
        assert_eq!(errors.len(), 1, "{errors:?}");
        let sheet = errors[0].strip_prefix("panicked with: ");
        sheet.unwrap_or(&errors[0]).trim_matches('"').to_owned()
    }

    #[test]
    fn a_package_project_imports_its_own_files_and_the_texts_that_are_not_saved() {
        let (package, older) = (package_with("1.2.0", "Laid"), package_with("1.2.0", "Wove"));
        let mut world = project(package.path()).with_packages(vec![older.path().to_path_buf()]);
        assert_eq!(sheet(&mut world, "1.2.0"), "Laid");

        world.set_text(Path::new("lib.typ"), &sheet_of("Rag"));
        assert_eq!(sheet(&mut world, "1.2.0"), "Rag");
        world.set_text(Path::new("lib.typ"), &sheet_of("Linen"));
        assert_eq!(sheet(&mut world, "1.2.0"), "Linen");

        world.remove_text(Path::new("lib.typ"));
        assert_eq!(sheet(&mut world, "1.2.0"), "Laid");
    }

    #[test]
    fn a_new_version_in_an_open_manifest_counts_at_once() {
        let package = package_with("1.2.0", "Laid");
        let mut world = project(package.path());
        world.set_text(Path::new("lib.typ"), &sheet_of("Rag"));
        let manifest = fs::read_to_string(package.path().join("typst.toml")).unwrap();

        let manifest = manifest.replace("1.2.0", "2.0.0");
        world.set_text(Path::new("typst.toml"), &manifest);

        assert_eq!(sheet(&mut world, "2.0.0"), "Rag");
    }

    #[test]
    fn a_book_can_try_a_package_whatever_version_it_imports() {
        let (package, older) = (package_with("1.3.0", "Rag"), package_with("1.2.0", "Laid"));
        let book = folder(&[]);
        let mut world = project(book.path()).with_packages(vec![older.path().to_path_buf()]);

        world.set_tried_package(Some(TriedPackage {
            name: "paper".to_owned(),
            folder: package.path().to_path_buf(),
        }));
        assert_eq!(sheet(&mut world, "1.2.0"), "Rag");

        world.set_tried_package(None);
        assert_eq!(sheet(&mut world, "1.2.0"), "Laid");
    }

    #[test]
    fn a_package_that_is_not_installed_gives_an_error() {
        let packages = tempfile::tempdir().unwrap();
        let folder = folder(&[("main.typ", "#import \"@local/missing:0.1.0\": *")]);

        let world = project(folder.path()).with_packages(vec![packages.path().to_path_buf()]);

        let errors = errors(&world);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("missing"), "{errors:?}");
    }

    #[derive(Debug)]
    struct FakeDownloader {
        folder: PathBuf,
        failure: Option<DownloadError>,
        calls: Mutex<Vec<PackageName>>,
    }

    impl FakeDownloader {
        fn new(folder: &Path, failure: Option<DownloadError>) -> Arc<Self> {
            Arc::new(Self {
                folder: folder.to_path_buf(),
                failure,
                calls: Mutex::new(Vec::new()),
            })
        }

        fn calls(&self) -> Vec<String> {
            self.calls
                .lock()
                .unwrap()
                .iter()
                .map(ToString::to_string)
                .collect()
        }
    }

    impl Downloader for FakeDownloader {
        fn download(&self, package: &PackageName) -> Result<PathBuf, DownloadError> {
            self.calls.lock().unwrap().push(package.clone());
            if let Some(failure) = &self.failure {
                return Err(failure.clone());
            }
            let folder = self
                .folder
                .join(&package.namespace)
                .join(&package.name)
                .join(&package.version);
            fs::create_dir_all(&folder).unwrap();
            fs::write(
                folder.join("typst.toml"),
                "[package]\nname = \"greeting\"\nversion = \"0.1.0\"\nentrypoint = \"lib.typ\"\n",
            )
            .unwrap();
            fs::write(folder.join("lib.typ"), "#let greet = [Hello]").unwrap();
            Ok(folder)
        }
    }

    fn downloading(
        main: &str,
        failure: Option<DownloadError>,
    ) -> (World, Arc<FakeDownloader>, TempDir, TempDir) {
        let packages = tempfile::tempdir().unwrap();
        let downloader = FakeDownloader::new(packages.path(), failure);
        let folder = folder(&[("main.typ", main)]);
        let world = project(folder.path())
            .with_packages(vec![packages.path().to_path_buf()])
            .with_downloader(Some(Arc::clone(&downloader) as Arc<dyn Downloader>));
        (world, downloader, packages, folder)
    }

    const PREVIEW_IMPORT: &str = "#import \"@preview/greeting:0.1.0\": greet\n#greet";

    #[test]
    fn a_missing_preview_package_comes_from_the_downloader() {
        let (world, downloader, _packages, _folder) = downloading(PREVIEW_IMPORT, None);

        assert_eq!(errors(&world), Vec::<String>::new());
        assert_eq!(downloader.calls(), ["@preview/greeting:0.1.0"]);
    }

    #[test]
    fn a_missing_package_of_another_namespace_comes_from_the_downloader_too() {
        let (world, downloader, _packages, _folder) =
            downloading("#import \"@local/greeting:0.1.0\": greet\n#greet", None);

        assert_eq!(errors(&world), Vec::<String>::new());
        assert_eq!(downloader.calls(), ["@local/greeting:0.1.0"]);
    }

    #[test]
    fn a_failed_download_names_the_problem() {
        let failure = DownloadError::Failed("no connection".to_owned());
        let (world, _downloader, _packages, _folder) = downloading(PREVIEW_IMPORT, Some(failure));

        let errors = errors(&world);

        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("no connection"), "{errors:?}");
    }

    #[test]
    fn a_missing_version_names_the_latest_version() {
        let failure = DownloadError::VersionNotFound("0.2.0".to_owned());
        let (world, _downloader, _packages, _folder) = downloading(PREVIEW_IMPORT, Some(failure));

        let errors = errors(&world);

        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("0.2.0"), "{errors:?}");
    }

    #[test]
    fn files_outside_the_folder_are_not_readable() {
        let folder = folder(&[
            ("book/main.typ", "#read(\"../secret.txt\")"),
            ("secret.txt", "secret"),
        ]);

        assert_eq!(errors(&project(&folder.path().join("book"))).len(), 1);
    }
}
