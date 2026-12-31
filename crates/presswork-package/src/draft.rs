//! A draft of the next version of a package: the same files, with the new version number, and
//! with a document that shows the package while a person works on it.

use std::collections::BTreeMap;
use std::io::Read;
use std::ops::Range;

use serde::Deserialize;
use toml_edit::{Document, DocumentMut, Item, Table, value};

use crate::archive::for_each_file;
use crate::{MANIFEST, Manifest, PackageError};

/// The file of Presswork that makes a folder a project. It is not a part of the package.
pub(crate) const PROJECT: &str = "presswork.toml";
/// The document of a package that has no template and no example.
const EXAMPLE: &str = "example.typ";

const MAX_DRAFT_FILES: usize = 2_000;
const MAX_DRAFT_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug)]
pub struct Draft {
    /// The name of the package.
    pub name: String,
    /// The version that the archive has.
    pub base: String,
    /// The content of each file, by its path with `/` between the parts.
    pub files: BTreeMap<String, Vec<u8>>,
}

#[derive(Deserialize)]
struct Parts {
    template: Option<Template>,
}

#[derive(Deserialize)]
struct Template {
    path: String,
    entrypoint: String,
}

/// The files of the archive as a project in which persons can write the version `next`.
pub fn draft(archive: impl Read, next: &str) -> Result<Draft, PackageError> {
    let mut files = unpacked(archive)?;
    let text = files
        .get(MANIFEST)
        .and_then(|content| std::str::from_utf8(content).ok())
        .ok_or(PackageError::NoManifest)?
        .to_owned();
    let manifest = Manifest::parse(&text)?;
    let mut table = document(&text)?;
    set_version(&mut table, next);
    for (path, content) in &mut files {
        if is_source(path)
            && let Ok(source) = std::str::from_utf8(content)
        {
            let changed = import_version(source, &manifest.name, &manifest.version, next);
            *content = changed.into_bytes();
        }
    }
    if !files.contains_key(PROJECT) {
        let main = shown_document(&text, &files).unwrap_or_else(|| {
            let example = format!("#import \"@local/{}:{next}\": *\n\n", manifest.name);
            files.insert(EXAMPLE.to_owned(), example.into_bytes());
            exclude(&mut table, EXAMPLE);
            EXAMPLE.to_owned()
        });
        let project = project_file(&manifest.name, &main);
        files.insert(PROJECT.to_owned(), project.into_bytes());
    }
    files.insert(MANIFEST.to_owned(), table.to_string().into_bytes());
    Ok(Draft {
        name: manifest.name,
        base: manifest.version,
        files,
    })
}

fn unpacked(archive: impl Read) -> Result<BTreeMap<String, Vec<u8>>, PackageError> {
    let mut files = BTreeMap::new();
    let mut size = 0;
    for_each_file(archive, |path, content| {
        let too_large = || PackageError::TooLarge {
            files: MAX_DRAFT_FILES,
            bytes: MAX_DRAFT_BYTES,
        };
        if files.len() == MAX_DRAFT_FILES {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        content
            .take(MAX_DRAFT_BYTES - size + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| PackageError::BrokenArchive(error.to_string()))?;
        size += bytes.len() as u64;
        if size > MAX_DRAFT_BYTES {
            return Err(too_large());
        }
        files.insert(path.to_string_lossy().replace('\\', "/"), bytes);
        Ok(())
    })?;
    Ok(files)
}

fn document(text: &str) -> Result<DocumentMut, PackageError> {
    text.parse::<DocumentMut>()
        .map_err(|error| PackageError::InvalidManifest(error.message().to_owned()))
}

/// Changes only the number, so that the comments and the sequence of the lines stay.
fn set_version(manifest: &mut DocumentMut, version: &str) {
    let Some(old) = manifest
        .get_mut("package")
        .and_then(|package| package.get_mut("version"))
        .and_then(Item::as_value_mut)
    else {
        return;
    };
    let decor = old.decor().clone();
    *old = version.into();
    *old.decor_mut() = decor;
}

/// The place of the version number in the text of `typst.toml`, with its quotation marks.
#[must_use]
pub fn version_range(manifest: &str) -> Option<Range<usize>> {
    let table = manifest.parse::<Document<String>>().ok()?;
    table.get("package")?.get("version")?.span()
}

fn exclude(manifest: &mut DocumentMut, file: &str) {
    let list = manifest
        .get_mut("package")
        .and_then(Item::as_table_like_mut)
        .map(|package| {
            package
                .entry("exclude")
                .or_insert_with(|| value(toml_edit::Array::new()))
        });
    if let Some(list) = list.and_then(Item::as_array_mut) {
        list.push(file);
    }
}

/// The files in which a person writes the import of a package.
#[must_use]
pub fn is_source(path: &str) -> bool {
    has_extension(path, &["typ", "md"])
}

fn has_extension(path: &str, names: &[&str]) -> bool {
    let end = path.rsplit_once('.').map(|(_, end)| end);
    end.is_some_and(|end| names.contains(&end))
}

/// The place of the version number in each import of a package of the person or the team.
pub fn import_versions<'a>(text: &'a str, name: &str) -> impl Iterator<Item = Range<usize>> + 'a {
    let import = format!("@local/{name}:");
    let mut from = 0;
    std::iter::from_fn(move || {
        let start = from + text[from..].find(&import)? + import.len();
        let version =
            text[start..].trim_start_matches(|next: char| next.is_ascii_digit() || next == '.');
        let end = text.len() - version.len();
        from = end;
        // A period after the number ends a sentence.
        Some(start..start + text[start..end].trim_end_matches('.').len())
    })
}

fn import_version(text: &str, name: &str, old: &str, new: &str) -> String {
    let mut changed = String::with_capacity(text.len());
    let mut from = 0;
    for range in import_versions(text, name).filter(|range| text[range.clone()] == *old) {
        changed.push_str(&text[from..range.start]);
        changed.push_str(new);
        from = range.end;
    }
    changed + &text[from..]
}

/// The document that shows the package best: its template, or else an example.
fn shown_document(manifest: &str, files: &BTreeMap<String, Vec<u8>>) -> Option<String> {
    let template = toml::from_str::<Parts>(manifest)
        .ok()
        .and_then(|parts| parts.template)
        .map(|template| {
            let folder = template.path.trim_start_matches("./").trim_end_matches('/');
            format!("{folder}/{}", template.entrypoint)
        })
        .filter(|main| files.contains_key(main));
    let named = || {
        [EXAMPLE, "examples/main.typ", "examples/example.typ"]
            .into_iter()
            .find(|name| files.contains_key(*name))
            .map(str::to_owned)
    };
    let first = || {
        files
            .keys()
            .find(|path| path.starts_with("examples/") && has_extension(path, &["typ"]))
            .cloned()
    };
    template.or_else(named).or_else(first)
}

fn project_file(name: &str, main: &str) -> String {
    let mut project = Table::new();
    project["name"] = value(name);
    project["main"] = value(main);
    let mut file = DocumentMut::new();
    file["project"] = Item::Table(project);
    file.to_string()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::pack;

    const TYPST: &str = "# The paper of the press\n[package]\nname = \"letterhead\"\n\
                         version = \"1.1.0\" # the third one\nentrypoint = \"lib.typ\"\n";

    fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let folder = tempfile::tempdir().unwrap();
        for (path, content) in files {
            let place = folder.path().join(path);
            fs::create_dir_all(place.parent().unwrap()).unwrap();
            fs::write(place, content).unwrap();
        }
        pack(folder.path()).unwrap().1
    }

    fn drafted(files: &[(&str, &str)]) -> Draft {
        let all = [&[("lib.typ", "#let sheet = 1")], files].concat();
        draft(archive(&all).as_slice(), "1.1.1").unwrap()
    }

    fn text<'a>(draft: &'a Draft, path: &str) -> &'a str {
        std::str::from_utf8(&draft.files[path]).unwrap()
    }

    #[test]
    fn a_draft_has_the_next_version_and_keeps_the_rest_of_the_manifest() {
        let draft = drafted(&[("typst.toml", TYPST), ("example.typ", "Hello")]);

        assert_eq!(
            (draft.name.as_str(), draft.base.as_str()),
            ("letterhead", "1.1.0")
        );
        assert_eq!(text(&draft, "typst.toml"), TYPST.replace("1.1.0", "1.1.1"));
        assert_eq!(text(&draft, "lib.typ"), "#let sheet = 1");
    }

    #[test]
    fn the_template_is_the_document_of_the_draft_and_imports_the_new_version() {
        let template = "\n[template]\npath = \"template\"\nentrypoint = \"main.typ\"\n";
        let import = "#import \"@local/letterhead:1.1.0\": sheet\n#import \"@local/ink:1.1.0\": *";

        let draft = drafted(&[
            ("typst.toml", &format!("{TYPST}{template}")),
            ("template/main.typ", import),
            ("README.md", "Use `@local/letterhead:1.1.0`."),
        ]);

        assert_eq!(
            text(&draft, "presswork.toml"),
            "[project]\nname = \"letterhead\"\nmain = \"template/main.typ\"\n"
        );
        assert_eq!(
            text(&draft, "template/main.typ"),
            "#import \"@local/letterhead:1.1.1\": sheet\n#import \"@local/ink:1.1.0\": *"
        );
        assert_eq!(text(&draft, "README.md"), "Use `@local/letterhead:1.1.1`.");
    }

    #[test]
    fn a_package_without_a_document_gets_one_that_is_not_published() {
        let draft = drafted(&[("typst.toml", TYPST)]);

        let example = text(&draft, "example.typ");
        assert_eq!(example, "#import \"@local/letterhead:1.1.1\": *\n\n");
        assert!(text(&draft, "presswork.toml").contains("main = \"example.typ\""));
        let folder = tempfile::tempdir().unwrap();
        for (path, content) in &draft.files {
            fs::write(folder.path().join(path), content).unwrap();
        }
        let packed = pack(folder.path()).unwrap().1;
        let mut names = Vec::new();
        for_each_file(packed.as_slice(), |path, _| {
            names.push(path.to_owned());
            Ok(())
        })
        .unwrap();
        assert_eq!(names, [Path::new("lib.typ"), Path::new("typst.toml")]);
    }

    #[test]
    fn a_package_that_is_a_project_keeps_its_document() {
        let project = "[project]\nname = \"Paper\"\nmain = \"manual.typ\"\n";
        let mut archive = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        for (path, content) in [("typst.toml", TYPST), ("presswork.toml", project)] {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_cksum();
            archive
                .append_data(&mut header, path, content.as_bytes())
                .unwrap();
        }
        let archive = archive.into_inner().unwrap().finish().unwrap();

        let draft = draft(archive.as_slice(), "1.1.1").unwrap();

        assert_eq!(text(&draft, "presswork.toml"), project);
        assert!(!draft.files.contains_key("example.typ"));
    }

    #[test]
    fn only_the_same_version_of_the_same_package_changes() {
        let source =
            "@local/paper:1.0.0. @local/paper:1.0.01 @local/paper:1.0.1 @preview/paper:1.0.0";

        assert_eq!(
            import_version(source, "paper", "1.0.0", "2.0.0"),
            "@local/paper:2.0.0. @local/paper:1.0.01 @local/paper:1.0.1 @preview/paper:1.0.0"
        );
        let versions: Vec<&str> = import_versions(source, "paper")
            .map(|range| &source[range])
            .collect();
        assert_eq!(versions, ["1.0.0", "1.0.01", "1.0.1"]);
    }

    #[test]
    fn the_place_of_the_version_is_known_only_in_a_correct_manifest() {
        let range = version_range(TYPST).unwrap();

        assert_eq!(&TYPST[range], "\"1.1.0\"");
        assert_eq!(version_range("[package]\nname = \"paper\""), None);
        assert_eq!(version_range("[package"), None);
    }
}
