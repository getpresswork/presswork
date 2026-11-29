use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{Backlink, Reference, ReferenceTarget};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::notifications::excerpt;
use crate::tickets::{self, TicketError};
use crate::work;

const MAX_DIGITS: usize = 15;
const MAX_BACKLINKS: i64 = 100;

#[must_use]
pub fn numbers(text: &str) -> Vec<i64> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices('#') {
        let before = text[..at].chars().next_back();
        if before.is_some_and(|character| character.is_alphanumeric() || character == '#') {
            continue;
        }
        let rest = &text[at + 1..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        let after = rest[digits..].chars().next();
        if digits == 0 || digits > MAX_DIGITS || after.is_some_and(char::is_alphanumeric) {
            continue;
        }
        if let Ok(number) = rest[..digits].parse::<i64>()
            && number > 0
            && !found.contains(&number)
        {
            found.push(number);
        }
    }
    found
}

pub(crate) async fn allocate(
    transaction: &mut Transaction<'_, Postgres>,
    organization_id: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE organizations SET next_number = next_number + 1 WHERE id = $1 \
         RETURNING next_number - 1",
    )
    .bind(organization_id)
    .fetch_one(&mut **transaction)
    .await
}

pub(crate) async fn allocate_for_document(
    transaction: &mut Transaction<'_, Postgres>,
    document_id: Uuid,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE organizations SET next_number = next_number + 1 WHERE id = \
         (SELECT projects.organization_id FROM documents \
          JOIN projects ON projects.id = documents.project_id WHERE documents.id = $1) \
         RETURNING next_number - 1",
    )
    .bind(document_id)
    .fetch_optional(&mut **transaction)
    .await
}

pub(crate) async fn record(
    transaction: &mut Transaction<'_, Postgres>,
    comment_id: Uuid,
    text: &str,
) -> Result<(), sqlx::Error> {
    for number in numbers(text) {
        sqlx::query("INSERT INTO ticket_mentions (comment_id, number) VALUES ($1, $2)")
            .bind(comment_id)
            .bind(number)
            .execute(&mut **transaction)
            .await?;
    }
    Ok(())
}

type BacklinkRow = (Uuid, i64, Uuid, Uuid, String, String, String, SqlTimestamp);

pub async fn backlinks(
    pool: &PgPool,
    organization_id: Uuid,
    number: i64,
) -> Result<Vec<Backlink>, sqlx::Error> {
    let rows: Vec<BacklinkRow> = sqlx::query_as(
        "SELECT tickets.id, tickets.number, tickets.document_id, documents.project_id, \
         documents.path, COALESCE(users.name, ''), ticket_comments.text, \
         ticket_comments.created_at \
         FROM ticket_mentions \
         JOIN ticket_comments ON ticket_comments.id = ticket_mentions.comment_id \
         JOIN tickets ON tickets.id = ticket_comments.ticket_id \
         JOIN documents ON documents.id = tickets.document_id \
         JOIN projects ON projects.id = documents.project_id \
         LEFT JOIN users ON users.id = ticket_comments.author_id \
         WHERE projects.organization_id = $1 AND ticket_mentions.number = $2 \
         AND tickets.number <> $2 \
         ORDER BY ticket_comments.created_at, ticket_comments.id LIMIT $3",
    )
    .bind(organization_id)
    .bind(number)
    .bind(MAX_BACKLINKS)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(ticket_id, ticket_number, document_id, project_id, path, author, text, at)| {
                Backlink {
                    ticket_id,
                    ticket_number,
                    document_id,
                    project_id,
                    path,
                    author_name: author,
                    excerpt: excerpt(&text),
                    created_at: at.to_jiff(),
                }
            },
        )
        .collect())
}

pub async fn find(
    pool: &PgPool,
    organization_id: Uuid,
    number: i64,
) -> Result<Option<Reference>, TicketError> {
    let target = if let Some((ticket, project_id, path)) =
        tickets::ticket_by_number(pool, organization_id, number).await?
    {
        ReferenceTarget::Ticket {
            ticket: Box::new(ticket),
            project_id,
            path,
        }
    } else {
        let task = work::task_by_number(pool, organization_id, number)
            .await
            .map_err(|error| match error {
                work::WorkError::Database(error) => TicketError::Database(error),
                _ => TicketError::NotFound,
            })?;
        match task {
            Some(task) => ReferenceTarget::Task {
                task: Box::new(task),
            },
            None => return Ok(None),
        }
    };
    Ok(Some(Reference {
        number,
        target,
        backlinks: backlinks(pool, organization_id, number).await?,
    }))
}

#[cfg(test)]
mod tests {
    use presswork_api::{Anchor, NewTask, NewTicket, Role};

    use super::*;
    use crate::accounts::{User, create_user};
    use crate::documents::create_document;
    use crate::links::create_organization;
    use crate::testing::test_database;
    use crate::tickets::{add_comment, create_ticket};
    use crate::work::{create_project, create_task};

    #[test]
    fn a_number_follows_a_free_hash_sign() {
        assert_eq!(numbers("Wait for #12 and #7."), [12, 7]);
        assert_eq!(numbers("(#3) #3, #4"), [3, 4]);
        assert_eq!(numbers("#0 ##5 a#6 #7b #x # 8"), Vec::<i64>::new());
        assert_eq!(numbers(&format!("#{}", "9".repeat(16))), Vec::<i64>::new());
        assert_eq!(numbers("Siehe #12."), [12]);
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

    fn new_ticket(text: &str) -> NewTicket {
        NewTicket {
            anchor: Anchor {
                start: vec![1],
                end: vec![2],
                quote: "four".to_owned(),
            },
            text: text.to_owned(),
        }
    }

    #[tokio::test]
    async fn tasks_and_tickets_share_one_sequence_in_each_organization() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let other = create_organization(pool, "Other Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", "Ann").await;
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let elsewhere = create_project(pool, other.id, "Elsewhere").await.unwrap();
        let main = create_document(pool, notes.id, ann.id, "chapters/one.typ")
            .await
            .unwrap();
        let task = |title: &str| NewTask {
            title: title.to_owned(),
            ..NewTask::default()
        };

        let cover = create_task(pool, notes.id, ann.id, &task("Proof the cover"))
            .await
            .unwrap();
        let query = create_ticket(pool, main.id, ann.id, &new_ticket("Which number?"))
            .await
            .unwrap();
        let foreign = create_task(pool, elsewhere.id, ann.id, &task("Other"))
            .await
            .unwrap();
        let answer = create_ticket(pool, main.id, ann.id, &new_ticket("Wait for #1."))
            .await
            .unwrap();
        add_comment(pool, answer.id, ann.id, "#1 and #2 again.")
            .await
            .unwrap();

        assert_eq!((cover.number, query.number, answer.number), (1, 2, 3));
        assert_eq!(foreign.number, 1);
        let Some(Reference {
            target: ReferenceTarget::Task { task },
            backlinks,
            ..
        }) = find(pool, press.id, 1).await.unwrap()
        else {
            panic!("#1 is the task");
        };
        assert_eq!(task.title, "Proof the cover");
        let mentions: Vec<(i64, &str)> = backlinks
            .iter()
            .map(|link| (link.ticket_number, link.excerpt.as_str()))
            .collect();
        assert_eq!(mentions, [(3, "Wait for #1."), (3, "#1 and #2 again.")]);
        assert_eq!(backlinks[0].path, "chapters/one.typ");
        assert_eq!(backlinks[0].author_name, "Ann");
        let Some(Reference {
            target: ReferenceTarget::Ticket { ticket, path, .. },
            backlinks,
            ..
        }) = find(pool, press.id, 2).await.unwrap()
        else {
            panic!("#2 is the ticket");
        };
        assert_eq!(ticket.id, query.id);
        assert_eq!(path, "chapters/one.typ");
        assert_eq!(backlinks.len(), 1);
        assert_eq!(find(pool, press.id, 9).await.unwrap(), None);
        assert_eq!(
            find(pool, other.id, 1)
                .await
                .unwrap()
                .map(|found| found.number),
            Some(1)
        );
    }
}
