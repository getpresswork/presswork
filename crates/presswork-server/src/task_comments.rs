use jiff_sqlx::Timestamp as SqlTimestamp;
use presswork_api::Comment;
use sqlx::PgPool;
use uuid::Uuid;

use crate::mentions::{self, Text};
use crate::tickets::{TicketError, parse_text};

const COMMENT_SELECT: &str = "SELECT task_comments.id, task_comments.author_id, \
                              COALESCE(users.name, ''), task_comments.text, \
                              task_comments.created_at FROM task_comments \
                              LEFT JOIN users ON users.id = task_comments.author_id";

type CommentRow = (Uuid, Option<Uuid>, String, String, SqlTimestamp);

fn comment((id, author_id, author_name, text, created): CommentRow) -> Comment {
    Comment {
        id,
        author_id,
        author_name,
        text,
        created_at: created.to_jiff(),
    }
}

pub async fn comments(pool: &PgPool, task_id: Uuid) -> Result<Vec<Comment>, TicketError> {
    let rows: Vec<CommentRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{COMMENT_SELECT} WHERE task_comments.task_id = $1 \
         ORDER BY task_comments.created_at, task_comments.id"
    )))
    .bind(task_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(comment).collect())
}

pub async fn add(
    pool: &PgPool,
    task_id: Uuid,
    author_id: Uuid,
    text: &str,
) -> Result<Comment, TicketError> {
    let text = parse_text(text)?;
    let id = Uuid::now_v7();
    let mut transaction = pool.begin().await?;
    let changed = sqlx::query("UPDATE tasks SET updated_at = now() WHERE id = $1")
        .bind(task_id)
        .execute(&mut *transaction)
        .await?;
    if changed.rows_affected() == 0 {
        return Err(TicketError::NotFound);
    }
    sqlx::query("INSERT INTO task_comments (id, task_id, author_id, text) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(task_id)
        .bind(author_id)
        .bind(text)
        .execute(&mut *transaction)
        .await?;
    mentions::record(&mut transaction, Text::TaskComment, id, text).await?;
    let row: CommentRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{COMMENT_SELECT} WHERE task_comments.id = $1"
    )))
    .bind(id)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(comment(row))
}

pub async fn participants(pool: &PgPool, task_id: Uuid) -> Result<Vec<Uuid>, TicketError> {
    let people: Vec<Option<Uuid>> = sqlx::query_scalar(
        "SELECT created_by FROM tasks WHERE id = $1 \
         UNION SELECT assignee_id FROM tasks WHERE id = $1 \
         UNION SELECT author_id FROM task_comments WHERE task_id = $1",
    )
    .bind(task_id)
    .fetch_all(pool)
    .await?;
    Ok(people.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use presswork_api::{NewTask, Role};

    use super::*;
    use crate::accounts::{User, create_user};
    use crate::links::create_organization;
    use crate::testing::test_database;
    use crate::work::{create_project, create_task, delete_task, tasks};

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

    #[tokio::test]
    async fn the_comments_of_a_task_stay_in_order_and_go_away_with_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", "Ann").await;
        let bob = member(pool, press.id, "bob@example.com", "Bob").await;
        let cleo = member(pool, press.id, "cleo@example.com", "Cleo").await;
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let new = |title: &str, assignee: Option<Uuid>| NewTask {
            title: title.to_owned(),
            assignee_id: assignee,
            ..NewTask::default()
        };
        let cover = create_task(
            pool,
            notes.id,
            ann.id,
            &new("Proof the cover", Some(bob.id)),
        )
        .await
        .unwrap();
        let other = create_task(pool, notes.id, ann.id, &new("Order the paper", None))
            .await
            .unwrap();

        add(pool, cover.id, bob.id, "Which width?").await.unwrap();
        add(pool, cover.id, cleo.id, " Nine. ").await.unwrap();

        let found = comments(pool, cover.id).await.unwrap();
        let summary: Vec<(&str, &str)> = found
            .iter()
            .map(|comment| (comment.author_name.as_str(), comment.text.as_str()))
            .collect();
        assert_eq!(summary, [("Bob", "Which width?"), ("Cleo", "Nine.")]);
        assert_eq!(comments(pool, other.id).await.unwrap(), []);
        let counts: Vec<i64> = tasks(pool, notes.id)
            .await
            .unwrap()
            .iter()
            .map(|task| task.comment_count)
            .collect();
        assert_eq!(counts, [2, 0]);
        let people: HashSet<Uuid> = participants(pool, cover.id)
            .await
            .unwrap()
            .into_iter()
            .collect();
        assert_eq!(people, HashSet::from([ann.id, bob.id, cleo.id]));
        assert_eq!(participants(pool, other.id).await.unwrap(), [ann.id]);

        delete_task(pool, cover.id).await.unwrap();

        assert_eq!(comments(pool, cover.id).await.unwrap(), []);
        assert!(matches!(
            add(pool, cover.id, ann.id, "Late").await,
            Err(TicketError::NotFound)
        ));
    }
}
