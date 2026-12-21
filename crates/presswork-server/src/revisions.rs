use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{EditStep, EditText, Revision, RevisionText};
use presswork_sync::{SyncError, TextDocument};
use sqlx::PgPool;
use uuid::Uuid;

use crate::documents::{self, DocumentError};

const MAX_MESSAGE_CHARACTERS: usize = 200;
const MAX_STEPS: usize = 1000;
const STEP_GAP: jiff::SignedDuration = jiff::SignedDuration::from_mins(5);

#[derive(Debug, thiserror::Error)]
pub enum RevisionError {
    #[error("a revision message must have 1 to 200 characters")]
    InvalidMessage,
    #[error("the item does not exist")]
    NotFound,
    #[error("the document did not exist at this revision")]
    NotInRevision,
    #[error("the history of the document cannot be read: {0}")]
    Sync(#[from] SyncError),
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

impl From<DocumentError> for RevisionError {
    fn from(error: DocumentError) -> Self {
        match error {
            DocumentError::Database(error) => Self::Database(error),
            DocumentError::InvalidPath | DocumentError::PathTaken => Self::NotFound,
        }
    }
}

type RevisionRow = (Uuid, Uuid, String, Option<Uuid>, String, SqlTimestamp);

fn revision((id, project_id, message, created_by, author_name, created): RevisionRow) -> Revision {
    Revision {
        id,
        project_id,
        message,
        created_by,
        author_name,
        created_at: created.to_jiff(),
    }
}

const REVISION_SELECT: &str = "SELECT revisions.id, revisions.project_id, revisions.message, \
                               revisions.created_by, COALESCE(users.name, ''), revisions.created_at \
                               FROM revisions LEFT JOIN users ON users.id = revisions.created_by";

pub(crate) fn parse_message(message: &str) -> Result<&str, RevisionError> {
    let message = message.trim();
    if (1..=MAX_MESSAGE_CHARACTERS).contains(&message.chars().count()) {
        Ok(message)
    } else {
        Err(RevisionError::InvalidMessage)
    }
}

async fn document_text(pool: &PgPool, document_id: Uuid) -> Result<TextDocument, RevisionError> {
    let updates = documents::updates(pool, document_id).await?;
    Ok(TextDocument::load_all(&updates)?)
}

pub async fn create_revision(
    pool: &PgPool,
    project_id: Uuid,
    author_id: Uuid,
    message: &str,
) -> Result<Revision, RevisionError> {
    let message = parse_message(message)?;
    let mut points = Vec::new();
    for document in documents::documents(pool, project_id).await? {
        let text = document_text(pool, document.id).await?;
        points.push((document.id, text.frontiers()));
    }
    let id = Uuid::now_v7();
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "INSERT INTO revisions (id, project_id, message, created_by) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(project_id)
    .bind(message)
    .bind(author_id)
    .execute(&mut *transaction)
    .await?;
    for (document_id, frontiers) in points {
        sqlx::query(
            "INSERT INTO revision_documents (revision_id, document_id, frontiers) VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(document_id)
        .bind(frontiers)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    let row: RevisionRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{REVISION_SELECT} WHERE revisions.id = $1"
    )))
    .bind(id)
    .fetch_one(pool)
    .await?;
    Ok(revision(row))
}

pub async fn revisions(pool: &PgPool, project_id: Uuid) -> Result<Vec<Revision>, RevisionError> {
    let rows: Vec<RevisionRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{REVISION_SELECT} WHERE revisions.project_id = $1 \
         ORDER BY revisions.created_at DESC, revisions.id DESC"
    )))
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(revision).collect())
}

pub async fn revision_organization(
    pool: &PgPool,
    revision_id: Uuid,
) -> Result<Option<Uuid>, RevisionError> {
    Ok(sqlx::query_scalar(
        "SELECT projects.organization_id FROM revisions \
         JOIN projects ON projects.id = revisions.project_id WHERE revisions.id = $1",
    )
    .bind(revision_id)
    .fetch_optional(pool)
    .await?)
}

pub async fn text_at(
    pool: &PgPool,
    revision_id: Uuid,
    document_id: Uuid,
) -> Result<RevisionText, RevisionError> {
    let frontiers: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT frontiers FROM revision_documents WHERE revision_id = $1 AND document_id = $2",
    )
    .bind(revision_id)
    .bind(document_id)
    .fetch_optional(pool)
    .await?;
    let frontiers = frontiers.ok_or(RevisionError::NotInRevision)?;
    let text = document_text(pool, document_id)
        .await?
        .text_at(&frontiers)?;
    Ok(RevisionText {
        revision_id,
        document_id,
        text,
    })
}

#[derive(Debug)]
pub(crate) struct StoredUpdate {
    sequence: i64,
    author: Option<Uuid>,
    author_name: String,
    at: jiff::Timestamp,
}

pub(crate) fn group_steps(updates: Vec<StoredUpdate>) -> Vec<EditStep> {
    let mut steps: Vec<EditStep> = Vec::new();
    for update in updates {
        if let Some(step) = steps.last_mut().filter(|step| {
            step.created_by == update.author && update.at.duration_since(step.ended_at) <= STEP_GAP
        }) {
            step.last = update.sequence;
            step.ended_at = update.at;
            continue;
        }
        steps.push(EditStep {
            first: update.sequence,
            last: update.sequence,
            created_by: update.author,
            author_name: update.author_name,
            started_at: update.at,
            ended_at: update.at,
        });
    }
    let extra = steps.len().saturating_sub(MAX_STEPS);
    steps.drain(..extra);
    steps
}

pub async fn edit_steps(pool: &PgPool, document_id: Uuid) -> Result<Vec<EditStep>, RevisionError> {
    let rows: Vec<(i64, Option<Uuid>, String, SqlTimestamp)> = sqlx::query_as(
        "SELECT document_updates.sequence, document_updates.author_id, COALESCE(users.name, ''), \
         document_updates.created_at FROM document_updates \
         LEFT JOIN users ON users.id = document_updates.author_id \
         WHERE document_updates.document_id = $1 ORDER BY document_updates.sequence",
    )
    .bind(document_id)
    .fetch_all(pool)
    .await?;
    Ok(group_steps(
        rows.into_iter()
            .map(|(sequence, author, author_name, at)| StoredUpdate {
                sequence,
                author,
                author_name,
                at: at.to_jiff(),
            })
            .collect(),
    ))
}

pub async fn text_after(
    pool: &PgPool,
    document_id: Uuid,
    sequence: i64,
) -> Result<EditText, RevisionError> {
    let updates = documents::updates_until(pool, document_id, sequence).await?;
    Ok(EditText {
        document_id,
        sequence,
        text: TextDocument::load_all(&updates)?.text_without_deletions(),
    })
}

#[cfg(test)]
mod tests {
    use presswork_api::Role;
    use presswork_text::{ChangeSet, Edit, Position};

    use super::*;
    use crate::accounts::{User, create_user};
    use crate::documents::{append_update, create_document};
    use crate::links::create_organization;
    use crate::testing::test_database;
    use crate::work::create_project;

    async fn member(pool: &PgPool, organization: Uuid) -> User {
        let user = create_user(pool, "ann@example.com", "Ann", "correct horse battery")
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, $3)")
            .bind(organization)
            .bind(user.id)
            .bind(Role::Member.as_str())
            .execute(pool)
            .await
            .unwrap();
        user
    }

    fn insert(text: &mut TextDocument, at: usize, words: &str) -> Vec<u8> {
        let length = text.text().len();
        text.apply(
            &ChangeSet::new(length, [Edit::insert(Position::new(at), words)]).unwrap(),
            None,
        )
        .unwrap()
    }

    fn stored(sequence: i64, author: u128, second: i64) -> StoredUpdate {
        StoredUpdate {
            sequence,
            author: Some(Uuid::from_u128(author)),
            author_name: if author == 1 { "Ann" } else { "Bob" }.to_owned(),
            at: jiff::Timestamp::from_second(second).unwrap(),
        }
    }

    #[test]
    fn near_updates_of_one_author_become_one_step() {
        let updates = vec![
            stored(1, 1, 0),
            stored(2, 1, 60),
            stored(3, 2, 90),
            stored(4, 1, 120),
            stored(5, 1, 120 + 301),
        ];

        let steps = group_steps(updates);

        let summary: Vec<(i64, i64, &str)> = steps
            .iter()
            .map(|step| (step.first, step.last, step.author_name.as_str()))
            .collect();
        assert_eq!(
            summary,
            [(1, 2, "Ann"), (3, 3, "Bob"), (4, 4, "Ann"), (5, 5, "Ann")]
        );
    }

    #[test]
    fn a_step_keeps_its_first_and_last_time() {
        let steps = group_steps(vec![stored(1, 1, 0), stored(2, 1, 200)]);

        assert_eq!(steps[0].started_at.as_second(), 0);
        assert_eq!(steps[0].ended_at.as_second(), 200);
        assert_eq!(steps[0].created_by, Some(Uuid::from_u128(1)));
    }

    #[test]
    fn only_the_newest_steps_stay() {
        let updates = (0..1005)
            .map(|sequence| {
                let author = if sequence % 2 == 0 { 1 } else { 2 };
                stored(sequence + 1, author, sequence)
            })
            .collect();

        let steps = group_steps(updates);

        assert_eq!(steps.len(), MAX_STEPS);
        assert_eq!(steps[0].first, 6);
    }

    #[test]
    fn a_message_needs_1_to_200_characters() {
        assert!(matches!(
            parse_message("  "),
            Err(RevisionError::InvalidMessage)
        ));
        assert!(matches!(
            parse_message(&"x".repeat(201)),
            Err(RevisionError::InvalidMessage)
        ));
        assert_eq!(parse_message(" First proofs ").unwrap(), "First proofs");
    }

    #[tokio::test]
    async fn a_revision_keeps_the_text_of_each_document_at_its_time() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id).await;
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let main = create_document(pool, notes.id, ann.id, "main.typ")
            .await
            .unwrap();
        let mut text = TextDocument::new();
        let first = insert(&mut text, 0, "The press stopped.");
        append_update(pool, main.id, ann.id, &first).await.unwrap();

        let proofs = create_revision(pool, notes.id, ann.id, " First proofs ")
            .await
            .unwrap();
        let later = insert(&mut text, 0, "Late: ");
        append_update(pool, main.id, ann.id, &later).await.unwrap();
        let second = create_revision(pool, notes.id, ann.id, "Second proofs")
            .await
            .unwrap();
        let chapter = create_document(pool, notes.id, ann.id, "chapter.typ")
            .await
            .unwrap();

        assert_eq!(proofs.message, "First proofs");
        assert_eq!(proofs.author_name, "Ann");
        assert_eq!(
            text_at(pool, proofs.id, main.id).await.unwrap().text,
            "The press stopped."
        );
        assert_eq!(
            text_at(pool, second.id, main.id).await.unwrap().text,
            "Late: The press stopped."
        );
        assert!(matches!(
            text_at(pool, second.id, chapter.id).await,
            Err(RevisionError::NotInRevision)
        ));
        let listed: Vec<Uuid> = revisions(pool, notes.id)
            .await
            .unwrap()
            .into_iter()
            .map(|revision| revision.id)
            .collect();
        assert_eq!(listed, [second.id, proofs.id]);
        assert_eq!(
            revision_organization(pool, proofs.id).await.unwrap(),
            Some(press.id)
        );
    }

    #[tokio::test]
    async fn the_edit_history_gives_each_step_and_the_text_after_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id).await;
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let main = create_document(pool, notes.id, ann.id, "main.typ")
            .await
            .unwrap();
        let mut text = TextDocument::new();
        let first = insert(&mut text, 0, "The press stopped.");
        append_update(pool, main.id, ann.id, &first).await.unwrap();
        let later = insert(&mut text, 0, "Late: ");
        append_update(pool, main.id, ann.id, &later).await.unwrap();

        let steps = edit_steps(pool, main.id).await.unwrap();

        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].author_name, "Ann");
        let (first, last) = (steps[0].first, steps[0].last);
        assert_eq!(
            text_after(pool, main.id, first).await.unwrap().text,
            "The press stopped."
        );
        assert_eq!(
            text_after(pool, main.id, last).await.unwrap().text,
            "Late: The press stopped."
        );
        assert_eq!(text_after(pool, main.id, first - 1).await.unwrap().text, "");
    }
}
