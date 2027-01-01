//! The words of the pages of a wiki, for the search and for the mentions (D526).
//!
//! The live text is the original. A page that changed is read again when somebody needs its
//! words, so a person who writes does not wait for this.

use presswork_api::WikiMatch;
use presswork_i18n::fold;
use presswork_sync::TextDocument;
use sqlx::PgPool;
use uuid::Uuid;

use crate::mentions::{self, Text};
use crate::notifications::excerpt;

const MOST: i64 = 20;
/// A long sentence is not a better search than its first words.
const MOST_WORDS: usize = 10;
/// The words before the place that the search found.
const WORDS_BEFORE: usize = 4;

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

/// The pages whose text has all the words.
pub(crate) async fn search(
    pool: &PgPool,
    organization: Uuid,
    words: &str,
) -> Result<Vec<WikiMatch>, sqlx::Error> {
    let words = fold(&words.replace('\0', ""));
    let words: Vec<&str> = words.split_whitespace().take(MOST_WORDS).collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    refresh(pool, organization).await?;
    let found: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT wiki_pages.id, wiki_pages.words FROM wiki_pages \
         JOIN documents ON documents.id = wiki_pages.id \
         WHERE documents.organization_id = $1 AND documents.deleted_at IS NULL \
         AND NOT EXISTS (SELECT FROM unnest($2::text[]) AS word \
          WHERE strpos(wiki_pages.folded, word) = 0) \
         ORDER BY lower(wiki_pages.title), wiki_pages.id LIMIT $3",
    )
    .bind(organization)
    .bind(&words)
    .bind(MOST)
    .fetch_all(pool)
    .await?;
    let found = found.into_iter().map(|(page, text)| WikiMatch {
        page,
        excerpt: around(&text, &words),
    });
    Ok(found.collect())
}

/// The part of the line that has the most of the words.
fn around(text: &str, wanted: &[&str]) -> String {
    let count = |line: &str| {
        let line = fold(line);
        wanted.iter().filter(|word| line.contains(**word)).count()
    };
    // The first one of the best lines.
    let best = text.lines().rev().max_by_key(|line| count(line));
    let words: Vec<&str> = best.unwrap_or_default().split_whitespace().collect();
    let place = words.iter().position(|word| {
        let word = fold(word);
        wanted.iter().any(|wanted| word.contains(wanted))
    });
    let start = place.unwrap_or_default().saturating_sub(WORDS_BEFORE);
    let sign = if start > 0 { "… " } else { "" };
    excerpt(&format!("{sign}{}", words[start..].join(" ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_excerpt_starts_a_little_before_the_first_word() {
        let text = "= Paper\n\nWe buy the paper for all novels from one dealer.\nDealer: Ben.";

        assert_eq!(
            around(text, &["novels", "dealer"]),
            "… the paper for all novels from one dealer."
        );
        assert_eq!(around(text, &["ben"]), "Dealer: Ben.");
    }
}
