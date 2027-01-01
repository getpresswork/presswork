use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::{Backlink, Reference, ReferenceTarget, numbers_in};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::mentions::{self, Wanted};
use crate::notifications::excerpt;
use crate::tickets::{self, TicketError};
use crate::{wiki, wiki_words, work};

const MAX_BACKLINKS: i64 = 100;

#[must_use]
pub fn numbers(text: &str) -> Vec<i64> {
    let mut found = Vec::new();
    for (_, number) in numbers_in(text) {
        if !found.contains(&number) {
            found.push(number);
        }
    }
    found
}

pub(crate) async fn allocate(
    connection: &mut PgConnection,
    organization_id: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "UPDATE organizations SET next_number = next_number + 1 WHERE id = $1 \
         RETURNING next_number - 1",
    )
    .bind(organization_id)
    .fetch_one(connection)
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

type BacklinkRow = (Uuid, i64, Uuid, Uuid, String, String, String, SqlTimestamp);

pub async fn backlinks(
    pool: &PgPool,
    organization_id: Uuid,
    number: i64,
    user_id: Uuid,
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
         JOIN project_access ON project_access.project_id = projects.id \
         LEFT JOIN users ON users.id = ticket_comments.author_id \
         WHERE projects.organization_id = $1 AND ticket_mentions.number = $2 \
         AND tickets.number <> $2 AND project_access.user_id = $4 \
         ORDER BY ticket_comments.created_at, ticket_comments.id LIMIT $3",
    )
    .bind(organization_id)
    .bind(number)
    .bind(MAX_BACKLINKS)
    .bind(user_id)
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

/// The ticket or the task with this number, if the person sees its project, or the page. Without
/// `pages`, the answer is the same as for an organization without a wiki.
pub async fn find(
    pool: &PgPool,
    organization_id: Uuid,
    number: i64,
    user_id: Uuid,
    pages: bool,
) -> Result<Option<Reference>, TicketError> {
    let wanted = Wanted {
        organization: organization_id,
        number,
        reader: user_id,
    };
    if pages {
        wiki_words::refresh(pool, organization_id).await?;
        if let Some((page, title)) = wiki::page_by_number(pool, organization_id, number).await? {
            let mut mentions = mentions::in_pages(pool, wanted).await?;
            mentions.extend(mentions::elsewhere(pool, wanted).await?);
            return Ok(Some(Reference {
                number,
                target: ReferenceTarget::Page { page, title },
                backlinks: Vec::new(),
                mentions,
            }));
        }
    }
    let target = if let Some((ticket, project_id, path)) =
        tickets::ticket_by_number(pool, organization_id, number, user_id).await?
    {
        ReferenceTarget::Ticket {
            ticket: Box::new(ticket),
            project_id,
            path,
        }
    } else {
        let task = work::task_by_number(pool, organization_id, number, user_id)
            .await
            .map_err(|error| match error {
                work::WorkError::Database(error) => TicketError::Database(error),
                _ => TicketError::NotFound,
            })?;
        match task {
            Some(task) => ReferenceTarget::Task {
                project_name: sqlx::query_scalar("SELECT name FROM projects WHERE id = $1")
                    .bind(task.project_id)
                    .fetch_one(pool)
                    .await?,
                task: Box::new(task),
            },
            None => return Ok(None),
        }
    };
    Ok(Some(Reference {
        number,
        target,
        backlinks: backlinks(pool, organization_id, number, user_id).await?,
        mentions: if pages {
            mentions::in_pages(pool, wanted).await?
        } else {
            Vec::new()
        },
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
        let bob = member(pool, other.id, "bob@example.com", "Bob").await;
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
            target: ReferenceTarget::Task { task, project_name },
            backlinks,
            ..
        }) = find(pool, press.id, 1, ann.id, false).await.unwrap()
        else {
            panic!("#1 is the task");
        };
        assert_eq!(task.title, "Proof the cover");
        assert_eq!(project_name, "Field Notes");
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
        }) = find(pool, press.id, 2, ann.id, false).await.unwrap()
        else {
            panic!("#2 is the ticket");
        };
        assert_eq!(ticket.id, query.id);
        assert_eq!(path, "chapters/one.typ");
        assert_eq!(backlinks.len(), 1);
        assert_eq!(find(pool, press.id, 9, ann.id, false).await.unwrap(), None);
        assert_eq!(
            find(pool, other.id, 1, bob.id, false)
                .await
                .unwrap()
                .map(|found| found.number),
            Some(1)
        );
    }
}
