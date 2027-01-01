//! The changes of texts that the server does not have yet, such as the words that a person wrote
//! without a connection. They are on the disk, so the next session of this person sends them.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use data_encoding::{BASE64, HEXLOWER};
use presswork_project::{read_kept_list, write_kept};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::disk::{self, Disk};
use crate::server_dialog::Connection;

const FOLDER: &str = "unsent-texts";
const FILE_TYPE: &str = "json";

pub(crate) fn unsent_texts_folder() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FOLDER))
}

/// The changes of one document. The text needs them in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnsentText {
    pub(crate) document: Uuid,
    pub(crate) updates: Vec<Vec<u8>>,
}

#[derive(Serialize, Deserialize)]
struct Record {
    document: Uuid,
    updates: Vec<String>,
}

/// The file of one session. Each person has a folder for each server.
#[derive(Debug, Default)]
pub(crate) struct UnsentTexts {
    file: Option<PathBuf>,
    has_texts: bool,
    disk: Arc<Disk<Copy>>,
}

#[derive(Debug)]
struct Copy {
    file: PathBuf,
    texts: Vec<UnsentText>,
}

impl disk::Kept for Copy {
    fn write(&self) -> io::Result<()> {
        if self.texts.is_empty() {
            return match fs::remove_file(&self.file) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        }
        let records: Vec<Record> = self
            .texts
            .iter()
            .map(|text| Record {
                document: text.document,
                updates: text
                    .updates
                    .iter()
                    .map(|data| BASE64.encode(data))
                    .collect(),
            })
            .collect();
        write_kept(&self.file, &records)
    }
}

impl UnsentTexts {
    pub(crate) fn new(folder: &Path, connection: &Connection) -> Self {
        let person = format!("{}\n{}", connection.api.server(), connection.user_name);
        let folder = folder.join(HEXLOWER.encode(&Sha256::digest(person)));
        Self {
            file: Some(new_file(&folder)),
            ..Self::default()
        }
    }

    pub(crate) fn has_file(&self) -> bool {
        self.file.is_some()
    }

    /// Returns `true` if the file has texts, or gets them soon.
    pub(crate) fn has_texts(&self) -> bool {
        self.has_texts
    }

    /// Gets the texts of the earlier sessions of this person, and their files. The files can go
    /// away when the texts are in the file of this session.
    pub(crate) fn of_earlier_sessions(&self) -> (Vec<UnsentText>, Vec<PathBuf>) {
        let own = self.file.as_deref();
        let Some(folder) = own.and_then(Path::parent) else {
            return Default::default();
        };
        let files: Vec<PathBuf> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|file| file.extension().is_some_and(|kind| kind == FILE_TYPE))
            .filter(|file| Some(file.as_path()) != own)
            .filter_map(|file| {
                // A session that is still open can write its file again, but not this one.
                let taken = new_file(folder);
                fs::rename(&file, &taken).ok().map(|()| taken)
            })
            .collect();
        let texts = files.iter().flat_map(|file| read(file)).collect();
        (texts, files)
    }

    pub(crate) fn keep_soon(&mut self, texts: Vec<UnsentText>) {
        if let Some(copy) = self.copy(texts) {
            Disk::write_soon(&self.disk, copy);
        }
    }

    /// Returns `true` if the texts are on the disk.
    pub(crate) fn keep(&mut self, texts: Vec<UnsentText>) -> bool {
        self.copy(texts)
            .is_some_and(|copy| self.disk.write(&self.disk.number(copy)).is_ok())
    }

    fn copy(&mut self, texts: Vec<UnsentText>) -> Option<Copy> {
        let file = self.file.clone()?;
        self.has_texts = !texts.is_empty();
        Some(Copy { file, texts })
    }

    /// Waits for the thread that writes.
    #[cfg(test)]
    pub(crate) fn settle(&self) {
        self.disk.settle();
    }
}

fn new_file(folder: &Path) -> PathBuf {
    folder
        .join(Uuid::now_v7().to_string())
        .with_extension(FILE_TYPE)
}

fn read(file: &Path) -> Vec<UnsentText> {
    read_kept_list::<Record>(file)
        .into_iter()
        .filter_map(|record| {
            let updates = record.updates.iter();
            let updates = updates.map(|data| BASE64.decode(data.as_bytes()));
            match updates.collect() {
                Ok(updates) => Some(UnsentText {
                    document: record.document,
                    updates,
                }),
                Err(error) => {
                    tracing::warn!(%error, document = %record.document, "An unsent text has an error");
                    None
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: Uuid = Uuid::from_u128(11);

    fn connection(name: &str) -> Connection {
        Connection {
            api: presswork_client::Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: name.to_owned(),
        }
    }

    fn texts(words: &str) -> Vec<UnsentText> {
        vec![UnsentText {
            document: RULES,
            updates: vec![words.as_bytes().to_vec(), vec![0, 255]],
        }]
    }

    #[test]
    fn a_text_waits_for_the_next_session_of_the_same_person() {
        let folder = tempfile::tempdir().unwrap();
        let mut last = UnsentTexts::new(folder.path(), &connection("Ann Lee"));

        assert!(last.keep(texts("ink")));

        let of = |name| {
            let next = UnsentTexts::new(folder.path(), &connection(name));
            next.of_earlier_sessions().0
        };
        assert_eq!(of("Ben Cole"), []);
        assert_eq!(of("Ann Lee"), texts("ink"));
    }

    #[test]
    fn a_session_that_is_still_open_writes_its_file_again() {
        let folder = tempfile::tempdir().unwrap();
        let mut open = UnsentTexts::new(folder.path(), &connection("Ann Lee"));
        open.keep(texts("ink"));
        let next = UnsentTexts::new(folder.path(), &connection("Ann Lee"));
        let (_, files) = next.of_earlier_sessions();

        open.keep(texts("ink and paper"));
        for file in files {
            fs::remove_file(file).unwrap();
        }

        assert_eq!(next.of_earlier_sessions().0, texts("ink and paper"));
    }

    #[test]
    fn a_session_without_unsent_texts_has_no_file() {
        let folder = tempfile::tempdir().unwrap();
        let mut session = UnsentTexts::new(folder.path(), &connection("Ann Lee"));
        session.keep_soon(texts("ink"));

        session.keep_soon(Vec::new());

        session.settle();
        let next = UnsentTexts::new(folder.path(), &connection("Ann Lee"));
        assert_eq!(next.of_earlier_sessions(), (Vec::new(), Vec::new()));
    }

    #[test]
    fn a_damaged_file_gives_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let mut last = UnsentTexts::new(folder.path(), &connection("Ann Lee"));
        last.keep(texts("ink"));
        fs::write(last.file.as_ref().unwrap(), "{").unwrap();

        let next = UnsentTexts::new(folder.path(), &connection("Ann Lee"));

        assert_eq!(next.of_earlier_sessions().0, []);
    }
}
