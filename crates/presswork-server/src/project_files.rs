use std::fmt::Write as _;

use axum::body::Bytes;
use object_store::path::Path as BlobPath;
use object_store::{ObjectStoreExt, PutPayload};
use presswork_api::ProjectFile;
use sha2::{Digest as _, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::documents::{DocumentError, parse_path, path_is_free};
use crate::library::Library;

pub(crate) const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub(crate) enum ProjectFileError {
    #[error(transparent)]
    Document(#[from] DocumentError),
    #[error("the file store failed: {0}")]
    Store(#[from] object_store::Error),
}

impl From<sqlx::Error> for ProjectFileError {
    fn from(error: sqlx::Error) -> Self {
        Self::Document(DocumentError::Database(error))
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    project_id: Uuid,
    path: String,
    size: i64,
    sha256: Vec<u8>,
}

impl From<Row> for ProjectFile {
    fn from(row: Row) -> Self {
        Self {
            id: row.id,
            project_id: row.project_id,
            path: row.path,
            size: u64::try_from(row.size).unwrap_or_default(),
            sha256: hex(&row.sha256),
        }
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

fn blob_path(file: Uuid) -> BlobPath {
    BlobPath::from(format!("project/{file}"))
}

pub(crate) async fn list(
    pool: &PgPool,
    project: Uuid,
) -> Result<Vec<ProjectFile>, ProjectFileError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id, project_id, path, size, sha256 FROM project_files \
         WHERE project_id = $1 ORDER BY path",
    )
    .bind(project)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(ProjectFile::from).collect())
}

pub(crate) async fn find(
    pool: &PgPool,
    file: Uuid,
) -> Result<Option<ProjectFile>, ProjectFileError> {
    let row: Option<Row> = sqlx::query_as(
        "SELECT id, project_id, path, size, sha256 FROM project_files WHERE id = $1",
    )
    .bind(file)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(ProjectFile::from))
}

pub(crate) async fn put(
    pool: &PgPool,
    library: &Library,
    project: Uuid,
    created_by: Uuid,
    path: &str,
    content: Bytes,
) -> Result<ProjectFile, ProjectFileError> {
    let path = parse_path(path)?;
    let replaced: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM project_files WHERE project_id = $1 AND path = $2")
            .bind(project)
            .bind(path)
            .fetch_optional(pool)
            .await?;
    if !path_is_free(pool, project, path, replaced).await? {
        return Err(DocumentError::PathTaken.into());
    }
    let file = ProjectFile {
        id: Uuid::now_v7(),
        project_id: project,
        path: path.to_owned(),
        size: u64::try_from(content.len()).unwrap_or(u64::MAX),
        sha256: String::new(),
    };
    let digest = Sha256::digest(&content);
    library
        .blobs()
        .put(&blob_path(file.id), PutPayload::from(content))
        .await?;
    match store(pool, replaced, &file, created_by, &digest).await {
        Ok(()) => {
            if let Some(old) = replaced {
                delete_blob(library, old).await;
            }
        }
        Err(error) => {
            delete_blob(library, file.id).await;
            return Err(DocumentError::from_insert(error).into());
        }
    }
    Ok(ProjectFile {
        sha256: hex(&digest),
        ..file
    })
}

async fn store(
    pool: &PgPool,
    replaced: Option<Uuid>,
    file: &ProjectFile,
    created_by: Uuid,
    digest: &[u8],
) -> Result<(), sqlx::Error> {
    let mut change = pool.begin().await?;
    if let Some(old) = replaced {
        sqlx::query("DELETE FROM project_files WHERE id = $1")
            .bind(old)
            .execute(&mut *change)
            .await?;
    }
    sqlx::query(
        "INSERT INTO project_files (id, project_id, path, size, sha256, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(file.id)
    .bind(file.project_id)
    .bind(&file.path)
    .bind(i64::try_from(file.size).unwrap_or(i64::MAX))
    .bind(digest)
    .bind(created_by)
    .execute(&mut *change)
    .await?;
    change.commit().await
}

async fn delete_blob(library: &Library, file: Uuid) {
    if let Err(error) = library.blobs().delete(&blob_path(file)).await {
        tracing::warn!(%error, "A project file without an entry was not deleted");
    }
}

/// Deletes the contents of all files of a project. The entries stay.
pub(crate) async fn delete_blobs(
    pool: &PgPool,
    library: &Library,
    project: Uuid,
) -> Result<(), sqlx::Error> {
    let files: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM project_files WHERE project_id = $1")
        .bind(project)
        .fetch_all(pool)
        .await?;
    for file in files {
        delete_blob(library, file).await;
    }
    Ok(())
}

pub(crate) async fn content(library: &Library, file: Uuid) -> Result<Bytes, ProjectFileError> {
    Ok(library.blobs().get(&blob_path(file)).await?.bytes().await?)
}

pub(crate) async fn rename(
    pool: &PgPool,
    file: &ProjectFile,
    path: &str,
) -> Result<ProjectFile, ProjectFileError> {
    let path = parse_path(path)?;
    if !path_is_free(pool, file.project_id, path, Some(file.id)).await? {
        return Err(DocumentError::PathTaken.into());
    }
    sqlx::query("UPDATE project_files SET path = $2 WHERE id = $1")
        .bind(file.id)
        .bind(path)
        .execute(pool)
        .await
        .map_err(DocumentError::from_insert)?;
    Ok(ProjectFile {
        path: path.to_owned(),
        ..file.clone()
    })
}

pub(crate) async fn delete(
    pool: &PgPool,
    library: &Library,
    file: Uuid,
) -> Result<(), ProjectFileError> {
    sqlx::query("DELETE FROM project_files WHERE id = $1")
        .bind(file)
        .execute(pool)
        .await?;
    delete_blob(library, file).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digest_is_lower_case_hexadecimal() {
        assert_eq!(hex(&[0, 15, 255]), "000fff");
    }
}
