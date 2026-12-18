use std::path::Path;

use futures::TryStreamExt;
use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::path::Path as ObjectPath;
use object_store::{ObjectStore, ObjectStoreExt, WriteMultipart};
use presswork_api::{BackupFile, OffsiteState};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncReadExt;

use crate::backup::to_remove;
use crate::mail::Hidden;

const RECORD: &str = ".presswork-offsite.json";
const PART_BYTES: usize = 8 * 1024 * 1024;
const PARTS_AT_ONCE: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offsite {
    pub bucket: String,
    pub endpoint: Option<String>,
    pub region: String,
    pub prefix: String,
    pub access_key_id: Hidden,
    pub secret_access_key: Hidden,
}

#[derive(Debug, thiserror::Error)]
pub enum OffsiteError {
    #[error("the object storage failed: {0}")]
    Store(#[from] object_store::Error),
    #[error("a file operation failed: {0}")]
    File(#[from] std::io::Error),
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Record {
    last: Option<BackupFile>,
    error: Option<String>,
}

impl Offsite {
    pub async fn send(&self, file: &Path, keep: usize) -> Result<(), OffsiteError> {
        let store = self.store()?;
        let upload = store
            .put_multipart(&self.location(&file_name(file)))
            .await?;
        let mut writer = WriteMultipart::new_with_chunk_size(upload, PART_BYTES);
        if let Err(error) = write_file(&mut writer, file).await {
            let _ = writer.abort().await;
            return Err(error);
        }
        writer.finish().await?;
        let prefix = (!self.prefix.is_empty()).then(|| ObjectPath::from(self.prefix.as_str()));
        let mut objects = store.list(prefix.as_ref());
        let mut names = Vec::new();
        while let Some(object) = objects.try_next().await? {
            if let Some(name) = object.location.filename()
                && object.location == self.location(name)
            {
                names.push(name.to_owned());
            }
        }
        for name in to_remove(names, keep) {
            store.delete(&self.location(&name)).await?;
        }
        Ok(())
    }

    #[must_use]
    pub fn state(&self, folder: &Path) -> OffsiteState {
        let record: Record = std::fs::read(folder.join(RECORD))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        OffsiteState {
            bucket: self.bucket.clone(),
            last: record.last,
            error: record.error,
        }
    }

    fn store(&self) -> Result<AmazonS3, OffsiteError> {
        let mut builder = AmazonS3Builder::new()
            .with_bucket_name(&self.bucket)
            .with_region(&self.region)
            .with_access_key_id(&self.access_key_id.0)
            .with_secret_access_key(&self.secret_access_key.0);
        if let Some(endpoint) = &self.endpoint {
            builder = builder
                .with_endpoint(endpoint)
                .with_allow_http(endpoint.starts_with("http://"));
        }
        Ok(builder.build()?)
    }

    fn location(&self, name: &str) -> ObjectPath {
        if self.prefix.is_empty() {
            ObjectPath::from(name)
        } else {
            ObjectPath::from(format!("{}/{name}", self.prefix))
        }
    }
}

async fn write_file(writer: &mut WriteMultipart, file: &Path) -> Result<(), OffsiteError> {
    let mut input = tokio::fs::File::open(file).await?;
    let mut buffer = vec![0; PART_BYTES];
    loop {
        let read = input.read(&mut buffer).await?;
        if read == 0 {
            return Ok(());
        }
        writer.wait_for_capacity(PARTS_AT_ONCE).await?;
        writer.write(&buffer[..read]);
    }
}

fn file_name(file: &Path) -> String {
    file.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

pub async fn record(folder: &Path, file: &Path, error: Option<String>) -> std::io::Result<()> {
    let path = folder.join(RECORD);
    let mut record: Record = match tokio::fs::read(&path).await {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Record::default(),
    };
    if error.is_none() {
        record.last = Some(BackupFile {
            name: file_name(file),
            bytes: tokio::fs::metadata(file).await?.len(),
            modified_at: jiff::Timestamp::now(),
        });
    }
    record.error = error;
    let json = serde_json::to_vec_pretty(&record).map_err(std::io::Error::other)?;
    tokio::fs::write(&path, json).await
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeBucket, fake_s3};

    const NEW: &str = "presswork-2026-01-03T033000Z.tar.gz";

    fn offsite(endpoint: &str) -> Offsite {
        Offsite {
            bucket: "press".to_owned(),
            endpoint: Some(endpoint.to_owned()),
            region: "auto".to_owned(),
            prefix: "presswork".to_owned(),
            access_key_id: Hidden("key-id".to_owned()),
            secret_access_key: Hidden("key-secret".to_owned()),
        }
    }

    #[tokio::test]
    async fn a_backup_goes_to_the_bucket_and_only_the_last_copies_stay() {
        let mut bucket = FakeBucket::default();
        for key in [
            "presswork/presswork-2026-01-01T033000Z.tar.gz",
            "presswork/presswork-2026-01-02T033000Z.tar.gz",
            "presswork/notes.txt",
            "other/presswork-2025-01-01T033000Z.tar.gz",
        ] {
            bucket.objects.insert(key.to_owned(), b"old".to_vec());
        }
        let (endpoint, bucket) = fake_s3(bucket).await;
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(NEW);
        let bytes: Vec<u8> = (0..9_000_000_u32)
            .map(|number| u8::try_from(number % 251).unwrap())
            .collect();
        std::fs::write(&file, &bytes).unwrap();

        offsite(&endpoint).send(&file, 2).await.unwrap();

        let bucket = bucket.lock().unwrap();
        let keys: Vec<&str> = bucket.objects.keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            [
                "other/presswork-2025-01-01T033000Z.tar.gz",
                "presswork/notes.txt",
                "presswork/presswork-2026-01-02T033000Z.tar.gz",
                "presswork/presswork-2026-01-03T033000Z.tar.gz",
            ]
        );
        assert!(bucket.objects[&format!("presswork/{NEW}")] == bytes);
        assert!(bucket.authorizations.len() >= 6);
        assert!(
            bucket
                .authorizations
                .iter()
                .all(|value| value.contains("Credential=key-id/"))
        );
    }

    #[tokio::test]
    async fn a_refused_copy_is_an_error_that_does_not_show_the_keys() {
        let (endpoint, _bucket) = fake_s3(FakeBucket::refusing()).await;
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(NEW);
        std::fs::write(&file, b"backup").unwrap();

        let error = offsite(&endpoint).send(&file, 2).await.unwrap_err();

        let text = error.to_string();
        assert!(text.contains("403"), "{text}");
        assert!(!text.contains("key-secret"), "{text}");
    }

    #[tokio::test]
    async fn the_state_has_the_last_copy_and_the_newest_error() {
        let folder = tempfile::tempdir().unwrap();
        let (first, second) = (
            folder.path().join(NEW),
            folder.path().join("presswork-x.tar.gz"),
        );
        std::fs::write(&first, b"backup").unwrap();
        let offsite = offsite("http://127.0.0.1:9");
        let empty = offsite.state(folder.path());
        assert_eq!(empty.bucket, "press");
        assert_eq!((empty.last, empty.error), (None, None));

        record(folder.path(), &first, None).await.unwrap();
        record(
            folder.path(),
            &second,
            Some("the bucket is full".to_owned()),
        )
        .await
        .unwrap();

        let state = offsite.state(folder.path());
        let last = state.last.unwrap();
        assert_eq!(last.name, NEW);
        assert_eq!(last.bytes, 6);
        assert_eq!(state.error.as_deref(), Some("the bucket is full"));

        record(folder.path(), &first, None).await.unwrap();
        assert_eq!(offsite.state(folder.path()).error, None);
    }
}
