use std::collections::HashMap;

use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{
    Anchor, AssignedTicket, Comment, Member, NewTicket, Patch, Ticket, TicketChange, TicketState,
};
use sqlx::{FromRow as _, PgPool, Row as _};
use uuid::Uuid;

use crate::references;

const MAX_TEXT_CHARACTERS: usize = 10_000;
const MAX_QUOTE_CHARACTERS: usize = 2000;
const MAX_CURSOR_BYTES: usize = 256;
const TICKET_COLUMNS: &str = "tickets.id, tickets.document_id, tickets.anchor_start, \
                              tickets.anchor_end, tickets.quote, tickets.state, \
                              tickets.created_by, tickets.created_at, tickets.updated_at, \
                              tickets.assignee_id, assignee.name, tickets.number";
const TICKET_FROM: &str = "FROM tickets \
                           LEFT JOIN users assignee ON assignee.id = tickets.assignee_id";

#[derive(Debug, thiserror::Error)]
pub enum TicketError {
    #[error("a comment must have 1 to 10,000 characters")]
    InvalidText,
    #[error(
        "an anchor must have two cursors of 1 to 256 bytes and a quote of 2000 characters or fewer"
    )]
    InvalidAnchor,
    #[error("the assignee must be a member of the organization")]
    AssigneeNotMember,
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
    Option<Uuid>,
    Option<String>,
    i64,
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

fn ticket(row: TicketRow, comments: Vec<Comment>) -> Ticket {
    let (
        id,
        document_id,
        start,
        end,
        quote,
        state,
        created_by,
        created,
        updated,
        assignee,
        name,
        number,
    ) = row;
    Ticket {
        id,
        document_id,
        anchor: Anchor { start, end, quote },
        state: TicketState::parse(&state).unwrap_or(TicketState::Open),
        created_by,
        created_at: created.to_jiff(),
        updated_at: updated.to_jiff(),
        comments,
        assignee: assignee.map(|id| Member {
            id,
            name: name.unwrap_or_default(),
        }),
        number,
    }
}

fn comment((_, id, author_id, author_name, text, created): CommentRow) -> Comment {
    Comment {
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
    let number = references::allocate_for_document(&mut transaction, document_id)
        .await?
        .ok_or(TicketError::NotFound)?;
    sqlx::query(
        "INSERT INTO tickets (id, document_id, anchor_start, anchor_end, quote, state, \
         created_by, number) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(document_id)
    .bind(&new.anchor.start)
    .bind(&new.anchor.end)
    .bind(&new.anchor.quote)
    .bind(TicketState::Open.as_str())
    .bind(author_id)
    .bind(number)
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
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ticket_comments (id, ticket_id, author_id, text) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(ticket_id)
    .bind(author_id)
    .bind(text)
    .execute(&mut **transaction)
    .await?;
    references::record(transaction, id, text).await?;
    Ok(())
}

pub async fn ticket_by_number(
    pool: &PgPool,
    organization_id: Uuid,
    number: i64,
) -> Result<Option<(Ticket, Uuid, String)>, TicketError> {
    let found: Option<(Uuid, Uuid, String)> = sqlx::query_as(
        "SELECT tickets.id, documents.project_id, documents.path FROM tickets \
         JOIN documents ON documents.id = tickets.document_id \
         JOIN projects ON projects.id = documents.project_id \
         WHERE projects.organization_id = $1 AND tickets.number = $2",
    )
    .bind(organization_id)
    .bind(number)
    .fetch_optional(pool)
    .await?;
    let Some((id, project, path)) = found else {
        return Ok(None);
    };
    Ok(find(pool, id).await?.map(|ticket| (ticket, project, path)))
}

pub async fn find(pool: &PgPool, ticket_id: Uuid) -> Result<Option<Ticket>, TicketError> {
    let row: Option<TicketRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {TICKET_COLUMNS} {TICKET_FROM} WHERE tickets.id = $1"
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

pub async fn open_tickets(pool: &PgPool, project_id: Uuid) -> Result<Vec<Ticket>, TicketError> {
    let rows: Vec<TicketRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {TICKET_COLUMNS} {TICKET_FROM} JOIN documents ON documents.id = tickets.document_id \
         WHERE documents.project_id = $1 AND documents.deleted_at IS NULL \
         AND tickets.state = $2 ORDER BY documents.path, tickets.number, tickets.id"
    )))
    .bind(project_id)
    .bind(TicketState::Open.as_str())
    .fetch_all(pool)
    .await?;
    with_their_comments(pool, rows).await
}

/// The open tickets for a person, in all projects of the organizations of this person.
pub async fn assigned_tickets(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<AssignedTicket>, TicketError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {TICKET_COLUMNS}, organizations.id, organizations.name, projects.id, \
         projects.name, documents.path {TICKET_FROM} \
         JOIN documents ON documents.id = tickets.document_id \
         JOIN projects ON projects.id = documents.project_id \
         JOIN organizations ON organizations.id = projects.organization_id \
         JOIN memberships ON memberships.organization_id = organizations.id \
         AND memberships.user_id = tickets.assignee_id \
         WHERE tickets.assignee_id = $1 AND documents.deleted_at IS NULL AND tickets.state = $2 \
         AND projects.state = 'active' \
         ORDER BY projects.name, documents.path, tickets.number, tickets.id"
    )))
    .bind(user_id)
    .bind(TicketState::Open.as_str())
    .fetch_all(pool)
    .await?;
    let tickets = rows
        .iter()
        .map(TicketRow::from_row)
        .collect::<Result<Vec<_>, _>>()?;
    rows.iter()
        .zip(with_their_comments(pool, tickets).await?)
        .map(|(row, ticket)| {
            Ok(AssignedTicket {
                organization_id: row.try_get(12)?,
                organization_name: row.try_get(13)?,
                project_id: row.try_get(14)?,
                project_name: row.try_get(15)?,
                path: row.try_get(16)?,
                ticket,
            })
        })
        .collect()
}

async fn with_their_comments(
    pool: &PgPool,
    rows: Vec<TicketRow>,
) -> Result<Vec<Ticket>, TicketError> {
    let ids: Vec<Uuid> = rows.iter().map(|row| row.0).collect();
    let comments: Vec<CommentRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{COMMENT_SELECT} WHERE ticket_comments.ticket_id = ANY($1) \
         ORDER BY ticket_comments.created_at, ticket_comments.id"
    )))
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    Ok(with_comments(rows, comments))
}

fn with_comments(rows: Vec<TicketRow>, comments: Vec<CommentRow>) -> Vec<Ticket> {
    let mut grouped: HashMap<Uuid, Vec<Comment>> = HashMap::new();
    for row in comments {
        grouped.entry(row.0).or_default().push(comment(row));
    }
    rows.into_iter()
        .map(|row| {
            let comments = grouped.remove(&row.0).unwrap_or_default();
            ticket(row, comments)
        })
        .collect()
}

pub async fn tickets(pool: &PgPool, document_id: Uuid) -> Result<Vec<Ticket>, TicketError> {
    let rows: Vec<TicketRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {TICKET_COLUMNS} {TICKET_FROM} WHERE tickets.document_id = $1 ORDER BY tickets.created_at, tickets.id"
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
    Ok(with_comments(rows, comments))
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub ticket: Ticket,
    pub previous_assignee: Option<Uuid>,
}

pub async fn change_ticket(
    pool: &PgPool,
    ticket_id: Uuid,
    organization_id: Uuid,
    change: &TicketChange,
) -> Result<Changed, TicketError> {
    if let Patch::Set(assignee) = change.assignee_id {
        let member: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM memberships \
             WHERE organization_id = $1 AND user_id = $2)",
        )
        .bind(organization_id)
        .bind(assignee)
        .fetch_one(pool)
        .await?;
        if !member {
            return Err(TicketError::AssigneeNotMember);
        }
    }
    let (assign, assignee) = match change.assignee_id {
        Patch::Keep => (false, None),
        Patch::Clear => (true, None),
        Patch::Set(id) => (true, Some(id)),
    };
    let previous: Option<(Option<Uuid>,)> = sqlx::query_as(
        "WITH old AS (SELECT assignee_id FROM tickets WHERE id = $1 FOR UPDATE) \
         UPDATE tickets SET state = COALESCE($2, tickets.state), \
         assignee_id = CASE WHEN $3 THEN $4 ELSE tickets.assignee_id END, \
         updated_at = now() FROM old WHERE tickets.id = $1 RETURNING old.assignee_id",
    )
    .bind(ticket_id)
    .bind(change.state.map(TicketState::as_str))
    .bind(assign)
    .bind(assignee)
    .fetch_optional(pool)
    .await?;
    let Some((previous_assignee,)) = previous else {
        return Err(TicketError::NotFound);
    };
    let ticket = find(pool, ticket_id).await?.ok_or(TicketError::NotFound)?;
    Ok(Changed {
        ticket,
        previous_assignee,
    })
}

pub(crate) fn mentioned(text: &str, members: &[Member]) -> Vec<Uuid> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices('@') {
        let before = text[..at].chars().next_back();
        if before.is_some_and(char::is_alphanumeric) {
            continue;
        }
        let rest = &text[at + 1..];
        let best = members
            .iter()
            .filter_map(|member| Some((mention_length(rest, &member.name)?, member.id)))
            .max_by_key(|(length, _)| *length);
        if let Some((_, id)) = best
            && !found.contains(&id)
        {
            found.push(id);
        }
    }
    found
}

fn mention_length(rest: &str, name: &str) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    let mut chars = rest.char_indices();
    for wanted in name.chars() {
        let (_, got) = chars.next()?;
        if !got.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
    }
    let end = chars.next().map_or(
        rest.len(),
        |(index, next)| {
            if next.is_alphanumeric() { 0 } else { index }
        },
    );
    (end > 0).then_some(end)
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

    fn resolve() -> TicketChange {
        TicketChange {
            state: Some(TicketState::Resolved),
            ..TicketChange::default()
        }
    }

    fn assign(assignee: Patch<Uuid>) -> TicketChange {
        TicketChange {
            assignee_id: assignee,
            ..TicketChange::default()
        }
    }

    fn people() -> Vec<Member> {
        [(1, "Bob"), (2, "Bob Lee"), (3, "Zoë"), (4, "")]
            .into_iter()
            .map(|(id, name)| Member {
                id: Uuid::from_u128(id),
                name: name.to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_mention_is_the_longest_member_name_after_an_at_sign() {
        let ids = |text: &str| -> Vec<u128> {
            mentioned(text, &people())
                .into_iter()
                .map(|id| id.as_u128())
                .collect()
        };

        assert_eq!(ids("@Bob, which number?"), [1]);
        assert_eq!(ids("@bob lee and @ZOË: please check."), [2, 3]);
        assert_eq!(ids("@Bob again, @Bob."), [1]);
        assert_eq!(
            ids("@Bobby, ann@bob.example, and @ alone"),
            Vec::<u128>::new()
        );
        assert_eq!(ids("(@Zoë)"), [3]);
        assert_eq!(ids("@"), Vec::<u128>::new());
    }

    #[tokio::test]
    async fn a_ticket_has_an_assignee_from_the_organization() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", "Ann").await;
        let bob = member(pool, press.id, "bob@example.com", "Bob").await;
        let outsider = create_user(pool, "eve@example.com", "Eve", "correct horse battery")
            .await
            .unwrap();
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let main = create_document(pool, notes.id, ann.id, "main.typ")
            .await
            .unwrap();
        let created = create_ticket(pool, main.id, ann.id, &new_ticket("Which?"))
            .await
            .unwrap();

        let given = change_ticket(pool, created.id, press.id, &assign(Patch::Set(bob.id)))
            .await
            .unwrap();
        let resolved = change_ticket(pool, created.id, press.id, &resolve())
            .await
            .unwrap();
        let cleared = change_ticket(pool, created.id, press.id, &assign(Patch::Clear))
            .await
            .unwrap();
        let refused =
            change_ticket(pool, created.id, press.id, &assign(Patch::Set(outsider.id))).await;

        assert_eq!(created.assignee, None);
        assert_eq!(given.previous_assignee, None);
        assert_eq!(
            given.ticket.assignee,
            Some(Member {
                id: bob.id,
                name: "Bob".to_owned()
            })
        );
        assert_eq!(resolved.previous_assignee, Some(bob.id));
        assert_eq!(
            resolved.ticket.assignee.map(|person| person.id),
            Some(bob.id)
        );
        assert_eq!(resolved.ticket.state, TicketState::Resolved);
        assert_eq!(cleared.ticket.assignee, None);
        assert_eq!(cleared.ticket.state, TicketState::Resolved);
        assert!(matches!(refused, Err(TicketError::AssigneeNotMember)));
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
        let resolved = change_ticket(pool, created.id, press.id, &resolve())
            .await
            .unwrap()
            .ticket;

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
            change_ticket(pool, missing, Uuid::now_v7(), &resolve()).await,
            Err(TicketError::NotFound)
        ));
        assert_eq!(ticket_place(pool, missing).await.unwrap(), None);
    }
}
