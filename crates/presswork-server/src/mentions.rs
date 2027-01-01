//! The places that name a number such as `#12`: the pages of the wiki, the tasks, the tickets,
//! and the messages in the chat (D526).

use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{Mention, MentionPlace, numbers_in};
use sqlx::{FromRow, PgConnection, PgPool};
use uuid::Uuid;

use crate::notifications::excerpt;
use crate::references::numbers;

/// The most places of each kind.
const MOST: i64 = 50;

/// A text that can name a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Text {
    Page,
    Task,
    TaskComment,
    TicketComment,
    Message,
}

impl Text {
    fn table(self) -> (&'static str, &'static str) {
        match self {
            Self::Page => ("page_mentions", "page_id"),
            Self::Task => ("task_mentions", "task_id"),
            Self::TaskComment => ("task_comment_mentions", "comment_id"),
            Self::TicketComment => ("ticket_mentions", "comment_id"),
            Self::Message => ("message_mentions", "message_id"),
        }
    }
}

/// Keeps the numbers in a new text.
pub(crate) async fn record(
    connection: &mut PgConnection,
    text: Text,
    id: Uuid,
    words: &str,
) -> Result<(), sqlx::Error> {
    let found = numbers(words);
    if found.is_empty() {
        return Ok(());
    }
    let (table, column) = text.table();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO {table} ({column}, number) SELECT $1, unnest($2::bigint[])"
    )))
    .bind(id)
    .bind(found)
    .execute(connection)
    .await?;
    Ok(())
}

/// Keeps the numbers in a text that changed.
pub(crate) async fn replace(
    connection: &mut PgConnection,
    text: Text,
    id: Uuid,
    words: &str,
) -> Result<(), sqlx::Error> {
    let (table, column) = text.table();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM {table} WHERE {column} = $1"
    )))
    .bind(id)
    .execute(&mut *connection)
    .await?;
    record(connection, text, id, words).await
}

/// The number that a person looks at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Wanted {
    pub(crate) organization: Uuid,
    pub(crate) number: i64,
    pub(crate) reader: Uuid,
}

#[derive(FromRow)]
struct PageRow {
    id: Uuid,
    title: String,
    words: String,
    at: SqlTimestamp,
}

/// The pages that name the number. The caller checks that the person reads the wiki.
pub(crate) async fn in_pages(pool: &PgPool, wanted: Wanted) -> Result<Vec<Mention>, sqlx::Error> {
    let rows: Vec<PageRow> = sqlx::query_as(
        "SELECT wiki_pages.id, wiki_pages.title, wiki_pages.words, \
         COALESCE((SELECT max(created_at) FROM document_updates \
          WHERE document_id = documents.id), documents.created_at) AS at \
         FROM page_mentions JOIN wiki_pages ON wiki_pages.id = page_mentions.page_id \
         JOIN documents ON documents.id = wiki_pages.id \
         WHERE documents.organization_id = $1 AND documents.deleted_at IS NULL \
         AND page_mentions.number = $2 AND wiki_pages.number <> $2 \
         ORDER BY lower(wiki_pages.title), wiki_pages.id LIMIT $3",
    )
    .bind(wanted.organization)
    .bind(wanted.number)
    .bind(MOST)
    .fetch_all(pool)
    .await?;
    let mention = |row: PageRow| Mention {
        excerpt: line_with(&row.words, wanted.number),
        place: MentionPlace::Page {
            page: row.id,
            title: row.title,
        },
        author_name: None,
        at: row.at.to_jiff(),
    };
    Ok(rows.into_iter().map(mention).collect())
}

/// The tasks, the tickets, and the messages that name the number. The newest ones come first.
pub(crate) async fn elsewhere(pool: &PgPool, wanted: Wanted) -> Result<Vec<Mention>, sqlx::Error> {
    let mut found = in_tasks(pool, wanted).await?;
    found.extend(in_tickets(pool, wanted).await?);
    found.extend(in_messages(pool, wanted).await?);
    Ok(found)
}

#[derive(FromRow)]
struct NumberedRow {
    number: i64,
    name: String,
    project_name: String,
    author_name: Option<String>,
    words: String,
    at: SqlTimestamp,
}

/// Each task comes one time, with the newest text that names the number.
async fn in_tasks(pool: &PgPool, wanted: Wanted) -> Result<Vec<Mention>, sqlx::Error> {
    let rows: Vec<NumberedRow> = sqlx::query_as(
        "SELECT * FROM (SELECT DISTINCT ON (tasks.id) tasks.number, tasks.title AS name, \
          projects.name AS project_name, users.name AS author_name, texts.words, texts.at \
          FROM (SELECT tasks.id AS task_id, tasks.created_by AS author_id, \
                tasks.description AS words, tasks.created_at AS at \
                FROM task_mentions JOIN tasks ON tasks.id = task_mentions.task_id \
                WHERE task_mentions.number = $2 \
                UNION ALL SELECT task_comments.task_id, task_comments.author_id, \
                task_comments.text, task_comments.created_at \
                FROM task_comment_mentions \
                JOIN task_comments ON task_comments.id = task_comment_mentions.comment_id \
                WHERE task_comment_mentions.number = $2) texts \
          JOIN tasks ON tasks.id = texts.task_id \
          JOIN projects ON projects.id = tasks.project_id \
          JOIN project_access ON project_access.project_id = projects.id \
          LEFT JOIN users ON users.id = texts.author_id \
          WHERE projects.organization_id = $1 AND project_access.user_id = $3 \
          AND tasks.number <> $2 ORDER BY tasks.id, texts.at DESC) found \
         ORDER BY at DESC, number LIMIT $4",
    )
    .bind(wanted.organization)
    .bind(wanted.number)
    .bind(wanted.reader)
    .bind(MOST)
    .fetch_all(pool)
    .await?;
    let place = |number, title, project_name| MentionPlace::Task {
        number,
        title,
        project_name,
    };
    Ok(numbered(rows, wanted.number, place))
}

/// Each ticket comes one time, with the newest comment that names the number.
async fn in_tickets(pool: &PgPool, wanted: Wanted) -> Result<Vec<Mention>, sqlx::Error> {
    let rows: Vec<NumberedRow> = sqlx::query_as(
        "SELECT * FROM (SELECT DISTINCT ON (tickets.id) tickets.number, tickets.quote AS name, \
          projects.name AS project_name, users.name AS author_name, \
          ticket_comments.text AS words, ticket_comments.created_at AS at \
          FROM ticket_mentions \
          JOIN ticket_comments ON ticket_comments.id = ticket_mentions.comment_id \
          JOIN tickets ON tickets.id = ticket_comments.ticket_id \
          JOIN documents ON documents.id = tickets.document_id \
          JOIN projects ON projects.id = documents.project_id \
          JOIN project_access ON project_access.project_id = projects.id \
          LEFT JOIN users ON users.id = ticket_comments.author_id \
          WHERE projects.organization_id = $1 AND ticket_mentions.number = $2 \
          AND project_access.user_id = $3 AND tickets.number <> $2 \
          ORDER BY tickets.id, ticket_comments.created_at DESC) found \
         ORDER BY at DESC, number LIMIT $4",
    )
    .bind(wanted.organization)
    .bind(wanted.number)
    .bind(wanted.reader)
    .bind(MOST)
    .fetch_all(pool)
    .await?;
    let place = |number, quote, project_name| MentionPlace::Ticket {
        number,
        quote,
        project_name,
    };
    Ok(numbered(rows, wanted.number, place))
}

fn numbered(
    rows: Vec<NumberedRow>,
    wanted: i64,
    place: impl Fn(i64, String, String) -> MentionPlace,
) -> Vec<Mention> {
    rows.into_iter()
        .map(|row| Mention {
            excerpt: line_with(&row.words, wanted),
            place: place(row.number, excerpt(&row.name), row.project_name),
            author_name: row.author_name,
            at: row.at.to_jiff(),
        })
        .collect()
}

#[derive(FromRow)]
struct MessageRow {
    id: Uuid,
    channel_id: Uuid,
    channel_name: String,
    reply_to: Option<Uuid>,
    author_name: Option<String>,
    text: String,
    created_at: SqlTimestamp,
}

/// A private channel and a direct conversation show only to their members.
async fn in_messages(pool: &PgPool, wanted: Wanted) -> Result<Vec<Mention>, sqlx::Error> {
    let rows: Vec<MessageRow> = sqlx::query_as(
        "SELECT chat_messages.id, chat_messages.channel_id, \
         CASE WHEN chat_channels.direct THEN '' ELSE chat_channels.name END AS channel_name, \
         chat_messages.reply_to, users.name AS author_name, chat_messages.text, \
         chat_messages.sent_at AS created_at \
         FROM message_mentions \
         JOIN chat_messages ON chat_messages.id = message_mentions.message_id \
         JOIN chat_channels ON chat_channels.id = chat_messages.channel_id \
         JOIN channel_access ON channel_access.channel_id = chat_channels.id \
         LEFT JOIN users ON users.id = chat_messages.author_id \
         WHERE chat_channels.organization_id = $1 AND message_mentions.number = $2 \
         AND channel_access.user_id = $3 \
         ORDER BY chat_messages.sent_at DESC, chat_messages.id LIMIT $4",
    )
    .bind(wanted.organization)
    .bind(wanted.number)
    .bind(wanted.reader)
    .bind(MOST)
    .fetch_all(pool)
    .await?;
    let mention = |row: MessageRow| Mention {
        excerpt: line_with(&row.text, wanted.number),
        place: MentionPlace::Message {
            channel: row.channel_id,
            channel_name: row.channel_name,
            message: row.id,
            thread: row.reply_to,
        },
        author_name: row.author_name,
        at: row.created_at.to_jiff(),
    };
    Ok(rows.into_iter().map(mention).collect())
}

/// The first line that names the number.
fn line_with(words: &str, wanted: i64) -> String {
    let line = words.lines().find(|line| {
        let mut numbers = numbers_in(line).into_iter();
        numbers.any(|(_, number)| number == wanted)
    });
    excerpt(line.unwrap_or(words).trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_excerpt_is_the_line_with_the_number() {
        let words = "= Paper\n\nAsk #121 first.\n  Then read #12.  \nAnd #12 again.";

        assert_eq!(line_with(words, 12), "Then read #12.");
        assert_eq!(line_with("No number", 12), "No number");
    }
}
