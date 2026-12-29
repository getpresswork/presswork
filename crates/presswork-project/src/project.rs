use std::cmp::Ordering;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use presswork_git::Address;

use crate::error::{ProfileChangeError, ProjectError};
use crate::manifest::{
    ExportProfile, MANIFEST, Manifest, ProfileChange, with_ignored_check, with_pin,
    with_profile_change, with_room_after_italics, with_tests_before_export,
};
use crate::packages::with_repository;
use crate::publication::{Publication, with_publication};
use crate::template::{TITLE, Template};
use crate::write::write_whole;

#[derive(Debug, Clone)]
pub struct Project {
    root: PathBuf,
    manifest: Manifest,
    files: Vec<PathBuf>,
}

impl Project {
    pub fn open(root: &Path) -> Result<Self, ProjectError> {
        Ok(Self {
            root: root.to_path_buf(),
            manifest: read_manifest(root)?,
            files: project_files(root)?,
        })
    }

    pub fn create(root: &Path, template: Template) -> Result<Self, ProjectError> {
        let manifest = root.join(MANIFEST);
        if !manifest.exists() {
            let name = root.file_name().map_or_else(
                || "Project".to_owned(),
                |name| name.to_string_lossy().into_owned(),
            );
            if !root.join("main.typ").exists() {
                write_template(root, template, &markup_text(&name))?;
            }
            write_new(&manifest, &manifest_text(name))?;
        }
        Self::open(root)
    }

    #[must_use]
    pub fn main_candidate(root: &Path) -> Option<PathBuf> {
        if root.join(MANIFEST).exists() {
            return None;
        }
        let typst: Vec<PathBuf> = project_files(root)
            .ok()?
            .into_iter()
            .filter(|path| path.extension().is_some_and(|extension| extension == "typ"))
            .collect();
        let main = PathBuf::from("main.typ");
        if typst.contains(&main) {
            return Some(main);
        }
        let top: Vec<&PathBuf> = typst
            .iter()
            .filter(|path| path.components().count() == 1)
            .collect();
        let candidates = if top.is_empty() {
            typst.iter().collect()
        } else {
            top
        };
        if let [only] = candidates.as_slice() {
            return Some((*only).clone());
        }
        let texts: Vec<(&PathBuf, String)> = typst
            .iter()
            .map(|path| {
                (
                    path,
                    fs::read_to_string(root.join(path)).unwrap_or_default(),
                )
            })
            .collect();
        candidates
            .iter()
            .find(|candidate| {
                let name = candidate
                    .file_name()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                !texts
                    .iter()
                    .any(|(path, text)| path != *candidate && text.contains(&name))
            })
            .or_else(|| candidates.first())
            .map(|candidate| (*candidate).clone())
    }

    pub fn adopt(root: &Path) -> Result<Self, ProjectError> {
        let main = Self::main_candidate(root)
            .ok_or_else(|| ProjectError::NoTypstFile(root.to_path_buf()))?;
        let name = root.file_name().map_or_else(
            || "Project".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        write_new(&root.join(MANIFEST), &default_manifest(&name, &main))?;
        Self::open(root)
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    #[must_use]
    pub fn main(&self) -> PathBuf {
        self.root.join(&self.manifest.main)
    }

    #[must_use]
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub fn refresh_files(&mut self) -> Result<(), ProjectError> {
        self.files = project_files(&self.root)?;
        Ok(())
    }

    /// Reads the manifest that a person or another program changed. Gives `true` if it
    /// is different. After an error, the project keeps the manifest that it has.
    pub fn read_manifest_again(&mut self) -> Result<bool, ProjectError> {
        let manifest = read_manifest(&self.root)?;
        let is_new = manifest != self.manifest;
        self.manifest = manifest;
        Ok(is_new)
    }

    /// Writes the Typst version and the choice of the corrections, which only the
    /// built-in Typst uses.
    pub fn set_typst(&mut self, pin: &str, corrections: bool) -> Result<(), ProjectError> {
        self.edit_manifest(|text| with_pin(text, pin, corrections))
    }

    /// Writes whether an italic letter gets room before an upright character.
    pub fn set_room_after_italics(&mut self, on: bool) -> Result<(), ProjectError> {
        self.edit_manifest(|text| with_room_after_italics(text, on))
    }

    pub fn set_tests_before_export(&mut self, on: bool) -> Result<(), ProjectError> {
        self.edit_manifest(|text| with_tests_before_export(text, on))
    }

    /// Writes the Git repository of a package, or removes the package from the project.
    pub fn set_repository(
        &mut self,
        name: &str,
        address: Option<&Address>,
    ) -> Result<(), ProjectError> {
        self.edit_manifest(|text| with_repository(text, name, address))
    }

    /// Writes the name of a source check that the project does not use.
    pub fn ignore_check(&mut self, name: &str) -> Result<(), ProjectError> {
        self.edit_manifest(|text| with_ignored_check(text, name))
    }

    fn edit_manifest(
        &mut self,
        change: impl FnOnce(&str) -> Result<String, ProjectError>,
    ) -> Result<(), ProjectError> {
        let path = self.root.join(MANIFEST);
        let text = fs::read_to_string(&path).map_err(|source| ProjectError::Io { path, source })?;
        let text = change(&text)?;
        let manifest = Manifest::parse(&text)?;
        self.write_manifest(&text)?;
        self.manifest = manifest;
        Ok(())
    }

    pub fn change_profiles(&mut self, change: &ProfileChange) -> Result<(), ProfileChangeError> {
        let path = self.root.join(MANIFEST);
        let text = fs::read_to_string(&path).map_err(|source| ProjectError::Io { path, source })?;
        let saved = Manifest::parse(&text)?;
        let profiles = saved.export_profiles();
        let index = change.index();
        if let Some(index) = index
            && (index >= profiles.len()
                || profiles.get(index) != self.manifest.export_profiles().get(index))
        {
            self.manifest.exports = saved.exports;
            return Err(ProfileChangeError::Changed);
        }
        if let Some(profile) = change.profile() {
            let others: Vec<ExportProfile> = profiles
                .into_iter()
                .enumerate()
                .filter(|(other, _)| Some(*other) != index)
                .map(|(_, profile)| profile)
                .collect();
            let problems = profile.problems(&others, &saved.main);
            if !problems.is_empty() {
                return Err(ProfileChangeError::NotValid(problems));
            }
        }
        let text = with_profile_change(&text, change)?;
        let manifest = Manifest::parse(&text)?;
        self.write_manifest(&text)?;
        self.manifest.exports = manifest.exports;
        Ok(())
    }

    pub fn change_publication(&mut self, publication: &Publication) -> Result<(), ProjectError> {
        let path = self.root.join(MANIFEST);
        let text = fs::read_to_string(&path).map_err(|source| ProjectError::Io { path, source })?;
        let text = with_publication(&text, publication)?;
        let manifest = Manifest::parse(&text)?;
        self.write_manifest(&text)?;
        self.manifest.publication = manifest.publication;
        Ok(())
    }

    fn write_manifest(&self, text: &str) -> Result<(), ProjectError> {
        let path = self.root.join(MANIFEST);
        write_whole(&path, text).map_err(|source| ProjectError::Io { path, source })
    }
}

fn read_manifest(root: &Path) -> Result<Manifest, ProjectError> {
    let path = root.join(MANIFEST);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(ProjectError::NoManifest(root.to_path_buf()));
        }
        Err(source) => return Err(ProjectError::Io { path, source }),
    };
    let manifest = Manifest::parse(&text)?;
    if !is_inside(&manifest.main) {
        return Err(ProjectError::MainOutside(manifest.main));
    }
    if !root.join(&manifest.main).is_file() {
        return Err(ProjectError::MainMissing(manifest.main));
    }
    Ok(manifest)
}

#[must_use]
pub fn default_manifest(name: &str, main: &Path) -> String {
    let mut text = manifest_text(name.to_owned());
    if main != Path::new("main.typ") {
        let path = main
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let _ = writeln!(text, "main = {}", toml::Value::String(path));
    }
    text
}

#[must_use]
pub fn template_files(template: Template, name: &str) -> Vec<(PathBuf, String)> {
    let title = markup_text(name);
    template
        .files()
        .iter()
        .map(|(path, text)| (PathBuf::from(path), text.replace(TITLE, &title)))
        .chain([(PathBuf::from(MANIFEST), manifest_text(name.to_owned()))])
        .collect()
}

fn manifest_text(name: String) -> String {
    let quoted = toml::Value::String(name).to_string();
    format!("[project]\nname = {quoted}\n")
}

fn write_template(root: &Path, template: Template, title: &str) -> Result<(), ProjectError> {
    for (name, text) in template.files() {
        let path = root.join(name);
        if path.exists() {
            continue;
        }
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|source| ProjectError::Io {
                path: folder.to_path_buf(),
                source,
            })?;
        }
        write_new(&path, &text.replace(TITLE, title))?;
    }
    Ok(())
}

fn write_new(path: &Path, text: &str) -> Result<(), ProjectError> {
    write_whole(path, text).map_err(|source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn markup_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(
            character,
            '\\' | '*' | '_' | '#' | '[' | ']' | '$' | '`' | '<' | '>' | '@'
        ) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

pub(crate) fn is_inside(path: &Path) -> bool {
    path.components()
        .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

fn project_files(root: &Path) -> Result<Vec<PathBuf>, ProjectError> {
    let mut files = Vec::new();
    list(root, Path::new(""), &mut files)?;
    files.sort_by(|first, second| natural_order(first, second));
    Ok(files)
}

/// The order of a person: "table2" comes before "table10", and capital letters
/// do not change the place.
#[must_use]
pub fn natural_order(first: &Path, second: &Path) -> Ordering {
    let names = |path: &Path| -> Vec<String> {
        path.components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    let (first, second) = (names(first), names(second));
    first
        .iter()
        .zip(&second)
        .map(|(first, second)| compare_names(first, second))
        .find(|order| order.is_ne())
        .unwrap_or_else(|| first.len().cmp(&second.len()))
}

fn compare_names(first: &str, second: &str) -> Ordering {
    let (mut left, mut right) = (first, second);
    while let (Some(one), Some(other)) = (left.chars().next(), right.chars().next()) {
        let order = if one.is_ascii_digit() && other.is_ascii_digit() {
            let (number, rest) = number_at_start(left);
            left = rest;
            let (other_number, rest) = number_at_start(right);
            right = rest;
            (number.len(), number).cmp(&(other_number.len(), other_number))
        } else {
            left = &left[one.len_utf8()..];
            right = &right[other.len_utf8()..];
            one.to_lowercase().cmp(other.to_lowercase())
        };
        if order.is_ne() {
            return order;
        }
    }
    left.len().cmp(&right.len()).then_with(|| first.cmp(second))
}

fn number_at_start(name: &str) -> (&str, &str) {
    let end = name
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(name.len());
    let (digits, rest) = name.split_at(end);
    (digits.trim_start_matches('0'), rest)
}

fn list(root: &Path, relative: &Path, files: &mut Vec<PathBuf>) -> Result<(), ProjectError> {
    let directory = root.join(relative);
    let io_error = |source| ProjectError::Io {
        path: directory.clone(),
        source,
    };
    for entry in fs::read_dir(&directory).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let path = relative.join(&name);
        let file_type = entry.file_type().map_err(io_error)?;
        if file_type.is_dir() {
            list(root, &path, files)?;
        } else if file_type.is_file() || is_linked_file(&root.join(&path)) {
            files.push(path);
        }
    }
    Ok(())
}

/// A link to a folder does not count, because it can go back to its own parent.
fn is_linked_file(path: &Path) -> bool {
    path.is_symlink() && path.is_file()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    #[test]
    fn the_files_have_the_order_of_a_person() {
        let mut files: Vec<PathBuf> = [
            "main.typ",
            "data/table10.csv",
            "README.md",
            "data/table2.csv",
            "chapters/02-ink.typ",
            "chapters/1-paper.typ",
            "data/Table3.csv",
            "chapters.typ",
        ]
        .map(PathBuf::from)
        .into();

        files.sort_by(|first, second| natural_order(first, second));

        let names: Vec<_> = files.iter().filter_map(|path| path.to_str()).collect();
        assert_eq!(
            names,
            [
                "chapters/1-paper.typ",
                "chapters/02-ink.typ",
                "chapters.typ",
                "data/table2.csv",
                "data/Table3.csv",
                "data/table10.csv",
                "main.typ",
                "README.md",
            ]
        );
    }

    #[test]
    fn two_names_that_differ_only_in_letters_or_zeros_have_a_fixed_order() {
        let order = |first: &str, second: &str| natural_order(Path::new(first), Path::new(second));

        assert_eq!(order("a1", "a1"), Ordering::Equal);
        assert_eq!(order("A1", "a1"), order("a1", "A1").reverse());
        assert_ne!(order("a01", "a1"), Ordering::Equal);
    }
    use crate::error::ProfileProblem;
    use crate::manifest::ExportFormat;

    fn folder(files: &[(&str, &str)]) -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = folder.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        folder
    }

    #[test]
    fn a_folder_with_a_manifest_opens_as_a_project() {
        let folder = folder(&[
            (MANIFEST, "[project]\nname = \"The Book\"\n"),
            ("main.typ", "= Title"),
        ]);

        let project = Project::open(folder.path()).unwrap();

        assert_eq!(project.manifest().name, "The Book");
        assert_eq!(project.main(), folder.path().join("main.typ"));
    }

    #[test]
    fn a_folder_without_a_manifest_is_not_a_project() {
        let folder = folder(&[("main.typ", "")]);

        let error = Project::open(folder.path()).unwrap_err();

        assert!(matches!(error, ProjectError::NoManifest(_)));
    }

    #[test]
    fn a_manifest_that_cannot_be_read_gives_the_problem() {
        let folder = folder(&[("presswork.toml/note.txt", "")]);

        let error = Project::open(folder.path()).unwrap_err();

        assert!(matches!(error, ProjectError::Io { .. }), "{error:?}");
    }

    #[test]
    fn the_main_file_must_be_in_the_project_folder() {
        let folder = folder(&[(MANIFEST, "[project]\nname = \"A\"\nmain = \"../a.typ\"\n")]);

        let error = Project::open(folder.path()).unwrap_err();

        assert!(matches!(error, ProjectError::MainOutside(_)));
    }

    #[test]
    fn the_main_file_must_exist() {
        let folder = folder(&[(MANIFEST, "[project]\nname = \"A\"\n")]);

        let error = Project::open(folder.path()).unwrap_err();

        assert!(matches!(error, ProjectError::MainMissing(_)));
    }

    #[test]
    fn a_manifest_that_changed_on_the_disk_is_read_again() {
        let folder = folder(&[(MANIFEST, "[project]\nname = \"A\"\n"), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();
        assert!(!project.read_manifest_again().unwrap());

        fs::write(folder.path().join(MANIFEST), "[project]\nname = \"B\"\n").unwrap();

        assert!(project.read_manifest_again().unwrap());
        assert_eq!(project.manifest().name, "B");
    }

    #[test]
    fn a_project_keeps_its_manifest_while_the_file_has_an_error() {
        let folder = folder(&[(MANIFEST, "[project]\nname = \"A\"\n"), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();

        for text in [
            "[project",
            "[project]\nname = \"B\"\nmain = \"other.typ\"\n",
        ] {
            fs::write(folder.path().join(MANIFEST), text).unwrap();

            project.read_manifest_again().unwrap_err();

            assert_eq!(project.manifest().name, "A");
        }
    }

    #[test]
    fn a_pin_changes_the_manifest_file_and_the_project() {
        let folder = folder(&[(MANIFEST, "[project]\nname = \"A\"\n"), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();

        project.set_typst("0.14", true).unwrap();

        assert_eq!(project.manifest().typst.as_deref(), Some("0.14"));
        assert_eq!(
            Project::open(folder.path())
                .unwrap()
                .manifest()
                .typst
                .as_deref(),
            Some("0.14")
        );
    }

    const PROFILES: &str = "[project]\nname = \"A\"\n\n[[export]]\nname = \"print\"\n\n\
        [[export]]\nname = \"screen\"\noutput = \"screen.pdf\"\n";

    fn manifest_file(folder: &TempDir) -> String {
        fs::read_to_string(folder.path().join(MANIFEST)).unwrap()
    }

    fn names(project: &Project) -> Vec<&str> {
        project
            .manifest()
            .exports
            .iter()
            .map(|profile| profile.name.as_str())
            .collect()
    }

    #[test]
    fn profile_changes_go_into_the_manifest_file_and_the_project() {
        let folder = folder(&[(MANIFEST, PROFILES), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();

        let proof = ExportProfile::named("proof", ExportFormat::Pdf);
        project.change_profiles(&ProfileChange::Add(proof)).unwrap();
        assert_eq!(names(&project), ["print", "screen", "proof"]);

        let press = ExportProfile::named("press", ExportFormat::Pdf);
        project
            .change_profiles(&ProfileChange::Edit(0, press))
            .unwrap();
        project.change_profiles(&ProfileChange::Remove(1)).unwrap();

        assert_eq!(names(&project), ["press", "proof"]);
        assert_eq!(
            Project::open(folder.path()).unwrap().manifest(),
            project.manifest()
        );
    }

    #[test]
    fn a_profile_that_is_not_valid_does_not_go_into_the_manifest_file() {
        let folder = folder(&[(MANIFEST, PROFILES), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();
        let outside = ExportProfile {
            output: Some(PathBuf::from("../book.pdf")),
            ..ExportProfile::named("screen", ExportFormat::Pdf)
        };

        let result = project.change_profiles(&ProfileChange::Edit(0, outside));

        let Err(ProfileChangeError::NotValid(problems)) = result else {
            panic!("{result:?}");
        };
        assert_eq!(
            problems,
            [ProfileProblem::NameUsed, ProfileProblem::OutputOutside]
        );
        assert_eq!(manifest_file(&folder), PROFILES);
    }

    #[test]
    fn a_new_profile_needs_a_name_that_no_profile_has() {
        let folder = folder(&[(MANIFEST, PROFILES), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();

        for name in ["print", "screen"] {
            let profile = ExportProfile::named(name, ExportFormat::Pdf);
            let result = project.change_profiles(&ProfileChange::Add(profile));
            let Err(ProfileChangeError::NotValid(problems)) = result else {
                panic!("{name}: {result:?}");
            };
            assert_eq!(problems, [ProfileProblem::NameUsed]);
        }
    }

    #[test]
    fn the_details_of_the_book_go_into_the_manifest_file_and_the_project() {
        let folder = folder(&[(MANIFEST, PROFILES), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();
        let details = Publication {
            publisher: "Field Press".to_owned(),
            ..Publication::default()
        };

        project.change_publication(&details).unwrap();

        assert_eq!(project.manifest().publication, details);
        assert_eq!(Publication::of_folder(folder.path()), details);
        assert!(manifest_file(&folder).starts_with(PROFILES));
    }

    #[test]
    fn a_profile_keeps_its_name_in_an_edit() {
        let folder = folder(&[(MANIFEST, PROFILES), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();
        let print = ExportProfile {
            image_ppi: Some(300),
            ..ExportProfile::named("print", ExportFormat::Pdf)
        };

        project
            .change_profiles(&ProfileChange::Edit(0, print.clone()))
            .unwrap();

        assert_eq!(project.manifest().exports[0], print);
    }

    #[test]
    fn different_profiles_in_the_manifest_file_refuse_the_change_and_show() {
        let folder = folder(&[(MANIFEST, PROFILES), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();
        let other = "[project]\nname = \"A\"\n\n[[export]]\nname = \"screen\"\n";
        fs::write(folder.path().join(MANIFEST), other).unwrap();

        let result = project.change_profiles(&ProfileChange::Remove(0));

        assert!(
            matches!(result, Err(ProfileChangeError::Changed)),
            "{result:?}"
        );
        assert_eq!(manifest_file(&folder), other);
        assert_eq!(names(&project), ["screen"]);
    }

    #[test]
    fn create_makes_a_manifest_and_a_main_file_in_an_empty_folder() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("Field Notes");
        fs::create_dir(&root).unwrap();

        let project = Project::create(&root, Template::Empty).unwrap();

        assert_eq!(project.manifest().name, "Field Notes");
        assert_eq!(
            fs::read_to_string(root.join("main.typ")).unwrap(),
            "= Field Notes\n"
        );
        assert_eq!(Project::open(&root).unwrap().manifest().name, "Field Notes");
    }

    #[test]
    fn a_book_has_a_file_for_each_chapter_and_keeps_the_files_that_are_there() {
        let parent = folder(&[("My_Book/chapters/one.typ", "Old.")]);
        let root = parent.path().join("My_Book");

        let project = Project::create(&root, Template::Book).unwrap();

        assert_eq!(
            project.files(),
            ["chapters/one.typ", "chapters/two.typ", "main.typ", MANIFEST].map(PathBuf::from)
        );
        let main = fs::read_to_string(root.join("main.typ")).unwrap();
        assert!(main.contains("[My\\_Book]"));
        assert!(!main.contains(TITLE));
        assert_eq!(
            fs::read_to_string(root.join("chapters/one.typ")).unwrap(),
            "Old."
        );
    }

    #[test]
    fn create_keeps_an_existing_project() {
        let folder = folder(&[
            (MANIFEST, "[project]\nname = \"Kept\"\n"),
            ("main.typ", "Old."),
        ]);

        let project = Project::create(folder.path(), Template::Empty).unwrap();

        assert_eq!(project.manifest().name, "Kept");
        assert_eq!(
            fs::read_to_string(folder.path().join("main.typ")).unwrap(),
            "Old."
        );
    }

    #[test]
    fn create_keeps_an_existing_main_file() {
        let folder = folder(&[("main.typ", "Old.")]);

        let project = Project::create(folder.path(), Template::Empty).unwrap();

        assert_eq!(
            project.files(),
            [PathBuf::from("main.typ"), PathBuf::from(MANIFEST)]
        );
        assert_eq!(
            fs::read_to_string(folder.path().join("main.typ")).unwrap(),
            "Old."
        );
    }

    #[test]
    fn the_heading_of_a_new_main_file_escapes_markup() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("My_Book #2");
        fs::create_dir(&root).unwrap();

        Project::create(&root, Template::Empty).unwrap();

        assert_eq!(
            fs::read_to_string(root.join("main.typ")).unwrap(),
            "= My\\_Book \\#2\n"
        );
    }

    #[test]
    fn main_typ_is_the_main_file_of_an_existing_folder() {
        let folder = folder(&[("main.typ", ""), ("notes.typ", "")]);

        assert_eq!(
            Project::main_candidate(folder.path()),
            Some(PathBuf::from("main.typ"))
        );
    }

    #[test]
    fn the_one_typst_file_at_the_top_is_the_main_file() {
        let folder = folder(&[("book.typ", ""), ("chapters/one.typ", "")]);

        assert_eq!(
            Project::main_candidate(folder.path()),
            Some(PathBuf::from("book.typ"))
        );
    }

    #[test]
    fn of_more_files_the_main_file_is_the_one_that_no_file_includes() {
        let folder = folder(&[
            ("appendix.typ", "= Appendix"),
            (
                "thesis.typ",
                "#include \"appendix.typ\"\n#import \"style.typ\": *",
            ),
            ("style.typ", "#let title = 1"),
        ]);

        assert_eq!(
            Project::main_candidate(folder.path()),
            Some(PathBuf::from("thesis.typ"))
        );
    }

    #[test]
    fn a_folder_with_typst_files_only_below_the_top_finds_them() {
        let folder = folder(&[("src/report.typ", ""), ("README.md", "")]);

        assert_eq!(
            Project::main_candidate(folder.path()),
            Some(PathBuf::from("src").join("report.typ"))
        );
    }

    #[test]
    fn a_folder_without_typst_files_or_with_a_manifest_has_no_candidate() {
        let empty = folder(&[("README.md", "")]);
        let project = folder(&[(MANIFEST, "[project]\nname = \"A\"\n"), ("main.typ", "")]);

        assert_eq!(Project::main_candidate(empty.path()), None);
        assert_eq!(Project::main_candidate(project.path()), None);
    }

    #[test]
    fn adopt_writes_a_manifest_with_the_main_file_and_opens_the_project() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("Thesis");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src").join("thesis.typ"), "= Thesis").unwrap();

        let project = Project::adopt(&root).unwrap();

        assert_eq!(project.manifest().name, "Thesis");
        assert_eq!(project.manifest().main, PathBuf::from("src/thesis.typ"));
        assert_eq!(
            fs::read_to_string(root.join(MANIFEST)).unwrap(),
            "[project]\nname = \"Thesis\"\nmain = \"src/thesis.typ\"\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("src").join("thesis.typ")).unwrap(),
            "= Thesis"
        );
    }

    #[test]
    fn adopt_with_main_typ_writes_no_main_key_and_refuses_a_folder_without_typst() {
        let with_main = folder(&[("main.typ", "")]);
        let empty = folder(&[("README.md", "")]);

        Project::adopt(with_main.path()).unwrap();

        assert!(
            !fs::read_to_string(with_main.path().join(MANIFEST))
                .unwrap()
                .contains("main =")
        );
        assert!(matches!(
            Project::adopt(empty.path()),
            Err(ProjectError::NoTypstFile(_))
        ));
        assert!(!empty.path().join(MANIFEST).exists());
    }

    #[test]
    fn a_name_with_quotation_marks_gives_a_valid_manifest() {
        let name = "The \"Last\" Proof \\ 2";

        let manifest = Manifest::parse(&manifest_text(name.to_owned())).unwrap();

        assert_eq!(manifest.name, name);
    }

    #[test]
    fn the_files_of_a_template_are_the_files_of_a_new_project() {
        for template in Template::ALL {
            let parent = tempfile::tempdir().unwrap();
            let root = parent.path().join("Field #Notes");
            fs::create_dir(&root).unwrap();
            Project::create(&root, template).unwrap();

            let files = template_files(template, "Field #Notes");
            for name in [MANIFEST, "main.typ"] {
                assert!(files.iter().any(|(path, _)| path == Path::new(name)));
            }
            for (path, text) in files {
                assert_eq!(fs::read_to_string(root.join(&path)).unwrap(), text);
            }
        }
    }

    #[test]
    fn refresh_files_finds_the_files_that_changed() {
        let folder = folder(&[(MANIFEST, "[project]\nname = \"A\"\n"), ("main.typ", "")]);
        let mut project = Project::open(folder.path()).unwrap();
        fs::write(folder.path().join("part.typ"), "").unwrap();

        project.refresh_files().unwrap();

        assert_eq!(
            project.files(),
            [
                PathBuf::from("main.typ"),
                PathBuf::from("part.typ"),
                PathBuf::from(MANIFEST)
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_file_is_in_the_list_and_a_link_to_a_folder_is_not() {
        let folder = folder(&[(MANIFEST, "[project]\nname = \"A\"\n"), ("main.typ", "")]);
        let other = folder_with_works();
        let link = |from: &Path, name: &str| {
            std::os::unix::fs::symlink(from, folder.path().join(name)).unwrap();
        };
        link(&other.path().join("works.yml"), "works.yml");
        link(folder.path(), "again");

        let project = Project::open(folder.path()).unwrap();

        assert_eq!(
            project.files(),
            ["main.typ", MANIFEST, "works.yml"].map(PathBuf::from)
        );
    }

    #[cfg(unix)]
    fn folder_with_works() -> TempDir {
        folder(&[("works.yml", "press:\n  type: Book\n")])
    }

    #[test]
    fn the_file_list_has_the_project_files_without_hidden_files() {
        let folder = folder(&[
            (MANIFEST, "[project]\nname = \"A\"\n"),
            ("main.typ", ""),
            ("chapters/two.typ", ""),
            ("chapters/one.typ", ""),
            (".git/config", ""),
            (".hidden.typ", ""),
        ]);

        let project = Project::open(folder.path()).unwrap();

        assert_eq!(
            project.files(),
            [
                PathBuf::from("chapters").join("one.typ"),
                PathBuf::from("chapters").join("two.typ"),
                PathBuf::from("main.typ"),
                PathBuf::from(MANIFEST),
            ]
        );
    }
}
