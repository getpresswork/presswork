//! How each book of a person stands, for the Home page of the app.

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use jiff::civil::Date;
use jiff_sqlx::ToSqlx as _;
use presswork_api::{BookStatus, NextTask, Stage, TaskState, TicketState};
use serde::Deserialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::http::{Caller, HttpError};
use crate::routes::AppState;
use crate::work::WorkError;

pub(crate) fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/book-status", get(list_book_status))
}

#[derive(Debug, Deserialize)]
pub(crate) struct Day {
    today: Date,
}

#[utoipa::path(
    get,
    path = "/api/v1/book-status",
    tag = "projects",
    security(("bearer" = [])),
    params(
        ("today" = String, Query, description = "The date at the place of the user, for example 2026-12-30. A task with an earlier due date is late.")
    ),
    responses(
        (status = 200, description = "The status of each project that the user can open. The project with the newest change is first.", body = [BookStatus])
    )
)]
pub(crate) async fn list_book_status(
    State(state): State<AppState>,
    Caller(signed): Caller,
    Query(day): Query<Day>,
) -> Result<Json<Vec<BookStatus>>, HttpError> {
    let books = of_user(&state.database, signed.user_id, day.today).await?;
    Ok(Json(books))
}

async fn of_user(pool: &PgPool, user: Uuid, today: Date) -> Result<Vec<BookStatus>, WorkError> {
    let rows = sqlx::query(
        "SELECT projects.id, project_stages.stage, project_stages.due_date AS stage_due_date, \
         counts.tasks, counts.tasks_done, counts.tasks_late, \
         next.id AS next_id, next.title AS next_title, next.due_date AS next_due_date, \
         (SELECT count(*) FROM tickets JOIN documents ON documents.id = tickets.document_id \
          WHERE documents.project_id = projects.id AND documents.deleted_at IS NULL \
          AND tickets.state = $4) AS open_tickets, \
         change.created_at AS changed_at, change.name AS changed_by \
         FROM projects \
         JOIN memberships ON memberships.organization_id = projects.organization_id \
         AND memberships.user_id = $1 \
         LEFT JOIN project_stages ON project_stages.project_id = projects.id \
         CROSS JOIN LATERAL (SELECT count(*) AS tasks, \
          count(*) FILTER (WHERE tasks.state = $3) AS tasks_done, \
          count(*) FILTER (WHERE tasks.state <> $3 AND tasks.due_date < $2) AS tasks_late \
          FROM tasks WHERE tasks.project_id = projects.id) AS counts \
         LEFT JOIN LATERAL (SELECT tasks.id, tasks.title, tasks.due_date FROM tasks \
          WHERE tasks.project_id = projects.id AND tasks.state <> $3 \
          AND tasks.due_date IS NOT NULL ORDER BY tasks.due_date, tasks.number LIMIT 1) AS next \
          ON true \
         LEFT JOIN LATERAL (SELECT last.created_at, users.name FROM documents \
          CROSS JOIN LATERAL (SELECT created_at, author_id FROM document_updates \
           WHERE document_id = documents.id ORDER BY sequence DESC LIMIT 1) AS last \
          LEFT JOIN users ON users.id = last.author_id \
          WHERE documents.project_id = projects.id AND documents.deleted_at IS NULL \
          ORDER BY last.created_at DESC LIMIT 1) AS change ON true \
         WHERE projects.state = 'active' AND projects.package IS NULL \
         ORDER BY change.created_at DESC NULLS LAST, projects.name, projects.id",
    )
    .bind(user)
    .bind(today.to_sqlx())
    .bind(TaskState::Done.as_str())
    .bind(TicketState::Open.as_str())
    .fetch_all(pool)
    .await?;
    rows.iter().map(book).collect()
}

fn book(row: &sqlx::postgres::PgRow) -> Result<BookStatus, WorkError> {
    let stage: Option<&str> = row.try_get("stage")?;
    let date = |name| -> Result<Option<Date>, sqlx::Error> {
        let date: Option<jiff_sqlx::Date> = row.try_get(name)?;
        Ok(date.map(jiff_sqlx::Date::to_jiff))
    };
    let next: (Option<Uuid>, Option<String>) =
        (row.try_get("next_id")?, row.try_get("next_title")?);
    let next_task = match (next, date("next_due_date")?) {
        ((Some(id), Some(title)), Some(due_date)) => Some(NextTask {
            id,
            title,
            due_date,
        }),
        _ => None,
    };
    let changed_at: Option<jiff_sqlx::Timestamp> = row.try_get("changed_at")?;
    Ok(BookStatus {
        project_id: row.try_get("id")?,
        stage: stage.and_then(Stage::parse).unwrap_or_default(),
        stage_due_date: date("stage_due_date")?,
        tasks: row.try_get("tasks")?,
        tasks_done: row.try_get("tasks_done")?,
        tasks_late: row.try_get("tasks_late")?,
        next_task,
        open_tickets: row.try_get("open_tickets")?,
        changed_at: changed_at.map(jiff_sqlx::Timestamp::to_jiff),
        changed_by: row.try_get("changed_by")?,
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use presswork_api::{Anchor, NewTask, NewTicket, Role, StageChange, TaskChange};

    use super::*;
    use crate::accounts::create_user;
    use crate::documents::{append_update, create_document};
    use crate::links::create_organization;
    use crate::testing::test_database;
    use crate::tickets::create_ticket;
    use crate::work::{create_project, create_task, set_stage, update_task};

    const TODAY: Date = date(2026, 12, 30);

    async fn member(pool: &PgPool, organization: Uuid, name: &str) -> Uuid {
        let email = format!("{name}@example.com");
        let user = create_user(pool, &email, name, "correct horse battery")
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, $3)")
            .bind(organization)
            .bind(user.id)
            .bind(Role::Member.as_str())
            .execute(pool)
            .await
            .unwrap();
        user.id
    }

    fn task(title: &str, due_date: Option<Date>) -> NewTask {
        NewTask {
            title: title.to_owned(),
            description: String::new(),
            assignee_id: None,
            due_date,
            checklist: Vec::new(),
        }
    }

    #[tokio::test]
    async fn a_new_book_is_a_manuscript_without_work() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap().id;
        let ann = member(pool, press, "Ann").await;
        let notes = create_project(pool, press, "Field Notes").await.unwrap();

        let books = of_user(pool, ann, TODAY).await.unwrap();

        let empty = BookStatus {
            project_id: notes.id,
            stage: Stage::Manuscript,
            stage_due_date: None,
            tasks: 0,
            tasks_done: 0,
            tasks_late: 0,
            next_task: None,
            open_tickets: 0,
            changed_at: None,
            changed_by: None,
        };
        assert_eq!(books, [empty]);
    }

    #[tokio::test]
    async fn the_status_counts_the_work_and_names_the_last_person() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap().id;
        let ann = member(pool, press, "Ann").await;
        let bob = member(pool, press, "Bob").await;
        let notes = create_project(pool, press, "Field Notes").await.unwrap().id;
        let stage = StageChange {
            stage: Stage::Proofs,
            due_date: Some(date(2027, 1, 15)),
        };
        set_stage(pool, notes, &stage).await.unwrap();
        let mut last = None;
        for (title, due) in [
            ("Order the paper", Some(date(2026, 12, 29))),
            ("Proof the cover", Some(TODAY)),
            ("Find a title", None),
            ("Add the plates", Some(date(2026, 12, 1))),
        ] {
            last = Some(
                create_task(pool, notes, ann, &task(title, due))
                    .await
                    .unwrap(),
            );
        }
        let done = TaskChange {
            state: Some(TaskState::Done),
            ..TaskChange::default()
        };
        update_task(pool, last.unwrap().id, &done).await.unwrap();
        let document = create_document(pool, notes, ann, "ink.typ")
            .await
            .unwrap()
            .id;
        append_update(pool, document, ann, b"first").await.unwrap();
        append_update(pool, document, bob, b"second").await.unwrap();
        let ticket = NewTicket {
            anchor: Anchor {
                start: vec![1],
                end: vec![2],
                quote: "ink".to_owned(),
            },
            text: "Is this correct?".to_owned(),
        };
        create_ticket(pool, document, ann, &ticket).await.unwrap();

        let books = of_user(pool, ann, TODAY).await.unwrap();

        let [book] = books.as_slice() else {
            panic!("one book was expected, not {books:?}");
        };
        assert_eq!(book.stage, Stage::Proofs);
        assert_eq!(book.stage_due_date, Some(date(2027, 1, 15)));
        assert_eq!((book.tasks, book.tasks_done, book.tasks_late), (4, 1, 1));
        assert_eq!(book.next_task.as_ref().unwrap().title, "Order the paper");
        assert_eq!(book.open_tickets, 1);
        assert_eq!(book.changed_by.as_deref(), Some("Bob"));
        assert!(book.changed_at.is_some());
    }

    #[tokio::test]
    async fn a_person_sees_only_the_books_of_the_own_organizations_and_the_newest_first() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap().id;
        let guild = create_organization(pool, "Binders Guild").await.unwrap().id;
        let ann = member(pool, press, "Ann").await;
        let eve = member(pool, guild, "Eve").await;
        create_project(pool, press, "Atlas").await.unwrap();
        let notes = create_project(pool, press, "Field Notes").await.unwrap().id;
        let document = create_document(pool, notes, ann, "ink.typ")
            .await
            .unwrap()
            .id;
        append_update(pool, document, ann, b"first").await.unwrap();

        let of_ann = of_user(pool, ann, TODAY).await.unwrap();
        let of_eve = of_user(pool, eve, TODAY).await.unwrap();

        assert_eq!(of_ann.len(), 2);
        assert_eq!(of_ann[0].project_id, notes);
        assert_eq!(of_eve, []);
    }
}
