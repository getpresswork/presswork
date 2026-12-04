use std::fmt::Write as _;

use axum::body::Bytes;
use object_store::path::Path as BlobPath;
use object_store::{ObjectStoreExt, PutPayload};
use presswork_api::live::{ChatFile, ChatMessage};
use sqlx::PgPool;
use uuid::Uuid;

use crate::chat::{self, ChatError};
use crate::library::Library;

pub(crate) const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
const MAX_NAME_CHARACTERS: usize = 255;
const MAX_TYPE_CHARACTERS: usize = 100;
const ANY_TYPE: &str = "application/octet-stream";

#[derive(Debug, thiserror::Error)]
pub(crate) enum ChatFileError {
    #[error("a file name must have 1 to 255 characters and no control characters")]
    InvalidName,
    #[error(transparent)]
    Chat(#[from] ChatError),
    #[error("the file store failed: {0}")]
    Store(#[from] object_store::Error),
}

pub(crate) fn file_name(name: &str) -> Result<&str, ChatFileError> {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    if (1..=MAX_NAME_CHARACTERS).contains(&name.chars().count())
        && !name.contains(char::is_control)
        && name != "."
        && name != ".."
    {
        Ok(name)
    } else {
        Err(ChatFileError::InvalidName)
    }
}

pub(crate) fn media_type(header: Option<&str>) -> String {
    header
        .map(|value| {
            value
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
        })
        .filter(|value| {
            value.len() <= MAX_TYPE_CHARACTERS
                && value
                    .split_once('/')
                    .is_some_and(|(kind, subtype)| token(kind) && token(subtype))
        })
        .unwrap_or_else(|| ANY_TYPE.to_owned())
}

fn token(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&byte))
}

pub(crate) fn disposition(name: &str) -> String {
    let mut value = String::from("attachment; filename*=UTF-8''");
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            value.push(char::from(byte));
        } else {
            let _ = write!(value, "%{byte:02X}");
        }
    }
    value
}

fn blob_path(file: Uuid) -> BlobPath {
    BlobPath::from(format!("chat/{file}"))
}

pub(crate) struct Upload<'a> {
    pub(crate) channel: Uuid,
    pub(crate) author: Uuid,
    pub(crate) name: &'a str,
    pub(crate) media_type: String,
    pub(crate) reply_to: Option<Uuid>,
}

pub(crate) async fn share(
    pool: &PgPool,
    library: &Library,
    upload: Upload<'_>,
    bytes: Bytes,
) -> Result<ChatMessage, ChatFileError> {
    let file = ChatFile {
        id: Uuid::now_v7(),
        name: file_name(upload.name)?.to_owned(),
        media_type: upload.media_type,
        size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
    };
    let location = blob_path(file.id);
    library
        .blobs()
        .put(&location, PutPayload::from(bytes))
        .await?;
    match chat::post_file(pool, upload.channel, upload.author, &file, upload.reply_to).await {
        Ok(message) => Ok(message),
        Err(error) => {
            if let Err(problem) = library.blobs().delete(&location).await {
                tracing::warn!(error = %problem, "A chat file without a message was not deleted");
            }
            Err(error.into())
        }
    }
}

pub(crate) async fn content(library: &Library, file: &ChatFile) -> Result<Bytes, ChatFileError> {
    Ok(library
        .blobs()
        .get(&blob_path(file.id))
        .await?
        .bytes()
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_keeps_only_its_last_part() {
        for (sent, kept) in [
            ("proofs.pdf", "proofs.pdf"),
            ("chapters/proofs é.pdf", "proofs é.pdf"),
            ("C:\\Users\\ann\\cover.png", "cover.png"),
            ("  notes.txt ", "notes.txt"),
        ] {
            assert_eq!(file_name(sent).unwrap(), kept);
        }
        for refused in ["", " ", "chapters/", "..", "a\nb", &"x".repeat(256)] {
            assert!(file_name(refused).is_err(), "{refused:?} is not a name");
        }
    }

    #[test]
    fn an_unknown_or_wrong_media_type_is_any_type() {
        assert_eq!(media_type(Some("application/pdf")), "application/pdf");
        assert_eq!(media_type(Some("Text/Plain; charset=utf-8")), "text/plain");
        for wrong in [
            None,
            Some(""),
            Some("pdf"),
            Some("text/plain\"x"),
            Some("a/"),
        ] {
            assert_eq!(media_type(wrong), ANY_TYPE, "{wrong:?}");
        }
    }

    #[test]
    fn the_download_keeps_the_name_in_utf_8() {
        assert_eq!(
            disposition("proofs é.pdf"),
            "attachment; filename*=UTF-8''proofs%20%C3%A9.pdf"
        );
        assert_eq!(
            disposition("a\"b;c.txt"),
            "attachment; filename*=UTF-8''a%22b%3Bc.txt"
        );
    }
}
