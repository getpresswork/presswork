use axum::body::Bytes;
use jiff_sqlx::Timestamp as SqlTimestamp;
use object_store::path::Path as BlobPath;
use object_store::{ObjectStoreExt, PutPayload};
use presswork_api::{CreatedProof, NewProof, Proof, ProofComment};
use sqlx::PgPool;
use uuid::Uuid;

use crate::library::Library;
use crate::sessions::{self, SessionError};

pub(crate) const MAX_PAGE_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;
const PROOF_PREFIX: &str = "pwp_";
const MAX_TITLE_CHARACTERS: usize = 200;
const MAX_NAME_CHARACTERS: usize = 80;
const MAX_COMMENT_CHARACTERS: usize = 5000;
const MAX_DAYS: i32 = 365;
const MAX_PAGES: usize = 2000;
const MAX_COMMENTS: i64 = 2000;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, thiserror::Error)]
pub(crate) enum ProofError {
    #[error("a proof title must have 1 to 200 characters")]
    InvalidTitle,
    #[error("a proof link can stay open for 1 to 365 days")]
    InvalidDays,
    #[error("a proof must have 1 to 2000 pages")]
    InvalidPages,
    #[error("a proof page must be a PNG image")]
    NotPng,
    #[error("a name must have 1 to 80 characters")]
    InvalidName,
    #[error("a comment must have 1 to 5000 characters")]
    InvalidText,
    #[error("this proof has too many comments")]
    TooManyComments,
    #[error("the proof does not exist, or its link is closed")]
    NotFound,
    #[error(transparent)]
    Token(#[from] SessionError),
    #[error("the file store failed: {0}")]
    Store(#[from] object_store::Error),
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

pub(crate) struct SharedProof {
    pub(crate) title: String,
    pub(crate) expires_at: jiff::Timestamp,
    pub(crate) pages: Vec<SharedPage>,
    pub(crate) comments: Vec<ProofComment>,
}

pub(crate) struct SharedPage {
    pub(crate) number: i32,
    pub(crate) text: String,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ReaderComment {
    pub(crate) page: i32,
    pub(crate) place: Option<(f64, f64)>,
    pub(crate) name: String,
    pub(crate) text: String,
}

const PROOF_SELECT: &str = "SELECT proofs.id, proofs.project_id, proofs.title, proofs.created_by, \
                            COALESCE(users.name, ''), proofs.created_at, proofs.expires_at, \
                            proofs.closed_at IS NULL AND proofs.expires_at > now(), \
                            (SELECT count(*) FROM proof_pages WHERE proof_id = proofs.id), \
                            (SELECT count(*) FROM proof_comments WHERE proof_id = proofs.id) \
                            FROM proofs LEFT JOIN users ON users.id = proofs.created_by";

type ProofRow = (
    Uuid,
    Uuid,
    String,
    Option<Uuid>,
    String,
    SqlTimestamp,
    SqlTimestamp,
    bool,
    i64,
    i64,
);

fn proof(row: ProofRow) -> Proof {
    let (id, project_id, title, created_by, created_by_name, created, expires, open, pages, notes) =
        row;
    Proof {
        id,
        project_id,
        title,
        created_by,
        created_by_name,
        created_at: created.to_jiff(),
        expires_at: expires.to_jiff(),
        open,
        page_count: pages,
        comment_count: notes,
    }
}

fn blob_path(proof: Uuid, page: i32) -> BlobPath {
    BlobPath::from(format!("proofs/{proof}/{page}.png"))
}

pub(crate) async fn create(
    pool: &PgPool,
    library: &Library,
    project: Uuid,
    author: Uuid,
    request: &NewProof,
) -> Result<CreatedProof, ProofError> {
    let title = request.title.trim();
    if !(1..=MAX_TITLE_CHARACTERS).contains(&title.chars().count()) {
        return Err(ProofError::InvalidTitle);
    }
    if !(1..=MAX_DAYS).contains(&request.days) {
        return Err(ProofError::InvalidDays);
    }
    if !(1..=MAX_PAGES).contains(&request.pages.len()) {
        return Err(ProofError::InvalidPages);
    }
    close_expired(pool, library, project).await?;
    let token = sessions::random_token(PROOF_PREFIX)?;
    let id = Uuid::now_v7();
    let texts: Vec<String> = request
        .pages
        .iter()
        .map(|text| text.replace('\0', ""))
        .collect();
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "INSERT INTO proofs (id, project_id, created_by, title, token_hash, expires_at) \
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(days => $6))",
    )
    .bind(id)
    .bind(project)
    .bind(author)
    .bind(title)
    .bind(sessions::token_hash(&token))
    .bind(request.days)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO proof_pages (proof_id, number, text) \
         SELECT $1, page.number::INTEGER, page.text \
         FROM unnest($2::TEXT[]) WITH ORDINALITY AS page (text, number)",
    )
    .bind(id)
    .bind(&texts)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    let proof = find(pool, id).await?.ok_or(ProofError::NotFound)?;
    Ok(CreatedProof { proof, token })
}

pub(crate) async fn find(pool: &PgPool, id: Uuid) -> Result<Option<Proof>, ProofError> {
    let row: Option<ProofRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PROOF_SELECT} WHERE proofs.id = $1"
    )))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(proof))
}

pub(crate) async fn list(pool: &PgPool, project: Uuid) -> Result<Vec<Proof>, ProofError> {
    let rows: Vec<ProofRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{PROOF_SELECT} WHERE proofs.project_id = $1 AND (proofs.closed_at IS NULL \
         OR EXISTS (SELECT 1 FROM proof_comments WHERE proof_id = proofs.id)) \
         ORDER BY proofs.created_at DESC, proofs.id DESC"
    )))
    .bind(project)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(proof).collect())
}

pub(crate) async fn put_page(
    pool: &PgPool,
    library: &Library,
    id: Uuid,
    page: i32,
    image: Bytes,
) -> Result<(), ProofError> {
    let (width, height) = png_size(&image).ok_or(ProofError::NotPng)?;
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM proof_pages JOIN proofs ON proofs.id = proof_id \
         WHERE proof_id = $1 AND number = $2 AND closed_at IS NULL)",
    )
    .bind(id)
    .bind(page)
    .fetch_one(pool)
    .await?;
    if !known {
        return Err(ProofError::NotFound);
    }
    library
        .blobs()
        .put(&blob_path(id, page), PutPayload::from(image))
        .await?;
    sqlx::query(
        "UPDATE proof_pages SET width = $3, height = $4 WHERE proof_id = $1 AND number = $2",
    )
    .bind(id)
    .bind(page)
    .bind(width)
    .bind(height)
    .execute(pool)
    .await?;
    Ok(())
}

pub(crate) async fn close(pool: &PgPool, library: &Library, id: Uuid) -> Result<(), ProofError> {
    sqlx::query("UPDATE proofs SET closed_at = COALESCE(closed_at, now()) WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    let pages: Vec<i32> = sqlx::query_scalar(
        "SELECT number FROM proof_pages WHERE proof_id = $1 AND width IS NOT NULL",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    for page in pages {
        match library.blobs().delete(&blob_path(id, page)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

async fn close_expired(pool: &PgPool, library: &Library, project: Uuid) -> Result<(), ProofError> {
    let expired: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM proofs WHERE project_id = $1 AND closed_at IS NULL AND expires_at <= now()",
    )
    .bind(project)
    .fetch_all(pool)
    .await?;
    for id in expired {
        close(pool, library, id).await?;
    }
    Ok(())
}

/// Deletes the page images of all proofs of a project. The entries stay.
pub(crate) async fn delete_blobs(
    pool: &PgPool,
    library: &Library,
    project: Uuid,
) -> Result<(), sqlx::Error> {
    let pages: Vec<(Uuid, i32)> = sqlx::query_as(
        "SELECT proofs.id, proof_pages.number FROM proofs \
         JOIN proof_pages ON proof_pages.proof_id = proofs.id \
         WHERE proofs.project_id = $1 AND proofs.closed_at IS NULL AND proof_pages.width IS NOT NULL",
    )
    .bind(project)
    .fetch_all(pool)
    .await?;
    for (proof, page) in pages {
        if let Err(error) = library.blobs().delete(&blob_path(proof, page)).await {
            tracing::warn!(%error, "A page of a proof was not deleted");
        }
    }
    Ok(())
}

async fn opened(pool: &PgPool, token: &str) -> Result<(Uuid, String, jiff::Timestamp), ProofError> {
    let row: Option<(Uuid, String, SqlTimestamp)> = sqlx::query_as(
        "SELECT id, title, expires_at FROM proofs WHERE token_hash = $1 AND closed_at IS NULL \
         AND expires_at > now() AND project_id IN (SELECT id FROM projects) AND NOT EXISTS \
         (SELECT 1 FROM proof_pages WHERE proof_id = proofs.id AND width IS NULL)",
    )
    .bind(sessions::token_hash(token))
    .fetch_optional(pool)
    .await?;
    let (id, title, expires_at) = row.ok_or(ProofError::NotFound)?;
    Ok((id, title, expires_at.to_jiff()))
}

pub(crate) async fn shared(pool: &PgPool, token: &str) -> Result<SharedProof, ProofError> {
    let (id, title, expires_at) = opened(pool, token).await?;
    let rows: Vec<(i32, String, i32, i32)> = sqlx::query_as(
        "SELECT number, text, width, height FROM proof_pages WHERE proof_id = $1 ORDER BY number",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let pages = rows
        .into_iter()
        .map(|(number, text, width, height)| SharedPage {
            number,
            text,
            width,
            height,
        })
        .collect();
    Ok(SharedProof {
        title,
        expires_at,
        pages,
        comments: comments(pool, id).await?,
    })
}

pub(crate) async fn page_image(
    pool: &PgPool,
    library: &Library,
    token: &str,
    page: i32,
) -> Result<Bytes, ProofError> {
    let (id, ..) = opened(pool, token).await?;
    match library.blobs().get(&blob_path(id, page)).await {
        Ok(found) => Ok(found.bytes().await?),
        Err(object_store::Error::NotFound { .. }) => Err(ProofError::NotFound),
        Err(error) => Err(error.into()),
    }
}

type CommentRow = (
    Uuid,
    i32,
    Option<f64>,
    Option<f64>,
    String,
    String,
    SqlTimestamp,
);

pub(crate) async fn comments(pool: &PgPool, id: Uuid) -> Result<Vec<ProofComment>, ProofError> {
    let rows: Vec<CommentRow> = sqlx::query_as(
        "SELECT id, page, x, y, author_name, text, created_at FROM proof_comments \
         WHERE proof_id = $1 ORDER BY page, created_at, id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, page, x, y, author_name, text, created)| ProofComment {
                id,
                page,
                x,
                y,
                author_name,
                text,
                created_at: created.to_jiff(),
            },
        )
        .collect())
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct NewComment {
    pub(crate) id: Uuid,
    pub(crate) proof: Uuid,
}

pub(crate) async fn add_comment(
    pool: &PgPool,
    token: &str,
    comment: &ReaderComment,
) -> Result<NewComment, ProofError> {
    let (name, text) = (comment.name.trim(), comment.text.trim());
    if !(1..=MAX_NAME_CHARACTERS).contains(&name.chars().count()) || name.contains(char::is_control)
    {
        return Err(ProofError::InvalidName);
    }
    if !(1..=MAX_COMMENT_CHARACTERS).contains(&text.chars().count()) || text.contains('\0') {
        return Err(ProofError::InvalidText);
    }
    let (id, ..) = opened(pool, token).await?;
    let place = comment
        .place
        .filter(|(x, y)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM proof_comments WHERE proof_id = $1")
        .bind(id)
        .fetch_one(pool)
        .await?;
    if count >= MAX_COMMENTS {
        return Err(ProofError::TooManyComments);
    }
    let new = Uuid::now_v7();
    let added = sqlx::query(
        "INSERT INTO proof_comments (id, proof_id, page, x, y, author_name, text) \
         SELECT $1, $2, number, $4, $5, $6, $7 FROM proof_pages \
         WHERE proof_id = $2 AND number = $3",
    )
    .bind(new)
    .bind(id)
    .bind(comment.page)
    .bind(place.map(|(x, _)| x))
    .bind(place.map(|(_, y)| y))
    .bind(name)
    .bind(text)
    .execute(pool)
    .await?;
    if added.rows_affected() == 0 {
        return Err(ProofError::NotFound);
    }
    Ok(NewComment { id: new, proof: id })
}

fn png_size(image: &[u8]) -> Option<(i32, i32)> {
    let header = image.strip_prefix(PNG_SIGNATURE)?.get(4..16)?;
    let sizes = header.strip_prefix(b"IHDR")?;
    let (width, height) = sizes.split_at(4);
    let read = |bytes: &[u8]| {
        let size = u32::from_be_bytes(bytes.try_into().ok()?);
        i32::try_from(size).ok().filter(|size| *size > 0)
    };
    Some((read(width)?, read(height)?))
}

#[cfg(test)]
pub(crate) fn tiny_png() -> Vec<u8> {
    let mut image = PNG_SIGNATURE.to_vec();
    image.extend([0, 0, 0, 13]);
    image.extend(b"IHDR");
    image.extend(420_u32.to_be_bytes());
    image.extend(595_u32.to_be_bytes());
    image.extend([8, 6, 0, 0, 0]);
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_of_a_page_comes_from_the_header_of_its_image() {
        assert_eq!(png_size(&tiny_png()), Some((420, 595)));
        assert_eq!(png_size(b"%PDF-1.7"), None);
        assert_eq!(png_size(&tiny_png()[..20]), None);
        assert_eq!(png_size(b""), None);
    }
}
