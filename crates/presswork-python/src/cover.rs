//! The cover of a book that a Python script of the project draws.
//!
//! The folder `cover` of the project has the script, its fonts, and the files for the
//! printer. A record of the files shows later if the cover still agrees with the book.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use data_encoding::HEXLOWER;
use presswork_typst::embedded_file;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use toml_edit::{DocumentMut, Item, Table, value};

/// The folder of the cover in a project.
pub(crate) const FOLDER: &str = "cover";
/// The script that draws the cover.
pub(crate) const SCRIPT: &str = "cover/cover.py";
pub(crate) const FACTS: &str = "cover/book.json";
pub(crate) const OUT: &str = "cover/out";
const RECORD: &str = "cover/record.toml";
const LICENSES: &str = "cover/fonts/LICENSES.txt";
const SCRIPT_TEXT: &str = include_str!("../templates/cover.py");
const LICENSES_TEXT: &str = include_str!("../../presswork-typst/licenses/typst-assets-NOTICE.txt");
const TEXT_FAMILY: &str = "Libertinus Serif";
const DIGITS_FAMILY: &str = "DejaVu Sans Mono";
/// The file name in the folder `cover/fonts`, the family, bold, and italic.
const FONTS: [(&str, &str, bool, bool); 4] = [
    ("LibertinusSerif-Regular.otf", TEXT_FAMILY, false, false),
    ("LibertinusSerif-Bold.otf", TEXT_FAMILY, true, false),
    ("LibertinusSerif-Italic.otf", TEXT_FAMILY, false, true),
    ("DejaVuSansMono.ttf", DIGITS_FAMILY, false, false),
];
/// A page size can differ by this much in points because of its conversion from a unit.
const SAME_SIZE: f64 = 0.01;

/// The facts of the book that the script of the cover reads.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Book {
    pub title: String,
    pub author: String,
    pub publisher: String,
    /// Empty if the book has no ISBN.
    pub isbn: String,
    /// The width and the height of a page in points.
    pub trim: (f64, f64),
    pub pages: usize,
}

/// What the checks of the cover library found in the built cover.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Report {
    /// Measurements, such as the size of the sheet and the digits of the barcode.
    pub facts: BTreeMap<String, String>,
    pub problems: Vec<String>,
}

/// Why a cover does not agree with its record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The book has a different count of pages, so the spine has a different width.
    Pages { recorded: usize, now: usize },
    /// The pages of the book have a different size.
    Trim,
    /// A file for the printer is different, new, or not there.
    File(String),
}

/// How the cover of a project stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// The project has no script for a cover.
    Missing,
    /// The script did not make files for the printer yet.
    NotBuilt,
    /// There are files for the printer, and no record of them.
    NotRecorded,
    Changed(Vec<Change>),
    /// The files for the printer are the recorded ones, for the book as it is.
    Recorded,
}

/// Returns `true` if the project has a script for its cover.
#[must_use]
pub fn has_cover(root: &Path) -> bool {
    root.join(SCRIPT).is_file()
}

/// Writes the script of a new cover, its fonts, and their licenses. Files that are already
/// there stay as they are. Gives the new files.
pub fn write_cover(root: &Path) -> io::Result<Vec<PathBuf>> {
    let fonts = FONTS.iter().filter_map(|(name, family, bold, italic)| {
        let path = PathBuf::from(FOLDER).join("fonts").join(name);
        Some((path, embedded_file(family, *bold, *italic)?))
    });
    let files = [
        (PathBuf::from(SCRIPT), SCRIPT_TEXT.as_bytes()),
        (PathBuf::from(LICENSES), LICENSES_TEXT.as_bytes()),
    ];
    let mut written = Vec::new();
    for (path, bytes) in files.into_iter().chain(fonts) {
        let target = root.join(&path);
        if target.exists() {
            continue;
        }
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(target, bytes)?;
        written.push(path);
    }
    Ok(written)
}

/// Writes the facts of the book for the script.
pub(crate) fn write_facts(root: &Path, book: &Book) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(book)?;
    text.push('\n');
    let target = root.join(FACTS);
    fs::create_dir_all(root.join(FOLDER))?;
    // An unchanged file keeps its date, so a tool that looks at dates sees no change.
    if fs::read_to_string(&target).is_ok_and(|old| old == text) {
        return Ok(());
    }
    fs::write(target, text)
}

/// The files for the printer and their checksums, in the order of their names.
fn built(root: &Path) -> io::Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    let entries = match fs::read_dir(root.join(OUT)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(files),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let sum = HEXLOWER.encode(&Sha256::digest(fs::read(entry.path())?));
        files.insert(entry.file_name().to_string_lossy().into_owned(), sum);
    }
    Ok(files)
}

/// Writes the record: the checksum of each file for the printer, and the pages and the page
/// size of the book.
pub fn record(root: &Path, book: &Book) -> io::Result<()> {
    let mut files = Table::new();
    for (name, sum) in built(root)? {
        files.insert(&name, value(sum));
    }
    let mut record = DocumentMut::new();
    record.insert(
        "pages",
        value(i64::try_from(book.pages).unwrap_or(i64::MAX)),
    );
    record.insert("trim-width", value(book.trim.0));
    record.insert("trim-height", value(book.trim.1));
    record.insert("files", Item::Table(files));
    fs::write(root.join(RECORD), record.to_string())
}

/// Compares the cover with its record and with the book.
pub fn state(root: &Path, book: &Book) -> io::Result<State> {
    if !has_cover(root) {
        return Ok(State::Missing);
    }
    let files = built(root)?;
    if files.is_empty() {
        return Ok(State::NotBuilt);
    }
    let Some(record) = fs::read_to_string(root.join(RECORD))
        .ok()
        .and_then(|text| text.parse::<DocumentMut>().ok())
    else {
        return Ok(State::NotRecorded);
    };
    let mut changes = Vec::new();
    let pages = record.get("pages").and_then(Item::as_integer);
    let recorded = pages
        .and_then(|pages| usize::try_from(pages).ok())
        .unwrap_or(0);
    if recorded != book.pages {
        let now = book.pages;
        changes.push(Change::Pages { recorded, now });
    }
    let side = |name: &str| record.get(name).and_then(Item::as_float).unwrap_or(0.0);
    if (side("trim-width") - book.trim.0).abs() > SAME_SIZE
        || (side("trim-height") - book.trim.1).abs() > SAME_SIZE
    {
        changes.push(Change::Trim);
    }
    let recorded: BTreeMap<String, String> = record
        .get("files")
        .and_then(Item::as_table)
        .into_iter()
        .flat_map(Table::iter)
        .filter_map(|(name, sum)| Some((name.to_owned(), sum.as_str()?.to_owned())))
        .collect();
    let names = files.keys().chain(recorded.keys());
    let mut different: Vec<&String> = names
        .filter(|name| files.get(*name) != recorded.get(*name))
        .collect();
    different.sort();
    different.dedup();
    changes.extend(different.into_iter().cloned().map(Change::File));
    if changes.is_empty() {
        return Ok(State::Recorded);
    }
    Ok(State::Changed(changes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Book {
        Book {
            title: "Candle Making".to_owned(),
            author: "Ann Lee".to_owned(),
            publisher: "Field Press".to_owned(),
            isbn: "978-3-16-148410-0".to_owned(),
            trim: (396.0, 612.0),
            pages: 212,
        }
    }

    fn built_cover() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        write_cover(folder.path()).unwrap();
        fs::create_dir_all(folder.path().join(OUT)).unwrap();
        fs::write(folder.path().join(OUT).join("cover.pdf"), "first").unwrap();
        folder
    }

    #[test]
    fn a_new_cover_has_its_script_fonts_and_licenses() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(state(folder.path(), &book()).unwrap(), State::Missing);

        let written = write_cover(folder.path()).unwrap();

        assert_eq!(written.len(), 6);
        assert!(has_cover(folder.path()));
        let fonts = folder.path().join("cover/fonts");
        let regular = fs::read(fonts.join("LibertinusSerif-Regular.otf")).unwrap();
        assert_eq!(&regular[..4], b"OTTO");
        let licenses = fs::read_to_string(fonts.join("LICENSES.txt")).unwrap();
        assert!(licenses.contains("SIL OPEN FONT LICENSE"));
        assert!(licenses.contains("DejaVu"));
        assert_eq!(state(folder.path(), &book()).unwrap(), State::NotBuilt);
    }

    #[test]
    fn the_script_of_the_author_stays() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir_all(folder.path().join(FOLDER)).unwrap();
        fs::write(folder.path().join(SCRIPT), "mine").unwrap();

        let written = write_cover(folder.path()).unwrap();

        assert_eq!(written.len(), 5);
        assert_eq!(
            fs::read_to_string(folder.path().join(SCRIPT)).unwrap(),
            "mine"
        );
    }

    #[test]
    fn the_script_names_only_fonts_that_the_folder_gets() {
        let named = SCRIPT_TEXT.matches("HERE / \"fonts/").count();

        assert_eq!(named, FONTS.len());
        for (name, ..) in FONTS {
            assert!(SCRIPT_TEXT.contains(&format!("fonts/{name}")), "{name}");
        }
    }

    #[test]
    fn the_facts_of_the_book_are_json_for_the_script() {
        let folder = built_cover();

        write_facts(folder.path(), &book()).unwrap();

        let text = fs::read_to_string(folder.path().join(FACTS)).unwrap();
        let facts: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(facts["title"], "Candle Making");
        assert_eq!(facts["trim"], serde_json::json!([396.0, 612.0]));
        assert_eq!(facts["pages"], 212);
    }

    #[test]
    fn a_recorded_cover_agrees_until_a_file_changes() {
        let folder = built_cover();
        assert_eq!(state(folder.path(), &book()).unwrap(), State::NotRecorded);

        record(folder.path(), &book()).unwrap();
        assert_eq!(state(folder.path(), &book()).unwrap(), State::Recorded);

        fs::write(folder.path().join(OUT).join("cover.pdf"), "second").unwrap();
        fs::write(folder.path().join(OUT).join("front.png"), "new").unwrap();
        let expected = ["cover.pdf", "front.png"].map(|name| Change::File(name.to_owned()));
        assert_eq!(
            state(folder.path(), &book()).unwrap(),
            State::Changed(expected.to_vec())
        );
    }

    #[test]
    fn more_pages_or_a_new_page_size_are_changes_of_the_book() {
        let folder = built_cover();
        record(folder.path(), &book()).unwrap();
        let longer = Book {
            pages: 240,
            trim: (432.0, 648.0),
            ..book()
        };

        let expected = vec![
            Change::Pages {
                recorded: 212,
                now: 240,
            },
            Change::Trim,
        ];
        assert_eq!(
            state(folder.path(), &longer).unwrap(),
            State::Changed(expected)
        );
    }
}
