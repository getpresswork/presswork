//! The files that Presswork keeps for itself, for example the recent projects.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::write_whole;

/// Reads a JSON file. A file with an error goes aside, so the next save does not write over
/// the data in it.
#[must_use]
pub fn read_kept<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let text = read_kept_text(file)?;
    match serde_json::from_str(&text) {
        Ok(value) => Some(value),
        Err(error) => {
            aside(file, &error, |from, to| fs::rename(from, to));
            None
        }
    }
}

/// Reads a JSON file with a list. An entry with an error does not stop the others: the file
/// then stays as a copy, and the list has the other entries.
#[must_use]
pub fn read_kept_list<T: DeserializeOwned>(file: &Path) -> Vec<T> {
    let mut problem = None;
    let list = read_kept::<Vec<serde_json::Value>>(file)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|value| {
            serde_json::from_value(value)
                .map_err(|error| problem = Some(error))
                .ok()
        })
        .collect();
    if let Some(problem) = problem {
        aside(file, &problem, |from, to| fs::copy(from, to).map(drop));
    }
    list
}

/// Reads a text file. A file with an error goes aside, as with [`read_kept`].
#[must_use]
pub fn read_kept_text(file: &Path) -> Option<String> {
    match fs::read_to_string(file) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            aside(file, &error, |from, to| fs::rename(from, to));
            None
        }
    }
}

/// Writes a value as JSON in one step, and makes the folder of the file.
pub fn write_kept(file: &Path, value: &impl Serialize) -> io::Result<()> {
    write_kept_text(file, &serde_json::to_string_pretty(value)?)
}

/// Writes a text in one step, and makes the folder of the file.
pub fn write_kept_text(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    write_whole(file, text)
}

fn aside(
    file: &Path,
    problem: &dyn std::fmt::Display,
    put: impl FnOnce(&Path, &Path) -> io::Result<()>,
) {
    let mut name = OsString::from(file);
    name.push(".bad");
    let aside = PathBuf::from(name);
    match put(file, &aside) {
        Ok(()) => tracing::warn!(
            %problem,
            path = %file.display(),
            aside = %aside.display(),
            "A file has an error. Presswork kept it with a different name."
        ),
        Err(error) => tracing::warn!(
            %problem,
            %error,
            path = %file.display(),
            "A file has an error, and Presswork cannot keep a copy."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_comes_back_and_the_folder_is_made() {
        let place = tempfile::tempdir().unwrap();
        let file = place.path().join("data/recent.json");

        write_kept(&file, &["one", "two"]).unwrap();

        assert_eq!(read_kept::<Vec<String>>(&file).unwrap(), ["one", "two"]);
    }

    #[test]
    fn a_file_that_does_not_exist_gives_nothing() {
        let place = tempfile::tempdir().unwrap();

        assert_eq!(read_kept::<u8>(&place.path().join("recent.json")), None);
        assert_eq!(fs::read_dir(place.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_file_with_an_error_goes_aside_and_the_next_save_does_not_change_it() {
        let place = tempfile::tempdir().unwrap();
        let file = place.path().join("queue.json");
        fs::write(&file, "[{\"text\": \"Twelve").unwrap();

        assert_eq!(read_kept::<Vec<String>>(&file), None);
        write_kept(&file, &["new"]).unwrap();

        assert_eq!(
            fs::read_to_string(place.path().join("queue.json.bad")).unwrap(),
            "[{\"text\": \"Twelve"
        );
        assert_eq!(read_kept::<Vec<String>>(&file).unwrap(), ["new"]);
    }

    #[test]
    fn an_entry_with_an_error_leaves_the_other_entries() {
        let place = tempfile::tempdir().unwrap();
        let file = place.path().join("queue.json");
        fs::write(&file, "[1, \"new kind\", 3]").unwrap();

        assert_eq!(read_kept_list::<u8>(&file), [1, 3]);

        let copy = fs::read_to_string(place.path().join("queue.json.bad")).unwrap();
        assert_eq!(copy, "[1, \"new kind\", 3]");
        assert!(file.exists());
    }

    #[test]
    fn a_text_that_is_not_utf_8_goes_aside() {
        let place = tempfile::tempdir().unwrap();
        let file = place.path().join("scratchpad.typ");
        fs::write(&file, b"caf\xe9").unwrap();

        assert_eq!(read_kept_text(&file), None);

        assert!(!file.exists());
        assert_eq!(
            fs::read(place.path().join("scratchpad.typ.bad")).unwrap(),
            b"caf\xe9"
        );
    }
}
