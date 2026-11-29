use std::collections::HashMap;

use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{Anchor, NewTicket, Ticket, TicketComment, TicketState};
use sqlx::PgPool;
use uuid::Uuid;

const MAX_TEXT_CHARACTERS: usize = 10_000;
const MAX_QUOTE_CHARACTERS: usize = 2000;
const MAX_CURSOR_BYTES: usize = 256;
const TICKET_COLUMNS: &str = "id, document_id, anchor_start, anchor_end, quote, state, created_by, \
                              created_at, updated_at";

#[derive(Debug, thiserror::Error)]
pub enum TicketError {
    #[error("a comment must have 1 to 10,000 characters")]
    InvalidText,
    #[error(
        "an anchor must have two cursors of 1 to 256 bytes and a quote of 2000 characters or fewer"
    )]
    InvalidAnchor,
    #[error("the item does not exist")]
    NotFound,
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

type TicketRow = (
    Uuid,
    Uuid,
    Vec<u8>,
    Vec<u8>,
    String,
    String,
    Option<Uuid>,
    SqlTimestamp,
    SqlTimestamp,
);

type CommentRow = (Uuid, Uuid, Option<Uuid>, String, String, SqlTimestamp);

pub(crate) fn parse_text(text: &str) -> Result<&str, TicketError> {
    let text = text.trim();
    if (1..=MAX_TEXT_CHARACTERS).contains(&text.chars().count()) {
        Ok(text)
    } else {
        Err(TicketError::InvalidText)
    }
}

pub(crate) fn check_anchor(anchor: &Anchor) -> Result<(), TicketError> {
    let cursor = |bytes: &[u8]| (1..=MAX_CURSOR_BYTES).contains(&bytes.len());
    if cursor(&anchor.start)
        && cursor(&anchor.end)
        && anchor.quote.chars().count() <= MAX_QUOTE_CHARACTERS
    {
        Ok(())
    } else {
        Err(TicketError::InvalidAnchor)
    }
}

fn ticket(row: TicketRow, comments: Vec<TicketComment>) -> Ticket {
    let (id, document_id, start, end, quote, state, created_by, created, updated) = row;
    Ticket {
        id,
        document_id,
        anchor: Anchor { start, end, quote },
        state: TicketState::parse(&state).unwrap_or(TicketState::Open),
        created_by,
        created_at: created.to_jiff(),
        updated_at: updated.to_jiff(),
        comments,
    }
}

fn comment((_, id, author_id, author_name, text, created): CommentRow) -> TicketComment {
    TicketComment {
        id,
        author_id,
        author_name,
        text,
        created_at: created.to_jiff(),
    }
}

const COMMENT_SELECT: &str = "SELECT ticket_comments.ticket_id, ticket_comments.id, \
                              ticket_comments.author_id, COALESCE(users.name, ''), \
                              ticket_comments.text, ticket_comments.created_at \
                              FROM ticket_comments \
                              LEFT JOIN users ON users.id = ticket_comments.author_id";

pub async fn create_ticket(
    pool: &PgPool,
    document_id: Uuid,
    author_id: Uuid,
    new: &NewTicket,
) -> Result<Ticket, TicketError> {
    check_anchor(&new.anchor)?;
    let text = parse_text(&new.text)?;
    let id = Uuid::now_v7();
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "INSERT INTO tickets (id, document_id, anchor_start, anchor_end, quote, state, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(document_id)
    .bind(&new.anchor.start)
    .bind(&new.anchor.end)
    .bind(&new.anchor.quote)
    .bind(TicketState::Open.as_str())
    .bind(author_id)
    .execute(&mut *transaction)
    .await?;
    insert_comment(&mut transaction, id, author_id, text).await?;
    transaction.commit().await?;
    find(pool, id).await?.ok_or(TicketError::NotFound)
}

async fn insert_comment(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ticket_id: Uuid,
    author_id: Uuid,
    text: &str,
) -> Result<(), TicketError> {
    sqlx::query(
        "INSERT INTO ticket_comments (id, ticket_id, author_id, text) VALUES ($1, $2, $3, $4)",
    )
    .bind(Uuid::now_v7())
    .bind(ticket_id)
    .bind(author_id)
    .bind(text)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

pub async fn find(pool: &PgPool, ticket_id: Uuid) -> Result<Option<Ticket>, TicketError> {
    let row: Option<TicketRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {TICKET_COLUMNS} FROM tickets WHERE id = $1"
    )))
    .bind(ticket_id)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let comments: Vec<CommentRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{COMMENT_SELECT} WHERE ticket_comments.ticket_id = $1 \
         ORDER BY ticket_comments.created_at, ticket_comments.id"
    )))
    .bind(ticket_id)
    .fetch_all(pool)
    .await?;
    Ok(Some(ticket(
        row,
        comments.into_iter().map(comment).collect(),
    )))
}

pub async fn tickets(pool: &PgPool, document_id: Uuid) -> Result<Vec<Ticket>, TicketError> {
    let rows: Vec<TicketRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {TICKET_COLUMNS} FROM tickets WHERE document_id = $1 ORDER BY created_at, id"
    )))
    .bind(document_id)
    .fetch_all(pool)
    .await?;
    let comments: Vec<CommentRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{COMMENT_SELECT} JOIN tickets ON tickets.id = ticket_comments.ticket_id \
         WHERE tickets.document_id = $1 \
         ORDER BY ticket_comments.created_at, ticket_comments.id"
    )))
    .bind(document_id)
    .fetch_all(pool)
    .await?;
    let mut grouped: HashMap<Uuid, Vec<TicketComment>> = HashMap::new();
    for row in comments {
        grouped.entry(row.0).or_default().push(comment(row));
    }
    Ok(rows
        .into_iter()
        .map(|row| {
            let comments = grouped.remove(&row.0).unwrap_or_default();
            ticket(row, comments)
        })
        .collect())
}

pub async fn ticket_place(
    pool: &PgPool,
    ticket_id: Uuid,
) -> Result<Option<(Uuid, Uuid)>, TicketError> {
    Ok(sqlx::query_as(
        "SELECT projects.organization_id, tickets.document_id FROM tickets \
         JOIN documents ON documents.id = tickets.document_id \
         JOIN projects ON projects.id = documents.project_id WHERE tickets.id = $1",
    )
    .bind(ticket_id)
    .fetch_optional(pool)
    .await?)
}

pub async fn add_comment(
    pool: &PgPool,
    ticket_id: Uuid,
    author_id: Uuid,
    text: &str,
) -> Result<Ticket, TicketError> {
    let text = parse_text(text)?;
    let mut transaction = pool.begin().await?;
    let changed = sqlx::query("UPDATE tickets SET updated_at = now() WHERE id = $1")
        .bind(ticket_id)
        .execute(&mut *transaction)
        .await?;
    if changed.rows_affected() == 0 {
        return Err(TicketError::NotFound);
    }
    insert_comment(&mut transaction, ticket_id, author_id, text).await?;
    transaction.commit().await?;
    find(pool, ticket_id).await?.ok_or(TicketError::NotFound)
}

pub async fn change_state(
    pool: &PgPool,
    ticket_id: Uuid,
    state: TicketState,
) -> Result<Ticket, TicketError> {
    let changed = sqlx::query("UPDATE tickets SET state = $2, updated_at = now() WHERE id = $1")
        .bind(ticket_id)
        .bind(state.as_str())
        .execute(pool)
        .await?;
    if changed.rows_affected() == 0 {
        return Err(TicketError::NotFound);
    }
    find(pool, ticket_id).await?.ok_or(TicketError::NotFound)
}

#[cfg(test)]
mod tests {
    use presswork_api::Role;

    use super::*;
    use crate::accounts::{User, create_user};
    use crate::documents::create_document;
    use crate::links::create_organization;
    use crate::testing::test_database;
    use crate::work::create_project;

    fn anchor(quote: &str) -> Anchor {
        Anchor {
            start: vec![1, 2],
            end: vec![3, 4],
            quote: quote.to_owned(),
        }
    }

    fn new_ticket(text: &str) -> NewTicket {
        NewTicket {
            anchor: anchor("fourtwelve"),
            text: text.to_owned(),
        }
    }

    async fn member(pool: &PgPool, organization: Uuid, email: &str, name: &str) -> User {
        let user = create_user(pool, email, name, "correct horse battery")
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

    #[test]
    fn a_comment_needs_1_to_10000_characters() {
        assert!(matches!(parse_text("  "), Err(TicketError::InvalidText)));
        assert!(matches!(
            parse_text(&"x".repeat(10_001)),
            Err(TicketError::InvalidText)
        ));
        assert_eq!(parse_text(" Which one? ").unwrap(), "Which one?");
    }

    #[test]
    fn an_anchor_needs_two_small_cursors_and_a_short_quote() {
        assert!(check_anchor(&anchor("four")).is_ok());
        for wrong in [
            Anchor {
                start: Vec::new(),
                ..anchor("four")
            },
            Anchor {
                end: vec![0; 257],
                ..anchor("four")
            },
            anchor(&"x".repeat(2001)),
        ] {
            assert!(matches!(
                check_anchor(&wrong),
                Err(TicketError::InvalidAnchor)
            ));
        }
    }

    #[tokio::test]
    async fn a_ticket_keeps_its_anchor_and_its_comments_in_order() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", "Ann").await;
        let bob = member(pool, press.id, "bob@example.com", "Bob").await;
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let main = create_document(pool, notes.id, ann.id, "main.typ")
            .await
            .unwrap();
        let other = create_document(pool, notes.id, ann.id, "other.typ")
            .await
            .unwrap();

        let created = create_ticket(pool, main.id, ann.id, &new_ticket(" Which number? "))
            .await
            .unwrap();
        let answered = add_comment(pool, created.id, bob.id, "Twelve.")
            .await
            .unwrap();
        let resolved = change_state(pool, created.id, TicketState::Resolved)
            .await
            .unwrap();

        assert_eq!(created.state, TicketState::Open);
        assert_eq!(created.anchor, anchor("fourtwelve"));
        assert_eq!(created.created_by, Some(ann.id));
        let comments: Vec<(&str, &str)> = answered
            .comments
            .iter()
            .map(|comment| (comment.author_name.as_str(), comment.text.as_str()))
            .collect();
        assert_eq!(comments, [("Ann", "Which number?"), ("Bob", "Twelve.")]);
        assert_eq!(resolved.state, TicketState::Resolved);
        assert_eq!(tickets(pool, main.id).await.unwrap(), [resolved]);
        assert_eq!(tickets(pool, other.id).await.unwrap(), []);
        assert_eq!(
            ticket_place(pool, created.id).await.unwrap(),
            Some((press.id, main.id))
        );
    }

    #[tokio::test]
    async fn a_ticket_that_is_not_there_gives_not_found() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let missing = Uuid::now_v7();

        assert!(matches!(
            add_comment(pool, missing, Uuid::now_v7(), "Hello").await,
            Err(TicketError::NotFound)
        ));
        assert!(matches!(
            change_state(pool, missing, TicketState::Resolved).await,
            Err(TicketError::NotFound)
        ));
        assert_eq!(ticket_place(pool, missing).await.unwrap(), None);
    }
}
