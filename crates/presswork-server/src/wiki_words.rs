//! The words of the pages of a wiki, for the search and for the mentions (D526).
//!
//! The live text is the original. A page that changed is read again when somebody needs its
//! words, so a person who writes does not wait for this.

use presswork_i18n::fold;
use presswork_sync::TextDocument;
use sqlx::PgPool;
use uuid::Uuid;

use crate::mentions::{self, Text};

/// Reads the pages again that changed after the last time.
pub(crate) async fn refresh(pool: &PgPool, organization: Uuid) -> Result<(), sqlx::Error> {
    let changed: Vec<Uuid> = sqlx::query_scalar(
        "SELECT wiki_pages.id FROM wiki_pages JOIN documents ON documents.id = wiki_pages.id \
         WHERE documents.organization_id = $1 AND documents.deleted_at IS NULL \
         AND EXISTS (SELECT FROM document_updates WHERE document_id = documents.id \
          AND sequence > wiki_pages.words_sequence)",
    )
    .bind(organization)
    .fetch_all(pool)
    .await?;
    for page in changed {
        read_again(pool, page).await?;
    }
    Ok(())
}

async fn read_again(pool: &PgPool, page: Uuid) -> Result<(), sqlx::Error> {
    let updates: Vec<(i64, Vec<u8>)> = sqlx::query_as(
        "SELECT sequence, data FROM document_updates WHERE document_id = $1 ORDER BY sequence",
    )
    .bind(page)
    .fetch_all(pool)
    .await?;
    let Some(last) = updates.last().map(|(sequence, _)| *sequence) else {
        return Ok(());
    };
    let read = tokio::task::spawn_blocking(move || {
        let data: Vec<Vec<u8>> = updates.into_iter().map(|(_, data)| data).collect();
        // The database does not take a zero character.
        let text = TextDocument::load_all(&data)?.text_without_deletions();
        let words = text.replace('\0', "");
        Ok::<_, presswork_sync::SyncError>((fold(&words), words))
    });
    // One page that does not load must not stop the search in the others.
    let (folded, words) = match read.await {
        Ok(Ok(read)) => read,
        Ok(Err(error)) => {
            tracing::error!(%error, %page, "The words of a wiki page did not load");
            return Ok(());
        }
        Err(error) => {
            tracing::error!(%error, %page, "The words of a wiki page did not load");
            return Ok(());
        }
    };
    let mut transaction = pool.begin().await?;
    let changed = sqlx::query(
        "UPDATE wiki_pages SET words = $2, folded = $3, words_sequence = $4 \
         WHERE id = $1 AND words_sequence < $4",
    )
    .bind(page)
    .bind(&words)
    .bind(folded)
    .bind(last)
    .execute(&mut *transaction)
    .await?;
    if changed.rows_affected() > 0 {
        mentions::replace(&mut transaction, Text::Page, page, &words).await?;
    }
    transaction.commit().await
}
